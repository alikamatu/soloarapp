use axum::routing::{get, patch, post};
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/auctions",
            get(handler::list_auctions).post(handler::create_auction),
        )
        .route("/auctions/summary", get(handler::dashboard_summary))
        .route("/auctions/analytics", get(handler::dashboard_analytics))
        .route(
            "/auctions/{id}",
            get(handler::get_auction)
                .patch(handler::update_auction)
                .delete(handler::delete_auction),
        )
        .route("/auctions/{id}/publish", post(handler::publish_auction))
        .route("/auctions/{id}/close", post(handler::close_auction))
        .route("/auctions/{id}/archive", post(handler::archive_auction))
        .route(
            "/auctions/{id}/batches",
            get(handler::list_batches).post(handler::create_batch),
        )
        .route(
            "/auctions/{id}/batches/{batch_id}",
            patch(handler::update_batch).delete(handler::delete_batch),
        )
        .route(
            "/auctions/{id}/batches/{batch_id}/publish",
            post(handler::publish_batch),
        )
        .route(
            "/auctions/{id}/batches/{batch_id}/close",
            post(handler::close_batch),
        )
        .route(
            "/auctions/{id}/access",
            get(handler::get_auction_access).put(handler::update_auction_access),
        )
}
