use axum::extract::State;
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use uuid::Uuid;

use crate::api::extractors::{ApiJson, ApiPath};
use crate::api::middleware::CSRF_TOKEN_HEADER;
use crate::api::response::{created, message, ok, Created, NoContent};
use crate::api::AppState;
use crate::shared::{ApiResponse, AppError, AppResult, MessageResponse};

use super::cookies::{build_clear_session_cookies, build_session_cookies};
use super::dto::{
    ChangePasswordRequest, ForgotPasswordRequest, LoginRequest, RegisterRequest, RegisterResponse,
    ResendVerificationRequest, ResetPasswordRequest, SessionUserResponse, UpdateProfileRequest,
    UserSessionResponse, VerifyEmailRequest, VerifyResetTokenRequest, VerifyResetTokenResponse,
};
use super::extractors::{verify_origin_if_present, ClientContext};
use super::model::AuthenticatedUser;
use super::service;

/// Authenticate an administrator or customer and establish a secure HttpOnly session cookie.
#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Signed in successfully", body = SessionUserResponse),
        (status = 401, description = "Invalid credentials", body = crate::shared::ErrorResponse),
        (status = 403, description = "Account suspended or unverified", body = crate::shared::ErrorResponse),
        (status = 429, description = "Too many login attempts", body = crate::shared::ErrorResponse)
    )
)]
pub async fn login(
    State(state): State<AppState>,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<LoginRequest>,
) -> AppResult<Response> {
    verify_origin_if_present(
        &state,
        &ctx,
        state.settings.env,
        &state.settings.server.cors_allowed_origins,
        "/api/v1/auth/login",
    )
    .await?;

    let result = service::login(&state, &ctx, payload).await?;
    let cookies = build_session_cookies(
        &state.settings.session,
        &result.raw_session_token,
        &result.raw_csrf_token,
    )?;

    let mut response = (StatusCode::OK, Json(ApiResponse::new(result.user))).into_response();
    for cookie in cookies {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }

    let csrf_header_value = HeaderValue::from_str(&result.raw_csrf_token)
        .map_err(|err| AppError::internal(format!("invalid csrf header value: {err}")))?;
    response
        .headers_mut()
        .insert(HeaderName::from_static(CSRF_TOKEN_HEADER), csrf_header_value);

    Ok(response)
}

/// Self-register a new customer account requiring email verification via Resend.
#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    tag = "auth",
    request_body = RegisterRequest,
    responses(
        (status = 201, description = "Customer account registered; verification email dispatched", body = RegisterResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse),
        (status = 429, description = "Too many registration attempts", body = crate::shared::ErrorResponse)
    )
)]
pub async fn register(
    State(state): State<AppState>,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<RegisterRequest>,
) -> AppResult<Created<RegisterResponse>> {
    verify_origin_if_present(
        &state,
        &ctx,
        state.settings.env,
        &state.settings.server.cors_allowed_origins,
        "/api/v1/auth/register",
    )
    .await?;
    let response = service::register_customer(&state, &ctx, payload).await?;
    Ok(created(response))
}

/// Verify a customer's email address with a single-use verification token.
#[utoipa::path(
    post,
    path = "/api/v1/auth/verify-email",
    tag = "auth",
    request_body = VerifyEmailRequest,
    responses(
        (status = 200, description = "Email address verified", body = MessageResponse),
        (status = 400, description = "Invalid or expired token", body = crate::shared::ErrorResponse)
    )
)]
pub async fn verify_email(
    State(state): State<AppState>,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<VerifyEmailRequest>,
) -> AppResult<ApiResponse<MessageResponse>> {
    verify_origin_if_present(
        &state,
        &ctx,
        state.settings.env,
        &state.settings.server.cors_allowed_origins,
        "/api/v1/auth/verify-email",
    )
    .await?;
    let msg = service::verify_email(&state, &ctx, payload).await?;
    Ok(message(msg))
}

/// Resend an email verification link via Resend for a pending unverified customer.
#[utoipa::path(
    post,
    path = "/api/v1/auth/resend-verification",
    tag = "auth",
    request_body = ResendVerificationRequest,
    responses(
        (status = 200, description = "Verification request acknowledged", body = MessageResponse),
        (status = 429, description = "Too many requests", body = crate::shared::ErrorResponse)
    )
)]
pub async fn resend_verification(
    State(state): State<AppState>,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<ResendVerificationRequest>,
) -> AppResult<ApiResponse<MessageResponse>> {
    verify_origin_if_present(
        &state,
        &ctx,
        state.settings.env,
        &state.settings.server.cors_allowed_origins,
        "/api/v1/auth/resend-verification",
    )
    .await?;
    let msg = service::resend_verification(&state, &ctx, payload).await?;
    Ok(message(msg))
}

/// Revoke the current session and clear session and CSRF cookies.
#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "auth",
    responses(
        (status = 204, description = "Signed out successfully"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Missing or invalid CSRF token", body = crate::shared::ErrorResponse)
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    ctx: ClientContext,
    auth: AuthenticatedUser,
) -> AppResult<Response> {
    service::logout(&state, &ctx, &auth).await?;
    let clear_cookies = build_clear_session_cookies(&state.settings.session)?;

    let mut response = NoContent.into_response();
    for cookie in clear_cookies {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }

    Ok(response)
}

/// Return the currently authenticated administrator or customer identity.
#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "auth",
    responses(
        (status = 200, description = "Current authenticated user", body = SessionUserResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse)
    )
)]
pub async fn me(auth: AuthenticatedUser) -> ApiResponse<SessionUserResponse> {
    ok(SessionUserResponse::from(&auth))
}

/// Update the authenticated user's own profile details (`full_name`, `company_name`).
#[utoipa::path(
    patch,
    path = "/api/v1/auth/me",
    tag = "auth",
    request_body = UpdateProfileRequest,
    responses(
        (status = 200, description = "Profile updated", body = SessionUserResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Missing or invalid CSRF token", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn update_me(
    State(state): State<AppState>,
    ctx: ClientContext,
    auth: AuthenticatedUser,
    ApiJson(payload): ApiJson<UpdateProfileRequest>,
) -> AppResult<ApiResponse<SessionUserResponse>> {
    let updated = service::update_own_profile(&state, &ctx, &auth, payload).await?;
    Ok(ok(updated))
}

/// Change the authenticated user's own password and sign out other sessions.
#[utoipa::path(
    post,
    path = "/api/v1/auth/change-password",
    tag = "auth",
    request_body = ChangePasswordRequest,
    responses(
        (status = 200, description = "Password changed", body = MessageResponse),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error or wrong current password", body = crate::shared::ErrorResponse)
    )
)]
pub async fn change_password(
    State(state): State<AppState>,
    ctx: ClientContext,
    auth: AuthenticatedUser,
    ApiJson(payload): ApiJson<ChangePasswordRequest>,
) -> AppResult<ApiResponse<MessageResponse>> {
    let msg = service::change_password(&state, &ctx, &auth, payload).await?;
    Ok(message(msg))
}

/// Request a password reset link dispatched via Resend.
#[utoipa::path(
    post,
    path = "/api/v1/auth/forgot-password",
    tag = "auth",
    request_body = ForgotPasswordRequest,
    responses(
        (status = 200, description = "Password reset request acknowledged", body = MessageResponse),
        (status = 429, description = "Too many requests", body = crate::shared::ErrorResponse)
    )
)]
pub async fn forgot_password(
    State(state): State<AppState>,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<ForgotPasswordRequest>,
) -> AppResult<ApiResponse<MessageResponse>> {
    verify_origin_if_present(
        &state,
        &ctx,
        state.settings.env,
        &state.settings.server.cors_allowed_origins,
        "/api/v1/auth/forgot-password",
    )
    .await?;
    let msg = service::forgot_password(&state, &ctx, payload).await?;
    Ok(message(msg))
}

/// Complete a password reset using a valid single-use reset token.
#[utoipa::path(
    post,
    path = "/api/v1/auth/reset-password",
    tag = "auth",
    request_body = ResetPasswordRequest,
    responses(
        (status = 200, description = "Password reset completed", body = MessageResponse),
        (status = 400, description = "Invalid or expired reset token", body = crate::shared::ErrorResponse),
        (status = 422, description = "Validation error", body = crate::shared::ErrorResponse)
    )
)]
pub async fn reset_password(
    State(state): State<AppState>,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<ResetPasswordRequest>,
) -> AppResult<ApiResponse<MessageResponse>> {
    verify_origin_if_present(
        &state,
        &ctx,
        state.settings.env,
        &state.settings.server.cors_allowed_origins,
        "/api/v1/auth/reset-password",
    )
    .await?;
    let msg = service::reset_password(&state, &ctx, payload).await?;
    Ok(message(msg))
}

/// Pre-validate a password reset token without consuming it.
#[utoipa::path(
    post,
    path = "/api/v1/auth/reset-password/verify-token",
    tag = "auth",
    request_body = VerifyResetTokenRequest,
    responses(
        (status = 200, description = "Reset token is valid", body = VerifyResetTokenResponse),
        (status = 400, description = "Reset token is invalid or expired", body = crate::shared::ErrorResponse)
    )
)]
pub async fn verify_reset_token(
    State(state): State<AppState>,
    ctx: ClientContext,
    ApiJson(payload): ApiJson<VerifyResetTokenRequest>,
) -> AppResult<ApiResponse<VerifyResetTokenResponse>> {
    verify_origin_if_present(
        &state,
        &ctx,
        state.settings.env,
        &state.settings.server.cors_allowed_origins,
        "/api/v1/auth/reset-password/verify-token",
    )
    .await?;
    let result = service::verify_reset_token(&state, &ctx, payload).await?;
    Ok(ok(result))
}

/// List active server-side sessions for the currently authenticated user.
#[utoipa::path(
    get,
    path = "/api/v1/auth/sessions",
    tag = "auth",
    responses(
        (status = 200, description = "Active sessions for current user", body = [UserSessionResponse]),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse)
    )
)]
pub async fn list_sessions(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> AppResult<ApiResponse<Vec<UserSessionResponse>>> {
    let sessions = service::list_own_sessions(&state, &auth).await?;
    Ok(ok(sessions))
}

/// Revoke a single active session owned by the currently authenticated user.
#[utoipa::path(
    delete,
    path = "/api/v1/auth/sessions/{session_id}",
    tag = "auth",
    params(
        ("session_id" = Uuid, Path, description = "Session UUID to revoke")
    ),
    responses(
        (status = 204, description = "Session revoked"),
        (status = 401, description = "Not authenticated", body = crate::shared::ErrorResponse),
        (status = 403, description = "Missing or invalid CSRF token", body = crate::shared::ErrorResponse),
        (status = 404, description = "Active session not found", body = crate::shared::ErrorResponse)
    )
)]
pub async fn revoke_session(
    State(state): State<AppState>,
    ctx: ClientContext,
    auth: AuthenticatedUser,
    ApiPath(session_id): ApiPath<Uuid>,
) -> AppResult<Response> {
    let was_current = service::revoke_own_session(&state, &ctx, &auth, session_id).await?;
    let mut response = NoContent.into_response();
    if was_current {
        let clear_cookies = build_clear_session_cookies(&state.settings.session)?;
        for cookie in clear_cookies {
            response.headers_mut().append(header::SET_COOKIE, cookie);
        }
    }
    Ok(response)
}
