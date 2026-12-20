use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::shared::PaginationParams;

use super::model::ItemAvailabilityStatus;

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InventorySortBy {
    #[default]
    SourceRowNumber,
    SourceItemId,
    Model,
    Grade,
    Quantity,
    ReferencePrice,
    CreatedAt,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDir {
    #[default]
    Asc,
    Desc,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListInventoryItemsQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub search: Option<String>,
    pub grade: Option<String>,
    pub category: Option<String>,
    pub condition: Option<String>,
    pub auction_batch_id: Option<Uuid>,
    pub availability_status: Option<ItemAvailabilityStatus>,
    pub sort_by: Option<InventorySortBy>,
    pub sort_dir: Option<SortDir>,
}

impl ListInventoryItemsQuery {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page,
        }
    }
}

/// Public representation of an auction inventory item in search & listing responses.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct InventoryItemResponse {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_batch_id: Uuid,
    pub batch_name: String,
    pub import_id: Option<Uuid>,
    pub source_item_id: String,
    pub source_row_number: i32,
    pub model: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub condition: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub reference_price: Option<String>,
    pub availability_status: ItemAvailabilityStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Full item detail response including extra spreadsheet attributes and (for admins) raw row snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct InventoryItemDetailResponse {
    #[serde(flatten)]
    pub item: InventoryItemResponse,
    pub attributes: BTreeMap<String, String>,
    pub raw_row_data: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct InventoryBatchFacet {
    pub id: Uuid,
    pub batch_name: String,
    pub status: String,
    pub item_count: i64,
}

/// Dynamic filter facets discovered from an auction's accessible inventory.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct InventoryFacetsResponse {
    pub grades: Vec<String>,
    pub categories: Vec<String>,
    pub conditions: Vec<String>,
    pub batches: Vec<InventoryBatchFacet>,
}

/// Admin payload to edit a persisted inventory item's fields, availability, or custom attributes.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateInventoryItemRequest {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub grade: Option<String>,
    #[serde(default)]
    pub condition: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub quantity: Option<i32>,
    #[serde(default)]
    pub reference_price: Option<String>,
    #[serde(default)]
    pub clear_reference_price: Option<bool>,
    #[serde(default)]
    pub availability_status: Option<ItemAvailabilityStatus>,
    #[serde(default)]
    pub attributes: Option<BTreeMap<String, String>>,
}
