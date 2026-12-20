use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

/// Database projection for user listing and inspection (never contains `password_hash`).
#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub username: Option<String>,
    pub email: String,
    pub full_name: String,
    pub company_name: Option<String>,
    pub role_name: String,
    pub status: String,
    pub status_reason: Option<String>,
    pub status_changed_at: Option<DateTime<Utc>>,
    pub status_changed_by_email: Option<String>,
    pub must_change_password: bool,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub terms_accepted_at: Option<DateTime<Utc>>,
    pub privacy_policy_accepted_at: Option<DateTime<Utc>>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub active_session_count: i64,
}

/// Aggregate user counts displayed on the administrator accounts dashboard.
#[derive(Debug, Clone, FromRow)]
pub struct UserStatsRow {
    pub total: i64,
    pub active: i64,
    pub suspended: i64,
    pub pending: i64,
    pub admins: i64,
    pub customers: i64,
}
