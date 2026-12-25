use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::shared::PaginationParams;

use super::model::{ColumnMapping, ImportStatus};

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListImportsQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub auction_id: Option<Uuid>,
    pub auction_batch_id: Option<Uuid>,
    pub status: Option<ImportStatus>,
    pub search: Option<String>,
}

impl ListImportsQuery {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImportRowFilter {
    #[default]
    All,
    Valid,
    Errors,
    Edited,
    Deleted,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListImportRowsQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub filter: Option<ImportRowFilter>,
    pub search: Option<String>,
}

impl ListImportRowsQuery {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page.or(Some(50)),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListImportErrorsQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub error_code: Option<String>,
    pub row_number: Option<i32>,
}

impl ListImportErrorsQuery {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page.or(Some(50)),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    #[default]
    Xlsx,
    Csv,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExportVersion {
    #[default]
    Working,
    Original,
    /// Clean sheet sent to bidders, named after the sale (`122226-4T.xlsx`).
    #[serde(rename = "bid_sheet")]
    BidSheet,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ExportImportQuery {
    pub format: Option<ExportFormat>,
    pub version: Option<ExportVersion>,
}

/// Public representation of an Excel/CSV import job and its spreadsheet metadata.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportResponse {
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
    pub status: ImportStatus,
    pub worksheet_name: Option<String>,
    pub available_worksheets: Vec<String>,
    pub original_headers: Vec<String>,
    pub working_headers: Vec<String>,
    pub column_mapping: ColumnMapping,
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

/// Row-level validation error attached to an import job.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportRowErrorResponse {
    pub id: Uuid,
    pub row_number: i32,
    pub source_item_id: Option<String>,
    pub column_name: Option<String>,
    pub error_code: String,
    pub error_message: String,
    pub raw_value: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Single editable row in the spreadsheet workspace, preserving both original and working cells.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportGridRowResponse {
    pub id: Uuid,
    pub row_number: i32,
    pub original_data: BTreeMap<String, String>,
    pub working_data: BTreeMap<String, String>,
    pub is_deleted: bool,
    pub is_added: bool,
    pub is_edited: bool,
    pub is_valid: bool,
    pub errors: Vec<ImportRowErrorResponse>,
}

/// Normalized item preview before database confirmation.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportPreviewItemResponse {
    pub row_number: i32,
    pub source_item_id: String,
    pub model: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub condition: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub reference_price: Option<String>,
    pub attributes: BTreeMap<String, String>,
}

/// Request to switch to a different worksheet inside an uploaded multi-sheet Excel workbook.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateWorksheetRequest {
    pub worksheet_name: String,
}

/// Request to update column mapping and re-run validation.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateColumnMappingRequest {
    pub column_mapping: ColumnMapping,
}

/// Request to add a new column to the working spreadsheet.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AddColumnRequest {
    pub column_name: String,
    #[serde(default)]
    pub default_value: Option<String>,
    #[serde(default)]
    pub insert_after: Option<String>,
}

/// Request to rename an existing column in the working spreadsheet.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RenameColumnRequest {
    pub old_name: String,
    pub new_name: String,
}

/// Request to remove a column from the working spreadsheet (preserves immutable original content).
#[derive(Debug, Deserialize, ToSchema)]
pub struct RemoveColumnRequest {
    pub column_name: String,
}

/// Request to add a new editable row to the working spreadsheet.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AddRowRequest {
    #[serde(default)]
    pub cells: BTreeMap<String, String>,
}

/// Request to edit cells, soft-delete/restore, or reset a single working row back to original values.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateRowRequest {
    #[serde(default)]
    pub cells: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub is_deleted: Option<bool>,
    #[serde(default)]
    pub reset_to_original: Option<bool>,
}

/// Request to confirm and persist validated inventory items into PostgreSQL.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ConfirmImportRequest {
    #[serde(default)]
    pub skip_error_rows: Option<bool>,
    #[serde(default)]
    pub publish_immediately: Option<bool>,
}

/// Response returned after confirming and persisting an import into `auction_items`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ConfirmImportResponse {
    pub import: ImportResponse,
    pub imported_items: u64,
    pub skipped_error_rows: u64,
    pub batch_published: bool,
    pub message: String,
}

/// Reusable saved column mapping template (`import_column_mappings`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ColumnMappingTemplateResponse {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub worksheet_name: Option<String>,
    pub mapping: ColumnMapping,
    pub is_default: bool,
    pub created_by_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateColumnMappingTemplateRequest {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub worksheet_name: Option<String>,
    pub mapping: ColumnMapping,
    #[serde(default)]
    pub is_default: Option<bool>,
}

/// Downloaded file payload returned by service helpers for streaming HTTP responses.
pub struct DownloadFilePayload {
    pub filename: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}
