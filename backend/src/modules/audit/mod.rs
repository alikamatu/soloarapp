//! Audit module: immutable records of administrative and bidding actions.
//!
//! Planned routes under `/api/v1`:
//! - `GET /audit-logs`

pub mod service;

use axum::Router;

use crate::api::AppState;

pub use service::{actions, AuditEvent};

pub fn router() -> Router<AppState> {
    Router::new()
}
