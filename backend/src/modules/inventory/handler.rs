use axum::extract::State;
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath, ApiQuery};
use crate::api::response::{ok, paginated};
use crate::api::AppState;
use crate::modules::auth::{AuthenticatedUser, ClientContext, RequireAdmin};
use crate::shared::{ApiResponse, AppResult, PaginatedResponse};

use super::dto::{
    InventoryFacetsResponse, InventoryItemDetailResponse, InventoryItemResponse,
    ListInventoryItemsQuery, UpdateInventoryItemRequest,
};
use super::service;

/// Search, filter, sort, and paginate inventory items for an auction (role & access scoped).
#[utoipa::path(
    get,
    path = "/api/v1/auctions/{id}/items",
    tag = "inventory",
    params(("id" = Uuid, Path, description = "Auction UUID")),
    responses(
        (status = 200, description = "Paginated auction inventory items"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Not authorized for this auction", body = crate::shared::ErrorResponse),
        (status = 404, description = "Auction not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_auction_items(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath(auction_id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<ListInventoryItemsQuery>,
) -> AppResult<PaginatedResponse<InventoryItemResponse>> {
    let (items, meta) = service::list_auction_items(&state, &auth, auction_id, query).await?;
    Ok(paginated(items, meta))
}

/// Fetch distinct filter facets (grades, categories, conditions, batches) for an auction's inventory.
#[utoipa::path(
    get,
    path = "/api/v1/auctions/{id}/items/facets",
    tag = "inventory",
    params(("id" = Uuid, Path, description = "Auction UUID")),
    responses(
        (status = 200, description = "Inventory filter facets", body = InventoryFacetsResponse),
        (status = 403, description = "Not authorized for this auction", body = crate::shared::ErrorResponse)
    )
)]
pub async fn get_inventory_facets(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath(auction_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<InventoryFacetsResponse>> {
    let facets = service::get_inventory_facets(&state, &auth, auction_id).await?;
    Ok(ok(facets))
}

/// Retrieve full details and custom attributes for a single inventory item (role & access scoped).
#[utoipa::path(
    get,
    path = "/api/v1/items/{id}",
    tag = "inventory",
    params(("id" = Uuid, Path, description = "Auction item UUID")),
    responses(
        (status = 200, description = "Inventory item detail", body = InventoryItemDetailResponse),
        (status = 403, description = "Not authorized for this item", body = crate::shared::ErrorResponse),
        (status = 404, description = "Item not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn get_item(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath(item_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<InventoryItemDetailResponse>> {
    let detail = service::get_item_detail(&state, &auth, item_id).await?;
    Ok(ok(detail))
}

/// Update an inventory item's fields, availability status, or attributes (admin only).
#[utoipa::path(
    patch,
    path = "/api/v1/items/{id}",
    tag = "inventory",
    params(("id" = Uuid, Path, description = "Auction item UUID")),
    request_body = UpdateInventoryItemRequest,
    responses(
        (status = 200, description = "Inventory item updated", body = InventoryItemDetailResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error or auction archived", body = crate::shared::ErrorResponse)
    )
)]
pub async fn update_item(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(item_id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateInventoryItemRequest>,
) -> AppResult<ApiResponse<InventoryItemDetailResponse>> {
    let detail = service::update_item(&state, &ctx, &admin, item_id, payload).await?;
    Ok(ok(detail))
}
