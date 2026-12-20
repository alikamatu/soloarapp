use std::collections::BTreeSet;
use std::str::FromStr;

use chrono::{Duration, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database::{self, DbPool};
use crate::config::AuthSettings;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::dto::UserSessionResponse;
use crate::modules::auth::password::{
    generate_opaque_token, hash_password, hash_token, validate_password_strength,
};
use crate::modules::auth::repository as auth_repo;
use crate::modules::auth::service::{
    normalize_and_validate_email, normalize_and_validate_username, sanitize_text,
};
use crate::modules::auth::{AuthenticatedUser, ClientContext, UserRole, UserStatus};
use crate::shared::{AppError, AppResult, FieldError, PaginationMeta};

use super::dto::{
    AdminActionEmailResponse, AdminSendPasswordResetRequest, BulkStatusUpdateRequest,
    BulkStatusUpdateResponse, CreateUserRequest, ListUsersQuery, RevokeSessionsResponse,
    UpdateUserRequest, UpdateUserStatusRequest, UserActivityResponse, UserResponse,
    UserStatsResponse,
};
use super::model::UserRow;
use super::repository;

const MAX_BULK_STATUS_IDS: usize = 50;

fn row_to_response(row: UserRow) -> AppResult<UserResponse> {
    let role = UserRole::from_str(&row.role_name)
        .map_err(|err| AppError::internal(format!("invalid role in database: {err}")))?;
    let status = UserStatus::from_str(&row.status)
        .map_err(|err| AppError::internal(format!("invalid status in database: {err}")))?;

    Ok(UserResponse {
        id: row.id,
        username: row.username,
        email: row.email,
        full_name: row.full_name,
        company_name: row.company_name,
        role,
        status,
        status_reason: row.status_reason,
        status_changed_at: row.status_changed_at,
        status_changed_by_email: row.status_changed_by_email,
        must_change_password: row.must_change_password,
        email_verified: row.email_verified_at.is_some(),
        email_verified_at: row.email_verified_at,
        terms_accepted_at: row.terms_accepted_at,
        privacy_policy_accepted_at: row.privacy_policy_accepted_at,
        last_login_at: row.last_login_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
        active_session_count: row.active_session_count,
    })
}

/// Paginated list of users for administrators with filtering and allowlisted sorting.
pub async fn list_users(
    state: &AppState,
    query: ListUsersQuery,
) -> AppResult<(Vec<UserResponse>, PaginationMeta)> {
    let pagination = query.pagination();
    let (rows, total) = repository::list_users(&state.db, &query, &pagination).await?;
    let items = rows
        .into_iter()
        .map(row_to_response)
        .collect::<AppResult<Vec<_>>>()?;

    let meta = PaginationMeta::new(pagination.page(), pagination.per_page(), total);
    Ok((items, meta))
}

/// Aggregate account counts across roles and statuses for administrator overview tiles.
pub async fn get_stats(state: &AppState) -> AppResult<UserStatsResponse> {
    let row = repository::fetch_user_stats(&state.db).await?;
    Ok(UserStatsResponse {
        total: u64::try_from(row.total.max(0)).unwrap_or(0),
        active: u64::try_from(row.active.max(0)).unwrap_or(0),
        suspended: u64::try_from(row.suspended.max(0)).unwrap_or(0),
        pending: u64::try_from(row.pending.max(0)).unwrap_or(0),
        admins: u64::try_from(row.admins.max(0)).unwrap_or(0),
        customers: u64::try_from(row.customers.max(0)).unwrap_or(0),
    })
}

/// Inspect a single user account (permitted for administrators or the user themselves).
pub async fn get_user(
    state: &AppState,
    auth: &AuthenticatedUser,
    target_user_id: Uuid,
) -> AppResult<UserResponse> {
    auth.require_self_or_admin(target_user_id)?;

    let row = repository::find_user_by_id(&state.db, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    row_to_response(row)
}

/// Create a new customer (default) or administrator account from the admin portal.
pub async fn create_user(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    payload: CreateUserRequest,
) -> AppResult<UserResponse> {
    let role = payload.role.unwrap_or(UserRole::Customer);
    let status = payload.status.unwrap_or(UserStatus::Active);
    let must_change_password = payload.must_change_password.unwrap_or(false);

    let mut field_errors = Vec::new();

    let email = match normalize_and_validate_email("email", &payload.email) {
        Ok(v) => Some(v),
        Err(err) => {
            field_errors.push(err);
            None
        }
    };

    let username = match normalize_and_validate_username("username", &payload.username) {
        Ok(v) => Some(v),
        Err(err) => {
            field_errors.push(err);
            None
        }
    };

    let cleaned_full_name = payload
        .full_name
        .as_deref()
        .map(|v| sanitize_text(v, 120))
        .filter(|v| !v.is_empty());
    if let Some(ref name) = cleaned_full_name {
        if name.chars().count() < 2 {
            field_errors.push(FieldError::with_code(
                "full_name",
                "TOO_SHORT",
                "Full name must be at least 2 characters",
            ));
        }
    }

    let company_name = payload
        .company_name
        .as_deref()
        .map(|v| sanitize_text(v, 120))
        .filter(|v| !v.is_empty());

    field_errors.extend(validate_password_strength("password", &payload.password));
    if let Some(ref confirm) = payload.confirm_password {
        if confirm.is_empty() {
            field_errors.push(FieldError::with_code(
                "confirm_password",
                "REQUIRED",
                "Please confirm your password",
            ));
        } else if confirm != &payload.password {
            field_errors.push(FieldError::with_code(
                "confirm_password",
                "PASSWORD_MISMATCH",
                "Passwords do not match",
            ));
        }
    }

    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please review the account fields",
            field_errors,
        ));
    }

    let email = email.expect("validated email");
    let username = username.expect("validated username");
    let full_name = cleaned_full_name.unwrap_or_else(|| username.clone());
    let password_hash = hash_password(payload.password).await?;
    let email_verified_at = if status == UserStatus::Pending {
        None
    } else {
        Some(Utc::now())
    };

    let should_send_verification =
        status == UserStatus::Pending && payload.send_verification_email.unwrap_or(true);
    let raw_verification_token = if should_send_verification {
        Some(generate_opaque_token())
    } else {
        None
    };

    let mut tx = database::begin_tx(&state.db).await?;

    let mut conflict_fields = Vec::new();
    if auth_repo::email_exists_in_tx(&mut tx, &email).await? {
        conflict_fields.push(FieldError::with_code(
            "email",
            "EMAIL_TAKEN",
            "An account with this email address already exists",
        ));
    }
    if auth_repo::username_exists_in_tx(&mut tx, &username).await? {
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

    let role_id = repository::find_role_id_in_tx(&mut tx, role).await?;
    let user_id = repository::insert_user(
        &mut tx,
        role_id,
        Some(username.as_str()),
        &email,
        &password_hash,
        &full_name,
        company_name.as_deref(),
        status,
        email_verified_at,
        must_change_password,
    )
    .await?;

    let ttl_hours = state.settings.auth.email_verification_ttl_hours;
    if let Some(ref raw_token) = raw_verification_token {
        let token_hash = hash_token(raw_token);
        let expires_at = Utc::now() + Duration::hours(ttl_hours as i64);
        auth_repo::create_email_verification_token(&mut tx, user_id, &token_hash, expires_at)
            .await?;
    }

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_CREATED, "user")
            .actor(Some(admin.user_id))
            .entity_id(Some(user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "email": email,
                "username": username,
                "role": role.as_str(),
                "status": status.as_str(),
                "must_change_password": must_change_password,
            })),
    )
    .await?;

    let created_row = repository::find_user_by_id_in_tx(&mut tx, user_id)
        .await?
        .ok_or_else(|| AppError::internal("failed to load newly created user"))?;

    tx.commit().await?;

    if let Some(raw_token) = raw_verification_token {
        if let Err(err) = state
            .email
            .send_email_verification(&email, &full_name, &raw_token, ttl_hours)
            .await
        {
            tracing::error!(
                error = %err,
                user_id = %user_id,
                "admin created pending user but verification email failed to send"
            );
        }
    }

    row_to_response(created_row)
}

/// Update an existing user account as an administrator.
pub async fn update_user(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    target_user_id: Uuid,
    payload: UpdateUserRequest,
) -> AppResult<UserResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_user_by_id_in_tx(&mut tx, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    let existing_role = UserRole::from_str(&existing.role_name)
        .map_err(|err| AppError::internal(format!("invalid role in database: {err}")))?;
    let existing_status = UserStatus::from_str(&existing.status)
        .map_err(|err| AppError::internal(format!("invalid status in database: {err}")))?;

    let mut field_errors = Vec::new();
    let mut changed_fields: Vec<&'static str> = Vec::new();

    let next_email = match payload.email {
        Some(raw) => match normalize_and_validate_email("email", &raw) {
            Ok(v) => {
                if v != existing.email {
                    changed_fields.push("email");
                }
                v
            }
            Err(err) => {
                field_errors.push(err);
                existing.email.clone()
            }
        },
        None => existing.email.clone(),
    };

    let next_username = match payload.username {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                if existing.username.is_some() {
                    changed_fields.push("username");
                }
                None
            } else {
                match normalize_and_validate_username("username", trimmed) {
                    Ok(v) => {
                        if existing.username.as_deref() != Some(v.as_str()) {
                            changed_fields.push("username");
                        }
                        Some(v)
                    }
                    Err(err) => {
                        field_errors.push(err);
                        existing.username.clone()
                    }
                }
            }
        }
        None => existing.username.clone(),
    };

    let next_full_name = match payload.full_name {
        Some(raw) => {
            let cleaned = sanitize_text(&raw, 120);
            if cleaned.chars().count() < 2 {
                field_errors.push(FieldError::with_code(
                    "full_name",
                    "TOO_SHORT",
                    "Full name must be at least 2 characters",
                ));
                existing.full_name.clone()
            } else {
                if cleaned != existing.full_name {
                    changed_fields.push("full_name");
                }
                cleaned
            }
        }
        None => existing.full_name.clone(),
    };

    let next_company_name = match payload.company_name {
        Some(raw) => {
            let cleaned = sanitize_text(&raw, 120);
            let value = if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            };
            if value != existing.company_name {
                changed_fields.push("company_name");
            }
            value
        }
        None => existing.company_name.clone(),
    };

    let next_role = payload.role.unwrap_or(existing_role);
    if next_role != existing_role {
        if admin.user_id == target_user_id && next_role != UserRole::Admin {
            return Err(AppError::validation_fields(
                "Administrators cannot remove their own admin role",
                vec![FieldError::with_code(
                    "role",
                    "SELF_DEMOTION_FORBIDDEN",
                    "You cannot demote your own administrator account",
                )],
            ));
        }

        if existing_role == UserRole::Admin
            && existing_status == UserStatus::Active
            && next_role != UserRole::Admin
            && repository::count_active_admins_in_tx(&mut tx).await? <= 1
        {
            return Err(AppError::validation_fields(
                "At least one active administrator account is required",
                vec![FieldError::with_code(
                    "role",
                    "LAST_ADMIN_PROTECTED",
                    "Cannot demote the last active administrator",
                )],
            ));
        }

        changed_fields.push("role");
    }

    let next_password_hash = match payload.new_password {
        Some(raw) if !raw.is_empty() => {
            let pwd_errors = validate_password_strength("new_password", &raw);
            if !pwd_errors.is_empty() {
                field_errors.extend(pwd_errors);
                None
            } else {
                changed_fields.push("password");
                Some(hash_password(raw).await?)
            }
        }
        _ => None,
    };

    let next_must_change = payload
        .must_change_password
        .unwrap_or(existing.must_change_password);
    if next_must_change != existing.must_change_password {
        changed_fields.push("must_change_password");
    }

    if !field_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Please review the updated account fields",
            field_errors,
        ));
    }

    let mut conflict_fields = Vec::new();
    if next_email != existing.email
        && repository::email_exists_for_other_user(&mut tx, &next_email, target_user_id).await?
    {
        conflict_fields.push(FieldError::with_code(
            "email",
            "EMAIL_TAKEN",
            "An account with this email address already exists",
        ));
    }
    if let Some(ref uname) = next_username {
        if existing.username.as_deref() != Some(uname.as_str())
            && repository::username_exists_for_other_user(&mut tx, uname, target_user_id).await?
        {
            conflict_fields.push(FieldError::with_code(
                "username",
                "USERNAME_TAKEN",
                "This username is already taken",
            ));
        }
    }
    if !conflict_fields.is_empty() {
        return Err(AppError::validation_fields(
            "Account details are already in use",
            conflict_fields,
        ));
    }

    let next_role_id = repository::find_role_id_in_tx(&mut tx, next_role).await?;
    repository::update_user(
        &mut tx,
        target_user_id,
        next_role_id,
        next_username.as_deref(),
        &next_email,
        &next_full_name,
        next_company_name.as_deref(),
        next_password_hash.as_deref(),
        next_must_change,
    )
    .await?;

    let mut revoked_sessions = 0_u64;
    if next_password_hash.is_some() || next_role != existing_role {
        revoked_sessions = auth_repo::revoke_all_user_sessions(&mut tx, target_user_id).await?;
    }

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_UPDATED, "user")
            .actor(Some(admin.user_id))
            .entity_id(Some(target_user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "changed_fields": changed_fields,
                "revoked_sessions": revoked_sessions,
            })),
    )
    .await?;

    let updated_row = repository::find_user_by_id_in_tx(&mut tx, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    tx.commit().await?;

    row_to_response(updated_row)
}

/// Activate, suspend, or require re-verification (`pending`) on a user account.
/// Suspending atomically revokes all active sessions and invalidates unused reset tokens.
pub async fn update_user_status(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    target_user_id: Uuid,
    payload: UpdateUserStatusRequest,
) -> AppResult<UserResponse> {
    let cleaned_reason = payload
        .reason
        .as_deref()
        .map(|v| sanitize_text(v, 500))
        .filter(|v| !v.is_empty());
    let notify_user = payload.notify_user.unwrap_or(true);

    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_user_by_id_in_tx(&mut tx, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    let existing_role = UserRole::from_str(&existing.role_name)
        .map_err(|err| AppError::internal(format!("invalid role in database: {err}")))?;
    let existing_status = UserStatus::from_str(&existing.status)
        .map_err(|err| AppError::internal(format!("invalid status in database: {err}")))?;

    if admin.user_id == target_user_id && payload.status != UserStatus::Active {
        return Err(AppError::validation_fields(
            "You cannot suspend or deactivate your own administrator account",
            vec![FieldError::with_code(
                "status",
                "SELF_SUSPEND_FORBIDDEN",
                "Administrators cannot suspend or deactivate their own account",
            )],
        ));
    }

    if existing_role == UserRole::Admin
        && existing_status == UserStatus::Active
        && payload.status != UserStatus::Active
        && repository::count_active_admins_in_tx(&mut tx).await? <= 1
    {
        return Err(AppError::validation_fields(
            "At least one active administrator account is required",
            vec![FieldError::with_code(
                "status",
                "LAST_ADMIN_PROTECTED",
                "Cannot suspend or deactivate the last active administrator",
            )],
        ));
    }

    repository::update_user_status(
        &mut tx,
        target_user_id,
        payload.status,
        cleaned_reason.as_deref(),
        admin.user_id,
    )
    .await?;

    let mut revoked_sessions = 0_u64;
    let mut raw_verification_token: Option<String> = None;
    let ttl_hours = state.settings.auth.email_verification_ttl_hours;

    match payload.status {
        UserStatus::Suspended => {
            revoked_sessions = auth_repo::revoke_all_user_sessions(&mut tx, target_user_id).await?;
            auth_repo::invalidate_unused_reset_tokens(&mut tx, target_user_id).await?;
        }
        UserStatus::Pending => {
            revoked_sessions = auth_repo::revoke_all_user_sessions(&mut tx, target_user_id).await?;
            if notify_user {
                auth_repo::invalidate_unused_verification_tokens(&mut tx, target_user_id).await?;
                let raw_token = generate_opaque_token();
                let token_hash = hash_token(&raw_token);
                let expires_at = Utc::now() + Duration::hours(ttl_hours as i64);
                auth_repo::create_email_verification_token(
                    &mut tx,
                    target_user_id,
                    &token_hash,
                    expires_at,
                )
                .await?;
                raw_verification_token = Some(raw_token);
            }
        }
        UserStatus::Active => {}
    }

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_STATUS_UPDATED, "user")
            .actor(Some(admin.user_id))
            .entity_id(Some(target_user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "previous_status": existing_status.as_str(),
                "new_status": payload.status.as_str(),
                "reason": cleaned_reason,
                "notify_user": notify_user,
                "revoked_sessions": revoked_sessions,
            })),
    )
    .await?;

    let updated_row = repository::find_user_by_id_in_tx(&mut tx, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    tx.commit().await?;

    if notify_user {
        match payload.status {
            UserStatus::Pending => {
                if let Some(raw_token) = raw_verification_token {
                    if let Err(err) = state
                        .email
                        .send_email_verification(
                            &updated_row.email,
                            &updated_row.full_name,
                            &raw_token,
                            ttl_hours,
                        )
                        .await
                    {
                        tracing::error!(
                            error = %err,
                            user_id = %target_user_id,
                            "status set to pending but verification email failed to send"
                        );
                    }
                }
            }
            UserStatus::Active | UserStatus::Suspended => {
                if existing_status != payload.status {
                    if let Err(err) = state
                        .email
                        .send_account_status_notification(
                            &updated_row.email,
                            &updated_row.full_name,
                            payload.status.as_str(),
                            cleaned_reason.as_deref(),
                        )
                        .await
                    {
                        tracing::error!(
                            error = %err,
                            user_id = %target_user_id,
                            "status updated but Resend notification email failed"
                        );
                    }
                }
            }
        }
    }

    row_to_response(updated_row)
}

/// Atomically transition status for up to 50 accounts in one transaction.
pub async fn bulk_update_status(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    payload: BulkStatusUpdateRequest,
) -> AppResult<BulkStatusUpdateResponse> {
    let unique_ids: Vec<Uuid> = payload
        .user_ids
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    if unique_ids.is_empty() {
        return Err(AppError::validation_fields(
            "Select at least one account",
            vec![FieldError::with_code(
                "user_ids",
                "REQUIRED",
                "Select at least one user account",
            )],
        ));
    }
    if unique_ids.len() > MAX_BULK_STATUS_IDS {
        return Err(AppError::validation_fields(
            format!("Bulk updates are limited to {MAX_BULK_STATUS_IDS} accounts per request"),
            vec![FieldError::with_code(
                "user_ids",
                "TOO_MANY_ITEMS",
                format!("Select at most {MAX_BULK_STATUS_IDS} accounts at a time"),
            )],
        ));
    }

    if payload.status != UserStatus::Active && unique_ids.contains(&admin.user_id) {
        return Err(AppError::validation_fields(
            "You cannot suspend or deactivate your own administrator account",
            vec![FieldError::with_code(
                "user_ids",
                "SELF_SUSPEND_FORBIDDEN",
                "Remove your own account from the selection before suspending",
            )],
        ));
    }

    let cleaned_reason = payload
        .reason
        .as_deref()
        .map(|v| sanitize_text(v, 500))
        .filter(|v| !v.is_empty());
    let notify_user = payload.notify_user.unwrap_or(true);
    let ttl_hours = state.settings.auth.email_verification_ttl_hours;

    let mut tx = database::begin_tx(&state.db).await?;
    let mut locked_users = Vec::with_capacity(unique_ids.len());
    let mut affected_active_admins = 0_i64;

    for user_id in &unique_ids {
        let row = repository::find_user_by_id_in_tx(&mut tx, *user_id)
            .await?
            .ok_or_else(|| {
                AppError::not_found(format!("User account {user_id} was not found"))
            })?;
        if row.role_name == UserRole::Admin.as_str() && row.status == UserStatus::Active.as_str() {
            affected_active_admins += 1;
        }
        locked_users.push(row);
    }

    if payload.status != UserStatus::Active && affected_active_admins > 0 {
        let total_active_admins = repository::count_active_admins_in_tx(&mut tx).await?;
        if total_active_admins - affected_active_admins < 1 {
            return Err(AppError::validation_fields(
                "At least one active administrator account must remain active",
                vec![FieldError::with_code(
                    "user_ids",
                    "LAST_ADMIN_PROTECTED",
                    "This bulk action would leave no active administrators",
                )],
            ));
        }
    }

    let mut total_revoked = 0_u64;
    let mut notifications: Vec<(String, String, Option<String>, bool)> = Vec::new();

    for user in &locked_users {
        let changed = user.status != payload.status.as_str();
        repository::update_user_status(
            &mut tx,
            user.id,
            payload.status,
            cleaned_reason.as_deref(),
            admin.user_id,
        )
        .await?;

        let mut revoked_for_user = 0_u64;
        let mut raw_verification_token = None;

        match payload.status {
            UserStatus::Suspended => {
                revoked_for_user = auth_repo::revoke_all_user_sessions(&mut tx, user.id).await?;
                auth_repo::invalidate_unused_reset_tokens(&mut tx, user.id).await?;
            }
            UserStatus::Pending => {
                revoked_for_user = auth_repo::revoke_all_user_sessions(&mut tx, user.id).await?;
                if notify_user {
                    auth_repo::invalidate_unused_verification_tokens(&mut tx, user.id).await?;
                    let raw_token = generate_opaque_token();
                    let token_hash = hash_token(&raw_token);
                    let expires_at = Utc::now() + Duration::hours(ttl_hours as i64);
                    auth_repo::create_email_verification_token(
                        &mut tx,
                        user.id,
                        &token_hash,
                        expires_at,
                    )
                    .await?;
                    raw_verification_token = Some(raw_token);
                }
            }
            UserStatus::Active => {}
        }

        total_revoked += revoked_for_user;
        notifications.push((
            user.email.clone(),
            user.full_name.clone(),
            raw_verification_token,
            changed,
        ));

        audit_service::record_in_tx(
            &mut tx,
            AuditEvent::new(actions::USER_BULK_STATUS_UPDATED, "user")
                .actor(Some(admin.user_id))
                .entity_id(Some(user.id))
                .request_context(
                    ctx.ip_address.clone(),
                    ctx.user_agent.clone(),
                    Some(ctx.request_id.clone()),
                )
                .metadata(json!({
                    "previous_status": user.status,
                    "new_status": payload.status.as_str(),
                    "reason": cleaned_reason,
                    "batch_size": locked_users.len(),
                    "revoked_sessions": revoked_for_user,
                })),
        )
        .await?;
    }

    tx.commit().await?;

    if notify_user {
        for (email, full_name, verify_token, changed) in notifications {
            match payload.status {
                UserStatus::Pending => {
                    if let Some(raw_token) = verify_token {
                        let _ = state
                            .email
                            .send_email_verification(&email, &full_name, &raw_token, ttl_hours)
                            .await;
                    }
                }
                UserStatus::Active | UserStatus::Suspended if changed => {
                    let _ = state
                        .email
                        .send_account_status_notification(
                            &email,
                            &full_name,
                            payload.status.as_str(),
                            cleaned_reason.as_deref(),
                        )
                        .await;
                }
                _ => {}
            }
        }
    }

    let updated_count = locked_users.len();
    Ok(BulkStatusUpdateResponse {
        updated_count,
        revoked_sessions: total_revoked,
        status: payload.status,
        message: format!(
            "Updated {updated_count} account(s) to '{}'.",
            payload.status.as_str()
        ),
    })
}

/// List all active server-side sessions for a target user (admin only).
pub async fn list_user_sessions(
    state: &AppState,
    admin: &AuthenticatedUser,
    target_user_id: Uuid,
) -> AppResult<Vec<UserSessionResponse>> {
    let exists = repository::find_user_by_id(&state.db, target_user_id).await?;
    if exists.is_none() {
        return Err(AppError::not_found("User account was not found"));
    }

    let rows = auth_repo::list_active_sessions_for_user(&state.db, target_user_id).await?;
    Ok(rows
        .into_iter()
        .map(|row| UserSessionResponse {
            is_current: target_user_id == admin.user_id && row.id == admin.session_id,
            id: row.id,
            ip_address: row.ip_address,
            user_agent: row.user_agent,
            created_at: row.created_at,
            expires_at: row.expires_at,
        })
        .collect())
}

/// Revoke one specific active session belonging to `target_user_id` (admin only).
pub async fn revoke_single_user_session(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    target_user_id: Uuid,
    session_id: Uuid,
) -> AppResult<()> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_user_by_id_in_tx(&mut tx, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    let affected = auth_repo::revoke_user_session_by_id(&mut tx, existing.id, session_id).await?;
    if affected == 0 {
        return Err(AppError::not_found("Active session was not found"));
    }

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_SESSION_REVOKED, "user_session")
            .actor(Some(admin.user_id))
            .entity_id(Some(existing.id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "revoked_session_id": session_id })),
    )
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Force-revoke all active server-side sessions for a target user account.
pub async fn revoke_user_sessions(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    target_user_id: Uuid,
) -> AppResult<RevokeSessionsResponse> {
    let mut tx = database::begin_tx(&state.db).await?;

    let existing = repository::find_user_by_id_in_tx(&mut tx, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    let revoked_sessions = auth_repo::revoke_all_user_sessions(&mut tx, existing.id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_SESSIONS_REVOKED, "user")
            .actor(Some(admin.user_id))
            .entity_id(Some(existing.id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "revoked_sessions": revoked_sessions })),
    )
    .await?;

    tx.commit().await?;

    Ok(RevokeSessionsResponse {
        user_id: existing.id,
        revoked_sessions,
        message: format!("Revoked {revoked_sessions} active session(s)."),
    })
}

/// Admin-initiated password reset link dispatched via Resend (optionally revoking active sessions).
pub async fn send_password_reset_email(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    target_user_id: Uuid,
    payload: AdminSendPasswordResetRequest,
) -> AppResult<AdminActionEmailResponse> {
    let revoke_sessions = payload.revoke_sessions.unwrap_or(false);
    let ttl_minutes = state.settings.auth.password_reset_ttl_minutes;

    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_user_by_id_in_tx(&mut tx, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    if existing.status == UserStatus::Suspended.as_str() {
        return Err(AppError::validation_fields(
            "Cannot send a password reset email to a suspended account",
            vec![FieldError::with_code(
                "status",
                "ACCOUNT_SUSPENDED",
                "Reactivate this account before sending a password reset link",
            )],
        ));
    }

    let raw_token = generate_opaque_token();
    let token_hash = hash_token(&raw_token);
    let expires_at = Utc::now() + Duration::minutes(ttl_minutes as i64);

    auth_repo::invalidate_unused_reset_tokens(&mut tx, existing.id).await?;
    auth_repo::create_password_reset_token(&mut tx, existing.id, &token_hash, expires_at).await?;

    let revoked_sessions = if revoke_sessions {
        auth_repo::revoke_all_user_sessions(&mut tx, existing.id).await?
    } else {
        0
    };

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_PASSWORD_RESET_SENT, "user")
            .actor(Some(admin.user_id))
            .entity_id(Some(existing.id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "email": existing.email,
                "revoked_sessions": revoked_sessions,
            })),
    )
    .await?;

    tx.commit().await?;

    let email_sent = match state
        .email
        .send_admin_password_reset(&existing.email, &existing.full_name, &raw_token, ttl_minutes)
        .await
    {
        Ok(()) => true,
        Err(err) => {
            tracing::error!(
                error = %err,
                user_id = %existing.id,
                "failed to dispatch admin-triggered password reset email"
            );
            false
        }
    };

    let message = if email_sent {
        format!(
            "Password reset link sent to {} via Resend (expires in {ttl_minutes} minutes).",
            existing.email
        )
    } else {
        format!(
            "Reset token generated for {}, but email delivery failed. Check Resend configuration.",
            existing.email
        )
    };

    Ok(AdminActionEmailResponse {
        user_id: existing.id,
        email: existing.email,
        email_sent,
        revoked_sessions,
        message,
    })
}

/// Admin-initiated verification email resend via Resend for pending/unverified accounts.
pub async fn resend_verification_email(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    target_user_id: Uuid,
) -> AppResult<AdminActionEmailResponse> {
    let ttl_hours = state.settings.auth.email_verification_ttl_hours;

    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_user_by_id_in_tx(&mut tx, target_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User account was not found"))?;

    if existing.status == UserStatus::Suspended.as_str() {
        return Err(AppError::validation_fields(
            "Cannot send verification email to a suspended account",
            vec![FieldError::with_code(
                "status",
                "ACCOUNT_SUSPENDED",
                "Reactivate or mark pending before resending email verification",
            )],
        ));
    }

    if existing.email_verified_at.is_some() && existing.status == UserStatus::Active.as_str() {
        return Err(AppError::bad_request(
            "This user's email address is already verified and active.",
        ));
    }

    let raw_token = generate_opaque_token();
    let token_hash = hash_token(&raw_token);
    let expires_at = Utc::now() + Duration::hours(ttl_hours as i64);

    auth_repo::invalidate_unused_verification_tokens(&mut tx, existing.id).await?;
    auth_repo::create_email_verification_token(&mut tx, existing.id, &token_hash, expires_at)
        .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_VERIFICATION_SENT, "user")
            .actor(Some(admin.user_id))
            .entity_id(Some(existing.id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "email": existing.email })),
    )
    .await?;

    tx.commit().await?;

    let email_sent = match state
        .email
        .send_email_verification(&existing.email, &existing.full_name, &raw_token, ttl_hours)
        .await
    {
        Ok(()) => true,
        Err(err) => {
            tracing::error!(
                error = %err,
                user_id = %existing.id,
                "failed to dispatch admin-triggered verification email"
            );
            false
        }
    };

    let message = if email_sent {
        format!(
            "Verification email sent to {} via Resend (expires in {ttl_hours} hours).",
            existing.email
        )
    } else {
        format!(
            "Verification token created for {}, but email delivery failed. Check Resend configuration.",
            existing.email
        )
    };

    Ok(AdminActionEmailResponse {
        user_id: existing.id,
        email: existing.email,
        email_sent,
        revoked_sessions: 0,
        message,
    })
}

/// Fetch immutable audit activity timeline for a specific user (admin only).
pub async fn list_user_activity(
    state: &AppState,
    target_user_id: Uuid,
    limit: Option<i64>,
) -> AppResult<Vec<UserActivityResponse>> {
    let exists = repository::find_user_by_id(&state.db, target_user_id).await?;
    if exists.is_none() {
        return Err(AppError::not_found("User account was not found"));
    }

    let rows =
        audit_service::list_user_activity(&state.db, target_user_id, limit.unwrap_or(25)).await?;

    Ok(rows
        .into_iter()
        .map(|row| UserActivityResponse {
            id: row.id,
            actor_user_id: row.actor_user_id,
            actor_email: row.actor_email,
            actor_full_name: row.actor_full_name,
            action: row.action,
            entity_type: row.entity_type,
            entity_id: row.entity_id,
            ip_address: row.ip_address,
            user_agent: row.user_agent,
            metadata: row.metadata,
            created_at: row.created_at,
        })
        .collect())
}

/// Idempotently create an administrator account (used by `bootstrap-admin` CLI and startup hook).
pub async fn bootstrap_admin(
    pool: &DbPool,
    raw_email: &str,
    raw_password: &str,
    raw_full_name: &str,
    raw_username: Option<&str>,
) -> AppResult<Option<Uuid>> {
    let email = normalize_and_validate_email("email", raw_email)
        .map_err(|err| AppError::validation_fields("Invalid bootstrap admin email", vec![err]))?;

    let password_errors = validate_password_strength("password", raw_password);
    if !password_errors.is_empty() {
        return Err(AppError::validation_fields(
            "Bootstrap admin password does not meet complexity requirements",
            password_errors,
        ));
    }

    let full_name = sanitize_text(raw_full_name, 120);
    let full_name = if full_name.chars().count() >= 2 {
        full_name
    } else {
        "Platform Administrator".to_string()
    };

    let username = match raw_username.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(
            normalize_and_validate_username("username", raw).map_err(|err| {
                AppError::validation_fields("Invalid bootstrap admin username", vec![err])
            })?,
        ),
        None => None,
    };

    let password_hash = hash_password(raw_password.to_string()).await?;
    let mut tx = database::begin_tx(pool).await?;

    if auth_repo::email_exists_in_tx(&mut tx, &email).await? {
        tx.rollback().await?;
        return Ok(None);
    }

    let final_username = match username {
        Some(ref candidate) if auth_repo::username_exists_in_tx(&mut tx, candidate).await? => None,
        other => other,
    };

    let admin_role_id = repository::find_role_id_in_tx(&mut tx, UserRole::Admin).await?;
    let user_id = repository::insert_user(
        &mut tx,
        admin_role_id,
        final_username.as_deref(),
        &email,
        &password_hash,
        &full_name,
        None,
        UserStatus::Active,
        Some(Utc::now()),
        false,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::USER_BOOTSTRAPPED, "user")
            .entity_id(Some(user_id))
            .metadata(json!({ "email": email, "role": "admin" })),
    )
    .await?;

    tx.commit().await?;
    Ok(Some(user_id))
}

/// Optional startup bootstrap: runs ONLY when `BOOTSTRAP_ADMIN_EMAIL` + `BOOTSTRAP_ADMIN_PASSWORD`
/// are configured AND zero administrator accounts currently exist in PostgreSQL.
pub async fn bootstrap_initial_admin_if_configured(
    pool: &DbPool,
    settings: &AuthSettings,
) -> AppResult<()> {
    let (Some(email), Some(password)) = (
        settings.bootstrap_admin_email.as_deref(),
        settings.bootstrap_admin_password.as_deref(),
    ) else {
        return Ok(());
    };

    if repository::count_any_admins(pool).await? > 0 {
        tracing::debug!("skipping initial admin bootstrap: administrator account already exists");
        return Ok(());
    }

    if let Some(admin_id) = bootstrap_admin(
        pool,
        email,
        password,
        &settings.bootstrap_admin_name,
        Some(&settings.bootstrap_admin_username),
    )
    .await?
    {
        tracing::info!(
            admin_id = %admin_id,
            email = %email.trim().to_ascii_lowercase(),
            "created initial administrator account via startup bootstrap"
        );
    }

    Ok(())
}
