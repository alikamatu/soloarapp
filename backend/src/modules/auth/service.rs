use std::str::FromStr;

use chrono::{Duration, Utc};
use serde_json::json;

use crate::api::AppState;
use crate::config::database;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::shared::{AppError, AppResult, FieldError};

use super::dto::{
    ChangePasswordRequest, ForgotPasswordRequest, LoginRequest, RegisterRequest, RegisterResponse,
    ResendVerificationRequest, ResetPasswordRequest, SessionUserResponse, UpdateProfileRequest,
    UserSessionResponse, VerifyEmailRequest, VerifyResetTokenRequest, VerifyResetTokenResponse,
};
use super::extractors::ClientContext;
use super::model::{AuthUserRow, AuthenticatedUser, UserRole, UserStatus};
use super::password::{
    generate_opaque_token, hash_password, hash_token, validate_password_strength,
    verify_dummy_password, verify_password,
};
use super::repository;

/// Sanitize single-line text input by stripping ASCII control characters and trimming whitespace.
pub(crate) fn sanitize_text(input: &str, max_len: usize) -> String {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    cleaned.chars().take(max_len).collect()
}

/// Normalize and validate an email address.
pub(crate) fn normalize_and_validate_email(
    field: &str,
    raw: &str,
) -> Result<String, FieldError> {
    let normalized: String = raw
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();

    if normalized.is_empty() {
        return Err(FieldError::with_code(
            field,
            "REQUIRED",
            "Email address is required",
        ));
    }
    if normalized.len() > 254 {
        return Err(FieldError::with_code(
            field,
            "TOO_LONG",
            "Email address is too long",
        ));
    }

    let parts: Vec<&str> = normalized.split('@').collect();
    if parts.len() != 2
        || parts[0].is_empty()
        || parts[0].len() > 64
        || parts[1].is_empty()
        || !parts[1].contains('.')
        || parts[1].starts_with('.')
        || parts[1].ends_with('.')
        || parts[1].contains("..")
    {
        return Err(FieldError::with_code(
            field,
            "INVALID_EMAIL",
            "Enter a valid email address",
        ));
    }

    Ok(normalized)
}

/// Normalize and validate a username (3-32 chars, alphanumeric + `.`, `_`, `-`, starting alphanumeric).
pub(crate) fn normalize_and_validate_username(
    field: &str,
    raw: &str,
) -> Result<String, FieldError> {
    let normalized: String = raw
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();

    let len = normalized.len();
    if len < 3 {
        return Err(FieldError::with_code(
            field,
            "USERNAME_TOO_SHORT",
            "Username must be at least 3 characters",
        ));
    }
    if len > 32 {
        return Err(FieldError::with_code(
            field,
            "USERNAME_TOO_LONG",
            "Username must be at most 32 characters",
        ));
    }

    let mut chars = normalized.chars();
    let starts_alnum = chars.next().is_some_and(|c| c.is_ascii_alphanumeric());
    let valid_chars = normalized
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));

    if !starts_alnum || !valid_chars {
        return Err(FieldError::with_code(
            field,
            "INVALID_USERNAME",
            "Username must start with a letter or number and contain only letters, numbers, '.', '_' or '-'",
        ));
    }

    Ok(normalized)
}

fn row_to_session_user(row: AuthUserRow) -> AppResult<SessionUserResponse> {
    let role = UserRole::from_str(&row.role_name)
        .map_err(|err| AppError::internal(format!("invalid role in database: {err}")))?;
    let status = UserStatus::from_str(&row.status)
        .map_err(|err| AppError::internal(format!("invalid status in database: {err}")))?;

    Ok(SessionUserResponse {
        id: row.id,
        username: row.username,
        email: row.email,
        full_name: row.full_name,
        company_name: row.company_name,
        role,
        status,
        email_verified: row.email_verified_at.is_some(),
        must_change_password: row.must_change_password,
        last_login_at: row.last_login_at,
        created_at: row.created_at,
    })
}

fn mask_identifier_hint(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some((local, domain)) = trimmed.split_once('@') {
        let prefix: String = local.chars().take(2).collect();
        format!("{prefix}***@{domain}")
    } else {
        let prefix: String = trimmed.chars().take(2).collect();
        format!("{prefix}***")
    }
}

async fn record_rate_limit_audit(
    state: &AppState,
    ctx: &ClientContext,
    endpoint: &str,
    bucket: &str,
    identifier_hint: Option<&str>,
) {
    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::SECURITY_RATE_LIMITED, "security")
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "endpoint": endpoint,
                "bucket": bucket,
                "window_secs": state.settings.auth.login_window_secs,
                "identifier_hint": identifier_hint.map(mask_identifier_hint),
            })),
    )
    .await;
}

pub struct LoginSuccess {
    pub user: SessionUserResponse,
    pub raw_session_token: String,
    pub raw_csrf_token: String,
}

/// Authenticate an administrator or customer by email or username and create a server-side session.
pub async fn login(
    state: &AppState,
    ctx: &ClientContext,
    payload: LoginRequest,
) -> AppResult<LoginSuccess> {
    let identifier = payload
        .email
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_ascii_lowercase();

    let mut field_errors = Vec::new();
    if identifier.is_empty() {
        field_errors.push(FieldError::with_code(
            "email",
            "REQUIRED",
            "Email or username is required",
        ));
    }
    if payload.password.is_empty() {
        field_errors.push(FieldError::with_code(
            "password",
            "REQUIRED",
            "Password is required",
        ));
    }
    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please enter your credentials",
            field_errors,
        ));
    }

    let ip_key = format!("login:ip:{}", ctx.ip_key());
    let acct_key = format!("login:id:{identifier}");
    if let Err(err) = state.auth_limiter.check_limit(&ip_key) {
        record_rate_limit_audit(state, ctx, "/api/v1/auth/login", "ip", Some(&identifier)).await;
        return Err(err);
    }
    if let Err(err) = state.auth_limiter.check_limit(&acct_key) {
        record_rate_limit_audit(
            state,
            ctx,
            "/api/v1/auth/login",
            "account",
            Some(&identifier),
        )
        .await;
        return Err(err);
    }

    let user_opt = repository::find_user_for_login(&state.db, &identifier).await?;

    let Some(mut user) = user_opt else {
        verify_dummy_password(payload.password).await;
        state.auth_limiter.record_failure(&ip_key);
        state.auth_limiter.record_failure(&acct_key);

        let _ = audit_service::record(
            &state.db,
            AuditEvent::new(actions::AUTH_LOGIN_FAILED, "user")
                .request_context(
                    ctx.ip_address.clone(),
                    ctx.user_agent.clone(),
                    Some(ctx.request_id.clone()),
                )
                .metadata(json!({ "identifier": identifier, "reason": "account_not_found" })),
        )
        .await;

        return Err(AppError::unauthorized("Invalid email/username or password"));
    };

    let password_valid = verify_password(payload.password, user.password_hash.clone()).await?;
    if !password_valid {
        state.auth_limiter.record_failure(&ip_key);
        state.auth_limiter.record_failure(&acct_key);

        let _ = audit_service::record(
            &state.db,
            AuditEvent::new(actions::AUTH_LOGIN_FAILED, "user")
                .actor(Some(user.id))
                .entity_id(Some(user.id))
                .request_context(
                    ctx.ip_address.clone(),
                    ctx.user_agent.clone(),
                    Some(ctx.request_id.clone()),
                )
                .metadata(json!({ "reason": "invalid_password" })),
        )
        .await;

        return Err(AppError::unauthorized("Invalid email/username or password"));
    }

    let status = UserStatus::from_str(&user.status)
        .map_err(|err| AppError::internal(format!("invalid status in database: {err}")))?;

    match status {
        UserStatus::Suspended => {
            let _ = audit_service::record(
                &state.db,
                AuditEvent::new(actions::AUTH_LOGIN_FAILED, "user")
                    .actor(Some(user.id))
                    .entity_id(Some(user.id))
                    .request_context(
                        ctx.ip_address.clone(),
                        ctx.user_agent.clone(),
                        Some(ctx.request_id.clone()),
                    )
                    .metadata(json!({ "reason": "account_suspended" })),
            )
            .await;

            return Err(AppError::forbidden(
                "This account has been suspended. Contact an administrator for assistance.",
            ));
        }
        UserStatus::Pending => {
            let _ = audit_service::record(
                &state.db,
                AuditEvent::new(actions::AUTH_LOGIN_FAILED, "user")
                    .actor(Some(user.id))
                    .entity_id(Some(user.id))
                    .request_context(
                        ctx.ip_address.clone(),
                        ctx.user_agent.clone(),
                        Some(ctx.request_id.clone()),
                    )
                    .metadata(json!({ "reason": "email_unverified" })),
            )
            .await;

            return Err(AppError::forbidden(
                "Please verify your email address before signing in. You can request a new verification email if needed.",
            ));
        }
        UserStatus::Active => {}
    }

    let raw_session_token = generate_opaque_token();
    let raw_csrf_token = generate_opaque_token();
    let token_hash = hash_token(&raw_session_token);
    let csrf_token_hash = hash_token(&raw_csrf_token);
    let expires_at = Utc::now() + Duration::hours(state.settings.session.ttl_hours as i64);

    let mut tx = database::begin_tx(&state.db).await?;
    let session_id = repository::create_session(
        &mut tx,
        user.id,
        &token_hash,
        &csrf_token_hash,
        ctx.ip_address.as_deref(),
        ctx.user_agent.as_deref(),
        expires_at,
    )
    .await?;

    let last_login_at = repository::touch_last_login(&mut tx, user.id).await?;
    user.last_login_at = Some(last_login_at);

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUTH_LOGIN_SUCCEEDED, "user_session")
            .actor(Some(user.id))
            .entity_id(Some(session_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "role": user.role_name })),
    )
    .await?;

    tx.commit().await?;

    state.auth_limiter.clear(&acct_key);

    Ok(LoginSuccess {
        user: row_to_session_user(user)?,
        raw_session_token,
        raw_csrf_token,
    })
}

/// Self-register a new customer account (status = `pending`) and dispatch a Resend verification email.
pub async fn register_customer(
    state: &AppState,
    ctx: &ClientContext,
    payload: RegisterRequest,
) -> AppResult<RegisterResponse> {
    let rate_key = format!("register:ip:{}", ctx.ip_key());
    if let Err(err) = state.auth_limiter.check_and_record(&rate_key) {
        record_rate_limit_audit(
            state,
            ctx,
            "/api/v1/auth/register",
            "ip",
            Some(&payload.email),
        )
        .await;
        return Err(err);
    }

    let mut field_errors = Vec::new();

    let username = match normalize_and_validate_username("username", &payload.username) {
        Ok(v) => Some(v),
        Err(err) => {
            field_errors.push(err);
            None
        }
    };

    let email = match normalize_and_validate_email("email", &payload.email) {
        Ok(v) => Some(v),
        Err(err) => {
            field_errors.push(err);
            None
        }
    };

    field_errors.extend(validate_password_strength("password", &payload.password));
    if payload.confirm_password.is_empty() {
        field_errors.push(FieldError::with_code(
            "confirm_password",
            "REQUIRED",
            "Please confirm your password",
        ));
    } else if payload.password != payload.confirm_password {
        field_errors.push(FieldError::with_code(
            "confirm_password",
            "PASSWORD_MISMATCH",
            "Passwords do not match",
        ));
    }

    if !payload.accept_terms {
        field_errors.push(FieldError::with_code(
            "accept_terms",
            "TERMS_REQUIRED",
            "You must accept the Terms of Service",
        ));
    }
    if !payload.accept_privacy_policy {
        field_errors.push(FieldError::with_code(
            "accept_privacy_policy",
            "PRIVACY_REQUIRED",
            "You must accept the Privacy Policy",
        ));
    }

    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please review the registration form fields",
            field_errors,
        ));
    }

    let username = username.expect("validated username");
    let email = email.expect("validated email");
    let full_name = username.clone();

    let password_hash = hash_password(payload.password).await?;
    let raw_verification_token = generate_opaque_token();
    let token_hash = hash_token(&raw_verification_token);
    let now = Utc::now();
    let ttl_hours = state.settings.auth.email_verification_ttl_hours;
    let expires_at = now + Duration::hours(ttl_hours as i64);

    let mut tx = database::begin_tx(&state.db).await?;

    let mut conflict_fields = Vec::new();
    if repository::email_exists_in_tx(&mut tx, &email).await? {
        conflict_fields.push(FieldError::with_code(
            "email",
            "EMAIL_TAKEN",
            "An account with this email address already exists",
        ));
    }
    if repository::username_exists_in_tx(&mut tx, &username).await? {
        conflict_fields.push(FieldError::with_code(
            "username",
            "USERNAME_TAKEN",
            "This username is already taken",
        ));
    }
    if !conflict_fields.is_empty() {
        return Err(AppError::validation_fields(
            "Account details are already in use",
            conflict_fields,
        ));
    }

    let customer_role_id = repository::find_role_id(&mut tx, UserRole::Customer).await?;
    let created_user = repository::insert_registered_customer(
        &mut tx,
        customer_role_id,
        &username,
        &email,
        &password_hash,
        &full_name,
        None,
        now,
        now,
    )
    .await?;

    repository::create_email_verification_token(&mut tx, created_user.id, &token_hash, expires_at)
        .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUTH_CUSTOMER_REGISTERED, "user")
            .actor(Some(created_user.id))
            .entity_id(Some(created_user.id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "username": username,
                "email": email,
                "terms_accepted_at": now,
                "privacy_policy_accepted_at": now,
            })),
    )
    .await?;

    tx.commit().await?;

    let verification_email_sent = match state
        .email
        .send_email_verification(&email, &full_name, &raw_verification_token, ttl_hours)
        .await
    {
        Ok(()) => true,
        Err(err) => {
            tracing::error!(
                error = %err,
                user_id = %created_user.id,
                "account registered but verification email delivery failed"
            );
            false
        }
    };

    let message = if verification_email_sent {
        "Account created. Please check your inbox to verify your email address before signing in."
            .to_string()
    } else {
        "Account created, but we could not dispatch the verification email right now. Please use Resend Verification Email shortly."
            .to_string()
    };

    Ok(RegisterResponse {
        user: row_to_session_user(created_user)?,
        verification_required: true,
        verification_email_sent,
        message,
    })
}

/// Verify a customer's email address using a single-use token and activate the account.
pub async fn verify_email(
    state: &AppState,
    ctx: &ClientContext,
    payload: VerifyEmailRequest,
) -> AppResult<String> {
    let rate_key = format!("verify_email:ip:{}", ctx.ip_key());
    if let Err(err) = state.auth_limiter.check_and_record(&rate_key) {
        record_rate_limit_audit(state, ctx, "/api/v1/auth/verify-email", "ip", None).await;
        return Err(err);
    }

    let raw_token = payload.token.trim();
    if raw_token.is_empty() {
        return Err(AppError::validation_fields(
            "Verification token is required",
            vec![FieldError::with_code(
                "token",
                "REQUIRED",
                "Enter your email verification token",
            )],
        ));
    }

    let token_hash = hash_token(raw_token);
    let mut tx = database::begin_tx(&state.db).await?;

    let Some(user_id) = repository::consume_email_verification_token(&mut tx, &token_hash).await?
    else {
        return Err(AppError::bad_request(
            "This verification link or token is invalid or has expired. Request a new verification email.",
        ));
    };

    let updated = repository::mark_email_verified_and_activate(&mut tx, user_id).await?;
    if !updated {
        return Err(AppError::forbidden(
            "This account cannot be verified because it is suspended.",
        ));
    }

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUTH_EMAIL_VERIFIED, "user")
            .actor(Some(user_id))
            .entity_id(Some(user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            ),
    )
    .await?;

    tx.commit().await?;

    Ok("Your email address has been verified. You can now sign in to your account.".to_string())
}

/// Resend an email verification message for an unverified pending account (always returns generic success).
pub async fn resend_verification(
    state: &AppState,
    ctx: &ClientContext,
    payload: ResendVerificationRequest,
) -> AppResult<String> {
    let email = normalize_and_validate_email("email", &payload.email)
        .map_err(|err| AppError::validation_fields("Invalid email address", vec![err]))?;

    let ip_key = format!("resend_verify:ip:{}", ctx.ip_key());
    let email_key = format!("resend_verify:email:{email}");
    if let Err(err) = state.auth_limiter.check_and_record(&ip_key) {
        record_rate_limit_audit(
            state,
            ctx,
            "/api/v1/auth/resend-verification",
            "ip",
            Some(&email),
        )
        .await;
        return Err(err);
    }
    if let Err(err) = state.auth_limiter.check_and_record(&email_key) {
        record_rate_limit_audit(
            state,
            ctx,
            "/api/v1/auth/resend-verification",
            "email",
            Some(&email),
        )
        .await;
        return Err(err);
    }

    if let Some(user) = repository::find_user_by_email(&state.db, &email).await? {
        if user.status == UserStatus::Pending.as_str() && user.email_verified_at.is_none() {
            let raw_token = generate_opaque_token();
            let token_hash = hash_token(&raw_token);
            let ttl_hours = state.settings.auth.email_verification_ttl_hours;
            let expires_at = Utc::now() + Duration::hours(ttl_hours as i64);

            let mut tx = database::begin_tx(&state.db).await?;
            repository::invalidate_unused_verification_tokens(&mut tx, user.id).await?;
            repository::create_email_verification_token(&mut tx, user.id, &token_hash, expires_at)
                .await?;
            audit_service::record_in_tx(
                &mut tx,
                AuditEvent::new(actions::AUTH_VERIFICATION_RESENT, "user")
                    .actor(Some(user.id))
                    .entity_id(Some(user.id))
                    .request_context(
                        ctx.ip_address.clone(),
                        ctx.user_agent.clone(),
                        Some(ctx.request_id.clone()),
                    ),
            )
            .await?;
            tx.commit().await?;

            if let Err(err) = state
                .email
                .send_email_verification(&user.email, &user.full_name, &raw_token, ttl_hours)
                .await
            {
                tracing::error!(
                    error = %err,
                    user_id = %user.id,
                    "failed to dispatch resent verification email"
                );
            }
        }
    }

    Ok("If an unverified account exists for that email address, a new verification link has been sent.".to_string())
}

/// Revoke the caller's active server-side session and write an immutable logout audit entry.
pub async fn logout(
    state: &AppState,
    ctx: &ClientContext,
    auth: &AuthenticatedUser,
) -> AppResult<()> {
    let mut tx = database::begin_tx(&state.db).await?;
    repository::revoke_session_by_id(&mut tx, auth.session_id).await?;
    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUTH_LOGOUT, "user_session")
            .actor(Some(auth.user_id))
            .entity_id(Some(auth.session_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            ),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Update the authenticated user's own safe profile fields (`full_name`, `company_name`).
pub async fn update_own_profile(
    state: &AppState,
    ctx: &ClientContext,
    auth: &AuthenticatedUser,
    payload: UpdateProfileRequest,
) -> AppResult<SessionUserResponse> {
    let full_name = sanitize_text(&payload.full_name, 120);
    let company_name = payload
        .company_name
        .as_deref()
        .map(|v| sanitize_text(v, 120))
        .filter(|v| !v.is_empty());

    if full_name.chars().count() < 2 {
        return Err(AppError::validation_fields(
            "Invalid profile details",
            vec![FieldError::with_code(
                "full_name",
                "TOO_SHORT",
                "Full name must be at least 2 characters",
            )],
        ));
    }

    let mut tx = database::begin_tx(&state.db).await?;
    let updated =
        repository::update_own_profile(&mut tx, auth.user_id, &full_name, company_name.as_deref())
            .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_PROFILE_UPDATED, "user")
            .actor(Some(auth.user_id))
            .entity_id(Some(auth.user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "fields": ["full_name", "company_name"] })),
    )
    .await?;

    tx.commit().await?;

    row_to_session_user(updated)
}

/// Change the authenticated user's own password and revoke all other sessions.
pub async fn change_password(
    state: &AppState,
    ctx: &ClientContext,
    auth: &AuthenticatedUser,
    payload: ChangePasswordRequest,
) -> AppResult<String> {
    let mut field_errors = Vec::new();
    if payload.current_password.is_empty() {
        field_errors.push(FieldError::with_code(
            "current_password",
            "REQUIRED",
            "Current password is required",
        ));
    }
    field_errors.extend(validate_password_strength(
        "new_password",
        &payload.new_password,
    ));
    if !payload.current_password.is_empty() && payload.current_password == payload.new_password {
        field_errors.push(FieldError::with_code(
            "new_password",
            "PASSWORD_UNCHANGED",
            "New password must differ from your current password",
        ));
    }
    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please review the password fields",
            field_errors,
        ));
    }

    let user = repository::find_user_by_id(&state.db, auth.user_id)
        .await?
        .ok_or_else(|| AppError::unauthorized("Authenticated user was not found"))?;

    let valid = verify_password(payload.current_password, user.password_hash).await?;
    if !valid {
        return Err(AppError::validation_fields(
            "Current password is incorrect",
            vec![FieldError::with_code(
                "current_password",
                "INVALID_CURRENT_PASSWORD",
                "Current password is incorrect",
            )],
        ));
    }

    let new_hash = hash_password(payload.new_password).await?;

    let mut tx = database::begin_tx(&state.db).await?;
    let updated = repository::update_user_password(&mut tx, auth.user_id, &new_hash, false).await?;
    if !updated {
        return Err(AppError::forbidden(
            "Password cannot be changed for this account state",
        ));
    }
    let revoked_others =
        repository::revoke_other_user_sessions(&mut tx, auth.user_id, auth.session_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUTH_PASSWORD_CHANGED, "user")
            .actor(Some(auth.user_id))
            .entity_id(Some(auth.user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "revoked_other_sessions": revoked_others })),
    )
    .await?;

    tx.commit().await?;

    Ok("Password updated successfully. Other active sessions have been signed out.".to_string())
}

/// Request a single-use password reset token delivered via Resend (always returns generic success).
pub async fn forgot_password(
    state: &AppState,
    ctx: &ClientContext,
    payload: ForgotPasswordRequest,
) -> AppResult<String> {
    let email = normalize_and_validate_email("email", &payload.email)
        .map_err(|err| AppError::validation_fields("Invalid email address", vec![err]))?;

    let ip_key = format!("forgot:ip:{}", ctx.ip_key());
    let email_key = format!("forgot:email:{email}");
    if let Err(err) = state.auth_limiter.check_and_record(&ip_key) {
        record_rate_limit_audit(
            state,
            ctx,
            "/api/v1/auth/forgot-password",
            "ip",
            Some(&email),
        )
        .await;
        return Err(err);
    }
    if let Err(err) = state.auth_limiter.check_and_record(&email_key) {
        record_rate_limit_audit(
            state,
            ctx,
            "/api/v1/auth/forgot-password",
            "email",
            Some(&email),
        )
        .await;
        return Err(err);
    }

    if let Some(user) = repository::find_user_by_email(&state.db, &email).await? {
        if user.status != UserStatus::Suspended.as_str() {
            let raw_token = generate_opaque_token();
            let token_hash = hash_token(&raw_token);
            let ttl_minutes = state.settings.auth.password_reset_ttl_minutes;
            let expires_at = Utc::now() + Duration::minutes(ttl_minutes as i64);

            let mut tx = database::begin_tx(&state.db).await?;
            repository::invalidate_unused_reset_tokens(&mut tx, user.id).await?;
            repository::create_password_reset_token(&mut tx, user.id, &token_hash, expires_at)
                .await?;
            audit_service::record_in_tx(
                &mut tx,
                AuditEvent::new(actions::AUTH_PASSWORD_RESET_REQUESTED, "user")
                    .actor(Some(user.id))
                    .entity_id(Some(user.id))
                    .request_context(
                        ctx.ip_address.clone(),
                        ctx.user_agent.clone(),
                        Some(ctx.request_id.clone()),
                    ),
            )
            .await?;
            tx.commit().await?;

            if let Err(err) = state
                .email
                .send_password_reset(&user.email, &user.full_name, &raw_token, ttl_minutes)
                .await
            {
                tracing::error!(
                    error = %err,
                    user_id = %user.id,
                    "failed to dispatch password reset email"
                );
            }
        }
    }

    Ok("If an account exists for that email address, password reset instructions have been sent.".to_string())
}

/// Complete a password reset using a valid single-use token and revoke all active sessions.
pub async fn reset_password(
    state: &AppState,
    ctx: &ClientContext,
    payload: ResetPasswordRequest,
) -> AppResult<String> {
    let rate_key = format!("reset:ip:{}", ctx.ip_key());
    if let Err(err) = state.auth_limiter.check_and_record(&rate_key) {
        record_rate_limit_audit(state, ctx, "/api/v1/auth/reset-password", "ip", None).await;
        return Err(err);
    }

    let raw_token = payload.token.trim();
    let mut field_errors = Vec::new();
    if raw_token.is_empty() {
        field_errors.push(FieldError::with_code(
            "token",
            "REQUIRED",
            "Reset token is required",
        ));
    }
    field_errors.extend(validate_password_strength(
        "new_password",
        &payload.new_password,
    ));
    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please review the password reset fields",
            field_errors,
        ));
    }

    let new_hash = hash_password(payload.new_password).await?;
    let token_hash = hash_token(raw_token);

    let mut tx = database::begin_tx(&state.db).await?;
    let Some(user_id) = repository::consume_password_reset_token(&mut tx, &token_hash).await?
    else {
        return Err(AppError::bad_request(
            "This password reset token is invalid or has expired. Please request a new reset link.",
        ));
    };

    let updated = repository::update_user_password(&mut tx, user_id, &new_hash, true).await?;
    if !updated {
        return Err(AppError::forbidden(
            "This account is suspended and cannot reset its password.",
        ));
    }

    let revoked_sessions = repository::revoke_all_user_sessions(&mut tx, user_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::AUTH_PASSWORD_RESET_COMPLETED, "user")
            .actor(Some(user_id))
            .entity_id(Some(user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "revoked_sessions": revoked_sessions })),
    )
    .await?;

    tx.commit().await?;

    Ok("Your password has been reset. Please sign in with your new password.".to_string())
}

/// Pre-validate a password reset token without consuming it or disclosing user email.
pub async fn verify_reset_token(
    state: &AppState,
    ctx: &ClientContext,
    payload: VerifyResetTokenRequest,
) -> AppResult<VerifyResetTokenResponse> {
    let rate_key = format!("reset_verify:ip:{}", ctx.ip_key());
    if let Err(err) = state.auth_limiter.check_and_record(&rate_key) {
        record_rate_limit_audit(
            state,
            ctx,
            "/api/v1/auth/reset-password/verify-token",
            "ip",
            None,
        )
        .await;
        return Err(err);
    }

    let raw_token = payload.token.trim();
    if raw_token.is_empty() {
        return Err(AppError::validation_fields(
            "Reset token is required",
            vec![FieldError::with_code(
                "token",
                "REQUIRED",
                "Enter your password reset token",
            )],
        ));
    }

    let token_hash = hash_token(raw_token);
    let Some(expires_at) =
        repository::inspect_valid_password_reset_token(&state.db, &token_hash).await?
    else {
        return Err(AppError::bad_request(
            "This password reset link or token is invalid or has expired. Please request a new reset link.",
        ));
    };

    Ok(VerifyResetTokenResponse {
        valid: true,
        expires_at,
    })
}

/// List all active server-side sessions belonging to the authenticated caller.
pub async fn list_own_sessions(
    state: &AppState,
    auth: &AuthenticatedUser,
) -> AppResult<Vec<UserSessionResponse>> {
    let rows = repository::list_active_sessions_for_user(&state.db, auth.user_id).await?;
    Ok(rows
        .into_iter()
        .map(|row| UserSessionResponse {
            is_current: row.id == auth.session_id,
            id: row.id,
            ip_address: row.ip_address,
            user_agent: row.user_agent,
            created_at: row.created_at,
            expires_at: row.expires_at,
        })
        .collect())
}

/// Revoke a single active session belonging to the authenticated caller.
/// Returns `true` if the revoked session was the caller's current session.
pub async fn revoke_own_session(
    state: &AppState,
    ctx: &ClientContext,
    auth: &AuthenticatedUser,
    session_id: uuid::Uuid,
) -> AppResult<bool> {
    let mut tx = database::begin_tx(&state.db).await?;
    let affected = repository::revoke_user_session_by_id(&mut tx, auth.user_id, session_id).await?;
    if affected == 0 {
        return Err(AppError::not_found("Active session was not found"));
    }

    let is_current = session_id == auth.session_id;
    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_SESSION_REVOKED, "user_session")
            .actor(Some(auth.user_id))
            .entity_id(Some(session_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "self_service": true, "is_current": is_current })),
    )
    .await?;

    tx.commit().await?;
    Ok(is_current)
}
