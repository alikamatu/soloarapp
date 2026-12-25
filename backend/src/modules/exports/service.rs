use std::collections::{BTreeMap, HashMap, HashSet};
use std::str::FromStr;

use rust_decimal::Decimal;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::service::sanitize_text;
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::modules::bidders::{naming, repository as bidders_repo};
use crate::modules::bidding::model::AdminAggregatedBidRow;
use crate::modules::bidding::repository as bidding_repo;
use crate::modules::bidding::service::{
    build_customer_bid_filename, format_money, load_auction_deduction_map, original_filename_stem,
    AuctionDeductionMap,
};
use crate::modules::imports::dto::DownloadFilePayload;
use crate::modules::imports::model::ColumnMapping;
use crate::modules::imports::parser::{json_value_to_cell_map, json_value_to_string_vec};
use crate::shared::{AppError, AppResult, FieldError, FileStorage, PaginationMeta, PaginationParams};

use super::dto::{
    AvailableExportColumnsResponse, CreateExportRequest, DownloadSnapshotQuery,
    ExportColumnDescriptor, ExportColumnsQuery, ExportResponse, ExportSettingsResponse,
    HighestBidSnapshotResponse, ListExportsQuery, ListSnapshotsQuery, UpdateExportSettingsRequest,
};
use super::generator::{
    filter_excluded_columns, generate_csv_bytes, generate_xlsx_workbook, resolve_export_filename,
    ExportSheetPayload,
};
use super::model::{
    ExportFileFormat, ExportPreferenceRow, ExportRecordRow, ExportStatus, ExportType,
    HighestBidSnapshotDraft, HighestBidSnapshotRow,
};
use super::repository;
use super::workbooks::{
    bid_sheet_table, is_bid_sheet_column, wess_table, LotFacts, Table, WessLine, WESS_COLUMNS,
};

const COMPUTED_AGGREGATED_COLUMNS: &[&str] = &[
    "Username",
    "Customer Highest Bid",
    "Invisible Deduction",
    "Estimated Margin",
    "Extended Total",
    "Bid Count",
    "Runner-Up Price",
    "Tie Flag",
    "Source File",
];

const COMPUTED_INDIVIDUAL_COLUMNS: &[&str] = &["Username", "Extended Total", "Bid Status"];

const COMPUTED_ALL_BIDS_COLUMNS: &[&str] = &[
    "Username",
    "Extended Total",
    "Is Highest",
    "Bid Status",
    "Submitted At",
    "Source File",
];

fn default_export_settings() -> ExportSettingsResponse {
    ExportSettingsResponse {
        default_format: ExportFileFormat::Xlsx,
        excluded_columns: vec![
            "Customer Highest Bid".to_string(),
            "Invisible Deduction".to_string(),
            "Estimated Margin".to_string(),
            "Bid Count".to_string(),
            "Runner-Up Price".to_string(),
            "Tie Flag".to_string(),
            "Source File".to_string(),
        ],
        default_filename_pattern: "{original_name}_highest_bids".to_string(),
        include_unbid_rows: true,
        preserve_worksheet_name: true,
        multi_sheet_default: true,
        updated_at: None,
    }
}

fn preference_row_to_response(row: ExportPreferenceRow) -> ExportSettingsResponse {
    let default_format =
        ExportFileFormat::from_str(&row.default_format).unwrap_or(ExportFileFormat::Xlsx);
    ExportSettingsResponse {
        default_format,
        excluded_columns: json_value_to_string_vec(&row.excluded_columns),
        default_filename_pattern: row.default_filename_pattern,
        include_unbid_rows: row.include_unbid_rows,
        preserve_worksheet_name: row.preserve_worksheet_name,
        multi_sheet_default: row.multi_sheet_default,
        updated_at: Some(row.updated_at),
    }
}

fn export_row_to_response(row: ExportRecordRow) -> ExportResponse {
    ExportResponse {
        id: row.id,
        auction_id: row.auction_id,
        auction_title: row.auction_title,
        auction_reference_code: row.auction_reference_code,
        auction_batch_id: row.auction_batch_id,
        import_id: row.import_id,
        source_original_filename: row.source_original_filename,
        customer_id: row.customer_id,
        customer_username: row.customer_username,
        export_type: ExportType::from_str(&row.export_type)
            .unwrap_or(ExportType::AggregatedHighest),
        format: ExportFileFormat::from_str(&row.format).unwrap_or(ExportFileFormat::Xlsx),
        status: ExportStatus::from_str(&row.status).unwrap_or(ExportStatus::Completed),
        filename: row.filename,
        original_filename_stem: row.original_filename_stem,
        sha256_checksum: row.sha256_checksum,
        byte_size: row.byte_size,
        row_count: row.row_count,
        aggregation_rule: row.aggregation_rule,
        excluded_columns: json_value_to_string_vec(&row.excluded_columns),
        included_columns: json_value_to_string_vec(&row.included_columns),
        include_unbid_rows: row.include_unbid_rows,
        multi_sheet: row.multi_sheet,
        data_snapshot: row.data_snapshot,
        error_message: row.error_message,
        created_by_email: row.created_by_email,
        completed_at: row.completed_at,
        created_at: row.created_at,
        snapshot_count: row.snapshot_count,
    }
}

fn snapshot_row_to_response(row: HighestBidSnapshotRow) -> HighestBidSnapshotResponse {
    HighestBidSnapshotResponse {
        id: row.id,
        export_id: row.export_id,
        auction_id: row.auction_id,
        import_id: row.import_id,
        auction_item_id: row.auction_item_id,
        source_item_id: row.source_item_id,
        original_filename: row.original_filename,
        worksheet_name: row.worksheet_name,
        quantity: row.quantity,
        winning_bid_item_id: row.winning_bid_item_id,
        winning_customer_id: row.winning_customer_id,
        winning_username: row.winning_username,
        winning_unit_price: row.winning_unit_price.map(format_money),
        extended_total: row.extended_total.map(format_money),
        deduction_amount: format_money(row.deduction_amount),
        deduction_scope: row.deduction_scope,
        adjusted_unit_price: row.adjusted_unit_price.map(format_money),
        adjusted_extended_total: row.adjusted_extended_total.map(format_money),
        bid_count: row.bid_count,
        runner_up_price: row.runner_up_price.map(format_money),
        has_tie: row.has_tie,
        row_snapshot: json_value_to_cell_map(&row.row_snapshot),
        created_at: row.created_at,
    }
}

fn sanitize_column_list(cols: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in cols {
        let cleaned = sanitize_text(raw, 100);
        if cleaned.is_empty() {
            continue;
        }
        let key = cleaned.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(cleaned);
        }
    }
    out
}

/// Fetch saved default export/download preferences for the authenticated admin.
pub async fn get_export_settings(
    state: &AppState,
    admin: &AuthenticatedUser,
) -> AppResult<ExportSettingsResponse> {
    match repository::find_export_preferences(&state.db, admin.user_id).await? {
        Some(row) => Ok(preference_row_to_response(row)),
        None => Ok(default_export_settings()),
    }
}

/// Persist admin default export/download preferences.
pub async fn update_export_settings(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    payload: UpdateExportSettingsRequest,
) -> AppResult<ExportSettingsResponse> {
    let pattern = sanitize_text(&payload.default_filename_pattern, 120);
    if pattern.is_empty() {
        return Err(AppError::validation_fields(
            "Default filename pattern cannot be empty",
            vec![FieldError::with_code(
                "default_filename_pattern",
                "REQUIRED",
                "Enter a default filename or token pattern such as {original_name}_highest_bids",
            )],
        ));
    }

    let cleaned_excluded = sanitize_column_list(&payload.excluded_columns);
    let excluded_json = serde_json::to_value(&cleaned_excluded)
        .map_err(|err| AppError::internal(format!("failed to serialize excluded_columns: {err}")))?;

    let mut tx = database::begin_tx(&state.db).await?;
    let updated = repository::upsert_export_preferences_in_tx(
        &mut tx,
        admin.user_id,
        payload.default_format.as_str(),
        &excluded_json,
        &pattern,
        payload.include_unbid_rows,
        payload.preserve_worksheet_name,
        payload.multi_sheet_default,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::EXPORT_SETTINGS_UPDATED, "export_preferences")
            .actor(Some(admin.user_id))
            .entity_id(Some(updated.id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "default_format": payload.default_format.as_str(),
                "excluded_columns": cleaned_excluded,
                "default_filename_pattern": pattern,
                "include_unbid_rows": payload.include_unbid_rows,
                "preserve_worksheet_name": payload.preserve_worksheet_name,
                "multi_sheet_default": payload.multi_sheet_default,
            })),
    )
    .await?;

    tx.commit().await?;
    Ok(preference_row_to_response(updated))
}

/// Discover the ordered list of original + computed columns for an export scope so the admin can
/// pick exact `except columns` checkboxes in the UI.
pub async fn list_available_export_columns(
    state: &AppState,
    admin: &AuthenticatedUser,
    query: ExportColumnsQuery,
) -> AppResult<AvailableExportColumnsResponse> {
    let _auction = bidding_repo::find_accessible_auction(&state.db, query.auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let export_type = query.export_type.unwrap_or(ExportType::AggregatedHighest);

    let mut original_headers: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    if let Some(import_id) = query.import_id {
        let meta = bidding_repo::find_bid_sheet_meta(&state.db, import_id)
            .await?
            .ok_or_else(|| AppError::not_found("Bid sheet was not found"))?;
        let mapping: ColumnMapping = serde_json::from_value(meta.column_mapping).unwrap_or_default();
        let offer_col = mapping.effective_offer_price_column().to_string();
        for h in json_value_to_string_vec(&meta.working_headers) {
            if seen.insert(h.to_ascii_lowercase()) {
                original_headers.push(h);
            }
        }
        if seen.insert(offer_col.to_ascii_lowercase()) {
            original_headers.push(offer_col);
        }
    } else {
        let sheets = bidding_repo::list_admin_bid_sheet_summaries(&state.db, query.auction_id).await?;
        for sheet in sheets {
            let mapping: ColumnMapping =
                serde_json::from_value(sheet.column_mapping).unwrap_or_default();
            let offer_col = mapping.effective_offer_price_column().to_string();
            for h in json_value_to_string_vec(&sheet.working_headers) {
                if seen.insert(h.to_ascii_lowercase()) {
                    original_headers.push(h);
                }
            }
            if seen.insert(offer_col.to_ascii_lowercase()) {
                original_headers.push(offer_col);
            }
        }
    }

    if original_headers.is_empty() {
        for fallback in [
            "Listing Id",
            "OEM",
            "SKU",
            "Description",
            "Disposition",
            "Quantity",
            "Unit Offer Price",
        ] {
            if seen.insert(fallback.to_ascii_lowercase()) {
                original_headers.push(fallback.to_string());
            }
        }
    }

    let computed_list: &[&str] = match export_type {
        ExportType::AggregatedHighest => COMPUTED_AGGREGATED_COLUMNS,
        ExportType::IndividualCustomer => COMPUTED_INDIVIDUAL_COLUMNS,
        ExportType::AllBidsDetail => COMPUTED_ALL_BIDS_COLUMNS,
        ExportType::WessSubmission | ExportType::VerizonSheet => &[],
    };
    match export_type {
        ExportType::WessSubmission => {
            original_headers = WESS_COLUMNS.iter().map(|c| c.to_string()).collect();
        }
        ExportType::VerizonSheet => original_headers.retain(|h| is_bid_sheet_column(h)),
        _ => {}
    }

    let mut columns: Vec<ExportColumnDescriptor> = original_headers
        .iter()
        .map(|h| ExportColumnDescriptor {
            name: h.clone(),
            source: "verizon_original".to_string(),
            default_included_for_verizon: true,
        })
        .collect();

    let mut verizon_preset_excluded = Vec::new();
    for &comp in computed_list {
        if seen.insert(comp.to_ascii_lowercase()) {
            columns.push(ExportColumnDescriptor {
                name: comp.to_string(),
                source: "computed".to_string(),
                default_included_for_verizon: false,
            });
            verizon_preset_excluded.push(comp.to_string());
        }
    }

    Ok(AvailableExportColumnsResponse {
        columns,
        verizon_preset_excluded,
        internal_preset_excluded: Vec::new(),
    })
}

/// Permanent record of who won each listing and at what price, kept for matching Verizon's awards.
fn snapshot_drafts(
    rows: &[AdminAggregatedBidRow],
    deductions: &AuctionDeductionMap,
) -> Vec<HighestBidSnapshotDraft> {
    rows.iter()
        .map(|row| {
            let qty = Decimal::from(row.quantity);
            let outcome = row
                .winning_unit_price
                .map(|price| deductions.resolve(row.into(), price));
            HighestBidSnapshotDraft {
                auction_id: row.auction_id,
                import_id: row.import_id,
                auction_item_id: row.auction_item_id,
                source_item_id: row.source_item_id.clone(),
                original_filename: row.original_filename.clone(),
                worksheet_name: row.worksheet_name.clone(),
                quantity: row.quantity,
                winning_bid_item_id: row.winning_bid_item_id,
                winning_customer_id: row.winning_customer_id,
                winning_username: row.winning_username.clone(),
                winning_unit_price: row.winning_unit_price,
                extended_total: row.winning_unit_price.map(|p| (p * qty).round_dp(2)),
                deduction_amount: outcome.as_ref().map_or(Decimal::ZERO, |o| o.applied_deduction),
                deduction_scope: outcome.as_ref().map_or("none", |o| o.scope).to_string(),
                adjusted_unit_price: outcome.as_ref().map(|o| o.adjusted_unit_price),
                adjusted_extended_total: outcome
                    .as_ref()
                    .map(|o| (o.adjusted_unit_price * qty).round_dp(2)),
                bid_count: i32::try_from(row.bid_count).unwrap_or(i32::MAX),
                runner_up_price: row.runner_up_price,
                has_tie: row.tied_bid_count > 1,
                row_snapshot: row.raw_row_data.clone(),
            }
        })
        .collect()
}

/// `(total submitted value, listings with bids, tied listings)`
fn snapshot_totals(drafts: &[HighestBidSnapshotDraft]) -> (Decimal, usize, usize) {
    (
        drafts.iter().filter_map(|d| d.adjusted_extended_total).sum(),
        drafts.iter().filter(|d| d.winning_unit_price.is_some()).count(),
        drafts.iter().filter(|d| d.has_tie).count(),
    )
}

/// Build the file sent to Verizon for one sale, in the WESS layout or Verizon's own sheet layout.
async fn submission_table(
    state: &AppState,
    export_type: ExportType,
    import_id: Uuid,
    sale_code: &str,
    rows: &[AdminAggregatedBidRow],
    deductions: &AuctionDeductionMap,
    excluded_columns: &[String],
) -> AppResult<Table> {
    let final_price = |row: &AdminAggregatedBidRow| {
        row.winning_unit_price
            .map(|price| deductions.resolve(row.into(), price).adjusted_unit_price)
    };
    let table = if export_type == ExportType::WessSubmission {
        let sources: HashMap<Uuid, String> = bidders_repo::list_bid_sources(&state.db, import_id)
            .await?
            .into_iter()
            .map(|s| {
                let file = s.source_filename.unwrap_or_else(|| {
                    naming::bidder_sheet_filename(&s.bidder, sale_code, "xlsx")
                });
                (s.bid_item_id, file)
            })
            .collect();
        // Listings nobody bid on carry the first sheet's name, as in the WESS files used today.
        let first_sheet = sources
            .values()
            .min_by_key(|name| name.to_lowercase())
            .cloned()
            .unwrap_or_default();
        let lines: Vec<WessLine> = rows
            .iter()
            .map(|row| WessLine {
                lot: LotFacts::from_row(
                    &row.source_item_id,
                    row.quantity,
                    &row.raw_row_data,
                    None,
                    None,
                    None,
                ),
                unit_price: final_price(row),
                sales_customer: row
                    .winning_bid_item_id
                    .and_then(|id| sources.get(&id))
                    .unwrap_or(&first_sheet)
                    .clone(),
            })
            .collect();
        wess_table(&lines, excluded_columns)
    } else {
        let (headers, mapping) = rows
            .first()
            .map(|r| {
                (
                    json_value_to_string_vec(&r.working_headers),
                    serde_json::from_value::<ColumnMapping>(r.column_mapping.clone())
                        .unwrap_or_default(),
                )
            })
            .unwrap_or_default();
        let table_rows: Vec<_> = rows
            .iter()
            .map(|row| (json_value_to_cell_map(&row.raw_row_data), final_price(row)))
            .collect();
        bid_sheet_table(
            sale_code,
            &filter_excluded_columns(&headers, excluded_columns),
            mapping.source_item_id.as_deref().unwrap_or("Listing Id"),
            mapping.effective_offer_price_column(),
            &table_rows,
        )
    };
    if table.headers.is_empty() {
        return Err(AppError::validation_fields(
            "At least one column must remain included in the export",
            vec![FieldError::with_code(
                "excluded_columns",
                "NO_COLUMNS_LEFT",
                "Include at least one column",
            )],
        ));
    }
    Ok(table)
}

/// Generate a custom `.xlsx` or `.csv` export with admin-selected `except columns` and custom name,
/// store immutable bytes in `FileStorage`, and atomically record permanent `highest_bid_snapshots`.
pub async fn create_export(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    payload: CreateExportRequest,
) -> AppResult<ExportResponse> {
    let auction = bidding_repo::find_accessible_auction(&state.db, payload.auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let saved_prefs = get_export_settings(state, admin).await?;

    let format = payload.format.unwrap_or(saved_prefs.default_format);
    // Submission files have a fixed layout, so saved report preferences never change them.
    let is_submission = matches!(
        payload.export_type,
        ExportType::WessSubmission | ExportType::VerizonSheet
    );
    let excluded_columns = sanitize_column_list(match payload.excluded_columns.as_deref() {
        Some(columns) => columns,
        None if is_submission => &[],
        None => &saved_prefs.excluded_columns,
    });
    let include_unbid_rows = payload
        .include_unbid_rows
        .unwrap_or(is_submission || saved_prefs.include_unbid_rows);
    let multi_sheet = payload
        .multi_sheet
        .unwrap_or(saved_prefs.multi_sheet_default)
        && format == ExportFileFormat::Xlsx
        && payload.import_id.is_none()
        && !is_submission;

    let auction_code = auction
        .reference_code
        .clone()
        .unwrap_or_else(|| sanitize_text(&auction.title, 40).replace(' ', "_"));

    let mut money_cols: HashSet<String> = HashSet::from([
        "Unit Offer Price".to_string(),
        "Customer Highest Bid".to_string(),
        "Invisible Deduction".to_string(),
        "Estimated Margin".to_string(),
        "Extended Total".to_string(),
        "Runner-Up Price".to_string(),
    ]);
    let integer_cols: HashSet<String> =
        HashSet::from(["Quantity".to_string(), "Bid Count".to_string()]);

    let apply_deductions = payload.apply_deductions.unwrap_or(true);
    let deduction_map = if payload.export_type.is_aggregated() && apply_deductions
    {
        load_auction_deduction_map(state, payload.auction_id).await?
    } else {
        AuctionDeductionMap::default()
    };

    let mut export_batch_id: Option<Uuid> = None;
    let mut original_stem = auction_code.clone();
    let mut target_username: Option<String> = None;
    let mut snapshots_to_persist: Vec<HighestBidSnapshotDraft> = Vec::new();
    let mut final_included_columns: Vec<String> = Vec::new();
    let mut total_row_count = 0_usize;
    let mut highest_total_value = Decimal::ZERO;
    let mut listings_with_bids_count = 0_usize;
    let mut tied_listings_count = 0_usize;
    let mut submission: Option<(Table, String)> = None;

    let sheets_payload: Vec<ExportSheetPayload> = match payload.export_type {
        ExportType::AggregatedHighest => {
            let agg_rows = bidding_repo::fetch_all_aggregated_bids_for_export(
                &state.db,
                payload.auction_id,
                payload.import_id,
                include_unbid_rows,
            )
            .await?;

            if let Some(imp_id) = payload.import_id {
                if let Some(meta) = bidding_repo::find_bid_sheet_meta(&state.db, imp_id).await? {
                    export_batch_id = Some(meta.auction_batch_id);
                    original_stem = original_filename_stem(&meta.original_filename);
                }
            }

            // Capture ALL snapshot rows for the scope (even if unbid rows are hidden or Username is excluded!)
            let snapshot_source_rows = if include_unbid_rows {
                agg_rows.clone()
            } else {
                bidding_repo::fetch_all_aggregated_bids_for_export(
                    &state.db,
                    payload.auction_id,
                    payload.import_id,
                    true,
                )
                .await?
            };

            snapshots_to_persist = snapshot_drafts(&snapshot_source_rows, &deduction_map);
            (highest_total_value, listings_with_bids_count, tied_listings_count) =
                snapshot_totals(&snapshots_to_persist);

            // Group rows by source Verizon file when multi-sheet is active
            if multi_sheet {
                let mut grouped: BTreeMap<String, Vec<&crate::modules::bidding::model::AdminAggregatedBidRow>> =
                    BTreeMap::new();
                for row in &agg_rows {
                    grouped
                        .entry(row.original_filename.clone())
                        .or_default()
                        .push(row);
                }

                let mut sheets = Vec::new();
                for (orig_file, group_rows) in grouped {
                    let first = group_rows[0];
                    let mapping: ColumnMapping =
                        serde_json::from_value(first.column_mapping.clone()).unwrap_or_default();
                    let offer_col = mapping.effective_offer_price_column().to_string();
                    money_cols.insert(offer_col.clone());

                    let mut all_cols = json_value_to_string_vec(&first.working_headers);
                    if !all_cols.iter().any(|h| h == &offer_col) {
                        all_cols.push(offer_col.clone());
                    }
                    for &extra in COMPUTED_AGGREGATED_COLUMNS {
                        if extra == "Source File" {
                            continue;
                        }
                        if !all_cols.iter().any(|h| h.eq_ignore_ascii_case(extra)) {
                            all_cols.push(extra.to_string());
                        }
                    }

                    let filtered_cols = filter_excluded_columns(&all_cols, &excluded_columns);
                    if filtered_cols.is_empty() {
                        return Err(AppError::validation_fields(
                            "At least one column must remain included in the export",
                            vec![FieldError::with_code(
                                "excluded_columns",
                                "NO_COLUMNS_LEFT",
                                "Uncheck at least one excluded column before exporting",
                            )],
                        ));
                    }
                    if final_included_columns.is_empty() {
                        final_included_columns = filtered_cols.clone();
                    }

                    let mut out_rows = Vec::with_capacity(group_rows.len());
                    for row in group_rows {
                        let mut cells = json_value_to_cell_map(&row.raw_row_data);
                        if let Some(price) = row.winning_unit_price {
                            let qty = Decimal::from(row.quantity);
                            let outcome = deduction_map.resolve(row.into(), price);
                            cells.insert(
                                offer_col.clone(),
                                format_money(outcome.adjusted_unit_price),
                            );
                            cells.insert(
                                "Username".to_string(),
                                row.winning_username.clone().unwrap_or_default(),
                            );
                            cells.insert(
                                "Customer Highest Bid".to_string(),
                                format_money(price),
                            );
                            cells.insert(
                                "Invisible Deduction".to_string(),
                                format_money(outcome.applied_deduction),
                            );
                            cells.insert(
                                "Estimated Margin".to_string(),
                                format_money(outcome.applied_deduction * qty),
                            );
                            cells.insert(
                                "Extended Total".to_string(),
                                format_money(outcome.adjusted_unit_price * qty),
                            );
                        } else {
                            cells.insert(offer_col.clone(), String::new());
                            cells.insert("Username".to_string(), String::new());
                            cells.insert("Customer Highest Bid".to_string(), String::new());
                            cells.insert("Invisible Deduction".to_string(), String::new());
                            cells.insert("Estimated Margin".to_string(), String::new());
                            cells.insert("Extended Total".to_string(), String::new());
                        }
                        cells.insert(
                            "Bid Count".to_string(),
                            if row.bid_count > 0 {
                                row.bid_count.to_string()
                            } else {
                                String::new()
                            },
                        );
                        cells.insert(
                            "Runner-Up Price".to_string(),
                            row.runner_up_price.map(format_money).unwrap_or_default(),
                        );
                        cells.insert(
                            "Tie Flag".to_string(),
                            if row.tied_bid_count > 1 {
                                format!("TIE ({})", row.tied_bid_count)
                            } else {
                                String::new()
                            },
                        );
                        out_rows.push(cells);
                    }

                    total_row_count += out_rows.len();
                    let tab_name = if saved_prefs.preserve_worksheet_name {
                        first
                            .worksheet_name
                            .clone()
                            .unwrap_or_else(|| original_filename_stem(&orig_file))
                    } else {
                        original_filename_stem(&orig_file)
                    };

                    sheets.push(ExportSheetPayload {
                        sheet_name: tab_name,
                        headers: filtered_cols,
                        rows: out_rows,
                        money_columns: money_cols.clone(),
                        integer_columns: integer_cols.clone(),
                    });
                }

                sheets
            } else {
                // Single sheet (either one specific Verizon file, or all files merged into one tab/CSV)
                let mut all_cols: Vec<String> = Vec::new();
                let mut seen_cols: HashSet<String> = HashSet::new();
                let mut offer_col = "Unit Offer Price".to_string();

                if let Some(first) = agg_rows.first() {
                    let mapping: ColumnMapping =
                        serde_json::from_value(first.column_mapping.clone()).unwrap_or_default();
                    offer_col = mapping.effective_offer_price_column().to_string();
                    money_cols.insert(offer_col.clone());
                    for h in json_value_to_string_vec(&first.working_headers) {
                        if seen_cols.insert(h.to_ascii_lowercase()) {
                            all_cols.push(h);
                        }
                    }
                }
                if all_cols.is_empty() {
                    for fallback in [
                        "Listing Id",
                        "OEM",
                        "SKU",
                        "Description",
                        "Disposition",
                        "Quantity",
                        "Unit Offer Price",
                    ] {
                        if seen_cols.insert(fallback.to_ascii_lowercase()) {
                            all_cols.push(fallback.to_string());
                        }
                    }
                }
                if seen_cols.insert(offer_col.to_ascii_lowercase()) {
                    all_cols.push(offer_col.clone());
                }
                for &extra in COMPUTED_AGGREGATED_COLUMNS {
                    if payload.import_id.is_some() && extra == "Source File" {
                        continue;
                    }
                    if seen_cols.insert(extra.to_ascii_lowercase()) {
                        all_cols.push(extra.to_string());
                    }
                }

                let filtered_cols = filter_excluded_columns(&all_cols, &excluded_columns);
                if filtered_cols.is_empty() {
                    return Err(AppError::validation_fields(
                        "At least one column must remain included in the export",
                        vec![FieldError::with_code(
                            "excluded_columns",
                            "NO_COLUMNS_LEFT",
                            "Uncheck at least one excluded column before exporting",
                        )],
                    ));
                }
                final_included_columns = filtered_cols.clone();

                let mut out_rows = Vec::with_capacity(agg_rows.len());
                for row in &agg_rows {
                    let mapping: ColumnMapping =
                        serde_json::from_value(row.column_mapping.clone()).unwrap_or_default();
                    let row_offer_col = mapping.effective_offer_price_column();
                    let mut cells = json_value_to_cell_map(&row.raw_row_data);
                    if let Some(price) = row.winning_unit_price {
                        let qty = Decimal::from(row.quantity);
                        let outcome = deduction_map.resolve(row.into(), price);
                        cells.insert(
                            offer_col.clone(),
                            format_money(outcome.adjusted_unit_price),
                        );
                        if row_offer_col != offer_col {
                            cells.insert(
                                row_offer_col.to_string(),
                                format_money(outcome.adjusted_unit_price),
                            );
                        }
                        cells.insert(
                            "Username".to_string(),
                            row.winning_username.clone().unwrap_or_default(),
                        );
                        cells.insert(
                            "Customer Highest Bid".to_string(),
                            format_money(price),
                        );
                        cells.insert(
                            "Invisible Deduction".to_string(),
                            format_money(outcome.applied_deduction),
                        );
                        cells.insert(
                            "Estimated Margin".to_string(),
                            format_money(outcome.applied_deduction * qty),
                        );
                        cells.insert(
                            "Extended Total".to_string(),
                            format_money(outcome.adjusted_unit_price * qty),
                        );
                    } else {
                        cells.insert(offer_col.clone(), String::new());
                        cells.insert("Username".to_string(), String::new());
                        cells.insert("Customer Highest Bid".to_string(), String::new());
                        cells.insert("Invisible Deduction".to_string(), String::new());
                        cells.insert("Estimated Margin".to_string(), String::new());
                        cells.insert("Extended Total".to_string(), String::new());
                    }
                    cells.insert(
                        "Bid Count".to_string(),
                        if row.bid_count > 0 {
                            row.bid_count.to_string()
                        } else {
                            String::new()
                        },
                    );
                    cells.insert(
                        "Runner-Up Price".to_string(),
                        row.runner_up_price.map(format_money).unwrap_or_default(),
                    );
                    cells.insert(
                        "Tie Flag".to_string(),
                        if row.tied_bid_count > 1 {
                            format!("TIE ({})", row.tied_bid_count)
                        } else {
                            String::new()
                        },
                    );
                    cells.insert(
                        "Source File".to_string(),
                        original_filename_stem(&row.original_filename),
                    );
                    out_rows.push(cells);
                }

                total_row_count = out_rows.len();
                let sheet_name = agg_rows
                    .first()
                    .and_then(|r| {
                        if payload.import_id.is_some() {
                            r.worksheet_name
                                .clone()
                                .or_else(|| Some(original_filename_stem(&r.original_filename)))
                        } else {
                            Some("Aggregated Highest Bids".to_string())
                        }
                    })
                    .unwrap_or_else(|| original_stem.clone());

                vec![ExportSheetPayload {
                    sheet_name,
                    headers: filtered_cols,
                    rows: out_rows,
                    money_columns: money_cols.clone(),
                    integer_columns: integer_cols.clone(),
                }]
            }
        }
        ExportType::WessSubmission | ExportType::VerizonSheet => {
            let import_id = payload.import_id.ok_or_else(|| {
                AppError::validation_fields(
                    "Choose one sale to submit",
                    vec![FieldError::with_code(
                        "import_id",
                        "IMPORT_REQUIRED",
                        "Verizon receives one file per sale",
                    )],
                )
            })?;
            let meta = bidding_repo::find_bid_sheet_meta(&state.db, import_id)
                .await?
                .filter(|m| m.auction_id == payload.auction_id)
                .ok_or_else(|| AppError::not_found("Bid sheet was not found"))?;
            export_batch_id = Some(meta.auction_batch_id);
            let sale_code = meta.sale_code();
            original_stem = sale_code.clone();

            let rows = bidding_repo::fetch_all_aggregated_bids_for_export(
                &state.db,
                payload.auction_id,
                Some(import_id),
                true,
            )
            .await?;
            snapshots_to_persist = snapshot_drafts(&rows, &deduction_map);
            (highest_total_value, listings_with_bids_count, tied_listings_count) =
                snapshot_totals(&snapshots_to_persist);
            let visible: Vec<AdminAggregatedBidRow> = rows
                .into_iter()
                .filter(|r| include_unbid_rows || r.winning_unit_price.is_some())
                .collect();
            let table = submission_table(
                state,
                payload.export_type,
                import_id,
                &sale_code,
                &visible,
                &deduction_map,
                &excluded_columns,
            )
            .await?;
            final_included_columns = table.headers.clone();
            total_row_count = table.rows.len();
            let stem = match payload.export_type {
                ExportType::WessSubmission => naming::wess_stem(&sale_code),
                _ => sale_code,
            };
            submission = Some((table, stem));
            Vec::new()
        }
        ExportType::IndividualCustomer => {
            let import_id = payload.import_id.ok_or_else(|| {
                AppError::validation_fields(
                    "Select a Verizon bid sheet for an individual customer export",
                    vec![FieldError::with_code(
                        "import_id",
                        "IMPORT_REQUIRED",
                        "Choose a specific bid sheet",
                    )],
                )
            })?;
            let customer_id = payload.customer_id.ok_or_else(|| {
                AppError::validation_fields(
                    "Select a customer for an individual customer bid export",
                    vec![FieldError::with_code(
                        "customer_id",
                        "CUSTOMER_REQUIRED",
                        "Choose a customer account",
                    )],
                )
            })?;

            let meta = bidding_repo::find_bid_sheet_meta(&state.db, import_id)
                .await?
                .ok_or_else(|| AppError::not_found("Bid sheet was not found"))?;
            export_batch_id = Some(meta.auction_batch_id);
            original_stem = original_filename_stem(&meta.original_filename);

            let username = bidding_repo::find_username_by_id(&state.db, customer_id)
                .await?
                .ok_or_else(|| AppError::not_found("Customer account was not found"))?;
            target_username = Some(username.clone());

            let rows = bidding_repo::list_individual_customer_sheet_rows(
                &state.db,
                import_id,
                customer_id,
                include_unbid_rows,
            )
            .await?;

            let mapping: ColumnMapping = serde_json::from_value(meta.column_mapping).unwrap_or_default();
            let offer_col = mapping.effective_offer_price_column().to_string();
            money_cols.insert(offer_col.clone());

            let mut all_cols = json_value_to_string_vec(&meta.working_headers);
            if !all_cols.iter().any(|h| h == &offer_col) {
                all_cols.push(offer_col.clone());
            }
            for &extra in COMPUTED_INDIVIDUAL_COLUMNS {
                if !all_cols.iter().any(|h| h.eq_ignore_ascii_case(extra)) {
                    all_cols.push(extra.to_string());
                }
            }

            let filtered_cols = filter_excluded_columns(&all_cols, &excluded_columns);
            if filtered_cols.is_empty() {
                return Err(AppError::validation_fields(
                    "At least one column must remain included in the export",
                    vec![FieldError::with_code(
                        "excluded_columns",
                        "NO_COLUMNS_LEFT",
                        "Uncheck at least one excluded column before exporting",
                    )],
                ));
            }
            final_included_columns = filtered_cols.clone();

            let mut out_rows = Vec::with_capacity(rows.len());
            for row in rows {
                let mut cells = json_value_to_cell_map(&row.raw_row_data);
                if let Some(price) = row.amount {
                    let line_val = price * Decimal::from(row.quantity);
                    highest_total_value += line_val;
                    listings_with_bids_count += 1;
                    cells.insert(offer_col.clone(), format_money(price));
                    cells.insert(
                        "Username".to_string(),
                        row.submitted_username.unwrap_or_else(|| username.clone()),
                    );
                    cells.insert("Extended Total".to_string(), format_money(line_val));
                    cells.insert("Bid Status".to_string(), row.status.unwrap_or_default());
                } else {
                    cells.insert(offer_col.clone(), String::new());
                    cells.insert("Username".to_string(), String::new());
                    cells.insert("Extended Total".to_string(), String::new());
                    cells.insert("Bid Status".to_string(), String::new());
                }
                out_rows.push(cells);
            }

            total_row_count = out_rows.len();
            let tab_name = meta
                .worksheet_name
                .unwrap_or_else(|| original_filename_stem(&meta.original_filename));

            vec![ExportSheetPayload {
                sheet_name: tab_name,
                headers: filtered_cols,
                rows: out_rows,
                money_columns: money_cols,
                integer_columns: integer_cols,
            }]
        }
        ExportType::AllBidsDetail => {
            let detail_rows = bidding_repo::fetch_all_bid_details_for_export(
                &state.db,
                payload.auction_id,
                payload.import_id,
            )
            .await?;

            if let Some(imp_id) = payload.import_id {
                if let Some(meta) = bidding_repo::find_bid_sheet_meta(&state.db, imp_id).await? {
                    export_batch_id = Some(meta.auction_batch_id);
                    original_stem = original_filename_stem(&meta.original_filename);
                }
            }

            let mut all_cols: Vec<String> = Vec::new();
            let mut seen_cols: HashSet<String> = HashSet::new();
            let mut offer_col = "Unit Offer Price".to_string();

            if let Some(first) = detail_rows.first() {
                let mapping: ColumnMapping =
                    serde_json::from_value(first.column_mapping.clone()).unwrap_or_default();
                offer_col = mapping.effective_offer_price_column().to_string();
                money_cols.insert(offer_col.clone());
                for h in json_value_to_string_vec(&first.working_headers) {
                    if seen_cols.insert(h.to_ascii_lowercase()) {
                        all_cols.push(h);
                    }
                }
            }
            if all_cols.is_empty() {
                for fallback in [
                    "Listing Id",
                    "OEM",
                    "SKU",
                    "Description",
                    "Disposition",
                    "Quantity",
                    "Unit Offer Price",
                ] {
                    if seen_cols.insert(fallback.to_ascii_lowercase()) {
                        all_cols.push(fallback.to_string());
                    }
                }
            }
            if seen_cols.insert(offer_col.to_ascii_lowercase()) {
                all_cols.push(offer_col.clone());
            }
            for &extra in COMPUTED_ALL_BIDS_COLUMNS {
                if seen_cols.insert(extra.to_ascii_lowercase()) {
                    all_cols.push(extra.to_string());
                }
            }

            let filtered_cols = filter_excluded_columns(&all_cols, &excluded_columns);
            if filtered_cols.is_empty() {
                return Err(AppError::validation_fields(
                    "At least one column must remain included in the export",
                    vec![FieldError::with_code(
                        "excluded_columns",
                        "NO_COLUMNS_LEFT",
                        "Uncheck at least one excluded column before exporting",
                    )],
                ));
            }
            final_included_columns = filtered_cols.clone();

            let mut out_rows = Vec::with_capacity(detail_rows.len());
            for row in detail_rows {
                let mut cells = json_value_to_cell_map(&row.raw_row_data);
                let line_val = row.amount * Decimal::from(row.quantity);
                highest_total_value += line_val;
                listings_with_bids_count += 1;

                cells.insert(offer_col.clone(), format_money(row.amount));
                cells.insert("Username".to_string(), row.username);
                cells.insert("Extended Total".to_string(), format_money(line_val));
                cells.insert(
                    "Is Highest".to_string(),
                    if row.is_highest { "YES" } else { "NO" }.to_string(),
                );
                cells.insert("Bid Status".to_string(), row.status);
                cells.insert("Submitted At".to_string(), row.submitted_at.to_rfc3339());
                cells.insert(
                    "Source File".to_string(),
                    original_filename_stem(&row.original_filename),
                );
                out_rows.push(cells);
            }

            total_row_count = out_rows.len();
            vec![ExportSheetPayload {
                sheet_name: "All Customer Bids".to_string(),
                headers: filtered_cols,
                rows: out_rows,
                money_columns: money_cols,
                integer_columns: integer_cols,
            }]
        }
    };

    // Resolve final download filename
    let resolved_filename = if let Some((_, stem)) = &submission {
        resolve_export_filename(
            payload.filename.as_deref(),
            stem,
            &original_stem,
            &auction_code,
            None,
            format,
        )
    } else if payload.export_type == ExportType::IndividualCustomer
        && payload
            .filename
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none()
    {
        build_customer_bid_filename(
            &original_stem,
            target_username.as_deref().unwrap_or("customer"),
            format.as_str(),
        )
    } else {
        resolve_export_filename(
            payload.filename.as_deref(),
            &saved_prefs.default_filename_pattern,
            &original_stem,
            &auction_code,
            target_username.as_deref(),
            format,
        )
    };

    // Render file bytes on blocking thread pool
    let render_sheets = sheets_payload.clone();
    let sheet_count = sheets_payload.len() + usize::from(submission.is_some());
    let file_bytes = tokio::task::spawn_blocking(move || match (format, submission) {
        (ExportFileFormat::Xlsx, Some((table, _))) => table.to_xlsx(),
        (ExportFileFormat::Csv, Some((table, _))) => table.to_csv(),
        (ExportFileFormat::Xlsx, None) => generate_xlsx_workbook(&render_sheets),
        (ExportFileFormat::Csv, None) => {
            if let Some(first) = render_sheets.first() {
                generate_csv_bytes(&first.headers, &first.rows)
            } else {
                generate_csv_bytes(&[], &[])
            }
        }
    })
    .await
    .map_err(|err| AppError::internal(format!("export rendering task panicked: {err}")))??;

    let sha256_checksum = FileStorage::sha256_hex(&file_bytes);
    let byte_size = i64::try_from(file_bytes.len())
        .map_err(|_| AppError::internal("export file size out of range"))?;
    let storage_key =
        FileStorage::build_storage_key("exports", payload.auction_id, format.as_str());

    state.storage.put_bytes(&storage_key, &file_bytes).await?;

    let excluded_json = serde_json::to_value(&excluded_columns)
        .unwrap_or_else(|_| Value::Array(Vec::new()));
    let included_json = serde_json::to_value(&final_included_columns)
        .unwrap_or_else(|_| Value::Array(Vec::new()));
    let data_snapshot = json!({
        "row_count": total_row_count,
        "listings_with_bids": listings_with_bids_count,
        "tied_listings": tied_listings_count,
        "total_value": format_money(highest_total_value),
        "sheet_count": sheet_count,
        "snapshot_rows": snapshots_to_persist.len(),
    });

    let mut tx = database::begin_tx(&state.db).await?;
    let export_id = repository::insert_export_in_tx(
        &mut tx,
        payload.auction_id,
        export_batch_id,
        payload.import_id,
        payload.customer_id,
        payload.export_type.as_str(),
        format.as_str(),
        &resolved_filename,
        Some(&original_stem),
        &storage_key,
        &sha256_checksum,
        byte_size,
        i32::try_from(total_row_count).unwrap_or(i32::MAX),
        "highest_unit_offer_earliest_timestamp_with_admin_override",
        &excluded_json,
        &included_json,
        include_unbid_rows,
        multi_sheet,
        &data_snapshot,
        admin.user_id,
    )
    .await?;

    if !snapshots_to_persist.is_empty() {
        repository::insert_highest_bid_snapshots_in_tx(&mut tx, export_id, &snapshots_to_persist)
            .await?;
    }

    if payload.save_as_default {
        let _ = repository::upsert_export_preferences_in_tx(
            &mut tx,
            admin.user_id,
            format.as_str(),
            &excluded_json,
            &saved_prefs.default_filename_pattern,
            include_unbid_rows,
            saved_prefs.preserve_worksheet_name,
            payload.multi_sheet.unwrap_or(saved_prefs.multi_sheet_default),
        )
        .await?;
    }

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::EXPORT_CREATED, "export")
            .actor(Some(admin.user_id))
            .entity_id(Some(export_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": payload.auction_id,
                "import_id": payload.import_id,
                "export_type": payload.export_type.as_str(),
                "format": format.as_str(),
                "filename": resolved_filename,
                "row_count": total_row_count,
                "snapshot_count": snapshots_to_persist.len(),
                "excluded_columns": excluded_columns,
            })),
    )
    .await?;

    tx.commit().await?;

    let created = repository::find_export_by_id(&state.db, export_id)
        .await?
        .ok_or_else(|| AppError::internal("created export record was not found"))?;
    Ok(export_row_to_response(created))
}

/// Paginated export history list.
pub async fn list_exports(
    state: &AppState,
    query: ListExportsQuery,
) -> AppResult<(Vec<ExportResponse>, PaginationMeta)> {
    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(25)),
    };
    let (rows, total) = repository::list_exports(&state.db, &query, pagination.clone()).await?;
    let items = rows.into_iter().map(export_row_to_response).collect();
    Ok((
        items,
        PaginationMeta::new(pagination.page(), pagination.per_page(), total),
    ))
}

/// Fetch one export record detail.
pub async fn get_export(state: &AppState, export_id: Uuid) -> AppResult<ExportResponse> {
    let row = repository::find_export_by_id(&state.db, export_id)
        .await?
        .ok_or_else(|| AppError::not_found("Export record was not found"))?;
    Ok(export_row_to_response(row))
}

/// Stream a stored export file back to the admin with its custom filename.
pub async fn download_export(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    export_id: Uuid,
) -> AppResult<DownloadFilePayload> {
    let row = repository::find_export_by_id(&state.db, export_id)
        .await?
        .ok_or_else(|| AppError::not_found("Export record was not found"))?;

    let storage_key = row
        .storage_key
        .as_deref()
        .ok_or_else(|| AppError::not_found("Export file artifact is not available"))?;

    let bytes = state.storage.get_bytes(storage_key).await?;
    let format = ExportFileFormat::from_str(&row.format).unwrap_or(ExportFileFormat::Xlsx);

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::EXPORT_DOWNLOADED, "export")
            .actor(Some(admin.user_id))
            .entity_id(Some(export_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "filename": row.filename })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename: row.filename,
        content_type: format.content_type().to_string(),
        bytes,
    })
}

/// Paginated list of permanent `highest_bid_snapshots` rows for an export.
pub async fn list_export_snapshots(
    state: &AppState,
    export_id: Uuid,
    query: ListSnapshotsQuery,
) -> AppResult<(Vec<HighestBidSnapshotResponse>, PaginationMeta)> {
    let _export = repository::find_export_by_id(&state.db, export_id)
        .await?
        .ok_or_else(|| AppError::not_found("Export record was not found"))?;

    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(100)),
    };
    let (rows, total) =
        repository::list_export_snapshots(&state.db, export_id, &query, pagination.clone())
            .await?;
    let items = rows.into_iter().map(snapshot_row_to_response).collect();
    Ok((
        items,
        PaginationMeta::new(pagination.page(), pagination.per_page(), total),
    ))
}

/// Download the full internal highest-bid winner snapshot (always including `Winning Username`).
pub async fn download_export_snapshots(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    export_id: Uuid,
    query: DownloadSnapshotQuery,
) -> AppResult<DownloadFilePayload> {
    let export = repository::find_export_by_id(&state.db, export_id)
        .await?
        .ok_or_else(|| AppError::not_found("Export record was not found"))?;

    let rows = repository::fetch_all_snapshots_for_export(
        &state.db,
        export_id,
        query.winners_only.unwrap_or(false),
    )
    .await?;

    let headers = vec![
        "Source File".to_string(),
        "Listing Id".to_string(),
        "OEM".to_string(),
        "SKU".to_string(),
        "Description".to_string(),
        "Disposition".to_string(),
        "Quantity".to_string(),
        "Customer Highest Bid".to_string(),
        "Invisible Deduction".to_string(),
        "Verizon Adjusted Price".to_string(),
        "Winning Username".to_string(),
        "Customer Extended Total".to_string(),
        "Verizon Extended Total".to_string(),
        "Bid Count".to_string(),
        "Runner-Up Price".to_string(),
        "Tie Flag".to_string(),
    ];

    let mut out_rows = Vec::with_capacity(rows.len());
    for snap in rows {
        let raw = json_value_to_cell_map(&snap.row_snapshot);
        let mut cells = BTreeMap::new();
        cells.insert(
            "Source File".to_string(),
            original_filename_stem(&snap.original_filename),
        );
        cells.insert("Listing Id".to_string(), snap.source_item_id);
        cells.insert("OEM".to_string(), raw.get("OEM").cloned().unwrap_or_default());
        cells.insert("SKU".to_string(), raw.get("SKU").cloned().unwrap_or_default());
        cells.insert(
            "Description".to_string(),
            raw.get("Description").cloned().unwrap_or_default(),
        );
        cells.insert(
            "Disposition".to_string(),
            raw.get("Disposition").cloned().unwrap_or_default(),
        );
        cells.insert("Quantity".to_string(), snap.quantity.to_string());
        cells.insert(
            "Customer Highest Bid".to_string(),
            snap.winning_unit_price.map(format_money).unwrap_or_default(),
        );
        cells.insert(
            "Invisible Deduction".to_string(),
            format_money(snap.deduction_amount),
        );
        cells.insert(
            "Verizon Adjusted Price".to_string(),
            snap.adjusted_unit_price
                .or(snap.winning_unit_price)
                .map(format_money)
                .unwrap_or_default(),
        );
        cells.insert(
            "Winning Username".to_string(),
            snap.winning_username.unwrap_or_default(),
        );
        cells.insert(
            "Customer Extended Total".to_string(),
            snap.extended_total.map(format_money).unwrap_or_default(),
        );
        cells.insert(
            "Verizon Extended Total".to_string(),
            snap.adjusted_extended_total
                .or(snap.extended_total)
                .map(format_money)
                .unwrap_or_default(),
        );
        cells.insert("Bid Count".to_string(), snap.bid_count.to_string());
        cells.insert(
            "Runner-Up Price".to_string(),
            snap.runner_up_price.map(format_money).unwrap_or_default(),
        );
        cells.insert(
            "Tie Flag".to_string(),
            if snap.has_tie { "YES" } else { "" }.to_string(),
        );
        out_rows.push(cells);
    }

    let format = query
        .format
        .as_deref()
        .and_then(|s| ExportFileFormat::from_str(s).ok())
        .unwrap_or(ExportFileFormat::Xlsx);

    let base_stem = original_filename_stem(&export.filename);
    let download_name = format!("{base_stem}_winner_snapshot.{}", format.as_str());

    let sheet = ExportSheetPayload {
        sheet_name: "Winner Snapshot".to_string(),
        headers: headers.clone(),
        rows: out_rows.clone(),
        money_columns: HashSet::from([
            "Customer Highest Bid".to_string(),
            "Invisible Deduction".to_string(),
            "Verizon Adjusted Price".to_string(),
            "Customer Extended Total".to_string(),
            "Verizon Extended Total".to_string(),
            "Runner-Up Price".to_string(),
        ]),
        integer_columns: HashSet::from(["Quantity".to_string(), "Bid Count".to_string()]),
    };

    let row_count = out_rows.len();
    let bytes = tokio::task::spawn_blocking(move || match format {
        ExportFileFormat::Xlsx => generate_xlsx_workbook(&[sheet]),
        ExportFileFormat::Csv => generate_csv_bytes(&headers, &out_rows),
    })
    .await
    .map_err(|err| AppError::internal(format!("snapshot export task panicked: {err}")))??;

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::EXPORT_SNAPSHOT_DOWNLOADED, "export")
            .actor(Some(admin.user_id))
            .entity_id(Some(export_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": export.auction_id,
                "filename": download_name,
                "format": format.as_str(),
                "winners_only": query.winners_only.unwrap_or(false),
                "row_count": row_count,
            })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename: download_name,
        content_type: format.content_type().to_string(),
        bytes,
    })
}
