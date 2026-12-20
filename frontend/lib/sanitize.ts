/**
 * Client-side input sanitization utilities.
 * Note: Backend validation & parameterized SQL remain authoritative; client sanitization
 * normalizes user input early, prevents accidental formatting bugs, and gives immediate feedback.
 */

const CONTROL_CHARS_SINGLE_LINE = /[\u0000-\u001F\u007F]/g;
const CONTROL_CHARS_MULTILINE = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]/g;
const HTML_TAG_PATTERN = /<\/?[^>]+(>|$)/g;
const DANGEROUS_PROTOCOL_PATTERN = /\b(?:javascript|vbscript|data):/gi;

export function stripControlChars(value: string, multiline = false): string {
  return value.replace(
    multiline ? CONTROL_CHARS_MULTILINE : CONTROL_CHARS_SINGLE_LINE,
    "",
  );
}

export function stripHtmlTags(value: string): string {
  return value
    .replace(HTML_TAG_PATTERN, "")
    .replace(DANGEROUS_PROTOCOL_PATTERN, "");
}

export function collapseWhitespace(value: string): string {
  return value.replace(/\s+/g, " ").trim();
}

export interface SanitizeTextOptions {
  multiline?: boolean;
  maxLength?: number;
  trim?: boolean;
}

/**
 * General text sanitizer suitable for names, titles, notes, and descriptions.
 */
export function sanitizeText(
  value: string,
  options: SanitizeTextOptions = {},
): string {
  const { multiline = false, maxLength, trim = false } = options;
  let cleaned = stripHtmlTags(stripControlChars(value, multiline));
  if (trim) {
    cleaned = multiline ? cleaned.trim() : collapseWhitespace(cleaned);
  }
  if (maxLength !== undefined && maxLength >= 0) {
    cleaned = cleaned.slice(0, maxLength);
  }
  return cleaned;
}

/**
 * Normalizes email addresses while typing or on blur (strips spaces, control chars, lowercases).
 */
export function sanitizeEmail(value: string): string {
  return stripControlChars(value)
    .replace(/\s+/g, "")
    .toLowerCase()
    .slice(0, 254);
}

/**
 * Normalizes usernames while typing (lowercase alphanumeric plus `.`, `_`, `-`, max 32 chars).
 */
export function sanitizeUsername(value: string): string {
  return stripControlChars(value)
    .toLowerCase()
    .replace(/[^a-z0-9._-]/g, "")
    .slice(0, 32);
}

/**
 * Normalizes auction reference codes while typing (uppercase alphanumeric plus `-`, `_`, `.`, max 64 chars).
 */
export function sanitizeReferenceCode(value: string): string {
  return stripControlChars(value)
    .toUpperCase()
    .replace(/[^A-Z0-9._-]/g, "")
    .slice(0, 64);
}

/**
 * Restricts currency input to digits and at most one decimal point with up to 2 fractional digits.
 */
export function sanitizeCurrencyInput(value: string): string {
  const stripped = value.replace(/[^0-9.]/g, "");
  const [rawWhole = "", ...rest] = stripped.split(".");
  const whole = rawWhole.replace(/^0+(?=\d)/, "").slice(0, 12);
  if (rest.length === 0) {
    return whole;
  }
  const decimals = rest.join("").slice(0, 2);
  return `${whole || "0"}.${decimals}`;
}

/**
 * Restricts integer input to unsigned digits only.
 */
export function sanitizeIntegerInput(value: string, maxDigits = 9): string {
  const digits = value.replace(/\D/g, "");
  return digits.replace(/^0+(?=\d)/, "").slice(0, maxDigits);
}

/**
 * Normalizes inventory / auction search queries without stripping valid item IDs or grades.
 */
export function sanitizeSearchQuery(value: string, maxLength = 120): string {
  return stripHtmlTags(stripControlChars(value)).slice(0, maxLength);
}

/**
 * Sanitizes phone numbers while preserving standard punctuation.
 */
export function sanitizePhone(value: string): string {
  return value.replace(/[^0-9+\-().\s]/g, "").slice(0, 24);
}

/**
 * Sanitizes uploaded filenames to strip directory traversal and unsafe characters.
 */
export function sanitizeFilename(value: string): string {
  const base = value.split(/[/\\]/).pop() ?? "file";
  const cleaned = stripControlChars(base)
    .replace(/\.\.+/g, ".")
    .replace(/[^a-zA-Z0-9._\-\s]/g, "_")
    .trim();
  return cleaned.slice(0, 180) || "workbook.xlsx";
}

export interface FileValidationResult {
  valid: boolean;
  sanitizedName: string;
  error?: string;
}

const ALLOWED_SPREADSHEET_MIME_TYPES = new Set([
  "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
  "application/vnd.ms-excel",
  "text/csv",
  "application/csv",
  "text/plain",
  "application/octet-stream",
  "",
]);

/**
 * Validates an uploaded Excel (`.xlsx`, `.xls`) or CSV (`.csv`) spreadsheet before upload.
 */
export function validateExcelFile(
  file: File,
  maxBytes = 25 * 1024 * 1024,
): FileValidationResult {
  const sanitizedName = sanitizeFilename(file.name);
  const lower = sanitizedName.toLowerCase();

  if (
    !lower.endsWith(".xlsx") &&
    !lower.endsWith(".xls") &&
    !lower.endsWith(".csv")
  ) {
    return {
      valid: false,
      sanitizedName,
      error: "Only Excel (.xlsx, .xls) and CSV (.csv) spreadsheets are supported.",
    };
  }

  if (file.type && !ALLOWED_SPREADSHEET_MIME_TYPES.has(file.type)) {
    return {
      valid: false,
      sanitizedName,
      error: "Invalid spreadsheet file type. Upload a valid .xlsx, .xls, or .csv file.",
    };
  }

  if (file.size <= 0) {
    return {
      valid: false,
      sanitizedName,
      error: "The selected file is empty.",
    };
  }

  if (file.size > maxBytes) {
    const maxMb = (maxBytes / (1024 * 1024)).toFixed(0);
    return {
      valid: false,
      sanitizedName,
      error: `File exceeds the maximum allowed size of ${maxMb} MB.`,
    };
  }

  return { valid: true, sanitizedName };
}

export const validateSpreadsheetFile = validateExcelFile;

export type InputSanitizerKind =
  | "none"
  | "text"
  | "multiline"
  | "email"
  | "username"
  | "referenceCode"
  | "currency"
  | "integer"
  | "search"
  | "phone";

export function applySanitizer(
  value: string,
  kind: InputSanitizerKind = "none",
  maxLength?: number,
): string {
  switch (kind) {
    case "text":
      return sanitizeText(value, { multiline: false, maxLength });
    case "multiline":
      return sanitizeText(value, { multiline: true, maxLength });
    case "email":
      return sanitizeEmail(value);
    case "username":
      return sanitizeUsername(value);
    case "referenceCode":
      return sanitizeReferenceCode(value);
    case "currency":
      return sanitizeCurrencyInput(value);
    case "integer":
      return sanitizeIntegerInput(value, maxLength ?? 9);
    case "search":
      return sanitizeSearchQuery(value, maxLength ?? 120);
    case "phone":
      return sanitizePhone(value);
    case "none":
    default:
      return maxLength !== undefined ? value.slice(0, maxLength) : value;
  }
}
