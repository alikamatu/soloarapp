use axum::routing::get;
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/audit-logs", get(handler::list_audit_logs))
        .route("/audit-logs/summary", get(handler::get_audit_summary))
        .route("/audit-logs/export", get(handler::export_audit_logs))
        .route("/audit-logs/{id}", get(handler::get_audit_log_detail))
}
