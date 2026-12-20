use axum::extract::State;
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath, ApiQuery};
use crate::api::response::{created, ok, paginated, Created, NoContent};
use crate::api::AppState;
use crate::modules::auth::dto::UserSessionResponse;
use crate::modules::auth::{AuthenticatedUser, ClientContext, RequireAdmin};
use crate::shared::{ApiResponse, AppResult, PaginatedResponse};

use super::dto::{
    AdminActionEmailResponse, AdminSendPasswordResetRequest, BulkStatusUpdateRequest,
    BulkStatusUpdateResponse, CreateUserRequest, ListUsersQuery, RevokeSessionsResponse,
    UpdateUserRequest, UpdateUserStatusRequest, UserActivityQuery, UserActivityResponse,
    UserResponse, UserStatsResponse,
};
use super::service;

/// List paginated user accounts with optional role, status, search, and sort filters (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/users",
    tag = "users",
    responses(
        (status = 200, description = "Paginated user list"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_users(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiQuery(query): ApiQuery<ListUsersQuery>,
) -> AppResult<PaginatedResponse<UserResponse>> {
    let (items, meta) = service::list_users(&state, query).await?;
    Ok(paginated(items, meta))
}

/// Fetch aggregate account status and role totals for administrator summary cards.
#[utoipa::path(
    get,
    path = "/api/v1/users/stats",
    tag = "users",
    responses(
        (status = 200, description = "Account summary statistics", body = UserStatsResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse)
    )
)]
pub async fn user_stats(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
) -> AppResult<ApiResponse<UserStatsResponse>> {
    let stats = service::get_stats(&state).await?;
    Ok(ok(stats))
}

/// Create a customer (default) or administrator account (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/users",
    tag = "users",
    request_body = CreateUserRequest,
    responses(
        (status = 201, description = "User created", body = UserResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn create_user(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiJson(payload): ApiJson<CreateUserRequest>,
) -> AppResult<Created<UserResponse>> {
    let user = service::create_user(&state, &ctx, &admin, payload).await?;
    Ok(created(user))
}

/// Atomically update account status across up to 50 selected accounts (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/users/bulk-status",
    tag = "users",
    request_body = BulkStatusUpdateRequest,
    responses(
        (status = 200, description = "Bulk status updated", body = BulkStatusUpdateResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation or last-admin protection error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn bulk_update_status(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiJson(payload): ApiJson<BulkStatusUpdateRequest>,
) -> AppResult<ApiResponse<BulkStatusUpdateResponse>> {
    let result = service::bulk_update_status(&state, &ctx, &admin, payload).await?;
    Ok(ok(result))
}

/// Retrieve account details for an administrator or for the authenticated user's own ID.
#[utoipa::path(
    get,
    path = "/api/v1/users/{id}",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID")
    ),
    responses(
        (status = 200, description = "User details", body = UserResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::shared::ErrorResponse),
        (status = 404, description = "User not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn get_user(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<UserResponse>> {
    let user = service::get_user(&state, &auth, id).await?;
    Ok(ok(user))
}

/// Update user account details, role, password, or forced password rotation flag (admin only).
#[utoipa::path(
    patch,
    path = "/api/v1/users/{id}",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID")
    ),
    request_body = UpdateUserRequest,
    responses(
        (status = 200, description = "User updated", body = UserResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "User not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn update_user(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateUserRequest>,
) -> AppResult<ApiResponse<UserResponse>> {
    let user = service::update_user(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(user))
}

/// Activate, suspend, or mark pending a user account with optional reason and Resend notification (admin only).
#[utoipa::path(
    patch,
    path = "/api/v1/users/{id}/status",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID")
    ),
    request_body = UpdateUserStatusRequest,
    responses(
        (status = 200, description = "User status updated", body = UserResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "User not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Self-suspension or last-admin protection triggered", body = crate::shared::ErrorResponse)
    )
)]
pub async fn update_user_status(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<UpdateUserStatusRequest>,
) -> AppResult<ApiResponse<UserResponse>> {
    let user = service::update_user_status(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(user))
}

/// List all active server-side sessions for a target user account (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/users/{id}/sessions",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID")
    ),
    responses(
        (status = 200, description = "Active sessions for user", body = [UserSessionResponse]),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse),
        (status = 404, description = "User not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_user_sessions(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<Vec<UserSessionResponse>>> {
    let sessions = service::list_user_sessions(&state, &admin, id).await?;
    Ok(ok(sessions))
}

/// Revoke a single active session for a target user account (admin only).
#[utoipa::path(
    delete,
    path = "/api/v1/users/{id}/sessions/{session_id}",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID"),
        ("session_id" = Uuid, Path, description = "Session UUID")
    ),
    responses(
        (status = 204, description = "Session revoked"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "User or active session not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn revoke_single_user_session(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath((id, session_id)): ApiPath<(Uuid, Uuid)>,
) -> AppResult<NoContent> {
    service::revoke_single_user_session(&state, &ctx, &admin, id, session_id).await?;
    Ok(NoContent)
}

/// Force-revoke all active server-side sessions for a target user account (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/users/{id}/revoke-sessions",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID")
    ),
    responses(
        (status = 200, description = "Active sessions revoked", body = RevokeSessionsResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "User not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn revoke_user_sessions(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<RevokeSessionsResponse>> {
    let result = service::revoke_user_sessions(&state, &ctx, &admin, id).await?;
    Ok(ok(result))
}

/// Send an administrator-initiated password reset link via Resend (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/users/{id}/send-password-reset",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID")
    ),
    request_body = AdminSendPasswordResetRequest,
    responses(
        (status = 200, description = "Password reset dispatched", body = AdminActionEmailResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "User not found", body = crate::shared::ErrorResponse),
        (status = 422, description = "Account suspended", body = crate::shared::ErrorResponse)
    )
)]
pub async fn send_password_reset_email(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(payload): ApiJson<AdminSendPasswordResetRequest>,
) -> AppResult<ApiResponse<AdminActionEmailResponse>> {
    let result = service::send_password_reset_email(&state, &ctx, &admin, id, payload).await?;
    Ok(ok(result))
}

/// Resend an email verification link via Resend for a pending/unverified account (admin only).
#[utoipa::path(
    post,
    path = "/api/v1/users/{id}/resend-verification",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID")
    ),
    responses(
        (status = 200, description = "Verification email dispatched", body = AdminActionEmailResponse),
        (status = 400, description = "Email is already verified", body = crate::shared::ErrorResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges or CSRF token required", body = crate::shared::ErrorResponse),
        (status = 404, description = "User not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn resend_verification_email(
    State(state): State<AppState>,
    ctx: ClientContext,
    RequireAdmin(admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<ApiResponse<AdminActionEmailResponse>> {
    let result = service::resend_verification_email(&state, &ctx, &admin, id).await?;
    Ok(ok(result))
}

/// Inspect recent immutable audit log activity for a user account (admin only).
#[utoipa::path(
    get,
    path = "/api/v1/users/{id}/activity",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User UUID")
    ),
    responses(
        (status = 200, description = "Recent account audit trail", body = [UserActivityResponse]),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Administrator privileges required", body = crate::shared::ErrorResponse),
        (status = 404, description = "User not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_user_activity(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<UserActivityQuery>,
) -> AppResult<ApiResponse<Vec<UserActivityResponse>>> {
    let items = service::list_user_activity(&state, id, query.limit).await?;
    Ok(ok(items))
}
