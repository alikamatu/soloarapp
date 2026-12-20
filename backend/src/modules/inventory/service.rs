use std::collections::BTreeMap;
use std::str::FromStr;

use serde_json::json;
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database;
use crate::modules::auctions::{
    repository as auctions_repo, AuctionAccessScope, AuctionStatus,
};
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::modules::imports::parser::{parse_non_negative_price, sanitize_cell_text};
use crate::shared::{AppError, AppResult, FieldError, PaginationMeta};

use super::dto::{
    InventoryBatchFacet, InventoryFacetsResponse, InventoryItemDetailResponse,
    InventoryItemResponse, ListInventoryItemsQuery, UpdateInventoryItemRequest,
};
use super::model::{InventoryItemRow, ItemAvailabilityStatus};
use super::repository;

fn row_to_item_response(row: InventoryItemRow) -> AppResult<InventoryItemResponse> {
    let availability_status = ItemAvailabilityStatus::from_str(&row.availability_status)
        .map_err(|err| AppError::internal(format!("invalid item status in database: {err}")))?;

    Ok(InventoryItemResponse {
        id: row.id,
        auction_id: row.auction_id,
        auction_title: row.auction_title,
        auction_batch_id: row.auction_batch_id,
        batch_name: row.batch_name,
        import_id: row.import_id,
        source_item_id: row.source_item_id,
        source_row_number: row.source_row_number,
        model: row.model,
        category: row.category,
        grade: row.grade,
        condition: row.condition,
        description: row.description,
        quantity: row.quantity,
        reference_price: row.reference_price.map(|d| d.to_string()),
        availability_status,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

async fn ensure_user_can_view_auction(
    state: &AppState,
    auth: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<()> {
    let auction = auctions_repo::find_auction_by_id(&state.db, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    if auth.is_admin() {
        return Ok(());
    }

    let status = AuctionStatus::from_str(&auction.status)
        .map_err(|err| AppError::internal(format!("invalid auction status: {err}")))?;
    if !matches!(status, AuctionStatus::Published | AuctionStatus::Closed) {
        return Err(AppError::forbidden(
            "You do not have permission to view inventory for this auction",
        ));
    }

    let scope = AuctionAccessScope::from_str(&auction.access_scope)
        .map_err(|err| AppError::internal(format!("invalid access scope: {err}")))?;
    if scope == AuctionAccessScope::SelectedCustomers {
        let allowed =
            auctions_repo::customer_has_access(&state.db, auction_id, auth.user_id).await?;
        if !allowed {
            return Err(AppError::forbidden(
                "You are not authorized to access this private auction",
            ));
        }
    }

    Ok(())
}

/// Paginated, searchable, filterable inventory listing for an auction (role & access scoped).
pub async fn list_auction_items(
    state: &AppState,
    auth: &AuthenticatedUser,
    auction_id: Uuid,
    query: ListInventoryItemsQuery,
) -> AppResult<(Vec<InventoryItemResponse>, PaginationMeta)> {
    ensure_user_can_view_auction(state, auth, auction_id).await?;

    let pagination = query.pagination();
    let (rows, total) =
        repository::list_auction_items(&state.db, auction_id, auth, &query, &pagination).await?;
    let items = rows
        .into_iter()
        .map(row_to_item_response)
        .collect::<AppResult<Vec<_>>>()?;

    let meta = PaginationMeta::new(pagination.page(), pagination.per_page(), total);
    Ok((items, meta))
}

/// Dynamic filter facets (grades, categories, conditions, batches) for an auction's inventory.
pub async fn get_inventory_facets(
    state: &AppState,
    auth: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<InventoryFacetsResponse> {
    ensure_user_can_view_auction(state, auth, auction_id).await?;
    let customer_only = auth.is_customer();

    let grades =
        repository::fetch_distinct_column_values(&state.db, auction_id, "grade", customer_only)
            .await?;
    let categories =
        repository::fetch_distinct_column_values(&state.db, auction_id, "category", customer_only)
            .await?;
    let conditions =
        repository::fetch_distinct_column_values(&state.db, auction_id, "condition", customer_only)
            .await?;
    let batch_rows =
        repository::fetch_batch_facets(&state.db, auction_id, customer_only).await?;

    let batches = batch_rows
        .into_iter()
        .map(|b| InventoryBatchFacet {
            id: b.id,
            batch_name: b.batch_name,
            status: b.status,
            item_count: b.item_count,
        })
        .collect();

    Ok(InventoryFacetsResponse {
        grades,
        categories,
        conditions,
        batches,
    })
}

/// Full item details including `item_attributes` (and `raw_row_data` for admins).
pub async fn get_item_detail(
    state: &AppState,
    auth: &AuthenticatedUser,
    item_id: Uuid,
) -> AppResult<InventoryItemDetailResponse> {
    let row = repository::find_item_by_id(&state.db, item_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction item was not found"))?;

    if auth.is_customer() {
        if !matches!(row.auction_status.as_str(), "published" | "closed")
            || !matches!(row.batch_status.as_str(), "published" | "closed")
            || !matches!(row.availability_status.as_str(), "published" | "closed")
        {
            return Err(AppError::forbidden(
                "You do not have permission to view this item",
            ));
        }

        if row.auction_access_scope == AuctionAccessScope::SelectedCustomers.as_str() {
            let allowed =
                auctions_repo::customer_has_access(&state.db, row.auction_id, auth.user_id).await?;
            if !allowed {
                return Err(AppError::forbidden(
                    "You are not authorized to access this private auction",
                ));
            }
        }
    }

    let attr_rows = repository::list_item_attributes(&state.db, item_id).await?;
    let mut attributes = BTreeMap::new();
    for attr in attr_rows {
        attributes.insert(attr.attribute_key, attr.attribute_value);
    }

    let raw_row_data = if auth.is_admin() {
        Some(row.raw_row_data.clone())
    } else {
        None
    };

    let item = row_to_item_response(row)?;
    Ok(InventoryItemDetailResponse {
        item,
        attributes,
        raw_row_data,
    })
}

/// Admin-only edit of a persisted inventory item's metadata, availability, or attributes.
pub async fn update_item(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    item_id: Uuid,
    payload: UpdateInventoryItemRequest,
) -> AppResult<InventoryItemDetailResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_item_by_id_for_update(&mut tx, item_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction item was not found"))?;

    if existing.auction_status == AuctionStatus::Archived.as_str() {
        return Err(AppError::validation_fields(
            "Items inside archived auctions cannot be edited",
            vec![FieldError::with_code(
                "status",
                "AUCTION_ARCHIVED",
                "Archived auction inventory is read-only",
            )],
        ));
    }

    let existing_status = ItemAvailabilityStatus::from_str(&existing.availability_status)
        .map_err(|err| AppError::internal(format!("invalid item status: {err}")))?;

    let mut errors = Vec::new();

    let next_model = match payload.model {
        Some(raw) => {
            let cleaned = sanitize_cell_text(&raw, 200);
            (!cleaned.is_empty()).then_some(cleaned)
        }
        None => existing.model.clone(),
    };
    let next_category = match payload.category {
        Some(raw) => {
            let cleaned = sanitize_cell_text(&raw, 120);
            (!cleaned.is_empty()).then_some(cleaned)
        }
        None => existing.category.clone(),
    };
    let next_grade = match payload.grade {
        Some(raw) => {
            let cleaned = sanitize_cell_text(&raw, 64);
            (!cleaned.is_empty()).then_some(cleaned)
        }
        None => existing.grade.clone(),
    };
    let next_condition = match payload.condition {
        Some(raw) => {
            let cleaned = sanitize_cell_text(&raw, 120);
            (!cleaned.is_empty()).then_some(cleaned)
        }
        None => existing.condition.clone(),
    };
    let next_description = match payload.description {
        Some(raw) => {
            let cleaned = sanitize_cell_text(&raw, 2000);
            (!cleaned.is_empty()).then_some(cleaned)
        }
        None => existing.description.clone(),
    };

    let next_quantity = match payload.quantity {
        Some(q) if q > 0 => q,
        Some(_) => {
            errors.push(FieldError::with_code(
                "quantity",
                "INVALID_QUANTITY",
                "Quantity must be at least 1",
            ));
            existing.quantity
        }
        None => existing.quantity,
    };

    let next_price = if payload.clear_reference_price.unwrap_or(false) {
        None
    } else if let Some(raw_price) = payload.reference_price {
        match parse_non_negative_price(&raw_price) {
            Ok(p) => p,
            Err(msg) => {
                errors.push(FieldError::with_code("reference_price", "INVALID_PRICE", msg));
                existing.reference_price
            }
        }
    } else {
        existing.reference_price
    };

    if !errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please review the updated item fields",
            errors,
        ));
    }

    let next_status = payload.availability_status.unwrap_or(existing_status);

    repository::update_item_in_tx(
        &mut tx,
        item_id,
        next_model.as_deref(),
        next_category.as_deref(),
        next_grade.as_deref(),
        next_condition.as_deref(),
        next_description.as_deref(),
        next_quantity,
        next_price,
        next_status,
    )
    .await?;

    if let Some(attr_map) = payload.attributes {
        let cleaned_attrs: Vec<(String, String)> = attr_map
            .into_iter()
            .filter_map(|(k, v)| {
                let ck = sanitize_cell_text(&k, 100);
                let cv = sanitize_cell_text(&v, 500);
                if ck.is_empty() || cv.is_empty() {
                    None
                } else {
                    Some((ck, cv))
                }
            })
            .collect();
        repository::replace_item_attributes_in_tx(&mut tx, item_id, &cleaned_attrs).await?;
    }

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::INVENTORY_ITEM_UPDATED, "auction_item")
            .actor(Some(admin.user_id))
            .entity_id(Some(item_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": existing.auction_id,
                "source_item_id": existing.source_item_id,
                "availability_status": next_status.as_str(),
            })),
    )
    .await?;

    tx.commit().await?;
    get_item_detail(state, admin, item_id).await
}
