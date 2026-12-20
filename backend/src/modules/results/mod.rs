//! Results module: winning outcomes, unsuccessful bids, final prices, and results workbook import.
//!
//! Planned routes under `/api/v1`:
//! - `POST /results/import`
//! - `POST /results`
//! - `GET  /results`

use axum::Router;

use crate::api::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
