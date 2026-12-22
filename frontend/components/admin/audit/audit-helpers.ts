import type { AuditCategory, AuditSeverity } from "@/types/domain";

export const AUDIT_ACTION_LABELS: Record<string, string> = {
  // Auth
  "auth.login_succeeded": "Signed In",
  "auth.login_failed": "Failed Sign-In Attempt",
  "auth.logout": "Signed Out",
  "auth.customer_registered": "Customer Self-Registered",
  "auth.email_verified": "Email Address Verified",
  "auth.verification_resent": "Verification Email Resent",
  "auth.password_changed": "Password Changed",
  "auth.password_reset_requested": "Password Reset Requested",
  "auth.password_reset_completed": "Password Reset Completed",

  // Security
  "security.rate_limited": "Rate Limit Blocked Request",
  "security.csrf_rejected": "CSRF Token Rejected",
  "security.access_denied": "Access Denied (Forbidden)",

  // Users
  "user.created": "Created User Account",
  "user.bootstrapped": "Bootstrapped Administrator",
  "user.updated": "Updated User Account",
  "user.profile_updated": "Updated Own Profile",
  "user.status_updated": "Changed Account Status",
  "user.bulk_status_updated": "Bulk Updated Account Statuses",
  "user.sessions_revoked": "Revoked All User Sessions",
  "user.session_revoked": "Revoked Single Session",
  "user.password_reset_sent": "Dispatched Password Reset",
  "user.verification_sent": "Dispatched Verification Email",

  // Auctions & Batches
  "auction.created": "Created Auction Event",
  "auction.updated": "Updated Auction Details",
  "auction.deleted": "Deleted Draft Auction",
  "auction.published": "Published Auction Live",
  "auction.closed": "Closed Auction Event",
  "auction.archived": "Archived Auction Event",
  "auction.access_updated": "Updated Auction Customer Access",
  "batch.created": "Created Auction Batch",
  "batch.updated": "Updated Auction Batch",
  "batch.deleted": "Deleted Draft Batch",
  "batch.published": "Published Auction Batch",
  "batch.closed": "Closed Auction Batch",

  // Imports & Inventory
  "import.uploaded": "Uploaded Verizon Workbook",
  "import.edited": "Edited Working Spreadsheet",
  "import.mapping_updated": "Updated Column Mapping",
  "import.revalidated": "Revalidated Spreadsheet",
  "import.reset": "Reset Sheet to Original",
  "import.confirmed": "Confirmed & Published Inventory",
  "import.exported": "Converted & Exported Sheet",
  "import.original_downloaded": "Downloaded Original Workbook",
  "import.errors_exported": "Exported Validation Error CSV",
  "import.deleted": "Deleted Draft Import",
  "import.mapping_template_created": "Created Mapping Template",
  "import.mapping_template_deleted": "Deleted Mapping Template",
  "inventory.item_updated": "Updated Inventory Item",

  // Bidding & Deductions
  "bid.submitted": "Submitted Bid Sheet",
  "bid.bulk_submitted": "Bulk-Submitted Bid Sheets",
  "bid.revised": "Revised Submitted Bids",
  "bid.withdrawn": "Withdrew Bid Item",
  "bid.prices_imported": "Imported Offline Bid Prices",
  "bid.file_downloaded": "Downloaded Own Bid Sheet",
  "bid.customer_file_downloaded": "Downloaded Customer Bid Sheet",
  "bid.tie_overridden": "Overrode Tied Highest Bid",
  "bid.deductions_updated": "Updated Invisible Deductions",
  "bid.deductions_cleared": "Cleared Invisible Deductions",

  // Pricing Guard
  "pricing.thresholds_updated": "Updated Price Guard Thresholds",
  "pricing.profiles_recalculated": "Recalculated Learned Price Ranges",
  "pricing.observation_excluded": "Updated Historical Price Observation",

  // Exports
  "export.created": "Generated Verizon Export",
  "export.downloaded": "Downloaded Export Workbook",
  "export.snapshot_downloaded": "Downloaded Winner Snapshot",
  "export.settings_updated": "Updated Default Export Settings",

  // Results
  "results.won_matched": "Matched Verizon Won-Bids File",
  "results.winner_exported": "Exported Winner Report",
  "results.customer_history_exported": "Exported Customer History",

  // Audit
  "audit.exported": "Exported Audit Logs",
};

export function formatAuditActionTitle(action: string): string {
  return (
    AUDIT_ACTION_LABELS[action] ??
    action
      .split(/[._]/)
      .filter(Boolean)
      .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
      .join(" ")
  );
}

export function severityBadgeVariant(severity: AuditSeverity) {
  switch (severity) {
    case "critical":
      return "destructive" as const;
    case "warning":
      return "warning" as const;
    default:
      return "secondary" as const;
  }
}

export function severityLabel(severity: AuditSeverity): string {
  switch (severity) {
    case "critical":
      return "Critical";
    case "warning":
      return "High-Impact";
    default:
      return "Info";
  }
}

export function categoryLabel(category: AuditCategory | string): string {
  const labels: Record<string, string> = {
    all: "All Events",
    auth_security: "Auth & Security",
    auth: "Auth",
    security: "Security",
    user: "Users",
    auction_batch: "Auctions",
    auction: "Auction",
    batch: "Batch",
    import_inventory: "Imports",
    import: "Import",
    inventory: "Inventory",
    bid: "Bidding",
    pricing: "Price Guard",
    export: "Exports",
    results: "Results",
    audit: "Audit",
    system: "System",
  };
  return labels[category] ?? category;
}

export function actorRoleBadgeVariant(role: string) {
  switch (role) {
    case "admin":
      return "default" as const;
    case "customer":
      return "info" as const;
    default:
      return "secondary" as const;
  }
}

export function formatEntityTypeLabel(entityType: string): string {
  return entityType
    .split("_")
    .filter(Boolean)
    .map((p) => p.charAt(0).toUpperCase() + p.slice(1))
    .join(" ");
}

export function truncateUuid(id: string | null): string {
  if (!id) return "—";
  if (id.length <= 13) return id;
  return `${id.slice(0, 8)}…${id.slice(-4)}`;
}

export function formatAuditTimestampLocal(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).format(parsed);
}

export function formatAuditTimestampUtc(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  return parsed.toISOString().replace("T", " ").replace(/\.\d+Z$/, " UTC");
}

export function parseUserAgentSummary(ua: string | null): string {
  if (!ua || !ua.trim()) return "Unknown client";
  const lower = ua.toLowerCase();

  let browser = "HTTP Client";
  if (lower.includes("edg/")) browser = "Edge";
  else if (lower.includes("chrome/") && !lower.includes("chromium"))
    browser = "Chrome";
  else if (lower.includes("firefox/")) browser = "Firefox";
  else if (lower.includes("safari/") && !lower.includes("chrome/"))
    browser = "Safari";
  else if (lower.includes("curl/")) browser = "cURL";
  else if (lower.includes("postman")) browser = "Postman";
  else if (lower.includes("python")) browser = "Python";

  let os = "";
  if (lower.includes("iphone") || lower.includes("ipad")) os = "iOS";
  else if (lower.includes("android")) os = "Android";
  else if (lower.includes("mac os x") || lower.includes("macintosh"))
    os = "macOS";
  else if (lower.includes("windows")) os = "Windows";
  else if (lower.includes("linux")) os = "Linux";

  return os ? `${browser} on ${os}` : browser;
}

function asString(value: unknown): string | null {
  if (typeof value === "string" && value.trim().length > 0) {
    return value.trim();
  }
  if (typeof value === "number" || typeof value === "boolean") {
    return String(value);
  }
  return null;
}

/**
 * Produce a concise single-line operational summary from structured audit metadata.
 */
export function summarizeAuditMetadata(
  action: string,
  metadata: Record<string, unknown> | null | undefined,
): string {
  if (!metadata || Object.keys(metadata).length === 0) {
    return "No extra payload";
  }

  const parts: string[] = [];

  if (action.startsWith("security.")) {
    const reason = asString(metadata.reason);
    const method = asString(metadata.method);
    const path = asString(metadata.path) ?? asString(metadata.endpoint);
    const hint = asString(metadata.identifier_hint);
    if (reason) parts.push(reason.replace(/_/g, " "));
    if (method && path) parts.push(`${method} ${path}`);
    else if (path) parts.push(path);
    if (hint) parts.push(hint);
    if (parts.length > 0) return parts.join(" · ");
  }

  if (action === "auth.login_failed") {
    const reason = asString(metadata.reason);
    const identifier = asString(metadata.identifier);
    if (reason) parts.push(reason.replace(/_/g, " "));
    if (identifier) parts.push(identifier);
    if (parts.length > 0) return parts.join(" · ");
  }

  if (action === "bid.deductions_updated") {
    const globalDed = asString(metadata.global_deduction);
    const perFileCount = asString(metadata.per_file_count);
    if (globalDed) parts.push(`Global -$${globalDed}`);
    else parts.push("No global deduction");
    if (perFileCount && perFileCount !== "0") {
      parts.push(`${perFileCount} file override(s)`);
    }
    return parts.join(" · ");
  }

  if (action === "bid.deductions_cleared") {
    const count =
      asString(metadata.cleared_rules_count) ??
      asString(metadata.removed_rules);
    return count ? `Cleared ${count} deduction rule(s)` : "Cleared deductions";
  }

  if (action === "bid.revised") {
    const count = asString(metadata.revised_count);
    const revisions = Array.isArray(metadata.revisions)
      ? metadata.revisions
      : [];
    if (count) parts.push(`${count} lot(s) revised`);
    const first = revisions[0] as Record<string, unknown> | undefined;
    if (first) {
      const lid = asString(first.listing_id);
      const prev = asString(first.previous_price);
      const next = asString(first.new_price);
      if (lid && prev && next) {
        parts.push(`${lid}: $${prev} → $${next}`);
      }
    }
    if (parts.length > 0) return parts.join(" · ");
  }

  if (action === "bid.submitted" || action === "bid.bulk_submitted") {
    const sub = asString(metadata.total_submitted);
    const rev = asString(metadata.total_revised);
    const files = asString(metadata.file_count);
    const val = asString(metadata.total_offer_value);
    if (sub && sub !== "0") parts.push(`${sub} new`);
    if (rev && rev !== "0") parts.push(`${rev} revised`);
    if (files) parts.push(`${files} file(s)`);
    if (val) parts.push(`$${val}`);
    if (parts.length > 0) return parts.join(" · ");
  }

  if (action === "bid.prices_imported") {
    const file = asString(metadata.filename);
    const matched = asString(metadata.matched_rows);
    const invalid = asString(metadata.invalid_rows);
    if (file) parts.push(file);
    if (matched) parts.push(`${matched} matched`);
    if (invalid && invalid !== "0") parts.push(`${invalid} invalid`);
    if (parts.length > 0) return parts.join(" · ");
  }

  if (action === "bid.tie_overridden") {
    const user = asString(metadata.selected_username);
    const amount = asString(metadata.amount);
    if (user) parts.push(`Winner @${user}`);
    if (amount) parts.push(`$${amount}`);
    if (parts.length > 0) return parts.join(" · ");
  }

  if (action === "audit.exported") {
    const fmt = asString(metadata.format)?.toUpperCase();
    const rows = asString(metadata.row_count);
    if (fmt) parts.push(fmt);
    if (rows) parts.push(`${rows} records`);
    if (parts.length > 0) return parts.join(" · ");
  }

  // Generic highlight keys ordered by human usefulness
  const priorityKeys: Array<[string, string]> = [
    ["filename", ""],
    ["original_filename", ""],
    ["title", ""],
    ["name", ""],
    ["customer_username", "@"],
    ["username", "@"],
    ["email", ""],
    ["new_status", "Status: "],
    ["status", "Status: "],
    ["format", "Format: "],
    ["row_count", "Rows: "],
    ["imported_items", "Items: "],
    ["matched_won_count", "Matched: "],
    ["updated_count", "Updated: "],
    ["revoked_sessions", "Revoked: "],
    ["action", "Edit: "],
    ["column_name", "Col: "],
    ["role", "Role: "],
    ["reason", "Reason: "],
  ];

  for (const [key, prefix] of priorityKeys) {
    const val = asString(metadata[key]);
    if (val) {
      parts.push(`${prefix}${val}`);
      if (parts.length >= 3) break;
    }
  }

  if (parts.length > 0) {
    return parts.join(" · ");
  }

  const keys = Object.keys(metadata).slice(0, 3);
  return keys.map((k) => `${k}: ${String(metadata[k])}`).join(" · ");
}

export function formatMetadataKey(key: string): string {
  return key
    .split("_")
    .filter(Boolean)
    .map((p) => p.charAt(0).toUpperCase() + p.slice(1))
    .join(" ");
}
