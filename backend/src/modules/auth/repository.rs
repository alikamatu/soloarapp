use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::shared::AppResult;

use super::model::{ActiveSessionRow, AuthUserRow, UserRole, UserSessionRow, UserStatus};

/// Find a user by normalized email address or normalized username for login.
pub async fn find_user_for_login(
    pool: &DbPool,
    normalized_identifier: &str,
) -> AppResult<Option<AuthUserRow>> {
    let row = sqlx::query_as::<_, AuthUserRow>(
        r#"
        SELECT
            u.id,
            u.username,
            u.email,
            u.password_hash,
            u.full_name,
            u.company_name,
            r.name AS role_name,
            u.status,
            u.email_verified_at,
            u.must_change_password,
            u.last_login_at,
            u.created_at
        FROM users u
        INNER JOIN roles r ON r.id = u.role_id
        WHERE LOWER(u.email) = $1
           OR (u.username IS NOT NULL AND LOWER(u.username) = $1)
        LIMIT 1
        "#,
    )
    .bind(normalized_identifier)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

/// Find a user strictly by normalized email address (used for verification and password resets).
pub async fn find_user_by_email(
    pool: &DbPool,
    normalized_email: &str,
) -> AppResult<Option<AuthUserRow>> {
    let row = sqlx::query_as::<_, AuthUserRow>(
        r#"
        SELECT
            u.id,
            u.username,
            u.email,
            u.password_hash,
            u.full_name,
            u.company_name,
            r.name AS role_name,
            u.status,
            u.email_verified_at,
            u.must_change_password,
            u.last_login_at,
            u.created_at
        FROM users u
        INNER JOIN roles r ON r.id = u.role_id
        WHERE LOWER(u.email) = $1
        LIMIT 1
        "#,
    )
    .bind(normalized_email)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

/// Find a user by primary key (including password hash for password verification).
pub async fn find_user_by_id(pool: &DbPool, user_id: Uuid) -> AppResult<Option<AuthUserRow>> {
    let row = sqlx::query_as::<_, AuthUserRow>(
        r#"
        SELECT
            u.id,
            u.username,
            u.email,
            u.password_hash,
            u.full_name,
            u.company_name,
            r.name AS role_name,
            u.status,
            u.email_verified_at,
            u.must_change_password,
            u.last_login_at,
            u.created_at
        FROM users u
        INNER JOIN roles r ON r.id = u.role_id
        WHERE u.id = $1
        LIMIT 1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

/// Resolve an unexpired, non-revoked session along with its associated user and role.
pub async fn find_active_session_by_token_hash(
    pool: &DbPool,
    token_hash: &str,
) -> AppResult<Option<ActiveSessionRow>> {
    let row = sqlx::query_as::<_, ActiveSessionRow>(
        r#"
        SELECT
            s.id AS session_id,
            s.csrf_token_hash,
            u.id AS user_id,
            u.username,
            u.email,
            u.full_name,
            u.company_name,
            r.name AS role_name,
            u.status,
            u.email_verified_at,
            u.must_change_password,
            u.last_login_at,
            u.created_at
        FROM user_sessions s
        INNER JOIN users u ON u.id = s.user_id
        INNER JOIN roles r ON r.id = u.role_id
        WHERE s.token_hash = $1
          AND s.revoked_at IS NULL
          AND s.expires_at > NOW()
        LIMIT 1
        "#,
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

pub async fn create_session(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    token_hash: &str,
    csrf_token_hash: &str,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
    expires_at: DateTime<Utc>,
) -> AppResult<Uuid> {
    let session_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO user_sessions (
            user_id,
            token_hash,
            csrf_token_hash,
            ip_address,
            user_agent,
            expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(csrf_token_hash)
    .bind(ip_address)
    .bind(user_agent)
    .bind(expires_at)
    .fetch_one(&mut **tx)
    .await?;

    Ok(session_id)
}

pub async fn touch_last_login(tx: &mut DbTransaction<'_>, user_id: Uuid) -> AppResult<DateTime<Utc>> {
    let ts: DateTime<Utc> = sqlx::query_scalar(
        r#"
        UPDATE users
        SET last_login_at = NOW()
        WHERE id = $1
        RETURNING last_login_at
        "#,
    )
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await?;

    Ok(ts)
}

pub async fn revoke_session_by_id(tx: &mut DbTransaction<'_>, session_id: Uuid) -> AppResult<u64> {
    let result = sqlx::query(
        r#"
        UPDATE user_sessions
        SET revoked_at = NOW()
        WHERE id = $1 AND revoked_at IS NULL
        "#,
    )
    .bind(session_id)
    .execute(&mut **tx)
    .await?;

    Ok(result.rows_affected())
}

pub async fn revoke_all_user_sessions(tx: &mut DbTransaction<'_>, user_id: Uuid) -> AppResult<u64> {
    let result = sqlx::query(
        r#"
        UPDATE user_sessions
        SET revoked_at = NOW()
        WHERE user_id = $1 AND revoked_at IS NULL
        "#,
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;

    Ok(result.rows_affected())
}

pub async fn revoke_other_user_sessions(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    keep_session_id: Uuid,
) -> AppResult<u64> {
    let result = sqlx::query(
        r#"
        UPDATE user_sessions
        SET revoked_at = NOW()
        WHERE user_id = $1
          AND id <> $2
          AND revoked_at IS NULL
        "#,
    )
    .bind(user_id)
    .bind(keep_session_id)
    .execute(&mut **tx)
    .await?;

    Ok(result.rows_affected())
}

pub async fn email_exists_in_tx(
    tx: &mut DbTransaction<'_>,
    normalized_email: &str,
) -> AppResult<bool> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE LOWER(email) = $1)")
            .bind(normalized_email)
            .fetch_one(&mut **tx)
            .await?;

    Ok(exists)
}

pub async fn username_exists_in_tx(
    tx: &mut DbTransaction<'_>,
    normalized_username: &str,
) -> AppResult<bool> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE username IS NOT NULL AND LOWER(username) = $1)",
    )
    .bind(normalized_username)
    .fetch_one(&mut **tx)
    .await?;

    Ok(exists)
}

pub async fn find_role_id(tx: &mut DbTransaction<'_>, role: UserRole) -> AppResult<Uuid> {
    let role_id: Uuid = sqlx::query_scalar("SELECT id FROM roles WHERE name = $1")
        .bind(role.as_str())
        .fetch_one(&mut **tx)
        .await?;

    Ok(role_id)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_registered_customer(
    tx: &mut DbTransaction<'_>,
    role_id: Uuid,
    username: &str,
    email: &str,
    password_hash: &str,
    full_name: &str,
    company_name: Option<&str>,
    terms_accepted_at: DateTime<Utc>,
    privacy_policy_accepted_at: DateTime<Utc>,
) -> AppResult<AuthUserRow> {
    let row = sqlx::query_as::<_, AuthUserRow>(
        r#"
        INSERT INTO users (
            role_id,
            username,
            email,
            password_hash,
            full_name,
            company_name,
            status,
            email_verified_at,
            terms_accepted_at,
            privacy_policy_accepted_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, $8, $9)
        RETURNING
            id,
            username,
            email,
            password_hash,
            full_name,
            company_name,
            'customer'::TEXT AS role_name,
            status,
            email_verified_at,
            must_change_password,
            last_login_at,
            created_at
        "#,
    )
    .bind(role_id)
    .bind(username)
    .bind(email)
    .bind(password_hash)
    .bind(full_name)
    .bind(company_name)
    .bind(UserStatus::Pending.as_str())
    .bind(terms_accepted_at)
    .bind(privacy_policy_accepted_at)
    .fetch_one(&mut **tx)
    .await?;

    Ok(row)
}

pub async fn invalidate_unused_verification_tokens(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE email_verification_tokens
        SET verified_at = NOW()
        WHERE user_id = $1 AND verified_at IS NULL
        "#,
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn create_email_verification_token(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    token_hash: &str,
    expires_at: DateTime<Utc>,
) -> AppResult<Uuid> {
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO email_verification_tokens (user_id, token_hash, expires_at)
        VALUES ($1, $2, $3)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(expires_at)
    .fetch_one(&mut **tx)
    .await?;

    Ok(id)
}

/// Atomically consume a valid, unexpired email verification token and return the owning `user_id`.
pub async fn consume_email_verification_token(
    tx: &mut DbTransaction<'_>,
    token_hash: &str,
) -> AppResult<Option<Uuid>> {
    let user_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        UPDATE email_verification_tokens
        SET verified_at = NOW()
        WHERE token_hash = $1
          AND verified_at IS NULL
          AND expires_at > NOW()
        RETURNING user_id
        "#,
    )
    .bind(token_hash)
    .fetch_optional(&mut **tx)
    .await?;

    Ok(user_id)
}

/// Mark a non-suspended user's email as verified and activate `pending` accounts.
pub async fn mark_email_verified_and_activate(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
) -> AppResult<bool> {
    let result = sqlx::query(
        r#"
        UPDATE users
        SET
            email_verified_at = COALESCE(email_verified_at, NOW()),
            status = CASE WHEN status = 'pending' THEN 'active' ELSE status END
        WHERE id = $1
          AND status <> 'suspended'
        "#,
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn invalidate_unused_reset_tokens(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE password_reset_tokens
        SET used_at = NOW()
        WHERE user_id = $1 AND used_at IS NULL
        "#,
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn create_password_reset_token(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    token_hash: &str,
    expires_at: DateTime<Utc>,
) -> AppResult<Uuid> {
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO password_reset_tokens (user_id, token_hash, expires_at)
        VALUES ($1, $2, $3)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(expires_at)
    .fetch_one(&mut **tx)
    .await?;

    Ok(id)
}

/// Atomically consume a valid, unexpired password reset token and return the owning `user_id`.
pub async fn consume_password_reset_token(
    tx: &mut DbTransaction<'_>,
    token_hash: &str,
) -> AppResult<Option<Uuid>> {
    let user_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        UPDATE password_reset_tokens
        SET used_at = NOW()
        WHERE token_hash = $1
          AND used_at IS NULL
          AND expires_at > NOW()
        RETURNING user_id
        "#,
    )
    .bind(token_hash)
    .fetch_optional(&mut **tx)
    .await?;

    Ok(user_id)
}

/// Update a user's password hash. Never reactivates a `suspended` account.
pub async fn update_user_password(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    password_hash: &str,
    activate_if_pending: bool,
) -> AppResult<bool> {
    let result = if activate_if_pending {
        sqlx::query(
            r#"
            UPDATE users
            SET
                password_hash = $2,
                must_change_password = FALSE,
                email_verified_at = COALESCE(email_verified_at, NOW()),
                status = CASE WHEN status = 'pending' THEN 'active' ELSE status END
            WHERE id = $1
              AND status <> 'suspended'
            "#,
        )
        .bind(user_id)
        .bind(password_hash)
        .execute(&mut **tx)
        .await?
    } else {
        sqlx::query(
            r#"
            UPDATE users
            SET
                password_hash = $2,
                must_change_password = FALSE
            WHERE id = $1
              AND status = 'active'
            "#,
        )
        .bind(user_id)
        .bind(password_hash)
        .execute(&mut **tx)
        .await?
    };

    Ok(result.rows_affected() > 0)
}

/// Check whether a password reset token is currently unused, unexpired, and belongs to a non-suspended user.
pub async fn inspect_valid_password_reset_token(
    pool: &DbPool,
    token_hash: &str,
) -> AppResult<Option<DateTime<Utc>>> {
    let expires_at: Option<DateTime<Utc>> = sqlx::query_scalar(
        r#"
        SELECT t.expires_at
        FROM password_reset_tokens t
        INNER JOIN users u ON u.id = t.user_id
        WHERE t.token_hash = $1
          AND t.used_at IS NULL
          AND t.expires_at > NOW()
          AND u.status <> 'suspended'
        LIMIT 1
        "#,
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;

    Ok(expires_at)
}

/// List all non-revoked, unexpired sessions for `user_id`, newest first.
pub async fn list_active_sessions_for_user(
    pool: &DbPool,
    user_id: Uuid,
) -> AppResult<Vec<UserSessionRow>> {
    let rows = sqlx::query_as::<_, UserSessionRow>(
        r#"
        SELECT id, ip_address, user_agent, created_at, expires_at
        FROM user_sessions
        WHERE user_id = $1
          AND revoked_at IS NULL
          AND expires_at > NOW()
        ORDER BY created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

/// Revoke one specific active session belonging strictly to `user_id`.
pub async fn revoke_user_session_by_id(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    session_id: Uuid,
) -> AppResult<u64> {
    let result = sqlx::query(
        r#"
        UPDATE user_sessions
        SET revoked_at = NOW()
        WHERE id = $1
          AND user_id = $2
          AND revoked_at IS NULL
        "#,
    )
    .bind(session_id)
    .bind(user_id)
    .execute(&mut **tx)
    .await?;

    Ok(result.rows_affected())
}

pub async fn update_own_profile(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    full_name: &str,
    company_name: Option<&str>,
) -> AppResult<AuthUserRow> {
    let row = sqlx::query_as::<_, AuthUserRow>(
        r#"
        UPDATE users u
        SET
            full_name = $2,
            company_name = $3
        FROM roles r
        WHERE u.id = $1
          AND r.id = u.role_id
        RETURNING
            u.id,
            u.username,
            u.email,
            u.password_hash,
            u.full_name,
            u.company_name,
            r.name AS role_name,
            u.status,
            u.email_verified_at,
            u.must_change_password,
            u.last_login_at,
            u.created_at
        "#,
    )
    .bind(user_id)
    .bind(full_name)
    .bind(company_name)
    .fetch_one(&mut **tx)
    .await?;

    Ok(row)
}
