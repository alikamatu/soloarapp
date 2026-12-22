//! Audit module: immutable append-only records of administrative, bidding, import,
//! export, results, and security events.
//!
//! Routes under `/api/v1`:
//! - `GET /audit-logs`
//! - `GET /audit-logs/summary`
//! - `GET /audit-logs/export`
//! - `GET /audit-logs/{id}`

pub mod dto;
pub mod handler;
pub mod model;
pub mod repository;
pub mod routes;
pub mod service;

use axum::Router;

use crate::api::AppState;

pub use model::{AuditCategory, AuditSeverity};
pub use service::{actions, AuditEvent};

pub fn router() -> Router<AppState> {
    routes::router()
}
