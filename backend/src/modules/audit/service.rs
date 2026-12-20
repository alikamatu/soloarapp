use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::shared::AppResult;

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
    pub const IMPORT_RESET: &str = "import.reset";
    pub const IMPORT_CONFIRMED: &str = "import.confirmed";
    pub const IMPORT_EXPORTED: &str = "import.exported";
    pub const IMPORT_DELETED: &str = "import.deleted";

    pub const INVENTORY_ITEM_UPDATED: &str = "inventory.item_updated";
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
