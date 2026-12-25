use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// A customer as the admin sees them on files and invoices.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct BidderResponse {
    pub customer_id: Uuid,
    /// Short name when set, else the username.
    pub label: String,
    pub short_name: Option<String>,
    /// Legal name printed as "Bill To" on Award Invoices.
    pub bill_to_name: String,
    pub username: Option<String>,
    /// `None` for offline bidders, who have no real login email.
    pub email: Option<String>,
    pub is_offline: bool,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateBidderRequest {
    pub short_name: String,
    pub bill_to_name: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateBidderRequest {
    pub short_name: Option<String>,
    pub bill_to_name: Option<String>,
    /// Turns an offline bidder into a platform customer. They set a password through a reset link.
    pub login_email: Option<String>,
}

/// A problem on one row of a returned sheet.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OfflineBidIssue {
    pub row_number: i32,
    pub listing_id: Option<String>,
    pub raw_value: Option<String>,
    pub message: String,
}

/// What an uploaded sheet contains, shown to the admin before anything is saved.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OfflineBidPreview {
    pub filename: String,
    pub import_id: Option<Uuid>,
    pub sale_code: Option<String>,
    /// Bidder recognised from the filename.
    pub customer_id: Option<Uuid>,
    /// `exact` when the name is known, `similar` when it is only a close match, `none` otherwise.
    pub bidder_match: String,
    /// Name found in the filename, offered when creating a new bidder.
    pub suggested_name: Option<String>,
    /// `first_row`, `moved`, or `missing`.
    pub header_position: String,
    pub matched_lots: usize,
    pub priced_lots: usize,
    pub price_warning_count: usize,
    pub total_offer_value: String,
    /// Active bids the recognised bidder already has on this sale.
    pub existing_bid_count: i64,
    pub issues: Vec<OfflineBidIssue>,
}

/// Outcome of saving an uploaded sheet.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OfflineBidUploadResponse {
    pub import_id: Uuid,
    pub sale_code: String,
    pub customer_id: Uuid,
    pub bidder: String,
    pub filename: String,
    pub added: usize,
    pub changed: usize,
    pub unchanged: usize,
    /// Earlier bids on this sale that the new sheet no longer contains.
    pub removed: usize,
    pub price_warning_count: usize,
    pub issues: Vec<OfflineBidIssue>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct EditBidInput {
    pub auction_item_id: Uuid,
    /// Blank removes the bid.
    pub unit_offer_price: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct EditBidderBidsRequest {
    pub entries: Vec<EditBidInput>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct EditBidderBidsResponse {
    pub saved: usize,
    pub removed: usize,
}

/// Sale code, Verizon lot number, and award date used on files and invoices.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SaleDetailsResponse {
    pub import_id: Uuid,
    pub original_filename: String,
    pub sale_code: String,
    pub lot_number: Option<String>,
    pub award_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateSaleDetailsRequest {
    /// Blank returns to the code in the original filename.
    pub sale_code: Option<String>,
    pub lot_number: Option<String>,
    pub award_date: Option<NaiveDate>,
}
