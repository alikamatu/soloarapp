use std::collections::{BTreeMap, HashMap, HashSet};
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
use crate::modules::bidding::repository as bidding_repo;
use crate::modules::bidding::service::{
    format_money, load_auction_deduction_map, original_filename_stem, sanitize_filename_token,
};
use crate::modules::exports::generator::{
    generate_csv_bytes, generate_xlsx_workbook, ExportSheetPayload,
};
use crate::modules::exports::model::ExportFileFormat;
use crate::modules::exports::repository as exports_repo;
use crate::modules::imports::dto::DownloadFilePayload;
use crate::modules::imports::parser::{
    detect_and_validate_format, json_value_to_cell_map, parse_non_negative_price,
    parse_spreadsheet, sanitize_upload_filename,
};
use crate::shared::{AppError, AppResult, FieldError, FileStorage, PaginationMeta, PaginationParams};

use super::dto::{
    AuctionResultResponse, CustomerWinnerSummaryResponse, DownloadWinnersQuery, ListResultsQuery,
    MatchVerizonWonResponse, MatchedWonRowSummary, UnmatchedWonRow,
};
use super::model::{AuctionResultRecordRow, CustomerWinnerSummaryRow, OutcomeStatus};
use super::repository;

fn normalize_header_token(header: &str) -> String {
    header
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

fn winner_summary_to_response(row: CustomerWinnerSummaryRow) -> CustomerWinnerSummaryResponse {
    CustomerWinnerSummaryResponse {
        customer_id: row.winning_customer_id,
        username: row.winning_username,
        full_name: row.full_name,
        email: row.email,
        company_name: row.company_name,
        won_listings: row.won_listings,
        total_units: row.total_units,
        total_won_value: format_money(row.total_won_value),
        verizon_cost_total: format_money(row.verizon_cost_total),
        margin_total: format_money(row.margin_total),
    }
}

fn result_row_to_response(row: AuctionResultRecordRow, include_internal_spread: bool) -> AuctionResultResponse {
    let qty = Decimal::from(row.quantity);
    let effective_price = row.final_price.or(row.winning_bid_amount);
    let extended_total = effective_price.map(|p| format_money(p * qty));
    let (verizon_award_price, applied_deduction, margin_total) = if include_internal_spread {
        (
            row.verizon_award_price.map(format_money),
            Some(format_money(row.applied_deduction)),
            Some(format_money(row.applied_deduction * qty)),
        )
    } else {
        (None, None, None)
    };
    AuctionResultResponse {
        id: row.id,
        auction_id: row.auction_id,
        auction_title: row.auction_title,
        auction_batch_id: row.auction_batch_id,
        auction_item_id: row.auction_item_id,
        source_item_id: row.source_item_id,
        original_filename: row.original_filename,
        category: row.category,
        grade: row.grade,
        description: row.description,
        quantity: row.quantity,
        cells: json_value_to_cell_map(&row.raw_row_data),
        winning_customer_id: row.winning_customer_id,
        winning_username: row.winning_username,
        winning_full_name: row.winning_full_name,
        winning_company_name: row.winning_company_name,
        winning_bid_item_id: row.winning_bid_item_id,
        winning_bid_amount: row.winning_bid_amount.map(format_money),
        verizon_award_price,
        applied_deduction,
        final_price: row.final_price.map(format_money),
        extended_total,
        margin_total,
        outcome_status: OutcomeStatus::from_str(&row.outcome_status)
            .unwrap_or(OutcomeStatus::Pending),
        result_date: row.result_date,
        created_at: row.created_at,
    }
}

/// Upload Verizon's returned Won-Bids `.xlsx`/`.xls`/`.csv` file and automatically match every
/// won `Listing Id` against our permanent `highest_bid_snapshots` (falling back to live highest bids)
/// to identify every individual winning customer.
pub async fn match_verizon_won_bids(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    export_id: Option<Uuid>,
    original_filename: String,
    file_bytes: Vec<u8>,
) -> AppResult<MatchVerizonWonResponse> {
    let _auction = bidding_repo::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let safe_name = sanitize_upload_filename(&original_filename);
    let format =
        detect_and_validate_format(&safe_name, &file_bytes, state.storage.max_upload_bytes())?;
    let sha256_checksum = FileStorage::sha256_hex(&file_bytes);
    let byte_size = i64::try_from(file_bytes.len())
        .map_err(|_| AppError::bad_request("Uploaded file size out of range"))?;

    let bytes_for_parse = file_bytes.clone();
    let parsed = tokio::task::spawn_blocking(move || parse_spreadsheet(&bytes_for_parse, format, None))
        .await
        .map_err(|err| AppError::internal(format!("won-bids parse task panicked: {err}")))??;

    // Identify `Listing Id` column and optional won-price column
    let listing_col = parsed
        .headers
        .iter()
        .find(|h| {
            matches!(
                normalize_header_token(h).as_str(),
                "listing_id" | "listingid" | "source_item_id" | "item_id" | "lot_id"
            )
        })
        .cloned()
        .ok_or_else(|| {
            AppError::validation_fields(
                "Uploaded Verizon Won-Bids sheet must contain a 'Listing Id' column",
                vec![FieldError::with_code(
                    "file",
                    "MISSING_LISTING_ID",
                    "Ensure the uploaded won-bids spreadsheet includes the 'Listing Id' header",
                )],
            )
        })?;

    let won_price_col = parsed
        .headers
        .iter()
        .find(|h| {
            matches!(
                normalize_header_token(h).as_str(),
                "unit_offer_price"
                    | "winning_unit_offer_price"
                    | "won_price"
                    | "award_price"
                    | "awarded_price"
                    | "final_price"
                    | "winning_price"
                    | "offer_price"
                    | "unit_price"
            )
        })
        .cloned();

    // Load authoritative winner lookup keyed by lowercase `Listing Id`
    struct WinnerCandidate {
        auction_item_id: Uuid,
        auction_batch_id: Uuid,
        original_filename: String,
        quantity: i32,
        winning_bid_item_id: Option<Uuid>,
        winning_customer_id: Option<Uuid>,
        winning_username: Option<String>,
        winning_unit_price: Option<Decimal>,
        invisible_deduction: Decimal,
        expected_verizon_price: Option<Decimal>,
    }

    let item_batches = repository::fetch_item_batch_map(&state.db, auction_id).await?;
    let batch_by_item: HashMap<Uuid, Uuid> = item_batches
        .iter()
        .map(|(item_id, batch_id, _)| (*item_id, *batch_id))
        .collect();

    let deduction_map = load_auction_deduction_map(state, auction_id).await?;
    let mut winner_lookup: HashMap<String, WinnerCandidate> = HashMap::new();

    // 1. Prefer permanent highest_bid_snapshots (retains invisible deduction_amount + adjusted_unit_price)
    let snapshots = if let Some(exp_id) = export_id {
        exports_repo::fetch_all_snapshots_for_export(&state.db, exp_id, false).await?
    } else {
        exports_repo::fetch_latest_snapshots_for_auction(&state.db, auction_id).await?
    };

    for snap in snapshots {
        if let Some(&batch_id) = batch_by_item.get(&snap.auction_item_id) {
            let expected_vz = snap.adjusted_unit_price.or_else(|| {
                snap.winning_unit_price
                    .map(|p| (p - snap.deduction_amount).max(Decimal::ZERO).round_dp(2))
            });
            winner_lookup.insert(
                snap.source_item_id.trim().to_ascii_lowercase(),
                WinnerCandidate {
                    auction_item_id: snap.auction_item_id,
                    auction_batch_id: batch_id,
                    original_filename: snap.original_filename,
                    quantity: snap.quantity,
                    winning_bid_item_id: snap.winning_bid_item_id,
                    winning_customer_id: snap.winning_customer_id,
                    winning_username: snap.winning_username,
                    winning_unit_price: snap.winning_unit_price,
                    invisible_deduction: snap.deduction_amount,
                    expected_verizon_price: expected_vz,
                },
            );
        }
    }

    // 2. Fill any remaining listings in the auction from live aggregated highest bids + active deductions
    let live_agg =
        bidding_repo::fetch_all_aggregated_bids_for_export(&state.db, auction_id, None, true)
            .await?;
    for row in live_agg {
        let key = row.source_item_id.trim().to_ascii_lowercase();
        let (inv_deduct, expected_vz) = if let Some(up) = row.winning_unit_price {
            let outcome = deduction_map.resolve(row.import_id, up);
            (outcome.applied_deduction, Some(outcome.adjusted_unit_price))
        } else {
            (Decimal::ZERO, None)
        };
        winner_lookup.entry(key).or_insert(WinnerCandidate {
            auction_item_id: row.auction_item_id,
            auction_batch_id: row.auction_batch_id,
            original_filename: row.original_filename,
            quantity: row.quantity,
            winning_bid_item_id: row.winning_bid_item_id,
            winning_customer_id: row.winning_customer_id,
            winning_username: row.winning_username,
            winning_unit_price: row.winning_unit_price,
            invisible_deduction: inv_deduct,
            expected_verizon_price: expected_vz,
        });
    }

    // Persist Verizon's returned file immutably
    let storage_key = FileStorage::build_storage_key("results", auction_id, format.extension());
    state.storage.put_bytes(&storage_key, &file_bytes).await?;

    let mut tx = database::begin_tx(&state.db).await?;
    let source_file_id = repository::insert_results_original_file_in_tx(
        &mut tx,
        &safe_name,
        format.content_type(),
        byte_size,
        &sha256_checksum,
        &storage_key,
        admin.user_id,
    )
    .await?;

    let now = Utc::now();
    let mut matched_rows: Vec<MatchedWonRowSummary> = Vec::new();
    let mut unmatched_rows: Vec<UnmatchedWonRow> = Vec::new();
    let mut matched_won_count = 0_usize;
    let mut no_winner_count = 0_usize;
    let mut price_mismatch_count = 0_usize;
    let mut total_won_value = Decimal::ZERO;
    let mut total_verizon_cost = Decimal::ZERO;
    let mut total_deduction_added_back = Decimal::ZERO;
    let mut seen_items: HashSet<Uuid> = HashSet::new();
    let mut learned_won_prices: Vec<(Uuid, Uuid, Decimal, chrono::DateTime<Utc>)> = Vec::new();

    for row in &parsed.rows {
        let raw_listing = row
            .cells
            .get(&listing_col)
            .map(|s| s.trim())
            .unwrap_or("");
        if raw_listing.is_empty() {
            unmatched_rows.push(UnmatchedWonRow {
                row_number: row.row_number,
                listing_id: None,
                reason: "Row has a blank Listing Id".to_string(),
            });
            continue;
        }

        let Some(candidate) = winner_lookup.get(&raw_listing.to_ascii_lowercase()) else {
            unmatched_rows.push(UnmatchedWonRow {
                row_number: row.row_number,
                listing_id: Some(raw_listing.to_string()),
                reason: format!("Listing Id '{raw_listing}' was not found in this auction"),
            });
            continue;
        };

        if !seen_items.insert(candidate.auction_item_id) {
            continue;
        }

        let verizon_price: Option<Decimal> = won_price_col
            .as_deref()
            .and_then(|col| row.cells.get(col))
            .and_then(|raw| parse_non_negative_price(raw).ok().flatten());

        // Verizon's award cost defaults to the deducted price we submitted when the award sheet omits prices
        let verizon_award_price = verizon_price.or(candidate.expected_verizon_price);
        let add_back = candidate.invisible_deduction;

        // Automatically ADD the invisible deduction back onto Verizon's returned award price!
        let restored_customer_price = verizon_award_price
            .map(|vp| (vp + add_back).round_dp(2))
            .or(candidate.winning_unit_price);

        // Compare Verizon's awarded price against our deducted Verizon submission price (no false mismatch!)
        let expected_compare = candidate
            .expected_verizon_price
            .or(candidate.winning_unit_price);
        let price_mismatch = match (verizon_price, expected_compare) {
            (Some(vp), Some(ep)) => vp.round_dp(2) != ep.round_dp(2),
            _ => false,
        };
        if price_mismatch {
            price_mismatch_count += 1;
        }
        if candidate.winning_customer_id.is_none() {
            no_winner_count += 1;
        }

        let result_id = repository::record_result_in_tx(
            &mut tx,
            auction_id,
            candidate.auction_batch_id,
            candidate.auction_item_id,
            candidate.winning_customer_id,
            candidate.winning_bid_item_id,
            candidate.winning_unit_price,
            verizon_award_price,
            add_back,
            restored_customer_price,
            OutcomeStatus::Won.as_str(),
            now,
            Some(source_file_id),
            admin.user_id,
        )
        .await?;

        if let Some(restored_unit) = restored_customer_price {
            if restored_unit > Decimal::ZERO {
                learned_won_prices.push((result_id, candidate.auction_item_id, restored_unit, now));
            }
        }

        let qty = Decimal::from(candidate.quantity);
        let extended = restored_customer_price.map(|p| (p * qty).round_dp(2));
        let vz_ext = verizon_award_price.map(|p| (p * qty).round_dp(2));
        let margin_ext = (add_back * qty).round_dp(2);

        if let Some(ext) = extended {
            total_won_value += ext;
        }
        if let Some(vc) = vz_ext {
            total_verizon_cost += vc;
        }
        total_deduction_added_back += margin_ext;
        matched_won_count += 1;

        if matched_rows.len() < 250 {
            matched_rows.push(MatchedWonRowSummary {
                row_number: row.row_number,
                listing_id: raw_listing.to_string(),
                original_filename: candidate.original_filename.clone(),
                quantity: candidate.quantity,
                winning_customer_id: candidate.winning_customer_id,
                winning_username: candidate.winning_username.clone(),
                snapshot_unit_price: candidate.winning_unit_price.map(format_money),
                expected_verizon_price: candidate.expected_verizon_price.map(format_money),
                verizon_won_price: verizon_award_price.map(format_money),
                deduction_added_back: format_money(add_back),
                restored_customer_price: restored_customer_price.map(format_money),
                extended_total: extended.map(format_money),
                margin_total: Some(format_money(margin_ext)),
                price_mismatch,
            });
        }
    }

    if !learned_won_prices.is_empty() {
        crate::modules::pricing::service::learn_from_won_results_in_tx(
            &mut tx,
            &learned_won_prices,
        )
        .await?;
    }

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::RESULTS_WON_MATCHED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "export_id": export_id,
                "source_file_id": source_file_id,
                "uploaded_filename": safe_name,
                "total_uploaded_rows": parsed.rows.len(),
                "matched_won_count": matched_won_count,
                "unmatched_count": unmatched_rows.len(),
                "price_mismatch_count": price_mismatch_count,
                "total_won_value": format_money(total_won_value),
            })),
    )
    .await?;

    tx.commit().await?;

    let winners_by_customer = repository::list_auction_customer_winners(&state.db, auction_id)
        .await?
        .into_iter()
        .map(winner_summary_to_response)
        .collect();

    Ok(MatchVerizonWonResponse {
        auction_id,
        export_id,
        uploaded_filename: safe_name,
        source_file_id,
        total_uploaded_rows: parsed.rows.len(),
        matched_won_count,
        unmatched_count: unmatched_rows.len(),
        no_winner_count,
        price_mismatch_count,
        total_won_value: format_money(total_won_value),
        total_verizon_cost: format_money(total_verizon_cost),
        total_deduction_added_back: format_money(total_deduction_added_back),
        matched_rows,
        unmatched_rows: unmatched_rows.into_iter().take(200).collect(),
        winners_by_customer,
    })
}

/// Paginated list of auction results (admin sees all; customer sees only their own won results).
pub async fn list_results(
    state: &AppState,
    auth: &AuthenticatedUser,
    query: ListResultsQuery,
) -> AppResult<(Vec<AuctionResultResponse>, PaginationMeta)> {
    let scoped_customer = if auth.is_customer() {
        Some(auth.user_id)
    } else {
        None
    };
    let include_internal_spread = auth.is_admin();
    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(50)),
    };
    let (rows, total) =
        repository::list_results(&state.db, &query, scoped_customer, pagination.clone()).await?;
    let items = rows
        .into_iter()
        .map(|row| result_row_to_response(row, include_internal_spread))
        .collect();
    Ok((
        items,
        PaginationMeta::new(pagination.page(), pagination.per_page(), total),
    ))
}

/// Grouped per-customer winner breakdown for an auction (admin only).
pub async fn list_auction_winners(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<Vec<CustomerWinnerSummaryResponse>> {
    let _auction = bidding_repo::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    let rows = repository::list_auction_customer_winners(&state.db, auction_id).await?;
    Ok(rows.into_iter().map(winner_summary_to_response).collect())
}

/// Download all auction won lots OR a single winning customer's won lots sheet (`.xlsx` or `.csv`).
pub async fn download_auction_winners(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    query: DownloadWinnersQuery,
) -> AppResult<DownloadFilePayload> {
    let auction = bidding_repo::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;

    let rows =
        repository::fetch_won_results_for_download(&state.db, auction_id, query.customer_id)
            .await?;

    let customer_token = if let Some(cid) = query.customer_id {
        let uname = bidding_repo::find_username_by_id(&state.db, cid)
            .await?
            .unwrap_or_else(|| "customer".to_string());
        Some(sanitize_filename_token(&uname))
    } else {
        None
    };

    // Default to clean customer-facing sheet (deduction hidden, restored customer price only) when
    // downloading an individual customer's won lots; default to internal margin sheet for all winners.
    let internal_mode = match query.mode.as_deref().map(str::trim) {
        Some(m) if m.eq_ignore_ascii_case("internal") => true,
        Some(m) if m.eq_ignore_ascii_case("customer") => false,
        _ => query.customer_id.is_none(),
    };

    let headers = if internal_mode {
        vec![
            "Source File".to_string(),
            "Listing Id".to_string(),
            "OEM".to_string(),
            "SKU".to_string(),
            "Description".to_string(),
            "Disposition".to_string(),
            "Quantity".to_string(),
            "Winning Username".to_string(),
            "Winning Customer".to_string(),
            "Verizon Award Price".to_string(),
            "Deduction Added Back".to_string(),
            "Customer Restored Price".to_string(),
            "Verizon Extended Cost".to_string(),
            "Customer Extended Total".to_string(),
            "Realized Margin".to_string(),
        ]
    } else {
        vec![
            "Source File".to_string(),
            "Listing Id".to_string(),
            "OEM".to_string(),
            "SKU".to_string(),
            "Description".to_string(),
            "Disposition".to_string(),
            "Quantity".to_string(),
            "Winning Username".to_string(),
            "Winning Customer".to_string(),
            "Unit Offer Price".to_string(),
            "Extended Total".to_string(),
        ]
    };

    let mut out_rows = Vec::with_capacity(rows.len());
    for row in rows {
        let raw = json_value_to_cell_map(&row.raw_row_data);
        let qty = Decimal::from(row.quantity);
        let restored_unit = row.final_price.or(row.winning_bid_amount);
        let restored_ext = restored_unit.map(|p| format_money(p * qty));
        let vz_unit = row.verizon_award_price.or(restored_unit);
        let vz_ext = vz_unit.map(|p| format_money(p * qty));
        let margin_ext = format_money(row.applied_deduction * qty);

        let mut cells = BTreeMap::new();
        cells.insert(
            "Source File".to_string(),
            row.original_filename
                .as_deref()
                .map(original_filename_stem)
                .unwrap_or_default(),
        );
        cells.insert("Listing Id".to_string(), row.source_item_id);
        cells.insert(
            "OEM".to_string(),
            raw.get("OEM")
                .cloned()
                .or(row.category)
                .unwrap_or_default(),
        );
        cells.insert("SKU".to_string(), raw.get("SKU").cloned().unwrap_or_default());
        cells.insert(
            "Description".to_string(),
            raw.get("Description")
                .cloned()
                .or(row.description)
                .unwrap_or_default(),
        );
        cells.insert(
            "Disposition".to_string(),
            raw.get("Disposition")
                .cloned()
                .or(row.grade)
                .unwrap_or_default(),
        );
        cells.insert("Quantity".to_string(), row.quantity.to_string());
        cells.insert(
            "Winning Username".to_string(),
            row.winning_username.unwrap_or_default(),
        );
        cells.insert(
            "Winning Customer".to_string(),
            row.winning_full_name.unwrap_or_default(),
        );

        if internal_mode {
            cells.insert(
                "Verizon Award Price".to_string(),
                vz_unit.map(format_money).unwrap_or_default(),
            );
            cells.insert(
                "Deduction Added Back".to_string(),
                format_money(row.applied_deduction),
            );
            cells.insert(
                "Customer Restored Price".to_string(),
                restored_unit.map(format_money).unwrap_or_default(),
            );
            cells.insert("Verizon Extended Cost".to_string(), vz_ext.unwrap_or_default());
            cells.insert(
                "Customer Extended Total".to_string(),
                restored_ext.unwrap_or_default(),
            );
            cells.insert("Realized Margin".to_string(), margin_ext);
        } else {
            cells.insert(
                "Unit Offer Price".to_string(),
                restored_unit.map(format_money).unwrap_or_default(),
            );
            cells.insert("Extended Total".to_string(), restored_ext.unwrap_or_default());
        }
        out_rows.push(cells);
    }

    let format = query
        .format
        .as_deref()
        .and_then(|s| ExportFileFormat::from_str(s).ok())
        .unwrap_or(ExportFileFormat::Xlsx);

    let auction_slug = auction
        .reference_code
        .as_deref()
        .map(sanitize_filename_token)
        .unwrap_or_else(|| sanitize_filename_token(&sanitize_text(&auction.title, 40)));

    let filename = match (&customer_token, internal_mode) {
        (Some(uname), false) => format!("{auction_slug}_won_{uname}.{}", format.as_str()),
        (Some(uname), true) => format!("{auction_slug}_won_{uname}_internal.{}", format.as_str()),
        (None, true) => format!("{auction_slug}_all_winners_internal.{}", format.as_str()),
        (None, false) => format!("{auction_slug}_all_winners.{}", format.as_str()),
    };

    let sheet = ExportSheetPayload {
        sheet_name: customer_token
            .as_deref()
            .map(|u| format!("Won_{u}"))
            .unwrap_or_else(|| "Won Bids".to_string()),
        headers: headers.clone(),
        rows: out_rows.clone(),
        money_columns: HashSet::from([
            "Unit Offer Price".to_string(),
            "Extended Total".to_string(),
            "Verizon Award Price".to_string(),
            "Deduction Added Back".to_string(),
            "Customer Restored Price".to_string(),
            "Verizon Extended Cost".to_string(),
            "Customer Extended Total".to_string(),
            "Realized Margin".to_string(),
        ]),
        integer_columns: HashSet::from(["Quantity".to_string()]),
    };

    let bytes = tokio::task::spawn_blocking(move || match format {
        ExportFileFormat::Xlsx => generate_xlsx_workbook(&[sheet]),
        ExportFileFormat::Csv => generate_csv_bytes(&headers, &out_rows),
    })
    .await
    .map_err(|err| AppError::internal(format!("winners export task panicked: {err}")))??;

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::RESULTS_WINNER_EXPORTED, "auction")
            .actor(Some(admin.user_id))
            .entity_id(Some(auction_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "customer_id": query.customer_id,
                "filename": filename,
                "format": format.as_str(),
            })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename,
        content_type: format.content_type().to_string(),
        bytes,
    })
}
