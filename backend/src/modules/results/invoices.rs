//! Award Invoices: one workbook per winning bidder per sale.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use crate::api::AppState;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::modules::bidders::naming;
use crate::modules::bidding::repository as bidding_repo;
use crate::modules::bidding::service::format_money;
use crate::modules::exports::workbooks::{award_invoice_xlsx, AwardInvoice, LotFacts};
use crate::modules::imports::dto::DownloadFilePayload;
use crate::shared::{AppError, AppResult};

use super::dto::AwardInvoiceResponse;
use super::model::InvoiceLineRow;
use super::repository;

fn sale_code(row: &InvoiceLineRow) -> String {
    row.sale_code
        .clone()
        .unwrap_or_else(|| naming::sale_code_from_filename(&row.original_filename))
}

/// Date printed on the invoice: set by an admin, else the sale day, else the day awards were recorded.
fn invoice_date(row: &InvoiceLineRow, sale_code: &str) -> NaiveDate {
    row.award_date
        .or_else(|| naming::sale_date(sale_code))
        .unwrap_or(row.result_date)
}

fn us_date(date: NaiveDate) -> String {
    date.format("%m/%d/%Y").to_string()
}

fn summarize(rows: &[InvoiceLineRow]) -> Vec<AwardInvoiceResponse> {
    rows.chunk_by(|a, b| a.import_id == b.import_id && a.customer_id == b.customer_id)
        .map(|lines| {
            let first = &lines[0];
            let sale_code = sale_code(first);
            let total: Decimal = lines
                .iter()
                .map(|l| l.unit_price * Decimal::from(l.quantity))
                .sum();
            AwardInvoiceResponse {
                import_id: first.import_id,
                customer_id: first.customer_id,
                bidder: first.bidder.clone(),
                bill_to_name: first.bill_to_name.clone(),
                filename: naming::award_invoice_filename(&first.bidder, &sale_code),
                award_date: invoice_date(first, &sale_code),
                sale_code,
                lot_number: first.lot_number.clone(),
                line_count: lines.len(),
                total_units: lines.iter().map(|l| i64::from(l.quantity)).sum(),
                total_amount: format_money(total),
            }
        })
        .collect()
}

pub async fn list_for_auction(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<Vec<AwardInvoiceResponse>> {
    bidding_repo::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    let rows = repository::list_invoice_lines(&state.db, Some(auction_id), None, None).await?;
    Ok(summarize(&rows))
}

pub async fn list_for_customer(
    state: &AppState,
    customer: &AuthenticatedUser,
) -> AppResult<Vec<AwardInvoiceResponse>> {
    let rows =
        repository::list_invoice_lines(&state.db, None, None, Some(customer.user_id)).await?;
    Ok(summarize(&rows))
}

/// Build one invoice. Callers must pass the signed-in customer's own id for customer downloads.
pub async fn download(
    state: &AppState,
    ctx: &ClientContext,
    actor: &AuthenticatedUser,
    import_id: Uuid,
    customer_id: Uuid,
) -> AppResult<DownloadFilePayload> {
    let rows =
        repository::list_invoice_lines(&state.db, None, Some(import_id), Some(customer_id)).await?;
    let first = rows
        .first()
        .ok_or_else(|| AppError::not_found("No awarded lots were found for this bidder"))?;
    let sale_code = sale_code(first);
    let filename = naming::award_invoice_filename(&first.bidder, &sale_code);
    let invoice = AwardInvoice {
        bill_to: first.bill_to_name.clone(),
        date: us_date(invoice_date(first, &sale_code)),
        sale_code,
        lot_number: first.lot_number.clone().unwrap_or_default(),
        lines: rows
            .iter()
            .map(|r| {
                (
                    LotFacts::from_row(
                        &r.source_item_id,
                        r.quantity,
                        &r.raw_row_data,
                        r.category.as_deref(),
                        r.grade.as_deref(),
                        r.description.as_deref(),
                    ),
                    r.unit_price,
                )
            })
            .collect(),
    };
    let bytes = tokio::task::spawn_blocking(move || award_invoice_xlsx(&invoice))
        .await
        .map_err(|err| AppError::internal(format!("award invoice task panicked: {err}")))??;

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::RESULTS_AWARD_INVOICE_DOWNLOADED, "import")
            .actor(Some(actor.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "customer_id": customer_id, "filename": filename })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename,
        content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            .to_string(),
        bytes,
    })
}
