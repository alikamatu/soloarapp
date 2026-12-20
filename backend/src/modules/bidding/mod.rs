//! Bidding module: individual bids, bulk bids, revisions, bid locking, and validation.
//!
//! Planned routes under `/api/v1`:
//! - `POST  /bids`
//! - `POST  /bids/bulk`
//! - `GET   /bids/my-bids`
//! - `GET   /bids/{id}`
//! - `PATCH /bids/{id}`

use axum::Router;

use crate::api::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
