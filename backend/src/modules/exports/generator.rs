use std::collections::{BTreeMap, HashSet};

use chrono::Utc;
use rust_xlsxwriter::{Format, Workbook};

use crate::shared::{AppError, AppResult};

use super::model::ExportFileFormat;

/// Single worksheet payload rendered into Excel (`.xlsx`) or CSV (`.csv`).
#[derive(Debug, Clone)]
pub struct ExportSheetPayload {
    pub sheet_name: String,
    pub headers: Vec<String>,
    pub rows: Vec<BTreeMap<String, String>>,
    /// Column headers formatted as Excel currency numbers (`#,##0.00`).
    pub money_columns: HashSet<String>,
    /// Column headers formatted as Excel integers (`#,##0`).
    pub integer_columns: HashSet<String>,
}

/// Sanitize a worksheet tab name to satisfy Excel's 31-char and forbidden-character constraints,
/// ensuring uniqueness across tabs inside one workbook.
fn unique_excel_sheet_name(raw: &str, used: &mut HashSet<String>, fallback_index: usize) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') && !c.is_control())
        .collect();
    let base = if cleaned.is_empty() {
        format!("Sheet{fallback_index}")
    } else {
        cleaned
    };

    let mut candidate: String = base.chars().take(31).collect();
    let mut suffix = 2_usize;
    while used.contains(&candidate.to_ascii_lowercase()) {
        let tag = format!("_{suffix}");
        let max_base = 31_usize.saturating_sub(tag.len());
        let prefix: String = base.chars().take(max_base).collect();
        candidate = format!("{prefix}{tag}");
        suffix += 1;
    }
    used.insert(candidate.to_ascii_lowercase());
    candidate
}

/// Build an `.xlsx` workbook buffer with one or more formatted worksheets using `rust_xlsxwriter`.
pub fn generate_xlsx_workbook(sheets: &[ExportSheetPayload]) -> AppResult<Vec<u8>> {
    let mut workbook = Workbook::new();
    let header_format = Format::new().set_bold();
    let money_format = Format::new().set_num_format("#,##0.00");
    let integer_format = Format::new().set_num_format("#,##0");

    let mut used_names: HashSet<String> = HashSet::new();

    if sheets.is_empty() {
        let ws = workbook.add_worksheet();
        let _ = ws.set_name("Export");
        return workbook
            .save_to_buffer()
            .map_err(|err| AppError::internal(format!("failed to save empty xlsx workbook: {err}")));
    }

    for (sheet_idx, sheet) in sheets.iter().enumerate() {
        let ws = workbook.add_worksheet();
        let tab_name = unique_excel_sheet_name(&sheet.sheet_name, &mut used_names, sheet_idx + 1);
        let _ = ws.set_name(&tab_name);

        for (col_idx, header) in sheet.headers.iter().enumerate() {
            ws.write_string_with_format(0, col_idx as u16, header, &header_format)
                .map_err(|err| {
                    AppError::internal(format!("failed to write xlsx header '{header}': {err}"))
                })?;
        }

        for (row_idx, row) in sheet.rows.iter().enumerate() {
            let excel_row = (row_idx + 1) as u32;
            for (col_idx, header) in sheet.headers.iter().enumerate() {
                let raw = row.get(header).map(String::as_str).unwrap_or("");
                if raw.is_empty() {
                    continue;
                }

                if sheet.money_columns.contains(header) {
                    if let Ok(num) = raw.replace(['$', ','], "").trim().parse::<f64>() {
                        ws.write_number_with_format(excel_row, col_idx as u16, num, &money_format)
                            .map_err(|err| {
                                AppError::internal(format!(
                                    "failed to write numeric money xlsx cell: {err}"
                                ))
                            })?;
                        continue;
                    }
                } else if sheet.integer_columns.contains(header) {
                    if let Ok(num) = raw.replace(',', "").trim().parse::<i64>() {
                        ws.write_number_with_format(
                            excel_row,
                            col_idx as u16,
                            num as f64,
                            &integer_format,
                        )
                        .map_err(|err| {
                            AppError::internal(format!(
                                "failed to write integer xlsx cell: {err}"
                            ))
                        })?;
                        continue;
                    }
                }

                ws.write_string(excel_row, col_idx as u16, raw).map_err(|err| {
                    AppError::internal(format!("failed to write string xlsx cell: {err}"))
                })?;
            }
        }

        ws.autofit();
    }

    workbook
        .save_to_buffer()
        .map_err(|err| AppError::internal(format!("failed to build xlsx workbook: {err}")))
}

/// Build an RFC-4180 UTF-8 CSV buffer.
pub fn generate_csv_bytes(
    headers: &[String],
    rows: &[BTreeMap<String, String>],
) -> AppResult<Vec<u8>> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record(headers)
        .map_err(|err| AppError::internal(format!("failed to write CSV header row: {err}")))?;

    for row in rows {
        let record: Vec<&str> = headers
            .iter()
            .map(|h| row.get(h).map(String::as_str).unwrap_or(""))
            .collect();
        writer
            .write_record(&record)
            .map_err(|err| AppError::internal(format!("failed to write CSV data row: {err}")))?;
    }

    writer
        .into_inner()
        .map_err(|err| AppError::internal(format!("failed to finalize CSV bytes: {err}")))
}

/// Resolve an admin's custom filename (or saved pattern with tokens) into a safe filename
/// with the exact chosen extension (`.xlsx` or `.csv`).
pub fn resolve_export_filename(
    custom_name: Option<&str>,
    pattern: &str,
    original_stem: &str,
    auction_code: &str,
    username: Option<&str>,
    format: ExportFileFormat,
) -> String {
    let date_token = Utc::now().format("%Y%m%d").to_string();
    let user_token = username.unwrap_or("all");

    let raw_base = match custom_name.map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => custom.to_string(),
        None => pattern
            .replace("{original_name}", original_stem)
            .replace("{auction_code}", auction_code)
            .replace("{date}", &date_token)
            .replace("{username}", user_token),
    };

    // Strip any trailing extension so the selected format always wins cleanly
    let mut stripped = raw_base.trim().to_string();
    let lower = stripped.to_ascii_lowercase();
    for ext in [".xlsx", ".xls", ".csv"] {
        if lower.ends_with(ext) && stripped.len() > ext.len() {
            stripped = stripped[..stripped.len() - ext.len()].to_string();
            break;
        }
    }

    let cleaned: String = stripped
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ' ' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .replace("..", ".")
        .trim_matches(|c: char| c.is_whitespace() || c == '.')
        .chars()
        .take(160)
        .collect();

    let final_stem = if cleaned.is_empty() {
        format!("{original_stem}_export")
    } else {
        cleaned
    };

    format!("{final_stem}.{}", format.as_str())
}

/// Filter columns by an admin's `except columns` exclusion list (case-insensitive),
/// guaranteeing at least one column remains.
pub fn filter_excluded_columns(
    ordered_columns: &[String],
    excluded: &[String],
) -> Vec<String> {
    let excluded_set: HashSet<String> = excluded
        .iter()
        .map(|c| c.trim().to_ascii_lowercase())
        .filter(|c| !c.is_empty())
        .collect();

    ordered_columns
        .iter()
        .filter(|col| !excluded_set.contains(&col.trim().to_ascii_lowercase()))
        .cloned()
        .collect()
}
