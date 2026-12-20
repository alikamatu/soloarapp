//! Authentication module: login, self-registration, email verification,
//! server-side sessions, CSRF protection, RBAC extractors, and password reset.

pub mod cookies;
pub mod dto;
pub mod extractors;
pub mod handler;
pub mod model;
pub mod password;
pub mod rate_limit;
pub mod repository;
pub mod routes;
pub mod service;

use axum::Router;

use crate::api::AppState;

pub use extractors::{ClientContext, RequireAdmin, RequireCustomer};
pub use model::{AuthenticatedUser, UserRole, UserStatus};
pub use rate_limit::AuthRateLimiter;

pub fn router() -> Router<AppState> {
    routes::router()
}
