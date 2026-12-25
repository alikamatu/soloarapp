use std::collections::{BTreeMap, HashMap, HashSet};
use std::str::FromStr;

use chrono::Utc;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::service::sanitize_text;
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::modules::bidders::{naming, repository as bidders_repo};
use crate::modules::bidding::repository as bidding_repo;
use crate::modules::bidding::service::{
    format_money, load_auction_deduction_map, original_filename_stem, parse_positive_offer_price,
    sanitize_filename_token,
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
    MatchVerizonWonResponse, MatchedWonRowSummary, UnmatchedWonRow, EditOutcomeRequest,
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

/// Upload Verizon's award file and work out which lots we won.
///
/// Each `Listing Id` is compared with the price in our latest submission (`highest_bid_snapshots`),
/// falling back to live highest bids when nothing was exported.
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

    let find_column = |names: &[&str]| {
        names.iter().find_map(|name| {
            parsed
                .headers
                .iter()
                .find(|h| normalize_header_token(h) == *name)
                .cloned()
        })
    };
    // Most specific first: an award file may also repeat the price we offered.
    let won_price_col = find_column(&[
        "unit_awarded_price",
        "awarded_unit_price",
        "awarded_price",
        "award_price",
        "winning_unit_offer_price",
        "winning_price",
        "won_price",
        "final_price",
        "unit_offer_price",
        "offer_price",
        "unit_price",
    ]);
    let quantity_col = find_column(&["awarded_quantity", "quantity_awarded", "quantity", "qty"]);

    // Load authoritative winner lookup keyed by lowercase `Listing Id`
    struct WinnerCandidate {
        auction_item_id: Uuid,
        auction_batch_id: Uuid,
        original_filename: String,
        quantity: i32,
        import_id: Option<Uuid>,
        winning_bid_item_id: Option<Uuid>,
        winning_customer_id: Option<Uuid>,
        winning_username: Option<String>,
        winning_unit_price: Option<Decimal>,
        invisible_deduction: Decimal,
        expected_verizon_price: Option<Decimal>,
    }

    let item_batches = repository::fetch_item_batch_map(&state.db, auction_id).await?;
    let batch_by_item: HashMap<Uuid, (Uuid, Option<Uuid>)> = item_batches
        .into_iter()
        .map(|(item_id, batch_id, import_id)| (item_id, (batch_id, import_id)))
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
        if let Some(&(batch_id, import_id)) = batch_by_item.get(&snap.auction_item_id) {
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
                    import_id,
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
            let outcome = deduction_map.resolve((&row).into(), up);
            (outcome.applied_deduction, Some(outcome.adjusted_unit_price))
        } else {
            (Decimal::ZERO, None)
        };
        winner_lookup.entry(key).or_insert(WinnerCandidate {
            auction_item_id: row.auction_item_id,
            auction_batch_id: row.auction_batch_id,
            original_filename: row.original_filename,
            quantity: row.quantity,
            import_id: row.import_id,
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
    let mut lost_count = 0_usize;
    let mut review_count = 0_usize;
    let mut no_winner_count = 0_usize;
    let mut price_mismatch_count = 0_usize;
    let mut total_won_value = Decimal::ZERO;
    let mut total_verizon_cost = Decimal::ZERO;
    let mut total_deduction_added_back = Decimal::ZERO;
    let mut seen_items: HashSet<Uuid> = HashSet::new();
    let mut seen_imports: HashSet<Uuid> = HashSet::new();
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

        if let Some(import_id) = candidate.import_id {
            seen_imports.insert(import_id);
        }

        // Verizon also lists lots nobody here bid on; those are not ours to record.
        let (Some(customer_price), Some(_)) =
            (candidate.winning_unit_price, candidate.winning_customer_id)
        else {
            no_winner_count += 1;
            continue;
        };

        let verizon_price: Option<Decimal> = won_price_col
            .as_deref()
            .and_then(|col| row.cells.get(col))
            .and_then(|raw| parse_non_negative_price(raw).ok().flatten())
            .map(|p| p.round_dp(2));
        let expected_price = candidate
            .expected_verizon_price
            .unwrap_or(customer_price)
            .round_dp(2);

        // Verizon publishes the winning price for each lot, so we only won where it equals the price we
        // sent. A sheet with no price column at all is a plain list of our wins.
        let outcome = match (won_price_col.is_some(), verizon_price) {
            (false, _) => OutcomeStatus::Won,
            (true, Some(price)) if price == expected_price => OutcomeStatus::Won,
            (true, Some(price)) if price > expected_price => OutcomeStatus::Lost,
            (true, _) => OutcomeStatus::Pending,
        };
        let won = outcome == OutcomeStatus::Won;
        let price_mismatch = verizon_price.is_some_and(|p| p != expected_price);
        price_mismatch_count += usize::from(price_mismatch);
        match outcome {
            OutcomeStatus::Won => matched_won_count += 1,
            OutcomeStatus::Lost => lost_count += 1,
            _ => review_count += 1,
        }

        let awarded_quantity = quantity_col
            .as_deref()
            .and_then(|col| row.cells.get(col))
            .and_then(|raw| raw.trim().replace(',', "").parse::<Decimal>().ok())
            .filter(|q| q.fract().is_zero())
            .and_then(|q| q.to_i32())
            .filter(|&q| q > 0);
        let quantity = awarded_quantity.unwrap_or(candidate.quantity);
        let verizon_award_price = verizon_price.or(won.then_some(expected_price));
        let add_back = candidate.invisible_deduction;
        // The winner pays their own bid: Verizon's price with the commission added back.
        let restored_customer_price = won.then_some(customer_price);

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
            awarded_quantity,
            outcome.as_str(),
            now,
            Some(source_file_id),
            admin.user_id,
        )
        .await?;

        let qty = Decimal::from(quantity);
        let extended = restored_customer_price.map(|p| (p * qty).round_dp(2));
        let margin_ext = won.then(|| (add_back * qty).round_dp(2));
        if won {
            learned_won_prices.push((result_id, candidate.auction_item_id, customer_price, now));
            total_won_value += extended.unwrap_or_default();
            total_verizon_cost += (verizon_award_price.unwrap_or_default() * qty).round_dp(2);
            total_deduction_added_back += margin_ext.unwrap_or_default();
        }

        if matched_rows.len() < 500 {
            matched_rows.push(MatchedWonRowSummary {
                row_number: row.row_number,
                listing_id: raw_listing.to_string(),
                original_filename: candidate.original_filename.clone(),
                quantity,
                winning_customer_id: candidate.winning_customer_id,
                winning_username: candidate.winning_username.clone(),
                snapshot_unit_price: Some(format_money(customer_price)),
                expected_verizon_price: Some(format_money(expected_price)),
                verizon_won_price: verizon_award_price.map(format_money),
                deduction_added_back: format_money(add_back),
                restored_customer_price: restored_customer_price.map(format_money),
                extended_total: extended.map(format_money),
                margin_total: margin_ext.map(format_money),
                price_mismatch,
                outcome,
            });
        }
    }

    if seen_items.is_empty() {
        return Err(AppError::validation_fields(
            "None of the listings in this file belong to the selected auction",
            vec![FieldError::with_code(
                "file",
                "NO_MATCHING_LISTINGS",
                "Check that you chose the right auction for this award file",
            )],
        ));
    }

    // Anything we submitted on these sales that Verizon left out was not awarded to us. A result that
    // is already on record stays, so awards split over several files add up.
    let already_recorded: HashSet<Uuid> = repository::items_with_results_in_tx(&mut tx, auction_id)
        .await?
        .into_iter()
        .collect();
    let mut not_awarded_count = 0_usize;
    for candidate in winner_lookup.values() {
        let in_sale = candidate
            .import_id
            .is_some_and(|id| seen_imports.contains(&id));
        if !in_sale
            || candidate.winning_customer_id.is_none()
            || seen_items.contains(&candidate.auction_item_id)
            || already_recorded.contains(&candidate.auction_item_id)
        {
            continue;
        }
        repository::record_result_in_tx(
            &mut tx,
            auction_id,
            candidate.auction_batch_id,
            candidate.auction_item_id,
            candidate.winning_customer_id,
            candidate.winning_bid_item_id,
            candidate.winning_unit_price,
            None,
            candidate.invisible_deduction,
            None,
            None,
            OutcomeStatus::Lost.as_str(),
            now,
            Some(source_file_id),
            admin.user_id,
        )
        .await?;
        not_awarded_count += 1;
    }

    // One Verizon lot is one sale, so the number in the filename is only meaningful for a single sale.
    let lot_number = naming::lot_number_from_filename(&safe_name).filter(|_| seen_imports.len() == 1);
    for import_id in &seen_imports {
        bidders_repo::record_award_file_in_tx(
            &mut tx,
            *import_id,
            lot_number.as_deref(),
            source_file_id,
        )
        .await?;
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
                "lost_count": lost_count,
                "not_awarded_count": not_awarded_count,
                "review_count": review_count,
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
        lost_count,
        not_awarded_count,
        review_count,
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

/// Correct one listing's result, for example after Verizon confirms an unclear award by phone.
pub async fn edit_outcome(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    result_id: Uuid,
    payload: EditOutcomeRequest,
) -> AppResult<()> {
    let invalid = |field: &str, message: String| {
        AppError::validation_fields(
            message.clone(),
            vec![FieldError::with_code(field, "INVALID_OUTCOME", message)],
        )
    };
    let won = match payload.outcome_status {
        OutcomeStatus::Won => true,
        OutcomeStatus::Lost => false,
        _ => return Err(invalid("outcome_status", "Choose won or lost".to_string())),
    };
    if payload.quantity.is_some_and(|q| q <= 0) {
        return Err(invalid("quantity", "Units must be at least 1".to_string()));
    }
    let typed_price = match payload.unit_price.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(raw) => Some(parse_positive_offer_price(raw).map_err(|m| invalid("unit_price", m))?),
    };

    let mut tx = database::begin_tx(&state.db).await?;
    let current = repository::find_result_for_update(&mut tx, result_id)
        .await?
        .ok_or_else(|| AppError::not_found("Result was not found or was replaced by a newer one"))?;
    if won && current.winning_customer_id.is_none() {
        return Err(invalid("outcome_status", "Nobody bid on this listing".to_string()));
    }
    let final_price = typed_price
        .or(current.final_price)
        .or(current.winning_bid_amount)
        .filter(|_| won);
    let quantity = payload.quantity.or(current.awarded_quantity);
    // Verizon's cost for a win is the price the bidder pays less our commission.
    let verizon_price = if won {
        final_price.map(|p| (p - current.applied_deduction).max(Decimal::ZERO))
    } else {
        current.verizon_award_price
    };
    let now = Utc::now();
    let new_id = repository::record_result_in_tx(
        &mut tx,
        current.auction_id,
        current.auction_batch_id,
        current.auction_item_id,
        current.winning_customer_id,
        current.winning_bid_item_id,
        current.winning_bid_amount,
        verizon_price,
        current.applied_deduction,
        final_price,
        quantity,
        payload.outcome_status.as_str(),
        now,
        current.source_file_id,
        admin.user_id,
    )
    .await?;
    if let Some(price) = final_price {
        crate::modules::pricing::service::learn_from_won_results_in_tx(
            &mut tx,
            &[(new_id, current.auction_item_id, price, now)],
        )
        .await?;
    }
    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::RESULTS_OUTCOME_EDITED, "auction_item")
            .actor(Some(admin.user_id))
            .entity_id(Some(current.auction_item_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": current.auction_id,
                "outcome_status": payload.outcome_status.as_str(),
                "unit_price": final_price.map(format_money),
                "quantity": quantity,
            })),
    )
    .await?;
    tx.commit().await?;
    Ok(())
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
