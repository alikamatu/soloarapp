use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::modules::auth::UserStatus;
use crate::modules::users::dto::UserActivityResponse;
use crate::shared::PaginationParams;

use super::model::{AuctionAccessScope, AuctionStatus, BatchStatus};

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuctionSortBy {
    #[default]
    CreatedAt,
    ClosesAt,
    PublishedAt,
    Title,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDir {
    Asc,
    #[default]
    Desc,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListAuctionsQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub status: Option<AuctionStatus>,
    pub access_scope: Option<AuctionAccessScope>,
    pub search: Option<String>,
    pub sort_by: Option<AuctionSortBy>,
    pub sort_dir: Option<SortDir>,
}

impl ListAuctionsQuery {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page,
        }
    }
}

/// Public representation of an auction returned in listings and lifecycle mutations.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionResponse {
    pub id: Uuid,
    pub title: String,
    pub reference_code: Option<String>,
    pub description: Option<String>,
    pub status: AuctionStatus,
    pub access_scope: AuctionAccessScope,
    pub timezone: String,
    pub opens_at: Option<DateTime<Utc>>,
    pub closes_at: Option<DateTime<Utc>>,
    pub published_at: Option<DateTime<Utc>>,
    pub closed_at: Option<DateTime<Utc>>,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_by_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub batch_count: i64,
    pub published_batch_count: i64,
    pub item_count: i64,
    pub published_item_count: i64,
    pub bid_count: i64,
    pub selected_customer_count: i64,
}

/// Batch representation inside an auction.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionBatchResponse {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub batch_name: String,
    pub batch_date: Option<NaiveDate>,
    pub status: BatchStatus,
    pub published_at: Option<DateTime<Utc>>,
    pub created_by_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub item_count: i64,
    pub published_item_count: i64,
    pub import_count: i64,
}

/// Customer granted explicit access to a `selected_customers` auction.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionCustomerAccessResponse {
    pub customer_id: Uuid,
    pub username: Option<String>,
    pub email: String,
    pub full_name: String,
    pub company_name: Option<String>,
    pub status: UserStatus,
    pub granted_by_email: Option<String>,
    pub granted_at: DateTime<Utc>,
}

/// Full auction detail payload including its batches and (for admins) selected customers.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionDetailResponse {
    #[serde(flatten)]
    pub auction: AuctionResponse,
    pub batches: Vec<AuctionBatchResponse>,
    pub selected_customers: Vec<AuctionCustomerAccessResponse>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionAccessControlResponse {
    pub auction_id: Uuid,
    pub access_scope: AuctionAccessScope,
    pub customers: Vec<AuctionCustomerAccessResponse>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionDashboardStats {
    pub total_auctions: u64,
    pub draft_auctions: u64,
    pub published_auctions: u64,
    pub closed_auctions: u64,
    pub archived_auctions: u64,
    pub closing_within_48h: u64,
    pub total_batches: u64,
    pub draft_batches: u64,
    pub published_batches: u64,
    pub total_items: u64,
    pub published_items: u64,
    pub total_bids: u64,
    pub active_customers: u64,
    pub pending_customers: u64,
    pub pending_imports: u64,
    pub failed_imports: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionDashboardSummaryResponse {
    pub stats: AuctionDashboardStats,
    pub closing_soon: Vec<AuctionResponse>,
    pub draft_queue: Vec<AuctionResponse>,
    pub recent_auctions: Vec<AuctionResponse>,
    pub recent_activity: Vec<UserActivityResponse>,
}

/// Admin payload to create a new draft auction (optionally with initial customer access and first daily batch).
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateAuctionRequest {
    pub title: String,
    #[serde(default)]
    pub reference_code: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub access_scope: Option<AuctionAccessScope>,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub opens_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub closes_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub customer_ids: Option<Vec<Uuid>>,
    #[serde(default)]
    pub initial_batch_name: Option<String>,
    #[serde(default)]
    pub initial_batch_date: Option<NaiveDate>,
}

/// Admin payload to edit an auction's metadata, schedule, or access scope (blocked once archived).
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateAuctionRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub reference_code: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub access_scope: Option<AuctionAccessScope>,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub opens_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub clear_opens_at: Option<bool>,
    #[serde(default)]
    pub closes_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub clear_closes_at: Option<bool>,
}

/// Admin payload when publishing a draft auction.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct PublishAuctionRequest {
    #[serde(default)]
    pub publish_all_batches: Option<bool>,
    #[serde(default)]
    pub batch_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionLifecycleOutcomeResponse {
    pub auction: AuctionResponse,
    pub affected_batches: u64,
    pub affected_items: u64,
    pub locked_bids: u64,
    pub message: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateBatchRequest {
    pub batch_name: String,
    #[serde(default)]
    pub batch_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateBatchRequest {
    #[serde(default)]
    pub batch_name: Option<String>,
    #[serde(default)]
    pub batch_date: Option<NaiveDate>,
    #[serde(default)]
    pub clear_batch_date: Option<bool>,
    #[serde(default)]
    pub status: Option<BatchStatus>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateAuctionAccessRequest {
    pub access_scope: AuctionAccessScope,
    #[serde(default)]
    pub customer_ids: Vec<Uuid>,
}
