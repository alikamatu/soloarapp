use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::str::FromStr;

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database::{DbPool, DbTransaction};
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::modules::exports::generator::{
    generate_csv_bytes, generate_xlsx_workbook, ExportSheetPayload,
};
use crate::modules::exports::ExportFileFormat;
use crate::modules::imports::dto::DownloadFilePayload;
use crate::shared::{AppError, AppResult, FieldError, PaginationMeta, PaginationParams};

use super::dto::{
    AuditCategoryCountResponse, AuditLogDetailResponse, AuditLogResponse, AuditSummaryResponse,
    ExportAuditLogsQuery, ListAuditLogsQuery,
};
use super::model::{classify_severity, AuditCategory, AuditLogRow, AuditSeverity};
use super::repository::{self, AuditFilterSpec};

const MAX_AUDIT_EXPORT_ROWS: i64 = 25_000;

pub mod actions {
    pub const AUTH_LOGIN_SUCCEEDED: &str = "auth.login_succeeded";
    pub const AUTH_LOGIN_FAILED: &str = "auth.login_failed";
    pub const AUTH_LOGOUT: &str = "auth.logout";
    pub const AUTH_CUSTOMER_REGISTERED: &str = "auth.customer_registered";
    pub const AUTH_EMAIL_VERIFIED: &str = "auth.email_verified";
    pub const AUTH_VERIFICATION_RESENT: &str = "auth.verification_resent";
    pub const AUTH_PASSWORD_CHANGED: &str = "auth.password_changed";
    pub const AUTH_PASSWORD_RESET_REQUESTED: &str = "auth.password_reset_requested";
    pub const AUTH_PASSWORD_RESET_COMPLETED: &str = "auth.password_reset_completed";

    pub const SECURITY_RATE_LIMITED: &str = "security.rate_limited";
    pub const SECURITY_CSRF_REJECTED: &str = "security.csrf_rejected";
    pub const SECURITY_ACCESS_DENIED: &str = "security.access_denied";

    pub const USER_CREATED: &str = "user.created";
    pub const USER_BOOTSTRAPPED: &str = "user.bootstrapped";
    pub const USER_UPDATED: &str = "user.updated";
    pub const USER_PROFILE_UPDATED: &str = "user.profile_updated";
    pub const USER_STATUS_UPDATED: &str = "user.status_updated";
    pub const USER_BULK_STATUS_UPDATED: &str = "user.bulk_status_updated";
    pub const USER_SESSIONS_REVOKED: &str = "user.sessions_revoked";
    pub const USER_SESSION_REVOKED: &str = "user.session_revoked";
    pub const USER_PASSWORD_RESET_SENT: &str = "user.password_reset_sent";
    pub const USER_VERIFICATION_SENT: &str = "user.verification_sent";

    pub const AUCTION_CREATED: &str = "auction.created";
    pub const AUCTION_UPDATED: &str = "auction.updated";
    pub const AUCTION_DELETED: &str = "auction.deleted";
    pub const AUCTION_PUBLISHED: &str = "auction.published";
    pub const AUCTION_CLOSED: &str = "auction.closed";
    pub const AUCTION_ARCHIVED: &str = "auction.archived";
    pub const AUCTION_ACCESS_UPDATED: &str = "auction.access_updated";

    pub const BATCH_CREATED: &str = "batch.created";
    pub const BATCH_UPDATED: &str = "batch.updated";
    pub const BATCH_DELETED: &str = "batch.deleted";
    pub const BATCH_PUBLISHED: &str = "batch.published";
    pub const BATCH_CLOSED: &str = "batch.closed";

    pub const IMPORT_UPLOADED: &str = "import.uploaded";
    pub const IMPORT_EDITED: &str = "import.edited";
    pub const IMPORT_MAPPING_UPDATED: &str = "import.mapping_updated";
    pub const IMPORT_REVALIDATED: &str = "import.revalidated";
    pub const IMPORT_RESET: &str = "import.reset";
    pub const IMPORT_CONFIRMED: &str = "import.confirmed";
    pub const IMPORT_EXPORTED: &str = "import.exported";
    pub const IMPORT_ORIGINAL_DOWNLOADED: &str = "import.original_downloaded";
    pub const IMPORT_ERRORS_EXPORTED: &str = "import.errors_exported";
    pub const IMPORT_DELETED: &str = "import.deleted";
    pub const IMPORT_MAPPING_TEMPLATE_CREATED: &str = "import.mapping_template_created";
    pub const IMPORT_MAPPING_TEMPLATE_DELETED: &str = "import.mapping_template_deleted";

    pub const INVENTORY_ITEM_UPDATED: &str = "inventory.item_updated";

    pub const BID_SUBMITTED: &str = "bid.submitted";
    pub const BID_BULK_SUBMITTED: &str = "bid.bulk_submitted";
    pub const BID_REVISED: &str = "bid.revised";
    pub const BID_WITHDRAWN: &str = "bid.withdrawn";
    pub const BID_PRICES_IMPORTED: &str = "bid.prices_imported";
    pub const BID_FILE_DOWNLOADED: &str = "bid.file_downloaded";
    pub const BID_CUSTOMER_FILE_DOWNLOADED: &str = "bid.customer_file_downloaded";
    pub const BID_TIE_OVERRIDDEN: &str = "bid.tie_overridden";
    pub const BID_DEDUCTIONS_UPDATED: &str = "bid.deductions_updated";
    pub const BID_DEDUCTIONS_CLEARED: &str = "bid.deductions_cleared";
    pub const BID_SUBMISSION_PRICE_EDITED: &str = "bid.submission_price_edited";
    pub const BID_OFFLINE_UPLOADED: &str = "bid.offline_uploaded";
    pub const BID_ADMIN_EDITED: &str = "bid.admin_edited";
    pub const BID_ADMIN_REMOVED: &str = "bid.admin_removed";
    pub const BIDDER_CREATED: &str = "user.offline_bidder_created";
    pub const BIDDER_UPDATED: &str = "user.bidder_updated";

    pub const PRICING_THRESHOLDS_UPDATED: &str = "pricing.thresholds_updated";
    pub const PRICING_PROFILES_RECALCULATED: &str = "pricing.profiles_recalculated";
    pub const PRICING_OBSERVATION_EXCLUDED: &str = "pricing.observation_excluded";

    pub const EXPORT_CREATED: &str = "export.created";
    pub const EXPORT_DOWNLOADED: &str = "export.downloaded";
    pub const EXPORT_SNAPSHOT_DOWNLOADED: &str = "export.snapshot_downloaded";
    pub const EXPORT_SETTINGS_UPDATED: &str = "export.settings_updated";

    pub const RESULTS_WON_MATCHED: &str = "results.won_matched";
    pub const RESULTS_OUTCOME_EDITED: &str = "results.outcome_edited";
    pub const RESULTS_SALE_DETAILS_UPDATED: &str = "results.sale_details_updated";
    pub const RESULTS_AWARD_INVOICE_DOWNLOADED: &str = "results.award_invoice_downloaded";
    pub const RESULTS_WINNER_EXPORTED: &str = "results.winner_exported";
    pub const RESULTS_CUSTOMER_HISTORY_EXPORTED: &str = "results.customer_history_exported";

    pub const AUDIT_EXPORTED: &str = "audit.exported";

    /// Complete catalog of registered platform audit action codes.
    pub const ALL: &[&str] = &[
        AUTH_LOGIN_SUCCEEDED,
        AUTH_LOGIN_FAILED,
        AUTH_LOGOUT,
        AUTH_CUSTOMER_REGISTERED,
        AUTH_EMAIL_VERIFIED,
        AUTH_VERIFICATION_RESENT,
        AUTH_PASSWORD_CHANGED,
        AUTH_PASSWORD_RESET_REQUESTED,
        AUTH_PASSWORD_RESET_COMPLETED,
        SECURITY_RATE_LIMITED,
        SECURITY_CSRF_REJECTED,
        SECURITY_ACCESS_DENIED,
        USER_CREATED,
        USER_BOOTSTRAPPED,
        USER_UPDATED,
        USER_PROFILE_UPDATED,
        USER_STATUS_UPDATED,
        USER_BULK_STATUS_UPDATED,
        USER_SESSIONS_REVOKED,
        USER_SESSION_REVOKED,
        USER_PASSWORD_RESET_SENT,
        USER_VERIFICATION_SENT,
        AUCTION_CREATED,
        AUCTION_UPDATED,
        AUCTION_DELETED,
        AUCTION_PUBLISHED,
        AUCTION_CLOSED,
        AUCTION_ARCHIVED,
        AUCTION_ACCESS_UPDATED,
        BATCH_CREATED,
        BATCH_UPDATED,
        BATCH_DELETED,
        BATCH_PUBLISHED,
        BATCH_CLOSED,
        IMPORT_UPLOADED,
        IMPORT_EDITED,
        IMPORT_MAPPING_UPDATED,
        IMPORT_REVALIDATED,
        IMPORT_RESET,
        IMPORT_CONFIRMED,
        IMPORT_EXPORTED,
        IMPORT_ORIGINAL_DOWNLOADED,
        IMPORT_ERRORS_EXPORTED,
        IMPORT_DELETED,
        IMPORT_MAPPING_TEMPLATE_CREATED,
        IMPORT_MAPPING_TEMPLATE_DELETED,
        INVENTORY_ITEM_UPDATED,
        BID_SUBMITTED,
        BID_BULK_SUBMITTED,
        BID_REVISED,
        BID_WITHDRAWN,
        BID_PRICES_IMPORTED,
        BID_FILE_DOWNLOADED,
        BID_CUSTOMER_FILE_DOWNLOADED,
        BID_TIE_OVERRIDDEN,
        BID_DEDUCTIONS_UPDATED,
        BID_DEDUCTIONS_CLEARED,
        BID_SUBMISSION_PRICE_EDITED,
        BID_OFFLINE_UPLOADED,
        BID_ADMIN_EDITED,
        BID_ADMIN_REMOVED,
        BIDDER_CREATED,
        BIDDER_UPDATED,
        PRICING_THRESHOLDS_UPDATED,
        PRICING_PROFILES_RECALCULATED,
        PRICING_OBSERVATION_EXCLUDED,
        EXPORT_CREATED,
        EXPORT_DOWNLOADED,
        EXPORT_SNAPSHOT_DOWNLOADED,
        EXPORT_SETTINGS_UPDATED,
        RESULTS_WON_MATCHED,
        RESULTS_OUTCOME_EDITED,
        RESULTS_SALE_DETAILS_UPDATED,
        RESULTS_AWARD_INVOICE_DOWNLOADED,
        RESULTS_WINNER_EXPORTED,
        RESULTS_CUSTOMER_HISTORY_EXPORTED,
        AUDIT_EXPORTED,
    ];
}

/// Immutable audit record joined with optional actor email/name for account activity views.
#[derive(Debug, Clone, FromRow)]
pub struct UserActivityRow {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub actor_email: Option<String>,
    pub actor_full_name: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub metadata: Value,
    pub created_at: DateTime<Utc>,
}

/// Immutable audit log payload recorded on security and administrative operations.
#[derive(Debug, Clone)]
pub struct AuditEvent {
    pub actor_user_id: Option<Uuid>,
    pub action: &'static str,
    pub entity_type: &'static str,
    pub entity_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub request_id: Option<String>,
    pub metadata: Value,
}

impl AuditEvent {
    pub fn new(action: &'static str, entity_type: &'static str) -> Self {
        Self {
            actor_user_id: None,
            action,
            entity_type,
            entity_id: None,
            ip_address: None,
            user_agent: None,
            request_id: None,
            metadata: Value::Object(serde_json::Map::new()),
        }
    }

    pub fn actor(mut self, user_id: Option<Uuid>) -> Self {
        self.actor_user_id = user_id;
        self
    }

    pub fn entity_id(mut self, id: Option<Uuid>) -> Self {
        self.entity_id = id;
        self
    }

    pub fn request_context(
        mut self,
        ip_address: Option<String>,
        user_agent: Option<String>,
        request_id: Option<String>,
    ) -> Self {
        self.ip_address = ip_address;
        self.user_agent = user_agent;
        self.request_id = request_id;
        self
    }

    pub fn metadata(mut self, metadata: Value) -> Self {
        self.metadata = metadata;
        self
    }
}

/// Append an immutable entry into `audit_logs` using the shared connection pool.
pub async fn record(pool: &DbPool, event: AuditEvent) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO audit_logs (
            actor_user_id,
            action,
            entity_type,
            entity_id,
            ip_address,
            user_agent,
            request_id,
            metadata
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(event.actor_user_id)
    .bind(event.action)
    .bind(event.entity_type)
    .bind(event.entity_id)
    .bind(event.ip_address)
    .bind(event.user_agent)
    .bind(event.request_id)
    .bind(event.metadata)
    .execute(pool)
    .await?;

    Ok(())
}

/// Append an immutable entry into `audit_logs` atomically within an active transaction.
pub async fn record_in_tx(tx: &mut DbTransaction<'_>, event: AuditEvent) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO audit_logs (
            actor_user_id,
            action,
            entity_type,
            entity_id,
            ip_address,
            user_agent,
            request_id,
            metadata
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(event.actor_user_id)
    .bind(event.action)
    .bind(event.entity_type)
    .bind(event.entity_id)
    .bind(event.ip_address)
    .bind(event.user_agent)
    .bind(event.request_id)
    .bind(event.metadata)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

/// Fetch recent immutable audit trail entries involving `user_id` (as actor or target entity).
pub async fn list_user_activity(
    pool: &DbPool,
    user_id: Uuid,
    limit: i64,
) -> AppResult<Vec<UserActivityRow>> {
    let clamped_limit = limit.clamp(1, 50);
    let rows = sqlx::query_as::<_, UserActivityRow>(
        r#"
        SELECT
            a.id,
            a.actor_user_id,
            u.email AS actor_email,
            u.full_name AS actor_full_name,
            a.action,
            a.entity_type,
            a.entity_id,
            a.ip_address,
            a.user_agent,
            a.metadata,
            a.created_at
        FROM audit_logs a
        LEFT JOIN users u ON u.id = a.actor_user_id
        WHERE a.entity_id = $1
           OR a.actor_user_id = $1
        ORDER BY a.created_at DESC
        LIMIT $2
        "#,
    )
    .bind(user_id)
    .bind(clamped_limit)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

/// Fetch the most recent immutable platform audit entries for the administrator dashboard.
pub async fn list_recent_activity(pool: &DbPool, limit: i64) -> AppResult<Vec<UserActivityRow>> {
    let clamped_limit = limit.clamp(1, 30);
    let rows = sqlx::query_as::<_, UserActivityRow>(
        r#"
        SELECT
            a.id,
            a.actor_user_id,
            u.email AS actor_email,
            u.full_name AS actor_full_name,
            a.action,
            a.entity_type,
            a.entity_id,
            a.ip_address,
            a.user_agent,
            a.metadata,
            a.created_at
        FROM audit_logs a
        LEFT JOIN users u ON u.id = a.actor_user_id
        ORDER BY a.created_at DESC
        LIMIT $1
        "#,
    )
    .bind(clamped_limit)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

fn sanitize_filter_token(raw: Option<&str>, max_len: usize) -> Option<String> {
    raw.map(|s| {
        s.chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .chars()
            .take(max_len)
            .collect::<String>()
    })
    .filter(|s| !s.is_empty())
}

fn parse_date_bound(field: &str, raw: &str, end_of_day: bool) -> Result<DateTime<Utc>, FieldError> {
    let trimmed = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(dt.with_timezone(&Utc));
    }
    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        let naive = if end_of_day {
            date.and_hms_micro_opt(23, 59, 59, 999_999)
        } else {
            date.and_hms_opt(0, 0, 0)
        }
        .expect("valid calendar time");
        return Ok(Utc.from_utc_datetime(&naive));
    }

    Err(FieldError::with_code(
        field,
        "INVALID_DATE",
        "Provide a valid ISO-8601 timestamp or YYYY-MM-DD date",
    ))
}

fn parse_category_prefixes(raw: &str) -> Result<Vec<String>, FieldError> {
    let normalized = raw.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "" | "all" => Ok(Vec::new()),
        "auth_security" => Ok(vec!["auth.".to_string(), "security.".to_string()]),
        "auction_batch" => Ok(vec!["auction.".to_string(), "batch.".to_string()]),
        "import_inventory" => Ok(vec!["import.".to_string(), "inventory.".to_string()]),
        other => match AuditCategory::from_str(other) {
            Ok(cat) => Ok(cat
                .action_prefixes()
                .iter()
                .map(|p| (*p).to_string())
                .collect()),
            Err(_) => Err(FieldError::with_code(
                "category",
                "INVALID_CATEGORY",
                "Unsupported audit log category filter",
            )),
        },
    }
}

fn build_filter_spec(query: &ListAuditLogsQuery) -> AppResult<AuditFilterSpec> {
    let mut errors = Vec::new();

    let category_prefixes = match query.category.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match parse_category_prefixes(raw) {
            Ok(prefixes) => prefixes,
            Err(err) => {
                errors.push(err);
                Vec::new()
            }
        },
        None => Vec::new(),
    };

    let severity = match query.severity.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) if raw.eq_ignore_ascii_case("all") => None,
        Some(raw) => match AuditSeverity::from_str(raw) {
            Ok(sev) => Some(sev),
            Err(_) => {
                errors.push(FieldError::with_code(
                    "severity",
                    "INVALID_SEVERITY",
                    "Severity must be one of: all, info, warning, critical",
                ));
                None
            }
        },
        None => None,
    };

    let actor_role = match query
        .actor_role
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) if raw.eq_ignore_ascii_case("all") => None,
        Some(raw) => {
            let lower = raw.to_ascii_lowercase();
            if matches!(lower.as_str(), "admin" | "customer" | "system") {
                Some(lower)
            } else {
                errors.push(FieldError::with_code(
                    "actor_role",
                    "INVALID_ACTOR_ROLE",
                    "Actor role must be one of: all, admin, customer, system",
                ));
                None
            }
        }
        None => None,
    };

    let from = match query.from.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match parse_date_bound("from", raw, false) {
            Ok(dt) => Some(dt),
            Err(err) => {
                errors.push(err);
                None
            }
        },
        None => None,
    };

    let to = match query.to.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match parse_date_bound("to", raw, true) {
            Ok(dt) => Some(dt),
            Err(err) => {
                errors.push(err);
                None
            }
        },
        None => None,
    };

    if let (Some(f), Some(t)) = (from, to) {
        if f > t {
            errors.push(FieldError::with_code(
                "to",
                "INVALID_DATE_RANGE",
                "End date must be on or after start date",
            ));
        }
    }

    if !errors.is_empty() {
        return Err(AppError::validation_fields(
            "One or more audit log filter parameters are invalid",
            errors,
        ));
    }

    Ok(AuditFilterSpec {
        search: sanitize_filter_token(query.search.as_deref(), 200),
        category_prefixes,
        action: sanitize_filter_token(query.action.as_deref(), 100),
        severity,
        entity_type: sanitize_filter_token(query.entity_type.as_deref(), 64),
        entity_id: query.entity_id,
        actor_user_id: query.actor_user_id,
        actor_role,
        ip_address: sanitize_filter_token(query.ip_address.as_deref(), 64),
        request_id: sanitize_filter_token(query.request_id.as_deref(), 128),
        from,
        to,
    })
}

fn row_to_response(row: AuditLogRow) -> AuditLogResponse {
    let category = AuditCategory::from_action(&row.action);
    let severity = classify_severity(&row.action, &row.metadata);
    let actor_role = match (&row.actor_user_id, row.actor_role.as_deref()) {
        (None, _) => "system".to_string(),
        (Some(_), Some(role)) => role.to_string(),
        (Some(_), None) => "unknown".to_string(),
    };

    AuditLogResponse {
        id: row.id,
        actor_user_id: row.actor_user_id,
        actor_username: row.actor_username,
        actor_email: row.actor_email,
        actor_full_name: row.actor_full_name,
        actor_role,
        category,
        severity,
        action: row.action,
        entity_type: row.entity_type,
        entity_id: row.entity_id,
        ip_address: row.ip_address,
        user_agent: row.user_agent,
        request_id: row.request_id,
        metadata: row.metadata,
        created_at: row.created_at,
    }
}

/// Paginated, multi-faceted forensic audit log query (admin only).
pub async fn list_audit_logs(
    state: &AppState,
    query: ListAuditLogsQuery,
) -> AppResult<(Vec<AuditLogResponse>, PaginationMeta)> {
    let filter = build_filter_spec(&query)?;
    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(25)),
    };

    let (rows, total) =
        repository::list_audit_logs(&state.db, &filter, pagination.clone()).await?;
    let items = rows.into_iter().map(row_to_response).collect();
    let meta = PaginationMeta::new(pagination.page(), pagination.per_page(), total);

    Ok((items, meta))
}

/// Live KPI statistics, category breakdown, and distinct action/entity facets (admin only).
pub async fn get_audit_summary(state: &AppState) -> AppResult<AuditSummaryResponse> {
    let stats = repository::fetch_summary_stats(&state.db).await?;
    let category_rows = repository::fetch_category_counts(&state.db).await?;
    let db_actions = repository::fetch_distinct_actions(&state.db).await?;
    let db_entity_types = repository::fetch_distinct_entity_types(&state.db).await?;

    let mut action_set: BTreeSet<String> = actions::ALL.iter().map(|s| (*s).to_string()).collect();
    for action in db_actions {
        action_set.insert(action);
    }

    let mut entity_set: BTreeSet<String> = [
        "audit_logs",
        "auction",
        "auction_batch",
        "auction_item",
        "auction_results",
        "bid",
        "bid_item",
        "export",
        "export_settings",
        "import",
        "import_column_mapping",
        "security",
        "user",
        "user_session",
    ]
    .into_iter()
    .map(ToOwned::to_owned)
    .collect();
    for et in db_entity_types {
        entity_set.insert(et);
    }

    Ok(AuditSummaryResponse {
        total_events: stats.total_events,
        events_last_24h: stats.events_last_24h,
        events_last_7d: stats.events_last_7d,
        security_alerts_24h: stats.security_alerts_24h,
        high_impact_events_24h: stats.high_impact_events_24h,
        unique_actors_24h: stats.unique_actors_24h,
        oldest_event_at: stats.oldest_event_at,
        newest_event_at: stats.newest_event_at,
        immutable_trigger_protected: true,
        category_counts: category_rows
            .into_iter()
            .map(|row| AuditCategoryCountResponse {
                category: row.category,
                count: row.count,
            })
            .collect(),
        available_actions: action_set.into_iter().collect(),
        available_entity_types: entity_set.into_iter().collect(),
    })
}

/// Single forensic audit event detail + correlated `request_id` events + entity timeline (admin only).
pub async fn get_audit_log_detail(
    state: &AppState,
    id: Uuid,
) -> AppResult<AuditLogDetailResponse> {
    let row = repository::find_audit_log_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Audit log record was not found"))?;

    let request_events = match row.request_id.as_deref().filter(|s| !s.is_empty() && *s != "unknown")
    {
        Some(req_id) => repository::list_events_by_request_id(&state.db, req_id, 25)
            .await?
            .into_iter()
            .map(row_to_response)
            .collect(),
        None => Vec::new(),
    };

    let entity_timeline = match row.entity_id {
        Some(entity_id) => {
            repository::list_events_by_entity(&state.db, &row.entity_type, entity_id, 25)
                .await?
                .into_iter()
                .map(row_to_response)
                .collect()
        }
        None => Vec::new(),
    };

    Ok(AuditLogDetailResponse {
        event: row_to_response(row),
        request_events,
        entity_timeline,
    })
}

/// Export filtered immutable audit logs as CSV or Excel (`.xlsx`) and self-audit the export action.
pub async fn export_audit_logs(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    query: ExportAuditLogsQuery,
) -> AppResult<DownloadFilePayload> {
    let format = match query.format.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => ExportFileFormat::from_str(raw).map_err(|_| {
            AppError::validation_fields(
                "Invalid audit export format",
                vec![FieldError::with_code(
                    "format",
                    "INVALID_FORMAT",
                    "Choose 'csv' or 'xlsx'",
                )],
            )
        })?,
        None => ExportFileFormat::Xlsx,
    };

    let active_filters_snapshot = json!({
        "search": query.search,
        "category": query.category,
        "action": query.action,
        "severity": query.severity,
        "entity_type": query.entity_type,
        "entity_id": query.entity_id,
        "actor_user_id": query.actor_user_id,
        "actor_role": query.actor_role,
        "ip_address": query.ip_address,
        "request_id": query.request_id,
        "from": query.from,
        "to": query.to,
    });

    let list_query: ListAuditLogsQuery = query.into();
    let filter = build_filter_spec(&list_query)?;
    let rows = repository::list_audit_logs_for_export(&state.db, &filter, MAX_AUDIT_EXPORT_ROWS)
        .await?;
    let row_count = rows.len();

    let headers = vec![
        "Timestamp (UTC)".to_string(),
        "Severity".to_string(),
        "Category".to_string(),
        "Action".to_string(),
        "Actor Username".to_string(),
        "Actor Email".to_string(),
        "Actor Name".to_string(),
        "Actor Role".to_string(),
        "Entity Type".to_string(),
        "Entity ID".to_string(),
        "IP Address".to_string(),
        "Request ID".to_string(),
        "User Agent".to_string(),
        "Metadata JSON".to_string(),
        "Audit Record ID".to_string(),
    ];

    let mut out_rows = Vec::with_capacity(row_count);
    for row in rows {
        let item = row_to_response(row);
        let mut cells = BTreeMap::new();
        cells.insert("Timestamp (UTC)".to_string(), item.created_at.to_rfc3339());
        cells.insert("Severity".to_string(), item.severity.as_str().to_uppercase());
        cells.insert("Category".to_string(), item.category.as_str().to_string());
        cells.insert("Action".to_string(), item.action);
        cells.insert(
            "Actor Username".to_string(),
            item.actor_username.unwrap_or_else(|| "system".to_string()),
        );
        cells.insert(
            "Actor Email".to_string(),
            item.actor_email.unwrap_or_default(),
        );
        cells.insert(
            "Actor Name".to_string(),
            item.actor_full_name.unwrap_or_default(),
        );
        cells.insert("Actor Role".to_string(), item.actor_role);
        cells.insert("Entity Type".to_string(), item.entity_type);
        cells.insert(
            "Entity ID".to_string(),
            item.entity_id.map(|id| id.to_string()).unwrap_or_default(),
        );
        cells.insert(
            "IP Address".to_string(),
            item.ip_address.unwrap_or_default(),
        );
        cells.insert(
            "Request ID".to_string(),
            item.request_id.unwrap_or_default(),
        );
        cells.insert(
            "User Agent".to_string(),
            item.user_agent.unwrap_or_default(),
        );
        cells.insert(
            "Metadata JSON".to_string(),
            serde_json::to_string(&item.metadata).unwrap_or_else(|_| "{}".to_string()),
        );
        cells.insert("Audit Record ID".to_string(), item.id.to_string());
        out_rows.push(cells);
    }

    let date_tag = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let filename = format!("audit_logs_{date_tag}.{}", format.as_str());

    let sheet = ExportSheetPayload {
        sheet_name: "Audit Logs".to_string(),
        headers: headers.clone(),
        rows: out_rows.clone(),
        money_columns: HashSet::new(),
        integer_columns: HashSet::new(),
    };

    let bytes = tokio::task::spawn_blocking(move || match format {
        ExportFileFormat::Xlsx => generate_xlsx_workbook(&[sheet]),
        ExportFileFormat::Csv => generate_csv_bytes(&headers, &out_rows),
    })
    .await
    .map_err(|err| AppError::internal(format!("audit export task panicked: {err}")))??;

    // Self-audit every audit log export for full compliance accountability.
    let _ = record(
        &state.db,
        AuditEvent::new(actions::AUDIT_EXPORTED, "audit_logs")
            .actor(Some(admin.user_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "format": format.as_str(),
                "filename": filename,
                "row_count": row_count,
                "capped": row_count as i64 >= MAX_AUDIT_EXPORT_ROWS,
                "active_filters": active_filters_snapshot,
            })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename,
        content_type: format.content_type().to_string(),
        bytes,
    })
}
