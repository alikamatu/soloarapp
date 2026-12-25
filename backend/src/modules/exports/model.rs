use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

/// Export dataset type (`exports.export_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportType {
    AggregatedHighest,
    IndividualCustomer,
    AllBidsDetail,
    /// Aggregated winners in the `{sale}-WESS.xlsx` layout.
    WessSubmission,
    /// Verizon's own sheet with the final prices filled in.
    VerizonSheet,
}

impl ExportType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AggregatedHighest => "aggregated_highest",
            Self::IndividualCustomer => "individual_customer",
            Self::AllBidsDetail => "all_bids_detail",
            Self::WessSubmission => "wess_submission",
            Self::VerizonSheet => "verizon_sheet",
        }
    }

    /// Exports that hold one winner per listing, and so are kept as snapshots for award matching.
    pub fn is_aggregated(self) -> bool {
        matches!(
            self,
            Self::AggregatedHighest | Self::WessSubmission | Self::VerizonSheet
        )
    }
}

impl fmt::Display for ExportType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ExportType {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "aggregated_highest" => Ok(Self::AggregatedHighest),
            "individual_customer" => Ok(Self::IndividualCustomer),
            "all_bids_detail" => Ok(Self::AllBidsDetail),
            "wess_submission" => Ok(Self::WessSubmission),
            "verizon_sheet" => Ok(Self::VerizonSheet),
            other => Err(format!("invalid export type '{other}'")),
        }
    }
}

/// Output spreadsheet file format (`exports.format`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ExportFileFormat {
    Xlsx,
    Csv,
}

impl ExportFileFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Xlsx => "xlsx",
            Self::Csv => "csv",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Self::Csv => "text/csv; charset=utf-8",
        }
    }
}

impl FromStr for ExportFileFormat {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "xlsx" | "excel" => Ok(Self::Xlsx),
            "csv" => Ok(Self::Csv),
            other => Err(format!("invalid export format '{other}'")),
        }
    }
}

/// Export job status (`exports.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExportStatus {
    Pending,
    Processing,
    Completed,
    Failed,
}

impl FromStr for ExportStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_uppercase().as_str() {
            "PENDING" => Ok(Self::Pending),
            "PROCESSING" => Ok(Self::Processing),
            "COMPLETED" => Ok(Self::Completed),
            "FAILED" => Ok(Self::Failed),
            other => Err(format!("invalid export status '{other}'")),
        }
    }
}

/// Persisted admin default export settings (`export_preferences`).
#[derive(Debug, Clone, FromRow)]
pub struct ExportPreferenceRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub default_format: String,
    pub excluded_columns: Value,
    pub default_filename_pattern: String,
    pub include_unbid_rows: bool,
    pub preserve_worksheet_name: bool,
    pub multi_sheet_default: bool,
    pub updated_at: DateTime<Utc>,
}

/// Database projection for an export record joined with auction, source sheet, customer, and snapshot count.
#[derive(Debug, Clone, FromRow)]
pub struct ExportRecordRow {
    pub id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_reference_code: Option<String>,
    pub auction_batch_id: Option<Uuid>,
    pub import_id: Option<Uuid>,
    pub source_original_filename: Option<String>,
    pub customer_id: Option<Uuid>,
    pub customer_username: Option<String>,
    pub export_type: String,
    pub format: String,
    pub status: String,
    pub filename: String,
    pub original_filename_stem: Option<String>,
    pub storage_key: Option<String>,
    pub sha256_checksum: Option<String>,
    pub byte_size: Option<i64>,
    pub row_count: i32,
    pub aggregation_rule: Option<String>,
    pub excluded_columns: Value,
    pub included_columns: Value,
    pub include_unbid_rows: bool,
    pub multi_sheet: bool,
    pub data_snapshot: Value,
    pub error_message: Option<String>,
    pub created_by_email: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub snapshot_count: i64,
}

/// Immutable highest-bid winner snapshot record (`highest_bid_snapshots`).
#[derive(Debug, Clone, FromRow)]
pub struct HighestBidSnapshotRow {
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
    pub winning_unit_price: Option<Decimal>,
    pub extended_total: Option<Decimal>,
    pub deduction_amount: Decimal,
    pub deduction_scope: String,
    pub adjusted_unit_price: Option<Decimal>,
    pub adjusted_extended_total: Option<Decimal>,
    pub bid_count: i32,
    pub runner_up_price: Option<Decimal>,
    pub has_tie: bool,
    pub row_snapshot: Value,
    pub created_at: DateTime<Utc>,
}

/// Input draft used when writing `highest_bid_snapshots` atomically alongside an aggregated export.
#[derive(Debug, Clone)]
pub struct HighestBidSnapshotDraft {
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
    pub winning_unit_price: Option<Decimal>,
    pub extended_total: Option<Decimal>,
    pub deduction_amount: Decimal,
    pub deduction_scope: String,
    pub adjusted_unit_price: Option<Decimal>,
    pub adjusted_extended_total: Option<Decimal>,
    pub bid_count: i32,
    pub runner_up_price: Option<Decimal>,
    pub has_tie: bool,
    pub row_snapshot: Value,
}
