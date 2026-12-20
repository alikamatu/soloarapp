use axum::routing::{delete, get, patch, post};
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/users", get(handler::list_users).post(handler::create_user))
        .route("/users/stats", get(handler::user_stats))
        .route("/users/bulk-status", post(handler::bulk_update_status))
        .route(
            "/users/{id}",
            get(handler::get_user).patch(handler::update_user),
        )
        .route("/users/{id}/status", patch(handler::update_user_status))
        .route("/users/{id}/sessions", get(handler::list_user_sessions))
        .route(
            "/users/{id}/sessions/{session_id}",
            delete(handler::revoke_single_user_session),
        )
        .route(
            "/users/{id}/revoke-sessions",
            post(handler::revoke_user_sessions),
        )
        .route(
            "/users/{id}/send-password-reset",
            post(handler::send_password_reset_email),
        )
        .route(
            "/users/{id}/resend-verification",
            post(handler::resend_verification_email),
        )
        .route("/users/{id}/activity", get(handler::list_user_activity))
}
