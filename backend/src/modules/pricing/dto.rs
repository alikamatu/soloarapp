use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::model::{MatchTier, ObservationType, PriceWarningSeverity};

/// Single entry submitted to `POST /api/v1/pricing/validate`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ValidatePriceEntryInput {
    pub auction_item_id: Uuid,
    pub unit_offer_price: String,
}

/// Batch price validation request (`POST /api/v1/pricing/validate`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ValidatePricesRequest {
    pub entries: Vec<ValidatePriceEntryInput>,
}

/// Anonymized historical price range reference returned to customers and admins.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PriceRangeSummaryDto {
    pub match_tier: MatchTier,
    pub match_tier_label: String,
    pub display_label: String,
    pub observation_type: ObservationType,
    pub observation_count: i32,
    pub min_price: String,
    pub p25_price: String,
    pub median_price: String,
    pub p75_price: String,
    pub max_price: String,
    pub avg_price: String,
    pub normal_low: Option<String>,
    pub normal_high: Option<String>,
    pub most_recent_observation_at: Option<DateTime<Utc>>,
}

/// Validation outcome for one listing's entered unit price.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PriceValidationItemResponse {
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub entered_price: String,
    pub severity: PriceWarningSeverity,
    pub is_warning: bool,
    pub is_severe: bool,
    pub message: Option<String>,
    pub reference: Option<PriceRangeSummaryDto>,
}

/// Batch validation response returned by `POST /api/v1/pricing/validate`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ValidatePricesResponse {
    pub guard_enabled: bool,
    pub warning_count: usize,
    pub severe_count: usize,
    pub items: Vec<PriceValidationItemResponse>,
}

/// Active price guard threshold configuration returned by `GET/PUT /api/v1/pricing/thresholds`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PricingThresholdResponse {
    pub id: Uuid,
    pub name: String,
    pub is_enabled: bool,
    pub observation_type: ObservationType,
    pub min_sample_size: i32,
    pub low_iqr_multiplier: String,
    pub high_iqr_multiplier: String,
    pub fallback_pct_low: String,
    pub fallback_pct_high: String,
    pub severe_low_ratio: String,
    pub severe_high_ratio: String,
    pub total_profiles: i64,
    pub total_observations: i64,
    pub updated_at: DateTime<Utc>,
}

/// Admin payload to tune the deterministic statistical price guard.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpdatePricingThresholdRequest {
    pub is_enabled: bool,
    pub min_sample_size: i32,
    pub low_iqr_multiplier: String,
    pub high_iqr_multiplier: String,
    pub fallback_pct_low: String,
    pub fallback_pct_high: String,
    pub severe_low_ratio: String,
    pub severe_high_ratio: String,
}

/// Query parameters for admin learned price profiles listing.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct ListPriceProfilesQuery {
    pub search: Option<String>,
    pub match_tier: Option<String>,
    pub observation_type: Option<String>,
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

/// Single learned statistical price profile for admin inspection.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PriceProfileResponse {
    pub id: Uuid,
    pub match_tier: MatchTier,
    pub match_tier_label: String,
    pub comparable_key: String,
    pub display_label: String,
    pub sku: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub observation_type: ObservationType,
    pub observation_count: i32,
    pub min_price: Option<String>,
    pub p25_price: Option<String>,
    pub median_price: Option<String>,
    pub p75_price: Option<String>,
    pub max_price: Option<String>,
    pub avg_price: Option<String>,
    pub most_recent_observation_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

/// Outcome returned by `POST /api/v1/pricing/recalculate`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RecalculateProfilesResponse {
    pub observations_synced: i64,
    pub profiles_updated: i64,
    pub recalculated_at: DateTime<Utc>,
}

/// Individual historical observation row shown when an admin inspects a learned price profile.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PriceObservationResponse {
    pub id: Uuid,
    pub auction_item_id: Option<Uuid>,
    pub match_tier: MatchTier,
    pub comparable_key: String,
    pub sku: Option<String>,
    pub model: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub observation_type: ObservationType,
    pub price: String,
    pub observed_at: DateTime<Utc>,
    pub source_reference: Option<String>,
    pub is_excluded: bool,
    pub exclusion_reason: Option<String>,
}

/// Payload to exclude or restore an anomalous observation from statistical learning.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ExcludeObservationRequest {
    pub is_excluded: bool,
    pub reason: Option<String>,
}
