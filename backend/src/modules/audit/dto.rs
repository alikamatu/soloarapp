use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::model::{AuditCategory, AuditSeverity};

/// Query parameters for `GET /api/v1/audit-logs`.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct ListAuditLogsQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    /// Case-insensitive full-text search across action, actor username/email/name, entity_id, request_id, IP, and metadata JSON.
    pub search: Option<String>,
    /// Domain category filter (`all`, `auth`, `security`, `auth_security`, `user`, `auction`, `auction_batch`, `batch`, `import`, `import_inventory`, `inventory`, `bid`, `export`, `results`, `audit`).
    pub category: Option<String>,
    /// Exact action code filter (e.g., `bid.deductions_updated`).
    pub action: Option<String>,
    /// Severity filter (`all`, `info`, `warning`, `critical`).
    pub severity: Option<String>,
    /// Entity type filter (e.g., `auction`, `user`, `bid`, `import`, `export`).
    pub entity_type: Option<String>,
    /// Exact target entity UUID filter.
    pub entity_id: Option<Uuid>,
    /// Exact actor user UUID filter.
    pub actor_user_id: Option<Uuid>,
    /// Actor role filter (`all`, `admin`, `customer`, `system`).
    pub actor_role: Option<String>,
    /// Exact or prefix IP address filter.
    pub ip_address: Option<String>,
    /// Exact HTTP `X-Request-Id` trace filter.
    pub request_id: Option<String>,
    /// Inclusive lower bound (RFC-3339 timestamp or `YYYY-MM-DD`).
    pub from: Option<String>,
    /// Inclusive upper bound (RFC-3339 timestamp or `YYYY-MM-DD`).
    pub to: Option<String>,
}

/// Query parameters for `GET /api/v1/audit-logs/export`.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct ExportAuditLogsQuery {
    /// Export file format: `csv` or `xlsx` (default: `xlsx`).
    pub format: Option<String>,
    pub search: Option<String>,
    pub category: Option<String>,
    pub action: Option<String>,
    pub severity: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub actor_user_id: Option<Uuid>,
    pub actor_role: Option<String>,
    pub ip_address: Option<String>,
    pub request_id: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl From<ExportAuditLogsQuery> for ListAuditLogsQuery {
    fn from(value: ExportAuditLogsQuery) -> Self {
        Self {
            page: None,
            per_page: None,
            search: value.search,
            category: value.category,
            action: value.action,
            severity: value.severity,
            entity_type: value.entity_type,
            entity_id: value.entity_id,
            actor_user_id: value.actor_user_id,
            actor_role: value.actor_role,
            ip_address: value.ip_address,
            request_id: value.request_id,
            from: value.from,
            to: value.to,
        }
    }
}

/// Single immutable audit log entry returned by `/api/v1/audit-logs`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditLogResponse {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub actor_email: Option<String>,
    pub actor_full_name: Option<String>,
    pub actor_role: String,
    pub category: AuditCategory,
    pub severity: AuditSeverity,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub request_id: Option<String>,
    pub metadata: Value,
    pub created_at: DateTime<Utc>,
}

/// Category count item for quick-filter tabs in the Audit Logs Console.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditCategoryCountResponse {
    pub category: String,
    pub count: i64,
}

/// KPI summary counters and dynamic filter facets returned by `GET /api/v1/audit-logs/summary`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditSummaryResponse {
    pub total_events: i64,
    pub events_last_24h: i64,
    pub events_last_7d: i64,
    pub security_alerts_24h: i64,
    pub high_impact_events_24h: i64,
    pub unique_actors_24h: i64,
    pub oldest_event_at: Option<DateTime<Utc>>,
    pub newest_event_at: Option<DateTime<Utc>>,
    pub immutable_trigger_protected: bool,
    pub category_counts: Vec<AuditCategoryCountResponse>,
    pub available_actions: Vec<String>,
    pub available_entity_types: Vec<String>,
}

/// Detailed forensic inspection payload returned by `GET /api/v1/audit-logs/{id}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditLogDetailResponse {
    pub event: AuditLogResponse,
    /// Up to 25 correlated audit entries sharing the same HTTP `request_id`.
    pub request_events: Vec<AuditLogResponse>,
    /// Up to 25 chronological audit entries targeting the same `(entity_type, entity_id)`.
    pub entity_timeline: Vec<AuditLogResponse>,
}
