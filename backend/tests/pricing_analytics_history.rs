use std::collections::HashMap;

use chrono::Utc;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use auction_backend::modules::pricing::model::{
    build_comparable_candidates, compute_profile_stats, evaluate_price_against_profile,
    extract_sku_from_raw_row, MatchTier, ObservationType, PriceProfileRow, PriceWarningSeverity,
    PricingThresholdRow,
};
use auction_backend::modules::pricing::service::select_best_profile;

fn sample_threshold(enabled: bool, min_sample_size: i32) -> PricingThresholdRow {
    PricingThresholdRow {
        id: Uuid::new_v4(),
        name: "Default Verizon Price Guard".to_string(),
        observation_type: "winning_price".to_string(),
        min_sample_size,
        low_iqr_multiplier: Decimal::new(150, 2),
        high_iqr_multiplier: Decimal::new(150, 2),
        fallback_pct_low: Decimal::new(35, 2),
        fallback_pct_high: Decimal::new(35, 2),
        severe_low_ratio: Decimal::new(40, 2),
        severe_high_ratio: Decimal::new(250, 2),
        is_enabled: enabled,
        is_active: true,
        updated_at: Utc::now(),
    }
}

fn make_profile(
    tier: MatchTier,
    key: &str,
    obs_type: ObservationType,
    prices: &[i64],
) -> PriceProfileRow {
    let decs: Vec<Decimal> = prices.iter().map(|&p| Decimal::from(p)).collect();
    let stats = compute_profile_stats(&decs).expect("non-empty stats");
    PriceProfileRow {
        id: Uuid::new_v4(),
        match_tier: tier.as_str().to_string(),
        comparable_key: key.to_string(),
        display_label: key.to_string(),
        sku: Some("MTLV3LL/A".to_string()),
        category: Some("Apple".to_string()),
        grade: Some("DNC".to_string()),
        observation_type: obs_type.as_str().to_string(),
        currency: "USD".to_string(),
        observation_count: stats.count,
        min_price: Some(stats.min_price),
        max_price: Some(stats.max_price),
        avg_price: Some(stats.avg_price),
        p25_price: Some(stats.p25_price),
        median_price: Some(stats.median_price),
        p75_price: Some(stats.p75_price),
        most_recent_observation_at: Some(Utc::now()),
        calculated_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

#[test]
fn comparable_key_builder_extracts_verizon_sku_and_three_tiers() {
    let raw = json!({
        "Listing Id": "VZ-1001",
        "SKU": "MTLV3LL/A",
        "OEM": "Apple",
        "Disposition": "DNC",
        "Description": "iPhone 15 Pro 256GB Natural Titanium"
    });

    assert_eq!(
        extract_sku_from_raw_row(&raw).as_deref(),
        Some("MTLV3LL/A")
    );

    let candidates = build_comparable_candidates(
        Some("Apple"),
        Some("DNC"),
        Some("iPhone 15 Pro 256GB Natural Titanium"),
        &raw,
    );
    assert_eq!(candidates.len(), 3);
    assert_eq!(candidates[0].match_tier, MatchTier::SkuGrade);
    assert_eq!(candidates[0].comparable_key, "sku:mtlv3ll/a|grade:dnc");
    assert_eq!(candidates[1].match_tier, MatchTier::DescGrade);
    assert_eq!(candidates[2].match_tier, MatchTier::CategoryGrade);
    assert_eq!(candidates[2].comparable_key, "cat:apple|grade:dnc");
}

#[test]
fn statistical_profile_and_typo_guard_catch_mistakes_cleanly() {
    let threshold = sample_threshold(true, 3);
    // Learned winning prices around $210-$270 (median $240, P25 $225, P75 $255, IQR $30).
    let profile = make_profile(
        MatchTier::SkuGrade,
        "sku:mtlv3ll/a|grade:dnc",
        ObservationType::WinningPrice,
        &[210, 225, 240, 255, 270],
    );

    // 1. Normal offer inside learned range -> no warning.
    let ok_eval = evaluate_price_against_profile(Decimal::from(245), Some(&profile), &threshold);
    assert_eq!(ok_eval.severity, PriceWarningSeverity::None);
    assert!(ok_eval.message.is_none());

    // 2. Moderately above IQR fence (255 + 1.5*30 = 300) -> AboveRange warning.
    let high_eval = evaluate_price_against_profile(Decimal::from(350), Some(&profile), &threshold);
    assert_eq!(high_eval.severity, PriceWarningSeverity::AboveRange);
    assert!(high_eval.message.as_deref().unwrap_or("").contains("above"));

    // 3. Extra-zero typo ($2,400 instead of $240) -> SevereHigh typo alert.
    let typo_high =
        evaluate_price_against_profile(Decimal::from(2400), Some(&profile), &threshold);
    assert_eq!(typo_high.severity, PriceWarningSeverity::SevereHigh);
    assert!(typo_high
        .message
        .as_deref()
        .unwrap_or("")
        .contains("Possible typo"));

    // 4. Missing-zero typo ($24 instead of $240) -> SevereLow typo alert.
    let typo_low = evaluate_price_against_profile(Decimal::from(24), Some(&profile), &threshold);
    assert_eq!(typo_low.severity, PriceWarningSeverity::SevereLow);
    assert!(typo_low
        .message
        .as_deref()
        .unwrap_or("")
        .contains("Possible typo"));

    // 5. Tightly clustered history (IQR == 0, all $200) falls back to +/-35% ($130-$270).
    let flat_profile = make_profile(
        MatchTier::SkuGrade,
        "sku:flat|grade:dnc",
        ObservationType::SubmittedBid,
        &[200, 200, 200, 200],
    );
    assert_eq!(
        evaluate_price_against_profile(Decimal::from(210), Some(&flat_profile), &threshold)
            .severity,
        PriceWarningSeverity::None
    );
    assert_eq!(
        evaluate_price_against_profile(Decimal::from(290), Some(&flat_profile), &threshold)
            .severity,
        PriceWarningSeverity::AboveRange
    );

    // 6. Insufficient sample size (< 3) returns InsufficientData without misleading warnings.
    let sparse = make_profile(
        MatchTier::SkuGrade,
        "sku:sparse|grade:dnc",
        ObservationType::WinningPrice,
        &[200, 210],
    );
    assert_eq!(
        evaluate_price_against_profile(Decimal::from(9999), Some(&sparse), &threshold).severity,
        PriceWarningSeverity::InsufficientData
    );

    // 7. Disabled guard never flags warnings.
    let disabled = sample_threshold(false, 3);
    assert_eq!(
        evaluate_price_against_profile(Decimal::from(9999), Some(&profile), &disabled).severity,
        PriceWarningSeverity::None
    );
}

#[test]
fn profile_selector_prioritizes_winning_prices_over_submitted_bids_and_sku_over_category() {
    let raw = json!({ "SKU": "MTLV3LL/A" });
    let cands = build_comparable_candidates(
        Some("Apple"),
        Some("DNC"),
        Some("iPhone 15 Pro 256GB"),
        &raw,
    );

    let sub_sku = make_profile(
        MatchTier::SkuGrade,
        &cands[0].comparable_key,
        ObservationType::SubmittedBid,
        &[200, 210, 220, 230],
    );
    let win_cat = make_profile(
        MatchTier::CategoryGrade,
        &cands[2].comparable_key,
        ObservationType::WinningPrice,
        &[190, 200, 210, 220],
    );
    let win_sku = make_profile(
        MatchTier::SkuGrade,
        &cands[0].comparable_key,
        ObservationType::WinningPrice,
        &[240, 250, 260],
    );

    let mut map = HashMap::new();
    map.insert(
        (sub_sku.comparable_key.clone(), sub_sku.observation_type.clone()),
        sub_sku,
    );
    map.insert(
        (win_cat.comparable_key.clone(), win_cat.observation_type.clone()),
        win_cat,
    );

    // Without SKU winning profile, winning_price category wins over submitted_bid; once SKU winning arrives, SKU winning wins.
    let first_pick = select_best_profile(&cands, &map, 3).expect("should match");
    assert_eq!(first_pick.observation_type, "winning_price");
    assert_eq!(first_pick.match_tier, "category_grade");

    map.insert(
        (win_sku.comparable_key.clone(), win_sku.observation_type.clone()),
        win_sku,
    );
    let best_pick = select_best_profile(&cands, &map, 3).expect("should match sku winning");
    assert_eq!(best_pick.observation_type, "winning_price");
    assert_eq!(best_pick.match_tier, "sku_grade");
}
