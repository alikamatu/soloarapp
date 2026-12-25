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
use crate::shared::{
    ApiResponse, AppError, AppResult, FieldError, MessageResponse, PaginatedResponse,
};

use super::dto::{
    AdminAggregatedBidResponse, AdminAggregatedBidsQuery, AdminAuctionBidOverviewResponse,
    AdminCustomerSheetPreviewRow, AuctionBidSheetsResponse, AuctionDeductionsResponse,
    BidRevisionResponse, BidSheetGridRowResponse, BidSheetRowsQuery, BidSubmissionResponse,
    CompetingBidResponse, CustomerSubmittedFileResponse, DownloadBidFileQuery,
    ImportCustomerPricesResponse, MyBidItemResponse, MyBidsQuery, SaveDraftsRequest,
    SaveDraftsResponse, SubmissionPriceRequest, SubmitBulkBidsRequest, SubmitSheetBidsRequest, TieOverrideRequest,
    UpdateAuctionDeductionsRequest,
};
use super::service;

fn file_download_response(payload: DownloadFilePayload) -> AppResult<Response> {
    let safe_disposition = format!(
        "attachment; filename=\"{}\"",
        payload.filename.replace(['"', '\\', '\r', '\n'], "_")
    );
    let content_type = HeaderValue::from_str(&payload.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition = HeaderValue::from_str(&safe_disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"bid_sheet.xlsx\""));

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "private, no-store")
        .body(Body::from(payload.bytes))
        .map_err(|err| AppError::internal(format!("failed to build download response: {err}")))
}

/// List published Verizon bid sheets in an auction along with the customer's draft & submitted counts.
#[utoipa::path(
    get,
    path = "/api/v1/auctions/{auction_id}/bid-sheets",
    tag = "bidding",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "Published bid sheets for customer bidding", body = AuctionBidSheetsResponse))
)]
pub async fn list_auction_bid_sheets(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath(auction_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AuctionBidSheetsResponse>> {
    let data = service::list_auction_bid_sheets(&state, &auth, auction_id).await?;
    Ok(ok(data))
}

/// Paginated Excel-sheet rows for one Verizon bid file merged with ONLY the customer's own offers.
#[utoipa::path(
    get,
    path = "/api/v1/auctions/{auction_id}/bid-sheets/{import_id}/rows",
    tag = "bidding",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID"),
        BidSheetRowsQuery
    ),
    responses((status = 200, description = "Excel-grid rows for customer bidding", body = [BidSheetGridRowResponse]))
)]
pub async fn list_bid_sheet_rows(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath((auction_id, import_id)): ApiPath<(Uuid, Uuid)>,
    ApiQuery(query): ApiQuery<BidSheetRowsQuery>,
) -> AppResult<PaginatedResponse<BidSheetGridRowResponse>> {
    let (items, pagination) =
        service::list_bid_sheet_rows(&state, &auth, auction_id, import_id, query).await?;
    Ok(paginated(items, pagination))
}

/// Auto-save / batch-save draft `Unit Offer Price` values for a customer bid sheet.
#[utoipa::path(
    put,
    path = "/api/v1/auctions/{auction_id}/bid-sheets/{import_id}/drafts",
    tag = "bidding",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID")
    ),
    request_body = SaveDraftsRequest,
    responses((status = 200, description = "Draft offers saved", body = SaveDraftsResponse))
)]
pub async fn save_sheet_drafts(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ApiPath((auction_id, import_id)): ApiPath<(Uuid, Uuid)>,
    ApiJson(payload): ApiJson<SaveDraftsRequest>,
) -> AppResult<ApiResponse<SaveDraftsResponse>> {
    let data =
        service::save_sheet_drafts(&state, &customer, auction_id, import_id, payload).await?;
    Ok(ok(data))
}

/// Upload a customer's filled `.xlsx`/`.xls`/`.csv` to auto-populate `Unit Offer Price` drafts by `Listing Id`.
#[utoipa::path(
    post,
    path = "/api/v1/auctions/{auction_id}/bid-sheets/{import_id}/import-prices",
    tag = "bidding",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID")
    ),
    responses((status = 200, description = "Prices imported into customer drafts", body = ImportCustomerPricesResponse))
)]
pub async fn import_customer_prices(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ctx: ClientContext,
    ApiPath((auction_id, import_id)): ApiPath<(Uuid, Uuid)>,
    mut multipart: Multipart,
) -> AppResult<ApiResponse<ImportCustomerPricesResponse>> {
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
        if field.name() == Some("file") {
            filename = field
                .file_name()
                .map(ToOwned::to_owned)
                .or_else(|| Some("filled_bids.xlsx".to_string()));
            let bytes = field.bytes().await.map_err(|err| {
                AppError::validation_fields(
                    format!("Failed to read uploaded file: {err}"),
                    vec![FieldError::with_code(
                        "file",
                        "FILE_READ_ERROR",
                        "Could not read the uploaded spreadsheet bytes",
                    )],
                )
            })?;
            file_bytes = Some(bytes.to_vec());
        }
    }

    let raw_bytes = file_bytes.ok_or_else(|| {
        AppError::validation_fields(
            "Select a spreadsheet file to import prices from",
            vec![FieldError::with_code(
                "file",
                "FILE_REQUIRED",
                "Attach a .xlsx, .xls, or .csv file",
            )],
        )
    })?;

    let data = service::import_customer_prices_from_file(
        &state,
        &ctx,
        &customer,
        auction_id,
        import_id,
        filename.unwrap_or_else(|| "filled_bids.xlsx".to_string()),
        raw_bytes,
    )
    .await?;
    Ok(ok(data))
}

/// Submit offers for a single Verizon bid file atomically (attaching customer username).
#[utoipa::path(
    post,
    path = "/api/v1/bids/sheets/{import_id}/submit",
    tag = "bidding",
    params(("import_id" = Uuid, Path, description = "Bid sheet Import ID")),
    request_body = SubmitSheetBidsRequest,
    responses((status = 200, description = "Bid sheet submitted", body = BidSubmissionResponse))
)]
pub async fn submit_sheet_bids(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ctx: ClientContext,
    ApiPath(import_id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<SubmitSheetBidsRequest>,
) -> AppResult<ApiResponse<BidSubmissionResponse>> {
    let data = service::submit_sheet_bids(&state, &ctx, &customer, import_id, payload).await?;
    Ok(ok(data))
}

/// Bulk-submit offers across multiple or all Verizon bid files in an auction atomically.
#[utoipa::path(
    post,
    path = "/api/v1/bids/bulk",
    tag = "bidding",
    request_body = SubmitBulkBidsRequest,
    responses((status = 200, description = "Bulk bid sheets submitted", body = BidSubmissionResponse))
)]
pub async fn submit_bulk_bids(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<SubmitBulkBidsRequest>,
) -> AppResult<ApiResponse<BidSubmissionResponse>> {
    let data = service::submit_bulk_bids(&state, &ctx, &customer, payload).await?;
    Ok(ok(data))
}

/// Withdraw an active bid item owned by the customer before auction close.
#[utoipa::path(
    delete,
    path = "/api/v1/bids/items/{bid_item_id}",
    tag = "bidding",
    params(("bid_item_id" = Uuid, Path, description = "Bid Item ID")),
    responses((status = 200, description = "Bid withdrawn", body = MessageResponse))
)]
pub async fn withdraw_bid_item(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ctx: ClientContext,
    ApiPath(bid_item_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<MessageResponse>> {
    service::withdraw_bid_item(&state, &ctx, &customer, bid_item_id).await?;
    Ok(ok(MessageResponse::new("Bid withdrawn successfully")))
}

/// List customer's own submitted bid files across auctions.
#[utoipa::path(
    get,
    path = "/api/v1/bids/my-files",
    tag = "bidding",
    responses((status = 200, description = "Customer's submitted bid files", body = [CustomerSubmittedFileResponse]))
)]
pub async fn list_my_submitted_files(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ApiQuery(query): ApiQuery<MyBidsQuery>,
) -> AppResult<ApiResponse<Vec<CustomerSubmittedFileResponse>>> {
    let data = service::list_my_submitted_files(&state, &customer, query.auction_id).await?;
    Ok(ok(data))
}

/// Download the customer's own submitted bid sheet (`<original_stem>_<username>.xlsx|.csv`) with `Username` column.
#[utoipa::path(
    get,
    path = "/api/v1/bids/my-files/{import_id}/download",
    tag = "bidding",
    params(
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID"),
        DownloadBidFileQuery
    ),
    responses((status = 200, description = "Customer bid file download"))
)]
pub async fn download_my_bid_file(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ctx: ClientContext,
    ApiPath(import_id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<DownloadBidFileQuery>,
) -> AppResult<Response> {
    let payload = service::download_customer_bid_file(
        &state,
        &ctx,
        &customer,
        import_id,
        customer.user_id,
        query,
    )
    .await?;
    file_download_response(payload)
}

/// Paginated customer bid history (`/api/v1/bids/my-bids`).
#[utoipa::path(
    get,
    path = "/api/v1/bids/my-bids",
    tag = "bidding",
    params(MyBidsQuery),
    responses((status = 200, description = "Customer bid items", body = [MyBidItemResponse]))
)]
pub async fn list_my_bids(
    State(state): State<AppState>,
    RequireCustomer(customer): RequireCustomer,
    ApiQuery(query): ApiQuery<MyBidsQuery>,
) -> AppResult<PaginatedResponse<MyBidItemResponse>> {
    let (items, pagination) = service::list_my_bids(&state, &customer, query).await?;
    Ok(paginated(items, pagination))
}

/// Fetch immutable revision history for a single bid item.
#[utoipa::path(
    get,
    path = "/api/v1/bids/items/{bid_item_id}/revisions",
    tag = "bidding",
    params(("bid_item_id" = Uuid, Path, description = "Bid Item ID")),
    responses((status = 200, description = "Bid item revision history", body = [BidRevisionResponse]))
)]
pub async fn list_bid_item_revisions(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath(bid_item_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<BidRevisionResponse>>> {
    let data = service::list_bid_item_revisions(&state, &auth, bid_item_id).await?;
    Ok(ok(data))
}

/// Admin auction overview: all Verizon sheets, KPIs, and every individual customer submitted file.
#[utoipa::path(
    get,
    path = "/api/v1/admin/auctions/{auction_id}/bid-overview",
    tag = "bidding",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "Admin auction bid overview", body = AdminAuctionBidOverviewResponse))
)]
pub async fn get_admin_auction_bid_overview(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(auction_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AdminAuctionBidOverviewResponse>> {
    let data = service::get_admin_auction_bid_overview(&state, &admin, auction_id).await?;
    Ok(ok(data))
}

/// Admin paginated Aggregated Highest-Bid Excel grid per `Listing Id`.
#[utoipa::path(
    get,
    path = "/api/v1/admin/auctions/{auction_id}/aggregated-bids",
    tag = "bidding",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        AdminAggregatedBidsQuery
    ),
    responses((status = 200, description = "Aggregated highest bids per Listing Id", body = [AdminAggregatedBidResponse]))
)]
pub async fn list_admin_aggregated_bids(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(auction_id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<AdminAggregatedBidsQuery>,
) -> AppResult<PaginatedResponse<AdminAggregatedBidResponse>> {
    let (items, pagination) =
        service::list_admin_aggregated_bids(&state, &admin, auction_id, query).await?;
    Ok(paginated(items, pagination))
}

/// Admin preview of one individual customer's bid sheet for a Verizon file.
#[utoipa::path(
    get,
    path = "/api/v1/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}",
    tag = "bidding",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID"),
        ("customer_id" = Uuid, Path, description = "Customer ID"),
        DownloadBidFileQuery
    ),
    responses((status = 200, description = "Individual customer bid sheet rows", body = [AdminCustomerSheetPreviewRow]))
)]
pub async fn preview_admin_customer_sheet(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath((auction_id, import_id, customer_id)): ApiPath<(Uuid, Uuid, Uuid)>,
    ApiQuery(query): ApiQuery<DownloadBidFileQuery>,
) -> AppResult<ApiResponse<Vec<AdminCustomerSheetPreviewRow>>> {
    let data = service::preview_admin_customer_sheet(
        &state,
        &admin,
        auction_id,
        import_id,
        customer_id,
        query.include_unbid_rows.unwrap_or(false),
    )
    .await?;
    Ok(ok(data))
}

/// Admin direct download of an individual customer's bid file (`<original_stem>_<username>.xlsx|.csv`).
#[utoipa::path(
    get,
    path = "/api/v1/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}/download",
    tag = "bidding",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID"),
        ("customer_id" = Uuid, Path, description = "Customer ID"),
        DownloadBidFileQuery
    ),
    responses((status = 200, description = "Individual customer bid sheet file"))
)]
pub async fn download_admin_customer_sheet(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath((_auction_id, import_id, customer_id)): ApiPath<(Uuid, Uuid, Uuid)>,
    ApiQuery(query): ApiQuery<DownloadBidFileQuery>,
) -> AppResult<Response> {
    let payload = service::download_customer_bid_file(
        &state,
        &ctx,
        &admin,
        import_id,
        customer_id,
        query,
    )
    .await?;
    file_download_response(payload)
}

/// Admin inspection of all competing customer bids on a single `Listing Id`.
#[utoipa::path(
    get,
    path = "/api/v1/admin/bid-items/{auction_item_id}/competing",
    tag = "bidding",
    params(("auction_item_id" = Uuid, Path, description = "Auction Item ID")),
    responses((status = 200, description = "Competing customer bids on listing", body = [CompetingBidResponse]))
)]
pub async fn list_competing_bids(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(auction_item_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<CompetingBidResponse>>> {
    let data = service::list_competing_bids(&state, auction_item_id).await?;
    Ok(ok(data))
}

/// Admin explicit tie-breaker override for a tied `Listing Id`.
#[utoipa::path(
    put,
    path = "/api/v1/admin/bid-items/{auction_item_id}/tie-override",
    tag = "bidding",
    params(("auction_item_id" = Uuid, Path, description = "Auction Item ID")),
    request_body = TieOverrideRequest,
    responses((status = 200, description = "Tie override applied", body = [CompetingBidResponse]))
)]
pub async fn set_tie_override(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(auction_item_id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<TieOverrideRequest>,
) -> AppResult<ApiResponse<Vec<CompetingBidResponse>>> {
    let data = service::set_tie_override(&state, &ctx, &admin, auction_item_id, payload).await?;
    Ok(ok(data))
}

/// Return a listing to automatic winner selection.
#[utoipa::path(
    delete,
    path = "/api/v1/admin/bid-items/{auction_item_id}/tie-override",
    tag = "bidding",
    params(("auction_item_id" = Uuid, Path, description = "Auction Item ID")),
    responses((status = 200, description = "Override removed", body = [CompetingBidResponse]))
)]
pub async fn clear_tie_override(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(auction_item_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<CompetingBidResponse>>> {
    let data = service::clear_tie_override(&state, &ctx, &admin, auction_item_id).await?;
    Ok(ok(data))
}

/// Hand-edit the price sent to Verizon for one listing.
#[utoipa::path(
    put,
    path = "/api/v1/admin/bid-items/{auction_item_id}/submission-price",
    tag = "bidding",
    params(("auction_item_id" = Uuid, Path, description = "Auction Item ID")),
    request_body = SubmissionPriceRequest,
    responses((status = 200, description = "Verizon price saved", body = MessageResponse))
)]
pub async fn set_submission_price(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(auction_item_id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<SubmissionPriceRequest>,
) -> AppResult<ApiResponse<MessageResponse>> {
    service::set_submission_price(&state, &ctx, &admin, auction_item_id, payload).await?;
    Ok(ok(MessageResponse::new("Verizon price saved")))
}

/// Admin fetch of active invisible Global & Per-File unit price deductions for an auction.
#[utoipa::path(
    get,
    path = "/api/v1/admin/auctions/{auction_id}/deductions",
    tag = "bidding",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "Auction invisible unit price deductions", body = AuctionDeductionsResponse))
)]
pub async fn get_auction_deductions(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(auction_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AuctionDeductionsResponse>> {
    let data = service::get_auction_deductions(&state, &admin, auction_id).await?;
    Ok(ok(data))
}

/// Admin update of invisible Global (All Aggregation) and/or Per-File unit price deductions.
#[utoipa::path(
    put,
    path = "/api/v1/admin/auctions/{auction_id}/deductions",
    tag = "bidding",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    request_body = UpdateAuctionDeductionsRequest,
    responses((status = 200, description = "Updated auction invisible deductions", body = AuctionDeductionsResponse))
)]
pub async fn update_auction_deductions(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(auction_id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateAuctionDeductionsRequest>,
) -> AppResult<ApiResponse<AuctionDeductionsResponse>> {
    let data = service::update_auction_deductions(&state, &ctx, &admin, auction_id, payload).await?;
    Ok(ok(data))
}

/// Admin clear of all invisible deductions on an auction back to `$0.00`.
#[utoipa::path(
    delete,
    path = "/api/v1/admin/auctions/{auction_id}/deductions",
    tag = "bidding",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "Cleared auction deductions", body = AuctionDeductionsResponse))
)]
pub async fn clear_auction_deductions(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(auction_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AuctionDeductionsResponse>> {
    let data = service::clear_auction_deductions(&state, &ctx, &admin, auction_id).await?;
    Ok(ok(data))
}
