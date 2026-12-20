use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// Auction event lifecycle status persisted in `auctions.status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum AuctionStatus {
    Draft,
    Published,
    Closed,
    Archived,
}

impl AuctionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
            Self::Closed => "closed",
            Self::Archived => "archived",
        }
    }
}

impl fmt::Display for AuctionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuctionStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "draft" => Ok(Self::Draft),
            "published" => Ok(Self::Published),
            "closed" => Ok(Self::Closed),
            "archived" => Ok(Self::Archived),
            other => Err(format!("invalid auction status '{other}'")),
        }
    }
}

/// Customer publication visibility scope persisted in `auctions.access_scope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuctionAccessScope {
    #[default]
    AllCustomers,
    SelectedCustomers,
}

impl AuctionAccessScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AllCustomers => "all_customers",
            Self::SelectedCustomers => "selected_customers",
        }
    }
}

impl fmt::Display for AuctionAccessScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AuctionAccessScope {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "all_customers" => Ok(Self::AllCustomers),
            "selected_customers" => Ok(Self::SelectedCustomers),
            other => Err(format!("invalid auction access scope '{other}'")),
        }
    }
}

/// Batch lifecycle status persisted in `auction_batches.status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BatchStatus {
    Draft,
    ReadyForReview,
    Published,
    Closed,
    Archived,
}

impl BatchStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::ReadyForReview => "ready_for_review",
            Self::Published => "published",
            Self::Closed => "closed",
            Self::Archived => "archived",
        }
    }
}

impl fmt::Display for BatchStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BatchStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "draft" => Ok(Self::Draft),
            "ready_for_review" => Ok(Self::ReadyForReview),
            "published" => Ok(Self::Published),
            "closed" => Ok(Self::Closed),
            "archived" => Ok(Self::Archived),
            other => Err(format!("invalid batch status '{other}'")),
        }
    }
}

/// Database projection for an auction event with live aggregated counts.
#[derive(Debug, Clone, FromRow)]
pub struct AuctionRow {
    pub id: Uuid,
    pub title: String,
    pub reference_code: Option<String>,
    pub description: Option<String>,
    pub status: String,
    pub access_scope: String,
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

/// Database projection for a daily/separate auction batch.
#[derive(Debug, Clone, FromRow)]
pub struct AuctionBatchRow {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub batch_name: String,
    pub batch_date: Option<NaiveDate>,
    pub status: String,
    pub published_at: Option<DateTime<Utc>>,
    pub created_by_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub item_count: i64,
    pub published_item_count: i64,
    pub import_count: i64,
}

/// Database projection for a customer granted explicit access to a private auction.
#[derive(Debug, Clone, FromRow)]
pub struct AuctionCustomerAccessRow {
    pub customer_id: Uuid,
    pub username: Option<String>,
    pub email: String,
    pub full_name: String,
    pub company_name: Option<String>,
    pub status: String,
    pub granted_by_email: Option<String>,
    pub granted_at: DateTime<Utc>,
}

/// Aggregate counters rendered on the Administrator Auction Dashboard.
#[derive(Debug, Clone, FromRow)]
pub struct AuctionDashboardStatsRow {
    pub total_auctions: i64,
    pub draft_auctions: i64,
    pub published_auctions: i64,
    pub closed_auctions: i64,
    pub archived_auctions: i64,
    pub closing_within_48h: i64,
    pub total_batches: i64,
    pub draft_batches: i64,
    pub published_batches: i64,
    pub total_items: i64,
    pub published_items: i64,
    pub total_bids: i64,
    pub active_customers: i64,
    pub pending_customers: i64,
    pub pending_imports: i64,
    pub failed_imports: i64,
}
