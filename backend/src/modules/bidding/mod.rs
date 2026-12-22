//! Bidding module: Verizon Excel-sheet customer bidding (single-file & bulk),
//! auto-saved drafts, offline Excel price upload helper, revisions, username-attributed
//! customer bid files, and admin highest-bid aggregation with deterministic tie overrides.

pub mod dto;
pub mod handler;
pub mod model;
pub mod repository;
pub mod routes;
pub mod service;

pub use model::{BidItemStatus, BidSubmissionType};
pub use routes::router;
