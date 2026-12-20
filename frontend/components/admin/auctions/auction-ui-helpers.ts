import type {
  AuctionAccessScope,
  AuctionStatus,
  BatchStatus,
} from "@/types/domain";

export const TIMEZONE_OPTIONS = [
  { value: "America/New_York", label: "Eastern Time (America/New_York)" },
  { value: "America/Chicago", label: "Central Time (America/Chicago)" },
  { value: "America/Denver", label: "Mountain Time (America/Denver)" },
  { value: "America/Los_Angeles", label: "Pacific Time (America/Los_Angeles)" },
  { value: "UTC", label: "UTC (Coordinated Universal Time)" },
  { value: "Europe/London", label: "London (Europe/London)" },
  { value: "Europe/Berlin", label: "Central Europe (Europe/Berlin)" },
  { value: "Asia/Tokyo", label: "Tokyo (Asia/Tokyo)" },
];

export const ACCESS_SCOPE_OPTIONS: {
  value: AuctionAccessScope;
  label: string;
  description: string;
}[] = [
  {
    value: "all_customers",
    label: "All Active Customers",
    description: "Every active customer account can view and bid once published",
  },
  {
    value: "selected_customers",
    label: "Selected Customers Only",
    description: "Restrict visibility to explicitly assigned customer accounts",
  },
];

export function auctionStatusVariant(status: AuctionStatus) {
  switch (status) {
    case "published":
      return "success" as const;
    case "draft":
      return "warning" as const;
    case "closed":
      return "info" as const;
    case "archived":
      return "secondary" as const;
  }
}

export function auctionStatusLabel(status: AuctionStatus): string {
  switch (status) {
    case "draft":
      return "Draft";
    case "published":
      return "Published";
    case "closed":
      return "Closed";
    case "archived":
      return "Archived";
  }
}

export function batchStatusVariant(status: BatchStatus) {
  switch (status) {
    case "published":
      return "success" as const;
    case "ready_for_review":
      return "info" as const;
    case "draft":
      return "warning" as const;
    case "closed":
      return "outline" as const;
    case "archived":
      return "secondary" as const;
  }
}

export function batchStatusLabel(status: BatchStatus): string {
  switch (status) {
    case "draft":
      return "Draft";
    case "ready_for_review":
      return "Ready for Review";
    case "published":
      return "Published";
    case "closed":
      return "Closed";
    case "archived":
      return "Archived";
  }
}

export function accessScopeLabel(scope: AuctionAccessScope): string {
  return scope === "selected_customers" ? "Selected Customers" : "All Customers";
}

export function formatAuctionDateTime(
  iso: string | null,
  timeZone?: string,
): string {
  if (!iso) return "Not scheduled";
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  try {
    return new Intl.DateTimeFormat(undefined, {
      dateStyle: "medium",
      timeStyle: "short",
      timeZone: timeZone || undefined,
    }).format(parsed);
  } catch {
    return new Intl.DateTimeFormat(undefined, {
      dateStyle: "medium",
      timeStyle: "short",
    }).format(parsed);
  }
}

export function formatAuctionDateCompact(iso: string | null): string {
  if (!iso) return "—";
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "numeric",
    minute: "2-digit",
  }).format(parsed);
}

export function formatBatchDate(ymd: string | null): string {
  if (!ymd) return "Unscheduled";
  const parsed = parseYmdToDate(ymd);
  if (!parsed) return ymd;
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
  }).format(parsed);
}

export function formatRelativeTime(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  const diffMs = Date.now() - parsed.getTime();
  const diffMins = Math.floor(diffMs / 60_000);
  if (diffMins < 1) return "Just now";
  if (diffMins < 60) return `${diffMins}m ago`;
  const diffHours = Math.floor(diffMins / 60);
  if (diffHours < 24) return `${diffHours}h ago`;
  const diffDays = Math.floor(diffHours / 24);
  if (diffDays < 7) return `${diffDays}d ago`;
  return new Intl.DateTimeFormat(undefined, { dateStyle: "medium" }).format(
    parsed,
  );
}

export function formatClosingCountdown(iso: string | null): {
  label: string;
  urgent: boolean;
} {
  if (!iso) {
    return { label: "No closing deadline", urgent: false };
  }
  const target = new Date(iso).getTime();
  if (Number.isNaN(target)) {
    return { label: "—", urgent: false };
  }
  const diffMs = target - Date.now();
  if (diffMs <= 0) {
    return { label: "Past closing time", urgent: true };
  }
  const totalMins = Math.floor(diffMs / 60_000);
  const days = Math.floor(totalMins / (60 * 24));
  const hours = Math.floor((totalMins % (60 * 24)) / 60);
  const mins = totalMins % 60;

  if (days >= 2) {
    return { label: `Closes in ${days}d ${hours}h`, urgent: false };
  }
  if (days === 1) {
    return { label: `Closes in 1d ${hours}h`, urgent: true };
  }
  if (hours >= 1) {
    return { label: `Closes in ${hours}h ${mins}m`, urgent: true };
  }
  return { label: `Closes in ${Math.max(mins, 1)}m`, urgent: true };
}

export function combineDateAndTimeToIso(
  date: Date | undefined,
  time: string,
): string | undefined {
  if (!date) return undefined;
  const match = /^(\d{2}):(\d{2})$/.exec(time.trim());
  const hours = match ? Number(match[1]) : 9;
  const minutes = match ? Number(match[2]) : 0;
  const combined = new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate(),
    Math.min(Math.max(hours, 0), 23),
    Math.min(Math.max(minutes, 0), 59),
    0,
    0,
  );
  return combined.toISOString();
}

export function splitIsoToDateAndTime(
  iso: string | null,
  fallbackTime: string,
): { date: Date | undefined; time: string } {
  if (!iso) {
    return { date: undefined, time: fallbackTime };
  }
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) {
    return { date: undefined, time: fallbackTime };
  }
  const hh = String(parsed.getHours()).padStart(2, "0");
  const mm = String(parsed.getMinutes()).padStart(2, "0");
  return {
    date: new Date(parsed.getFullYear(), parsed.getMonth(), parsed.getDate()),
    time: `${hh}:${mm}`,
  };
}

export function formatDateToYmd(date: Date | undefined): string | undefined {
  if (!date) return undefined;
  const yyyy = date.getFullYear();
  const mm = String(date.getMonth() + 1).padStart(2, "0");
  const dd = String(date.getDate()).padStart(2, "0");
  return `${yyyy}-${mm}-${dd}`;
}

export function parseYmdToDate(ymd: string | null): Date | undefined {
  if (!ymd) return undefined;
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(ymd.trim());
  if (!match) return undefined;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const date = new Date(year, month - 1, day);
  return Number.isNaN(date.getTime()) ? undefined : date;
}

export function formatAuditActionLabel(action: string): string {
  const labels: Record<string, string> = {
    "auction.created": "Created auction",
    "auction.updated": "Updated auction",
    "auction.deleted": "Deleted draft auction",
    "auction.published": "Published auction",
    "auction.closed": "Closed auction",
    "auction.archived": "Archived auction",
    "auction.access_updated": "Updated auction access",
    "batch.created": "Created daily batch",
    "batch.updated": "Updated batch",
    "batch.deleted": "Deleted draft batch",
    "batch.published": "Published batch",
    "batch.closed": "Closed batch",
    "import.uploaded": "Uploaded spreadsheet",
    "import.edited": "Edited working spreadsheet",
    "import.mapping_updated": "Updated column mapping",
    "import.reset": "Reset spreadsheet to original",
    "import.confirmed": "Confirmed & persisted inventory",
    "import.exported": "Converted & exported spreadsheet",
    "import.deleted": "Deleted draft import",
    "inventory.item_updated": "Updated inventory item",
    "user.created": "Created user account",
    "user.updated": "Updated user account",
    "user.status_updated": "Updated account status",
    "user.bulk_status_updated": "Bulk updated account statuses",
    "user.password_reset_sent": "Sent password reset email",
    "auth.login_succeeded": "Signed in",
    "auth.customer_registered": "Customer registered",
    "auth.email_verified": "Verified customer email",
  };
  return labels[action] ?? action.replace(/[._]/g, " ");
}
