use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::model::{ExportFileFormat, ExportStatus, ExportType};

/// Admin saved default export/download settings.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExportSettingsResponse {
    pub default_format: ExportFileFormat,
    pub excluded_columns: Vec<String>,
    pub default_filename_pattern: String,
    pub include_unbid_rows: bool,
    pub preserve_worksheet_name: bool,
    pub multi_sheet_default: bool,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Update admin saved default export/download settings.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpdateExportSettingsRequest {
    pub default_format: ExportFileFormat,
    #[serde(default)]
    pub excluded_columns: Vec<String>,
    pub default_filename_pattern: String,
    pub include_unbid_rows: bool,
    pub preserve_worksheet_name: bool,
    pub multi_sheet_default: bool,
}

/// Descriptor for one selectable/excludable column in the Export Builder.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExportColumnDescriptor {
    pub name: String,
    /// `"verizon_original"` or `"computed"`.
    pub source: String,
    pub default_included_for_verizon: bool,
}

/// Query parameters for discovering available columns for an auction / sheet export.
#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct ExportColumnsQuery {
    pub auction_id: Uuid,
    pub import_id: Option<Uuid>,
    pub export_type: Option<ExportType>,
}

/// Available columns + preset exclusion lists for the Export Builder UI.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AvailableExportColumnsResponse {
    pub columns: Vec<ExportColumnDescriptor>,
    pub verizon_preset_excluded: Vec<String>,
    pub internal_preset_excluded: Vec<String>,
}

/// Request payload to create and store a custom CSV/Excel export (and immutable winner snapshot).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateExportRequest {
    pub auction_id: Uuid,
    /// Optional Verizon bid sheet ID (`None` exports all published sheets in the auction).
    pub import_id: Option<Uuid>,
    /// Required when `export_type == "individual_customer"`.
    pub customer_id: Option<Uuid>,
    #[serde(default = "default_export_type")]
    pub export_type: ExportType,
    /// `xlsx` or `csv` (defaults to admin's saved preference).
    pub format: Option<ExportFileFormat>,
    /// Custom filename chosen by admin (extension added automatically if omitted).
    pub filename: Option<String>,
    /// Columns to exclude (`except columns`) from the exported spreadsheet.
    pub excluded_columns: Option<Vec<String>>,
    /// Keep unbid Verizon rows with blank `Unit Offer Price` (defaults to saved preference / `true`).
    pub include_unbid_rows: Option<bool>,
    /// For full-auction `.xlsx` aggregated exports: create separate worksheet tabs per Verizon file.
    pub multi_sheet: Option<bool>,
    /// Apply admin's configured invisible unit price deductions to exported `Unit Offer Price` (default `true`).
    pub apply_deductions: Option<bool>,
    /// Persist these format / column exclusion / row choices as the admin's default download settings.
    #[serde(default)]
    pub save_as_default: bool,
}

fn default_export_type() -> ExportType {
    ExportType::AggregatedHighest
}

/// Persisted export history entry returned by `/api/v1/exports`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExportResponse {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_reference_code: Option<String>,
    pub auction_batch_id: Option<Uuid>,
    pub import_id: Option<Uuid>,
    pub source_original_filename: Option<String>,
    pub customer_id: Option<Uuid>,
    pub customer_username: Option<String>,
    pub export_type: ExportType,
    pub format: ExportFileFormat,
    pub status: ExportStatus,
    pub filename: String,
    pub original_filename_stem: Option<String>,
    pub sha256_checksum: Option<String>,
    pub byte_size: Option<i64>,
    pub row_count: i32,
    pub aggregation_rule: Option<String>,
    pub excluded_columns: Vec<String>,
    pub included_columns: Vec<String>,
    pub include_unbid_rows: bool,
    pub multi_sheet: bool,
    pub data_snapshot: Value,
    pub error_message: Option<String>,
    pub created_by_email: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub snapshot_count: i64,
}

/// Query parameters for listing export history.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct ListExportsQuery {
    pub auction_id: Option<Uuid>,
    pub export_type: Option<ExportType>,
    pub format: Option<ExportFileFormat>,
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

/// Query parameters for viewing/searching an export's permanent highest-bid winner snapshot.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct ListSnapshotsQuery {
    pub search: Option<String>,
    pub winners_only: Option<bool>,
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

/// Query parameters for downloading a snapshot as `.xlsx` or `.csv`.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct DownloadSnapshotQuery {
    pub format: Option<String>,
    pub winners_only: Option<bool>,
}

/// Single immutable highest-bid winner attribution snapshot row (`highest_bid_snapshots`).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct HighestBidSnapshotResponse {
    pub id: Uuid,
    pub export_id: Uuid,
    pub auction_id: Uuid,
    pub import_id: Option<Uuid>,
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub original_filename: String,
    pub worksheet_name: Option<String>,
    pub quantity: i32,
    pub winning_bid_item_id: Option<Uuid>,
    pub winning_customer_id: Option<Uuid>,
    pub winning_username: Option<String>,
    pub winning_unit_price: Option<String>,
    pub extended_total: Option<String>,
    pub deduction_amount: String,
    pub deduction_scope: String,
    pub adjusted_unit_price: Option<String>,
    pub adjusted_extended_total: Option<String>,
    pub bid_count: i32,
    pub runner_up_price: Option<String>,
    pub has_tie: bool,
    pub row_snapshot: BTreeMap<String, String>,
    pub created_at: DateTime<Utc>,
}
