use axum::routing::{delete, get, patch, post, put};
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/imports",
            get(handler::list_imports).post(handler::upload_import),
        )
        .route(
            "/imports/mappings",
            get(handler::list_mapping_templates).post(handler::create_mapping_template),
        )
        .route(
            "/imports/mappings/{mapping_id}",
            delete(handler::delete_mapping_template),
        )
        .route(
            "/imports/{id}",
            get(handler::get_import).delete(handler::delete_import),
        )
        .route(
            "/imports/{id}/rows",
            get(handler::list_import_rows).post(handler::add_row),
        )
        .route("/imports/{id}/rows/{row_id}", patch(handler::update_row))
        .route(
            "/imports/{id}/columns",
            post(handler::add_column).patch(handler::rename_column),
        )
        .route("/imports/{id}/columns/remove", post(handler::remove_column))
        .route("/imports/{id}/worksheet", patch(handler::switch_worksheet))
        .route("/imports/{id}/mapping", put(handler::update_mapping))
        .route("/imports/{id}/validate", post(handler::revalidate_import))
        .route("/imports/{id}/reset", post(handler::reset_import))
        .route("/imports/{id}/preview", get(handler::preview_items))
        .route("/imports/{id}/errors", get(handler::list_errors))
        .route("/imports/{id}/errors/export", get(handler::export_errors_csv))
        .route("/imports/{id}/original", get(handler::download_original))
        .route("/imports/{id}/export", get(handler::export_converted))
        .route("/imports/{id}/confirm", post(handler::confirm_import))
}
