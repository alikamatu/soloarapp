use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// Hierarchical comparable matching tier for Verizon inventory items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MatchTier {
    SkuGrade,
    DescGrade,
    CategoryGrade,
}

impl MatchTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SkuGrade => "sku_grade",
            Self::DescGrade => "desc_grade",
            Self::CategoryGrade => "category_grade",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SkuGrade => "SKU + Grade",
            Self::DescGrade => "Model/Description + Grade",
            Self::CategoryGrade => "OEM + Grade (Broad)",
        }
    }

    /// Lower number = higher specificity.
    pub const fn priority(self) -> u8 {
        match self {
            Self::SkuGrade => 1,
            Self::DescGrade => 2,
            Self::CategoryGrade => 3,
        }
    }
}

impl fmt::Display for MatchTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MatchTier {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sku_grade" => Ok(Self::SkuGrade),
            "desc_grade" => Ok(Self::DescGrade),
            "category_grade" => Ok(Self::CategoryGrade),
            other => Err(format!("invalid match_tier '{other}'")),
        }
    }
}

/// Observation type keeping customer offers strictly separated from confirmed auction wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ObservationType {
    SubmittedBid,
    WinningPrice,
    FinalPrice,
}

impl ObservationType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SubmittedBid => "submitted_bid",
            Self::WinningPrice => "winning_price",
            Self::FinalPrice => "final_price",
        }
    }

    pub const fn human_plural(self) -> &'static str {
        match self {
            Self::SubmittedBid => "prior submitted bids",
            Self::WinningPrice => "historical winning prices",
            Self::FinalPrice => "final awarded prices",
        }
    }
}

impl fmt::Display for ObservationType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ObservationType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "submitted_bid" => Ok(Self::SubmittedBid),
            "winning_price" => Ok(Self::WinningPrice),
            "final_price" => Ok(Self::FinalPrice),
            other => Err(format!("invalid observation_type '{other}'")),
        }
    }
}

/// Deterministic mistake/outlier classification for an entered unit offer price.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PriceWarningSeverity {
    None,
    InsufficientData,
    BelowRange,
    AboveRange,
    SevereLow,
    SevereHigh,
}

impl PriceWarningSeverity {
    pub const fn is_warning(self) -> bool {
        matches!(
            self,
            Self::BelowRange | Self::AboveRange | Self::SevereLow | Self::SevereHigh
        )
    }

    pub const fn is_severe(self) -> bool {
        matches!(self, Self::SevereLow | Self::SevereHigh)
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct PricingThresholdRow {
    pub id: Uuid,
    pub name: String,
    pub observation_type: String,
    pub min_sample_size: i32,
    pub low_iqr_multiplier: Decimal,
    pub high_iqr_multiplier: Decimal,
    pub fallback_pct_low: Decimal,
    pub fallback_pct_high: Decimal,
    pub severe_low_ratio: Decimal,
    pub severe_high_ratio: Decimal,
    pub is_enabled: bool,
    pub is_active: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct PriceProfileRow {
    pub id: Uuid,
    pub match_tier: String,
    pub comparable_key: String,
    pub display_label: String,
    pub sku: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub observation_type: String,
    pub currency: String,
    pub observation_count: i32,
    pub min_price: Option<Decimal>,
    pub max_price: Option<Decimal>,
    pub avg_price: Option<Decimal>,
    pub p25_price: Option<Decimal>,
    pub median_price: Option<Decimal>,
    pub p75_price: Option<Decimal>,
    pub most_recent_observation_at: Option<DateTime<Utc>>,
    pub calculated_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct PriceObservationRow {
    pub id: Uuid,
    pub auction_item_id: Option<Uuid>,
    pub match_tier: String,
    pub comparable_key: String,
    pub sku: Option<String>,
    pub model: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub observation_type: String,
    pub price: Decimal,
    pub currency: String,
    pub observed_at: DateTime<Utc>,
    pub source_reference: Option<String>,
    pub is_excluded: bool,
    pub exclusion_reason: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct ItemPricingMetadataRow {
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub description: Option<String>,
    pub raw_row_data: Value,
}

/// One comparable grouping key candidate generated for an inventory item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparableCandidate {
    pub match_tier: MatchTier,
    pub comparable_key: String,
    pub display_label: String,
    pub sku: Option<String>,
    pub model: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
}

/// Normalize text into a compact deterministic token for grouping identical Verizon items.
pub fn normalize_comparable_token(raw: &str, max_len: usize) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '+') {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    cleaned.chars().take(max_len).collect()
}

/// Extract SKU / Part Number from `raw_row_data` (preserving exact Verizon SKU columns).
pub fn extract_sku_from_raw_row(raw_row_data: &Value) -> Option<String> {
    let obj = raw_row_data.as_object()?;
    let preferred_keys = [
        "sku",
        "part number",
        "part_number",
        "model number",
        "model_number",
        "mfg part",
        "item_sku",
    ];

    for target in preferred_keys {
        for (k, v) in obj {
            let norm_k = k.trim().to_ascii_lowercase().replace('_', " ");
            if norm_k == target {
                if let Some(s) = v.as_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.chars().take(80).collect());
                    }
                }
            }
        }
    }
    None
}

/// Build hierarchical comparable keys (`sku_grade`, `desc_grade`, `category_grade`) for a listing.
pub fn build_comparable_candidates(
    category: Option<&str>,
    grade: Option<&str>,
    description: Option<&str>,
    raw_row_data: &Value,
) -> Vec<ComparableCandidate> {
    let sku = extract_sku_from_raw_row(raw_row_data);
    let clean_grade = grade
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let clean_cat = category
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let clean_desc = description
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let grade_tok = clean_grade
        .as_deref()
        .map(|g| normalize_comparable_token(g, 40))
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| "any".to_string());
    let grade_disp = clean_grade.as_deref().unwrap_or("Unspecified Grade");

    let mut out = Vec::with_capacity(3);

    if let Some(ref sku_val) = sku {
        let sku_tok = normalize_comparable_token(sku_val, 64);
        if !sku_tok.is_empty() {
            out.push(ComparableCandidate {
                match_tier: MatchTier::SkuGrade,
                comparable_key: format!("sku:{sku_tok}|grade:{grade_tok}"),
                display_label: format!("{sku_val} · {grade_disp}"),
                sku: Some(sku_val.clone()),
                model: clean_desc.clone(),
                category: clean_cat.clone(),
                grade: clean_grade.clone(),
            });
        }
    }

    if let Some(ref desc_val) = clean_desc {
        let desc_tok = normalize_comparable_token(desc_val, 120);
        if desc_tok.len() >= 3 {
            let short_desc: String = desc_val.chars().take(80).collect();
            out.push(ComparableCandidate {
                match_tier: MatchTier::DescGrade,
                comparable_key: format!("desc:{desc_tok}|grade:{grade_tok}"),
                display_label: format!("{short_desc} · {grade_disp}"),
                sku: sku.clone(),
                model: Some(short_desc),
                category: clean_cat.clone(),
                grade: clean_grade.clone(),
            });
        }
    }

    if let Some(ref cat_val) = clean_cat {
        let cat_tok = normalize_comparable_token(cat_val, 64);
        if !cat_tok.is_empty() {
            out.push(ComparableCandidate {
                match_tier: MatchTier::CategoryGrade,
                comparable_key: format!("cat:{cat_tok}|grade:{grade_tok}"),
                display_label: format!("{cat_val} · {grade_disp}"),
                sku: None,
                model: None,
                category: Some(cat_val.clone()),
                grade: clean_grade.clone(),
            });
        }
    }

    out
}

/// Deterministic profile summary statistics computed from sorted positive price observations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedPriceStats {
    pub count: i32,
    pub min_price: Decimal,
    pub max_price: Decimal,
    pub avg_price: Decimal,
    pub p25_price: Decimal,
    pub median_price: Decimal,
    pub p75_price: Decimal,
}

fn percentile_linear(sorted: &[Decimal], p: f64) -> Decimal {
    debug_assert!(!sorted.is_empty());
    if sorted.len() == 1 {
        return sorted[0].round_dp(2);
    }
    let idx = p.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lower = idx.floor() as usize;
    let upper = idx.ceil() as usize;
    if lower == upper {
        return sorted[lower].round_dp(2);
    }
    let frac = Decimal::from_f64_retain(idx - lower as f64).unwrap_or(Decimal::ZERO);
    let diff = sorted[upper] - sorted[lower];
    (sorted[lower] + diff * frac).round_dp(2)
}

/// Compute deterministic min, P25, median, P75, max, and average over positive prices.
pub fn compute_profile_stats(prices: &[Decimal]) -> Option<ComputedPriceStats> {
    if prices.is_empty() {
        return None;
    }
    let mut sorted = prices.to_vec();
    sorted.sort();

    let count = i32::try_from(sorted.len()).unwrap_or(i32::MAX);
    let sum: Decimal = sorted.iter().copied().sum();
    let avg_price = (sum / Decimal::from(sorted.len())).round_dp(2);

    Some(ComputedPriceStats {
        count,
        min_price: sorted[0].round_dp(2),
        max_price: sorted[sorted.len() - 1].round_dp(2),
        avg_price,
        p25_price: percentile_linear(&sorted, 0.25),
        median_price: percentile_linear(&sorted, 0.50),
        p75_price: percentile_linear(&sorted, 0.75),
    })
}

/// Outcome of comparing an entered customer offer against a learned historical profile.
#[derive(Debug, Clone)]
pub struct PriceCheckEvaluation {
    pub severity: PriceWarningSeverity,
    pub normal_low: Option<Decimal>,
    pub normal_high: Option<Decimal>,
    pub ratio_to_median: Option<f64>,
    pub message: Option<String>,
}

fn fmt_usd(dec: Decimal) -> String {
    format!("${:.2}", dec.round_dp(2))
}

/// Deterministically evaluate an entered unit price against a learned price profile + threshold config.
pub fn evaluate_price_against_profile(
    entered_price: Decimal,
    profile: Option<&PriceProfileRow>,
    threshold: &PricingThresholdRow,
) -> PriceCheckEvaluation {
    if !threshold.is_enabled {
        return PriceCheckEvaluation {
            severity: PriceWarningSeverity::None,
            normal_low: None,
            normal_high: None,
            ratio_to_median: None,
            message: None,
        };
    }

    let Some(prof) = profile else {
        return PriceCheckEvaluation {
            severity: PriceWarningSeverity::InsufficientData,
            normal_low: None,
            normal_high: None,
            ratio_to_median: None,
            message: None,
        };
    };

    if prof.observation_count < threshold.min_sample_size {
        return PriceCheckEvaluation {
            severity: PriceWarningSeverity::InsufficientData,
            normal_low: None,
            normal_high: None,
            ratio_to_median: None,
            message: None,
        };
    }

    let Some(median) = prof.median_price else {
        return PriceCheckEvaluation {
            severity: PriceWarningSeverity::InsufficientData,
            normal_low: None,
            normal_high: None,
            ratio_to_median: None,
            message: None,
        };
    };
    let p25 = prof.p25_price.unwrap_or(median);
    let p75 = prof.p75_price.unwrap_or(median);
    let iqr = (p75 - p25).max(Decimal::ZERO);

    let penny = Decimal::new(1, 2);
    let (normal_low, normal_high) = if iqr > Decimal::ZERO {
        let low = (p25 - threshold.low_iqr_multiplier * iqr)
            .max(penny)
            .round_dp(2);
        let high = (p75 + threshold.high_iqr_multiplier * iqr).round_dp(2);
        (low, high)
    } else {
        let low = (median * (Decimal::ONE - threshold.fallback_pct_low))
            .max(penny)
            .round_dp(2);
        let high = (median * (Decimal::ONE + threshold.fallback_pct_high)).round_dp(2);
        (low, high)
    };

    let severe_high_bound = normal_high
        .max((median * threshold.severe_high_ratio).round_dp(2));
    let severe_low_bound = normal_low
        .min((median * threshold.severe_low_ratio).max(penny).round_dp(2));

    let ratio_to_median = if median > Decimal::ZERO {
        (entered_price / median).to_f64()
    } else {
        None
    };

    let obs_type =
        ObservationType::from_str(&prof.observation_type).unwrap_or(ObservationType::SubmittedBid);
    let tier = MatchTier::from_str(&prof.match_tier).unwrap_or(MatchTier::SkuGrade);
    let tier_note = if tier == MatchTier::CategoryGrade {
        " (broad OEM + grade reference)"
    } else {
        ""
    };
    let range_desc = format!(
        "typical range {}–{}, median {} across {} {}{}",
        fmt_usd(p25),
        fmt_usd(p75),
        fmt_usd(median),
        prof.observation_count,
        obs_type.human_plural(),
        tier_note,
    );

    if entered_price >= severe_high_bound {
        let mult_note = ratio_to_median
            .map(|r| format!("{r:.1}x above the median"))
            .unwrap_or_else(|| "far above the historical range".to_string());
        return PriceCheckEvaluation {
            severity: PriceWarningSeverity::SevereHigh,
            normal_low: Some(normal_low),
            normal_high: Some(normal_high),
            ratio_to_median,
            message: Some(format!(
                "Possible typo: {} is {} ({}). Double-check for an extra digit or decimal error.",
                fmt_usd(entered_price),
                mult_note,
                range_desc,
            )),
        };
    }

    if entered_price <= severe_low_bound {
        return PriceCheckEvaluation {
            severity: PriceWarningSeverity::SevereLow,
            normal_low: Some(normal_low),
            normal_high: Some(normal_high),
            ratio_to_median,
            message: Some(format!(
                "Possible typo: {} is far below normal ({}). Double-check for a missing zero or decimal error.",
                fmt_usd(entered_price),
                range_desc,
            )),
        };
    }

    if entered_price > normal_high {
        return PriceCheckEvaluation {
            severity: PriceWarningSeverity::AboveRange,
            normal_low: Some(normal_low),
            normal_high: Some(normal_high),
            ratio_to_median,
            message: Some(format!(
                "{} is above the expected range ({}). Please review before submitting.",
                fmt_usd(entered_price),
                range_desc,
            )),
        };
    }

    if entered_price < normal_low {
        return PriceCheckEvaluation {
            severity: PriceWarningSeverity::BelowRange,
            normal_low: Some(normal_low),
            normal_high: Some(normal_high),
            ratio_to_median,
            message: Some(format!(
                "{} is below the expected range ({}). Please review before submitting.",
                fmt_usd(entered_price),
                range_desc,
            )),
        };
    }

    PriceCheckEvaluation {
        severity: PriceWarningSeverity::None,
        normal_low: Some(normal_low),
        normal_high: Some(normal_high),
        ratio_to_median,
        message: None,
    }
}
