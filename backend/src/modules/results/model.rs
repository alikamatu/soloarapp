use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// Outcome status of an auction listing (`auction_results.outcome_status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeStatus {
    Won,
    Lost,
    Unsold,
    Cancelled,
    Pending,
}

impl OutcomeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Won => "won",
            Self::Lost => "lost",
            Self::Unsold => "unsold",
            Self::Cancelled => "cancelled",
            Self::Pending => "pending",
        }
    }
}

impl fmt::Display for OutcomeStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for OutcomeStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "won" => Ok(Self::Won),
            "lost" => Ok(Self::Lost),
            "unsold" => Ok(Self::Unsold),
            "cancelled" => Ok(Self::Cancelled),
            "pending" => Ok(Self::Pending),
            other => Err(format!("invalid outcome status '{other}'")),
        }
    }
}

/// Persisted current auction result joined with listing, source Verizon file, and winning customer.
#[derive(Debug, Clone, FromRow)]
pub struct AuctionResultRecordRow {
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
    pub raw_row_data: Value,
    pub winning_customer_id: Option<Uuid>,
    pub winning_username: Option<String>,
    pub winning_full_name: Option<String>,
    pub winning_company_name: Option<String>,
    pub winning_bid_item_id: Option<Uuid>,
    pub winning_bid_amount: Option<Decimal>,
    pub verizon_award_price: Option<Decimal>,
    pub applied_deduction: Decimal,
    pub final_price: Option<Decimal>,
    pub outcome_status: String,
    pub result_date: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

/// Grouped per-customer won summary for an auction.
#[derive(Debug, Clone, FromRow)]
pub struct CustomerWinnerSummaryRow {
    pub winning_customer_id: Uuid,
    pub winning_username: String,
    pub full_name: String,
    pub email: String,
    pub company_name: Option<String>,
    pub won_listings: i64,
    pub total_units: i64,
    pub total_won_value: Decimal,
    pub verizon_cost_total: Decimal,
    pub margin_total: Decimal,
}
