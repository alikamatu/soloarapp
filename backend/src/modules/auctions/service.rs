use std::collections::BTreeSet;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::service::sanitize_text;
use crate::modules::auth::{AuthenticatedUser, ClientContext, UserStatus};
use crate::modules::users::dto::UserActivityResponse;
use crate::shared::{AppError, AppResult, FieldError, PaginationMeta};

use super::dto::{
    AuctionAccessControlResponse, AuctionBatchResponse, AuctionCustomerAccessResponse,
    AuctionDashboardStats, AuctionDashboardSummaryResponse, AuctionDetailResponse,
    AuctionLifecycleOutcomeResponse, AuctionResponse, CreateAuctionRequest, CreateBatchRequest,
    ListAuctionsQuery, PublishAuctionRequest, UpdateAuctionAccessRequest, UpdateAuctionRequest,
    UpdateBatchRequest,
};
use super::model::{
    AuctionAccessScope, AuctionBatchRow, AuctionCustomerAccessRow, AuctionRow, AuctionStatus,
    BatchStatus,
};
use super::repository;

/// Normalize and validate an optional auction reference code (`A-Z`, `0-9`, `.`, `_`, `-`, 2–64 chars).
pub fn normalize_and_validate_reference_code(raw: &str) -> Result<String, FieldError> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase();

    if cleaned.len() < 2 {
        return Err(FieldError::with_code(
            "reference_code",
            "TOO_SHORT",
            "Reference code must be at least 2 characters",
        ));
    }
    if cleaned.len() > 64 {
        return Err(FieldError::with_code(
            "reference_code",
            "TOO_LONG",
            "Reference code must be at most 64 characters",
        ));
    }
    if !cleaned
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(FieldError::with_code(
            "reference_code",
            "INVALID_REFERENCE_CODE",
            "Reference code may contain only letters, numbers, '-', '_', and '.'",
        ));
    }

    Ok(cleaned)
}

/// Validate a configured auction timezone string (e.g., `UTC`, `America/New_York`).
pub fn normalize_and_validate_timezone(raw: &str) -> Result<String, FieldError> {
    let cleaned = raw.trim().to_string();
    if cleaned.is_empty() {
        return Ok("UTC".to_string());
    }
    if cleaned.len() > 64
        || !cleaned
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
    {
        return Err(FieldError::with_code(
            "timezone",
            "INVALID_TIMEZONE",
            "Enter a valid IANA timezone (e.g., UTC or America/New_York)",
        ));
    }
    Ok(cleaned)
}

/// Validate that `closes_at` is strictly after `opens_at` when both are provided.
pub fn validate_auction_window(
    opens_at: Option<DateTime<Utc>>,
    closes_at: Option<DateTime<Utc>>,
) -> Result<(), FieldError> {
    if let (Some(opens), Some(closes)) = (opens_at, closes_at) {
        if closes <= opens {
            return Err(FieldError::with_code(
                "closes_at",
                "INVALID_WINDOW",
                "Closing date/time must be after the opening date/time",
            ));
        }
    }
    Ok(())
}

fn sanitize_multiline_text(input: &str, max_len: usize) -> String {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect::<String>()
        .trim()
        .to_string();

    cleaned.chars().take(max_len).collect()
}

fn row_to_auction_response(row: AuctionRow) -> AppResult<AuctionResponse> {
    let status = AuctionStatus::from_str(&row.status)
        .map_err(|err| AppError::internal(format!("invalid auction status in database: {err}")))?;
    let access_scope = AuctionAccessScope::from_str(&row.access_scope)
        .map_err(|err| AppError::internal(format!("invalid access_scope in database: {err}")))?;

    Ok(AuctionResponse {
        id: row.id,
        title: row.title,
        reference_code: row.reference_code,
        description: row.description,
        status,
        access_scope,
        timezone: row.timezone,
        opens_at: row.opens_at,
        closes_at: row.closes_at,
        published_at: row.published_at,
        closed_at: row.closed_at,
        archived_at: row.archived_at,
        created_by_email: row.created_by_email,
        created_at: row.created_at,
        updated_at: row.updated_at,
        batch_count: row.batch_count,
        published_batch_count: row.published_batch_count,
        item_count: row.item_count,
        published_item_count: row.published_item_count,
        bid_count: row.bid_count,
        selected_customer_count: row.selected_customer_count,
    })
}

fn row_to_batch_response(row: AuctionBatchRow) -> AppResult<AuctionBatchResponse> {
    let status = BatchStatus::from_str(&row.status)
        .map_err(|err| AppError::internal(format!("invalid batch status in database: {err}")))?;

    Ok(AuctionBatchResponse {
        id: row.id,
        auction_id: row.auction_id,
        batch_name: row.batch_name,
        batch_date: row.batch_date,
        status,
        published_at: row.published_at,
        created_by_email: row.created_by_email,
        created_at: row.created_at,
        updated_at: row.updated_at,
        item_count: row.item_count,
        published_item_count: row.published_item_count,
        import_count: row.import_count,
    })
}

fn row_to_access_response(
    row: AuctionCustomerAccessRow,
) -> AppResult<AuctionCustomerAccessResponse> {
    let status = UserStatus::from_str(&row.status)
        .map_err(|err| AppError::internal(format!("invalid user status in database: {err}")))?;

    Ok(AuctionCustomerAccessResponse {
        customer_id: row.customer_id,
        username: row.username,
        email: row.email,
        full_name: row.full_name,
        company_name: row.company_name,
        status,
        granted_by_email: row.granted_by_email,
        granted_at: row.granted_at,
    })
}

async fn ensure_customer_can_view_auction(
    state: &AppState,
    auth: &AuthenticatedUser,
    auction: &AuctionResponse,
) -> AppResult<()> {
    if auth.is_admin() {
        return Ok(());
    }

    if !matches!(
        auction.status,
        AuctionStatus::Published | AuctionStatus::Closed
    ) {
        return Err(AppError::forbidden(
            "You do not have permission to view this auction",
        ));
    }

    if auction.access_scope == AuctionAccessScope::SelectedCustomers {
        let allowed =
            repository::customer_has_access(&state.db, auction.id, auth.user_id).await?;
        if !allowed {
            return Err(AppError::forbidden(
                "You are not authorized to access this private auction",
            ));
        }
    }

    Ok(())
}

fn scrub_auction_for_customer(auction: &mut AuctionResponse) {
    auction.bid_count = 0;
    auction.selected_customer_count = 0;
    auction.created_by_email = None;
}

fn scrub_batch_for_customer(batch: &mut AuctionBatchResponse) {
    batch.created_by_email = None;
    batch.import_count = 0;
}

/// Paginated list of auctions scoped by caller role (admin sees all; customer sees authorized published/closed).
pub async fn list_auctions(
    state: &AppState,
    auth: &AuthenticatedUser,
    query: ListAuctionsQuery,
) -> AppResult<(Vec<AuctionResponse>, PaginationMeta)> {
    let pagination = query.pagination();
    let (rows, total) = repository::list_auctions(&state.db, auth, &query, &pagination).await?;
    let mut items = rows
        .into_iter()
        .map(row_to_auction_response)
        .collect::<AppResult<Vec<_>>>()?;

    if auth.is_customer() {
        for item in &mut items {
            scrub_auction_for_customer(item);
        }
    }

    let meta = PaginationMeta::new(pagination.page(), pagination.per_page(), total);
    Ok((items, meta))
}

/// Live administrator dashboard summary: counts, closing soon, draft queue, recent auctions & audit trail.
pub async fn get_dashboard_summary(state: &AppState) -> AppResult<AuctionDashboardSummaryResponse> {
    let stats_row = repository::fetch_dashboard_stats(&state.db).await?;
    let closing_rows = repository::list_closing_soon_auctions(&state.db, 6).await?;
    let draft_rows = repository::list_draft_queue_auctions(&state.db, 5).await?;
    let recent_rows = repository::list_recent_auctions(&state.db, 6).await?;
    let activity_rows = audit_service::list_recent_activity(&state.db, 12).await?;

    let stats = AuctionDashboardStats {
        total_auctions: u64::try_from(stats_row.total_auctions.max(0)).unwrap_or(0),
        draft_auctions: u64::try_from(stats_row.draft_auctions.max(0)).unwrap_or(0),
        published_auctions: u64::try_from(stats_row.published_auctions.max(0)).unwrap_or(0),
        closed_auctions: u64::try_from(stats_row.closed_auctions.max(0)).unwrap_or(0),
        archived_auctions: u64::try_from(stats_row.archived_auctions.max(0)).unwrap_or(0),
        closing_within_48h: u64::try_from(stats_row.closing_within_48h.max(0)).unwrap_or(0),
        total_batches: u64::try_from(stats_row.total_batches.max(0)).unwrap_or(0),
        draft_batches: u64::try_from(stats_row.draft_batches.max(0)).unwrap_or(0),
        published_batches: u64::try_from(stats_row.published_batches.max(0)).unwrap_or(0),
        total_items: u64::try_from(stats_row.total_items.max(0)).unwrap_or(0),
        published_items: u64::try_from(stats_row.published_items.max(0)).unwrap_or(0),
        total_bids: u64::try_from(stats_row.total_bids.max(0)).unwrap_or(0),
        active_customers: u64::try_from(stats_row.active_customers.max(0)).unwrap_or(0),
        pending_customers: u64::try_from(stats_row.pending_customers.max(0)).unwrap_or(0),
        pending_imports: u64::try_from(stats_row.pending_imports.max(0)).unwrap_or(0),
        failed_imports: u64::try_from(stats_row.failed_imports.max(0)).unwrap_or(0),
    };

    let closing_soon = closing_rows
        .into_iter()
        .map(row_to_auction_response)
        .collect::<AppResult<Vec<_>>>()?;
    let draft_queue = draft_rows
        .into_iter()
        .map(row_to_auction_response)
        .collect::<AppResult<Vec<_>>>()?;
    let recent_auctions = recent_rows
        .into_iter()
        .map(row_to_auction_response)
        .collect::<AppResult<Vec<_>>>()?;
    let recent_activity = activity_rows
        .into_iter()
        .map(|row| UserActivityResponse {
            id: row.id,
            actor_user_id: row.actor_user_id,
            actor_email: row.actor_email,
            actor_full_name: row.actor_full_name,
            action: row.action,
            entity_type: row.entity_type,
            entity_id: row.entity_id,
            ip_address: row.ip_address,
            user_agent: row.user_agent,
            metadata: row.metadata,
            created_at: row.created_at,
        })
        .collect();

    Ok(AuctionDashboardSummaryResponse {
        stats,
        closing_soon,
        draft_queue,
        recent_auctions,
        recent_activity,
    })
}

/// Retrieve full auction details including batches and (for admins) customer access grants.
pub async fn get_auction_detail(
    state: &AppState,
    auth: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<AuctionDetailResponse> {
    let row = repository::find_auction_by_id(&state.db, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let mut auction = row_to_auction_response(row)?;
    ensure_customer_can_view_auction(state, auth, &auction).await?;

    let mut batches = repository::list_batches_for_auction(&state.db, auction_id, auth.is_customer())
        .await?
        .into_iter()
        .map(row_to_batch_response)
        .collect::<AppResult<Vec<_>>>()?;

    let selected_customers = if auth.is_admin() {
        repository::list_auction_customer_access(&state.db, auction_id)
            .await?
            .into_iter()
            .map(row_to_access_response)
            .collect::<AppResult<Vec<_>>>()?
    } else {
        // Never leak internal admin emails, other customers' access list, import counts, or bid counts
        scrub_auction_for_customer(&mut auction);
        for batch in &mut batches {
            scrub_batch_for_customer(batch);
        }
        Vec::new()
    };

    Ok(AuctionDetailResponse {
        auction,
        batches,
        selected_customers,
    })
}

/// Create a new draft auction with optional initial customer grants and optional initial daily batch.
pub async fn create_auction(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    payload: CreateAuctionRequest,
) -> AppResult<AuctionDetailResponse> {
    let mut field_errors = Vec::new();

    let title = sanitize_text(&payload.title, 160);
    if title.chars().count() < 3 {
        field_errors.push(FieldError::with_code(
            "title",
            "TOO_SHORT",
            "Auction title must be at least 3 characters",
        ));
    }

    let reference_code = match payload
        .reference_code
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(raw) => match normalize_and_validate_reference_code(raw) {
            Ok(code) => Some(code),
            Err(err) => {
                field_errors.push(err);
                None
            }
        },
        None => None,
    };

    let description = payload
        .description
        .as_deref()
        .map(|v| sanitize_multiline_text(v, 2000))
        .filter(|v| !v.is_empty());

    let timezone = match normalize_and_validate_timezone(
        payload.timezone.as_deref().unwrap_or("UTC"),
    ) {
        Ok(tz) => tz,
        Err(err) => {
            field_errors.push(err);
            "UTC".to_string()
        }
    };

    if let Err(err) = validate_auction_window(payload.opens_at, payload.closes_at) {
        field_errors.push(err);
    }

    let initial_batch_name = payload
        .initial_batch_name
        .as_deref()
        .map(|v| sanitize_text(v, 120))
        .filter(|v| !v.is_empty());
    if let Some(ref bname) = initial_batch_name {
        if bname.chars().count() < 2 {
            field_errors.push(FieldError::with_code(
                "initial_batch_name",
                "TOO_SHORT",
                "Batch name must be at least 2 characters",
            ));
        }
    }

    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please review the auction fields",
            field_errors,
        ));
    }

    let access_scope = payload.access_scope.unwrap_or_default();
    let unique_customer_ids: Vec<Uuid> = payload
        .customer_ids
        .unwrap_or_default()
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut tx = database::begin_tx(&state.db).await?;

    if let Some(ref code) = reference_code {
        if repository::reference_code_exists_in_tx(&mut tx, code, None).await? {
            return Err(AppError::validation_fields(
                "Reference code is already in use",
                vec![FieldError::with_code(
                    "reference_code",
                    "REFERENCE_CODE_TAKEN",
                    "Another auction already uses this reference code",
                )],
            ));
        }
    }

    if !unique_customer_ids.is_empty() {
        let valid_count =
            repository::count_valid_customer_ids_in_tx(&mut tx, &unique_customer_ids).await?;
        if valid_count != unique_customer_ids.len() as i64 {
            return Err(AppError::validation_fields(
                "One or more selected customer accounts are invalid",
                vec![FieldError::with_code(
                    "customer_ids",
                    "INVALID_CUSTOMERS",
                    "Select valid customer accounts only",
                )],
            ));
        }
    }

    let auction_id = repository::insert_auction(
        &mut tx,
        &title,
        reference_code.as_deref(),
        description.as_deref(),
        access_scope,
        &timezone,
        payload.opens_at,
        payload.closes_at,
        admin.user_id,
    )
    .await?;

    if !unique_customer_ids.is_empty() {
        repository::replace_auction_customer_access(
            &mut tx,
            auction_id,
            &unique_customer_ids,
            admin.user_id,
        )
        .await?;
    }

    let created_batch_id = if let Some(ref batch_name) = initial_batch_name {
        let batch_id = repository::insert_batch(
            &mut tx,
            auction_id,
            batch_name,
            payload.initial_batch_date,
            admin.user_id,
        )
        .await?;
        Some(batch_id)
    } else {
        None
    };

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUCTION_CREATED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "title": title,
                "reference_code": reference_code,
                "access_scope": access_scope.as_str(),
                "timezone": timezone,
                "initial_batch_id": created_batch_id,
                "assigned_customers": unique_customer_ids.len(),
            })),
    )
    .await?;

    tx.commit().await?;

    get_auction_detail(state, admin, auction_id).await
}

/// Update auction details, schedule, or access scope (archived auctions are immutable).
pub async fn update_auction(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    payload: UpdateAuctionRequest,
) -> AppResult<AuctionDetailResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let existing_status = AuctionStatus::from_str(&existing.status)
        .map_err(|err| AppError::internal(format!("invalid auction status in database: {err}")))?;
    let existing_scope = AuctionAccessScope::from_str(&existing.access_scope)
        .map_err(|err| AppError::internal(format!("invalid access_scope in database: {err}")))?;

    if existing_status == AuctionStatus::Archived {
        return Err(AppError::validation_fields(
            "Archived auctions are read-only historical records",
            vec![FieldError::with_code(
                "status",
                "AUCTION_ARCHIVED",
                "Archived auctions cannot be edited",
            )],
        ));
    }

    let mut field_errors = Vec::new();
    let mut changed_fields: Vec<&'static str> = Vec::new();

    let next_title = match payload.title {
        Some(raw) => {
            let cleaned = sanitize_text(&raw, 160);
            if cleaned.chars().count() < 3 {
                field_errors.push(FieldError::with_code(
                    "title",
                    "TOO_SHORT",
                    "Auction title must be at least 3 characters",
                ));
                existing.title.clone()
            } else {
                if cleaned != existing.title {
                    changed_fields.push("title");
                }
                cleaned
            }
        }
        None => existing.title.clone(),
    };

    let next_ref = match payload.reference_code {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                if existing.reference_code.is_some() {
                    changed_fields.push("reference_code");
                }
                None
            } else {
                match normalize_and_validate_reference_code(trimmed) {
                    Ok(code) => {
                        if existing.reference_code.as_deref() != Some(code.as_str()) {
                            changed_fields.push("reference_code");
                        }
                        Some(code)
                    }
                    Err(err) => {
                        field_errors.push(err);
                        existing.reference_code.clone()
                    }
                }
            }
        }
        None => existing.reference_code.clone(),
    };

    let next_desc = match payload.description {
        Some(raw) => {
            let cleaned = sanitize_multiline_text(&raw, 2000);
            let value = if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            };
            if value != existing.description {
                changed_fields.push("description");
            }
            value
        }
        None => existing.description.clone(),
    };

    let next_tz = match payload.timezone {
        Some(raw) => match normalize_and_validate_timezone(&raw) {
            Ok(tz) => {
                if tz != existing.timezone {
                    changed_fields.push("timezone");
                }
                tz
            }
            Err(err) => {
                field_errors.push(err);
                existing.timezone.clone()
            }
        },
        None => existing.timezone.clone(),
    };

    let next_opens_at = if payload.clear_opens_at.unwrap_or(false) {
        if existing.opens_at.is_some() {
            changed_fields.push("opens_at");
        }
        None
    } else if let Some(ts) = payload.opens_at {
        if existing.opens_at != Some(ts) {
            changed_fields.push("opens_at");
        }
        Some(ts)
    } else {
        existing.opens_at
    };

    let next_closes_at = if payload.clear_closes_at.unwrap_or(false) {
        if existing.closes_at.is_some() {
            changed_fields.push("closes_at");
        }
        None
    } else if let Some(ts) = payload.closes_at {
        if existing.closes_at != Some(ts) {
            changed_fields.push("closes_at");
        }
        Some(ts)
    } else {
        existing.closes_at
    };

    if let Err(err) = validate_auction_window(next_opens_at, next_closes_at) {
        field_errors.push(err);
    }

    let next_scope = payload.access_scope.unwrap_or(existing_scope);
    if next_scope != existing_scope {
        if existing_status == AuctionStatus::Published
            && next_scope == AuctionAccessScope::SelectedCustomers
            && existing.selected_customer_count == 0
        {
            field_errors.push(FieldError::with_code(
                "access_scope",
                "CUSTOMERS_REQUIRED",
                "Assign at least one customer in Publication & Access before restricting a live auction",
            ));
        }
        changed_fields.push("access_scope");
    }

    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please review the updated auction fields",
            field_errors,
        ));
    }

    if let Some(ref code) = next_ref {
        if existing.reference_code.as_deref() != Some(code.as_str())
            && repository::reference_code_exists_in_tx(&mut tx, code, Some(auction_id)).await?
        {
            return Err(AppError::validation_fields(
                "Reference code is already in use",
                vec![FieldError::with_code(
                    "reference_code",
                    "REFERENCE_CODE_TAKEN",
                    "Another auction already uses this reference code",
                )],
            ));
        }
    }

    repository::update_auction(
        &mut tx,
        auction_id,
        &next_title,
        next_ref.as_deref(),
        next_desc.as_deref(),
        next_scope,
        &next_tz,
        next_opens_at,
        next_closes_at,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUCTION_UPDATED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "changed_fields": changed_fields })),
    )
    .await?;

    tx.commit().await?;

    get_auction_detail(state, admin, auction_id).await
}

/// Delete an unused draft auction (blocks published/closed/archived auctions or drafts with items/imports/bids).
pub async fn delete_auction(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<()> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    if existing.status != AuctionStatus::Draft.as_str() {
        return Err(AppError::validation_fields(
            "Only draft auctions can be deleted",
            vec![FieldError::with_code(
                "status",
                "DELETE_REQUIRES_DRAFT",
                "Close and archive published auctions instead of deleting them",
            )],
        ));
    }

    let import_count = repository::count_imports_for_auction_in_tx(&mut tx, auction_id).await?;
    if existing.bid_count > 0 || existing.item_count > 0 || import_count > 0 {
        return Err(AppError::validation_fields(
            "Auction already has imported data or bids and cannot be deleted",
            vec![FieldError::with_code(
                "status",
                "AUCTION_NOT_EMPTY",
                "Archive this draft instead to preserve traceability",
            )],
        ));
    }

    repository::delete_auction(&mut tx, auction_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUCTION_DELETED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "title": existing.title,
                "reference_code": existing.reference_code,
            })),
    )
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Publish a draft auction and optionally publish its batches and draft inventory items.
pub async fn publish_auction(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    payload: PublishAuctionRequest,
) -> AppResult<AuctionLifecycleOutcomeResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    if existing.status != AuctionStatus::Draft.as_str() {
        return Err(AppError::validation_fields(
            format!("Cannot publish an auction in '{}' state", existing.status),
            vec![FieldError::with_code(
                "status",
                "INVALID_TRANSITION",
                "Only draft auctions can be published",
            )],
        ));
    }

    if existing.access_scope == AuctionAccessScope::SelectedCustomers.as_str()
        && existing.selected_customer_count == 0
    {
        return Err(AppError::validation_fields(
            "Assign at least one customer before publishing a restricted auction",
            vec![FieldError::with_code(
                "access_scope",
                "CUSTOMERS_REQUIRED",
                "Select at least one customer in Publication & Access, or switch scope to All Customers",
            )],
        ));
    }

    repository::mark_auction_published(&mut tx, auction_id).await?;

    let (affected_batches, affected_items) = if let Some(ref ids) = payload.batch_ids {
        repository::publish_batches_and_items(&mut tx, auction_id, Some(ids)).await?
    } else if payload.publish_all_batches.unwrap_or(true) {
        repository::publish_batches_and_items(&mut tx, auction_id, None).await?
    } else {
        (0, 0)
    };

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUCTION_PUBLISHED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "access_scope": existing.access_scope,
                "published_batches": affected_batches,
                "published_items": affected_items,
            })),
    )
    .await?;

    let updated = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    tx.commit().await?;

    Ok(AuctionLifecycleOutcomeResponse {
        auction: row_to_auction_response(updated)?,
        affected_batches,
        affected_items,
        locked_bids: 0,
        message: format!(
            "Auction published ({affected_batches} batch(es) and {affected_items} item(s) published)."
        ),
    })
}

/// Close a published auction atomically under `FOR UPDATE` row locking:
/// closes open batches & items and locks submitted/revised bids.
pub async fn close_auction(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<AuctionLifecycleOutcomeResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    if existing.status != AuctionStatus::Published.as_str() {
        return Err(AppError::validation_fields(
            format!("Cannot close an auction in '{}' state", existing.status),
            vec![FieldError::with_code(
                "status",
                "INVALID_TRANSITION",
                "Only published auctions can be closed",
            )],
        ));
    }

    repository::mark_auction_closed(&mut tx, auction_id).await?;
    let (affected_batches, affected_items) =
        repository::close_all_batches_and_items(&mut tx, auction_id).await?;
    let locked_bids = repository::lock_auction_bid_items(&mut tx, auction_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUCTION_CLOSED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "closed_batches": affected_batches,
                "closed_items": affected_items,
                "locked_bids": locked_bids,
            })),
    )
    .await?;

    let updated = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    tx.commit().await?;

    Ok(AuctionLifecycleOutcomeResponse {
        auction: row_to_auction_response(updated)?,
        affected_batches,
        affected_items,
        locked_bids,
        message: format!(
            "Auction closed ({affected_batches} batch(es) closed, {affected_items} item(s) closed, {locked_bids} bid(s) locked)."
        ),
    })
}

/// Archive a closed auction (or an unused draft) and cascade batches to `archived`.
pub async fn archive_auction(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<AuctionLifecycleOutcomeResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    if existing.status == AuctionStatus::Published.as_str() {
        return Err(AppError::validation_fields(
            "Close this published auction before archiving it",
            vec![FieldError::with_code(
                "status",
                "CLOSE_BEFORE_ARCHIVE",
                "Published auctions must be closed before archiving so bids and items lock cleanly",
            )],
        ));
    }
    if existing.status == AuctionStatus::Archived.as_str() {
        return Err(AppError::bad_request("Auction is already archived"));
    }

    repository::mark_auction_archived(&mut tx, auction_id).await?;
    let affected_batches = repository::archive_all_batches(&mut tx, auction_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUCTION_ARCHIVED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "previous_status": existing.status,
                "archived_batches": affected_batches,
            })),
    )
    .await?;

    let updated = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    tx.commit().await?;

    Ok(AuctionLifecycleOutcomeResponse {
        auction: row_to_auction_response(updated)?,
        affected_batches,
        affected_items: 0,
        locked_bids: 0,
        message: format!("Auction archived ({affected_batches} batch(es) archived)."),
    })
}

/// List batches for an auction (respecting customer visibility rules).
pub async fn list_batches(
    state: &AppState,
    auth: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<Vec<AuctionBatchResponse>> {
    let auction_row = repository::find_auction_by_id(&state.db, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    let auction = row_to_auction_response(auction_row)?;
    ensure_customer_can_view_auction(state, auth, &auction).await?;

    let mut batches = repository::list_batches_for_auction(&state.db, auction_id, auth.is_customer())
        .await?
        .into_iter()
        .map(row_to_batch_response)
        .collect::<AppResult<Vec<_>>>()?;

    if auth.is_customer() {
        for batch in &mut batches {
            scrub_batch_for_customer(batch);
        }
    }

    Ok(batches)
}

/// Create a daily or separate batch inside a `draft` or `published` auction.
pub async fn create_batch(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    payload: CreateBatchRequest,
) -> AppResult<AuctionBatchResponse> {
    let batch_name = sanitize_text(&payload.batch_name, 120);
    if batch_name.chars().count() < 2 {
        return Err(AppError::validation_fields(
            "Invalid batch name",
            vec![FieldError::with_code(
                "batch_name",
                "TOO_SHORT",
                "Batch name must be at least 2 characters",
            )],
        ));
    }

    let mut tx = database::begin_tx(&state.db).await?;
    let auction = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    if matches!(
        auction.status.as_str(),
        "closed" | "archived"
    ) {
        return Err(AppError::validation_fields(
            format!("Cannot add a batch to a '{}' auction", auction.status),
            vec![FieldError::with_code(
                "status",
                "AUCTION_NOT_OPEN",
                "Batches can only be created in draft or published auctions",
            )],
        ));
    }

    let batch_id = repository::insert_batch(
        &mut tx,
        auction_id,
        &batch_name,
        payload.batch_date,
        admin.user_id,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BATCH_CREATED, "auction_batch")
            .actor(Some(admin.user_id))
            .entity_id(Some(batch_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": auction_id,
                "batch_name": batch_name,
                "batch_date": payload.batch_date,
            })),
    )
    .await?;

    let row = repository::find_batch_by_id_in_tx(&mut tx, auction_id, batch_id)
        .await?
        .ok_or_else(|| AppError::internal("failed to load created batch"))?;

    tx.commit().await?;
    row_to_batch_response(row)
}

/// Edit batch name, date, or toggle pre-publication review status (`draft` ↔ `ready_for_review`).
pub async fn update_batch(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    batch_id: Uuid,
    payload: UpdateBatchRequest,
) -> AppResult<AuctionBatchResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let auction = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    if auction.status == AuctionStatus::Archived.as_str() {
        return Err(AppError::validation_fields(
            "Archived auctions cannot be modified",
            vec![FieldError::with_code(
                "status",
                "AUCTION_ARCHIVED",
                "Archived auctions are read-only",
            )],
        ));
    }

    let existing = repository::find_batch_by_id_in_tx(&mut tx, auction_id, batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction batch was not found"))?;

    let existing_status = BatchStatus::from_str(&existing.status)
        .map_err(|err| AppError::internal(format!("invalid batch status in database: {err}")))?;

    if matches!(existing_status, BatchStatus::Closed | BatchStatus::Archived) {
        return Err(AppError::validation_fields(
            "Closed or archived batches cannot be edited",
            vec![FieldError::with_code(
                "status",
                "BATCH_LOCKED",
                "This batch is locked",
            )],
        ));
    }

    let next_name = match payload.batch_name {
        Some(raw) => {
            let cleaned = sanitize_text(&raw, 120);
            if cleaned.chars().count() < 2 {
                return Err(AppError::validation_fields(
                    "Invalid batch name",
                    vec![FieldError::with_code(
                        "batch_name",
                        "TOO_SHORT",
                        "Batch name must be at least 2 characters",
                    )],
                ));
            }
            cleaned
        }
        None => existing.batch_name.clone(),
    };

    let next_date = if payload.clear_batch_date.unwrap_or(false) {
        None
    } else if payload.batch_date.is_some() {
        payload.batch_date
    } else {
        existing.batch_date
    };

    let next_status = match payload.status {
        Some(requested) if requested != existing_status => {
            if matches!(
                (existing_status, requested),
                (BatchStatus::Draft, BatchStatus::ReadyForReview)
                    | (BatchStatus::ReadyForReview, BatchStatus::Draft)
            ) {
                requested
            } else {
                return Err(AppError::validation_fields(
                    "Use dedicated publish or close actions for live batch transitions",
                    vec![FieldError::with_code(
                        "status",
                        "INVALID_TRANSITION",
                        "Only Draft ↔ Ready for Review transitions are permitted via edit",
                    )],
                ));
            }
        }
        _ => existing_status,
    };

    repository::update_batch(&mut tx, auction_id, batch_id, &next_name, next_date, next_status)
        .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BATCH_UPDATED, "auction_batch")
            .actor(Some(admin.user_id))
            .entity_id(Some(batch_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": auction_id,
                "batch_name": next_name,
                "status": next_status.as_str(),
            })),
    )
    .await?;

    let updated = repository::find_batch_by_id_in_tx(&mut tx, auction_id, batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction batch was not found"))?;

    tx.commit().await?;
    row_to_batch_response(updated)
}

/// Publish a single daily batch inside an already-published auction.
pub async fn publish_batch(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    batch_id: Uuid,
) -> AppResult<AuctionBatchResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let auction = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    if auction.status != AuctionStatus::Published.as_str() {
        return Err(AppError::validation_fields(
            "Publish the parent auction before publishing individual batches",
            vec![FieldError::with_code(
                "status",
                "AUCTION_NOT_PUBLISHED",
                "Parent auction must be in 'published' status first",
            )],
        ));
    }

    let existing = repository::find_batch_by_id_in_tx(&mut tx, auction_id, batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction batch was not found"))?;

    if !matches!(existing.status.as_str(), "draft" | "ready_for_review") {
        return Err(AppError::validation_fields(
            format!("Cannot publish a batch in '{}' state", existing.status),
            vec![FieldError::with_code(
                "status",
                "INVALID_TRANSITION",
                "Only draft or ready_for_review batches can be published",
            )],
        ));
    }

    let (_, published_items) =
        repository::publish_batches_and_items(&mut tx, auction_id, Some(&[batch_id])).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BATCH_PUBLISHED, "auction_batch")
            .actor(Some(admin.user_id))
            .entity_id(Some(batch_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": auction_id,
                "published_items": published_items,
            })),
    )
    .await?;

    let updated = repository::find_batch_by_id_in_tx(&mut tx, auction_id, batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction batch was not found"))?;

    tx.commit().await?;
    row_to_batch_response(updated)
}

/// Close a single published batch and mark its published items `closed`.
pub async fn close_batch(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    batch_id: Uuid,
) -> AppResult<AuctionBatchResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let _auction = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let existing = repository::find_batch_by_id_in_tx(&mut tx, auction_id, batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction batch was not found"))?;

    if existing.status != BatchStatus::Published.as_str() {
        return Err(AppError::validation_fields(
            format!("Cannot close a batch in '{}' state", existing.status),
            vec![FieldError::with_code(
                "status",
                "INVALID_TRANSITION",
                "Only published batches can be closed",
            )],
        ));
    }

    let closed_items = repository::close_single_batch_and_items(&mut tx, auction_id, batch_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BATCH_CLOSED, "auction_batch")
            .actor(Some(admin.user_id))
            .entity_id(Some(batch_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": auction_id,
                "closed_items": closed_items,
            })),
    )
    .await?;

    let updated = repository::find_batch_by_id_in_tx(&mut tx, auction_id, batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction batch was not found"))?;

    tx.commit().await?;
    row_to_batch_response(updated)
}

/// Delete an empty draft batch.
pub async fn delete_batch(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    batch_id: Uuid,
) -> AppResult<()> {
    let mut tx = database::begin_tx(&state.db).await?;

    let _auction = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let existing = repository::find_batch_by_id_in_tx(&mut tx, auction_id, batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction batch was not found"))?;

    if existing.status != BatchStatus::Draft.as_str() {
        return Err(AppError::validation_fields(
            "Only draft batches can be deleted",
            vec![FieldError::with_code(
                "status",
                "DELETE_REQUIRES_DRAFT",
                "Published, closed, or archived batches cannot be deleted",
            )],
        ));
    }

    if existing.item_count > 0 || existing.import_count > 0 {
        return Err(AppError::validation_fields(
            "Batches with imported rows or items cannot be deleted",
            vec![FieldError::with_code(
                "status",
                "BATCH_NOT_EMPTY",
                "This batch already contains inventory or import history",
            )],
        ));
    }

    repository::delete_batch(&mut tx, auction_id, batch_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BATCH_DELETED, "auction_batch")
            .actor(Some(admin.user_id))
            .entity_id(Some(batch_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": auction_id,
                "batch_name": existing.batch_name,
            })),
    )
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Fetch publication access scope and assigned customers for an auction (admin only).
pub async fn get_auction_access(
    state: &AppState,
    auction_id: Uuid,
) -> AppResult<AuctionAccessControlResponse> {
    let row = repository::find_auction_by_id(&state.db, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    let access_scope = AuctionAccessScope::from_str(&row.access_scope)
        .map_err(|err| AppError::internal(format!("invalid access_scope in database: {err}")))?;

    let customers = repository::list_auction_customer_access(&state.db, auction_id)
        .await?
        .into_iter()
        .map(row_to_access_response)
        .collect::<AppResult<Vec<_>>>()?;

    Ok(AuctionAccessControlResponse {
        auction_id,
        access_scope,
        customers,
    })
}

/// Update auction publication scope and atomically replace assigned customers (admin only).
pub async fn update_auction_access(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    payload: UpdateAuctionAccessRequest,
) -> AppResult<AuctionAccessControlResponse> {
    let unique_ids: Vec<Uuid> = payload
        .customer_ids
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_auction_by_id_for_update(&mut tx, auction_id)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    if existing.status == AuctionStatus::Archived.as_str() {
        return Err(AppError::validation_fields(
            "Archived auctions cannot change access controls",
            vec![FieldError::with_code(
                "status",
                "AUCTION_ARCHIVED",
                "Archived auctions are immutable",
            )],
        ));
    }

    if existing.status == AuctionStatus::Published.as_str()
        && payload.access_scope == AuctionAccessScope::SelectedCustomers
        && unique_ids.is_empty()
    {
        return Err(AppError::validation_fields(
            "At least one customer must be assigned to a live restricted auction",
            vec![FieldError::with_code(
                "customer_ids",
                "CUSTOMERS_REQUIRED",
                "Select at least one customer or switch scope to All Customers",
            )],
        ));
    }

    if !unique_ids.is_empty() {
        let valid_count = repository::count_valid_customer_ids_in_tx(&mut tx, &unique_ids).await?;
        if valid_count != unique_ids.len() as i64 {
            return Err(AppError::validation_fields(
                "One or more selected IDs are not customer accounts",
                vec![FieldError::with_code(
                    "customer_ids",
                    "INVALID_CUSTOMERS",
                    "Only customer accounts can be granted auction access",
                )],
            ));
        }
    }

    repository::update_auction_access_scope(&mut tx, auction_id, payload.access_scope).await?;
    repository::replace_auction_customer_access(&mut tx, auction_id, &unique_ids, admin.user_id)
        .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUCTION_ACCESS_UPDATED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "access_scope": payload.access_scope.as_str(),
                "assigned_customers": unique_ids.len(),
            })),
    )
    .await?;

    tx.commit().await?;

    get_auction_access(state, auction_id).await
}
