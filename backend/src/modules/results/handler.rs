use axum::body::Body;
use axum::extract::{Multipart, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath, ApiQuery};
use crate::api::response::{ok, paginated};
use crate::api::AppState;
use crate::modules::auth::{AuthenticatedUser, ClientContext, RequireAdmin, RequireCustomer};
use crate::modules::imports::dto::DownloadFilePayload;
use crate::shared::response::MessageResponse;
use crate::shared::{ApiResponse, AppError, AppResult, FieldError, PaginatedResponse};

use super::dto::{
    AuctionResultResponse, AwardInvoiceResponse, CustomerWinnerSummaryResponse,
    DownloadWinnersQuery, EditOutcomeRequest, ListResultsQuery, MatchVerizonWonResponse,
};
use super::history::{
    self, CustomerHistoryQuery, CustomerHistoryResponse, DownloadCustomerHistoryQuery,
};
use super::{invoices, service};

fn download_response(payload: DownloadFilePayload) -> AppResult<Response> {
    let safe_disposition = format!(
        "attachment; filename=\"{}\"",
        payload.filename.replace(['"', '\\', '\r', '\n'], "_")
    );
    let content_type = HeaderValue::from_str(&payload.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition = HeaderValue::from_str(&safe_disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"winners.xlsx\""));

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "private, no-store")
        .body(Body::from(payload.bytes))
        .map_err(|err| AppError::internal(format!("failed to build download response: {err}")))
}

/// Upload Verizon's returned Won-Bids sheet and automatically match winners via `highest_bid_snapshots`.
#[utoipa::path(
    post,
    path = "/api/v1/results/match-won-bids",
    tag = "results",
    responses((status = 200, description = "Verizon won-bids reconciliation summary", body = MatchVerizonWonResponse))
)]
pub async fn match_verizon_won_bids(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    mut multipart: Multipart,
) -> AppResult<ApiResponse<MatchVerizonWonResponse>> {
    let mut auction_id: Option<Uuid> = None;
    let mut export_id: Option<Uuid> = None;
    let mut filename: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart.next_field().await.map_err(|err| {
        AppError::validation_fields(
            format!("Invalid multipart upload: {err}"),
            vec![FieldError::with_code(
                "file",
                "INVALID_MULTIPART",
                "Upload a valid .xlsx, .xls, or .csv file",
            )],
        )
    })? {
        match field.name() {
            Some("auction_id") => {
                let raw = field.text().await.unwrap_or_default();
                let parsed = Uuid::parse_str(raw.trim()).map_err(|_| {
                    AppError::validation_fields(
                        "Invalid auction_id",
                        vec![FieldError::with_code(
                            "auction_id",
                            "INVALID_UUID",
                            "Select a valid auction",
                        )],
                    )
                })?;
                auction_id = Some(parsed);
            }
            Some("export_id") => {
                let raw = field.text().await.unwrap_or_default();
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    let parsed = Uuid::parse_str(trimmed).map_err(|_| {
                        AppError::validation_fields(
                            "Invalid export_id",
                            vec![FieldError::with_code(
                                "export_id",
                                "INVALID_UUID",
                                "Select a valid export snapshot or leave blank to use latest",
                            )],
                        )
                    })?;
                    export_id = Some(parsed);
                }
            }
            Some("file") => {
                filename = field
                    .file_name()
                    .map(ToOwned::to_owned)
                    .or_else(|| Some("verizon_won_bids.xlsx".to_string()));
                let bytes = field.bytes().await.map_err(|err| {
                    AppError::validation_fields(
                        format!("Failed to read uploaded won-bids file: {err}"),
                        vec![FieldError::with_code(
                            "file",
                            "FILE_READ_ERROR",
                            "Could not read the uploaded spreadsheet bytes",
                        )],
                    )
                })?;
                file_bytes = Some(bytes.to_vec());
            }
            _ => {}
        }
    }

    let aid = auction_id.ok_or_else(|| {
        AppError::validation_fields(
            "Select an auction before uploading Verizon Won Bids",
            vec![FieldError::with_code(
                "auction_id",
                "REQUIRED",
                "Choose the auction these won bids belong to",
            )],
        )
    })?;

    let raw_bytes = file_bytes.ok_or_else(|| {
        AppError::validation_fields(
            "Select Verizon's Won-Bids spreadsheet file to upload",
            vec![FieldError::with_code(
                "file",
                "FILE_REQUIRED",
                "Attach a .xlsx, .xls, or .csv file",
            )],
        )
    })?;

    let data = service::match_verizon_won_bids(
        &state,
        &ctx,
        &admin,
        aid,
        export_id,
        filename.unwrap_or_else(|| "verizon_won_bids.xlsx".to_string()),
        raw_bytes,
    )
    .await?;

    Ok(ok(data))
}

/// Paginated list of persisted auction results.
#[utoipa::path(
    get,
    path = "/api/v1/results",
    tag = "results",
    params(ListResultsQuery),
    responses((status = 200, description = "Auction results", body = [AuctionResultResponse]))
)]
pub async fn list_results(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiQuery(query): ApiQuery<ListResultsQuery>,
) -> AppResult<PaginatedResponse<AuctionResultResponse>> {
    let (items, pagination) = service::list_results(&state, &auth, query).await?;
    Ok(paginated(items, pagination))
}

/// Grouped per-customer winner breakdown for an auction.
#[utoipa::path(
    get,
    path = "/api/v1/results/auctions/{auction_id}/winners",
    tag = "results",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "Winning customers for auction", body = [CustomerWinnerSummaryResponse]))
)]
pub async fn list_auction_winners(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(auction_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<CustomerWinnerSummaryResponse>>> {
    let data = service::list_auction_winners(&state, &admin, auction_id).await?;
    Ok(ok(data))
}

/// Download all won lots for an auction OR an individual customer's won lots sheet.
#[utoipa::path(
    get,
    path = "/api/v1/results/auctions/{auction_id}/winners/download",
    tag = "results",
    params(("auction_id" = Uuid, Path, description = "Auction ID"), DownloadWinnersQuery),
    responses((status = 200, description = "Winners file download"))
)]
pub async fn download_auction_winners(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(auction_id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<DownloadWinnersQuery>,
) -> AppResult<Response> {
    let payload =
        service::download_auction_winners(&state, &ctx, &admin, auction_id, query).await?;
    download_response(payload)
}

/// Complete customer participation summary and itemized bid outcomes (`/api/v1/results/my-history`).
#[utoipa::path(
    get,
    path = "/api/v1/results/my-history",
    tag = "results",
    params(CustomerHistoryQuery),
    responses((status = 200, description = "Customer auction participation and outcome history", body = CustomerHistoryResponse))
)]
pub async fn get_my_history(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ApiQuery(query): ApiQuery<CustomerHistoryQuery>,
) -> AppResult<ApiResponse<CustomerHistoryResponse>> {
    let data = history::get_customer_history(&state, &customer, query).await?;
    Ok(ok(data))
}

/// Download the customer's clean personal auction history or won lots sheet (`.xlsx` or `.csv`).
#[utoipa::path(
    get,
    path = "/api/v1/results/my-history/download",
    tag = "results",
    params(DownloadCustomerHistoryQuery),
    responses((status = 200, description = "Customer history spreadsheet download"))
)]
pub async fn download_my_history(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ctx: ClientContext,
    ApiQuery(query): ApiQuery<DownloadCustomerHistoryQuery>,
) -> AppResult<Response> {
    let payload = history::download_customer_history(&state, &ctx, &customer, query).await?;
    download_response(payload)
}

/// Correct one listing's result.
#[utoipa::path(
    put,
    path = "/api/v1/results/{result_id}/outcome",
    tag = "results",
    params(("result_id" = Uuid, Path, description = "Current result ID")),
    request_body = EditOutcomeRequest,
    responses((status = 200, description = "Result corrected", body = MessageResponse))
)]
pub async fn edit_outcome(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(result_id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<EditOutcomeRequest>,
) -> AppResult<ApiResponse<MessageResponse>> {
    service::edit_outcome(&state, &ctx, &admin, result_id, payload).await?;
    Ok(ok(MessageResponse::new("Result updated")))
}

/// Award Invoices for every winner in an auction.
#[utoipa::path(
    get,
    path = "/api/v1/results/auctions/{auction_id}/invoices",
    tag = "results",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "Award Invoices", body = [AwardInvoiceResponse]))
)]
pub async fn list_auction_invoices(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(auction_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<AwardInvoiceResponse>>> {
    Ok(ok(invoices::list_for_auction(&state, &admin, auction_id).await?))
}

/// Download one winner's Award Invoice.
#[utoipa::path(
    get,
    path = "/api/v1/results/invoices/{import_id}/{customer_id}/download",
    tag = "results",
    params(
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID"),
        ("customer_id" = Uuid, Path, description = "Customer ID")
    ),
    responses((status = 200, description = "Award Invoice workbook"))
)]
pub async fn download_invoice(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath((import_id, customer_id)): ApiPath<(Uuid, Uuid)>,
) -> AppResult<Response> {
    download_response(invoices::download(&state, &ctx, &admin, import_id, customer_id).await?)
}

/// The signed-in customer's own Award Invoices.
#[utoipa::path(
    get,
    path = "/api/v1/results/my-invoices",
    tag = "results",
    responses((status = 200, description = "Award Invoices", body = [AwardInvoiceResponse]))
)]
pub async fn list_my_invoices(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
) -> AppResult<ApiResponse<Vec<AwardInvoiceResponse>>> {
    Ok(ok(invoices::list_for_customer(&state, &customer).await?))
}

/// Download the signed-in customer's own Award Invoice for one sale.
#[utoipa::path(
    get,
    path = "/api/v1/results/my-invoices/{import_id}/download",
    tag = "results",
    params(("import_id" = Uuid, Path, description = "Bid sheet Import ID")),
    responses((status = 200, description = "Award Invoice workbook"))
)]
pub async fn download_my_invoice(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ctx: ClientContext,
    ApiPath(import_id): ApiPath<Uuid>,
) -> AppResult<Response> {
    download_response(
        invoices::download(&state, &ctx, &customer, import_id, customer.user_id).await?,
    )
}
