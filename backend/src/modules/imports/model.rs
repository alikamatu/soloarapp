use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// Processing status of an uploaded spreadsheet import (`imports.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ImportStatus {
    Uploaded,
    Validating,
    Processing,
    ReadyForReview,
    Published,
    Failed,
}

impl ImportStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uploaded => "UPLOADED",
            Self::Validating => "VALIDATING",
            Self::Processing => "PROCESSING",
            Self::ReadyForReview => "READY_FOR_REVIEW",
            Self::Published => "PUBLISHED",
            Self::Failed => "FAILED",
        }
    }
}

impl fmt::Display for ImportStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ImportStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_uppercase().as_str() {
            "UPLOADED" => Ok(Self::Uploaded),
            "VALIDATING" => Ok(Self::Validating),
            "PROCESSING" => Ok(Self::Processing),
            "READY_FOR_REVIEW" => Ok(Self::ReadyForReview),
            "PUBLISHED" => Ok(Self::Published),
            "FAILED" => Ok(Self::Failed),
            other => Err(format!("invalid import status '{other}'")),
        }
    }
}

/// Supported upload & conversion spreadsheet formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SpreadsheetFormat {
    Xlsx,
    Xls,
    Csv,
}

impl SpreadsheetFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Xlsx => "xlsx",
            Self::Xls => "xls",
            Self::Csv => "csv",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Self::Xls => "application/vnd.ms-excel",
            Self::Csv => "text/csv; charset=utf-8",
        }
    }
}

/// Configurable mapping from canonical inventory fields to worksheet column headers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ColumnMapping {
    #[serde(default)]
    pub source_item_id: Option<String>,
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
    pub quantity: Option<String>,
    #[serde(default)]
    pub reference_price: Option<String>,
    #[serde(default)]
    pub offer_price_column: Option<String>,
}

impl ColumnMapping {
    /// Resolve the customer-editable offer price column header (defaults to `Unit Offer Price`).
    pub fn effective_offer_price_column(&self) -> &str {
        self.offer_price_column
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Unit Offer Price")
    }

    /// Update any mapped field referencing `old_column` to `new_column` when an admin renames a column.
    pub fn rename_column(&mut self, old_column: &str, new_column: &str) {
        let slots = [
            &mut self.source_item_id,
            &mut self.model,
            &mut self.category,
            &mut self.grade,
            &mut self.condition,
            &mut self.description,
            &mut self.quantity,
            &mut self.reference_price,
            &mut self.offer_price_column,
        ];
        for slot in slots {
            if slot.as_deref() == Some(old_column) {
                *slot = Some(new_column.to_string());
            }
        }
    }

    /// Clear any mapped field referencing `deleted_column` when an admin removes a column.
    pub fn remove_column(&mut self, deleted_column: &str) {
        let slots = [
            &mut self.source_item_id,
            &mut self.model,
            &mut self.category,
            &mut self.grade,
            &mut self.condition,
            &mut self.description,
            &mut self.quantity,
            &mut self.reference_price,
            &mut self.offer_price_column,
        ];
        for slot in slots {
            if slot.as_deref() == Some(deleted_column) {
                *slot = None;
            }
        }
    }

    /// Return all currently mapped column headers.
    pub fn mapped_columns(&self) -> Vec<&str> {
        [
            self.source_item_id.as_deref(),
            self.model.as_deref(),
            self.category.as_deref(),
            self.grade.as_deref(),
            self.condition.as_deref(),
            self.description.as_deref(),
            self.quantity.as_deref(),
            self.reference_price.as_deref(),
            self.offer_price_column.as_deref(),
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .collect()
    }
}

/// Database projection for `imports` joined with `original_files`, `auction_batches`, and `auctions`.
#[derive(Debug, Clone, FromRow)]
pub struct ImportRowRecord {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub auction_batch_id: Uuid,
    pub batch_name: String,
    pub batch_status: String,
    pub original_file_id: Uuid,
    pub original_filename: String,
    pub content_type: String,
    pub byte_size: i64,
    pub sha256_checksum: String,
    pub storage_key: String,
    pub status: String,
    pub worksheet_name: Option<String>,
    pub available_worksheets: Value,
    pub original_headers: Value,
    pub working_headers: Value,
    pub column_mapping: Value,
    pub duplicate_file_warning: bool,
    pub total_rows: i32,
    pub valid_rows: i32,
    pub error_rows: i32,
    pub validation_summary: Value,
    pub error_message: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub confirmed_by_email: Option<String>,
    pub confirmed_at: Option<DateTime<Utc>>,
    pub created_by_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Database projection for an editable spreadsheet row in `import_rows`.
#[derive(Debug, Clone, FromRow)]
pub struct ImportGridRow {
    pub id: Uuid,
    pub import_id: Uuid,
    pub row_number: i32,
    pub original_data: Value,
    pub working_data: Value,
    pub is_deleted: bool,
    pub is_added: bool,
    pub is_valid: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Database projection for a persisted validation error in `import_row_errors`.
#[derive(Debug, Clone, FromRow)]
pub struct ImportRowErrorRecord {
    pub id: Uuid,
    pub import_id: Uuid,
    pub row_number: i32,
    pub source_item_id: Option<String>,
    pub column_name: Option<String>,
    pub error_code: String,
    pub error_message: String,
    pub raw_value: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Database projection for reusable mapping templates (`import_column_mappings`).
#[derive(Debug, Clone, FromRow)]
pub struct ColumnMappingTemplateRow {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub worksheet_name: Option<String>,
    pub mapping: Value,
    pub is_default: bool,
    pub created_by_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
