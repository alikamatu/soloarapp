use axum::extract::State;
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath, ApiQuery};
use crate::api::response::{created, ok, paginated, Created, NoContent};
use crate::api::AppState;
use crate::modules::auth::{AuthenticatedUser, ClientContext, RequireAdmin};
use crate::shared::{ApiResponse, AppResult, PaginatedResponse};

use super::analytics::{
    self, AdminDashboardAnalyticsResponse, DashboardAnalyticsQuery,
};
use super::dto::{
    AuctionAccessControlResponse, AuctionBatchResponse, AuctionDashboardSummaryResponse,
    AuctionDetailResponse, AuctionLifecycleOutcomeResponse, AuctionResponse, CreateAuctionRequest,
    CreateBatchRequest, ListAuctionsQuery, PublishAuctionRequest, UpdateAuctionAccessRequest,
    UpdateAuctionRequest, UpdateBatchRequest,
};
use super::service;

/// List paginated auctions scoped by caller role (admin sees all; customer sees authorized published/closed).
#[utoipa::path(
    get,
    path = "/api/v1/auctions",
    tag = "auctions",
    responses(
        (status = 200, description = "Paginated auction list"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_auctions(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiQuery(query): ApiQuery<ListAuctionsQuery>,
) -> AppResult<PaginatedResponse<AuctionResponse>> {
    let (items, meta) = service::list_auctions(&state, &auth, query).await?;
    Ok(paginated(items, meta))
}

/// Live administrator auction dashboard summary (counts, closing soon, draft queue, recent audit trail).
#[utoipa::path(
    get,
    path = "/api/v1/auctions/summary",
    tag = "auctions",
    responses(
        (status = 200, description = "Administrator dashboard summary", body = AuctionDashboardSummaryResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse)
    )
)]
pub async fn dashboard_summary(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
) -> AppResult<ApiResponse<AuctionDashboardSummaryResponse>> {
    let summary = service::get_dashboard_summary(&state).await?;
    Ok(ok(summary))
}

/// Executive operational, financial, margin, coverage, and demand analytics (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/auctions/analytics",
    tag = "auctions",
    params(DashboardAnalyticsQuery),
    responses(
        (status = 200, description = "Administrator dashboard analytics", body = AdminDashboardAnalyticsResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse)
    )
)]
pub async fn dashboard_analytics(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiQuery(query): ApiQuery<DashboardAnalyticsQuery>,
) -> AppResult<ApiResponse<AdminDashboardAnalyticsResponse>> {
    let data = analytics::get_admin_dashboard_analytics(&state, query).await?;
    Ok(ok(data))
}

/// Create a new draft auction event (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/auctions",
    tag = "auctions",
    request_body = CreateAuctionRequest,
    responses(
        (status = 201, description = "Draft auction created", body = AuctionDetailResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn create_auction(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiJson(payload): ApiJson<CreateAuctionRequest>,
) -> AppResult<Created<AuctionDetailResponse>> {
    let detail = service::create_auction(&state, &ctx, &admin, payload).await?;
    Ok(created(detail))
}

/// Inspect auction details, batches, and (for admins) customer access grants.
#[utoipa::path(
    get,
    path = "/api/v1/auctions/{id}",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    responses(
        (status = 200, description = "Auction detail", body = AuctionDetailResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Not authorized for this auction", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn get_auction(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AuctionDetailResponse>> {
    let detail = service::get_auction_detail(&state, &auth, id).await?;
    Ok(ok(detail))
}

/// Update auction details, schedule, or access scope (admin only; blocked when archived).
#[utoipa::path(
    patch,
    path = "/api/v1/auctions/{id}",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    request_body = UpdateAuctionRequest,
    responses(
        (status = 200, description = "Auction updated", body = AuctionDetailResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error or auction archived", body = crate::shared::ErrorResponse)
    )
)]
pub async fn update_auction(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateAuctionRequest>,
) -> AppResult<ApiResponse<AuctionDetailResponse>> {
    let detail = service::update_auction(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(detail))
}

/// Delete an empty draft auction (admin only).
#[utoipa::path(
    delete,
    path = "/api/v1/auctions/{id}",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    responses(
        (status = 204, description = "Draft auction deleted"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Auction is not an empty draft", body = crate::shared::ErrorResponse)
    )
)]
pub async fn delete_auction(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<NoContent> {
    service::delete_auction(&state, &ctx, &admin, id).await?;
    Ok(NoContent)
}

/// Publish a draft auction and optionally publish its open batches and draft items (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/auctions/{id}/publish",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    request_body = PublishAuctionRequest,
    responses(
        (status = 200, description = "Auction published", body = AuctionLifecycleOutcomeResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Invalid status transition or missing customers", body = crate::shared::ErrorResponse)
    )
)]
pub async fn publish_auction(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<PublishAuctionRequest>,
) -> AppResult<ApiResponse<AuctionLifecycleOutcomeResponse>> {
    let outcome = service::publish_auction(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(outcome))
}

/// Close a published auction, close open batches/items, and lock submitted bids (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/auctions/{id}/close",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    responses(
        (status = 200, description = "Auction closed", body = AuctionLifecycleOutcomeResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Invalid status transition", body = crate::shared::ErrorResponse)
    )
)]
pub async fn close_auction(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AuctionLifecycleOutcomeResponse>> {
    let outcome = service::close_auction(&state, &ctx, &admin, id).await?;
    Ok(ok(outcome))
}

/// Archive a closed auction or unused draft and cascade batches to archived (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/auctions/{id}/archive",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    responses(
        (status = 200, description = "Auction archived", body = AuctionLifecycleOutcomeResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Must close published auction before archiving", body = crate::shared::ErrorResponse)
    )
)]
pub async fn archive_auction(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AuctionLifecycleOutcomeResponse>> {
    let outcome = service::archive_auction(&state, &ctx, &admin, id).await?;
    Ok(ok(outcome))
}

/// List batches for an auction (respecting customer visibility rules).
#[utoipa::path(
    get,
    path = "/api/v1/auctions/{id}/batches",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    responses(
        (status = 200, description = "Auction batches", body = [AuctionBatchResponse]),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_batches(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<AuctionBatchResponse>>> {
    let batches = service::list_batches(&state, &auth, id).await?;
    Ok(ok(batches))
}

/// Create a daily/separate batch inside a draft or published auction (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/auctions/{id}/batches",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    request_body = CreateBatchRequest,
    responses(
        (status = 201, description = "Batch created", body = AuctionBatchResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn create_batch(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<CreateBatchRequest>,
) -> AppResult<Created<AuctionBatchResponse>> {
    let batch = service::create_batch(&state, &ctx, &admin, id, payload).await?;
    Ok(created(batch))
}

/// Update batch metadata or toggle `draft` <-> `ready_for_review` (admin only).
#[utoipa::path(
    patch,
    path = "/api/v1/auctions/{id}/batches/{batch_id}",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID"),
        ("batch_id" = Uuid, Path, description = "Batch UUID")
    ),
    request_body = UpdateBatchRequest,
    responses(
        (status = 200, description = "Batch updated", body = AuctionBatchResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction or batch not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn update_batch(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath((id, batch_id)): ApiPath<(Uuid, Uuid)>,
    ApiJson(payload): ApiJson<UpdateBatchRequest>,
) -> AppResult<ApiResponse<AuctionBatchResponse>> {
    let batch = service::update_batch(&state, &ctx, &admin, id, batch_id, payload).await?;
    Ok(ok(batch))
}

/// Publish a single daily batch inside an already-published auction (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/auctions/{id}/batches/{batch_id}/publish",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID"),
        ("batch_id" = Uuid, Path, description = "Batch UUID")
    ),
    responses(
        (status = 200, description = "Batch published", body = AuctionBatchResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction or batch not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Parent auction not published or invalid transition", body = crate::shared::ErrorResponse)
    )
)]
pub async fn publish_batch(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath((id, batch_id)): ApiPath<(Uuid, Uuid)>,
) -> AppResult<ApiResponse<AuctionBatchResponse>> {
    let batch = service::publish_batch(&state, &ctx, &admin, id, batch_id).await?;
    Ok(ok(batch))
}

/// Close a single published batch and its published items (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/auctions/{id}/batches/{batch_id}/close",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID"),
        ("batch_id" = Uuid, Path, description = "Batch UUID")
    ),
    responses(
        (status = 200, description = "Batch closed", body = AuctionBatchResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction or batch not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Invalid transition", body = crate::shared::ErrorResponse)
    )
)]
pub async fn close_batch(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath((id, batch_id)): ApiPath<(Uuid, Uuid)>,
) -> AppResult<ApiResponse<AuctionBatchResponse>> {
    let batch = service::close_batch(&state, &ctx, &admin, id, batch_id).await?;
    Ok(ok(batch))
}

/// Delete an empty draft batch (admin only).
#[utoipa::path(
    delete,
    path = "/api/v1/auctions/{id}/batches/{batch_id}",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID"),
        ("batch_id" = Uuid, Path, description = "Batch UUID")
    ),
    responses(
        (status = 204, description = "Draft batch deleted"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction or batch not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Batch is not an empty draft", body = crate::shared::ErrorResponse)
    )
)]
pub async fn delete_batch(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath((id, batch_id)): ApiPath<(Uuid, Uuid)>,
) -> AppResult<NoContent> {
    service::delete_batch(&state, &ctx, &admin, id, batch_id).await?;
    Ok(NoContent)
}

/// Inspect auction publication access scope and assigned customers (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/auctions/{id}/access",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    responses(
        (status = 200, description = "Auction access control list", body = AuctionAccessControlResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn get_auction_access(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AuctionAccessControlResponse>> {
    let access = service::get_auction_access(&state, id).await?;
    Ok(ok(access))
}

/// Update auction publication scope and replace assigned customers atomically (admin only).
#[utoipa::path(
    put,
    path = "/api/v1/auctions/{id}/access",
    tag = "auctions",
    params(
        ("id" = Uuid, Path, description = "Auction UUID")
    ),
    request_body = UpdateAuctionAccessRequest,
    responses(
        (status = 200, description = "Auction access updated", body = AuctionAccessControlResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn update_auction_access(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateAuctionAccessRequest>,
) -> AppResult<ApiResponse<AuctionAccessControlResponse>> {
    let access = service::update_auction_access(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(access))
}
