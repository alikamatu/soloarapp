//! Pricing module: deterministic statistical price-range learning and mistake validation
//! over historical Verizon auction bids and confirmed winning outcomes (zero AI/ML).
//!
//! Routes under `/api/v1`:
//! - `POST  /pricing/validate`
//! - `GET   /pricing/items/{auction_item_id}`
//! - `GET   /pricing/thresholds`
//! - `PUT   /pricing/thresholds`
//! - `GET   /pricing/profiles`
//! - `POST  /pricing/recalculate`
//! - `GET   /pricing/profiles/{id}/observations`
//! - `PATCH /pricing/observations/{id}/exclude`

pub mod dto;
pub mod handler;
pub mod model;
pub mod repository;
pub mod routes;
pub mod service;

use axum::Router;

use crate::api::AppState;

pub use model::{MatchTier, ObservationType, PriceWarningSeverity};

pub fn router() -> Router<AppState> {
    routes::router()
}
