use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::modules::auth::{UserRole, UserStatus};
use crate::shared::PaginationParams;

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserSortBy {
    #[default]
    CreatedAt,
    FullName,
    Email,
    LastLoginAt,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDir {
    Asc,
    #[default]
    Desc,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListUsersQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub role: Option<UserRole>,
    pub status: Option<UserStatus>,
    pub search: Option<String>,
    pub sort_by: Option<UserSortBy>,
    pub sort_dir: Option<SortDir>,
}

impl ListUsersQuery {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UserActivityQuery {
    pub limit: Option<i64>,
}

/// Public representation of a user account returned by `/api/v1/users` endpoints.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserResponse {
    pub id: Uuid,
    pub username: Option<String>,
    pub email: String,
    pub full_name: String,
    pub company_name: Option<String>,
    pub role: UserRole,
    pub status: UserStatus,
    pub status_reason: Option<String>,
    pub status_changed_at: Option<DateTime<Utc>>,
    pub status_changed_by_email: Option<String>,
    pub must_change_password: bool,
    pub email_verified: bool,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub terms_accepted_at: Option<DateTime<Utc>>,
    pub privacy_policy_accepted_at: Option<DateTime<Utc>>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub active_session_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserStatsResponse {
    pub total: u64,
    pub active: u64,
    pub suspended: u64,
    pub pending: u64,
    pub admins: u64,
    pub customers: u64,
}

/// Admin payload to create a customer (default) or administrator account.
/// Only `email`, `username`, `password`, and `confirm_password` are required.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateUserRequest {
    pub email: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub confirm_password: Option<String>,
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub company_name: Option<String>,
    #[serde(default)]
    pub role: Option<UserRole>,
    #[serde(default)]
    pub status: Option<UserStatus>,
    #[serde(default)]
    pub must_change_password: Option<bool>,
    #[serde(default)]
    pub send_verification_email: Option<bool>,
}

/// Admin payload to edit account metadata, role, password, or forced rotation flag.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateUserRequest {
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub company_name: Option<String>,
    #[serde(default)]
    pub role: Option<UserRole>,
    #[serde(default)]
    pub new_password: Option<String>,
    #[serde(default)]
    pub must_change_password: Option<bool>,
}

/// Admin payload to activate, suspend, or mark pending a user account with optional reason & email notice.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateUserStatusRequest {
    pub status: UserStatus,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub notify_user: Option<bool>,
}

/// Admin payload for transactional bulk status transitions (up to 50 accounts at once).
#[derive(Debug, Deserialize, ToSchema)]
pub struct BulkStatusUpdateRequest {
    pub user_ids: Vec<Uuid>,
    pub status: UserStatus,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub notify_user: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BulkStatusUpdateResponse {
    pub updated_count: usize,
    pub revoked_sessions: u64,
    pub status: UserStatus,
    pub message: String,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct AdminSendPasswordResetRequest {
    #[serde(default)]
    pub revoke_sessions: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminActionEmailResponse {
    pub user_id: Uuid,
    pub email: String,
    pub email_sent: bool,
    pub revoked_sessions: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RevokeSessionsResponse {
    pub user_id: Uuid,
    pub revoked_sessions: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserActivityResponse {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub actor_email: Option<String>,
    pub actor_full_name: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    #[schema(value_type = Object)]
    pub metadata: Value,
    pub created_at: DateTime<Utc>,
}
