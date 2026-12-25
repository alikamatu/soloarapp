//! File naming used at every stage of the bid cycle.
//!
//! | Stage | Example |
//! |---|---|
//! | Sheet sent to bidders | `122226-4T.xlsx` |
//! | Bidder's returned sheet | `MOBI 122226-4T.xlsx` |
//! | Aggregated submission | `122226-4T-WESS.xlsx` |
//! | Award Invoice | `Mobi Award 122226-4T.xlsx` |

use chrono::NaiveDate;

use crate::modules::bidding::service::original_filename_stem;

/// Locate a Verizon sale code (`MMDDYY-<n><letter>`) and return its byte range.
fn find_sale_code(text: &str) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let mut start = 0;
    while start + 9 <= b.len() {
        let boundary = start == 0 || !b[start - 1].is_ascii_digit();
        if boundary && b[start..start + 6].iter().all(u8::is_ascii_digit) && b[start + 6] == b'-' {
            let mut end = start + 7;
            while end < b.len() && b[end].is_ascii_digit() {
                end += 1;
            }
            if end > start + 7 && end < b.len() && b[end].is_ascii_alphabetic() {
                return Some((start, end + 1));
            }
        }
        start += 1;
    }
    None
}

/// Sale code from any related filename (`"MOBI 122226-5T-1 copy.xlsx"` -> `"122226-5T"`), falling back
/// to the filename without its extension.
pub fn sale_code_from_filename(filename: &str) -> String {
    let stem = original_filename_stem(filename);
    match find_sale_code(&stem) {
        Some((start, end)) => stem[start..end].to_ascii_uppercase(),
        None => stem,
    }
}

/// Day of the sale, which leads its code (`"122226-4T"` -> 2026-12-22).
pub fn sale_date(sale_code: &str) -> Option<NaiveDate> {
    let (start, _) = find_sale_code(sale_code)?;
    let part = |at: usize| sale_code[start + at..start + at + 2].parse::<u32>().ok();
    NaiveDate::from_ymd_opt(2000 + i32::try_from(part(4)?).ok()?, part(0)?, part(2)?)
}

/// Text a bidder put before the sale code (`"Trillin 122226-4T UPDATED.xlsx"` -> `"Trillin"`).
pub fn bidder_prefix_from_filename(filename: &str) -> Option<String> {
    let stem = original_filename_stem(filename);
    let (start, _) = find_sale_code(&stem)?;
    let prefix = stem[..start]
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '_'))
        .to_string();
    (!prefix.is_empty()).then_some(prefix)
}

/// Normalize a bidder name or filename segment for case- and separator-insensitive matching.
pub fn normalize_match_key(raw: &str) -> String {
    raw.split(|c: char| c.is_whitespace() || matches!(c, '_' | '-'))
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_noise_token(raw: &str) -> bool {
    let token = raw
        .trim_matches(|c: char| !c.is_ascii_alphanumeric())
        .to_ascii_lowercase();
    if token.is_empty() {
        return true;
    }
    if token.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    if let Some(rest) = token.strip_prefix('v') {
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    if let Some(rest) = token
        .strip_prefix("sheet")
        .or_else(|| token.strip_prefix("book"))
    {
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    matches!(
        token.as_str(),
        "copy"
            | "updated"
            | "update"
            | "final"
            | "revised"
            | "rev"
            | "new"
            | "bids"
            | "bid"
            | "bidding"
            | "offers"
            | "offer"
            | "sheet"
            | "sheets"
            | "file"
            | "pricing"
            | "prices"
            | "price"
            | "verizon"
            | "vzw"
            | "wess"
            | "submission"
            | "submitted"
            | "returned"
            | "return"
            | "export"
            | "aggregated"
            | "template"
            | "untitled"
            | "of"
            | "for"
    )
}

fn strip_trailing_noise_parens(mut s: &str) -> &str {
    loop {
        let trimmed = s.trim_end();
        let Some(without_close) = trimmed.strip_suffix(')') else {
            return trimmed;
        };
        let Some(open_idx) = without_close.rfind('(') else {
            return trimmed;
        };
        let inner = &without_close[open_idx + 1..];
        let all_noise = inner
            .split(|c: char| c.is_whitespace() || matches!(c, '_' | '-'))
            .all(is_noise_token);
        if all_noise {
            s = &without_close[..open_idx];
        } else {
            return trimmed;
        }
    }
}

fn clean_bidder_candidate(raw: &str) -> Option<String> {
    let spaced = raw.replace('_', " ");
    let without_parens = strip_trailing_noise_parens(&spaced);
    let mut tokens: Vec<&str> = without_parens
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| matches!(c, '-' | '.' | ',' | ':' | ';')))
        .filter(|t| !t.is_empty())
        .collect();

    while tokens.first().is_some_and(|t| is_noise_token(t)) {
        tokens.remove(0);
    }
    while tokens.last().is_some_and(|t| is_noise_token(t)) {
        tokens.pop();
    }

    if tokens.is_empty() {
        return None;
    }

    let joined = tokens.join(" ");
    if !joined.chars().any(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(joined.chars().take(60).collect())
}

/// Extract the client's name from any uploaded bid sheet filename:
/// - Prefix before a Verizon sale code: `"MOBI 122226-4T.xlsx"` -> `"MOBI"`
/// - Suffix after a Verizon sale code: `"122226-4T_Acme_Wireless.xlsx"` -> `"Acme Wireless"`
/// - Prefix or suffix around a custom sale filename stem: `"Iphone_Batch_TechCell.xlsx"` -> `"TechCell"`
/// - Standalone client filename: `"Acme Wireless Bids.xlsx"` -> `"Acme Wireless"`
///
/// Ignores unmodified sale filenames and noise words (`UPDATED`, `FINAL`, `copy`, `WESS`, `bids`).
pub fn bidder_name_from_filename(
    filename: &str,
    matched_sale_stem: Option<&str>,
) -> Option<String> {
    let stem = original_filename_stem(filename);

    // 1. Verizon sale code (MMDDYY-nL) present: prefer prefix, else suffix.
    if let Some((start, end)) = find_sale_code(&stem) {
        if let Some(prefix) = clean_bidder_candidate(&stem[..start]) {
            return Some(prefix);
        }
        return clean_bidder_candidate(&stem[end..]);
    }

    // 2. Non-standard sale stem present: strip it so we keep only the client name.
    if let Some(sale_stem) = matched_sale_stem.map(str::trim).filter(|s| s.len() >= 2) {
        if normalize_match_key(&stem) == normalize_match_key(sale_stem) {
            return None;
        }
        let stem_lower = stem.to_ascii_lowercase();
        let sale_lower = sale_stem.to_ascii_lowercase();
        if let Some(pos) = stem_lower.find(&sale_lower) {
            if let Some(prefix) = clean_bidder_candidate(&stem[..pos]) {
                return Some(prefix);
            }
            return clean_bidder_candidate(&stem[pos + sale_lower.len()..]);
        }
    }

    // 3. Standalone client filename (e.g. "Acme Wireless.xlsx" or "John_Doe_Bids.csv").
    clean_bidder_candidate(&stem)
}

/// Verizon lot number from its award filename (`"VerizonBidSalesDeviceLot101617.csv"` -> `"101617"`).
pub fn lot_number_from_filename(filename: &str) -> Option<String> {
    let at = filename.to_ascii_lowercase().rfind("lot")? + 3;
    let digits: String = filename
        .get(at..)?
        .trim_start_matches([' ', '_', '-', '#'])
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then_some(digits)
}

/// Keep readable names while removing characters that are unsafe in filenames or HTTP headers.
fn safe(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            c if c.is_ascii_alphanumeric() => c,
            ' ' | '-' | '_' | '.' | '&' | '(' | ')' => c,
            _ => '_',
        })
        .take(120)
        .collect();
    cleaned.trim().trim_matches('.').to_string()
}

pub fn bidder_sheet_filename(bidder: &str, sale_code: &str, ext: &str) -> String {
    format!("{} {}.{ext}", safe(bidder), safe(sale_code))
}

pub fn wess_stem(sale_code: &str) -> String {
    format!("{}-WESS", safe(sale_code))
}

pub fn award_invoice_filename(bidder: &str, sale_code: &str) -> String {
    format!("{} Award {}.xlsx", safe(bidder), safe(sale_code))
}

/// Edit distance, used only to suggest a known bidder for a misspelt filename prefix.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != *cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_real_filenames() {
        for (name, sale, bidder) in [
            ("122226-4T.xlsx", "122226-4T", None),
            ("MOBI 122226-4T copy.xlsx", "122226-4T", Some("MOBI")),
            ("MOBI 122226-5T-1 copy.xlsx", "122226-5T", Some("MOBI")),
            ("Trillin 122226-4T UPDATED.xlsx", "122226-4T", Some("Trillin")),
            ("122226-5T- WESS.xlsx", "122226-5T", None),
        ] {
            assert_eq!(sale_code_from_filename(name), sale, "{name}");
            assert_eq!(bidder_prefix_from_filename(name).as_deref(), bidder, "{name}");
        }
        assert_eq!(sale_code_from_filename("weekly list.csv"), "weekly list");
        assert_eq!(
            lot_number_from_filename("VerizonBidSalesDeviceLot101617.csv").as_deref(),
            Some("101617")
        );
        assert_eq!(lot_number_from_filename("awards.csv"), None);
        assert_eq!(sale_date("122226-4T"), NaiveDate::from_ymd_opt(2026, 12, 22));
        assert_eq!(sale_date("992226-4T"), None);
        assert_eq!(sale_date("weekly list"), None);
        assert_eq!(edit_distance("trillin", "trillion"), 1);
    }

    #[test]
    fn extracts_client_name_from_prefix_suffix_and_standalone_filenames() {
        for (name, sale_stem, expected) in [
            ("MOBI 122226-4T.xlsx", Some("122226-4T"), Some("MOBI")),
            ("MOBI 122226-5T-1 copy.xlsx", Some("122226-5T"), Some("MOBI")),
            ("Trillin 122226-4T UPDATED.xlsx", Some("122226-4T"), Some("Trillin")),
            ("122226-4T_MOBI.xlsx", Some("122226-4T"), Some("MOBI")),
            ("122126-4I - Acme Wireless.xlsx", Some("122126-4I"), Some("Acme Wireless")),
            ("122126-1I_alexbuyer_FINAL (1).csv", Some("122126-1I"), Some("alexbuyer")),
            ("122226-4T.xlsx", Some("122226-4T"), None),
            ("122226-5T- WESS.xlsx", Some("122226-5T"), None),
            ("122226-5T-1 copy.xlsx", Some("122226-5T"), None),
            ("122226-4T UPDATED.xlsx", Some("122226-4T"), None),
            ("Acme Wireless.xlsx", Some("122226-4T"), Some("Acme Wireless")),
            ("John_Smith_Bids_Final.csv", Some("122226-4T"), Some("John Smith")),
            ("Iphone_Batch_TechCell.xlsx", Some("Iphone_Batch"), Some("TechCell")),
            ("TechCell - weekly list.csv", Some("weekly list"), Some("TechCell")),
            ("Iphone_Batch.xlsx", Some("Iphone_Batch"), None),
            ("bids.xlsx", Some("122226-4T"), None),
            ("Book1.xlsx", Some("122226-4T"), None),
        ] {
            assert_eq!(
                bidder_name_from_filename(name, sale_stem).as_deref(),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn builds_stage_filenames() {
        assert_eq!(bidder_sheet_filename("MOBI", "122226-4T", "xlsx"), "MOBI 122226-4T.xlsx");
        assert_eq!(wess_stem("122226-4T"), "122226-4T-WESS");
        assert_eq!(award_invoice_filename("Mobi", "122226-4T"), "Mobi Award 122226-4T.xlsx");
        assert_eq!(bidder_sheet_filename("a/b\"c", "122226-4T", "csv"), "a_b_c 122226-4T.csv");
    }
}
