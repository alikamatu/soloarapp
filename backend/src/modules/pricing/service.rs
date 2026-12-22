use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database::{self, DbTransaction};
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::service::sanitize_text;
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::modules::bidding::service::{format_money, parse_positive_offer_price};
use crate::shared::{AppError, AppResult, FieldError, PaginationMeta, PaginationParams};

use super::dto::{
    ExcludeObservationRequest, ListPriceProfilesQuery, PriceObservationResponse,
    PriceProfileResponse, PriceRangeSummaryDto, PriceValidationItemResponse,
    PricingThresholdResponse, RecalculateProfilesResponse, UpdatePricingThresholdRequest,
    ValidatePricesRequest, ValidatePricesResponse,
};
use super::model::{
    build_comparable_candidates, evaluate_price_against_profile, ComparableCandidate,
    ItemPricingMetadataRow, MatchTier, ObservationType, PriceObservationRow, PriceProfileRow,
    PricingThresholdRow,
};
use super::repository;

fn parse_decimal_range(
    field: &str,
    raw: &str,
    min: Decimal,
    max: Decimal,
    label: &str,
) -> Result<Decimal, FieldError> {
    let cleaned = raw.trim().replace(',', "");
    let dec = Decimal::from_str(&cleaned).map_err(|_| {
        FieldError::with_code(
            field,
            "INVALID_NUMBER",
            format!("{label} must be a valid decimal number"),
        )
    })?;
    if dec < min || dec > max {
        return Err(FieldError::with_code(
            field,
            "OUT_OF_RANGE",
            format!("{label} must be between {min} and {max}"),
        ));
    }
    Ok(dec.round_dp(4))
}

fn profile_to_summary_dto(
    prof: &PriceProfileRow,
    normal_low: Option<Decimal>,
    normal_high: Option<Decimal>,
) -> PriceRangeSummaryDto {
    let match_tier = MatchTier::from_str(&prof.match_tier).unwrap_or(MatchTier::SkuGrade);
    let observation_type =
        ObservationType::from_str(&prof.observation_type).unwrap_or(ObservationType::SubmittedBid);
    let median = prof.median_price.unwrap_or(Decimal::ZERO);

    PriceRangeSummaryDto {
        match_tier,
        match_tier_label: match_tier.label().to_string(),
        display_label: if prof.display_label.is_empty() {
            prof.comparable_key.clone()
        } else {
            prof.display_label.clone()
        },
        observation_type,
        observation_count: prof.observation_count,
        min_price: format_money(prof.min_price.unwrap_or(median)),
        p25_price: format_money(prof.p25_price.unwrap_or(median)),
        median_price: format_money(median),
        p75_price: format_money(prof.p75_price.unwrap_or(median)),
        max_price: format_money(prof.max_price.unwrap_or(median)),
        avg_price: format_money(prof.avg_price.unwrap_or(median)),
        normal_low: normal_low.map(format_money),
        normal_high: normal_high.map(format_money),
        most_recent_observation_at: prof.most_recent_observation_at,
    }
}

fn profile_to_response(prof: PriceProfileRow) -> PriceProfileResponse {
    let match_tier = MatchTier::from_str(&prof.match_tier).unwrap_or(MatchTier::SkuGrade);
    let observation_type =
        ObservationType::from_str(&prof.observation_type).unwrap_or(ObservationType::SubmittedBid);

    PriceProfileResponse {
        id: prof.id,
        match_tier,
        match_tier_label: match_tier.label().to_string(),
        comparable_key: prof.comparable_key,
        display_label: prof.display_label,
        sku: prof.sku,
        category: prof.category,
        grade: prof.grade,
        observation_type,
        observation_count: prof.observation_count,
        min_price: prof.min_price.map(format_money),
        p25_price: prof.p25_price.map(format_money),
        median_price: prof.median_price.map(format_money),
        p75_price: prof.p75_price.map(format_money),
        max_price: prof.max_price.map(format_money),
        avg_price: prof.avg_price.map(format_money),
        most_recent_observation_at: prof.most_recent_observation_at,
        updated_at: prof.updated_at,
    }
}

fn observation_to_response(row: PriceObservationRow) -> PriceObservationResponse {
    PriceObservationResponse {
        id: row.id,
        auction_item_id: row.auction_item_id,
        match_tier: MatchTier::from_str(&row.match_tier).unwrap_or(MatchTier::SkuGrade),
        comparable_key: row.comparable_key,
        sku: row.sku,
        model: row.model,
        category: row.category,
        grade: row.grade,
        observation_type: ObservationType::from_str(&row.observation_type)
            .unwrap_or(ObservationType::SubmittedBid),
        price: format_money(row.price),
        observed_at: row.observed_at,
        source_reference: row.source_reference,
        is_excluded: row.is_excluded,
        exclusion_reason: row.exclusion_reason,
    }
}

/// Select the highest-precision learned profile meeting `min_sample_size`.
/// Priority: (1) `winning_price` / `final_price` before `submitted_bid`; (2) `SkuGrade` → `DescGrade` → `CategoryGrade`.
pub fn select_best_profile<'a>(
    candidates: &[ComparableCandidate],
    profiles_map: &'a HashMap<(String, String), PriceProfileRow>,
    min_sample_size: i32,
) -> Option<&'a PriceProfileRow> {
    let preferred_types = ["winning_price", "final_price", "submitted_bid"];

    // Pass 1: Look for any profile meeting min_sample_size in specificity order per observation type.
    for obs_type in preferred_types {
        for cand in candidates {
            if let Some(prof) = profiles_map.get(&(cand.comparable_key.clone(), obs_type.to_string()))
            {
                if prof.observation_count >= min_sample_size {
                    return Some(prof);
                }
            }
        }
    }

    None
}

/// Batch validate candidate customer unit prices against learned statistical ranges.
pub async fn validate_prices(
    state: &AppState,
    payload: ValidatePricesRequest,
) -> AppResult<ValidatePricesResponse> {
    if payload.entries.len() > 500 {
        return Err(AppError::validation_fields(
            "Validate at most 500 prices per request",
            vec![FieldError::with_code(
                "entries",
                "TOO_MANY_ENTRIES",
                "Send at most 500 rows per price check request",
            )],
        ));
    }

    let threshold = repository::get_active_threshold(&state.db).await?;
    if payload.entries.is_empty() {
        return Ok(ValidatePricesResponse {
            guard_enabled: threshold.is_enabled,
            warning_count: 0,
            severe_count: 0,
            items: Vec::new(),
        });
    }

    let mut parsed_entries: Vec<(Uuid, Decimal)> = Vec::with_capacity(payload.entries.len());
    for entry in &payload.entries {
        if let Ok(amount) = parse_positive_offer_price(&entry.unit_offer_price) {
            parsed_entries.push((entry.auction_item_id, amount));
        }
    }

    let item_ids: Vec<Uuid> = parsed_entries.iter().map(|(id, _)| *id).collect();
    let metadata_rows = repository::fetch_items_metadata(&state.db, &item_ids).await?;
    let meta_map: HashMap<Uuid, ItemPricingMetadataRow> = metadata_rows
        .into_iter()
        .map(|m| (m.auction_item_id, m))
        .collect();

    let mut candidates_by_item: HashMap<Uuid, Vec<ComparableCandidate>> = HashMap::new();
    let mut all_keys: HashSet<String> = HashSet::new();

    for (item_id, meta) in &meta_map {
        let cands = build_comparable_candidates(
            meta.category.as_deref(),
            meta.grade.as_deref(),
            meta.description.as_deref(),
            &meta.raw_row_data,
        );
        for c in &cands {
            all_keys.insert(c.comparable_key.clone());
        }
        candidates_by_item.insert(*item_id, cands);
    }

    let key_vec: Vec<String> = all_keys.into_iter().collect();
    let profile_rows = repository::fetch_profiles_by_keys(&state.db, &key_vec).await?;
    let profiles_map: HashMap<(String, String), PriceProfileRow> = profile_rows
        .into_iter()
        .map(|p| ((p.comparable_key.clone(), p.observation_type.clone()), p))
        .collect();

    let mut items = Vec::with_capacity(parsed_entries.len());
    let mut warning_count = 0_usize;
    let mut severe_count = 0_usize;

    for (item_id, amount) in parsed_entries {
        let Some(meta) = meta_map.get(&item_id) else {
            continue;
        };
        let cands = candidates_by_item
            .get(&item_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let best_profile = select_best_profile(cands, &profiles_map, threshold.min_sample_size);
        let eval = evaluate_price_against_profile(amount, best_profile, &threshold);

        if eval.severity.is_warning() {
            warning_count += 1;
        }
        if eval.severity.is_severe() {
            severe_count += 1;
        }

        items.push(PriceValidationItemResponse {
            auction_item_id: item_id,
            source_item_id: meta.source_item_id.clone(),
            entered_price: format_money(amount),
            severity: eval.severity,
            is_warning: eval.severity.is_warning(),
            is_severe: eval.severity.is_severe(),
            message: eval.message,
            reference: best_profile
                .map(|p| profile_to_summary_dto(p, eval.normal_low, eval.normal_high)),
        });
    }

    Ok(ValidatePricesResponse {
        guard_enabled: threshold.is_enabled,
        warning_count,
        severe_count,
        items,
    })
}

/// Evaluate a batch of `(auction_item_id, amount)` entries inside an active submission transaction
/// so warning metadata can be saved straight onto `bid_items`.
pub async fn evaluate_submission_prices_in_tx(
    tx: &mut DbTransaction<'_>,
    threshold: &PricingThresholdRow,
    offers: &[(Uuid, Decimal)],
) -> AppResult<HashMap<Uuid, PriceValidationItemResponse>> {
    if !threshold.is_enabled || offers.is_empty() {
        return Ok(HashMap::new());
    }

    let item_ids: Vec<Uuid> = offers.iter().map(|(id, _)| *id).collect();
    let metadata_rows = repository::fetch_items_metadata_in_tx(tx, &item_ids).await?;
    let meta_map: HashMap<Uuid, ItemPricingMetadataRow> = metadata_rows
        .into_iter()
        .map(|m| (m.auction_item_id, m))
        .collect();

    let mut candidates_by_item: HashMap<Uuid, Vec<ComparableCandidate>> = HashMap::new();
    let mut all_keys: HashSet<String> = HashSet::new();

    for (item_id, meta) in &meta_map {
        let cands = build_comparable_candidates(
            meta.category.as_deref(),
            meta.grade.as_deref(),
            meta.description.as_deref(),
            &meta.raw_row_data,
        );
        for c in &cands {
            all_keys.insert(c.comparable_key.clone());
        }
        candidates_by_item.insert(*item_id, cands);
    }

    let key_vec: Vec<String> = all_keys.into_iter().collect();
    let profile_rows = repository::fetch_profiles_by_keys_in_tx(tx, &key_vec).await?;
    let profiles_map: HashMap<(String, String), PriceProfileRow> = profile_rows
        .into_iter()
        .map(|p| ((p.comparable_key.clone(), p.observation_type.clone()), p))
        .collect();

    let mut result = HashMap::new();
    for &(item_id, amount) in offers {
        let Some(meta) = meta_map.get(&item_id) else {
            continue;
        };
        let cands = candidates_by_item
            .get(&item_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let best_profile = select_best_profile(cands, &profiles_map, threshold.min_sample_size);
        let eval = evaluate_price_against_profile(amount, best_profile, threshold);
        if eval.severity.is_warning() {
            result.insert(
                item_id,
                PriceValidationItemResponse {
                    auction_item_id: item_id,
                    source_item_id: meta.source_item_id.clone(),
                    entered_price: format_money(amount),
                    severity: eval.severity,
                    is_warning: true,
                    is_severe: eval.severity.is_severe(),
                    message: eval.message,
                    reference: best_profile
                        .map(|p| profile_to_summary_dto(p, eval.normal_low, eval.normal_high)),
                },
            );
        }
    }

    Ok(result)
}

/// Automatically record submitted customer bids into `price_observations` and update `price_profiles`.
pub async fn learn_from_submitted_bids_in_tx(
    tx: &mut DbTransaction<'_>,
    entries: &[(Uuid, Uuid, Decimal, DateTime<Utc>)],
) -> AppResult<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let item_ids: Vec<Uuid> = entries.iter().map(|(_, item_id, _, _)| *item_id).collect();
    let metadata_rows = repository::fetch_items_metadata_in_tx(tx, &item_ids).await?;
    let meta_map: HashMap<Uuid, ItemPricingMetadataRow> = metadata_rows
        .into_iter()
        .map(|m| (m.auction_item_id, m))
        .collect();

    let mut touched: HashMap<String, ComparableCandidate> = HashMap::new();

    for &(bid_item_id, auction_item_id, amount, observed_at) in entries {
        if amount <= Decimal::ZERO {
            continue;
        }
        let Some(meta) = meta_map.get(&auction_item_id) else {
            continue;
        };
        let cands = build_comparable_candidates(
            meta.category.as_deref(),
            meta.grade.as_deref(),
            meta.description.as_deref(),
            &meta.raw_row_data,
        );
        let src = format!("bid:{}", meta.source_item_id);
        for cand in cands {
            repository::upsert_bid_observation_in_tx(
                tx,
                bid_item_id,
                auction_item_id,
                &cand,
                amount,
                observed_at,
                &src,
            )
            .await?;
            touched.entry(cand.comparable_key.clone()).or_insert(cand);
        }
    }

    for (_, cand) in touched {
        repository::recompute_profile_in_tx(tx, &cand, ObservationType::SubmittedBid).await?;
    }

    Ok(())
}

/// Automatically record confirmed won auction results into `winning_price` & `final_price` profiles.
pub async fn learn_from_won_results_in_tx(
    tx: &mut DbTransaction<'_>,
    entries: &[(Uuid, Uuid, Decimal, DateTime<Utc>)],
) -> AppResult<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let item_ids: Vec<Uuid> = entries.iter().map(|(_, item_id, _, _)| *item_id).collect();
    let metadata_rows = repository::fetch_items_metadata_in_tx(tx, &item_ids).await?;
    let meta_map: HashMap<Uuid, ItemPricingMetadataRow> = metadata_rows
        .into_iter()
        .map(|m| (m.auction_item_id, m))
        .collect();

    let mut touched: HashMap<String, ComparableCandidate> = HashMap::new();

    for &(result_id, auction_item_id, restored_price, observed_at) in entries {
        if restored_price <= Decimal::ZERO {
            continue;
        }
        let Some(meta) = meta_map.get(&auction_item_id) else {
            continue;
        };
        let cands = build_comparable_candidates(
            meta.category.as_deref(),
            meta.grade.as_deref(),
            meta.description.as_deref(),
            &meta.raw_row_data,
        );
        let src = format!("result:{}", meta.source_item_id);
        for cand in cands {
            repository::upsert_result_observation_in_tx(
                tx,
                result_id,
                auction_item_id,
                &cand,
                ObservationType::WinningPrice,
                restored_price,
                observed_at,
                &src,
            )
            .await?;
            repository::upsert_result_observation_in_tx(
                tx,
                result_id,
                auction_item_id,
                &cand,
                ObservationType::FinalPrice,
                restored_price,
                observed_at,
                &src,
            )
            .await?;
            touched.entry(cand.comparable_key.clone()).or_insert(cand);
        }
    }

    for (_, cand) in touched {
        repository::recompute_profile_in_tx(tx, &cand, ObservationType::WinningPrice).await?;
        repository::recompute_profile_in_tx(tx, &cand, ObservationType::FinalPrice).await?;
    }

    Ok(())
}

/// Fetch the anonymized learned historical price reference for a single auction item.
pub async fn get_item_price_reference(
    state: &AppState,
    auction_item_id: Uuid,
) -> AppResult<Option<PriceRangeSummaryDto>> {
    let threshold = repository::get_active_threshold(&state.db).await?;
    let rows = repository::fetch_items_metadata(&state.db, &[auction_item_id]).await?;
    let Some(meta) = rows.into_iter().next() else {
        return Err(AppError::not_found("Auction item was not found"));
    };

    let cands = build_comparable_candidates(
        meta.category.as_deref(),
        meta.grade.as_deref(),
        meta.description.as_deref(),
        &meta.raw_row_data,
    );
    let keys: Vec<String> = cands.iter().map(|c| c.comparable_key.clone()).collect();
    let profiles = repository::fetch_profiles_by_keys(&state.db, &keys).await?;
    let map: HashMap<(String, String), PriceProfileRow> = profiles
        .into_iter()
        .map(|p| ((p.comparable_key.clone(), p.observation_type.clone()), p))
        .collect();

    let Some(best) = select_best_profile(&cands, &map, threshold.min_sample_size) else {
        return Ok(None);
    };

    let eval = evaluate_price_against_profile(
        best.median_price.unwrap_or(Decimal::ONE),
        Some(best),
        &threshold,
    );
    Ok(Some(profile_to_summary_dto(
        best,
        eval.normal_low,
        eval.normal_high,
    )))
}

/// Fetch active threshold settings + learned corpus counts (admin only).
pub async fn get_threshold_settings(state: &AppState) -> AppResult<PricingThresholdResponse> {
    let row = repository::get_active_threshold(&state.db).await?;
    let (total_profiles, total_observations) =
        repository::count_profiles_and_observations(&state.db).await?;

    Ok(PricingThresholdResponse {
        id: row.id,
        name: row.name,
        is_enabled: row.is_enabled,
        observation_type: ObservationType::from_str(&row.observation_type)
            .unwrap_or(ObservationType::WinningPrice),
        min_sample_size: row.min_sample_size,
        low_iqr_multiplier: row.low_iqr_multiplier.round_dp(2).to_string(),
        high_iqr_multiplier: row.high_iqr_multiplier.round_dp(2).to_string(),
        fallback_pct_low: row.fallback_pct_low.round_dp(2).to_string(),
        fallback_pct_high: row.fallback_pct_high.round_dp(2).to_string(),
        severe_low_ratio: row.severe_low_ratio.round_dp(2).to_string(),
        severe_high_ratio: row.severe_high_ratio.round_dp(2).to_string(),
        total_profiles,
        total_observations,
        updated_at: row.updated_at,
    })
}

/// Update active price guard thresholds (admin only) and write an audit log.
pub async fn update_threshold_settings(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    payload: UpdatePricingThresholdRequest,
) -> AppResult<PricingThresholdResponse> {
    let mut errors = Vec::new();
    if !(1..=100).contains(&payload.min_sample_size) {
        errors.push(FieldError::with_code(
            "min_sample_size",
            "OUT_OF_RANGE",
            "Minimum sample size must be between 1 and 100",
        ));
    }

    let low_iqr = match parse_decimal_range(
        "low_iqr_multiplier",
        &payload.low_iqr_multiplier,
        Decimal::new(25, 2),
        Decimal::new(1000, 2),
        "Low IQR multiplier",
    ) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            Decimal::new(150, 2)
        }
    };
    let high_iqr = match parse_decimal_range(
        "high_iqr_multiplier",
        &payload.high_iqr_multiplier,
        Decimal::new(25, 2),
        Decimal::new(1000, 2),
        "High IQR multiplier",
    ) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            Decimal::new(150, 2)
        }
    };
    let fb_low = match parse_decimal_range(
        "fallback_pct_low",
        &payload.fallback_pct_low,
        Decimal::new(5, 2),
        Decimal::new(95, 2),
        "Fallback low percentage",
    ) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            Decimal::new(35, 2)
        }
    };
    let fb_high = match parse_decimal_range(
        "fallback_pct_high",
        &payload.fallback_pct_high,
        Decimal::new(5, 2),
        Decimal::new(500, 2),
        "Fallback high percentage",
    ) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            Decimal::new(35, 2)
        }
    };
    let sev_low = match parse_decimal_range(
        "severe_low_ratio",
        &payload.severe_low_ratio,
        Decimal::new(5, 2),
        Decimal::new(90, 2),
        "Severe low typo ratio",
    ) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            Decimal::new(40, 2)
        }
    };
    let sev_high = match parse_decimal_range(
        "severe_high_ratio",
        &payload.severe_high_ratio,
        Decimal::new(120, 2),
        Decimal::new(2000, 2),
        "Severe high typo ratio",
    ) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            Decimal::new(250, 2)
        }
    };

    if !errors.is_empty() {
        return Err(AppError::validation_fields(
            "One or more price guard threshold values are invalid",
            errors,
        ));
    }

    let existing = repository::get_active_threshold(&state.db).await?;
    let mut tx = database::begin_tx(&state.db).await?;
    let updated = repository::update_active_threshold_in_tx(
        &mut tx,
        existing.id,
        payload.is_enabled,
        payload.min_sample_size,
        low_iqr,
        high_iqr,
        fb_low,
        fb_high,
        sev_low,
        sev_high,
        admin.user_id,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::PRICING_THRESHOLDS_UPDATED, "pricing_threshold")
            .actor(Some(admin.user_id))
            .entity_id(Some(updated.id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "is_enabled": updated.is_enabled,
                "min_sample_size": updated.min_sample_size,
                "low_iqr_multiplier": updated.low_iqr_multiplier.round_dp(2).to_string(),
                "high_iqr_multiplier": updated.high_iqr_multiplier.round_dp(2).to_string(),
                "severe_low_ratio": updated.severe_low_ratio.round_dp(2).to_string(),
                "severe_high_ratio": updated.severe_high_ratio.round_dp(2).to_string(),
            })),
    )
    .await?;

    tx.commit().await?;

    get_threshold_settings(state).await
}

/// Paginated admin listing of learned price profiles.
pub async fn list_price_profiles(
    state: &AppState,
    query: ListPriceProfilesQuery,
) -> AppResult<(Vec<PriceProfileResponse>, PaginationMeta)> {
    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(25)),
    };
    let (rows, total) =
        repository::list_price_profiles(&state.db, &query, pagination.clone()).await?;
    let items = rows.into_iter().map(profile_to_response).collect();
    Ok((
        items,
        PaginationMeta::new(pagination.page(), pagination.per_page(), total),
    ))
}

/// Admin trigger to backfill and recalculate all learned price ranges from bids and results.
pub async fn recalculate_all_profiles(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
) -> AppResult<RecalculateProfilesResponse> {
    let mut tx = database::begin_tx(&state.db).await?;
    let (observations_synced, profiles_updated) =
        repository::backfill_and_recalculate_all_in_tx(&mut tx).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::PRICING_PROFILES_RECALCULATED, "price_profile")
            .actor(Some(admin.user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "observations_synced": observations_synced,
                "profiles_updated": profiles_updated,
            })),
    )
    .await?;

    tx.commit().await?;

    Ok(RecalculateProfilesResponse {
        observations_synced,
        profiles_updated,
        recalculated_at: Utc::now(),
    })
}

/// List individual historical observations backing a learned price profile (admin only).
pub async fn list_profile_observations(
    state: &AppState,
    profile_id: Uuid,
) -> AppResult<Vec<PriceObservationResponse>> {
    let profile = repository::find_profile_by_id(&state.db, profile_id)
        .await?
        .ok_or_else(|| AppError::not_found("Price profile was not found"))?;

    let rows = repository::list_observations_for_profile(
        &state.db,
        &profile.comparable_key,
        &profile.observation_type,
        100,
    )
    .await?;

    Ok(rows.into_iter().map(observation_to_response).collect())
}

/// Exclude or restore an anomalous historical observation and immediately recompute its profile.
pub async fn exclude_observation(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    observation_id: Uuid,
    payload: ExcludeObservationRequest,
) -> AppResult<PriceObservationResponse> {
    let reason = payload
        .reason
        .as_deref()
        .map(|s| sanitize_text(s, 300))
        .filter(|s| !s.is_empty());

    let mut tx = database::begin_tx(&state.db).await?;
    let updated = repository::set_observation_excluded_in_tx(
        &mut tx,
        observation_id,
        payload.is_excluded,
        reason.as_deref(),
    )
    .await?
    .ok_or_else(|| AppError::not_found("Price observation was not found"))?;

    repository::recompute_profile_by_key_in_tx(
        &mut tx,
        &updated.comparable_key,
        &updated.observation_type,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::PRICING_OBSERVATION_EXCLUDED, "price_observation")
            .actor(Some(admin.user_id))
            .entity_id(Some(observation_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "comparable_key": updated.comparable_key,
                "observation_type": updated.observation_type,
                "price": format_money(updated.price),
                "is_excluded": updated.is_excluded,
                "reason": reason,
            })),
    )
    .await?;

    tx.commit().await?;

    Ok(observation_to_response(updated))
}
