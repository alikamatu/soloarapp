use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::model::{AuthenticatedUser, UserRole, UserStatus};

/// Public representation of the currently authenticated session user.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SessionUserResponse {
    pub id: Uuid,
    pub username: Option<String>,
    pub email: String,
    pub full_name: String,
    pub company_name: Option<String>,
    pub role: UserRole,
    pub status: UserStatus,
    pub email_verified: bool,
    pub must_change_password: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl From<&AuthenticatedUser> for SessionUserResponse {
    fn from(user: &AuthenticatedUser) -> Self {
        Self {
            id: user.user_id,
            username: user.username.clone(),
            email: user.email.clone(),
            full_name: user.full_name.clone(),
            company_name: user.company_name.clone(),
            role: user.role,
            status: user.status,
            email_verified: user.email_verified_at.is_some(),
            must_change_password: user.must_change_password,
            last_login_at: user.last_login_at,
            created_at: user.created_at,
        }
    }
}

/// Login request accepting either an email address or username in `email` (aliased as `identifier`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    #[serde(alias = "identifier")]
    pub email: String,
    pub password: String,
}

/// Customer self-registration payload requiring email, username, matching strong passwords,
/// and explicit acceptance of Terms of Service and Privacy Policy.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub username: String,
    pub password: String,
    pub confirm_password: String,
    pub accept_terms: bool,
    pub accept_privacy_policy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegisterResponse {
    pub user: SessionUserResponse,
    pub verification_required: bool,
    pub verification_email_sent: bool,
    pub message: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifyEmailRequest {
    pub token: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ResendVerificationRequest {
    pub email: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ForgotPasswordRequest {
    pub email: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ResetPasswordRequest {
    pub token: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifyResetTokenRequest {
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VerifyResetTokenResponse {
    pub valid: bool,
    pub expires_at: DateTime<Utc>,
}

/// Active session details returned to self-service Settings or Admin session inspection.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserSessionResponse {
    pub id: Uuid,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub is_current: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateProfileRequest {
    pub full_name: String,
    #[serde(default)]
    pub company_name: Option<String>,
}
