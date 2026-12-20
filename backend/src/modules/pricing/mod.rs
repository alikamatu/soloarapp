//! Pricing module: deterministic statistical price validation over historical observations.
//!
//! Planned routes under `/api/v1`:
//! - `POST /pricing/validate`
//! - `GET  /pricing/items/{id}`

use axum::Router;

use crate::api::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
