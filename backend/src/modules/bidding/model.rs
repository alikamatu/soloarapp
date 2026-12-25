use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// Status of an active or historical bid item (`bid_items.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BidItemStatus {
    Submitted,
    Revised,
    Withdrawn,
    Locked,
}

impl BidItemStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Submitted => "submitted",
            Self::Revised => "revised",
            Self::Withdrawn => "withdrawn",
            Self::Locked => "locked",
        }
    }
}

impl fmt::Display for BidItemStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BidItemStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "submitted" => Ok(Self::Submitted),
            "revised" => Ok(Self::Revised),
            "withdrawn" => Ok(Self::Withdrawn),
            "locked" => Ok(Self::Locked),
            other => Err(format!("invalid bid item status '{other}'")),
        }
    }
}

/// Bid submission channel mode (`bids.submission_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BidSubmissionType {
    Individual,
    Bulk,
}

impl BidSubmissionType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Individual => "individual",
            Self::Bulk => "bulk",
        }
    }
}

/// Auction eligibility row checked before reading or mutating bids.
#[derive(Debug, Clone, FromRow)]
pub struct AuctionBiddingContextRow {
    pub id: Uuid,
    pub title: String,
    pub reference_code: Option<String>,
    pub status: String,
    pub access_scope: String,
    pub opens_at: Option<DateTime<Utc>>,
    pub closes_at: Option<DateTime<Utc>>,
}

/// Published Verizon bid sheet (one confirmed import) visible to a customer.
#[derive(Debug, Clone, FromRow)]
pub struct CustomerBidSheetRow {
    pub import_id: Uuid,
    pub auction_id: Uuid,
    pub auction_batch_id: Uuid,
    pub batch_name: String,
    pub batch_status: String,
    pub original_filename: String,
    pub worksheet_name: Option<String>,
    pub working_headers: Value,
    pub column_mapping: Value,
    pub total_listings: i64,
    pub submitted_count: i64,
    pub draft_count: i64,
    pub submitted_total_value: Decimal,
    pub draft_total_value: Decimal,
    pub last_submitted_at: Option<DateTime<Utc>>,
    pub last_draft_at: Option<DateTime<Utc>>,
}

/// Single Excel-grid row for customer bidding (Verizon item + customer's own draft/submitted bid).
#[derive(Debug, Clone, FromRow)]
pub struct BidSheetGridItemRow {
    pub auction_item_id: Uuid,
    pub auction_id: Uuid,
    pub auction_batch_id: Uuid,
    pub import_id: Uuid,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub model: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub condition: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub availability_status: String,
    pub raw_row_data: Value,
    pub active_bid_item_id: Option<Uuid>,
    pub submitted_amount: Option<Decimal>,
    pub submitted_status: Option<String>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub submitted_username: Option<String>,
    pub draft_amount: Option<Decimal>,
    pub draft_updated_at: Option<DateTime<Utc>>,
}

/// Existing active bid item row locked inside a submission/revision transaction.
#[derive(Debug, Clone, FromRow)]
pub struct ActiveBidItemRow {
    pub id: Uuid,
    pub bid_id: Uuid,
    pub auction_id: Uuid,
    pub auction_item_id: Uuid,
    pub import_id: Option<Uuid>,
    pub customer_id: Uuid,
    pub submitted_username: String,
    pub amount: Decimal,
    pub status: String,
    pub submitted_at: DateTime<Utc>,
}

/// Auction item context verified during draft save and bid submission.
#[derive(Debug, Clone, FromRow)]
pub struct TargetAuctionItemRow {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub auction_batch_id: Uuid,
    pub import_id: Option<Uuid>,
    pub source_item_id: String,
    pub quantity: i32,
    pub availability_status: String,
    pub batch_status: String,
}

/// Pending draft entry read during file/bulk submission.
#[derive(Debug, Clone, FromRow)]
pub struct PendingDraftRow {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub import_id: Uuid,
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub quantity: i32,
    pub draft_amount: Decimal,
    pub original_filename: String,
    pub availability_status: String,
    pub batch_status: String,
}

/// Summary of one customer's submitted bid file (used in customer My Bids and admin Individual Files).
#[derive(Debug, Clone, FromRow)]
pub struct CustomerSubmittedFileRow {
    pub import_id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub auction_batch_id: Uuid,
    pub original_filename: String,
    pub worksheet_name: Option<String>,
    pub customer_id: Uuid,
    pub username: String,
    pub is_offline: bool,
    pub source_filename: Option<String>,
    pub sale_code: Option<String>,
    pub customer_full_name: String,
    pub customer_company_name: Option<String>,
    pub bid_count: i64,
    pub total_units: i64,
    pub total_offer_value: Decimal,
    pub last_submitted_at: DateTime<Utc>,
    pub has_locked_bids: bool,
}

/// Detailed customer bid row for `/bids/my-bids`.
#[derive(Debug, Clone, FromRow)]
pub struct MyBidItemHistoryRow {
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
    pub amount: Decimal,
    pub status: String,
    pub submitted_username: String,
    pub submitted_at: DateTime<Utc>,
    pub revision_count: i64,
}

/// Immutable bid revision history row.
#[derive(Debug, Clone, FromRow)]
pub struct BidRevisionRow {
    pub id: Uuid,
    pub bid_item_id: Uuid,
    pub revision_number: i32,
    pub previous_amount: Decimal,
    pub new_amount: Decimal,
    pub reason: Option<String>,
    pub changed_by_username: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Admin auction-level KPI summary across all Verizon sheets.
#[derive(Debug, Clone, FromRow)]
pub struct AdminAuctionBidOverviewRow {
    pub total_sheets: i64,
    pub total_listings: i64,
    pub listings_with_bids: i64,
    pub participating_customers: i64,
    pub total_active_bids: i64,
    pub tied_listings: i64,
    pub highest_bid_total_value: Decimal,
}

/// Admin per-sheet bid summary row.
#[derive(Debug, Clone, FromRow)]
pub struct AdminBidSheetSummaryRow {
    pub import_id: Uuid,
    pub auction_batch_id: Uuid,
    pub batch_name: String,
    pub original_filename: String,
    pub worksheet_name: Option<String>,
    pub working_headers: Value,
    pub column_mapping: Value,
    pub total_listings: i64,
    pub listings_with_bids: i64,
    pub participating_customers: i64,
    pub total_active_bids: i64,
    pub tied_listings: i64,
    pub highest_bid_total_value: Decimal,
}

/// Admin aggregated highest-bid row per `Listing Id` (used in both UI grid and export engine!).
#[derive(Debug, Clone, FromRow)]
pub struct AdminAggregatedBidRow {
    pub auction_item_id: Uuid,
    pub auction_id: Uuid,
    pub auction_batch_id: Uuid,
    pub import_id: Option<Uuid>,
    pub original_filename: String,
    pub worksheet_name: Option<String>,
    pub working_headers: Value,
    pub column_mapping: Value,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub raw_row_data: Value,
    pub winning_bid_item_id: Option<Uuid>,
    pub winning_customer_id: Option<Uuid>,
    pub winning_username: Option<String>,
    pub winning_unit_price: Option<Decimal>,
    pub winning_submitted_at: Option<DateTime<Utc>>,
    pub bid_count: i64,
    pub tied_bid_count: i64,
    pub runner_up_price: Option<Decimal>,
    pub has_tie_override: bool,
    pub tie_override_reason: Option<String>,
    pub price_warning_triggered: bool,
    pub price_warning_acknowledged: bool,
    pub price_warning_details: Option<Value>,
}

/// Competing bid detail row for admin inspection & tie-breaking on a single `Listing Id`.
#[derive(Debug, Clone, FromRow)]
pub struct CompetingBidRow {
    pub bid_item_id: Uuid,
    pub bid_id: Uuid,
    pub customer_id: Uuid,
    pub username: String,
    pub full_name: String,
    pub company_name: Option<String>,
    pub amount: Decimal,
    pub status: String,
    pub submitted_at: DateTime<Utc>,
    pub revision_count: i64,
    pub is_current_winner: bool,
    pub is_tie_override: bool,
    pub rank_amount: Decimal,
    pub max_rank_amount: Decimal,
    pub price_warning_triggered: bool,
    pub price_warning_acknowledged: bool,
    pub price_warning_details: Option<Value>,
}

/// All-bids flat row for admin audit export (`all_bids_detail`).
#[derive(Debug, Clone, FromRow)]
pub struct AdminAllBidDetailRow {
    pub bid_item_id: Uuid,
    pub auction_item_id: Uuid,
    pub import_id: Option<Uuid>,
    pub original_filename: String,
    pub worksheet_name: Option<String>,
    pub working_headers: Value,
    pub column_mapping: Value,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub quantity: i32,
    pub raw_row_data: Value,
    pub customer_id: Uuid,
    pub username: String,
    pub amount: Decimal,
    pub status: String,
    pub submitted_at: DateTime<Utc>,
    pub is_highest: bool,
}

/// Sheet metadata row for downloading individual customer files or generating exports.
#[derive(Debug, Clone, FromRow)]
pub struct BidSheetMetaRow {
    pub sale_code: Option<String>,
    pub import_id: Uuid,
    pub auction_id: Uuid,
    pub auction_batch_id: Uuid,
    pub original_filename: String,
    pub worksheet_name: Option<String>,
    pub working_headers: Value,
    pub column_mapping: Value,
}

impl BidSheetMetaRow {
    /// Sale code set by an admin, else the one in the uploaded filename.
    pub fn sale_code(&self) -> String {
        self.sale_code.clone().unwrap_or_else(|| {
            crate::modules::bidders::naming::sale_code_from_filename(&self.original_filename)
        })
    }
}

/// Individual customer sheet export row (all listings of a sheet left-joined with one customer's active bids).
#[derive(Debug, Clone, FromRow)]
pub struct IndividualCustomerSheetRow {
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub quantity: i32,
    pub raw_row_data: Value,
    pub amount: Option<Decimal>,
    pub submitted_username: Option<String>,
    pub status: Option<String>,
    pub submitted_at: Option<DateTime<Utc>>,
}

/// Admin-only invisible unit price deduction rule (`auction_bid_deductions`).
/// With neither ID set it applies auction-wide; `import_id` targets one Verizon file, `customer_id` one bidder.
#[derive(Debug, Clone, FromRow)]
pub struct AuctionBidDeductionRow {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub import_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub deduction_amount: Decimal,
    pub notes: Option<String>,
    pub updated_by: Option<Uuid>,
    pub updated_at: DateTime<Utc>,
}
