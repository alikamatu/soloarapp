//! Auctions module: auction lifecycle, daily batches, publication controls,
//! closing, archiving, and administrator dashboard summary.

pub mod analytics;
pub mod dto;
pub mod handler;
pub mod model;
pub mod repository;
pub mod routes;
pub mod service;

use axum::Router;

use crate::api::AppState;

pub use model::{AuctionAccessScope, AuctionStatus, BatchStatus};

pub fn router() -> Router<AppState> {
    routes::router()
}
