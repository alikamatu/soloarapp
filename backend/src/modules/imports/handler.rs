use axum::body::Body;
use axum::extract::{Multipart, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath, ApiQuery};
use crate::api::response::{created, ok, paginated, Created, NoContent};
use crate::api::AppState;
use crate::modules::auth::{ClientContext, RequireAdmin};
use crate::shared::{ApiResponse, AppError, AppResult, FieldError, PaginatedResponse};

use super::dto::{
    AddColumnRequest, AddRowRequest, ColumnMappingTemplateResponse, ConfirmImportRequest,
    ConfirmImportResponse, CreateColumnMappingTemplateRequest, DownloadFilePayload,
    ExportImportQuery, ImportGridRowResponse, ImportPreviewItemResponse, ImportResponse,
    ImportRowErrorResponse, ListImportErrorsQuery, ListImportRowsQuery, ListImportsQuery,
    RemoveColumnRequest, RenameColumnRequest, UpdateColumnMappingRequest, UpdateRowRequest,
    UpdateWorksheetRequest,
};
use super::service;

#[derive(Debug, Default, Deserialize)]
pub struct PreviewQuery {
    pub limit: Option<usize>,
}

fn build_download_response(payload: DownloadFilePayload) -> AppResult<Response> {
    let safe_disposition = format!(
        "attachment; filename=\"{}\"",
        payload.filename.replace(['"', '\\', '\r', '\n'], "_")
    );
    let content_type = HeaderValue::from_str(&payload.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition = HeaderValue::from_str(&safe_disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"export.bin\""));

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(payload.bytes))
        .map_err(|err| AppError::internal(format!("failed to build download response: {err}")))
}

/// List paginated Excel/CSV imports (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports",
    tag = "imports",
    responses(
        (status = 200, description = "Paginated imports list"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_imports(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiQuery(query): ApiQuery<ListImportsQuery>,
) -> AppResult<PaginatedResponse<ImportResponse>> {
    let (items, meta) = service::list_imports(&state, query).await?;
    Ok(paginated(items, meta))
}

/// Upload an Excel (`.xlsx`, `.xls`) or CSV (`.csv`) spreadsheet to an auction batch (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/imports",
    tag = "imports",
    responses(
        (status = 201, description = "Spreadsheet uploaded and parsed", body = ImportResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation or parsing error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn upload_import(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    mut multipart: Multipart,
) -> AppResult<Created<ImportResponse>> {
    let mut batch_id_raw: Option<String> = None;
    let mut worksheet_name: Option<String> = None;
    let mut original_filename: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::bad_request(format!("Invalid multipart upload payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        match name.as_str() {
            "auction_batch_id" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| AppError::bad_request(format!("Invalid auction_batch_id: {err}")))?;
                batch_id_raw = Some(text.trim().to_string());
            }
            "worksheet_name" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| AppError::bad_request(format!("Invalid worksheet_name: {err}")))?;
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    worksheet_name = Some(trimmed);
                }
            }
            "file" => {
                original_filename = field.file_name().map(ToOwned::to_owned);
                let data = field
                    .bytes()
                    .await
                    .map_err(|err| AppError::bad_request(format!("Failed to read uploaded file: {err}")))?;
                file_bytes = Some(data.to_vec());
            }
            _ => {}
        }
    }

    let mut errors = Vec::new();
    let auction_batch_id = match batch_id_raw.as_deref() {
        Some(raw) if !raw.is_empty() => match Uuid::parse_str(raw) {
            Ok(id) => Some(id),
            Err(_) => {
                errors.push(FieldError::with_code(
                    "auction_batch_id",
                    "INVALID_UUID",
                    "Select a valid auction batch",
                ));
                None
            }
        },
        _ => {
            errors.push(FieldError::with_code(
                "auction_batch_id",
                "REQUIRED",
                "Select an auction batch for this upload",
            ));
            None
        }
    };

    if file_bytes.is_none() {
        errors.push(FieldError::with_code(
            "file",
            "REQUIRED",
            "Choose an Excel (.xlsx, .xls) or CSV (.csv) file to upload",
        ));
    }

    if !errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please provide both an auction batch and a spreadsheet file",
            errors,
        ));
    }

    let batch_id = auction_batch_id.ok_or_else(|| AppError::bad_request("Missing batch ID"))?;
    let bytes = file_bytes.ok_or_else(|| AppError::bad_request("Missing file payload"))?;
    let filename = original_filename.unwrap_or_else(|| "spreadsheet.xlsx".to_string());

    let import = service::upload_import(
        &state,
        &ctx,
        &admin,
        batch_id,
        filename,
        bytes,
        worksheet_name,
    )
    .await?;

    Ok(created(import))
}

/// Get import metadata, headers, mapping, and validation summary (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports/{id}",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses(
        (status = 200, description = "Import detail", body = ImportResponse),
        (status = 404, description = "Import not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn get_import(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<ImportResponse>> {
    let import = service::get_import(&state, id).await?;
    Ok(ok(import))
}

/// Delete an unconfirmed import job (admin only).
#[utoipa::path(
    delete,
    path = "/api/v1/imports/{id}",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses(
        (status = 204, description = "Import deleted"),
        (status = 422, description = "Published import cannot be deleted", body = crate::shared::ErrorResponse)
    )
)]
pub async fn delete_import(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<NoContent> {
    service::delete_import(&state, &ctx, &admin, id).await?;
    Ok(NoContent)
}

/// List paginated editable spreadsheet rows for an import (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports/{id}/rows",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses((status = 200, description = "Paginated working spreadsheet rows"))
)]
pub async fn list_import_rows(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<ListImportRowsQuery>,
) -> AppResult<PaginatedResponse<ImportGridRowResponse>> {
    let (items, meta) = service::list_import_rows(&state, id, query).await?;
    Ok(paginated(items, meta))
}

/// Add a new row to the working spreadsheet (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/imports/{id}/rows",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    request_body = AddRowRequest,
    responses((status = 201, description = "Row added", body = ImportGridRowResponse))
)]
pub async fn add_row(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<AddRowRequest>,
) -> AppResult<Created<ImportGridRowResponse>> {
    let row = service::add_row(&state, &ctx, &admin, id, payload).await?;
    Ok(created(row))
}

/// Edit cells, soft-delete/restore, or revert a single spreadsheet row (admin only).
#[utoipa::path(
    patch,
    path = "/api/v1/imports/{id}/rows/{row_id}",
    tag = "imports",
    params(
        ("id" = Uuid, Path, description = "Import UUID"),
        ("row_id" = Uuid, Path, description = "Import row UUID")
    ),
    request_body = UpdateRowRequest,
    responses((status = 200, description = "Row updated", body = ImportGridRowResponse))
)]
pub async fn update_row(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath((id, row_id)): ApiPath<(Uuid, Uuid)>,
    ApiJson(payload): ApiJson<UpdateRowRequest>,
) -> AppResult<ApiResponse<ImportGridRowResponse>> {
    let row = service::update_row(&state, &ctx, &admin, id, row_id, payload).await?;
    Ok(ok(row))
}

/// Add a column to the working spreadsheet (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/imports/{id}/columns",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    request_body = AddColumnRequest,
    responses((status = 200, description = "Column added", body = ImportResponse))
)]
pub async fn add_column(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<AddColumnRequest>,
) -> AppResult<ApiResponse<ImportResponse>> {
    let updated = service::add_column(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(updated))
}

/// Rename a column in the working spreadsheet (admin only).
#[utoipa::path(
    patch,
    path = "/api/v1/imports/{id}/columns",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    request_body = RenameColumnRequest,
    responses((status = 200, description = "Column renamed", body = ImportResponse))
)]
pub async fn rename_column(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<RenameColumnRequest>,
) -> AppResult<ApiResponse<ImportResponse>> {
    let updated = service::rename_column(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(updated))
}

/// Remove a column from the working spreadsheet while preserving the immutable original file (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/imports/{id}/columns/remove",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    request_body = RemoveColumnRequest,
    responses((status = 200, description = "Column removed", body = ImportResponse))
)]
pub async fn remove_column(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<RemoveColumnRequest>,
) -> AppResult<ApiResponse<ImportResponse>> {
    let updated = service::delete_column(&state, &ctx, &admin, id, payload.column_name).await?;
    Ok(ok(updated))
}

/// Switch worksheet on a multi-sheet Excel workbook (admin only).
#[utoipa::path(
    patch,
    path = "/api/v1/imports/{id}/worksheet",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    request_body = UpdateWorksheetRequest,
    responses((status = 200, description = "Worksheet switched and re-parsed", body = ImportResponse))
)]
pub async fn switch_worksheet(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateWorksheetRequest>,
) -> AppResult<ApiResponse<ImportResponse>> {
    let updated = service::switch_worksheet(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(updated))
}

/// Update configurable column mapping and immediately re-run validation (admin only).
#[utoipa::path(
    put,
    path = "/api/v1/imports/{id}/mapping",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    request_body = UpdateColumnMappingRequest,
    responses((status = 200, description = "Mapping updated and re-validated", body = ImportResponse))
)]
pub async fn update_mapping(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateColumnMappingRequest>,
) -> AppResult<ApiResponse<ImportResponse>> {
    let updated = service::update_column_mapping(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(updated))
}

/// Re-run normalization, validation, and duplicate detection (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/imports/{id}/validate",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses((status = 200, description = "Import re-validated", body = ImportResponse))
)]
pub async fn revalidate_import(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<ImportResponse>> {
    let updated = service::revalidate_import(&state, &ctx, &admin, id).await?;
    Ok(ok(updated))
}

/// Reset working spreadsheet headers, rows, and edits back to exact original uploaded content (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/imports/{id}/reset",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses((status = 200, description = "Working sheet reset to original", body = ImportResponse))
)]
pub async fn reset_import(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<ImportResponse>> {
    let updated = service::reset_to_original(&state, &ctx, &admin, id).await?;
    Ok(ok(updated))
}

/// Preview normalized items produced by current working spreadsheet & column mapping (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports/{id}/preview",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses((status = 200, description = "Normalized item preview", body = [ImportPreviewItemResponse]))
)]
pub async fn preview_items(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<PreviewQuery>,
) -> AppResult<ApiResponse<Vec<ImportPreviewItemResponse>>> {
    let items = service::preview_normalized_items(&state, id, query.limit.unwrap_or(15)).await?;
    Ok(ok(items))
}

/// Paginated row-level validation errors for an import (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports/{id}/errors",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses((status = 200, description = "Paginated row-level errors"))
)]
pub async fn list_errors(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<ListImportErrorsQuery>,
) -> AppResult<PaginatedResponse<ImportRowErrorResponse>> {
    let (items, meta) = service::list_import_errors(&state, id, query).await?;
    Ok(paginated(items, meta))
}

/// Download row-level validation errors as CSV (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports/{id}/errors/export",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses((status = 200, description = "CSV error report download"))
)]
pub async fn export_errors_csv(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Response> {
    let payload = service::download_errors_csv(&state, &ctx, &admin, id).await?;
    build_download_response(payload)
}

/// Download exact unmodified original uploaded spreadsheet file (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports/{id}/original",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses((status = 200, description = "Original uploaded file download"))
)]
pub async fn download_original(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Response> {
    let payload = service::download_original_file(&state, &ctx, &admin, id).await?;
    build_download_response(payload)
}

/// Convert and download the working or original spreadsheet as `.xlsx` or `.csv` (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports/{id}/export",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    responses((status = 200, description = "Converted .xlsx or .csv download"))
)]
pub async fn export_converted(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<ExportImportQuery>,
) -> AppResult<Response> {
    let payload = service::export_converted_spreadsheet(&state, &ctx, &admin, id, query).await?;
    build_download_response(payload)
}

/// Confirm and persist validated rows into `auction_items` and `item_attributes` (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/imports/{id}/confirm",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Import UUID")),
    request_body = ConfirmImportRequest,
    responses(
        (status = 200, description = "Import confirmed and persisted", body = ConfirmImportResponse),
        (status = 422, description = "Import has unresolved validation errors", body = crate::shared::ErrorResponse)
    )
)]
pub async fn confirm_import(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<ConfirmImportRequest>,
) -> AppResult<ApiResponse<ConfirmImportResponse>> {
    let outcome = service::confirm_import(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(outcome))
}

/// List saved column mapping templates (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/imports/mappings",
    tag = "imports",
    responses((status = 200, description = "Saved mapping templates", body = [ColumnMappingTemplateResponse]))
)]
pub async fn list_mapping_templates(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
) -> AppResult<ApiResponse<Vec<ColumnMappingTemplateResponse>>> {
    let templates = service::list_mapping_templates(&state).await?;
    Ok(ok(templates))
}

/// Create a reusable column mapping template (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/imports/mappings",
    tag = "imports",
    request_body = CreateColumnMappingTemplateRequest,
    responses((status = 201, description = "Template created", body = ColumnMappingTemplateResponse))
)]
pub async fn create_mapping_template(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiJson(payload): ApiJson<CreateColumnMappingTemplateRequest>,
) -> AppResult<Created<ColumnMappingTemplateResponse>> {
    let tpl = service::create_mapping_template(&state, &ctx, &admin, payload).await?;
    Ok(created(tpl))
}

/// Delete a saved column mapping template (admin only).
#[utoipa::path(
    delete,
    path = "/api/v1/imports/mappings/{mapping_id}",
    tag = "imports",
    params(("mapping_id" = Uuid, Path, description = "Mapping template UUID")),
    responses((status = 204, description = "Template deleted"))
)]
pub async fn delete_mapping_template(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(mapping_id): ApiPath<Uuid>,
) -> AppResult<NoContent> {
    service::delete_mapping_template(&state, &ctx, &admin, mapping_id).await?;
    Ok(NoContent)
}
