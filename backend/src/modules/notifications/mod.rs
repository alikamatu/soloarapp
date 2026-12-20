//! Notifications module: in-app notifications and optional email delivery.

use axum::Router;

use crate::api::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
