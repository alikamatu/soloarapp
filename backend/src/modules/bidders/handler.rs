use std::collections::HashMap;

use axum::extract::{Multipart, State};
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath};
use crate::api::response::ok;
use crate::api::AppState;
use crate::modules::auth::{ClientContext, RequireAdmin};
use crate::shared::{ApiResponse, AppError, AppResult, FieldError};

use super::dto::{
    BidderResponse, CreateBidderRequest, EditBidderBidsRequest, EditBidderBidsResponse,
    OfflineBidPreview, OfflineBidUploadResponse, SaleDetailsResponse, UpdateBidderRequest,
    UpdateSaleDetailsRequest,
};
use super::service::{self, OfflineBidder, OfflineUpload};

struct UploadForm {
    fields: HashMap<String, String>,
    filename: String,
    bytes: Vec<u8>,
}

impl UploadForm {
    async fn read(mut multipart: Multipart) -> AppResult<Self> {
        let bad = |detail: String| {
            AppError::validation_fields(
                format!("The upload could not be read: {detail}"),
                vec![FieldError::with_code(
                    "file",
                    "INVALID_MULTIPART",
                    "Upload a valid .xlsx, .xls, or .csv file",
                )],
            )
        };
        let mut fields = HashMap::new();
        let mut file = None;
        while let Some(field) = multipart.next_field().await.map_err(|e| bad(e.to_string()))? {
            let name = field.name().unwrap_or_default().to_string();
            if name == "file" {
                let filename = field.file_name().unwrap_or("bids.xlsx").to_string();
                let bytes = field.bytes().await.map_err(|e| bad(e.to_string()))?;
                file = Some((filename, bytes.to_vec()));
            } else {
                let value = field.text().await.map_err(|e| bad(e.to_string()))?;
                if !value.trim().is_empty() {
                    fields.insert(name, value.trim().to_string());
                }
            }
        }
        let (filename, bytes) = file.ok_or_else(|| bad("no file was attached".to_string()))?;
        Ok(Self {
            fields,
            filename,
            bytes,
        })
    }

    fn uuid(&self, name: &str) -> AppResult<Option<Uuid>> {
        self.fields
            .get(name)
            .map(|raw| {
                Uuid::parse_str(raw).map_err(|_| {
                    AppError::validation_fields(
                        format!("Invalid {name}"),
                        vec![FieldError::with_code(name, "INVALID_UUID", "Choose a valid option")],
                    )
                })
            })
            .transpose()
    }
}

/// List every customer with the names used on files and invoices.
#[utoipa::path(
    get,
    path = "/api/v1/admin/bidders",
    tag = "bidders",
    responses((status = 200, description = "Bidders", body = [BidderResponse]))
)]
pub async fn list_bidders(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
) -> AppResult<ApiResponse<Vec<BidderResponse>>> {
    Ok(ok(service::list_bidders(&state).await?))
}

/// Add a bidder who only works by spreadsheet.
#[utoipa::path(
    post,
    path = "/api/v1/admin/bidders",
    tag = "bidders",
    request_body = CreateBidderRequest,
    responses((status = 200, description = "Offline bidder created", body = BidderResponse))
)]
pub async fn create_bidder(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<CreateBidderRequest>,
) -> AppResult<ApiResponse<BidderResponse>> {
    Ok(ok(
        service::create_offline_bidder(&state, &ctx, &admin, payload).await?,
    ))
}

/// Rename a bidder on files and invoices, or give an offline bidder a platform login.
#[utoipa::path(
    put,
    path = "/api/v1/admin/bidders/{customer_id}",
    tag = "bidders",
    params(("customer_id" = Uuid, Path, description = "Customer ID")),
    request_body = UpdateBidderRequest,
    responses((status = 200, description = "Bidder updated", body = BidderResponse))
)]
pub async fn update_bidder(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(customer_id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateBidderRequest>,
) -> AppResult<ApiResponse<BidderResponse>> {
    Ok(ok(
        service::update_bidder(&state, &ctx, &admin, customer_id, payload).await?,
    ))
}

/// Read a returned bid sheet and report the sale, bidder, and prices found. Saves nothing.
#[utoipa::path(
    post,
    path = "/api/v1/admin/auctions/{auction_id}/offline-bids/preview",
    tag = "bidders",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "What the sheet contains", body = OfflineBidPreview))
)]
pub async fn preview_offline_bids(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(auction_id): ApiPath<Uuid>,
    multipart: Multipart,
) -> AppResult<ApiResponse<OfflineBidPreview>> {
    let form = UploadForm::read(multipart).await?;
    let forced_import = form.uuid("import_id")?;
    Ok(ok(
        service::preview_offline_bids(
            &state,
            &admin,
            auction_id,
            form.filename,
            form.bytes,
            forced_import,
        )
        .await?,
    ))
}

/// Save a returned bid sheet for an existing (`customer_id`), new (`new_bidder_name`), or filename-inferred bidder.
#[utoipa::path(
    post,
    path = "/api/v1/admin/auctions/{auction_id}/offline-bids",
    tag = "bidders",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "Bids saved", body = OfflineBidUploadResponse))
)]
pub async fn upload_offline_bids(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(auction_id): ApiPath<Uuid>,
    multipart: Multipart,
) -> AppResult<ApiResponse<OfflineBidUploadResponse>> {
    let form = UploadForm::read(multipart).await?;
    let bidder = match (form.uuid("customer_id")?, form.fields.get("new_bidder_name")) {
        (Some(id), _) => OfflineBidder::Existing(id),
        (None, Some(name)) => OfflineBidder::New {
            short_name: name.clone(),
            bill_to_name: form.fields.get("bill_to_name").cloned(),
        },
        (None, None) => OfflineBidder::FromFilename,
    };
    let import_id = form.uuid("import_id")?;
    Ok(ok(
        service::upload_offline_bids(
            &state,
            &ctx,
            &admin,
            auction_id,
            OfflineUpload {
                filename: form.filename,
                bytes: form.bytes,
                import_id,
                bidder,
            },
        )
        .await?,
    ))
}

/// Change, add, or remove individual bids on behalf of a bidder.
#[utoipa::path(
    put,
    path = "/api/v1/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}/bids",
    tag = "bidders",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID"),
        ("customer_id" = Uuid, Path, description = "Customer ID")
    ),
    request_body = EditBidderBidsRequest,
    responses((status = 200, description = "Bids saved", body = EditBidderBidsResponse))
)]
pub async fn edit_bidder_bids(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath((auction_id, import_id, customer_id)): ApiPath<(Uuid, Uuid, Uuid)>,
    ApiJson(payload): ApiJson<EditBidderBidsRequest>,
) -> AppResult<ApiResponse<EditBidderBidsResponse>> {
    Ok(ok(
        service::edit_bidder_bids(
            &state, &ctx, &admin, auction_id, import_id, customer_id, payload,
        )
        .await?,
    ))
}

/// Withdraw all of a bidder's bids on one sale.
#[utoipa::path(
    delete,
    path = "/api/v1/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}/bids",
    tag = "bidders",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID"),
        ("customer_id" = Uuid, Path, description = "Customer ID")
    ),
    responses((status = 200, description = "Bids withdrawn", body = EditBidderBidsResponse))
)]
pub async fn remove_bidder_sheet(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath((auction_id, import_id, customer_id)): ApiPath<(Uuid, Uuid, Uuid)>,
) -> AppResult<ApiResponse<EditBidderBidsResponse>> {
    Ok(ok(
        service::remove_bidder_sheet(&state, &ctx, &admin, auction_id, import_id, customer_id)
            .await?,
    ))
}

/// Sale code, lot number, and award date for every sheet in an auction.
#[utoipa::path(
    get,
    path = "/api/v1/admin/auctions/{auction_id}/sales",
    tag = "bidders",
    params(("auction_id" = Uuid, Path, description = "Auction ID")),
    responses((status = 200, description = "Sales", body = [SaleDetailsResponse]))
)]
pub async fn list_sales(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(auction_id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<SaleDetailsResponse>>> {
    Ok(ok(service::list_sales(&state, &admin, auction_id).await?))
}

/// Edit a sale's code, lot number, or award date.
#[utoipa::path(
    put,
    path = "/api/v1/admin/auctions/{auction_id}/sales/{import_id}",
    tag = "bidders",
    params(
        ("auction_id" = Uuid, Path, description = "Auction ID"),
        ("import_id" = Uuid, Path, description = "Bid sheet Import ID")
    ),
    request_body = UpdateSaleDetailsRequest,
    responses((status = 200, description = "Sales", body = [SaleDetailsResponse]))
)]
pub async fn update_sale(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath((auction_id, import_id)): ApiPath<(Uuid, Uuid)>,
    ApiJson(payload): ApiJson<UpdateSaleDetailsRequest>,
) -> AppResult<ApiResponse<Vec<SaleDetailsResponse>>> {
    Ok(ok(
        service::update_sale(&state, &ctx, &admin, auction_id, import_id, payload).await?,
    ))
}
