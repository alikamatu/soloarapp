use axum::routing::{get, post, put};
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/admin/bidders",
            get(handler::list_bidders).post(handler::create_bidder),
        )
        .route("/admin/bidders/{customer_id}", put(handler::update_bidder))
        .route(
            "/admin/auctions/{auction_id}/offline-bids/preview",
            post(handler::preview_offline_bids),
        )
        .route(
            "/admin/auctions/{auction_id}/offline-bids",
            post(handler::upload_offline_bids),
        )
        .route(
            "/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}/bids",
            put(handler::edit_bidder_bids).delete(handler::remove_bidder_sheet),
        )
        .route("/admin/auctions/{auction_id}/sales", get(handler::list_sales))
        .route(
            "/admin/auctions/{auction_id}/sales/{import_id}",
            put(handler::update_sale),
        )
}
