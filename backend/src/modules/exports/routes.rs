use axum::routing::get;
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/exports/settings",
            get(handler::get_export_settings).put(handler::update_export_settings),
        )
        .route("/exports/columns", get(handler::list_available_columns))
        .route(
            "/exports",
            get(handler::list_exports).post(handler::create_export),
        )
        .route("/exports/{id}", get(handler::get_export))
        .route("/exports/{id}/download", get(handler::download_export))
        .route(
            "/exports/{id}/snapshots",
            get(handler::list_export_snapshots),
        )
        .route(
            "/exports/{id}/snapshots/download",
            get(handler::download_export_snapshots),
        )
}
