use axum::routing::{delete, get, post};
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/login", post(handler::login))
        .route("/auth/register", post(handler::register))
        .route("/auth/verify-email", post(handler::verify_email))
        .route(
            "/auth/resend-verification",
            post(handler::resend_verification),
        )
        .route("/auth/logout", post(handler::logout))
        .route("/auth/me", get(handler::me).patch(handler::update_me))
        .route("/auth/sessions", get(handler::list_sessions))
        .route(
            "/auth/sessions/{session_id}",
            delete(handler::revoke_session),
        )
        .route("/auth/change-password", post(handler::change_password))
        .route("/auth/forgot-password", post(handler::forgot_password))
        .route("/auth/reset-password", post(handler::reset_password))
        .route(
            "/auth/reset-password/verify-token",
            post(handler::verify_reset_token),
        )
}
