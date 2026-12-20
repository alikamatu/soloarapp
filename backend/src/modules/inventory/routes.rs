use axum::routing::get;
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auctions/{id}/items", get(handler::list_auction_items))
        .route(
            "/auctions/{id}/items/facets",
            get(handler::get_inventory_facets),
        )
        .route(
            "/items/{id}",
            get(handler::get_item).patch(handler::update_item),
        )
}
