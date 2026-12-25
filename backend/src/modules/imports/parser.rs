use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Cursor;
use std::str::FromStr;

use calamine::{open_workbook_auto_from_rs, Data, Reader};
use rust_decimal::Decimal;
use rust_xlsxwriter::{Format, Workbook};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::shared::{AppError, AppResult, FieldError};

use super::model::{ColumnMapping, ImportRowErrorRecord, SpreadsheetFormat};

pub const MAX_SPREADSHEET_COLUMNS: usize = 200;
pub const MAX_SPREADSHEET_ROWS: usize = 50_000;

/// Single parsed row extracted from an uploaded workbook or CSV.
#[derive(Debug, Clone)]
pub struct ParsedSourceRow {
    pub row_number: i32,
    pub cells: BTreeMap<String, String>,
}

/// Complete parsed worksheet ready for persistence into `imports` and `import_rows`.
#[derive(Debug, Clone)]
pub struct ParsedSpreadsheet {
    pub format: SpreadsheetFormat,
    pub available_worksheets: Vec<String>,
    pub selected_worksheet: String,
    pub headers: Vec<String>,
    pub rows: Vec<ParsedSourceRow>,
}

/// Input row fed into the normalization & validation engine.
#[derive(Debug, Clone)]
pub struct WorkingRowInput {
    pub id: Uuid,
    pub row_number: i32,
    pub original_data: BTreeMap<String, String>,
    pub working_data: BTreeMap<String, String>,
    pub is_deleted: bool,
    pub is_added: bool,
}

/// Draft row-level error to persist in `import_row_errors`.
#[derive(Debug, Clone)]
pub struct RowErrorDraft {
    pub row_number: i32,
    pub source_item_id: Option<String>,
    pub column_name: Option<String>,
    pub error_code: String,
    pub error_message: String,
    pub raw_value: Option<String>,
}

/// Validated & normalized inventory item ready to persist into `auction_items` + `item_attributes`.
#[derive(Debug, Clone)]
pub struct NormalizedItemDraft {
    pub row_id: Uuid,
    pub row_number: i32,
    pub source_item_id: String,
    pub model: Option<String>,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub condition: Option<String>,
    pub description: Option<String>,
    pub quantity: i32,
    pub reference_price: Option<Decimal>,
    pub attributes: Vec<(String, String)>,
    pub raw_row_data: Value,
}

/// Aggregate result of validating all working rows of an import.
#[derive(Debug, Clone)]
pub struct ValidationOutcome {
    pub total_active_rows: i32,
    pub valid_rows: i32,
    pub error_rows: i32,
    pub errors: Vec<RowErrorDraft>,
    pub normalized_items: Vec<NormalizedItemDraft>,
    pub row_validity: Vec<(Uuid, bool)>,
    pub summary: Value,
}

/// Detect and validate uploaded spreadsheet file format by extension AND magic bytes.
pub fn detect_and_validate_format(
    filename: &str,
    bytes: &[u8],
    max_bytes: usize,
) -> AppResult<SpreadsheetFormat> {
    if bytes.is_empty() {
        return Err(AppError::validation_fields(
            "Uploaded file is empty",
            vec![FieldError::with_code(
                "file",
                "EMPTY_FILE",
                "Select a non-empty .xlsx, .xls, or .csv file",
            )],
        ));
    }

    if bytes.len() > max_bytes {
        let max_mb = max_bytes / (1024 * 1024);
        return Err(AppError::validation_fields(
            format!("File exceeds the {max_mb} MB upload limit"),
            vec![FieldError::with_code(
                "file",
                "FILE_TOO_LARGE",
                format!("Maximum allowed file size is {max_mb} MB"),
            )],
        ));
    }

    let lower = filename.trim().to_ascii_lowercase();
    let format = if lower.ends_with(".xlsx") {
        SpreadsheetFormat::Xlsx
    } else if lower.ends_with(".xls") {
        SpreadsheetFormat::Xls
    } else if lower.ends_with(".csv") {
        SpreadsheetFormat::Csv
    } else {
        return Err(AppError::validation_fields(
            "Unsupported file extension",
            vec![FieldError::with_code(
                "file",
                "UNSUPPORTED_FORMAT",
                "Upload a valid Excel (.xlsx, .xls) or CSV (.csv) spreadsheet",
            )],
        ));
    };

    match format {
        SpreadsheetFormat::Xlsx => {
            // OOXML `.xlsx` is a ZIP archive starting with `PK\x03\x04` or `PK\x05\x06`
            let valid_zip = bytes.len() >= 4
                && bytes[0] == 0x50
                && bytes[1] == 0x4B
                && matches!((bytes[2], bytes[3]), (0x03, 0x04) | (0x05, 0x06));
            if !valid_zip {
                return Err(AppError::validation_fields(
                    "File content does not match a valid .xlsx Excel workbook",
                    vec![FieldError::with_code(
                        "file",
                        "INVALID_XLSX_SIGNATURE",
                        "The file header is not a valid .xlsx workbook",
                    )],
                ));
            }
        }
        SpreadsheetFormat::Xls => {
            // Legacy BIFF `.xls` uses OLE2 Compound File header `D0 CF 11 E0`
            let valid_ole = bytes.len() >= 4
                && bytes[0] == 0xD0
                && bytes[1] == 0xCF
                && bytes[2] == 0x11
                && bytes[3] == 0xE0;
            if !valid_ole {
                return Err(AppError::validation_fields(
                    "File content does not match a valid .xls Excel workbook",
                    vec![FieldError::with_code(
                        "file",
                        "INVALID_XLS_SIGNATURE",
                        "The file header is not a valid .xls workbook",
                    )],
                ));
            }
        }
        SpreadsheetFormat::Csv => {
            if bytes.contains(&0x00) {
                return Err(AppError::validation_fields(
                    "CSV file appears to contain binary data",
                    vec![FieldError::with_code(
                        "file",
                        "INVALID_CSV_CONTENT",
                        "Upload a plain-text UTF-8 CSV file",
                    )],
                ));
            }
            let text_slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            if std::str::from_utf8(text_slice).is_err() {
                return Err(AppError::validation_fields(
                    "CSV file must be UTF-8 encoded",
                    vec![FieldError::with_code(
                        "file",
                        "INVALID_UTF8",
                        "Save your CSV file using UTF-8 encoding and try again",
                    )],
                ));
            }
        }
    }

    Ok(format)
}

/// Sanitize a filename to strip path components and unsafe characters while keeping readability.
pub fn sanitize_upload_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("spreadsheet.xlsx");
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string();

    let collapsed = cleaned.replace("..", ".");
    let limited: String = collapsed.chars().take(180).collect();
    if limited.is_empty() {
        "spreadsheet.xlsx".to_string()
    } else {
        limited
    }
}

/// Sanitize and deduplicate worksheet column header labels.
pub fn normalize_headers(raw_headers: &[String]) -> AppResult<Vec<String>> {
    if raw_headers.is_empty() {
        return Err(AppError::validation_fields(
            "Spreadsheet contains no columns",
            vec![FieldError::with_code(
                "file",
                "NO_HEADERS",
                "The selected worksheet has no header columns",
            )],
        ));
    }

    if raw_headers.len() > MAX_SPREADSHEET_COLUMNS {
        return Err(AppError::validation_fields(
            format!("Spreadsheet exceeds maximum of {MAX_SPREADSHEET_COLUMNS} columns"),
            vec![FieldError::with_code(
                "file",
                "TOO_MANY_COLUMNS",
                format!("Limit spreadsheets to at most {MAX_SPREADSHEET_COLUMNS} columns"),
            )],
        ));
    }

    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut normalized = Vec::with_capacity(raw_headers.len());

    for (idx, raw) in raw_headers.iter().enumerate() {
        let base = sanitize_cell_text(raw, 100);
        let base = if base.is_empty() {
            format!("Column {}", idx + 1)
        } else {
            base
        };

        let key = base.to_ascii_lowercase();
        let count = seen.entry(key).or_insert(0);
        *count += 1;
        let final_name = if *count == 1 {
            base
        } else {
            format!("{base} ({count})")
        };
        normalized.push(final_name);
    }

    Ok(normalized)
}

/// Parse an uploaded `.xlsx`, `.xls`, or `.csv` payload into worksheets, headers, and rows.
pub fn parse_spreadsheet(
    bytes: &[u8],
    format: SpreadsheetFormat,
    requested_worksheet: Option<&str>,
) -> AppResult<ParsedSpreadsheet> {
    match format {
        SpreadsheetFormat::Csv => parse_csv_bytes(bytes),
        SpreadsheetFormat::Xlsx | SpreadsheetFormat::Xls => {
            parse_excel_bytes(bytes, format, requested_worksheet)
        }
    }
}

fn parse_csv_bytes(bytes: &[u8]) -> AppResult<ParsedSpreadsheet> {
    let payload = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(payload);

    let header_record = reader.headers().map_err(|err| {
        AppError::validation_fields(
            format!("Unable to read CSV headers: {err}"),
            vec![FieldError::with_code(
                "file",
                "CSV_PARSE_ERROR",
                "Ensure the CSV file has a valid header row",
            )],
        )
    })?;

    let raw_headers: Vec<String> = header_record.iter().map(ToOwned::to_owned).collect();
    let headers = normalize_headers(&raw_headers)?;

    let mut rows = Vec::new();
    let mut row_num: i32 = 0;

    for record_res in reader.records() {
        let record = record_res.map_err(|err| {
            AppError::validation_fields(
                format!("CSV row parsing failed: {err}"),
                vec![FieldError::with_code(
                    "file",
                    "CSV_ROW_ERROR",
                    "Check for unescaped quotes or malformed rows in the CSV file",
                )],
            )
        })?;

        let mut cells = BTreeMap::new();
        let mut has_any_value = false;
        for (col_idx, header) in headers.iter().enumerate() {
            let mut val = record
                .get(col_idx)
                .map(|v| sanitize_cell_text(v, 2000))
                .unwrap_or_default();
            if matches!(normalize_header_key(header).as_str(), "quantity" | "qty") {
                val = strip_zero_decimals(&val).to_string();
            }
            if !val.is_empty() {
                has_any_value = true;
            }
            cells.insert(header.clone(), val);
        }

        if !has_any_value {
            continue;
        }

        row_num += 1;
        if (row_num as usize) > MAX_SPREADSHEET_ROWS {
            return Err(AppError::validation_fields(
                format!("Spreadsheet exceeds maximum of {MAX_SPREADSHEET_ROWS} data rows"),
                vec![FieldError::with_code(
                    "file",
                    "TOO_MANY_ROWS",
                    format!("Split imports into batches of at most {MAX_SPREADSHEET_ROWS} rows"),
                )],
            ));
        }

        rows.push(ParsedSourceRow {
            row_number: row_num,
            cells,
        });
    }

    if rows.is_empty() {
        return Err(AppError::validation_fields(
            "CSV file contains headers but no data rows",
            vec![FieldError::with_code(
                "file",
                "NO_DATA_ROWS",
                "Add at least one inventory row before importing",
            )],
        ));
    }

    Ok(ParsedSpreadsheet {
        format: SpreadsheetFormat::Csv,
        available_worksheets: vec!["CSV".to_string()],
        selected_worksheet: "CSV".to_string(),
        headers,
        rows,
    })
}

fn format_calamine_cell(cell: &Data) -> String {
    match cell {
        Data::Empty | Data::Error(_) => String::new(),
        Data::String(s) => sanitize_cell_text(s, 2000),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract().abs() < 1e-9 && f.abs() < 1e15 {
                format!("{}", *f as i64)
            } else {
                let s = format!("{f:.6}");
                s.trim_end_matches('0').trim_end_matches('.').to_string()
            }
        }
        Data::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        other => sanitize_cell_text(&other.to_string(), 2000),
    }
}

fn parse_excel_bytes(
    bytes: &[u8],
    format: SpreadsheetFormat,
    requested_worksheet: Option<&str>,
) -> AppResult<ParsedSpreadsheet> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(|err| {
        AppError::validation_fields(
            format!("Unable to open Excel workbook: {err}"),
            vec![FieldError::with_code(
                "file",
                "EXCEL_PARSE_ERROR",
                "Ensure the uploaded file is a valid, unencrypted Excel workbook",
            )],
        )
    })?;

    let available_worksheets = workbook.sheet_names();
    if available_worksheets.is_empty() {
        return Err(AppError::validation_fields(
            "Workbook contains no worksheets",
            vec![FieldError::with_code(
                "file",
                "NO_WORKSHEETS",
                "Upload an Excel workbook with at least one worksheet",
            )],
        ));
    }

    let selected_worksheet = match requested_worksheet.map(str::trim).filter(|s| !s.is_empty()) {
        Some(requested) => {
            if let Some(found) = available_worksheets
                .iter()
                .find(|name| name.eq_ignore_ascii_case(requested))
            {
                found.clone()
            } else {
                return Err(AppError::validation_fields(
                    format!("Worksheet '{requested}' was not found in workbook"),
                    vec![FieldError::with_code(
                        "worksheet_name",
                        "WORKSHEET_NOT_FOUND",
                        format!(
                            "Available worksheets: {}",
                            available_worksheets.join(", ")
                        ),
                    )],
                ));
            }
        }
        None => available_worksheets[0].clone(),
    };

    let range = workbook
        .worksheet_range(&selected_worksheet)
        .map_err(|err| {
            AppError::validation_fields(
                format!("Failed to read worksheet '{selected_worksheet}': {err}"),
                vec![FieldError::with_code(
                    "worksheet_name",
                    "WORKSHEET_READ_ERROR",
                    "The selected worksheet could not be parsed",
                )],
            )
        })?;

    let mut row_iter = range.rows();

    // Find the first non-empty row as the header row
    let mut raw_headers: Vec<String> = Vec::new();
    for candidate in row_iter.by_ref() {
        let vals: Vec<String> = candidate.iter().map(format_calamine_cell).collect();
        if vals.iter().any(|v| !v.is_empty()) {
            // Trim trailing completely-empty columns from the header row
            let mut end = vals.len();
            while end > 0 && vals[end - 1].is_empty() {
                end -= 1;
            }
            raw_headers = vals[..end].to_vec();
            break;
        }
    }

    let headers = normalize_headers(&raw_headers)?;

    let mut rows = Vec::new();
    let mut row_num: i32 = 0;

    for raw_row in row_iter {
        let mut cells = BTreeMap::new();
        let mut has_any_value = false;

        for (col_idx, header) in headers.iter().enumerate() {
            let val = raw_row
                .get(col_idx)
                .map(format_calamine_cell)
                .unwrap_or_default();
            if !val.is_empty() {
                has_any_value = true;
            }
            cells.insert(header.clone(), val);
        }

        if !has_any_value {
            continue;
        }

        row_num += 1;
        if (row_num as usize) > MAX_SPREADSHEET_ROWS {
            return Err(AppError::validation_fields(
                format!("Worksheet exceeds maximum of {MAX_SPREADSHEET_ROWS} data rows"),
                vec![FieldError::with_code(
                    "file",
                    "TOO_MANY_ROWS",
                    format!("Split imports into batches of at most {MAX_SPREADSHEET_ROWS} rows"),
                )],
            ));
        }

        rows.push(ParsedSourceRow {
            row_number: row_num,
            cells,
        });
    }

    if rows.is_empty() {
        return Err(AppError::validation_fields(
            format!("Worksheet '{selected_worksheet}' contains headers but no data rows"),
            vec![FieldError::with_code(
                "worksheet_name",
                "NO_DATA_ROWS",
                "Choose another worksheet or upload a file with inventory rows",
            )],
        ));
    }

    Ok(ParsedSpreadsheet {
        format,
        available_worksheets,
        selected_worksheet,
        headers,
        rows,
    })
}

/// One lot line read from a bidder's returned spreadsheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnedBidLine {
    /// 1-based row number as shown in Excel.
    pub row_number: i32,
    pub listing_id: String,
    pub raw_price: String,
}

/// Where the header row was found in a returned bid spreadsheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderPosition {
    FirstRow,
    /// Bidders sometimes sort the sheet, which carries the header into the data.
    Moved,
    /// No header at all; the standard 7-column order was assumed.
    Missing,
}

impl HeaderPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FirstRow => "first_row",
            Self::Moved => "moved",
            Self::Missing => "missing",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReturnedBidSheet {
    pub header_position: HeaderPosition,
    pub lines: Vec<ReturnedBidLine>,
}

const LISTING_HEADER_KEYS: &[&str] = &["listing_id", "listingid", "source_item_id", "item_id"];
const OFFER_HEADER_KEYS: &[&str] = &[
    "unit_offer_price",
    "offer_price",
    "unit_bid_price",
    "bid_price",
    "unit_bid",
    "unit_price",
    "offer",
    "bid",
    "price",
];

fn read_raw_sheets(bytes: &[u8], format: SpreadsheetFormat) -> AppResult<Vec<Vec<Vec<String>>>> {
    let unreadable = |detail: String| {
        AppError::validation_fields(
            format!("Unable to read the spreadsheet: {detail}"),
            vec![FieldError::with_code(
                "file",
                "UNREADABLE_FILE",
                "Upload a valid, unencrypted .xlsx, .xls, or .csv file",
            )],
        )
    };

    if format == SpreadsheetFormat::Csv {
        let payload = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_reader(payload);
        let mut rows = Vec::new();
        for record in reader.records().take(MAX_SPREADSHEET_ROWS + 1) {
            let record = record.map_err(|err| unreadable(err.to_string()))?;
            rows.push(record.iter().map(|v| sanitize_cell_text(v, 2000)).collect());
        }
        return Ok(vec![rows]);
    }

    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes))
        .map_err(|err| unreadable(err.to_string()))?;
    let mut sheets = Vec::new();
    for name in workbook.sheet_names() {
        let range = workbook
            .worksheet_range(&name)
            .map_err(|err| unreadable(err.to_string()))?;
        // Ranges start at the first used cell; pad so row numbers and columns match Excel.
        let (first_row, first_col) = range.start().unwrap_or((0, 0));
        let mut rows: Vec<Vec<String>> = vec![Vec::new(); first_row as usize];
        for raw in range.rows().take(MAX_SPREADSHEET_ROWS + 1) {
            let mut row = vec![String::new(); first_col as usize];
            row.extend(raw.iter().map(format_calamine_cell));
            rows.push(row);
        }
        sheets.push(rows);
    }
    Ok(sheets)
}

/// Read `Listing Id` + `Unit Offer Price` from a bid sheet a bidder sent back.
///
/// Tolerates what bidders really return: extra worksheets, a header sorted into the middle or bottom
/// of the data, or no header at all. `listing_header` / `offer_header` are the names used by the sheet
/// that was distributed and win over the common fallbacks.
pub fn parse_returned_bid_sheet(
    bytes: &[u8],
    format: SpreadsheetFormat,
    listing_header: Option<&str>,
    offer_header: Option<&str>,
) -> AppResult<ReturnedBidSheet> {
    let find_column = |keys: &[String], preferred: Option<&str>, fallbacks: &[&str]| {
        preferred
            .map(normalize_header_key)
            .and_then(|want| keys.iter().position(|k| *k == want))
            .or_else(|| {
                fallbacks
                    .iter()
                    .find_map(|fb| keys.iter().position(|k| k == fb))
            })
    };

    let mut listing_without_price = false;
    for rows in read_raw_sheets(bytes, format)? {
        if rows.len() > MAX_SPREADSHEET_ROWS {
            return Err(AppError::validation_fields(
                format!("Spreadsheet exceeds the maximum of {MAX_SPREADSHEET_ROWS} rows"),
                vec![FieldError::with_code(
                    "file",
                    "TOO_MANY_ROWS",
                    "Upload one sale per file",
                )],
            ));
        }
        let first_used = rows.iter().position(|r| r.iter().any(|c| !c.is_empty()));
        let mut header: Option<(usize, usize, usize)> = None;
        for (idx, row) in rows.iter().enumerate() {
            let keys: Vec<String> = row.iter().map(|c| normalize_header_key(c)).collect();
            if let Some(listing_col) = find_column(&keys, listing_header, LISTING_HEADER_KEYS) {
                match find_column(&keys, offer_header, OFFER_HEADER_KEYS) {
                    Some(price_col) => {
                        header = Some((idx, listing_col, price_col));
                        break;
                    }
                    None => listing_without_price = true,
                }
            }
        }

        let (header_position, header_idx, listing_col, price_col) = match header {
            Some((idx, l, p)) if Some(idx) == first_used => {
                (HeaderPosition::FirstRow, Some(idx), l, p)
            }
            Some((idx, l, p)) => (HeaderPosition::Moved, Some(idx), l, p),
            None if listing_without_price => continue,
            None => (HeaderPosition::Missing, None, 0, 6),
        };

        let lines: Vec<ReturnedBidLine> = rows
            .iter()
            .enumerate()
            .filter(|(idx, _)| Some(*idx) != header_idx)
            .filter_map(|(idx, row)| {
                let cell = |col: usize| row.get(col).map(|c| c.trim()).unwrap_or("").to_string();
                let (listing_id, raw_price) = (cell(listing_col), cell(price_col));
                if listing_id.is_empty() && raw_price.is_empty() {
                    return None;
                }
                Some(ReturnedBidLine {
                    row_number: idx as i32 + 1,
                    listing_id,
                    raw_price,
                })
            })
            .collect();

        // Without a header, only trust the standard layout when the first column really holds lot numbers.
        let numeric = lines
            .iter()
            .filter(|l| !l.listing_id.is_empty() && l.listing_id.chars().all(|c| c.is_ascii_digit()))
            .count();
        if header_position == HeaderPosition::Missing && numeric * 2 < lines.len().max(1) {
            continue;
        }
        if !lines.is_empty() {
            return Ok(ReturnedBidSheet {
                header_position,
                lines,
            });
        }
    }

    Err(if listing_without_price {
        AppError::validation_fields(
            "Uploaded file is missing a 'Unit Offer Price' column",
            vec![FieldError::with_code(
                "file",
                "MISSING_OFFER_PRICE_COLUMN",
                "Keep the 'Unit Offer Price' header with your entered prices",
            )],
        )
    } else {
        AppError::validation_fields(
            "Uploaded file is missing a 'Listing Id' column",
            vec![FieldError::with_code(
                "file",
                "MISSING_LISTING_ID_COLUMN",
                "Keep the original 'Listing Id' column so offers can match this bid sheet",
            )],
        )
    })
}

/// Auto-suggest a non-binding column mapping from discovered worksheet headers.
pub fn suggest_column_mapping(headers: &[String]) -> ColumnMapping {
    let mut mapping = ColumnMapping::default();
    let mut used: HashSet<String> = HashSet::new();

    let mut find_match = |candidates: &[&str]| -> Option<String> {
        // First pass: exact normalized match
        for header in headers {
            if used.contains(header) {
                continue;
            }
            let norm = normalize_header_key(header);
            if candidates.iter().any(|c| norm == *c) {
                used.insert(header.clone());
                return Some(header.clone());
            }
        }
        // Second pass: substring match
        for header in headers {
            if used.contains(header) {
                continue;
            }
            let norm = normalize_header_key(header);
            if candidates.iter().any(|c| norm.contains(c)) {
                used.insert(header.clone());
                return Some(header.clone());
            }
        }
        None
    };

    // 1. Listing Id is the authoritative unique Verizon lot identifier.
    //    Never auto-map SKU as source_item_id because SKUs repeat across Dispositions/lots.
    mapping.source_item_id = find_match(&[
        "listing_id",
        "listingid",
        "source_item_id",
        "item_id",
        "itemid",
        "lot_id",
        "lot_number",
        "lot",
        "asset_id",
        "serial",
        "imei",
        "esn",
        "id",
    ]);

    // 2. Claim the customer-editable offer price column BEFORE reference_price so blank
    //    Verizon `Unit Offer Price` columns are never treated as reference/reserve prices.
    mapping.offer_price_column = find_match(&[
        "unit_offer_price",
        "offer_price",
        "unit_bid_price",
        "bid_price",
        "unit_bid",
        "offer",
    ]);

    mapping.model = find_match(&[
        "model",
        "device_model",
        "device",
        "product_name",
        "product",
        "item_name",
        "title",
        "manufacturer_model",
    ]);
    mapping.category = find_match(&[
        "oem",
        "manufacturer",
        "brand",
        "category",
        "device_type",
        "product_category",
        "asset_type",
        "type",
        "class",
    ]);
    mapping.grade = find_match(&[
        "disposition",
        "grade",
        "cosmetic_grade",
        "device_grade",
        "tier",
    ]);
    mapping.condition = find_match(&[
        "condition",
        "functional_condition",
        "functional_status",
        "cosmetic_condition",
        "state",
    ]);
    mapping.description = find_match(&[
        "description",
        "item_description",
        "details",
        "notes",
        "comments",
        "specs",
        "specifications",
    ]);
    mapping.quantity = find_match(&["quantity", "qty", "units", "unit_count", "count"]);
    mapping.reference_price = find_match(&[
        "reference_price",
        "ref_price",
        "reserve_price",
        "unit_price",
        "msrp",
        "list_price",
        "cost",
        "bid_floor",
    ]);

    mapping
}

pub fn normalize_header_key(header: &str) -> String {
    header
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

/// Normalize cell text by stripping ASCII control chars (preserving newlines only if multiline) and trimming.
pub fn sanitize_cell_text(input: &str, max_len: usize) -> String {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .collect::<String>()
        .trim()
        .to_string();
    cleaned.chars().take(max_len).collect()
}

/// Drop an all-zero decimal tail (`"66.000"` -> `"66"`), the way Verizon's CSV exports whole numbers.
fn strip_zero_decimals(raw: &str) -> &str {
    match raw.split_once('.') {
        Some((whole, tail))
            if !whole.is_empty()
                && !tail.is_empty()
                && whole.chars().all(|c| c.is_ascii_digit() || c == ',')
                && tail.chars().all(|c| c == '0') =>
        {
            whole
        }
        _ => raw,
    }
}

/// Parse positive integer quantities (accepting comma separators like `1,250` and `66.000`).
pub fn parse_positive_quantity(raw: &str) -> Result<i32, String> {
    let cleaned: String = strip_zero_decimals(raw.trim())
        .chars()
        .filter(|c| !matches!(c, ',' | ' '))
        .collect();
    if cleaned.is_empty() {
        return Ok(1);
    }
    let parsed = cleaned
        .parse::<i32>()
        .map_err(|_| format!("'{raw}' is not a valid whole number quantity"))?;
    if parsed <= 0 {
        return Err(format!("Quantity must be greater than 0 (got '{raw}')"));
    }
    Ok(parsed)
}

/// Parse non-negative currency/decimal prices (accepting `$`, `,`, spaces; up to 2 decimal places).
pub fn parse_non_negative_price(raw: &str) -> Result<Option<Decimal>, String> {
    let cleaned: String = raw
        .trim()
        .trim_start_matches('$')
        .chars()
        .filter(|c| !matches!(c, ',' | ' ' | '$'))
        .collect();
    if cleaned.is_empty() {
        return Ok(None);
    }
    let decimal = Decimal::from_str(&cleaned)
        .map_err(|_| format!("'{raw}' is not a valid price amount"))?;
    if decimal.is_sign_negative() {
        return Err(format!("Reference price cannot be negative (got '{raw}')"));
    }
    if decimal.scale() > 2 {
        return Err(format!(
            "Reference price supports at most 2 decimal places (got '{raw}')"
        ));
    }
    Ok(Some(decimal))
}

fn normalize_optional_field(
    row: &BTreeMap<String, String>,
    column: Option<&str>,
    max_len: usize,
) -> Option<String> {
    let col = column?;
    let raw = row.get(col)?;
    let cleaned = sanitize_cell_text(raw, max_len);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn normalize_grade(raw: Option<String>) -> Option<String> {
    raw.map(|v| {
        let trimmed = v.trim().to_string();
        if trimmed.len() <= 4 {
            trimmed.to_ascii_uppercase()
        } else {
            trimmed
        }
    })
}

/// Validate and normalize all working spreadsheet rows against the active column mapping and target batch.
pub fn validate_working_rows(
    working_headers: &[String],
    rows: &[WorkingRowInput],
    mapping: &ColumnMapping,
    existing_batch_item_ids: &HashSet<String>,
) -> ValidationOutcome {
    let mut errors: Vec<RowErrorDraft> = Vec::new();
    let mut normalized_items: Vec<NormalizedItemDraft> = Vec::new();
    let mut row_validity: Vec<(Uuid, bool)> = Vec::with_capacity(rows.len());

    let mut seen_in_file: HashMap<String, i32> = HashMap::new();
    let mut total_active_rows = 0_i32;
    let mut valid_rows = 0_i32;
    let mut error_rows = 0_i32;
    let mut deleted_rows = 0_i32;
    let mut edited_rows = 0_i32;
    let mut added_rows = 0_i32;

    let mut missing_item_id_count = 0_u64;
    let mut duplicate_in_file_count = 0_u64;
    let mut duplicate_in_batch_count = 0_u64;
    let mut invalid_quantity_count = 0_u64;
    let mut invalid_price_count = 0_u64;

    let mapped_set: HashSet<&str> = mapping.mapped_columns().into_iter().collect();
    let unmapped_columns: Vec<&String> = working_headers
        .iter()
        .filter(|h| !mapped_set.contains(h.as_str()))
        .collect();

    for row in rows {
        if row.is_deleted {
            deleted_rows += 1;
            row_validity.push((row.id, true));
            continue;
        }

        total_active_rows += 1;
        if row.is_added {
            added_rows += 1;
        } else if row.working_data != row.original_data {
            edited_rows += 1;
        }

        let mut row_has_error = false;

        // 1. Validate required `source_item_id`
        let item_id_col = mapping.source_item_id.as_deref();
        let raw_item_id = item_id_col
            .and_then(|col| row.working_data.get(col))
            .map(|s| sanitize_cell_text(s, 128))
            .unwrap_or_default();

        if item_id_col.is_none() {
            row_has_error = true;
            missing_item_id_count += 1;
            errors.push(RowErrorDraft {
                row_number: row.row_number,
                source_item_id: None,
                column_name: Some("source_item_id".to_string()),
                error_code: "MAPPING_REQUIRED".to_string(),
                error_message: "Map a column to Item ID before validating or confirming this import"
                    .to_string(),
                raw_value: None,
            });
        } else if raw_item_id.is_empty() {
            row_has_error = true;
            missing_item_id_count += 1;
            errors.push(RowErrorDraft {
                row_number: row.row_number,
                source_item_id: None,
                column_name: item_id_col.map(ToOwned::to_owned),
                error_code: "MISSING_ITEM_ID".to_string(),
                error_message: "Item ID is required and cannot be blank".to_string(),
                raw_value: None,
            });
        } else {
            let dedup_key = raw_item_id.to_ascii_lowercase();
            if let Some(first_row) = seen_in_file.get(&dedup_key) {
                row_has_error = true;
                duplicate_in_file_count += 1;
                errors.push(RowErrorDraft {
                    row_number: row.row_number,
                    source_item_id: Some(raw_item_id.clone()),
                    column_name: item_id_col.map(ToOwned::to_owned),
                    error_code: "DUPLICATE_IN_FILE".to_string(),
                    error_message: format!(
                        "Duplicate Item ID '{raw_item_id}' (first appeared on row {first_row})"
                    ),
                    raw_value: Some(raw_item_id.clone()),
                });
            } else {
                seen_in_file.insert(dedup_key.clone(), row.row_number);
            }

            if existing_batch_item_ids.contains(&dedup_key) {
                row_has_error = true;
                duplicate_in_batch_count += 1;
                errors.push(RowErrorDraft {
                    row_number: row.row_number,
                    source_item_id: Some(raw_item_id.clone()),
                    column_name: item_id_col.map(ToOwned::to_owned),
                    error_code: "DUPLICATE_IN_BATCH".to_string(),
                    error_message: format!(
                        "Item ID '{raw_item_id}' already exists in this auction batch"
                    ),
                    raw_value: Some(raw_item_id.clone()),
                });
            }
        }

        // 2. Validate quantity
        let quantity = match mapping
            .quantity
            .as_deref()
            .and_then(|col| row.working_data.get(col).map(|v| (col, v.as_str())))
        {
            Some((col, raw_qty)) => match parse_positive_quantity(raw_qty) {
                Ok(qty) => qty,
                Err(msg) => {
                    row_has_error = true;
                    invalid_quantity_count += 1;
                    errors.push(RowErrorDraft {
                        row_number: row.row_number,
                        source_item_id: (!raw_item_id.is_empty()).then(|| raw_item_id.clone()),
                        column_name: Some(col.to_string()),
                        error_code: "INVALID_QUANTITY".to_string(),
                        error_message: msg,
                        raw_value: Some(raw_qty.to_string()),
                    });
                    1
                }
            },
            None => 1,
        };

        // 3. Validate reference_price
        let reference_price = match mapping
            .reference_price
            .as_deref()
            .and_then(|col| row.working_data.get(col).map(|v| (col, v.as_str())))
        {
            Some((col, raw_price)) => match parse_non_negative_price(raw_price) {
                Ok(price) => price,
                Err(msg) => {
                    row_has_error = true;
                    invalid_price_count += 1;
                    errors.push(RowErrorDraft {
                        row_number: row.row_number,
                        source_item_id: (!raw_item_id.is_empty()).then(|| raw_item_id.clone()),
                        column_name: Some(col.to_string()),
                        error_code: "INVALID_PRICE".to_string(),
                        error_message: msg,
                        raw_value: Some(raw_price.to_string()),
                    });
                    None
                }
            },
            None => None,
        };

        if row_has_error {
            error_rows += 1;
            row_validity.push((row.id, false));
        } else {
            valid_rows += 1;
            row_validity.push((row.id, true));

            let model = normalize_optional_field(&row.working_data, mapping.model.as_deref(), 200);
            let category =
                normalize_optional_field(&row.working_data, mapping.category.as_deref(), 120);
            let grade = normalize_grade(normalize_optional_field(
                &row.working_data,
                mapping.grade.as_deref(),
                64,
            ));
            let condition =
                normalize_optional_field(&row.working_data, mapping.condition.as_deref(), 120);
            let description =
                normalize_optional_field(&row.working_data, mapping.description.as_deref(), 2000);

            // Preserve all unmapped non-empty working columns into `item_attributes`
            let mut attributes = Vec::new();
            for col in &unmapped_columns {
                if let Some(raw_val) = row.working_data.get(*col) {
                    let cleaned = sanitize_cell_text(raw_val, 500);
                    if !cleaned.is_empty() {
                        attributes.push(((*col).clone(), cleaned));
                    }
                }
            }

            // Preserve complete working row object in `raw_row_data` (ordered by working_headers)
            let mut raw_obj = Map::new();
            for col in working_headers {
                let val = row
                    .working_data
                    .get(col)
                    .cloned()
                    .unwrap_or_default();
                raw_obj.insert(col.clone(), Value::String(val));
            }

            normalized_items.push(NormalizedItemDraft {
                row_id: row.id,
                row_number: row.row_number,
                source_item_id: raw_item_id,
                model,
                category,
                grade,
                condition,
                description,
                quantity,
                reference_price,
                attributes,
                raw_row_data: Value::Object(raw_obj),
            });
        }
    }

    let summary = json!({
        "total_active_rows": total_active_rows,
        "valid_rows": valid_rows,
        "error_rows": error_rows,
        "deleted_rows": deleted_rows,
        "edited_rows": edited_rows,
        "added_rows": added_rows,
        "missing_item_id": missing_item_id_count,
        "duplicate_in_file": duplicate_in_file_count,
        "duplicate_in_batch": duplicate_in_batch_count,
        "invalid_quantity": invalid_quantity_count,
        "invalid_price": invalid_price_count,
        "unmapped_columns": unmapped_columns,
    });

    ValidationOutcome {
        total_active_rows,
        valid_rows,
        error_rows,
        errors,
        normalized_items,
        row_validity,
        summary,
    }
}

/// Convert headers + rows into RFC-4180 UTF-8 CSV bytes.
pub fn export_to_csv(
    headers: &[String],
    rows: &[BTreeMap<String, String>],
) -> AppResult<Vec<u8>> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record(headers)
        .map_err(|err| AppError::internal(format!("failed to write CSV headers: {err}")))?;

    for row in rows {
        let record: Vec<&str> = headers
            .iter()
            .map(|h| row.get(h).map(String::as_str).unwrap_or(""))
            .collect();
        writer
            .write_record(&record)
            .map_err(|err| AppError::internal(format!("failed to write CSV row: {err}")))?;
    }

    writer
        .into_inner()
        .map_err(|err| AppError::internal(format!("failed to finalize CSV export: {err}")))
}

/// Convert headers + rows into a formatted `.xlsx` workbook buffer via `rust_xlsxwriter`.
pub fn export_to_xlsx(
    sheet_name: &str,
    headers: &[String],
    rows: &[BTreeMap<String, String>],
) -> AppResult<Vec<u8>> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();

    let safe_sheet: String = sheet_name
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') && !c.is_control())
        .take(31)
        .collect();
    if !safe_sheet.is_empty() {
        let _ = worksheet.set_name(&safe_sheet);
    }

    let header_format = Format::new().set_bold();
    for (col_idx, header) in headers.iter().enumerate() {
        worksheet
            .write_string_with_format(0, col_idx as u16, header, &header_format)
            .map_err(|err| AppError::internal(format!("failed to write xlsx header: {err}")))?;
    }

    for (row_idx, row) in rows.iter().enumerate() {
        let excel_row = (row_idx + 1) as u32;
        for (col_idx, header) in headers.iter().enumerate() {
            let val = row.get(header).map(String::as_str).unwrap_or("");
            worksheet
                .write_string(excel_row, col_idx as u16, val)
                .map_err(|err| AppError::internal(format!("failed to write xlsx cell: {err}")))?;
        }
    }

    worksheet.autofit();

    workbook
        .save_to_buffer()
        .map_err(|err| AppError::internal(format!("failed to build xlsx workbook: {err}")))
}

/// Export row-level import validation errors as a downloadable CSV report.
pub fn export_errors_to_csv(errors: &[ImportRowErrorRecord]) -> AppResult<Vec<u8>> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record([
            "Row Number",
            "Item ID",
            "Column",
            "Error Code",
            "Error Message",
            "Raw Value",
        ])
        .map_err(|err| AppError::internal(format!("failed to write error report header: {err}")))?;

    for item in errors {
        writer
            .write_record([
                item.row_number.to_string(),
                item.source_item_id.clone().unwrap_or_default(),
                item.column_name.clone().unwrap_or_default(),
                item.error_code.clone(),
                item.error_message.clone(),
                item.raw_value.clone().unwrap_or_default(),
            ])
            .map_err(|err| AppError::internal(format!("failed to write error row: {err}")))?;
    }

    writer
        .into_inner()
        .map_err(|err| AppError::internal(format!("failed to finalize error report CSV: {err}")))
}

/// Helper to convert a JSONB object (`Value::Object`) into a sorted `BTreeMap<String, String>`.
pub fn json_value_to_cell_map(value: &Value) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Value::Object(obj) = value {
        for (k, v) in obj {
            let text = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            map.insert(k.clone(), text);
        }
    }
    map
}

/// Helper to convert a `BTreeMap<String, String>` into a JSONB `Value::Object`.
pub fn cell_map_to_json_value(cells: &BTreeMap<String, String>) -> Value {
    let mut obj = Map::new();
    for (k, v) in cells {
        obj.insert(k.clone(), Value::String(v.clone()));
    }
    Value::Object(obj)
}

/// Helper to deserialize a JSON array of strings safely.
pub fn json_value_to_string_vec(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str().map(ToOwned::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}
