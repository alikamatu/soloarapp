use chrono::{DateTime, Utc};
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::config::database::DbPool;
use crate::shared::{AppResult, PaginationParams};

use super::model::{
    AuditCategoryCountRow, AuditLogRow, AuditSeverity, AuditSummaryStatsRow, CRITICAL_ACTIONS,
    WARNING_ACTIONS,
};

/// Parsed, sanitized filter specification for PostgreSQL queries on `audit_logs`.
#[derive(Debug, Clone, Default)]
pub struct AuditFilterSpec {
    pub search: Option<String>,
    pub category_prefixes: Vec<String>,
    pub action: Option<String>,
    pub severity: Option<AuditSeverity>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub actor_user_id: Option<Uuid>,
    pub actor_role: Option<String>,
    pub ip_address: Option<String>,
    pub request_id: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

const AUDIT_SELECT_CLAUSE: &str = r#"
    SELECT
        a.id,
        a.actor_user_id,
        COALESCE(NULLIF(u.username, ''), NULLIF(split_part(u.email, '@', 1), '')) AS actor_username,
        u.email AS actor_email,
        u.full_name AS actor_full_name,
        r.name AS actor_role,
        a.action,
        a.entity_type,
        a.entity_id,
        a.ip_address,
        a.user_agent,
        a.request_id,
        a.metadata,
        a.created_at
    FROM audit_logs a
    LEFT JOIN users u ON u.id = a.actor_user_id
    LEFT JOIN roles r ON r.id = u.role_id
"#;

fn push_critical_predicate(qb: &mut QueryBuilder<'_, Postgres>) {
    qb.push("(a.action = ANY(");
    let critical_vec: Vec<String> = CRITICAL_ACTIONS.iter().map(|s| (*s).to_string()).collect();
    qb.push_bind(critical_vec);
    qb.push(
        ") OR (a.action = 'user.status_updated' AND LOWER(COALESCE(a.metadata->>'new_status', a.metadata->>'status', '')) = 'suspended'))",
    );
}

fn push_warning_predicate(qb: &mut QueryBuilder<'_, Postgres>) {
    let warning_vec: Vec<String> = WARNING_ACTIONS.iter().map(|s| (*s).to_string()).collect();
    qb.push("(a.action = ANY(");
    qb.push_bind(warning_vec);
    qb.push(") AND NOT ");
    push_critical_predicate(qb);
    qb.push(")");
}

fn append_filters(qb: &mut QueryBuilder<'_, Postgres>, filter: &AuditFilterSpec) {
    qb.push(" WHERE TRUE");

    if let Some(search) = filter.search.as_deref() {
        let pattern = format!("%{search}%");
        qb.push(" AND (");
        qb.push("a.action ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR a.entity_type ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(a.entity_id::text, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(a.request_id, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(a.ip_address, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(u.username, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(u.email, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(u.full_name, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR a.metadata::text ILIKE ");
        qb.push_bind(pattern);
        qb.push(")");
    }

    if !filter.category_prefixes.is_empty() {
        qb.push(" AND (");
        for (idx, prefix) in filter.category_prefixes.iter().enumerate() {
            if idx > 0 {
                qb.push(" OR ");
            }
            qb.push("a.action LIKE ");
            qb.push_bind(format!("{prefix}%"));
        }
        qb.push(")");
    }

    if let Some(action) = filter.action.as_deref() {
        qb.push(" AND a.action = ");
        qb.push_bind(action.to_string());
    }

    if let Some(severity) = filter.severity {
        qb.push(" AND ");
        match severity {
            AuditSeverity::Critical => push_critical_predicate(qb),
            AuditSeverity::Warning => push_warning_predicate(qb),
            AuditSeverity::Info => {
                qb.push("(NOT ");
                push_critical_predicate(qb);
                qb.push(" AND NOT ");
                push_warning_predicate(qb);
                qb.push(")");
            }
        }
    }

    if let Some(entity_type) = filter.entity_type.as_deref() {
        qb.push(" AND a.entity_type = ");
        qb.push_bind(entity_type.to_string());
    }

    if let Some(entity_id) = filter.entity_id {
        qb.push(" AND a.entity_id = ");
        qb.push_bind(entity_id);
    }

    if let Some(actor_user_id) = filter.actor_user_id {
        qb.push(" AND a.actor_user_id = ");
        qb.push_bind(actor_user_id);
    }

    if let Some(actor_role) = filter.actor_role.as_deref() {
        if actor_role == "system" {
            qb.push(" AND a.actor_user_id IS NULL");
        } else {
            qb.push(" AND r.name = ");
            qb.push_bind(actor_role.to_string());
        }
    }

    if let Some(ip) = filter.ip_address.as_deref() {
        qb.push(" AND COALESCE(a.ip_address, '') ILIKE ");
        qb.push_bind(format!("{ip}%"));
    }

    if let Some(request_id) = filter.request_id.as_deref() {
        qb.push(" AND a.request_id = ");
        qb.push_bind(request_id.to_string());
    }

    if let Some(from) = filter.from {
        qb.push(" AND a.created_at >= ");
        qb.push_bind(from);
    }

    if let Some(to) = filter.to {
        qb.push(" AND a.created_at <= ");
        qb.push_bind(to);
    }
}

/// Paginated filtered audit log query returning `(rows, total_count)`.
pub async fn list_audit_logs(
    pool: &DbPool,
    filter: &AuditFilterSpec,
    pagination: PaginationParams,
) -> AppResult<(Vec<AuditLogRow>, u64)> {
    let mut count_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT COUNT(*)
        FROM audit_logs a
        LEFT JOIN users u ON u.id = a.actor_user_id
        LEFT JOIN roles r ON r.id = u.role_id
        "#,
    );
    append_filters(&mut count_qb, filter);

    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut list_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(AUDIT_SELECT_CLAUSE);
    append_filters(&mut list_qb, filter);
    list_qb.push(" ORDER BY a.created_at DESC, a.id DESC LIMIT ");
    list_qb.push_bind(pagination.limit());
    list_qb.push(" OFFSET ");
    list_qb.push_bind(pagination.offset());

    let rows: Vec<AuditLogRow> = list_qb.build_query_as().fetch_all(pool).await?;
    Ok((rows, u64::try_from(total.max(0)).unwrap_or(0)))
}

/// Fetch bounded matching audit records for CSV/Excel export (newest first, up to `max_rows`).
pub async fn list_audit_logs_for_export(
    pool: &DbPool,
    filter: &AuditFilterSpec,
    max_rows: i64,
) -> AppResult<Vec<AuditLogRow>> {
    let mut list_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(AUDIT_SELECT_CLAUSE);
    append_filters(&mut list_qb, filter);
    list_qb.push(" ORDER BY a.created_at DESC, a.id DESC LIMIT ");
    list_qb.push_bind(max_rows.clamp(1, 25_000));

    let rows: Vec<AuditLogRow> = list_qb.build_query_as().fetch_all(pool).await?;
    Ok(rows)
}

/// Fetch a single enriched audit log record by ID.
pub async fn find_audit_log_by_id(pool: &DbPool, id: Uuid) -> AppResult<Option<AuditLogRow>> {
    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(AUDIT_SELECT_CLAUSE);
    qb.push(" WHERE a.id = ");
    qb.push_bind(id);

    let row: Option<AuditLogRow> = qb.build_query_as().fetch_optional(pool).await?;
    Ok(row)
}

/// Fetch correlated audit events sharing the same `request_id`.
pub async fn list_events_by_request_id(
    pool: &DbPool,
    request_id: &str,
    limit: i64,
) -> AppResult<Vec<AuditLogRow>> {
    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(AUDIT_SELECT_CLAUSE);
    qb.push(" WHERE a.request_id = ");
    qb.push_bind(request_id.to_string());
    qb.push(" ORDER BY a.created_at ASC, a.id ASC LIMIT ");
    qb.push_bind(limit.clamp(1, 50));

    let rows: Vec<AuditLogRow> = qb.build_query_as().fetch_all(pool).await?;
    Ok(rows)
}

/// Fetch recent chronological audit events targeting the same `(entity_type, entity_id)`.
pub async fn list_events_by_entity(
    pool: &DbPool,
    entity_type: &str,
    entity_id: Uuid,
    limit: i64,
) -> AppResult<Vec<AuditLogRow>> {
    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(AUDIT_SELECT_CLAUSE);
    qb.push(" WHERE a.entity_type = ");
    qb.push_bind(entity_type.to_string());
    qb.push(" AND a.entity_id = ");
    qb.push_bind(entity_id);
    qb.push(" ORDER BY a.created_at DESC, a.id DESC LIMIT ");
    qb.push_bind(limit.clamp(1, 50));

    let rows: Vec<AuditLogRow> = qb.build_query_as().fetch_all(pool).await?;
    Ok(rows)
}

/// Aggregate KPI statistics for `/api/v1/audit-logs/summary`.
pub async fn fetch_summary_stats(pool: &DbPool) -> AppResult<AuditSummaryStatsRow> {
    let critical_vec: Vec<String> = CRITICAL_ACTIONS.iter().map(|s| (*s).to_string()).collect();
    let warning_vec: Vec<String> = WARNING_ACTIONS.iter().map(|s| (*s).to_string()).collect();

    let row = sqlx::query_as::<_, AuditSummaryStatsRow>(
        r#"
        SELECT
            COUNT(*)::BIGINT AS total_events,
            COUNT(*) FILTER (WHERE created_at >= NOW() - INTERVAL '24 hours')::BIGINT AS events_last_24h,
            COUNT(*) FILTER (WHERE created_at >= NOW() - INTERVAL '7 days')::BIGINT AS events_last_7d,
            COUNT(*) FILTER (
                WHERE created_at >= NOW() - INTERVAL '24 hours'
                  AND (
                      action = ANY($1)
                      OR (
                          action = 'user.status_updated'
                          AND LOWER(COALESCE(metadata->>'new_status', metadata->>'status', '')) = 'suspended'
                      )
                  )
            )::BIGINT AS security_alerts_24h,
            COUNT(*) FILTER (
                WHERE created_at >= NOW() - INTERVAL '24 hours'
                  AND (action = ANY($1) OR action = ANY($2))
            )::BIGINT AS high_impact_events_24h,
            COUNT(DISTINCT actor_user_id) FILTER (
                WHERE created_at >= NOW() - INTERVAL '24 hours'
                  AND actor_user_id IS NOT NULL
            )::BIGINT AS unique_actors_24h,
            MIN(created_at) AS oldest_event_at,
            MAX(created_at) AS newest_event_at
        FROM audit_logs
        "#,
    )
    .bind(critical_vec)
    .bind(warning_vec)
    .fetch_one(pool)
    .await?;

    Ok(row)
}

/// Group audit row counts by action prefix category.
pub async fn fetch_category_counts(pool: &DbPool) -> AppResult<Vec<AuditCategoryCountRow>> {
    let rows = sqlx::query_as::<_, AuditCategoryCountRow>(
        r#"
        SELECT
            LOWER(split_part(action, '.', 1)) AS category,
            COUNT(*)::BIGINT AS count
        FROM audit_logs
        GROUP BY LOWER(split_part(action, '.', 1))
        ORDER BY count DESC, category ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

/// Distinct action values currently recorded in `audit_logs`.
pub async fn fetch_distinct_actions(pool: &DbPool) -> AppResult<Vec<String>> {
    let rows: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT DISTINCT action
        FROM audit_logs
        ORDER BY action ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

/// Distinct entity types currently recorded in `audit_logs`.
pub async fn fetch_distinct_entity_types(pool: &DbPool) -> AppResult<Vec<String>> {
    let rows: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT DISTINCT entity_type
        FROM audit_logs
        ORDER BY entity_type ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows)
}
