//! Reports module: auction summaries, bid summaries, and operational reports.
//!
//! Planned routes under `/api/v1`:
//! - `GET /reports/auction-summary`
//! - `GET /reports/bid-summary`

use axum::Router;

use crate::api::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
