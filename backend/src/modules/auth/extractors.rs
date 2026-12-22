use std::convert::Infallible;
use std::str::FromStr;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, Method};
use serde_json::json;

use crate::api::middleware::{is_allowed_origin, CSRF_TOKEN_HEADER, REQUEST_ID_HEADER};
use crate::api::AppState;
use crate::config::AppEnv;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::shared::{AppError, AppResult};

use super::cookies::extract_cookie;
use super::model::{AuthenticatedUser, UserRole, UserStatus};
use super::password::{constant_time_hash_eq, hash_token};
use super::repository;

/// Request client metadata extracted for session tracking, rate limiting, and audit logs.
#[derive(Debug, Clone)]
pub struct ClientContext {
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub request_id: String,
    pub origin: Option<String>,
}

impl ClientContext {
    pub fn ip_key(&self) -> &str {
        self.ip_address.as_deref().unwrap_or("unknown")
    }
}

fn extract_client_context_from_parts(parts: &Parts) -> ClientContext {
    let ip_address = parts
        .headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| raw.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            parts
                .headers
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .map(|s| s.chars().take(64).collect());

    let user_agent = parts
        .headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(256).collect());

    let request_id = parts
        .headers
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string();

    let origin = parts
        .headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    ClientContext {
        ip_address,
        user_agent,
        request_id,
        origin,
    }
}

impl<S> FromRequestParts<S> for ClientContext
where
    S: Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(extract_client_context_from_parts(parts))
    }
}

/// Defense-in-depth origin check for public state-changing auth routes (login, register, reset).
pub async fn verify_origin_if_present(
    state: &AppState,
    ctx: &ClientContext,
    env: AppEnv,
    allowed_origins: &[String],
    endpoint: &str,
) -> AppResult<()> {
    if let Some(origin) = ctx.origin.as_deref() {
        let allow_local_dev = matches!(env, AppEnv::Development);
        if !is_allowed_origin(origin, allowed_origins, allow_local_dev) {
            let _ = audit_service::record(
                &state.db,
                AuditEvent::new(actions::SECURITY_ACCESS_DENIED, "security")
                    .request_context(
                        ctx.ip_address.clone(),
                        ctx.user_agent.clone(),
                        Some(ctx.request_id.clone()),
                    )
                    .metadata(json!({
                        "reason": "disallowed_origin",
                        "origin": origin,
                        "path": endpoint,
                    })),
            )
            .await;

            return Err(AppError::forbidden(
                "Request origin is not permitted for authentication requests",
            ));
        }
    }
    Ok(())
}

fn is_state_changing_method(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// Extracts a verified active user session from the HttpOnly session cookie.
///
/// Automatically enforces:
/// 1. Active, unexpired, non-revoked session in PostgreSQL.
/// 2. Active user account status (`status == 'active'`).
/// 3. Server-bound CSRF verification (`X-CSRF-Token` SHA-256 match) on all mutating HTTP methods.
impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let raw_token = extract_cookie(&parts.headers, &state.settings.session.cookie_name)
            .ok_or_else(|| AppError::unauthorized("Authentication is required"))?;

        let token_hash = hash_token(&raw_token);
        let session = repository::find_active_session_by_token_hash(&state.db, &token_hash)
            .await?
            .ok_or_else(|| AppError::unauthorized("Your session has expired or is invalid"))?;

        let status = UserStatus::from_str(&session.status).map_err(|err| {
            AppError::internal(format!("unexpected user status in database: {err}"))
        })?;
        if status != UserStatus::Active {
            return Err(AppError::unauthorized(
                "This account is not active. Please contact an administrator.",
            ));
        }

        let role = UserRole::from_str(&session.role_name).map_err(|err| {
            AppError::internal(format!("unexpected role name in database: {err}"))
        })?;

        if is_state_changing_method(&parts.method) {
            let ctx = extract_client_context_from_parts(parts);
            let csrf_header = parts
                .headers
                .get(CSRF_TOKEN_HEADER)
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|v| !v.is_empty());

            let Some(csrf_token) = csrf_header else {
                let _ = audit_service::record(
                    &state.db,
                    AuditEvent::new(actions::SECURITY_CSRF_REJECTED, "security")
                        .actor(Some(session.user_id))
                        .entity_id(Some(session.session_id))
                        .request_context(
                            ctx.ip_address,
                            ctx.user_agent,
                            Some(ctx.request_id),
                        )
                        .metadata(json!({
                            "reason": "missing_header",
                            "method": parts.method.as_str(),
                            "path": parts.uri.path(),
                        })),
                )
                .await;
                return Err(AppError::forbidden(
                    "Missing CSRF token for state-changing request",
                ));
            };

            if !constant_time_hash_eq(csrf_token, &session.csrf_token_hash) {
                let _ = audit_service::record(
                    &state.db,
                    AuditEvent::new(actions::SECURITY_CSRF_REJECTED, "security")
                        .actor(Some(session.user_id))
                        .entity_id(Some(session.session_id))
                        .request_context(
                            ctx.ip_address,
                            ctx.user_agent,
                            Some(ctx.request_id),
                        )
                        .metadata(json!({
                            "reason": "token_mismatch",
                            "method": parts.method.as_str(),
                            "path": parts.uri.path(),
                        })),
                )
                .await;
                return Err(AppError::forbidden("Invalid CSRF token"));
            }
        }

        Ok(AuthenticatedUser {
            session_id: session.session_id,
            user_id: session.user_id,
            username: session.username,
            email: session.email,
            full_name: session.full_name,
            company_name: session.company_name,
            role,
            status,
            email_verified_at: session.email_verified_at,
            must_change_password: session.must_change_password,
            last_login_at: session.last_login_at,
            created_at: session.created_at,
        })
    }
}

/// Extractor enforcing that the authenticated user holds the `admin` role.
#[derive(Debug, Clone)]
pub struct RequireAdmin(pub AuthenticatedUser);

impl FromRequestParts<AppState> for RequireAdmin {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthenticatedUser::from_request_parts(parts, state).await?;
        if let Err(err) = user.require_admin() {
            let ctx = extract_client_context_from_parts(parts);
            let _ = audit_service::record(
                &state.db,
                AuditEvent::new(actions::SECURITY_ACCESS_DENIED, "security")
                    .actor(Some(user.user_id))
                    .entity_id(Some(user.user_id))
                    .request_context(ctx.ip_address, ctx.user_agent, Some(ctx.request_id))
                    .metadata(json!({
                        "reason": "insufficient_role",
                        "required_role": "admin",
                        "actor_role": user.role.as_str(),
                        "method": parts.method.as_str(),
                        "path": parts.uri.path(),
                    })),
            )
            .await;
            return Err(err);
        }
        Ok(Self(user))
    }
}

/// Extractor enforcing that the authenticated user holds the `customer` role.
#[derive(Debug, Clone)]
pub struct RequireCustomer(pub AuthenticatedUser);

impl FromRequestParts<AppState> for RequireCustomer {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthenticatedUser::from_request_parts(parts, state).await?;
        if !user.is_customer() {
            let ctx = extract_client_context_from_parts(parts);
            let _ = audit_service::record(
                &state.db,
                AuditEvent::new(actions::SECURITY_ACCESS_DENIED, "security")
                    .actor(Some(user.user_id))
                    .entity_id(Some(user.user_id))
                    .request_context(ctx.ip_address, ctx.user_agent, Some(ctx.request_id))
                    .metadata(json!({
                        "reason": "insufficient_role",
                        "required_role": "customer",
                        "actor_role": user.role.as_str(),
                        "method": parts.method.as_str(),
                        "path": parts.uri.path(),
                    })),
            )
            .await;
            return Err(AppError::forbidden(
                "Customer account privileges are required for this action",
            ));
        }
        Ok(Self(user))
    }
}
