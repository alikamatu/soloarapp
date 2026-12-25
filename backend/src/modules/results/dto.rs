use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::model::OutcomeStatus;

/// Single matched Verizon Won-Bid row preview returned immediately after reconciliation.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MatchedWonRowSummary {
    pub row_number: i32,
    pub listing_id: String,
    pub original_filename: String,
    pub quantity: i32,
    pub winning_customer_id: Option<Uuid>,
    pub winning_username: Option<String>,
    pub snapshot_unit_price: Option<String>,
    pub expected_verizon_price: Option<String>,
    pub verizon_won_price: Option<String>,
    pub deduction_added_back: String,
    pub restored_customer_price: Option<String>,
    pub extended_total: Option<String>,
    pub margin_total: Option<String>,
    pub price_mismatch: bool,
    /// `won`, `lost` (Verizon awarded a higher price), or `pending` (needs a decision).
    pub outcome: OutcomeStatus,
}

/// Unmatched row from Verizon's uploaded Won-Bids spreadsheet.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UnmatchedWonRow {
    pub row_number: i32,
    pub listing_id: Option<String>,
    pub reason: String,
}

/// Per-customer aggregate of won listings for an auction.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CustomerWinnerSummaryResponse {
    pub customer_id: Uuid,
    pub username: String,
    pub full_name: String,
    pub email: String,
    pub company_name: Option<String>,
    pub won_listings: i64,
    pub total_units: i64,
    pub total_won_value: String,
    pub verizon_cost_total: String,
    pub margin_total: String,
}

/// Reconciliation summary returned after uploading Verizon's Won-Bids sheet.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MatchVerizonWonResponse {
    pub auction_id: Uuid,
    pub export_id: Option<Uuid>,
    pub uploaded_filename: String,
    pub source_file_id: Uuid,
    pub total_uploaded_rows: usize,
    /// Listings awarded at the exact price we submitted.
    pub matched_won_count: usize,
    /// Listings awarded above our price.
    pub lost_count: usize,
    /// Listings we bid on that are missing from the award file.
    pub not_awarded_count: usize,
    /// Listings awarded below our price, left for the admin to decide.
    pub review_count: usize,
    pub unmatched_count: usize,
    /// Listings in the file that nobody bid on.
    pub no_winner_count: usize,
    pub price_mismatch_count: usize,
    pub total_won_value: String,
    pub total_verizon_cost: String,
    pub total_deduction_added_back: String,
    pub matched_rows: Vec<MatchedWonRowSummary>,
    pub unmatched_rows: Vec<UnmatchedWonRow>,
    pub winners_by_customer: Vec<CustomerWinnerSummaryResponse>,
}

/// Query parameters for listing persisted auction results.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct ListResultsQuery {
    pub auction_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub outcome_status: Option<OutcomeStatus>,
    pub search: Option<String>,
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

/// Single persisted auction result row (`GET /api/v1/results`).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuctionResultResponse {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_batch_id: Uuid,
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub original_filename: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub cells: BTreeMap<String, String>,
    pub winning_customer_id: Option<Uuid>,
    pub winning_username: Option<String>,
    pub winning_full_name: Option<String>,
    pub winning_company_name: Option<String>,
    pub winning_bid_item_id: Option<Uuid>,
    pub winning_bid_amount: Option<String>,
    /// Verizon's awarded cost (admin-only; always `None` on customer responses).
    pub verizon_award_price: Option<String>,
    /// Invisible deduction added back onto Verizon's award price (admin-only; always `None` for customers).
    pub applied_deduction: Option<String>,
    /// Restored customer unit price (`verizon_award_price + applied_deduction`).
    pub final_price: Option<String>,
    pub extended_total: Option<String>,
    /// Admin-only margin (`applied_deduction * quantity`; always `None` for customers).
    pub margin_total: Option<String>,
    pub outcome_status: OutcomeStatus,
    pub result_date: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

/// Query parameters for downloading auction or per-customer winners sheet.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct DownloadWinnersQuery {
    pub format: Option<String>,
    pub customer_id: Option<Uuid>,
    /// `"customer"` (clean restored customer price only, deduction hidden) or `"internal"` (includes Verizon cost + deduction + margin).
    pub mode: Option<String>,
}

/// Admin correction of one listing's result.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct EditOutcomeRequest {
    /// `won` or `lost`.
    pub outcome_status: OutcomeStatus,
    /// Price the bidder pays; defaults to their own bid.
    pub unit_price: Option<String>,
    /// Units awarded; defaults to the units already recorded.
    pub quantity: Option<i32>,
}

/// One bidder's awarded lots on one sale.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AwardInvoiceResponse {
    pub import_id: Uuid,
    pub customer_id: Uuid,
    pub bidder: String,
    pub bill_to_name: String,
    pub sale_code: String,
    pub lot_number: Option<String>,
    pub award_date: NaiveDate,
    pub filename: String,
    pub line_count: usize,
    pub total_units: i64,
    pub total_amount: String,
}
