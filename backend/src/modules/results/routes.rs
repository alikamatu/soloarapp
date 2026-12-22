use axum::routing::{get, post};
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/results", get(handler::list_results))
        .route("/results/my-history", get(handler::get_my_history))
        .route(
            "/results/my-history/download",
            get(handler::download_my_history),
        )
        .route("/results/match-won-bids", post(handler::match_verizon_won_bids))
        .route(
            "/results/auctions/{auction_id}/winners",
            get(handler::list_auction_winners),
        )
        .route(
            "/results/auctions/{auction_id}/winners/download",
            get(handler::download_auction_winners),
        )
}
