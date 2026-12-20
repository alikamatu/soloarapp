use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// Availability status of a persisted auction item (`auction_items.availability_status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ItemAvailabilityStatus {
    Draft,
    Published,
    Closed,
    Unavailable,
}

impl ItemAvailabilityStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
            Self::Closed => "closed",
            Self::Unavailable => "unavailable",
        }
    }
}

impl fmt::Display for ItemAvailabilityStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ItemAvailabilityStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "draft" => Ok(Self::Draft),
            "published" => Ok(Self::Published),
            "closed" => Ok(Self::Closed),
            "unavailable" => Ok(Self::Unavailable),
            other => Err(format!("invalid item availability status '{other}'")),
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct InventoryItemRow {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub auction_access_scope: String,
    pub auction_batch_id: Uuid,
    pub batch_name: String,
    pub batch_status: String,
    pub import_id: Option<Uuid>,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub model: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub condition: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub reference_price: Option<Decimal>,
    pub availability_status: String,
    pub raw_row_data: Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct ItemAttributeRow {
    pub auction_item_id: Uuid,
    pub attribute_key: String,
    pub attribute_value: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct BatchFacetRow {
    pub id: Uuid,
    pub batch_name: String,
    pub status: String,
    pub item_count: i64,
}
