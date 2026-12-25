use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;

use chrono::Utc;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::service::sanitize_text;
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::modules::bidders::naming;
use crate::modules::exports::workbooks::bid_sheet_table;
use crate::modules::imports::dto::DownloadFilePayload;
use crate::modules::imports::model::ColumnMapping;
use crate::modules::imports::parser::{
    detect_and_validate_format, json_value_to_cell_map, json_value_to_string_vec,
    parse_returned_bid_sheet, sanitize_upload_filename,
};
use crate::shared::{AppError, AppResult, FieldError, PaginationMeta, PaginationParams};

use super::dto::{
    AdminAggregatedBidResponse, AdminAggregatedBidsQuery, AdminAuctionBidOverviewResponse,
    AdminBidSheetSummaryResponse, AdminCustomerSheetPreviewRow, AuctionBidSheetsResponse,
    AuctionDeductionsResponse, BidRevisionResponse, BidderDeductionResponse, BidSheetGridRowResponse, BidSheetRowsQuery,
    BidSubmissionResponse, CompetingBidResponse, CustomerBidSheetResponse,
    CustomerSubmittedFileResponse, DownloadBidFileQuery, FileDeductionResponse,
    ImportCustomerPricesResponse, ImportedPriceIssue, MyBidItemResponse, MyBidsQuery,
    SaveDraftsRequest, SaveDraftsResponse, SubmissionPriceRequest, SubmitBulkBidsRequest, SubmitSheetBidsRequest,
    SubmittedFileSummary, TieOverrideRequest, UpdateAuctionDeductionsRequest,
};
use super::model::{
    AuctionBidDeductionRow, AuctionBiddingContextRow, BidItemStatus, BidSubmissionType,
    CustomerSubmittedFileRow,
};
use super::repository;

/// Resolve a customer's canonical username handle (falling back to email local-part if unset).
fn resolve_user_handle(user: &AuthenticatedUser) -> String {
    user.username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            user.email
                .split('@')
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("customer")
                .to_string()
        })
}

/// Strip known spreadsheet extensions while preserving the exact Verizon filename stem (e.g. `122126-4I`).
pub fn original_filename_stem(filename: &str) -> String {
    let trimmed = filename.trim();
    let lower = trimmed.to_ascii_lowercase();
    for ext in [".xlsx", ".xls", ".csv"] {
        if lower.ends_with(ext) && trimmed.len() > ext.len() {
            return trimmed[..trimmed.len() - ext.len()].to_string();
        }
    }
    if trimmed.is_empty() {
        "bid_sheet".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Sanitize a username token for safe inclusion in exported filenames (`122126-4I_alexbuyer.xlsx`).
pub fn sanitize_filename_token(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "customer".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

/// Build a bidder's sheet filename the way bidders name them: `MOBI 122226-4T.xlsx`.
pub fn build_customer_bid_filename(original_filename: &str, username: &str, ext: &str) -> String {
    naming::bidder_sheet_filename(
        username,
        &naming::sale_code_from_filename(original_filename),
        ext,
    )
}

/// Format a `Decimal` cleanly with 2 decimal places (`"245.00"`).
pub fn format_money(amount: Decimal) -> String {
    format!("{:.2}", amount.round_dp(2))
}

/// Strictly parse & sanitize a customer `Unit Offer Price` string (`> 0`, at most 2 decimals).
pub fn parse_positive_offer_price(raw: &str) -> Result<Decimal, String> {
    let cleaned: String = raw
        .trim()
        .trim_start_matches('$')
        .chars()
        .filter(|c| !matches!(c, ',' | ' ' | '$'))
        .collect();

    if cleaned.is_empty() {
        return Err("Unit Offer Price cannot be blank".to_string());
    }

    let parsed = Decimal::from_str(&cleaned)
        .map_err(|_| format!("'{raw}' is not a valid currency amount"))?;

    if parsed <= Decimal::ZERO {
        return Err("Unit Offer Price must be greater than $0.00".to_string());
    }
    if parsed.scale() > 2 {
        return Err("Unit Offer Price supports at most 2 decimal places".to_string());
    }
    let max_allowed = Decimal::from(100_000_000_i64);
    if parsed >= max_allowed {
        return Err("Unit Offer Price exceeds the maximum allowed unit amount".to_string());
    }

    Ok(parsed.round_dp(2))
}

/// Strictly parse & sanitize a non-negative admin unit price deduction (`>= $0.00`, max 2 decimals).
pub fn parse_non_negative_deduction(raw: &str) -> Result<Decimal, String> {
    let cleaned: String = raw
        .trim()
        .trim_start_matches('$')
        .chars()
        .filter(|c| !matches!(c, ',' | ' ' | '$'))
        .collect();

    if cleaned.is_empty() {
        return Err("Deduction amount cannot be blank".to_string());
    }

    let parsed = Decimal::from_str(&cleaned)
        .map_err(|_| format!("'{raw}' is not a valid dollar deduction amount"))?;

    if parsed.is_sign_negative() {
        return Err("Deduction amount cannot be negative".to_string());
    }
    if parsed.scale() > 2 {
        return Err("Deduction amount supports at most 2 decimal places".to_string());
    }
    let max_allowed = Decimal::from(100_000_000_i64);
    if parsed >= max_allowed {
        return Err("Deduction amount exceeds allowed maximum".to_string());
    }

    Ok(parsed.round_dp(2))
}

/// Deterministic calculation result for applying an invisible unit price deduction to a highest bid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedDeductionOutcome {
    pub configured_deduction: Decimal,
    pub applied_deduction: Decimal,
    pub adjusted_unit_price: Decimal,
    pub scope: &'static str,
    pub deduction_skipped: bool,
}

/// Apply Per-File override (highest precedence, including explicit `$0.00` exemption) or Global
/// deduction to a customer's highest unit price.
///
/// Option A safety rule: whenever `configured_deduction > 0` and `customer_unit_price <= configured_deduction`,
/// the deduction is skipped (`applied_deduction = 0.00`, `adjusted_unit_price = customer_unit_price`,
/// `deduction_skipped = true`) so Verizon never receives `$0.00` or negative unit prices.
pub fn compute_deducted_unit_price(
    customer_unit_price: Decimal,
    per_file_deduction: Option<Decimal>,
    global_deduction: Option<Decimal>,
) -> AppliedDeductionOutcome {
    let (configured, scope) = if let Some(file_amt) = per_file_deduction {
        (file_amt.round_dp(2), "per_file")
    } else if let Some(global_amt) = global_deduction {
        (global_amt.round_dp(2), "global")
    } else {
        (Decimal::ZERO, "none")
    };

    apply_deduction_rule(customer_unit_price, configured, scope)
}

fn apply_deduction_rule(
    customer_unit_price: Decimal,
    configured: Decimal,
    scope: &'static str,
) -> AppliedDeductionOutcome {
    let configured = configured.max(Decimal::ZERO).round_dp(2);
    let deduction_skipped = configured > Decimal::ZERO && customer_unit_price <= configured;
    let applied_deduction = if deduction_skipped {
        Decimal::ZERO
    } else {
        configured
    };
    AppliedDeductionOutcome {
        configured_deduction: configured,
        applied_deduction,
        adjusted_unit_price: (customer_unit_price - applied_deduction).round_dp(2),
        scope,
        deduction_skipped,
    }
}

/// Identifies whose bid on which listing a commission is being worked out for.
#[derive(Debug, Clone, Copy, Default)]
pub struct DeductionTarget {
    pub auction_item_id: Option<Uuid>,
    pub import_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
}

impl From<&super::model::AdminAggregatedBidRow> for DeductionTarget {
    fn from(row: &super::model::AdminAggregatedBidRow) -> Self {
        Self {
            auction_item_id: Some(row.auction_item_id),
            import_id: row.import_id,
            customer_id: row.winning_customer_id,
        }
    }
}

/// In-memory lookup of an auction's commission rules.
///
/// Most specific wins: hand-edited listing price, then bidder, then file, then auction-wide.
/// `ranked_active_bids.net_amount` applies the same bidder > file > auction order in SQL.
#[derive(Debug, Clone, Default)]
pub struct AuctionDeductionMap {
    pub global_deduction: Option<Decimal>,
    pub per_file: HashMap<Uuid, Decimal>,
    pub per_customer: HashMap<Uuid, Decimal>,
    /// Hand-edited price sent to Verizon, keyed by `auction_item_id`.
    pub submission_prices: HashMap<Uuid, Decimal>,
    pub notes: Option<String>,
    pub updated_at: Option<chrono::DateTime<Utc>>,
}

impl AuctionDeductionMap {
    pub fn from_rows(rows: &[AuctionBidDeductionRow]) -> Self {
        let mut map = Self::default();
        for row in rows {
            if map.updated_at.map_or(true, |prev| row.updated_at > prev) {
                map.updated_at = Some(row.updated_at);
            }
            if map.notes.is_none() && row.notes.is_some() {
                map.notes = row.notes.clone();
            }
            match (row.customer_id, row.import_id) {
                (Some(customer_id), _) => {
                    map.per_customer.insert(customer_id, row.deduction_amount);
                }
                (None, Some(import_id)) => {
                    map.per_file.insert(import_id, row.deduction_amount);
                }
                (None, None) => map.global_deduction = Some(row.deduction_amount),
            }
        }
        map
    }

    pub fn has_any_deductions(&self) -> bool {
        self.global_deduction.is_some_and(|d| d > Decimal::ZERO)
            || self.per_file.values().any(|&d| d > Decimal::ZERO)
            || self.per_customer.values().any(|&d| d > Decimal::ZERO)
            || !self.submission_prices.is_empty()
    }

    pub fn rule_for_sheet(&self, import_id: Option<Uuid>) -> (Option<Decimal>, Decimal, &'static str) {
        if let Some(imp_id) = import_id {
            if let Some(&file_amt) = self.per_file.get(&imp_id) {
                return (Some(file_amt), file_amt, "per_file");
            }
        }
        if let Some(global_amt) = self.global_deduction {
            return (None, global_amt, "global");
        }
        (None, Decimal::ZERO, "none")
    }

    pub fn resolve(
        &self,
        target: DeductionTarget,
        customer_unit_price: Decimal,
    ) -> AppliedDeductionOutcome {
        // A hand-edited price above the current winner's bid is stale (the winner changed), so ignore it.
        if let Some(&price) = target
            .auction_item_id
            .and_then(|id| self.submission_prices.get(&id))
            .filter(|&&price| price <= customer_unit_price)
        {
            let applied = (customer_unit_price - price).round_dp(2);
            return AppliedDeductionOutcome {
                configured_deduction: applied,
                applied_deduction: applied,
                adjusted_unit_price: price.round_dp(2),
                scope: "manual",
                deduction_skipped: false,
            };
        }
        if let Some(&amount) = target
            .customer_id
            .and_then(|id| self.per_customer.get(&id))
        {
            return apply_deduction_rule(customer_unit_price, amount, "per_customer");
        }
        let per_file = target
            .import_id
            .and_then(|id| self.per_file.get(&id).copied());
        compute_deducted_unit_price(customer_unit_price, per_file, self.global_deduction)
    }
}

/// Load an auction's active invisible deduction map from PostgreSQL.
pub async fn load_auction_deduction_map(
    state: &AppState,
    auction_id: Uuid,
) -> AppResult<AuctionDeductionMap> {
    let rows = repository::list_auction_deductions(&state.db, auction_id).await?;
    let mut map = AuctionDeductionMap::from_rows(&rows);
    map.submission_prices = repository::list_submission_prices(&state.db, auction_id)
        .await?
        .into_iter()
        .collect();
    Ok(map)
}

/// Determine whether bidding is currently open on an auction (server-side authoritative check).
pub fn evaluate_bidding_window(auction: &AuctionBiddingContextRow) -> (bool, Option<String>) {
    let now = Utc::now();
    if auction.status != "published" {
        return (
            false,
            Some(format!(
                "Bidding is closed because this auction is currently '{}'",
                auction.status
            )),
        );
    }
    if let Some(opens_at) = auction.opens_at {
        if now < opens_at {
            return (
                false,
                Some("Bidding has not opened yet for this auction".to_string()),
            );
        }
    }
    if let Some(closes_at) = auction.closes_at {
        if now >= closes_at {
            return (
                false,
                Some("The bidding deadline for this auction has passed".to_string()),
            );
        }
    }
    (true, None)
}

fn ensure_bidding_open(auction: &AuctionBiddingContextRow) -> AppResult<()> {
    let (open, reason) = evaluate_bidding_window(auction);
    if !open {
        return Err(AppError::validation_fields(
            reason.unwrap_or_else(|| "Bidding is currently closed for this auction".to_string()),
            vec![FieldError::with_code(
                "auction_id",
                "BIDDING_CLOSED",
                "Offers cannot be added, modified, or withdrawn after the bidding window closes",
            )],
        ));
    }
    Ok(())
}

fn submitted_file_row_to_response(row: CustomerSubmittedFileRow) -> CustomerSubmittedFileResponse {
    let stem = original_filename_stem(&row.original_filename);
    let sale_code = row
        .sale_code
        .unwrap_or_else(|| naming::sale_code_from_filename(&row.original_filename));
    let customer_filename = naming::bidder_sheet_filename(&row.username, &sale_code, "xlsx");
    CustomerSubmittedFileResponse {
        import_id: row.import_id,
        auction_id: row.auction_id,
        auction_title: row.auction_title,
        auction_status: row.auction_status,
        auction_batch_id: row.auction_batch_id,
        original_filename: row.original_filename,
        original_stem: stem,
        customer_filename,
        worksheet_name: row.worksheet_name,
        customer_id: row.customer_id,
        username: row.username,
        is_offline: row.is_offline,
        source_filename: row.source_filename,
        customer_full_name: row.customer_full_name,
        customer_company_name: row.customer_company_name,
        bid_count: row.bid_count,
        total_units: row.total_units,
        total_offer_value: format_money(row.total_offer_value),
        last_submitted_at: row.last_submitted_at,
        has_locked_bids: row.has_locked_bids,
    }
}

/// List all published Verizon bid sheets in an auction for the authenticated customer.
pub async fn list_auction_bid_sheets(
    state: &AppState,
    auth: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<AuctionBidSheetsResponse> {
    let auction = repository::find_accessible_auction(&state.db, auction_id, auth)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let (bidding_open, bidding_closed_reason) = evaluate_bidding_window(&auction);
    let rows = repository::list_customer_bid_sheets(&state.db, auction_id, auth.user_id).await?;

    let mut total_draft_count = 0_i64;
    let mut total_submitted_count = 0_i64;
    let mut sheets = Vec::with_capacity(rows.len());

    for row in rows {
        total_draft_count += row.draft_count;
        total_submitted_count += row.submitted_count;

        let mapping: ColumnMapping = serde_json::from_value(row.column_mapping).unwrap_or_default();
        let offer_price_column = mapping.effective_offer_price_column().to_string();
        let mut headers = json_value_to_string_vec(&row.working_headers);
        if !headers.iter().any(|h| h == &offer_price_column) {
            headers.push(offer_price_column.clone());
        }

        let original_stem = original_filename_stem(&row.original_filename);
        sheets.push(CustomerBidSheetResponse {
            import_id: row.import_id,
            auction_id: row.auction_id,
            auction_batch_id: row.auction_batch_id,
            batch_name: row.batch_name,
            batch_status: row.batch_status,
            original_filename: row.original_filename,
            original_stem,
            worksheet_name: row.worksheet_name,
            headers,
            offer_price_column,
            listing_id_column: mapping.source_item_id,
            total_listings: row.total_listings,
            submitted_count: row.submitted_count,
            draft_count: row.draft_count,
            submitted_total_value: format_money(row.submitted_total_value),
            draft_total_value: format_money(row.draft_total_value),
            last_submitted_at: row.last_submitted_at,
            last_draft_at: row.last_draft_at,
        });
    }

    Ok(AuctionBidSheetsResponse {
        auction_id: auction.id,
        auction_title: auction.title,
        auction_status: auction.status,
        opens_at: auction.opens_at,
        closes_at: auction.closes_at,
        bidding_open,
        bidding_closed_reason,
        customer_username: resolve_user_handle(auth),
        total_draft_count,
        total_submitted_count,
        sheets,
    })
}

/// Return paginated Excel-grid rows for a single Verizon bid sheet merged with ONLY the customer's own offers.
pub async fn list_bid_sheet_rows(
    state: &AppState,
    auth: &AuthenticatedUser,
    auction_id: Uuid,
    import_id: Uuid,
    query: BidSheetRowsQuery,
) -> AppResult<(Vec<BidSheetGridRowResponse>, PaginationMeta)> {
    let _auction = repository::find_accessible_auction(&state.db, auction_id, auth)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let meta = repository::find_bid_sheet_meta(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid sheet was not found"))?;
    if meta.auction_id != auction_id {
        return Err(AppError::not_found("Bid sheet does not belong to this auction"));
    }

    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(100)),
    };
    let (rows, total) = repository::list_customer_sheet_rows(
        &state.db,
        auction_id,
        import_id,
        auth.user_id,
        &query,
        pagination.clone(),
    )
    .await?;

    let items = rows
        .into_iter()
        .map(|row| {
            let cells = json_value_to_cell_map(&row.raw_row_data);
            let effective_dec = row.draft_amount.or(row.submitted_amount);
            let line_total = effective_dec.map(|p| format_money(p * Decimal::from(row.quantity)));
            let submitted_status = row
                .submitted_status
                .as_deref()
                .and_then(|s| BidItemStatus::from_str(s).ok());
            let has_unsaved_draft = match (row.draft_amount, row.submitted_amount) {
                (Some(draft), Some(sub)) => draft != sub,
                (Some(_), None) => true,
                _ => false,
            };

            BidSheetGridRowResponse {
                auction_item_id: row.auction_item_id,
                source_item_id: row.source_item_id,
                source_row_number: row.source_row_number,
                category: row.category,
                grade: row.grade,
                description: row.description,
                quantity: row.quantity,
                availability_status: row.availability_status,
                cells,
                active_bid_item_id: row.active_bid_item_id,
                submitted_amount: row.submitted_amount.map(format_money),
                submitted_status,
                submitted_at: row.submitted_at,
                draft_amount: row.draft_amount.map(format_money),
                draft_updated_at: row.draft_updated_at,
                effective_amount: effective_dec.map(format_money),
                line_total,
                has_unsaved_draft,
            }
        })
        .collect();

    let pagination_meta = PaginationMeta::new(pagination.page(), pagination.per_page(), total);
    Ok((items, pagination_meta))
}

/// Auto-save / batch-save draft `Unit Offer Price` entries as the customer edits or switches bid files.
pub async fn save_sheet_drafts(
    state: &AppState,
    customer: &AuthenticatedUser,
    auction_id: Uuid,
    import_id: Uuid,
    payload: SaveDraftsRequest,
) -> AppResult<SaveDraftsResponse> {
    if payload.entries.is_empty() {
        return Err(AppError::validation_fields(
            "Provide at least one offer entry to save",
            vec![FieldError::with_code(
                "entries",
                "EMPTY_ENTRIES",
                "No draft edits were supplied",
            )],
        ));
    }
    if payload.entries.len() > 2_000 {
        return Err(AppError::validation_fields(
            "Draft save batch exceeds the maximum of 2,000 rows per request",
            vec![FieldError::with_code(
                "entries",
                "TOO_MANY_ENTRIES",
                "Save at most 2,000 draft rows at a time",
            )],
        ));
    }

    let mut tx = database::begin_tx(&state.db).await?;
    let auction = repository::find_accessible_auction_in_tx(&mut tx, auction_id, customer)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    ensure_bidding_open(&auction)?;

    let mut parsed_upserts: Vec<(Uuid, Decimal)> = Vec::new();
    let mut clears: Vec<Uuid> = Vec::new();
    let mut field_errors: Vec<FieldError> = Vec::new();

    for (idx, entry) in payload.entries.iter().enumerate() {
        match entry
            .unit_offer_price
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => match parse_positive_offer_price(raw) {
                Ok(amount) => parsed_upserts.push((entry.auction_item_id, amount)),
                Err(msg) => field_errors.push(FieldError::with_code(
                    format!("entries[{idx}].unit_offer_price"),
                    "INVALID_OFFER_PRICE",
                    msg,
                )),
            },
            None => clears.push(entry.auction_item_id),
        }
    }

    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "One or more Unit Offer Price values are invalid",
            field_errors,
        ));
    }

    let all_ids: Vec<Uuid> = payload.entries.iter().map(|e| e.auction_item_id).collect();
    let items = repository::find_target_items_in_tx(&mut tx, auction_id, Some(import_id), &all_ids)
        .await?;
    let item_map: HashMap<Uuid, _> = items.into_iter().map(|i| (i.id, i)).collect();

    for (item_id, _) in &parsed_upserts {
        let Some(item) = item_map.get(item_id) else {
            return Err(AppError::not_found(
                "One or more listings were not found in this bid sheet",
            ));
        };
        if item.availability_status != "published" || item.batch_status != "published" {
            return Err(AppError::validation_fields(
                format!("Listing '{}' is not currently open for bidding", item.source_item_id),
                vec![FieldError::with_code(
                    "auction_item_id",
                    "ITEM_NOT_OPEN",
                    "This listing is closed or unpublished",
                )],
            ));
        }
    }

    let mut saved_count = 0_usize;
    let mut cleared_count = 0_usize;

    for (item_id, amount) in parsed_upserts {
        repository::upsert_draft_in_tx(
            &mut tx,
            auction_id,
            import_id,
            item_id,
            customer.user_id,
            amount,
        )
        .await?;
        saved_count += 1;
    }

    for item_id in clears {
        let deleted = repository::delete_draft_in_tx(&mut tx, customer.user_id, item_id).await?;
        if deleted > 0 {
            cleared_count += 1;
        }
    }

    let total_sheet_drafts =
        repository::count_sheet_drafts_in_tx(&mut tx, customer.user_id, import_id).await?;
    tx.commit().await?;

    Ok(SaveDraftsResponse {
        import_id,
        saved_count,
        cleared_count,
        total_sheet_drafts,
    })
}

/// Optional helper: allow a customer to upload a filled Verizon Excel/CSV sheet and auto-populate
/// ONLY their `Unit Offer Price` drafts by `Listing Id` (ignoring edits to any other column).
pub async fn import_customer_prices_from_file(
    state: &AppState,
    ctx: &ClientContext,
    customer: &AuthenticatedUser,
    auction_id: Uuid,
    import_id: Uuid,
    original_filename: String,
    file_bytes: Vec<u8>,
) -> AppResult<ImportCustomerPricesResponse> {
    let auction = repository::find_accessible_auction(&state.db, auction_id, customer)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    ensure_bidding_open(&auction)?;

    let sheet_meta = repository::find_bid_sheet_meta(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid sheet was not found"))?;
    if sheet_meta.auction_id != auction_id {
        return Err(AppError::not_found("Bid sheet does not belong to this auction"));
    }

    let safe_name = sanitize_upload_filename(&original_filename);
    let format =
        detect_and_validate_format(&safe_name, &file_bytes, state.storage.max_upload_bytes())?;

    let mapping: ColumnMapping = serde_json::from_value(sheet_meta.column_mapping).unwrap_or_default();
    let listing_header = mapping.source_item_id.clone();
    let offer_header = mapping.effective_offer_price_column().to_string();
    let parsed = tokio::task::spawn_blocking(move || {
        parse_returned_bid_sheet(
            &file_bytes,
            format,
            listing_header.as_deref(),
            Some(&offer_header),
        )
    })
    .await
    .map_err(|err| AppError::internal(format!("spreadsheet parse task panicked: {err}")))??;

    let sheet_items = repository::list_sheet_listing_id_map(&state.db, auction_id, import_id).await?;
    let mut listing_lookup: HashMap<String, (Uuid, bool)> = HashMap::with_capacity(sheet_items.len());
    for (source_id, item_id, avail, batch_status) in sheet_items {
        let is_open = avail == "published" && batch_status == "published";
        listing_lookup.insert(source_id.trim().to_ascii_lowercase(), (item_id, is_open));
    }

    let mut matched: Vec<(Uuid, Decimal)> = Vec::new();
    let mut blank_rows = 0_usize;
    let mut unmatched_rows = 0_usize;
    let mut invalid_rows = 0_usize;
    let mut issues: Vec<ImportedPriceIssue> = Vec::new();

    for row in &parsed.lines {
        let raw_listing = row.listing_id.as_str();
        let raw_price = row.raw_price.as_str();

        if raw_price.is_empty() {
            blank_rows += 1;
            continue;
        }

        if raw_listing.is_empty() {
            invalid_rows += 1;
            if issues.len() < 100 {
                issues.push(ImportedPriceIssue {
                    row_number: row.row_number,
                    listing_id: None,
                    raw_value: Some(raw_price.to_string()),
                    message: "Missing Listing Id for row with a Unit Offer Price".to_string(),
                });
            }
            continue;
        }

        let Some(&(item_id, is_open)) = listing_lookup.get(&raw_listing.to_ascii_lowercase()) else {
            unmatched_rows += 1;
            if issues.len() < 100 {
                issues.push(ImportedPriceIssue {
                    row_number: row.row_number,
                    listing_id: Some(raw_listing.to_string()),
                    raw_value: Some(raw_price.to_string()),
                    message: format!("Listing Id '{raw_listing}' does not exist in this bid sheet"),
                });
            }
            continue;
        };

        if !is_open {
            invalid_rows += 1;
            if issues.len() < 100 {
                issues.push(ImportedPriceIssue {
                    row_number: row.row_number,
                    listing_id: Some(raw_listing.to_string()),
                    raw_value: Some(raw_price.to_string()),
                    message: format!("Listing Id '{raw_listing}' is closed and cannot accept offers"),
                });
            }
            continue;
        }

        match parse_positive_offer_price(raw_price) {
            Ok(amount) => matched.push((item_id, amount)),
            Err(msg) => {
                invalid_rows += 1;
                if issues.len() < 100 {
                    issues.push(ImportedPriceIssue {
                        row_number: row.row_number,
                        listing_id: Some(raw_listing.to_string()),
                        raw_value: Some(raw_price.to_string()),
                        message: msg,
                    });
                }
            }
        }
    }

    let mut tx = database::begin_tx(&state.db).await?;
    for (item_id, amount) in &matched {
        repository::upsert_draft_in_tx(
            &mut tx,
            auction_id,
            import_id,
            *item_id,
            customer.user_id,
            *amount,
        )
        .await?;
    }
    let total_sheet_drafts =
        repository::count_sheet_drafts_in_tx(&mut tx, customer.user_id, import_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BID_PRICES_IMPORTED, "import")
            .actor(Some(customer.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": auction_id,
                "filename": safe_name,
                "matched_rows": matched.len(),
                "blank_rows": blank_rows,
                "unmatched_rows": unmatched_rows,
                "invalid_rows": invalid_rows,
                "total_sheet_drafts": total_sheet_drafts,
            })),
    )
    .await?;

    tx.commit().await?;

    Ok(ImportCustomerPricesResponse {
        import_id,
        uploaded_filename: safe_name,
        matched_rows: matched.len(),
        blank_rows,
        unmatched_rows,
        invalid_rows,
        total_sheet_drafts,
        issues,
    })
}

/// Atomically submit a customer's offers for ONE Verizon bid sheet.
pub async fn submit_sheet_bids(
    state: &AppState,
    ctx: &ClientContext,
    customer: &AuthenticatedUser,
    import_id: Uuid,
    payload: SubmitSheetBidsRequest,
) -> AppResult<BidSubmissionResponse> {
    let sheet_meta = repository::find_bid_sheet_meta(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid sheet was not found"))?;

    execute_bid_submission(
        state,
        ctx,
        customer,
        sheet_meta.auction_id,
        Some(vec![import_id]),
        Some(import_id),
        BidSubmissionType::Individual,
        payload.entries,
        payload.idempotency_key,
        payload.notes,
        payload.acknowledge_price_warnings,
    )
    .await
}

/// Atomically bulk-submit a customer's offers across MULTIPLE or ALL Verizon bid files in an auction.
pub async fn submit_bulk_bids(
    state: &AppState,
    ctx: &ClientContext,
    customer: &AuthenticatedUser,
    payload: SubmitBulkBidsRequest,
) -> AppResult<BidSubmissionResponse> {
    let target_imports = if payload.import_ids.is_empty() {
        None
    } else {
        Some(payload.import_ids)
    };
    let single_import_id = target_imports
        .as_ref()
        .filter(|ids| ids.len() == 1)
        .map(|ids| ids[0]);

    execute_bid_submission(
        state,
        ctx,
        customer,
        payload.auction_id,
        target_imports,
        single_import_id,
        BidSubmissionType::Bulk,
        payload.entries,
        payload.idempotency_key,
        payload.notes,
        payload.acknowledge_price_warnings,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn execute_bid_submission(
    state: &AppState,
    ctx: &ClientContext,
    customer: &AuthenticatedUser,
    auction_id: Uuid,
    filter_import_ids: Option<Vec<Uuid>>,
    header_import_id: Option<Uuid>,
    submission_type: BidSubmissionType,
    explicit_entries: Vec<super::dto::SubmitOfferInput>,
    idempotency_key: Option<String>,
    notes: Option<String>,
    acknowledge_price_warnings: bool,
) -> AppResult<BidSubmissionResponse> {
    let cleaned_idempotency = idempotency_key
        .as_deref()
        .map(|s| sanitize_text(s, 128))
        .filter(|s| !s.is_empty());
    let cleaned_notes = notes
        .as_deref()
        .map(|s| sanitize_text(s, 1000))
        .filter(|s| !s.is_empty());

    // Validate explicit offers up front
    let mut explicit_map: HashMap<Uuid, Decimal> = HashMap::new();
    let mut field_errors = Vec::new();
    for (idx, entry) in explicit_entries.iter().enumerate() {
        match parse_positive_offer_price(&entry.unit_offer_price) {
            Ok(amount) => {
                explicit_map.insert(entry.auction_item_id, amount);
            }
            Err(msg) => field_errors.push(FieldError::with_code(
                format!("entries[{idx}].unit_offer_price"),
                "INVALID_OFFER_PRICE",
                msg,
            )),
        }
    }
    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "One or more Unit Offer Price values are invalid",
            field_errors,
        ));
    }

    let mut tx = database::begin_tx(&state.db).await?;
    let auction = repository::find_accessible_auction_in_tx(&mut tx, auction_id, customer)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    ensure_bidding_open(&auction)?;

    if let Some(key) = cleaned_idempotency.as_deref() {
        if repository::find_bid_by_idempotency_key_in_tx(&mut tx, customer.user_id, key)
            .await?
            .is_some()
        {
            return Err(AppError::conflict(
                "This bid submission was already processed (duplicate idempotency key)",
            ));
        }
    }

    // Collect pending saved drafts for the targeted sheet(s)
    let pending_drafts = repository::list_pending_drafts_in_tx(
        &mut tx,
        customer.user_id,
        auction_id,
        filter_import_ids.as_deref(),
    )
    .await?;

    struct CandidateOffer {
        auction_item_id: Uuid,
        import_id: Uuid,
        original_filename: String,
        source_item_id: String,
        quantity: i32,
        amount: Decimal,
    }

    let mut offers_by_item: BTreeMap<Uuid, CandidateOffer> = BTreeMap::new();
    for draft in pending_drafts {
        if draft.availability_status != "published" || draft.batch_status != "published" {
            return Err(AppError::validation_fields(
                format!(
                    "Listing '{}' in '{}' is no longer open for bidding",
                    draft.source_item_id, draft.original_filename
                ),
                vec![FieldError::with_code(
                    "auction_item_id",
                    "ITEM_NOT_OPEN",
                    "Remove closed listings before submitting",
                )],
            ));
        }
        offers_by_item.insert(
            draft.auction_item_id,
            CandidateOffer {
                auction_item_id: draft.auction_item_id,
                import_id: draft.import_id,
                original_filename: draft.original_filename,
                source_item_id: draft.source_item_id,
                quantity: draft.quantity,
                amount: draft.draft_amount,
            },
        );
    }

    // Merge any explicitly supplied entries on top of drafts
    if !explicit_map.is_empty() {
        let explicit_ids: Vec<Uuid> = explicit_map.keys().copied().collect();
        let target_items =
            repository::find_target_items_in_tx(&mut tx, auction_id, header_import_id, &explicit_ids)
                .await?;
        if target_items.len() != explicit_ids.len() {
            return Err(AppError::not_found(
                "One or more listings were not found in the target auction or bid sheet",
            ));
        }

        // Load original filenames for any explicit item's import
        let mut import_name_cache: HashMap<Uuid, String> = HashMap::new();
        for item in target_items {
            if item.availability_status != "published" || item.batch_status != "published" {
                return Err(AppError::validation_fields(
                    format!("Listing '{}' is not currently open for bidding", item.source_item_id),
                    vec![FieldError::with_code(
                        "auction_item_id",
                        "ITEM_NOT_OPEN",
                        "This listing is closed or unpublished",
                    )],
                ));
            }
            let imp_id = item.import_id.ok_or_else(|| {
                AppError::bad_request("Listing is not linked to a published bid sheet")
            })?;
            let filename = if let Some(cached) = import_name_cache.get(&imp_id) {
                cached.clone()
            } else {
                let meta = repository::find_bid_sheet_meta(&state.db, imp_id)
                    .await?
                    .map(|m| m.original_filename)
                    .unwrap_or_else(|| "bid_sheet.xlsx".to_string());
                import_name_cache.insert(imp_id, meta.clone());
                meta
            };
            let amount = explicit_map[&item.id];
            offers_by_item.insert(
                item.id,
                CandidateOffer {
                    auction_item_id: item.id,
                    import_id: imp_id,
                    original_filename: filename,
                    source_item_id: item.source_item_id,
                    quantity: item.quantity,
                    amount,
                },
            );
        }
    }

    if offers_by_item.is_empty() {
        return Err(AppError::validation_fields(
            "Enter at least one Unit Offer Price before submitting",
            vec![FieldError::with_code(
                "entries",
                "NO_OFFERS_TO_SUBMIT",
                "No pending draft or new offers were found for submission",
            )],
        ));
    }

    let actor_username = resolve_user_handle(customer);

    // Evaluate deterministic statistical price-range warnings before saving.
    let pricing_threshold =
        crate::modules::pricing::repository::get_active_threshold(&state.db).await?;
    let offer_pairs: Vec<(Uuid, Decimal)> = offers_by_item
        .values()
        .map(|o| (o.auction_item_id, o.amount))
        .collect();
    let price_warnings = crate::modules::pricing::service::evaluate_submission_prices_in_tx(
        &mut tx,
        &pricing_threshold,
        &offer_pairs,
    )
    .await?;
    let price_warning_count = price_warnings.len();

    let (bid_id, submitted_at) = repository::insert_bid_header_in_tx(
        &mut tx,
        auction_id,
        customer.user_id,
        header_import_id,
        submission_type.as_str(),
        &actor_username,
        cleaned_idempotency.as_deref(),
        cleaned_notes.as_deref(),
        repository::BidSource::WEB,
    )
    .await?;

    struct FileAccum {
        import_id: Uuid,
        original_filename: String,
        submitted_count: usize,
        revised_count: usize,
        unchanged_count: usize,
        total_offer_value: Decimal,
    }

    let mut per_file: BTreeMap<String, FileAccum> = BTreeMap::new();
    let mut total_submitted = 0_usize;
    let mut total_revised = 0_usize;
    let mut total_unchanged = 0_usize;
    let mut total_offer_value = Decimal::ZERO;
    let mut clear_draft_ids: Vec<Uuid> = Vec::with_capacity(offers_by_item.len());
    let mut revision_samples: Vec<serde_json::Value> = Vec::new();
    let mut learned_bid_entries: Vec<(Uuid, Uuid, Decimal, chrono::DateTime<Utc>)> = Vec::new();

    for offer in offers_by_item.into_values() {
        let entry = per_file
            .entry(format!("{}_{}", offer.original_filename, offer.import_id))
            .or_insert_with(|| FileAccum {
                import_id: offer.import_id,
                original_filename: offer.original_filename.clone(),
                submitted_count: 0,
                revised_count: 0,
                unchanged_count: 0,
                total_offer_value: Decimal::ZERO,
            });

        let line_value = offer.amount * Decimal::from(offer.quantity);

        if let Some(existing) =
            repository::find_active_bid_item_for_update(&mut tx, customer.user_id, offer.auction_item_id)
                .await?
        {
            if existing.status == "locked" {
                return Err(AppError::validation_fields(
                    format!("Listing '{}' has a locked bid and can no longer be revised", offer.source_item_id),
                    vec![FieldError::with_code(
                        "auction_item_id",
                        "BID_LOCKED",
                        "Locked bids cannot be modified",
                    )],
                ));
            }
            if existing.amount == offer.amount {
                entry.unchanged_count += 1;
                total_unchanged += 1;
                entry.total_offer_value += line_value;
                total_offer_value += line_value;
            } else {
                let warn_opt = price_warnings.get(&offer.auction_item_id);
                let warn_triggered = warn_opt.is_some();
                let warn_ack = warn_triggered && acknowledge_price_warnings;
                let warn_details = warn_opt.and_then(|w| serde_json::to_value(w).ok());

                repository::revise_bid_item_in_tx(
                    &mut tx,
                    existing.id,
                    bid_id,
                    existing.amount,
                    offer.amount,
                    &actor_username,
                    customer.user_id,
                    cleaned_notes.as_deref(),
                    warn_triggered,
                    warn_ack,
                    warn_details,
                )
                .await?;
                learned_bid_entries.push((
                    existing.id,
                    offer.auction_item_id,
                    offer.amount,
                    submitted_at,
                ));
                entry.revised_count += 1;
                total_revised += 1;
                if revision_samples.len() < 25 {
                    revision_samples.push(json!({
                        "listing_id": offer.source_item_id,
                        "original_filename": offer.original_filename,
                        "previous_price": format_money(existing.amount),
                        "new_price": format_money(offer.amount),
                    }));
                }
                entry.total_offer_value += line_value;
                total_offer_value += line_value;
            }
        } else {
            let warn_opt = price_warnings.get(&offer.auction_item_id);
            let warn_triggered = warn_opt.is_some();
            let warn_ack = warn_triggered && acknowledge_price_warnings;
            let warn_details = warn_opt.and_then(|w| serde_json::to_value(w).ok());

            let bid_item_id = repository::insert_bid_item_in_tx(
                &mut tx,
                bid_id,
                auction_id,
                offer.auction_item_id,
                Some(offer.import_id),
                customer.user_id,
                &actor_username,
                offer.amount,
                warn_triggered,
                warn_ack,
                warn_details,
            )
            .await?;
            learned_bid_entries.push((
                bid_item_id,
                offer.auction_item_id,
                offer.amount,
                submitted_at,
            ));
            entry.submitted_count += 1;
            total_submitted += 1;
            entry.total_offer_value += line_value;
            total_offer_value += line_value;
        }

        clear_draft_ids.push(offer.auction_item_id);
    }

    repository::delete_drafts_for_items_in_tx(&mut tx, customer.user_id, &clear_draft_ids).await?;

    // Continuously learn price ranges from newly submitted / revised customer bids.
    if !learned_bid_entries.is_empty() {
        crate::modules::pricing::service::learn_from_submitted_bids_in_tx(
            &mut tx,
            &learned_bid_entries,
        )
        .await?;
    }

    let audit_action = match submission_type {
        BidSubmissionType::Individual => actions::BID_SUBMITTED,
        BidSubmissionType::Bulk => actions::BID_BULK_SUBMITTED,
    };

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(audit_action, "bid")
            .actor(Some(customer.user_id))
            .entity_id(Some(bid_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": auction_id,
                "submission_type": submission_type.as_str(),
                "submitted_username": actor_username,
                "total_submitted": total_submitted,
                "total_revised": total_revised,
                "total_unchanged": total_unchanged,
                "file_count": per_file.len(),
                "total_offer_value": format_money(total_offer_value),
            })),
    )
    .await?;

    if total_revised > 0 {
        audit_service::record_in_tx(
            &mut tx,
            AuditEvent::new(actions::BID_REVISED, "bid")
                .actor(Some(customer.user_id))
                .entity_id(Some(bid_id))
                .request_context(
                    ctx.ip_address.clone(),
                    ctx.user_agent.clone(),
                    Some(ctx.request_id.clone()),
                )
                .metadata(json!({
                    "auction_id": auction_id,
                    "submission_type": submission_type.as_str(),
                    "submitted_username": actor_username,
                    "revised_count": total_revised,
                    "revisions_truncated": total_revised > revision_samples.len(),
                    "revisions": revision_samples,
                })),
        )
        .await?;
    }

    tx.commit().await?;

    let files = per_file
        .into_values()
        .map(|f| SubmittedFileSummary {
            import_id: f.import_id,
            customer_filename: build_customer_bid_filename(
                &f.original_filename,
                &actor_username,
                "xlsx",
            ),
            original_filename: f.original_filename,
            submitted_count: f.submitted_count,
            revised_count: f.revised_count,
            unchanged_count: f.unchanged_count,
            total_offer_value: format_money(f.total_offer_value),
        })
        .collect();

    Ok(BidSubmissionResponse {
        bid_id,
        auction_id,
        submission_type,
        submitted_username: actor_username,
        total_submitted,
        total_revised,
        total_unchanged,
        total_offer_value: format_money(total_offer_value),
        price_warning_count,
        submitted_at,
        files,
    })
}

/// Withdraw an active bid item owned by the customer while the auction is still open.
pub async fn withdraw_bid_item(
    state: &AppState,
    ctx: &ClientContext,
    customer: &AuthenticatedUser,
    bid_item_id: Uuid,
) -> AppResult<()> {
    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_bid_item_by_id_for_update(&mut tx, bid_item_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid item was not found"))?;

    if existing.customer_id != customer.user_id {
        return Err(AppError::forbidden("You can only withdraw your own bids"));
    }
    if existing.status == "locked" {
        return Err(AppError::validation_fields(
            "Locked bids cannot be withdrawn",
            vec![FieldError::with_code(
                "bid_item_id",
                "BID_LOCKED",
                "This auction is closed and bids are permanently locked",
            )],
        ));
    }
    if existing.status == "withdrawn" {
        return Ok(());
    }

    let auction = repository::find_accessible_auction_in_tx(&mut tx, existing.auction_id, customer)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    ensure_bidding_open(&auction)?;

    repository::withdraw_bid_item_in_tx(&mut tx, bid_item_id).await?;
    repository::delete_draft_in_tx(&mut tx, customer.user_id, existing.auction_item_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BID_WITHDRAWN, "bid_item")
            .actor(Some(customer.user_id))
            .entity_id(Some(bid_item_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": existing.auction_id,
                "auction_item_id": existing.auction_item_id,
                "previous_amount": format_money(existing.amount),
            })),
    )
    .await?;

    tx.commit().await?;
    Ok(())
}

/// List the customer's submitted bid files (strictly scoped to `customer.user_id`).
pub async fn list_my_submitted_files(
    state: &AppState,
    customer: &AuthenticatedUser,
    auction_id: Option<Uuid>,
) -> AppResult<Vec<CustomerSubmittedFileResponse>> {
    let rows =
        repository::list_customer_submitted_files(&state.db, Some(customer.user_id), auction_id)
            .await?;
    Ok(rows.into_iter().map(submitted_file_row_to_response).collect())
}

/// Paginated bid history for the authenticated customer.
pub async fn list_my_bids(
    state: &AppState,
    customer: &AuthenticatedUser,
    query: MyBidsQuery,
) -> AppResult<(Vec<MyBidItemResponse>, PaginationMeta)> {
    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(50)),
    };
    let (rows, total) =
        repository::list_my_bid_items(&state.db, customer.user_id, &query, pagination.clone())
            .await?;

    let items = rows
        .into_iter()
        .map(|row| {
            let status = BidItemStatus::from_str(&row.status).unwrap_or(BidItemStatus::Submitted);
            let line_total = format_money(row.amount * Decimal::from(row.quantity));
            MyBidItemResponse {
                bid_item_id: row.bid_item_id,
                bid_id: row.bid_id,
                auction_id: row.auction_id,
                auction_title: row.auction_title,
                auction_status: row.auction_status,
                import_id: row.import_id,
                original_filename: row.original_filename,
                auction_item_id: row.auction_item_id,
                source_item_id: row.source_item_id,
                category: row.category,
                grade: row.grade,
                description: row.description,
                quantity: row.quantity,
                unit_offer_price: format_money(row.amount),
                line_total,
                status,
                submitted_username: row.submitted_username,
                submitted_at: row.submitted_at,
                revision_count: row.revision_count,
            }
        })
        .collect();

    Ok((
        items,
        PaginationMeta::new(pagination.page(), pagination.per_page(), total),
    ))
}

/// Fetch immutable revision history for a single bid item (customer owns it, or admin).
pub async fn list_bid_item_revisions(
    state: &AppState,
    auth: &AuthenticatedUser,
    bid_item_id: Uuid,
) -> AppResult<Vec<BidRevisionResponse>> {
    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_bid_item_by_id_for_update(&mut tx, bid_item_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid item was not found"))?;
    tx.rollback().await?;

    if !auth.is_admin() && existing.customer_id != auth.user_id {
        return Err(AppError::forbidden("You can only view revision history for your own bids"));
    }

    let rows = repository::list_bid_revisions(&state.db, bid_item_id).await?;
    Ok(rows
        .into_iter()
        .map(|r| BidRevisionResponse {
            id: r.id,
            bid_item_id: r.bid_item_id,
            revision_number: r.revision_number,
            previous_amount: format_money(r.previous_amount),
            new_amount: format_money(r.new_amount),
            reason: r.reason,
            changed_by_username: r.changed_by_username,
            created_at: r.created_at,
        })
        .collect())
}

/// Generate a downloadable individual customer bid file (`<original_stem>_<username>.xlsx|.csv`)
/// preserving exact Verizon columns + attaching the `Username` column on every bid submitted.
pub async fn download_customer_bid_file(
    state: &AppState,
    ctx: &ClientContext,
    auth: &AuthenticatedUser,
    import_id: Uuid,
    target_customer_id: Uuid,
    query: DownloadBidFileQuery,
) -> AppResult<DownloadFilePayload> {
    if !auth.is_admin() && auth.user_id != target_customer_id {
        return Err(AppError::forbidden("You can only download your own submitted bid sheets"));
    }

    let meta = repository::find_bid_sheet_meta(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid sheet was not found"))?;

    let _auction = repository::find_accessible_auction(&state.db, meta.auction_id, auth)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let username = repository::find_username_by_id(&state.db, target_customer_id)
        .await?
        .ok_or_else(|| AppError::not_found("Customer account was not found"))?;

    let include_unbid = query.include_unbid_rows.unwrap_or(true);
    let rows = repository::list_individual_customer_sheet_rows(
        &state.db,
        import_id,
        target_customer_id,
        include_unbid,
    )
    .await?;

    let sale_code = meta.sale_code();
    let mapping: ColumnMapping = serde_json::from_value(meta.column_mapping).unwrap_or_default();
    let offer_col = mapping.effective_offer_price_column().to_string();

    let table_rows: Vec<_> = rows
        .iter()
        .map(|row| (json_value_to_cell_map(&row.raw_row_data), row.amount))
        .collect();
    let table = bid_sheet_table(
        &sale_code,
        &json_value_to_string_vec(&meta.working_headers),
        mapping.source_item_id.as_deref().unwrap_or("Listing Id"),
        &offer_col,
        &table_rows,
    );
    let row_count = table_rows.len();

    let normalized_format = match query.format.as_deref().map(str::trim) {
        Some(f) if f.eq_ignore_ascii_case("csv") => "csv",
        _ => "xlsx",
    };
    let (content_type, bytes) = if normalized_format == "csv" {
        ("text/csv; charset=utf-8".to_string(), table.to_csv()?)
    } else {
        (
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string(),
            table.to_xlsx()?,
        )
    };
    let filename = naming::bidder_sheet_filename(&username, &sale_code, normalized_format);

    let audit_action = if auth.is_admin() && auth.user_id != target_customer_id {
        actions::BID_CUSTOMER_FILE_DOWNLOADED
    } else {
        actions::BID_FILE_DOWNLOADED
    };

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(audit_action, "import")
            .actor(Some(auth.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": meta.auction_id,
                "customer_id": target_customer_id,
                "customer_username": username,
                "filename": filename,
                "format": normalized_format,
                "include_unbid_rows": include_unbid,
                "row_count": row_count,
            })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename,
        content_type,
        bytes,
    })
}

/// Admin overview of all bid sheets, auction KPIs, and every individual customer bid file.
pub async fn get_admin_auction_bid_overview(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<AdminAuctionBidOverviewResponse> {
    let auction = repository::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let summary = repository::fetch_admin_auction_bid_overview(&state.db, auction_id).await?;
    let sheet_rows = repository::list_admin_bid_sheet_summaries(&state.db, auction_id).await?;
    let customer_file_rows =
        repository::list_customer_submitted_files(&state.db, None, Some(auction_id)).await?;
    let deduction_map = load_auction_deduction_map(state, auction_id).await?;

    // Compute exact adjusted net totals, margins, and Option A skipped counts across all priced lots
    let priced_rows =
        repository::fetch_all_aggregated_bids_for_export(&state.db, auction_id, None, false)
            .await?;

    struct SheetDeductTotals {
        adjusted_total: Decimal,
        margin_total: Decimal,
        skipped_count: i64,
    }

    let mut per_sheet_totals: HashMap<Uuid, SheetDeductTotals> = HashMap::new();
    let mut auction_adjusted_total = Decimal::ZERO;
    let mut auction_margin_total = Decimal::ZERO;
    let mut auction_skipped_count = 0_i64;

    for row in &priced_rows {
        let Some(unit_price) = row.winning_unit_price else {
            continue;
        };
        let qty = Decimal::from(row.quantity);
        let outcome = deduction_map.resolve(row.into(), unit_price);
        let adj_ext = (outcome.adjusted_unit_price * qty).round_dp(2);
        let margin_ext = (outcome.applied_deduction * qty).round_dp(2);

        auction_adjusted_total += adj_ext;
        auction_margin_total += margin_ext;
        if outcome.deduction_skipped {
            auction_skipped_count += 1;
        }

        if let Some(imp_id) = row.import_id {
            let entry = per_sheet_totals
                .entry(imp_id)
                .or_insert(SheetDeductTotals {
                    adjusted_total: Decimal::ZERO,
                    margin_total: Decimal::ZERO,
                    skipped_count: 0,
                });
            entry.adjusted_total += adj_ext;
            entry.margin_total += margin_ext;
            if outcome.deduction_skipped {
                entry.skipped_count += 1;
            }
        }
    }

    let sheets = sheet_rows
        .into_iter()
        .map(|row| {
            let mapping: ColumnMapping =
                serde_json::from_value(row.column_mapping).unwrap_or_default();
            let offer_price_column = mapping.effective_offer_price_column().to_string();
            let mut headers = json_value_to_string_vec(&row.working_headers);
            if !headers.iter().any(|h| h == &offer_price_column) {
                headers.push(offer_price_column.clone());
            }
            let (override_opt, effective_amt, scope) =
                deduction_map.rule_for_sheet(Some(row.import_id));
            let sheet_totals = per_sheet_totals.get(&row.import_id);

            AdminBidSheetSummaryResponse {
                import_id: row.import_id,
                auction_batch_id: row.auction_batch_id,
                batch_name: row.batch_name,
                original_stem: original_filename_stem(&row.original_filename),
                original_filename: row.original_filename,
                worksheet_name: row.worksheet_name,
                headers,
                offer_price_column,
                total_listings: row.total_listings,
                listings_with_bids: row.listings_with_bids,
                participating_customers: row.participating_customers,
                total_active_bids: row.total_active_bids,
                tied_listings: row.tied_listings,
                highest_bid_total_value: format_money(row.highest_bid_total_value),
                adjusted_bid_total_value: format_money(
                    sheet_totals
                        .map(|t| t.adjusted_total)
                        .unwrap_or(row.highest_bid_total_value),
                ),
                margin_total_value: format_money(
                    sheet_totals.map(|t| t.margin_total).unwrap_or(Decimal::ZERO),
                ),
                deduction_skipped_count: sheet_totals.map(|t| t.skipped_count).unwrap_or(0),
                configured_deduction: override_opt.map(format_money),
                effective_deduction: format_money(effective_amt),
                deduction_scope: scope.to_string(),
            }
        })
        .collect();

    let customer_files = customer_file_rows
        .into_iter()
        .map(submitted_file_row_to_response)
        .collect();

    Ok(AdminAuctionBidOverviewResponse {
        auction_id: auction.id,
        auction_title: auction.title,
        auction_status: auction.status,
        total_sheets: summary.total_sheets,
        total_listings: summary.total_listings,
        listings_with_bids: summary.listings_with_bids,
        participating_customers: summary.participating_customers,
        total_active_bids: summary.total_active_bids,
        tied_listings: summary.tied_listings,
        highest_bid_total_value: format_money(summary.highest_bid_total_value),
        adjusted_bid_total_value: format_money(auction_adjusted_total),
        total_margin_value: format_money(auction_margin_total),
        deduction_skipped_count: auction_skipped_count,
        global_deduction: deduction_map.global_deduction.map(format_money),
        has_any_deductions: deduction_map.has_any_deductions(),
        sheets,
        customer_files,
    })
}

/// Paginated admin Aggregated Highest-Bid Excel grid per `Listing Id` (with live invisible deduction math).
pub async fn list_admin_aggregated_bids(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    query: AdminAggregatedBidsQuery,
) -> AppResult<(Vec<AdminAggregatedBidResponse>, PaginationMeta)> {
    let _auction = repository::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let deduction_map = load_auction_deduction_map(state, auction_id).await?;

    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(100)),
    };
    let (rows, total) =
        repository::list_admin_aggregated_bids(&state.db, auction_id, &query, pagination.clone())
            .await?;

    let items = rows
        .into_iter()
        .map(|row| {
            let cells = json_value_to_cell_map(&row.raw_row_data);
            let qty = Decimal::from(row.quantity);
            let extended_total = row
                .winning_unit_price
                .map(|p| format_money(p * qty));
            let original_stem = original_filename_stem(&row.original_filename);

            let (
                deduction_amount,
                configured_deduction,
                deduction_scope,
                adjusted_unit_price,
                adjusted_extended_total,
                margin_total,
                deduction_skipped,
            ) = if let Some(unit_price) = row.winning_unit_price {
                let outcome = deduction_map.resolve((&row).into(), unit_price);
                (
                    format_money(outcome.applied_deduction),
                    format_money(outcome.configured_deduction),
                    outcome.scope.to_string(),
                    Some(format_money(outcome.adjusted_unit_price)),
                    Some(format_money(outcome.adjusted_unit_price * qty)),
                    Some(format_money(outcome.applied_deduction * qty)),
                    outcome.deduction_skipped,
                )
            } else {
                let (_, eff_rule, scope) = deduction_map.rule_for_sheet(row.import_id);
                (
                    format_money(Decimal::ZERO),
                    format_money(eff_rule),
                    scope.to_string(),
                    None,
                    None,
                    None,
                    false,
                )
            };

            AdminAggregatedBidResponse {
                auction_item_id: row.auction_item_id,
                auction_id: row.auction_id,
                auction_batch_id: row.auction_batch_id,
                import_id: row.import_id,
                original_filename: row.original_filename,
                original_stem,
                source_item_id: row.source_item_id,
                source_row_number: row.source_row_number,
                category: row.category,
                grade: row.grade,
                description: row.description,
                quantity: row.quantity,
                cells,
                winning_bid_item_id: row.winning_bid_item_id,
                winning_customer_id: row.winning_customer_id,
                winning_username: row.winning_username,
                winning_unit_price: row.winning_unit_price.map(format_money),
                extended_total,
                deduction_amount,
                configured_deduction,
                deduction_scope,
                adjusted_unit_price,
                adjusted_extended_total,
                margin_total,
                deduction_skipped,
                winning_submitted_at: row.winning_submitted_at,
                bid_count: row.bid_count,
                tied_bid_count: row.tied_bid_count,
                has_tie: row.tied_bid_count > 1,
                runner_up_price: row.runner_up_price.map(format_money),
                has_tie_override: row.has_tie_override,
                tie_override_reason: row.tie_override_reason,
                price_warning_triggered: row.price_warning_triggered,
                price_warning_acknowledged: row.price_warning_acknowledged,
                price_warning_summary: row
                    .price_warning_details
                    .as_ref()
                    .and_then(|v| v.get("message"))
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned),
            }
        })
        .collect();

    Ok((
        items,
        PaginationMeta::new(pagination.page(), pagination.per_page(), total),
    ))
}

/// Fetch an auction's active invisible deduction configuration (Global + Per-File).
pub async fn get_auction_deductions(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<AuctionDeductionsResponse> {
    let _auction = repository::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let rows = repository::list_auction_deductions(&state.db, auction_id).await?;
    let map = AuctionDeductionMap::from_rows(&rows);
    let updated_by_import: HashMap<Uuid, chrono::DateTime<Utc>> = rows
        .iter()
        .filter_map(|r| r.import_id.map(|id| (id, r.updated_at)))
        .collect();

    let (winner_rule, winner_rule_affected_lots) =
        repository::fetch_winner_rule(&state.db, auction_id).await?;
    let bidders = repository::list_auction_bidders(&state.db, auction_id)
        .await?
        .into_iter()
        .map(|(customer_id, label, is_offline)| BidderDeductionResponse {
            customer_id,
            label,
            is_offline,
            override_amount: map.per_customer.get(&customer_id).copied().map(format_money),
        })
        .collect();
    let sheets = repository::list_admin_bid_sheet_summaries(&state.db, auction_id).await?;
    let files = sheets
        .into_iter()
        .map(|s| {
            let (override_opt, effective_amt, scope) = map.rule_for_sheet(Some(s.import_id));
            FileDeductionResponse {
                import_id: s.import_id,
                original_stem: original_filename_stem(&s.original_filename),
                original_filename: s.original_filename,
                override_amount: override_opt.map(format_money),
                effective_amount: format_money(effective_amt),
                scope: scope.to_string(),
                updated_at: updated_by_import.get(&s.import_id).copied(),
            }
        })
        .collect();

    Ok(AuctionDeductionsResponse {
        auction_id,
        global_deduction: map.global_deduction.map(format_money),
        notes: map.notes,
        updated_at: map.updated_at,
        files,
        bidders,
        winner_rule,
        winner_rule_affected_lots,
    })
}

/// Atomically save Global (All Aggregation) and/or Per-File invisible unit price deductions.
pub async fn update_auction_deductions(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    payload: UpdateAuctionDeductionsRequest,
) -> AppResult<AuctionDeductionsResponse> {
    let _auction = repository::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let mut field_errors = Vec::new();

    let global_deduction = match payload
        .global_deduction
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => match parse_non_negative_deduction(raw) {
            Ok(dec) => Some(dec),
            Err(msg) => {
                field_errors.push(FieldError::with_code(
                    "global_deduction",
                    "INVALID_DEDUCTION",
                    msg,
                ));
                None
            }
        },
        None => None,
    };

    let mut parsed_files: Vec<(Uuid, Decimal)> = Vec::new();
    let mut seen_imports: HashMap<Uuid, usize> = HashMap::new();

    for (idx, item) in payload.file_deductions.iter().enumerate() {
        let Some(raw) = item
            .deduction_amount
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };

        match parse_non_negative_deduction(raw) {
            Ok(dec) => {
                if let Some(&pos) = seen_imports.get(&item.import_id) {
                    parsed_files[pos].1 = dec;
                } else {
                    seen_imports.insert(item.import_id, parsed_files.len());
                    parsed_files.push((item.import_id, dec));
                }
            }
            Err(msg) => {
                field_errors.push(FieldError::with_code(
                    format!("file_deductions[{idx}].deduction_amount"),
                    "INVALID_DEDUCTION",
                    msg,
                ));
            }
        }
    }

    let mut parsed_customers: Option<BTreeMap<Uuid, Decimal>> =
        payload.customer_deductions.as_ref().map(|_| BTreeMap::new());
    for (idx, item) in payload.customer_deductions.iter().flatten().enumerate() {
        let raw = item.deduction_amount.as_deref().map(str::trim).unwrap_or("");
        if raw.is_empty() {
            continue;
        }
        match parse_non_negative_deduction(raw) {
            Ok(amount) => {
                if let Some(map) = parsed_customers.as_mut() {
                    map.insert(item.customer_id, amount);
                }
            }
            Err(msg) => field_errors.push(FieldError::with_code(
                format!("customer_deductions[{idx}].deduction_amount"),
                "INVALID_DEDUCTION",
                msg,
            )),
        }
    }
    let parsed_customers: Option<Vec<(Uuid, Decimal)>> =
        parsed_customers.map(|map| map.into_iter().collect());

    if let Some(rule) = payload.winner_rule.as_deref() {
        if !matches!(rule, "highest_bid" | "highest_after_commission") {
            field_errors.push(FieldError::with_code(
                "winner_rule",
                "INVALID_WINNER_RULE",
                "Choose highest_bid or highest_after_commission",
            ));
        }
    }

    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "One or more unit price deduction values are invalid",
            field_errors,
        ));
    }

    let cleaned_notes = payload
        .notes
        .as_deref()
        .map(|s| sanitize_text(s, 500))
        .filter(|s| !s.is_empty());

    let mut tx = database::begin_tx(&state.db).await?;
    let valid_imports =
        repository::list_published_import_ids_for_auction_in_tx(&mut tx, auction_id).await?;
    for &(imp_id, _) in &parsed_files {
        if !valid_imports.contains(&imp_id) {
            return Err(AppError::validation_fields(
                "One or more bid files do not belong to this auction",
                vec![FieldError::with_code(
                    "file_deductions",
                    "INVALID_IMPORT_ID",
                    "Per-file deductions can only target published bid sheets in this auction",
                )],
            ));
        }
    }

    let customer_ids: Vec<Uuid> = parsed_customers.iter().flatten().map(|(id, _)| *id).collect();
    if !repository::all_customers_exist_in_tx(&mut tx, &customer_ids).await? {
        return Err(AppError::validation_fields(
            "One or more bidders were not found",
            vec![FieldError::with_code(
                "customer_deductions",
                "INVALID_CUSTOMER_ID",
                "Per-bidder commission can only target existing bidders",
            )],
        ));
    }
    if let Some(rule) = payload.winner_rule.as_deref() {
        repository::set_winner_rule_in_tx(&mut tx, auction_id, rule).await?;
    }

    repository::replace_auction_deductions_in_tx(
        &mut tx,
        auction_id,
        global_deduction,
        &parsed_files,
        parsed_customers.as_deref(),
        cleaned_notes.as_deref(),
        admin.user_id,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BID_DEDUCTIONS_UPDATED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "global_deduction": global_deduction.map(format_money),
                "per_file_count": parsed_files.len(),
                "per_file_overrides": parsed_files
                    .iter()
                    .map(|(id, amt)| json!({ "import_id": id, "amount": format_money(*amt) }))
                    .collect::<Vec<_>>(),
                "per_customer_overrides": parsed_customers
                    .iter()
                    .flatten()
                    .map(|(id, amt)| json!({ "customer_id": id, "amount": format_money(*amt) }))
                    .collect::<Vec<_>>(),
                "winner_rule": payload.winner_rule,
            })),
    )
    .await?;

    tx.commit().await?;

    get_auction_deductions(state, admin, auction_id).await
}

/// Clear all invisible deductions for an auction back to `$0.00`.
pub async fn clear_auction_deductions(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<AuctionDeductionsResponse> {
    let _auction = repository::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let mut tx = database::begin_tx(&state.db).await?;
    let removed = repository::clear_auction_deductions_in_tx(&mut tx, auction_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BID_DEDUCTIONS_CLEARED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "cleared": true,
                "cleared_rules_count": removed,
            })),
    )
    .await?;

    tx.commit().await?;

    get_auction_deductions(state, admin, auction_id).await
}

/// Admin preview of one individual customer's bid sheet for a specific Verizon file.
pub async fn preview_admin_customer_sheet(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    import_id: Uuid,
    customer_id: Uuid,
    include_unbid_rows: bool,
) -> AppResult<Vec<AdminCustomerSheetPreviewRow>> {
    let _auction = repository::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    let meta = repository::find_bid_sheet_meta(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid sheet was not found"))?;
    if meta.auction_id != auction_id {
        return Err(AppError::not_found("Bid sheet does not belong to this auction"));
    }

    let rows = repository::list_individual_customer_sheet_rows(
        &state.db,
        import_id,
        customer_id,
        include_unbid_rows,
    )
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let cells = json_value_to_cell_map(&row.raw_row_data);
            let line_total = row
                .amount
                .map(|p| format_money(p * Decimal::from(row.quantity)));
            let status = row
                .status
                .as_deref()
                .and_then(|s| BidItemStatus::from_str(s).ok());
            AdminCustomerSheetPreviewRow {
                auction_item_id: row.auction_item_id,
                source_item_id: row.source_item_id,
                source_row_number: row.source_row_number,
                quantity: row.quantity,
                cells,
                unit_offer_price: row.amount.map(format_money),
                username: row.submitted_username,
                line_total,
                status,
                submitted_at: row.submitted_at,
            }
        })
        .collect())
}

/// Inspect all competing customer bids on a single `Listing Id`.
pub async fn list_competing_bids(
    state: &AppState,
    auction_item_id: Uuid,
) -> AppResult<Vec<CompetingBidResponse>> {
    let rows = repository::list_competing_bids(&state.db, auction_item_id).await?;
    Ok(rows
        .into_iter()
        .map(|r| CompetingBidResponse {
            bid_item_id: r.bid_item_id,
            bid_id: r.bid_id,
            customer_id: r.customer_id,
            username: r.username,
            full_name: r.full_name,
            company_name: r.company_name,
            unit_offer_price: format_money(r.amount),
            status: BidItemStatus::from_str(&r.status).unwrap_or(BidItemStatus::Submitted),
            submitted_at: r.submitted_at,
            revision_count: r.revision_count,
            is_current_winner: r.is_current_winner,
            is_tie_override: r.is_tie_override,
            price_warning_triggered: r.price_warning_triggered,
            price_warning_acknowledged: r.price_warning_acknowledged,
            price_warning_summary: r
                .price_warning_details
                .as_ref()
                .and_then(|v| v.get("message"))
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned),
        })
        .collect())
}

/// Explicitly select the winning customer among tied highest bids for an auction item.
pub async fn set_tie_override(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_item_id: Uuid,
    payload: TieOverrideRequest,
) -> AppResult<Vec<CompetingBidResponse>> {
    let competing = repository::list_competing_bids(&state.db, auction_item_id).await?;
    if competing.is_empty() {
        return Err(AppError::not_found("No active bids exist for this listing"));
    }


    let selected = competing
        .iter()
        .find(|b| b.bid_item_id == payload.selected_bid_item_id)
        .ok_or_else(|| {
            AppError::validation_fields(
                "Selected bid does not exist on this listing",
                vec![FieldError::with_code(
                    "selected_bid_item_id",
                    "BID_NOT_FOUND",
                    "Choose one of the active highest bids on this listing",
                )],
            )
        })?;

    let is_top = selected.rank_amount == selected.max_rank_amount;
    if !is_top && !payload.force {
        return Err(AppError::validation_fields(
            "This is not the leading bid on the listing",
            vec![FieldError::with_code(
                "selected_bid_item_id",
                "NOT_HIGHEST_BID",
                "Confirm that you want to award this listing to a lower bid",
            )],
        ));
    }

    let reason = payload
        .reason
        .as_deref()
        .map(|s| sanitize_text(s, 300))
        .filter(|s| !s.is_empty());

    let mut tx = database::begin_tx(&state.db).await?;
    let bid_row = repository::find_bid_item_by_id_for_update(&mut tx, selected.bid_item_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid item was not found"))?;

    repository::upsert_tie_override_in_tx(
        &mut tx,
        bid_row.auction_id,
        auction_item_id,
        selected.bid_item_id,
        selected.customer_id,
        &selected.username,
        reason.as_deref(),
        !is_top,
        admin.user_id,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BID_TIE_OVERRIDDEN, "auction_item")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_item_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "selected_bid_item_id": selected.bid_item_id,
                "selected_username": selected.username,
                "amount": format_money(selected.amount),
                "forced_below_top_bid": !is_top,
                "reason": reason,
            })),
    )
    .await?;

    tx.commit().await?;

    list_competing_bids(state, auction_item_id).await
}

/// Drop an admin's winner choice so the listing goes back to the automatic rule.
pub async fn clear_tie_override(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_item_id: Uuid,
) -> AppResult<Vec<CompetingBidResponse>> {
    let mut tx = database::begin_tx(&state.db).await?;
    repository::delete_tie_override_in_tx(&mut tx, auction_item_id).await?;
    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BID_TIE_OVERRIDDEN, "auction_item")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_item_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "cleared": true })),
    )
    .await?;
    tx.commit().await?;
    list_competing_bids(state, auction_item_id).await
}

/// Hand-edit (or reset) the price sent to Verizon for one listing.
///
/// The winning bidder still pays their own bid, so the price can never exceed it.
pub async fn set_submission_price(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_item_id: Uuid,
    payload: SubmissionPriceRequest,
) -> AppResult<()> {
    let invalid = |message: String| {
        AppError::validation_fields(
            "The Verizon price is not valid",
            vec![FieldError::with_code("unit_price", "INVALID_PRICE", message)],
        )
    };
    let competing = repository::list_competing_bids(&state.db, auction_item_id).await?;
    let winner = competing
        .iter()
        .find(|b| b.is_current_winner)
        .ok_or_else(|| AppError::not_found("No active bids exist for this listing"))?;

    let price = match payload.unit_price.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            let price = parse_positive_offer_price(raw).map_err(invalid)?;
            if price > winner.amount {
                return Err(invalid(format!(
                    "Must not be above {}'s own bid of ${}",
                    winner.username,
                    format_money(winner.amount)
                )));
            }
            Some(price)
        }
        None => None,
    };

    let mut tx = database::begin_tx(&state.db).await?;
    let bid = repository::find_bid_item_by_id_for_update(&mut tx, winner.bid_item_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bid item was not found"))?;
    repository::set_submission_price_in_tx(
        &mut tx,
        bid.auction_id,
        auction_item_id,
        price,
        admin.user_id,
    )
    .await?;
    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::BID_SUBMISSION_PRICE_EDITED, "auction_item")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_item_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": bid.auction_id,
                "winning_bid": format_money(winner.amount),
                "unit_price": price.map(format_money),
            })),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
