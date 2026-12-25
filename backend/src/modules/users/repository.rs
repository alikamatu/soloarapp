use chrono::{DateTime, Utc};
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::modules::auth::{UserRole, UserStatus};
use crate::shared::{AppResult, PaginationParams};

use super::dto::{ListUsersQuery, SortDir, UserSortBy};
use super::model::{UserRow, UserStatsRow};

/// Offline bidders are managed as bidders, not as accounts.
const NOT_OFFLINE: &str = " AND NOT EXISTS (SELECT 1 FROM bidder_profiles bp WHERE bp.customer_id = u.id AND bp.is_offline)";

const USER_SELECT_COLUMNS: &str = r#"
    u.id,
    u.username,
    u.email,
    u.full_name,
    u.company_name,
    r.name AS role_name,
    u.status,
    u.status_reason,
    u.status_changed_at,
    (
        SELECT actor.email
        FROM users actor
        WHERE actor.id = u.status_changed_by
    ) AS status_changed_by_email,
    u.must_change_password,
    u.email_verified_at,
    u.terms_accepted_at,
    u.privacy_policy_accepted_at,
    u.last_login_at,
    u.created_at,
    u.updated_at,
    (
        SELECT COUNT(*)::BIGINT
        FROM user_sessions s
        WHERE s.user_id = u.id
          AND s.revoked_at IS NULL
          AND s.expires_at > NOW()
    ) AS active_session_count
"#;

fn escape_like_pattern(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            other => escaped.push(other),
        }
    }
    escaped
}

fn push_filters(qb: &mut QueryBuilder<'_, Postgres>, query: &ListUsersQuery) {
    qb.push(NOT_OFFLINE);
    if let Some(role) = query.role {
        qb.push(" AND r.name = ");
        qb.push_bind(role.as_str().to_string());
    }
    if let Some(status) = query.status {
        qb.push(" AND u.status = ");
        qb.push_bind(status.as_str().to_string());
    }
    if let Some(raw_search) = query.search.as_deref() {
        let trimmed = raw_search.trim();
        if !trimmed.is_empty() {
            let pattern = format!("%{}%", escape_like_pattern(trimmed));
            qb.push(" AND (u.email ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR u.full_name ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR COALESCE(u.company_name, '') ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR COALESCE(u.username, '') ILIKE ");
            qb.push_bind(pattern);
            qb.push(r" ESCAPE '\')");
        }
    }
}

pub async fn list_users(
    pool: &DbPool,
    query: &ListUsersQuery,
    pagination: &PaginationParams,
) -> AppResult<(Vec<UserRow>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new(
        "SELECT COUNT(*)::BIGINT FROM users u INNER JOIN roles r ON r.id = u.role_id WHERE 1 = 1",
    );
    push_filters(&mut count_qb, query);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new("SELECT ");
    data_qb.push(USER_SELECT_COLUMNS);
    data_qb.push(" FROM users u INNER JOIN roles r ON r.id = u.role_id WHERE 1 = 1");
    push_filters(&mut data_qb, query);

    let sort_col = match query.sort_by.unwrap_or_default() {
        UserSortBy::CreatedAt => "u.created_at",
        UserSortBy::FullName => "LOWER(u.full_name)",
        UserSortBy::Email => "LOWER(u.email)",
        UserSortBy::LastLoginAt => "u.last_login_at",
    };
    let sort_dir = match query.sort_dir.unwrap_or_default() {
        SortDir::Asc => "ASC NULLS LAST",
        SortDir::Desc => "DESC NULLS LAST",
    };

    data_qb.push(" ORDER BY ");
    data_qb.push(sort_col);
    data_qb.push(" ");
    data_qb.push(sort_dir);
    data_qb.push(", u.id DESC LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows: Vec<UserRow> = data_qb.build_query_as().fetch_all(pool).await?;

    Ok((rows, u64::try_from(total.max(0)).unwrap_or(0)))
}

pub async fn fetch_user_stats(pool: &DbPool) -> AppResult<UserStatsRow> {
    let row = sqlx::query_as::<_, UserStatsRow>(&format!(
        r#"
        SELECT
            COUNT(*)::BIGINT AS total,
            COUNT(*) FILTER (WHERE u.status = 'active')::BIGINT AS active,
            COUNT(*) FILTER (WHERE u.status = 'suspended')::BIGINT AS suspended,
            COUNT(*) FILTER (WHERE u.status = 'pending')::BIGINT AS pending,
            COUNT(*) FILTER (WHERE r.name = 'admin')::BIGINT AS admins,
            COUNT(*) FILTER (WHERE r.name = 'customer')::BIGINT AS customers
        FROM users u
        INNER JOIN roles r ON r.id = u.role_id
        WHERE 1 = 1 {NOT_OFFLINE}
        "#,
    ))
    .fetch_one(pool)
    .await?;

    Ok(row)
}

pub async fn find_user_by_id(pool: &DbPool, user_id: Uuid) -> AppResult<Option<UserRow>> {
    let sql = format!(
        "SELECT {USER_SELECT_COLUMNS} FROM users u INNER JOIN roles r ON r.id = u.role_id WHERE u.id = $1 LIMIT 1"
    );
    let row = sqlx::query_as::<_, UserRow>(&sql)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

pub async fn find_user_by_id_in_tx(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
) -> AppResult<Option<UserRow>> {
    let sql = format!(
        "SELECT {USER_SELECT_COLUMNS} FROM users u INNER JOIN roles r ON r.id = u.role_id WHERE u.id = $1 FOR UPDATE OF u"
    );
    let row = sqlx::query_as::<_, UserRow>(&sql)
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(row)
}

pub async fn count_active_admins_in_tx(tx: &mut DbTransaction<'_>) -> AppResult<i64> {
    let count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM users u
        INNER JOIN roles r ON r.id = u.role_id
        WHERE r.name = 'admin' AND u.status = 'active'
        "#,
    )
    .fetch_one(&mut **tx)
    .await?;

    Ok(count)
}

pub async fn count_any_admins(pool: &DbPool) -> AppResult<i64> {
    let count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM users u
        INNER JOIN roles r ON r.id = u.role_id
        WHERE r.name = 'admin'
        "#,
    )
    .fetch_one(pool)
    .await?;

    Ok(count)
}

pub async fn email_exists_for_other_user(
    tx: &mut DbTransaction<'_>,
    normalized_email: &str,
    exclude_user_id: Uuid,
) -> AppResult<bool> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE LOWER(email) = $1 AND id <> $2)",
    )
    .bind(normalized_email)
    .bind(exclude_user_id)
    .fetch_one(&mut **tx)
    .await?;

    Ok(exists)
}

pub async fn username_exists_for_other_user(
    tx: &mut DbTransaction<'_>,
    normalized_username: &str,
    exclude_user_id: Uuid,
) -> AppResult<bool> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE username IS NOT NULL AND LOWER(username) = $1 AND id <> $2)",
    )
    .bind(normalized_username)
    .bind(exclude_user_id)
    .fetch_one(&mut **tx)
    .await?;

    Ok(exists)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_user(
    tx: &mut DbTransaction<'_>,
    role_id: Uuid,
    username: Option<&str>,
    email: &str,
    password_hash: &str,
    full_name: &str,
    company_name: Option<&str>,
    status: UserStatus,
    email_verified_at: Option<DateTime<Utc>>,
    must_change_password: bool,
) -> AppResult<Uuid> {
    let id: Uuid = sqlx::query_scalar(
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
            must_change_password
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING id
        "#,
    )
    .bind(role_id)
    .bind(username)
    .bind(email)
    .bind(password_hash)
    .bind(full_name)
    .bind(company_name)
    .bind(status.as_str())
    .bind(email_verified_at)
    .bind(must_change_password)
    .fetch_one(&mut **tx)
    .await?;

    Ok(id)
}

#[allow(clippy::too_many_arguments)]
pub async fn update_user(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    role_id: Uuid,
    username: Option<&str>,
    email: &str,
    full_name: &str,
    company_name: Option<&str>,
    password_hash: Option<&str>,
    must_change_password: bool,
) -> AppResult<()> {
    if let Some(hash) = password_hash {
        sqlx::query(
            r#"
            UPDATE users
            SET
                role_id = $2,
                username = $3,
                email = $4,
                full_name = $5,
                company_name = $6,
                password_hash = $7,
                must_change_password = $8
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .bind(role_id)
        .bind(username)
        .bind(email)
        .bind(full_name)
        .bind(company_name)
        .bind(hash)
        .bind(must_change_password)
        .execute(&mut **tx)
        .await?;
    } else {
        sqlx::query(
            r#"
            UPDATE users
            SET
                role_id = $2,
                username = $3,
                email = $4,
                full_name = $5,
                company_name = $6,
                must_change_password = $7
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .bind(role_id)
        .bind(username)
        .bind(email)
        .bind(full_name)
        .bind(company_name)
        .bind(must_change_password)
        .execute(&mut **tx)
        .await?;
    }

    Ok(())
}

pub async fn update_user_status(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    status: UserStatus,
    reason: Option<&str>,
    changed_by: Uuid,
) -> AppResult<()> {
    match status {
        UserStatus::Active => {
            sqlx::query(
                r#"
                UPDATE users
                SET
                    status = $2,
                    status_reason = $3,
                    status_changed_at = NOW(),
                    status_changed_by = $4,
                    email_verified_at = COALESCE(email_verified_at, NOW())
                WHERE id = $1
                "#,
            )
            .bind(user_id)
            .bind(status.as_str())
            .bind(reason)
            .bind(changed_by)
            .execute(&mut **tx)
            .await?;
        }
        UserStatus::Suspended => {
            sqlx::query(
                r#"
                UPDATE users
                SET
                    status = $2,
                    status_reason = $3,
                    status_changed_at = NOW(),
                    status_changed_by = $4
                WHERE id = $1
                "#,
            )
            .bind(user_id)
            .bind(status.as_str())
            .bind(reason)
            .bind(changed_by)
            .execute(&mut **tx)
            .await?;
        }
        UserStatus::Pending => {
            sqlx::query(
                r#"
                UPDATE users
                SET
                    status = $2,
                    status_reason = $3,
                    status_changed_at = NOW(),
                    status_changed_by = $4,
                    email_verified_at = NULL
                WHERE id = $1
                "#,
            )
            .bind(user_id)
            .bind(status.as_str())
            .bind(reason)
            .bind(changed_by)
            .execute(&mut **tx)
            .await?;
        }
    }

    Ok(())
}

pub async fn find_role_id_in_tx(tx: &mut DbTransaction<'_>, role: UserRole) -> AppResult<Uuid> {
    let role_id: Uuid = sqlx::query_scalar("SELECT id FROM roles WHERE name = $1")
        .bind(role.as_str())
        .fetch_one(&mut **tx)
        .await?;
    Ok(role_id)
}
