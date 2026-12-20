//! Inventory module: auction items, grades, categories, flexible attributes, search, and inspection.

pub mod dto;
pub mod handler;
pub mod model;
pub mod repository;
pub mod routes;
pub mod service;

use axum::Router;

use crate::api::AppState;

pub use model::ItemAvailabilityStatus;

pub fn router() -> Router<AppState> {
    routes::router()
}
