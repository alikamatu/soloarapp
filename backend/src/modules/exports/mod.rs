//! Exports module: consolidated Excel workbook generation (`rust_xlsxwriter`) and export history.
//!
//! Planned routes under `/api/v1`:
//! - `POST /exports`
//! - `GET  /exports/{id}`
//! - `GET  /exports/{id}/download`

use axum::Router;

use crate::api::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
