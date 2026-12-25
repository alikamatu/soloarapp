//! Bidders module: names used on files and invoices, bidders who only work by spreadsheet, and the
//! admin tools that merge their returned sheets with bids placed on the platform.

pub mod dto;
pub mod handler;
pub mod naming;
pub mod repository;
pub mod routes;
pub mod service;

pub use routes::router;
