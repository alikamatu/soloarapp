use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// Deterministic severity classification derived from immutable audit action + metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }
}

impl fmt::Display for AuditSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuditSeverity {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "info" => Ok(Self::Info),
            "warning" => Ok(Self::Warning),
            "critical" => Ok(Self::Critical),
            other => Err(format!("invalid audit severity '{other}'")),
        }
    }
}

/// Logical audit domain category derived from the action prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuditCategory {
    Auth,
    Security,
    User,
    Auction,
    Batch,
    Import,
    Inventory,
    Bid,
    Pricing,
    Export,
    Results,
    Audit,
    System,
}

impl AuditCategory {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auth => "auth",
            Self::Security => "security",
            Self::User => "user",
            Self::Auction => "auction",
            Self::Batch => "batch",
            Self::Import => "import",
            Self::Inventory => "inventory",
            Self::Bid => "bid",
            Self::Pricing => "pricing",
            Self::Export => "export",
            Self::Results => "results",
            Self::Audit => "audit",
            Self::System => "system",
        }
    }

    pub fn from_action(action: &str) -> Self {
        let prefix = action.split('.').next().unwrap_or("").to_ascii_lowercase();
        match prefix.as_str() {
            "auth" => Self::Auth,
            "security" => Self::Security,
            "user" => Self::User,
            "auction" => Self::Auction,
            "batch" => Self::Batch,
            "import" => Self::Import,
            "inventory" => Self::Inventory,
            "bid" => Self::Bid,
            "pricing" => Self::Pricing,
            "export" => Self::Export,
            "results" => Self::Results,
            "audit" => Self::Audit,
            _ => Self::System,
        }
    }

    /// SQL LIKE prefixes matching this category filter.
    pub fn action_prefixes(self) -> &'static [&'static str] {
        match self {
            Self::Auth => &["auth."],
            Self::Security => &["security."],
            Self::User => &["user."],
            Self::Auction => &["auction."],
            Self::Batch => &["batch."],
            Self::Import => &["import."],
            Self::Inventory => &["inventory."],
            Self::Bid => &["bid."],
            Self::Pricing => &["pricing."],
            Self::Export => &["export."],
            Self::Results => &["results."],
            Self::Audit => &["audit."],
            Self::System => &[],
        }
    }
}

impl fmt::Display for AuditCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuditCategory {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auth" => Ok(Self::Auth),
            "security" => Ok(Self::Security),
            "user" => Ok(Self::User),
            "auction" => Ok(Self::Auction),
            "batch" => Ok(Self::Batch),
            "import" => Ok(Self::Import),
            "inventory" => Ok(Self::Inventory),
            "bid" => Ok(Self::Bid),
            "pricing" => Ok(Self::Pricing),
            "export" => Ok(Self::Export),
            "results" => Ok(Self::Results),
            "audit" => Ok(Self::Audit),
            "system" => Ok(Self::System),
            other => Err(format!("invalid audit category '{other}'")),
        }
    }
}

/// Actions always classified as `critical` (security alerts, failed auth, destructive deletions, bulk revocations).
pub const CRITICAL_ACTIONS: &[&str] = &[
    "auth.login_failed",
    "security.rate_limited",
    "security.csrf_rejected",
    "security.access_denied",
    "user.bulk_status_updated",
    "user.sessions_revoked",
    "auction.deleted",
    "import.deleted",
];

/// Actions classified as `warning` (high-impact operational, pricing, tie override, reset, or compliance export actions).
pub const WARNING_ACTIONS: &[&str] = &[
    "bid.deductions_updated",
    "bid.deductions_cleared",
    "pricing.thresholds_updated",
    "pricing.observation_excluded",
    "bid.tie_overridden",
    "bid.withdrawn",
    "bid.revised",
    "import.reset",
    "import.mapping_template_deleted",
    "auction.closed",
    "auction.archived",
    "batch.closed",
    "batch.deleted",
    "export.snapshot_downloaded",
    "audit.exported",
    "auth.password_reset_requested",
    "auth.password_reset_completed",
    "user.status_updated",
    "user.session_revoked",
    "user.password_reset_sent",
];

/// Classify an immutable audit record's severity deterministically (must stay aligned with SQL filters).
pub fn classify_severity(action: &str, metadata: &Value) -> AuditSeverity {
    if CRITICAL_ACTIONS.contains(&action) {
        return AuditSeverity::Critical;
    }
    if action == "user.status_updated" {
        let target_status = metadata
            .get("new_status")
            .or_else(|| metadata.get("status"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if target_status.eq_ignore_ascii_case("suspended") {
            return AuditSeverity::Critical;
        }
    }
    if WARNING_ACTIONS.contains(&action) {
        return AuditSeverity::Warning;
    }
    AuditSeverity::Info
}

/// Full enriched audit log row returned by PostgreSQL queries.
#[derive(Debug, Clone, FromRow)]
pub struct AuditLogRow {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub actor_email: Option<String>,
    pub actor_full_name: Option<String>,
    pub actor_role: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub request_id: Option<String>,
    pub metadata: Value,
    pub created_at: DateTime<Utc>,
}

/// Aggregate KPI counters for the Admin Audit Logs Console.
#[derive(Debug, Clone, FromRow)]
pub struct AuditSummaryStatsRow {
    pub total_events: i64,
    pub events_last_24h: i64,
    pub events_last_7d: i64,
    pub security_alerts_24h: i64,
    pub high_impact_events_24h: i64,
    pub unique_actors_24h: i64,
    pub oldest_event_at: Option<DateTime<Utc>>,
    pub newest_event_at: Option<DateTime<Utc>>,
}

/// Count of audit rows grouped by action prefix category.
#[derive(Debug, Clone, FromRow)]
pub struct AuditCategoryCountRow {
    pub category: String,
    pub count: i64,
}
