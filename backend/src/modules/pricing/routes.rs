use axum::routing::{get, patch, post};
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/pricing/validate", post(handler::validate_prices))
        .route(
            "/pricing/items/{auction_item_id}",
            get(handler::get_item_price_reference),
        )
        .route(
            "/pricing/thresholds",
            get(handler::get_thresholds).put(handler::update_thresholds),
        )
        .route("/pricing/profiles", get(handler::list_profiles))
        .route("/pricing/recalculate", post(handler::recalculate_profiles))
        .route(
            "/pricing/profiles/{id}/observations",
            get(handler::list_profile_observations),
        )
        .route(
            "/pricing/observations/{id}/exclude",
            patch(handler::exclude_observation),
        )
}
