use axum::extract::State;
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath, ApiQuery};
use crate::api::response::{ok, paginated};
use crate::api::AppState;
use crate::modules::auth::{AuthenticatedUser, ClientContext, RequireAdmin};
use crate::shared::{ApiResponse, AppResult, PaginatedResponse};

use super::dto::{
    ExcludeObservationRequest, ListPriceProfilesQuery, PriceObservationResponse,
    PriceProfileResponse, PriceRangeSummaryDto, PricingThresholdResponse,
    RecalculateProfilesResponse, UpdatePricingThresholdRequest, ValidatePricesRequest,
    ValidatePricesResponse,
};
use super::service;

/// Batch-validate candidate unit offer prices against learned historical ranges (authenticated).
#[utoipa::path(
    post,
    path = "/api/v1/pricing/validate",
    tag = "pricing",
    request_body = ValidatePricesRequest,
    responses((status = 200, description = "Statistical price validation outcomes", body = ValidatePricesResponse))
)]
pub async fn validate_prices(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    ApiJson(payload): ApiJson<ValidatePricesRequest>,
) -> AppResult<ApiResponse<ValidatePricesResponse>> {
    let data = service::validate_prices(&state, payload).await?;
    Ok(ok(data))
}

/// Fetch anonymized learned price range for a single listing (authenticated).
#[utoipa::path(
    get,
    path = "/api/v1/pricing/items/{auction_item_id}",
    tag = "pricing",
    params(("auction_item_id" = Uuid, Path, description = "Auction Item ID")),
    responses((status = 200, description = "Historical price reference if sufficient observations exist", body = Option<PriceRangeSummaryDto>))
)]
pub async fn get_item_price_reference(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    ApiPath(auction_item_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Option<PriceRangeSummaryDto>>> {
    let data = service::get_item_price_reference(&state, auction_item_id).await?;
    Ok(ok(data))
}

/// Fetch active price guard threshold configuration and corpus counts (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/pricing/thresholds",
    tag = "pricing",
    responses((status = 200, description = "Active statistical price guard thresholds", body = PricingThresholdResponse))
)]
pub async fn get_thresholds(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
) -> AppResult<ApiResponse<PricingThresholdResponse>> {
    let data = service::get_threshold_settings(&state).await?;
    Ok(ok(data))
}

/// Update active statistical price guard thresholds (admin only).
#[utoipa::path(
    put,
    path = "/api/v1/pricing/thresholds",
    tag = "pricing",
    request_body = UpdatePricingThresholdRequest,
    responses((status = 200, description = "Updated price guard thresholds", body = PricingThresholdResponse))
)]
pub async fn update_thresholds(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiJson(payload): ApiJson<UpdatePricingThresholdRequest>,
) -> AppResult<ApiResponse<PricingThresholdResponse>> {
    let data = service::update_threshold_settings(&state, &ctx, &admin, payload).await?;
    Ok(ok(data))
}

/// List learned historical price profiles across SKUs, models, and OEM grades (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/pricing/profiles",
    tag = "pricing",
    params(ListPriceProfilesQuery),
    responses((status = 200, description = "Paginated learned price profiles", body = [PriceProfileResponse]))
)]
pub async fn list_profiles(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiQuery(query): ApiQuery<ListPriceProfilesQuery>,
) -> AppResult<PaginatedResponse<PriceProfileResponse>> {
    let (items, meta) = service::list_price_profiles(&state, query).await?;
    Ok(paginated(items, meta))
}

/// Backfill & recalculate all learned price ranges from historical bids and matched wins (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/pricing/recalculate",
    tag = "pricing",
    responses((status = 200, description = "Profiles recalculated", body = RecalculateProfilesResponse))
)]
pub async fn recalculate_profiles(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
) -> AppResult<ApiResponse<RecalculateProfilesResponse>> {
    let data = service::recalculate_all_profiles(&state, &ctx, &admin).await?;
    Ok(ok(data))
}

/// Inspect individual historical observations backing a learned price profile (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/pricing/profiles/{id}/observations",
    tag = "pricing",
    params(("id" = Uuid, Path, description = "Price Profile ID")),
    responses((status = 200, description = "Historical observations for profile", body = [PriceObservationResponse]))
)]
pub async fn list_profile_observations(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<PriceObservationResponse>>> {
    let data = service::list_profile_observations(&state, id).await?;
    Ok(ok(data))
}

/// Exclude or restore an anomalous observation from statistical learning (admin only).
#[utoipa::path(
    patch,
    path = "/api/v1/pricing/observations/{id}/exclude",
    tag = "pricing",
    params(("id" = Uuid, Path, description = "Price Observation ID")),
    request_body = ExcludeObservationRequest,
    responses((status = 200, description = "Observation updated", body = PriceObservationResponse))
)]
pub async fn exclude_observation(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<ExcludeObservationRequest>,
) -> AppResult<ApiResponse<PriceObservationResponse>> {
    let data = service::exclude_observation(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(data))
}
