use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use uuid::Uuid;

use crate::api::extractors::{ApiPath, ApiQuery};
use crate::api::response::{ok, paginated};
use crate::api::AppState;
use crate::modules::auth::{ClientContext, RequireAdmin};
use crate::modules::imports::dto::DownloadFilePayload;
use crate::shared::{ApiResponse, AppError, AppResult, PaginatedResponse};

use super::dto::{
    AuditLogDetailResponse, AuditLogResponse, AuditSummaryResponse, ExportAuditLogsQuery,
    ListAuditLogsQuery,
};
use super::service;

fn build_download_response(payload: DownloadFilePayload) -> AppResult<Response> {
    let safe_disposition = format!(
        "attachment; filename=\"{}\"",
        payload.filename.replace(['"', '\\', '\r', '\n'], "_")
    );
    let content_type = HeaderValue::from_str(&payload.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition = HeaderValue::from_str(&safe_disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"audit_logs.xlsx\""));

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "private, no-store")
        .body(Body::from(payload.bytes))
        .map_err(|err| AppError::internal(format!("failed to build download response: {err}")))
}

/// Paginated, searchable immutable audit log stream (administrator only).
#[utoipa::path(
    get,
    path = "/api/v1/audit-logs",
    tag = "audit",
    params(ListAuditLogsQuery),
    responses(
        (status = 200, description = "Paginated immutable audit logs", body = [AuditLogResponse]),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_audit_logs(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiQuery(query): ApiQuery<ListAuditLogsQuery>,
) -> AppResult<PaginatedResponse<AuditLogResponse>> {
    let (items, meta) = service::list_audit_logs(&state, query).await?;
    Ok(paginated(items, meta))
}

/// Live audit KPI statistics, category breakdown, and filter facets (administrator only).
#[utoipa::path(
    get,
    path = "/api/v1/audit-logs/summary",
    tag = "audit",
    responses(
        (status = 200, description = "Audit logs KPI summary and facets", body = AuditSummaryResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse)
    )
)]
pub async fn get_audit_summary(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
) -> AppResult<ApiResponse<AuditSummaryResponse>> {
    let summary = service::get_audit_summary(&state).await?;
    Ok(ok(summary))
}

/// Export filtered immutable audit logs as CSV or Excel (`.xlsx`) and self-audit the export.
#[utoipa::path(
    get,
    path = "/api/v1/audit-logs/export",
    tag = "audit",
    params(ExportAuditLogsQuery),
    responses(
        (status = 200, description = "Audit logs export file (.csv or .xlsx)"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse)
    )
)]
pub async fn export_audit_logs(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiQuery(query): ApiQuery<ExportAuditLogsQuery>,
) -> AppResult<Response> {
    let payload = service::export_audit_logs(&state, &ctx, &admin, query).await?;
    build_download_response(payload)
}

/// Fetch one immutable audit record alongside correlated request events and entity timeline.
#[utoipa::path(
    get,
    path = "/api/v1/audit-logs/{id}",
    tag = "audit",
    params(("id" = Uuid, Path, description = "Audit Log Record UUID")),
    responses(
        (status = 200, description = "Forensic audit log detail", body = AuditLogDetailResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse),
        (status = 404, description = "Audit log record not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn get_audit_log_detail(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AuditLogDetailResponse>> {
    let detail = service::get_audit_log_detail(&state, id).await?;
    Ok(ok(detail))
}
