//! Workbooks that reproduce the exact layouts used across the bid cycle: the sheet sent to bidders,
//! the aggregated WESS submission, and the per-winner Award Invoice.

use std::collections::BTreeMap;

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Formula, Workbook, XlsxError};
use serde_json::Value;

use crate::modules::imports::parser::{json_value_to_cell_map, normalize_header_key};
use crate::shared::{AppError, AppResult};

use super::generator::filter_excluded_columns;

fn xlsx_error(err: XlsxError) -> AppError {
    AppError::internal(format!("failed to build xlsx workbook: {err}"))
}

/// Excel stores a column slightly wider than requested; removing the padding keeps the stored widths equal
/// to the layouts below.
const WIDTH_PADDING: f64 = 0.71;

/// Listing Id, OEM, SKU, Description, Disposition, Quantity, Unit Offer Price
const BID_SHEET_COLUMNS: &[(&str, f64)] = &[
    ("Listing Id", 8.9),
    ("OEM", 9.8),
    ("SKU", 18.1),
    ("Description", 45.1),
    ("Disposition", 9.9),
    ("Quantity", 7.6),
    ("Unit Offer Price", 13.5),
];

pub const WESS_COLUMNS: &[&str] = &[
    "Listing Id",
    "OEM",
    "SKU",
    "Description",
    "Disposition",
    "Quantity",
    "Unit_Offer_Price",
    "Code",
    "Sales Customer",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Blank,
    Text(String),
    Number(f64),
    Money(Decimal),
}

impl Cell {
    fn number_or_text(raw: &str) -> Self {
        let raw = raw.trim();
        if raw.is_empty() {
            return Self::Blank;
        }
        match raw.parse::<f64>() {
            Ok(n) if n.is_finite() => Self::Number(n),
            _ => Self::Text(raw.to_string()),
        }
    }

    fn to_csv(&self) -> String {
        match self {
            Self::Blank => String::new(),
            Self::Text(t) => t.clone(),
            Self::Number(n) => n.to_string(),
            Self::Money(d) => d.normalize().to_string(),
        }
    }
}

/// Plain table with one header row, independent of output format.
#[derive(Debug, Clone)]
pub struct Table {
    pub sheet_name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
    style: TableStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableStyle {
    BidSheet,
    Wess,
}

impl Table {
    pub fn to_csv(&self) -> AppResult<Vec<u8>> {
        let fail = |err: String| AppError::internal(format!("failed to write CSV: {err}"));
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer
            .write_record(&self.headers)
            .map_err(|e| fail(e.to_string()))?;
        for row in &self.rows {
            writer
                .write_record(row.iter().map(Cell::to_csv))
                .map_err(|e| fail(e.to_string()))?;
        }
        writer.into_inner().map_err(|e| fail(e.to_string()))
    }

    pub fn to_xlsx(&self) -> AppResult<Vec<u8>> {
        let format = match self.style {
            TableStyle::BidSheet => Format::new()
                .set_font_name("Arial")
                .set_font_size(11)
                .set_align(FormatAlign::Center),
            TableStyle::Wess => Format::new().set_font_name("Calibri").set_font_size(12),
        };
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        let name: String = self
            .sheet_name
            .chars()
            .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') && !c.is_control())
            .take(31)
            .collect();
        if !name.trim().is_empty() {
            sheet.set_name(name.trim()).map_err(xlsx_error)?;
        }

        for (col, header) in self.headers.iter().enumerate() {
            let col = col as u16;
            sheet
                .write_string_with_format(0, col, header, &format)
                .map_err(xlsx_error)?;
            if self.style == TableStyle::BidSheet {
                let width = BID_SHEET_COLUMNS
                    .iter()
                    .find(|(h, _)| h.eq_ignore_ascii_case(header))
                    .map_or(14.0, |(_, w)| *w);
                sheet
                    .set_column_width(col, width - WIDTH_PADDING)
                    .map_err(xlsx_error)?;
            }
        }
        for (r, row) in self.rows.iter().enumerate() {
            let r = r as u32 + 1;
            for (c, cell) in row.iter().enumerate() {
                let c = c as u16;
                match cell {
                    Cell::Blank => sheet.write_blank(r, c, &format),
                    Cell::Text(t) => sheet.write_string_with_format(r, c, t, &format),
                    Cell::Number(n) => sheet.write_number_with_format(r, c, *n, &format),
                    Cell::Money(d) => sheet.write_number_with_format(
                        r,
                        c,
                        d.to_f64().unwrap_or_default(),
                        &format,
                    ),
                }
                .map_err(xlsx_error)?;
            }
        }
        workbook.save_to_buffer().map_err(xlsx_error)
    }
}

/// Lot facts shared by every layout.
#[derive(Debug, Clone, Default)]
pub struct LotFacts {
    pub listing_id: String,
    pub oem: String,
    pub sku: String,
    pub description: String,
    pub disposition: String,
    pub quantity: i32,
}

impl LotFacts {
    /// Read lot columns from the imported row, tolerating differently cased or spaced headers.
    pub fn from_row(
        listing_id: &str,
        quantity: i32,
        raw_row: &Value,
        category: Option<&str>,
        grade: Option<&str>,
        description: Option<&str>,
    ) -> Self {
        let cells: BTreeMap<String, String> = json_value_to_cell_map(raw_row)
            .into_iter()
            .map(|(k, v)| (normalize_header_key(&k), v))
            .collect();
        let pick = |key: &str, fallback: Option<&str>| {
            cells
                .get(key)
                .filter(|v| !v.is_empty())
                .cloned()
                .or_else(|| fallback.map(ToOwned::to_owned))
                .unwrap_or_default()
        };
        Self {
            listing_id: listing_id.trim().to_string(),
            oem: pick("oem", category),
            sku: pick("sku", None),
            description: pick("description", description),
            disposition: pick("disposition", grade),
            quantity,
        }
    }
}

/// Verizon's `Prop65 Warning` column is never part of a bid sheet.
pub fn is_bid_sheet_column(header: &str) -> bool {
    !normalize_header_key(header).starts_with("prop65")
}

/// Sheet in Verizon's own layout, blank for distribution or with prices filled in.
///
/// `headers` are the sheet's working columns.
pub fn bid_sheet_table(
    sale_code: &str,
    headers: &[String],
    listing_column: &str,
    offer_column: &str,
    rows: &[(BTreeMap<String, String>, Option<Decimal>)],
) -> Table {
    let mut columns: Vec<String> = headers
        .iter()
        .filter(|h| is_bid_sheet_column(h))
        .cloned()
        .collect();
    if !columns.iter().any(|h| h == offer_column) {
        columns.push(offer_column.to_string());
    }
    let table_rows = rows
        .iter()
        .map(|(cells, price)| {
            columns
                .iter()
                .map(|col| {
                    if col == offer_column {
                        return price.map_or(Cell::Blank, Cell::Money);
                    }
                    let raw = cells.get(col).map(String::as_str).unwrap_or("");
                    let key = normalize_header_key(col);
                    if col == listing_column || matches!(key.as_str(), "quantity" | "qty") {
                        Cell::number_or_text(raw)
                    } else if raw.is_empty() {
                        Cell::Blank
                    } else {
                        Cell::Text(raw.to_string())
                    }
                })
                .collect()
        })
        .collect();
    Table {
        sheet_name: sale_code.to_string(),
        headers: columns,
        rows: table_rows,
        style: TableStyle::BidSheet,
    }
}

/// One line of the aggregated WESS submission.
#[derive(Debug, Clone)]
pub struct WessLine {
    pub lot: LotFacts,
    /// Price sent to Verizon, after commission.
    pub unit_price: Option<Decimal>,
    /// Filename of the sheet the winning bid came from.
    pub sales_customer: String,
}

pub fn wess_table(lines: &[WessLine], excluded_columns: &[String]) -> Table {
    let all: Vec<String> = WESS_COLUMNS.iter().map(|c| c.to_string()).collect();
    let headers = filter_excluded_columns(&all, excluded_columns);
    let rows = lines
        .iter()
        .map(|line| {
            headers
                .iter()
                .map(|h| match h.as_str() {
                    "Listing Id" => Cell::Text(line.lot.listing_id.clone()),
                    "OEM" => Cell::Text(line.lot.oem.clone()),
                    "SKU" => Cell::Text(line.lot.sku.clone()),
                    "Description" => Cell::Text(line.lot.description.clone()),
                    "Disposition" => Cell::Text(line.lot.disposition.clone()),
                    "Quantity" => Cell::Number(f64::from(line.lot.quantity)),
                    "Unit_Offer_Price" => line.unit_price.map_or(Cell::Blank, Cell::Money),
                    "Code" => Cell::Text("N/A".to_string()),
                    _ => Cell::Text(line.sales_customer.clone()),
                })
                .collect()
        })
        .collect();
    Table {
        sheet_name: "Highest Bids".to_string(),
        headers,
        rows,
        style: TableStyle::Wess,
    }
}

#[derive(Debug, Clone)]
pub struct AwardInvoice {
    pub bill_to: String,
    pub sale_code: String,
    pub lot_number: String,
    /// `MM/DD/YYYY`
    pub date: String,
    /// Lots with the unit price the bidder pays (their own bid, commission included).
    pub lines: Vec<(LotFacts, Decimal)>,
}

/// Award Invoice workbook with live `Line Total` and `TOTAL` formulas.
pub fn award_invoice_xlsx(invoice: &AwardInvoice) -> AppResult<Vec<u8>> {
    let arial = || Format::new().set_font_name("Arial").set_font_size(11);
    let label = arial().set_bold();
    let plain = arial();
    let header = arial()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1F3864))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let body = arial().set_border(FormatBorder::Thin);
    let body_money = arial()
        .set_border(FormatBorder::Thin)
        .set_num_format("$#,##0.00");
    let total = arial()
        .set_bold()
        .set_background_color(Color::RGB(0xD9E1F2))
        .set_border(FormatBorder::Thin);
    let total_money = total.clone().set_num_format("$#,##0.00");

    let mut workbook = Workbook::new();
    let ws = workbook.add_worksheet();
    let mut build = || -> Result<(), XlsxError> {
        ws.set_name("Award Invoice")?;
        for (col, width) in [13.0, 15.0, 42.0, 12.0, 8.0, 13.0, 15.0].into_iter().enumerate() {
            ws.set_column_width(col as u16, width - WIDTH_PADDING)?;
        }
        ws.write_string_with_format(
            0,
            0,
            "Award Invoice",
            &Format::new().set_font_name("Arial").set_font_size(16).set_bold(),
        )?;
        for (row, (name, value)) in [
            ("Bill To:", &invoice.bill_to),
            ("Sale:", &invoice.sale_code),
            ("Lot:", &invoice.lot_number),
            ("Date:", &invoice.date),
        ]
        .into_iter()
        .enumerate()
        {
            ws.write_string_with_format(row as u32 + 2, 0, name, &label)?;
            ws.write_string_with_format(row as u32 + 2, 1, value, &plain)?;
        }
        for (col, name) in [
            "Listing ID",
            "SKU",
            "Description",
            "Disposition",
            "Qty",
            "Unit Price",
            "Line Total",
        ]
        .into_iter()
        .enumerate()
        {
            ws.write_string_with_format(7, col as u16, name, &header)?;
        }

        let (mut units, mut amount) = (0_i64, Decimal::ZERO);
        for (idx, (lot, price)) in invoice.lines.iter().enumerate() {
            let row = 8 + idx as u32;
            let excel_row = row + 1;
            let line_total = *price * Decimal::from(lot.quantity);
            units += i64::from(lot.quantity);
            amount += line_total;
            ws.write_string_with_format(row, 0, &lot.listing_id, &body)?;
            ws.write_string_with_format(row, 1, &lot.sku, &body)?;
            ws.write_string_with_format(row, 2, &lot.description, &body)?;
            ws.write_string_with_format(row, 3, &lot.disposition, &body)?;
            ws.write_number_with_format(row, 4, lot.quantity, &body)?;
            ws.write_number_with_format(row, 5, price.to_f64().unwrap_or_default(), &body_money)?;
            ws.write_formula_with_format(
                row,
                6,
                Formula::new(format!("=E{excel_row}*F{excel_row}"))
                    .set_result(line_total.normalize().to_string()),
                &body_money,
            )?;
        }

        let last = 8 + invoice.lines.len() as u32;
        let total_row = last;
        for col in 0..3 {
            ws.write_blank(total_row, col, &total)?;
        }
        ws.write_string_with_format(total_row, 3, "TOTAL", &total)?;
        ws.write_formula_with_format(
            total_row,
            4,
            Formula::new(format!("=SUM(E9:E{last})")).set_result(units.to_string()),
            &total,
        )?;
        ws.write_blank(total_row, 5, &total)?;
        ws.write_formula_with_format(
            total_row,
            6,
            Formula::new(format!("=SUM(G9:G{last})")).set_result(amount.normalize().to_string()),
            &total_money,
        )?;
        Ok(())
    };
    build().map_err(xlsx_error)?;
    workbook.save_to_buffer().map_err(xlsx_error)
}
