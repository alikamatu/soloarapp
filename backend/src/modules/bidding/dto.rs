use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::model::{BidItemStatus, BidSubmissionType};

/// Summary of a published Verizon bid sheet inside an auction for a customer.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CustomerBidSheetResponse {
    pub import_id: Uuid,
    pub auction_id: Uuid,
    pub auction_batch_id: Uuid,
    pub batch_name: String,
    pub batch_status: String,
    pub original_filename: String,
    pub original_stem: String,
    pub worksheet_name: Option<String>,
    pub headers: Vec<String>,
    pub offer_price_column: String,
    pub listing_id_column: Option<String>,
    pub total_listings: i64,
    pub submitted_count: i64,
    pub draft_count: i64,
    pub submitted_total_value: String,
    pub draft_total_value: String,
    pub last_submitted_at: Option<DateTime<Utc>>,
    pub last_draft_at: Option<DateTime<Utc>>,
}

/// Container response listing all bid sheets in an auction along with bidding window state.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuctionBidSheetsResponse {
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub opens_at: Option<DateTime<Utc>>,
    pub closes_at: Option<DateTime<Utc>>,
    pub bidding_open: bool,
    pub bidding_closed_reason: Option<String>,
    pub customer_username: String,
    pub total_draft_count: i64,
    pub total_submitted_count: i64,
    pub sheets: Vec<CustomerBidSheetResponse>,
}

/// Query parameters for fetching paginated Excel-grid rows of a customer bid sheet.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct BidSheetRowsQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub search: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    /// Filter by customer bid status: `all`, `priced`, `unpriced`, `drafts`, `submitted`.
    pub bid_filter: Option<String>,
}

/// Single row rendered in the customer Excel-sheet bidding workspace.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BidSheetGridRowResponse {
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub availability_status: String,
    /// Original Verizon columns preserved as read-only cell values.
    pub cells: BTreeMap<String, String>,
    pub active_bid_item_id: Option<Uuid>,
    pub submitted_amount: Option<String>,
    pub submitted_status: Option<BidItemStatus>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub draft_amount: Option<String>,
    pub draft_updated_at: Option<DateTime<Utc>>,
    /// Effective Unit Offer Price currently shown in the editable column (draft takes precedence over submitted).
    pub effective_amount: Option<String>,
    /// Computed `Quantity * effective_amount`.
    pub line_total: Option<String>,
    pub has_unsaved_draft: bool,
}

/// Single draft entry saved while typing in the customer Excel grid.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DraftEntryInput {
    pub auction_item_id: Uuid,
    /// Set `None` or blank string to remove an existing draft for this listing.
    pub unit_offer_price: Option<String>,
}

/// Batch auto-save request for a bid sheet's draft `Unit Offer Price` values.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct SaveDraftsRequest {
    pub entries: Vec<DraftEntryInput>,
}

/// Result of saving draft prices for a sheet.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SaveDraftsResponse {
    pub import_id: Uuid,
    pub saved_count: usize,
    pub cleared_count: usize,
    pub total_sheet_drafts: i64,
}

/// Row-level issue returned when importing customer prices from a filled Excel/CSV file.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportedPriceIssue {
    pub row_number: i32,
    pub listing_id: Option<String>,
    pub raw_value: Option<String>,
    pub message: String,
}

/// Result of importing `Unit Offer Price` values by `Listing Id` from a customer's filled Excel/CSV.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportCustomerPricesResponse {
    pub import_id: Uuid,
    pub uploaded_filename: String,
    pub matched_rows: usize,
    pub blank_rows: usize,
    pub unmatched_rows: usize,
    pub invalid_rows: usize,
    pub total_sheet_drafts: i64,
    pub issues: Vec<ImportedPriceIssue>,
}

/// Optional explicit offer row passed during submission (if omitted, submits all saved drafts).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct SubmitOfferInput {
    pub auction_item_id: Uuid,
    pub unit_offer_price: String,
}

/// Request payload to submit bids for a single Verizon bid file.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct SubmitSheetBidsRequest {
    /// Optional explicit offers to merge/submit alongside saved drafts for this file.
    #[serde(default)]
    pub entries: Vec<SubmitOfferInput>,
    pub idempotency_key: Option<String>,
    pub notes: Option<String>,
    /// Explicit customer confirmation acknowledging any flagged statistical price warnings.
    #[serde(default)]
    pub acknowledge_price_warnings: bool,
}

/// Request payload to bulk-submit bids across multiple or all Verizon bid files in an auction.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct SubmitBulkBidsRequest {
    pub auction_id: Uuid,
    /// Optional list of specific bid sheets (`import_id`s) to submit; if empty/omitted, submits all sheets with drafts.
    #[serde(default)]
    pub import_ids: Vec<Uuid>,
    /// Optional explicit offers to include alongside saved drafts.
    #[serde(default)]
    pub entries: Vec<SubmitOfferInput>,
    pub idempotency_key: Option<String>,
    pub notes: Option<String>,
    /// Explicit customer confirmation acknowledging any flagged statistical price warnings.
    #[serde(default)]
    pub acknowledge_price_warnings: bool,
}

/// Per-file summary inside a bid submission confirmation.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SubmittedFileSummary {
    pub import_id: Uuid,
    pub original_filename: String,
    pub customer_filename: String,
    pub submitted_count: usize,
    pub revised_count: usize,
    pub unchanged_count: usize,
    pub total_offer_value: String,
}

/// Confirmation returned after single-file or multi-file bulk bid submission.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BidSubmissionResponse {
    pub bid_id: Uuid,
    pub auction_id: Uuid,
    pub submission_type: BidSubmissionType,
    pub submitted_username: String,
    pub total_submitted: usize,
    pub total_revised: usize,
    pub total_unchanged: usize,
    pub total_offer_value: String,
    pub price_warning_count: usize,
    pub submitted_at: DateTime<Utc>,
    pub files: Vec<SubmittedFileSummary>,
}

/// Summary of one customer's submitted bid file (preserving original name + customer username).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CustomerSubmittedFileResponse {
    pub import_id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub auction_batch_id: Uuid,
    pub original_filename: String,
    pub original_stem: String,
    pub customer_filename: String,
    pub worksheet_name: Option<String>,
    pub customer_id: Uuid,
    pub username: String,
    /// Bidder without a login whose bids arrive by spreadsheet.
    pub is_offline: bool,
    /// Name of the last spreadsheet uploaded for this bidder, if any.
    pub source_filename: Option<String>,
    pub customer_full_name: String,
    pub customer_company_name: Option<String>,
    pub bid_count: i64,
    pub total_units: i64,
    pub total_offer_value: String,
    pub last_submitted_at: DateTime<Utc>,
    pub has_locked_bids: bool,
}

/// Query parameters for `/api/v1/bids/my-bids`.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct MyBidsQuery {
    pub auction_id: Option<Uuid>,
    pub import_id: Option<Uuid>,
    pub status: Option<String>,
    pub search: Option<String>,
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

/// Single bid item row returned on the customer's My Bids page.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MyBidItemResponse {
    pub bid_item_id: Uuid,
    pub bid_id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub import_id: Option<Uuid>,
    pub original_filename: Option<String>,
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub unit_offer_price: String,
    pub line_total: String,
    pub status: BidItemStatus,
    pub submitted_username: String,
    pub submitted_at: DateTime<Utc>,
    pub revision_count: i64,
}

/// Immutable bid revision history entry.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BidRevisionResponse {
    pub id: Uuid,
    pub bid_item_id: Uuid,
    pub revision_number: i32,
    pub previous_amount: String,
    pub new_amount: String,
    pub reason: Option<String>,
    pub changed_by_username: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Query parameters for downloading a customer's own bid sheet.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct DownloadBidFileQuery {
    /// `xlsx` (default) or `csv`.
    pub format: Option<String>,
    /// Keep unbid Verizon rows blank (default `true`).
    pub include_unbid_rows: Option<bool>,
}

/// Admin per-file summary inside `/admin/auctions/{id}/bid-overview`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AdminBidSheetSummaryResponse {
    pub import_id: Uuid,
    pub auction_batch_id: Uuid,
    pub batch_name: String,
    pub original_filename: String,
    pub original_stem: String,
    pub worksheet_name: Option<String>,
    pub headers: Vec<String>,
    pub offer_price_column: String,
    pub total_listings: i64,
    pub listings_with_bids: i64,
    pub participating_customers: i64,
    pub total_active_bids: i64,
    pub tied_listings: i64,
    pub highest_bid_total_value: String,
    pub adjusted_bid_total_value: String,
    pub margin_total_value: String,
    pub deduction_skipped_count: i64,
    pub configured_deduction: Option<String>,
    pub effective_deduction: String,
    pub deduction_scope: String,
}

/// Admin overview of all bid sheets and all individual customer submitted files in an auction.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AdminAuctionBidOverviewResponse {
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub total_sheets: i64,
    pub total_listings: i64,
    pub listings_with_bids: i64,
    pub participating_customers: i64,
    pub total_active_bids: i64,
    pub tied_listings: i64,
    pub highest_bid_total_value: String,
    pub adjusted_bid_total_value: String,
    pub total_margin_value: String,
    pub deduction_skipped_count: i64,
    pub global_deduction: Option<String>,
    pub has_any_deductions: bool,
    pub sheets: Vec<AdminBidSheetSummaryResponse>,
    pub customer_files: Vec<CustomerSubmittedFileResponse>,
}

/// Query parameters for admin aggregated highest-bid rows.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct AdminAggregatedBidsQuery {
    pub import_id: Option<Uuid>,
    pub search: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    /// `all`, `with_bids`, `unbid`, `ties_only`.
    pub filter: Option<String>,
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

/// Single row in the admin Aggregated Highest-Bid Excel grid.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AdminAggregatedBidResponse {
    pub auction_item_id: Uuid,
    pub auction_id: Uuid,
    pub auction_batch_id: Uuid,
    pub import_id: Option<Uuid>,
    pub original_filename: String,
    pub original_stem: String,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub cells: BTreeMap<String, String>,
    pub winning_bid_item_id: Option<Uuid>,
    pub winning_customer_id: Option<Uuid>,
    pub winning_username: Option<String>,
    pub winning_unit_price: Option<String>,
    pub extended_total: Option<String>,
    /// Invisible internal deduction applied to this listing's unit price (`"0.00"` if none or skipped).
    pub deduction_amount: String,
    /// Rule amount before Option A skip guard.
    pub configured_deduction: String,
    /// `"manual"`, `"per_customer"`, `"per_file"`, `"global"`, or `"none"`.
    pub deduction_scope: String,
    /// Net Unit Offer Price sent to Verizon (`winning_unit_price - deduction_amount`).
    pub adjusted_unit_price: Option<String>,
    /// Net extended total (`adjusted_unit_price * quantity`).
    pub adjusted_extended_total: Option<String>,
    /// Spread/margin (`(winning_unit_price - adjusted_unit_price) * quantity`).
    pub margin_total: Option<String>,
    /// True when `winning_unit_price <= configured_deduction` and Option A skipped the deduction.
    pub deduction_skipped: bool,
    pub winning_submitted_at: Option<DateTime<Utc>>,
    pub bid_count: i64,
    pub tied_bid_count: i64,
    pub has_tie: bool,
    pub runner_up_price: Option<String>,
    pub has_tie_override: bool,
    pub tie_override_reason: Option<String>,
    pub price_warning_triggered: bool,
    pub price_warning_acknowledged: bool,
    pub price_warning_summary: Option<String>,
}

/// Competing bid row shown when admin clicks a `Listing Id` to inspect all offers or resolve a tie.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CompetingBidResponse {
    pub bid_item_id: Uuid,
    pub bid_id: Uuid,
    pub customer_id: Uuid,
    pub username: String,
    pub full_name: String,
    pub company_name: Option<String>,
    pub unit_offer_price: String,
    pub status: BidItemStatus,
    pub submitted_at: DateTime<Utc>,
    pub revision_count: i64,
    pub is_current_winner: bool,
    pub is_tie_override: bool,
    pub price_warning_triggered: bool,
    pub price_warning_acknowledged: bool,
    pub price_warning_summary: Option<String>,
}

/// Admin tie-override request payload.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct TieOverrideRequest {
    pub selected_bid_item_id: Uuid,
    pub reason: Option<String>,
    /// Award the listing to a bid that is not the leading one.
    #[serde(default)]
    pub force: bool,
}

/// Hand-edited Verizon price for one listing (`None`/blank returns to the commission rule).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct SubmissionPriceRequest {
    pub unit_price: Option<String>,
}

/// Admin preview of one customer's bid sheet for a Verizon file.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AdminCustomerSheetPreviewRow {
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub quantity: i32,
    pub cells: BTreeMap<String, String>,
    pub unit_offer_price: Option<String>,
    pub username: Option<String>,
    pub line_total: Option<String>,
    pub status: Option<BidItemStatus>,
    pub submitted_at: Option<DateTime<Utc>>,
}

/// Per-file deduction rule input for `PUT /api/v1/admin/auctions/{auction_id}/deductions`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct FileDeductionInput {
    pub import_id: Uuid,
    /// Dollar deduction per unit (e.g. `"12.50"` or `"0.00"` to exempt). Set `None`/blank to inherit Global.
    pub deduction_amount: Option<String>,
}

/// Per-bidder commission input. Blank removes the bidder's own rule.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CustomerDeductionInput {
    pub customer_id: Uuid,
    pub deduction_amount: Option<String>,
}

/// One bidder's commission rule in an auction.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BidderDeductionResponse {
    pub customer_id: Uuid,
    pub label: String,
    pub is_offline: bool,
    pub override_amount: Option<String>,
}

/// Save Global (All Aggregation) and/or Per-File invisible unit price deductions for an auction.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateAuctionDeductionsRequest {
    /// Dollar deduction applied to all files without a per-file override (`None`/blank clears Global).
    pub global_deduction: Option<String>,
    #[serde(default)]
    pub file_deductions: Vec<FileDeductionInput>,
    /// Per-bidder commission; takes precedence over file and global amounts. Omit to leave unchanged.
    pub customer_deductions: Option<Vec<CustomerDeductionInput>>,
    /// `highest_bid` or `highest_after_commission`. Omit to leave unchanged.
    pub winner_rule: Option<String>,
    pub notes: Option<String>,
}

/// Per-file deduction summary item returned by `/admin/auctions/{auction_id}/deductions`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FileDeductionResponse {
    pub import_id: Uuid,
    pub original_filename: String,
    pub original_stem: String,
    pub override_amount: Option<String>,
    pub effective_amount: String,
    pub scope: String,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Complete invisible deduction configuration for an auction.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuctionDeductionsResponse {
    pub auction_id: Uuid,
    pub global_deduction: Option<String>,
    pub notes: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
    pub files: Vec<FileDeductionResponse>,
    pub bidders: Vec<BidderDeductionResponse>,
    pub winner_rule: String,
    /// Listings that would go to a different bidder under the other winner rule.
    pub winner_rule_affected_lots: i64,
}
