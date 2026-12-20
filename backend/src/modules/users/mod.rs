//! Users module: customer and administrator account management,
//! activation, suspension, session revocation, and admin bootstrapping.

pub mod dto;
pub mod handler;
pub mod model;
pub mod repository;
pub mod routes;
pub mod service;

use axum::Router;

use crate::api::AppState;

pub fn router() -> Router<AppState> {
    routes::router()
}
