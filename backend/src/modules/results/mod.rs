//! Results module: Verizon Won-Bids upload, automatic winner attribution against
//! `highest_bid_snapshots`, append-only `auction_results` persistence, and per-customer
//! winner sheet exports.

pub mod dto;
pub mod handler;
pub mod history;
pub mod invoices;
pub mod model;
pub mod repository;
pub mod routes;
pub mod service;

pub use model::OutcomeStatus;
pub use routes::router;
