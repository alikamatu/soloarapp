//! Imports module: Verizon Excel/CSV upload, immutable original file retention,
//! interactive spreadsheet editing, `.xlsx` ↔ `.csv` conversion, column mapping,
//! duplicate detection, error reporting, and atomic persistence to inventory.

pub mod dto;
pub mod handler;
pub mod model;
pub mod parser;
pub mod repository;
pub mod routes;
pub mod service;

use axum::Router;

use crate::api::AppState;

pub use model::{ColumnMapping, ImportStatus, SpreadsheetFormat};

pub fn router() -> Router<AppState> {
    routes::router()
}
