use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath, ApiQuery};
use crate::api::response::{created, ok, paginated, Created};
use crate::api::AppState;
use crate::modules::auth::{ClientContext, RequireAdmin};
use crate::modules::imports::dto::DownloadFilePayload;
use crate::shared::{ApiResponse, AppError, AppResult, PaginatedResponse};

use super::dto::{
    AvailableExportColumnsResponse, CreateExportRequest, DownloadSnapshotQuery,
    ExportColumnsQuery, ExportResponse, ExportSettingsResponse, HighestBidSnapshotResponse,
    ListExportsQuery, ListSnapshotsQuery, UpdateExportSettingsRequest,
};
use super::service;

fn download_response(payload: DownloadFilePayload) -> AppResult<Response> {
    let safe_disposition = format!(
        "attachment; filename=\"{}\"",
        payload.filename.replace(['"', '\\', '\r', '\n'], "_")
    );
    let content_type = HeaderValue::from_str(&payload.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition = HeaderValue::from_str(&safe_disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"export.xlsx\""));

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "private, no-store")
        .body(Body::from(payload.bytes))
        .map_err(|err| AppError::internal(format!("failed to build download response: {err}")))
}

/// Fetch admin's saved default download/export settings.
#[utoipa::path(
    get,
    path = "/api/v1/exports/settings",
    tag = "exports",
    responses((status = 200, description = "Admin default export settings", body = ExportSettingsResponse))
)]
pub async fn get_export_settings(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
) -> AppResult<ApiResponse<ExportSettingsResponse>> {
    let data = service::get_export_settings(&state, &admin).await?;
    Ok(ok(data))
}

/// Update admin's saved default download/export settings.
#[utoipa::path(
    put,
    path = "/api/v1/exports/settings",
    tag = "exports",
    request_body = UpdateExportSettingsRequest,
    responses((status = 200, description = "Updated export settings", body = ExportSettingsResponse))
)]
pub async fn update_export_settings(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<UpdateExportSettingsRequest>,
) -> AppResult<ApiResponse<ExportSettingsResponse>> {
    let data = service::update_export_settings(&state, &ctx, &admin, payload).await?;
    Ok(ok(data))
}

/// Discover available columns and preset exclusions for an auction/sheet export.
#[utoipa::path(
    get,
    path = "/api/v1/exports/columns",
    tag = "exports",
    params(ExportColumnsQuery),
    responses((status = 200, description = "Available export columns", body = AvailableExportColumnsResponse))
)]
pub async fn list_available_columns(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiQuery(query): ApiQuery<ExportColumnsQuery>,
) -> AppResult<ApiResponse<AvailableExportColumnsResponse>> {
    let data = service::list_available_export_columns(&state, &admin, query).await?;
    Ok(ok(data))
}

/// Create a custom `.xlsx` or `.csv` export (and permanently save highest-bid winner snapshots).
#[utoipa::path(
    post,
    path = "/api/v1/exports",
    tag = "exports",
    request_body = CreateExportRequest,
    responses((status = 201, description = "Export generated", body = ExportResponse))
)]
pub async fn create_export(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<CreateExportRequest>,
) -> AppResult<Created<ExportResponse>> {
    let data = service::create_export(&state, &ctx, &admin, payload).await?;
    Ok(created(data))
}

/// List export history.
#[utoipa::path(
    get,
    path = "/api/v1/exports",
    tag = "exports",
    params(ListExportsQuery),
    responses((status = 200, description = "Export history", body = [ExportResponse]))
)]
pub async fn list_exports(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiQuery(query): ApiQuery<ListExportsQuery>,
) -> AppResult<PaginatedResponse<ExportResponse>> {
    let (items, pagination) = service::list_exports(&state, query).await?;
    Ok(paginated(items, pagination))
}

/// Fetch one export record.
#[utoipa::path(
    get,
    path = "/api/v1/exports/{id}",
    tag = "exports",
    params(("id" = Uuid, Path, description = "Export ID")),
    responses((status = 200, description = "Export details", body = ExportResponse))
)]
pub async fn get_export(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<ExportResponse>> {
    let data = service::get_export(&state, id).await?;
    Ok(ok(data))
}

/// Download a generated `.xlsx` or `.csv` export file.
#[utoipa::path(
    get,
    path = "/api/v1/exports/{id}/download",
    tag = "exports",
    params(("id" = Uuid, Path, description = "Export ID")),
    responses((status = 200, description = "Export file download"))
)]
pub async fn download_export(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Response> {
    let payload = service::download_export(&state, &ctx, &admin, id).await?;
    download_response(payload)
}

/// View the immutable highest-bid winner snapshot tied to an export.
#[utoipa::path(
    get,
    path = "/api/v1/exports/{id}/snapshots",
    tag = "exports",
    params(("id" = Uuid, Path, description = "Export ID"), ListSnapshotsQuery),
    responses((status = 200, description = "Highest-bid winner snapshots", body = [HighestBidSnapshotResponse]))
)]
pub async fn list_export_snapshots(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<ListSnapshotsQuery>,
) -> AppResult<PaginatedResponse<HighestBidSnapshotResponse>> {
    let (items, pagination) = service::list_export_snapshots(&state, id, query).await?;
    Ok(paginated(items, pagination))
}

/// Download the full internal highest-bid winner attribution snapshot (`Listing Id -> Winning Username`).
#[utoipa::path(
    get,
    path = "/api/v1/exports/{id}/snapshots/download",
    tag = "exports",
    params(("id" = Uuid, Path, description = "Export ID"), DownloadSnapshotQuery),
    responses((status = 200, description = "Winner snapshot file download"))
)]
pub async fn download_export_snapshots(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ctx: ClientContext,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<DownloadSnapshotQuery>,
) -> AppResult<Response> {
    let payload = service::download_export_snapshots(&state, &ctx, &admin, id, query).await?;
    download_response(payload)
}
