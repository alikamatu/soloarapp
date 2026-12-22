"use client";

import * as React from "react";
import { useRouter, useSearchParams } from "next/navigation";
import {
  Activity,
  AlertTriangle,
  Download,
  Eye,
  FileSpreadsheet,
  Filter,
  Lock,
  Radio,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  Users,
  X,
} from "lucide-react";

import { AuditDetailSheet } from "@/components/admin/audit/audit-detail-sheet";
import {
  actorRoleBadgeVariant,
  categoryLabel,
  formatAuditActionTitle,
  formatAuditTimestampLocal,
  formatAuditTimestampUtc,
  formatEntityTypeLabel,
  severityBadgeVariant,
  severityLabel,
  summarizeAuditMetadata,
  truncateUuid,
} from "@/components/admin/audit/audit-helpers";
import {
  formatDateToYmd,
  formatRelativeTime,
} from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { DateRange } from "@/components/ui/calendar";
import { Combobox, type ComboboxOption } from "@/components/ui/combobox";
import { DateRangePicker } from "@/components/ui/date-picker";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { SearchInput } from "@/components/ui/search-input";
import { Select, type SelectOption } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, type TabOption } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { auditApi, type ListAuditLogsQuery } from "@/lib/audit";
import type { PaginationMeta } from "@/types/api";
import type {
  AuditActorRoleFilter,
  AuditLogRecord,
  AuditSeverity,
  AuditSummary,
  ExportFileFormat,
} from "@/types/domain";

type DatePreset = "all" | "today" | "24h" | "7d" | "30d" | "custom";
type AutoRefreshMode = "off" | "15" | "30";

const SEVERITY_OPTIONS: SelectOption[] = [
  { value: "", label: "All Severities" },
  {
    value: "critical",
    label: "Critical & Security",
    description: "Failed logins, 403/CSRF blocks, rate limits, suspensions",
  },
  {
    value: "warning",
    label: "High-Impact",
    description: "Deductions, tie overrides, revisions, closures, exports",
  },
  { value: "info", label: "Standard Info" },
];

const ACTOR_ROLE_OPTIONS: SelectOption[] = [
  { value: "", label: "All Actor Roles" },
  { value: "admin", label: "Administrators" },
  { value: "customer", label: "Customers" },
  { value: "system", label: "System / Unauthenticated" },
];

const DATE_PRESET_OPTIONS: SelectOption[] = [
  { value: "all", label: "All Time" },
  { value: "24h", label: "Last 24 Hours" },
  { value: "today", label: "Today (UTC)" },
  { value: "7d", label: "Last 7 Days" },
  { value: "30d", label: "Last 30 Days" },
  { value: "custom", label: "Custom Date Range" },
];

const PER_PAGE_OPTIONS: SelectOption[] = [
  { value: "25", label: "25 / page" },
  { value: "50", label: "50 / page" },
  { value: "100", label: "100 / page" },
];

const AUTO_REFRESH_OPTIONS: SelectOption[] = [
  { value: "off", label: "Live: Off" },
  { value: "15", label: "Live: 15s" },
  { value: "30", label: "Live: 30s" },
];

function computeDateBounds(
  preset: DatePreset,
  customRange: DateRange,
): { from?: string; to?: string } {
  const now = new Date();
  switch (preset) {
    case "24h":
      return {
        from: new Date(now.getTime() - 24 * 60 * 60 * 1000).toISOString(),
      };
    case "today": {
      const ymd = now.toISOString().slice(0, 10);
      return { from: ymd, to: ymd };
    }
    case "7d":
      return {
        from: new Date(now.getTime() - 7 * 24 * 60 * 60 * 1000).toISOString(),
      };
    case "30d":
      return {
        from: new Date(now.getTime() - 30 * 24 * 60 * 60 * 1000).toISOString(),
      };
    case "custom":
      return {
        from: formatDateToYmd(customRange.from),
        to: formatDateToYmd(customRange.to),
      };
    default:
      return {};
  }
}

function AdminAuditLogsContent() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const { toast } = useToast();

  // Initialize URL-backed forensic filters once from query params
  const [category, setCategory] = React.useState<string>(
    () => searchParams.get("category") || "all",
  );
  const [severity, setSeverity] = React.useState<AuditSeverity | "">(() => {
    const raw = searchParams.get("severity");
    return raw === "critical" || raw === "warning" || raw === "info" ? raw : "";
  });
  const [actionFilter, setActionFilter] = React.useState<string>(
    () => searchParams.get("action") || "",
  );
  const [actorRole, setActorRole] = React.useState<AuditActorRoleFilter>(() => {
    const raw = searchParams.get("actor_role");
    return raw === "admin" || raw === "customer" || raw === "system" ? raw : "";
  });
  const [entityType, setEntityType] = React.useState<string>(
    () => searchParams.get("entity_type") || "",
  );
  const [entityId, setEntityId] = React.useState<string>(
    () => searchParams.get("entity_id") || "",
  );
  const [actorUserId, setActorUserId] = React.useState<string>(
    () => searchParams.get("actor_user_id") || "",
  );
  const [ipAddress, setIpAddress] = React.useState<string>(
    () => searchParams.get("ip_address") || "",
  );
  const [requestId, setRequestId] = React.useState<string>(
    () => searchParams.get("request_id") || "",
  );
  const [searchInput, setSearchInput] = React.useState<string>(
    () => searchParams.get("search") || "",
  );
  const [debouncedSearch, setDebouncedSearch] = React.useState<string>(
    () => searchParams.get("search") || "",
  );

  const [datePreset, setDatePreset] = React.useState<DatePreset>("all");
  const [customRange, setCustomRange] = React.useState<DateRange>({});
  const [page, setPage] = React.useState<number>(1);
  const [perPage, setPerPage] = React.useState<number>(25);
  const [autoRefresh, setAutoRefresh] = React.useState<AutoRefreshMode>("off");
  const [reloadTick, setReloadTick] = React.useState<number>(0);

  // Data state
  const [summary, setSummary] = React.useState<AuditSummary | null>(null);
  const [summaryError, setSummaryError] = React.useState<unknown>(null);

  const [logs, setLogs] = React.useState<AuditLogRecord[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [listError, setListError] = React.useState<unknown>(null);
  const [resolvedListKey, setResolvedListKey] = React.useState<string>("");

  const [inspectAuditId, setInspectAuditId] = React.useState<string | null>(
    null,
  );
  const [exportingFormat, setExportingFormat] =
    React.useState<ExportFileFormat | null>(null);

  // Debounce free-text search
  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      const next = searchInput.trim();
      setDebouncedSearch((prev) => {
        if (prev !== next) {
          setPage(1);
        }
        return next;
      });
    }, 260);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  // Live auto-refresh timer (default Off)
  React.useEffect(() => {
    if (autoRefresh === "off") return;
    const ms = Number(autoRefresh) * 1000;
    const id = window.setInterval(() => {
      setReloadTick((t) => t + 1);
    }, ms);
    return () => window.clearInterval(id);
  }, [autoRefresh]);

  // Keep key pivot params reflected in browser URL for easy sharing/bookmarking
  React.useEffect(() => {
    const params = new URLSearchParams();
    if (category && category !== "all") params.set("category", category);
    if (severity) params.set("severity", severity);
    if (actionFilter) params.set("action", actionFilter);
    if (actorRole) params.set("actor_role", actorRole);
    if (entityType) params.set("entity_type", entityType);
    if (entityId) params.set("entity_id", entityId);
    if (actorUserId) params.set("actor_user_id", actorUserId);
    if (ipAddress) params.set("ip_address", ipAddress);
    if (requestId) params.set("request_id", requestId);
    if (debouncedSearch) params.set("search", debouncedSearch);

    const qs = params.toString();
    const nextUrl = qs ? `/admin/audit-logs?${qs}` : "/admin/audit-logs";
    router.replace(nextUrl, { scroll: false });
  }, [
    category,
    severity,
    actionFilter,
    actorRole,
    entityType,
    entityId,
    actorUserId,
    ipAddress,
    requestId,
    debouncedSearch,
    router,
  ]);

  const activeFilterQuery = React.useMemo<ListAuditLogsQuery>(() => {
    const bounds = computeDateBounds(datePreset, customRange);
    return {
      page,
      per_page: perPage,
      search: debouncedSearch || undefined,
      category: category !== "all" ? category : undefined,
      action: actionFilter || undefined,
      severity: severity || undefined,
      entity_type: entityType || undefined,
      entity_id: entityId || undefined,
      actor_user_id: actorUserId || undefined,
      actor_role: actorRole || undefined,
      ip_address: ipAddress || undefined,
      request_id: requestId || undefined,
      from: bounds.from,
      to: bounds.to,
    };
  }, [
    page,
    perPage,
    debouncedSearch,
    category,
    actionFilter,
    severity,
    entityType,
    entityId,
    actorUserId,
    actorRole,
    ipAddress,
    requestId,
    datePreset,
    customRange,
  ]);

  const listRequestKey = React.useMemo(
    () => JSON.stringify({ q: activeFilterQuery, tick: reloadTick }),
    [activeFilterQuery, reloadTick],
  );

  // Load KPI summary & filter facets
  React.useEffect(() => {
    const controller = new AbortController();
    auditApi
      .summary(controller.signal)
      .then((res) => {
        setSummary(res.data);
        setSummaryError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setSummaryError(err);
      });
    return () => controller.abort();
  }, [reloadTick]);

  // Load paginated filtered audit logs
  React.useEffect(() => {
    const controller = new AbortController();
    auditApi
      .list(activeFilterQuery, controller.signal)
      .then((res) => {
        setLogs(res.data);
        setPagination(res.pagination);
        setListError(null);
        setResolvedListKey(listRequestKey);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setListError(err);
        setResolvedListKey(listRequestKey);
      });
    return () => controller.abort();
  }, [activeFilterQuery, listRequestKey]);

  const isListLoading = listRequestKey !== resolvedListKey;
  const isInitialSummaryLoading = summary === null && !summaryError;

  const categoryCountMap = React.useMemo(() => {
    const map = new Map<string, number>();
    for (const item of summary?.category_counts ?? []) {
      map.set(item.category, item.count);
    }
    return map;
  }, [summary]);

  const categoryTabs = React.useMemo<TabOption[]>(() => {
    const countOf = (...keys: string[]) =>
      keys.reduce((acc, k) => acc + (categoryCountMap.get(k) ?? 0), 0);

    return [
      { value: "all", label: "All Events", count: summary?.total_events },
      {
        value: "auth_security",
        label: "Auth & Security",
        count: countOf("auth", "security"),
      },
      { value: "user", label: "Users", count: countOf("user") },
      {
        value: "auction_batch",
        label: "Auctions",
        count: countOf("auction", "batch"),
      },
      {
        value: "import_inventory",
        label: "Imports",
        count: countOf("import", "inventory"),
      },
      { value: "bid", label: "Bidding", count: countOf("bid") },
      { value: "export", label: "Exports", count: countOf("export") },
      { value: "results", label: "Results", count: countOf("results") },
      { value: "audit", label: "Audit", count: countOf("audit") },
    ];
  }, [categoryCountMap, summary?.total_events]);

  const actionOptions = React.useMemo<ComboboxOption[]>(() => {
    const actions = summary?.available_actions ?? [];
    return actions.map((code) => ({
      value: code,
      label: formatAuditActionTitle(code),
      description: code,
      keywords: [code, code.replace(/[._]/g, " ")],
    }));
  }, [summary]);

  const hasActiveFilters = Boolean(
    category !== "all" ||
      severity ||
      actionFilter ||
      actorRole ||
      entityType ||
      entityId ||
      actorUserId ||
      ipAddress ||
      requestId ||
      debouncedSearch ||
      datePreset !== "all",
  );

  function resetAllFilters() {
    setCategory("all");
    setSeverity("");
    setActionFilter("");
    setActorRole("");
    setEntityType("");
    setEntityId("");
    setActorUserId("");
    setIpAddress("");
    setRequestId("");
    setSearchInput("");
    setDebouncedSearch("");
    setDatePreset("all");
    setCustomRange({});
    setPage(1);
  }

  async function handleExport(format: ExportFileFormat) {
    setExportingFormat(format);
    try {
      await auditApi.downloadExport(format, activeFilterQuery);
      toast({
        variant: "success",
        title: `Audit logs exported (${format.toUpperCase()})`,
        description:
          "Download started. This export action was automatically recorded in the audit ledger.",
      });
      // Refresh so the new `audit.exported` entry appears immediately
      setReloadTick((t) => t + 1);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Audit export failed",
        description: getErrorMessage(err),
      });
    } finally {
      setExportingFormat(null);
    }
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Audit Logs"
        description="Immutable forensic ledger across authentication, security controls, accounts, auctions, Verizon imports, bids, deductions, exports, and winner matching."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <div className="w-[132px]">
              <Select
                ariaLabel="Live auto-refresh interval"
                options={AUTO_REFRESH_OPTIONS}
                value={autoRefresh}
                onValueChange={(next) => {
                  const typed = next as AutoRefreshMode;
                  if (typed === autoRefresh) return;
                  setAutoRefresh(typed);
                }}
              />
            </div>

            <Button
              type="button"
              variant="secondary"
              size="sm"
              isLoading={isListLoading}
              leftIcon={<RefreshCw className="h-4 w-4" />}
              onClick={() => setReloadTick((t) => t + 1)}
            >
              Refresh
            </Button>

            <Button
              type="button"
              variant="secondary"
              size="sm"
              isLoading={exportingFormat === "csv"}
              disabled={exportingFormat !== null && exportingFormat !== "csv"}
              leftIcon={<Download className="h-4 w-4" />}
              onClick={() => handleExport("csv")}
            >
              Export CSV
            </Button>

            <Button
              type="button"
              variant="default"
              size="sm"
              isLoading={exportingFormat === "xlsx"}
              disabled={exportingFormat !== null && exportingFormat !== "xlsx"}
              leftIcon={<FileSpreadsheet className="h-4 w-4" />}
              onClick={() => handleExport("xlsx")}
            >
              Export Excel
            </Button>
          </div>
        }
      />

      {autoRefresh !== "off" ? (
        <div className="flex items-center justify-between gap-3 bg-primary-soft px-4 py-2.5 text-xs text-primary">
          <span className="flex items-center gap-2 font-medium">
            <Radio className="h-3.5 w-3.5 animate-pulse" />
            Live monitoring active — polling new immutable audit logs every{" "}
            {autoRefresh} seconds.
          </span>
          <button
            type="button"
            onClick={() => setAutoRefresh("off")}
            className="font-semibold underline-offset-4 hover:underline"
          >
            Pause
          </button>
        </div>
      ) : null}

      <ApiErrorBanner error={summaryError} />

      {/* KPI Strip */}
      <SmoothReveal
        isLoading={isInitialSummaryLoading}
        skeleton={
          <div className="grid grid-cols-2 gap-2 lg:grid-cols-5">
            {[1, 2, 3, 4, 5].map((i) => (
              <div key={i} className="space-y-2 bg-muted p-4">
                <Skeleton className="h-3 w-24" />
                <Skeleton className="h-7 w-16" />
                <Skeleton className="h-3 w-28" />
              </div>
            ))}
          </div>
        }
      >
        {summary ? (
          <div className="grid grid-cols-2 gap-2 lg:grid-cols-5">
            <div className="bg-muted p-4">
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">Total Records</p>
                <Lock
                  className="h-3.5 w-3.5 text-success"
                  aria-hidden="true"
                />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {summary.total_events.toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] text-success">
                Append-only DB protected
              </p>
            </div>

            <div className="bg-muted p-4">
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">Events (24h)</p>
                <Activity
                  className="h-3.5 w-3.5 text-primary"
                  aria-hidden="true"
                />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {summary.events_last_24h.toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                {summary.events_last_7d.toLocaleString()} in last 7 days
              </p>
            </div>

            <button
              type="button"
              onClick={() => {
                setSeverity("critical");
                setCategory("all");
                setPage(1);
              }}
              className="bg-muted p-4 text-left transition-colors hover:bg-destructive-soft"
            >
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">
                  Security Alerts (24h)
                </p>
                <ShieldAlert
                  className="h-3.5 w-3.5 text-destructive"
                  aria-hidden="true"
                />
              </div>
              <p
                className={`mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums ${
                  summary.security_alerts_24h > 0
                    ? "text-destructive"
                    : "text-foreground"
                }`}
              >
                {summary.security_alerts_24h.toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] text-muted-foreground">
                Click to filter critical events
              </p>
            </button>

            <button
              type="button"
              onClick={() => {
                setSeverity("warning");
                setCategory("all");
                setPage(1);
              }}
              className="bg-muted p-4 text-left transition-colors hover:bg-warning-soft"
            >
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">
                  High-Impact (24h)
                </p>
                <AlertTriangle
                  className="h-3.5 w-3.5 text-warning"
                  aria-hidden="true"
                />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {summary.high_impact_events_24h.toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] text-muted-foreground">
                Deductions, ties, resets, exports
              </p>
            </button>

            <div className="col-span-2 bg-muted p-4 lg:col-span-1">
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">
                  Active Actors (24h)
                </p>
                <Users
                  className="h-3.5 w-3.5 text-muted-foreground"
                  aria-hidden="true"
                />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {summary.unique_actors_24h.toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] text-muted-foreground">
                {summary.newest_event_at
                  ? `Latest ${formatRelativeTime(summary.newest_event_at)}`
                  : "No events recorded"}
              </p>
            </div>
          </div>
        ) : null}
      </SmoothReveal>

      {/* Category Quick-Filter Tabs */}
      <Tabs
        options={categoryTabs}
        value={category}
        onValueChange={(next) => {
          if (next === category) return;
          setCategory(next);
          setPage(1);
        }}
      />

      {/* Search & Forensic Filters Toolbar */}
      <section className="space-y-3 bg-muted p-4">
        <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2 lg:grid-cols-12">
          <div className="lg:col-span-4">
            <SearchInput
              value={searchInput}
              onValueChange={setSearchInput}
              placeholder="Search actor, IP, Request ID, Listing Id, filename, metadata…"
              aria-label="Search audit logs"
            />
          </div>

          <div className="lg:col-span-2">
            <Select
              ariaLabel="Filter by severity"
              options={SEVERITY_OPTIONS}
              value={severity}
              onValueChange={(next) => {
                const typed = next as AuditSeverity | "";
                if (typed === severity) return;
                setSeverity(typed);
                setPage(1);
              }}
            />
          </div>

          <div className="lg:col-span-2">
            <Select
              ariaLabel="Filter by actor role"
              options={ACTOR_ROLE_OPTIONS}
              value={actorRole}
              onValueChange={(next) => {
                const typed = next as AuditActorRoleFilter;
                if (typed === actorRole) return;
                setActorRole(typed);
                setPage(1);
              }}
            />
          </div>

          <div className="lg:col-span-2">
            <Combobox
              options={actionOptions}
              values={actionFilter ? [actionFilter] : []}
              onValuesChange={(vals) => {
                const next = vals[0] ?? "";
                if (next === actionFilter) return;
                setActionFilter(next);
                setPage(1);
              }}
              placeholder="All Actions"
              searchPlaceholder="Search action code…"
              emptyText="No matching action"
            />
          </div>

          <div className="lg:col-span-2">
            <Select
              ariaLabel="Date range preset"
              options={DATE_PRESET_OPTIONS}
              value={datePreset}
              onValueChange={(next) => {
                const typed = next as DatePreset;
                if (typed === datePreset) return;
                setDatePreset(typed);
                setPage(1);
              }}
            />
          </div>
        </div>

        {datePreset === "custom" ? (
          <div className="flex flex-wrap items-center gap-3 pt-1">
            <div className="w-full max-w-xs">
              <DateRangePicker
                value={customRange}
                onValueChange={(nextRange) => {
                  setCustomRange(nextRange);
                  setPage(1);
                }}
                placeholder="Pick start and end dates…"
              />
            </div>
            <p className="text-xs text-muted-foreground">
              Filtering inclusive UTC dates across audit timestamps.
            </p>
          </div>
        ) : null}

        {/* Active Forensic Pivot Chips */}
        {hasActiveFilters ? (
          <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="flex items-center gap-1 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                <Filter className="h-3 w-3" />
                Active Filters:
              </span>

              {entityId ? (
                <button
                  type="button"
                  onClick={() => {
                    setEntityId("");
                    setEntityType("");
                    setPage(1);
                  }}
                  className="inline-flex items-center gap-1.5 bg-primary-soft px-2.5 py-1 font-mono text-xs text-primary transition-colors hover:bg-secondary"
                >
                  Entity: {entityType ? `${entityType} ` : ""}
                  {truncateUuid(entityId)}
                  <X className="h-3 w-3" />
                </button>
              ) : null}

              {requestId ? (
                <button
                  type="button"
                  onClick={() => {
                    setRequestId("");
                    setPage(1);
                  }}
                  className="inline-flex items-center gap-1.5 bg-primary-soft px-2.5 py-1 font-mono text-xs text-primary transition-colors hover:bg-secondary"
                >
                  Request: {truncateUuid(requestId)}
                  <X className="h-3 w-3" />
                </button>
              ) : null}

              {actorUserId ? (
                <button
                  type="button"
                  onClick={() => {
                    setActorUserId("");
                    setPage(1);
                  }}
                  className="inline-flex items-center gap-1.5 bg-primary-soft px-2.5 py-1 font-mono text-xs text-primary transition-colors hover:bg-secondary"
                >
                  Actor: {truncateUuid(actorUserId)}
                  <X className="h-3 w-3" />
                </button>
              ) : null}

              {ipAddress ? (
                <button
                  type="button"
                  onClick={() => {
                    setIpAddress("");
                    setPage(1);
                  }}
                  className="inline-flex items-center gap-1.5 bg-primary-soft px-2.5 py-1 font-mono text-xs text-primary transition-colors hover:bg-secondary"
                >
                  IP: {ipAddress}
                  <X className="h-3 w-3" />
                </button>
              ) : null}

              {actionFilter ? (
                <button
                  type="button"
                  onClick={() => {
                    setActionFilter("");
                    setPage(1);
                  }}
                  className="inline-flex items-center gap-1.5 bg-secondary px-2.5 py-1 font-mono text-xs text-foreground transition-colors hover:bg-accent"
                >
                  {actionFilter}
                  <X className="h-3 w-3" />
                </button>
              ) : null}
            </div>

            <Button
              type="button"
              variant="ghost"
              size="sm"
              leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
              onClick={resetAllFilters}
            >
              Reset All
            </Button>
          </div>
        ) : null}
      </section>

      <ApiErrorBanner error={listError} />

      {/* Responsive Audit Stream */}
      <DataTableShell
        isLoading={isListLoading && logs.length === 0}
        isEmpty={!isListLoading && logs.length === 0 && !listError}
        emptyTitle="No matching audit records"
        emptyDescription={
          hasActiveFilters
            ? "No immutable audit entries matched your current filters. Clear or broaden your search criteria."
            : "Platform audit records will appear here automatically as administrators and customers interact with the system."
        }
        emptyAction={
          hasActiveFilters ? (
            <Button
              type="button"
              variant="secondary"
              size="sm"
              onClick={resetAllFilters}
            >
              Clear All Filters
            </Button>
          ) : undefined
        }
        pagination={pagination}
        onPageChange={(nextPage) => setPage(nextPage)}
        toolbar={
          <div className="flex flex-wrap items-center justify-between gap-2 bg-muted px-4 py-2.5 text-xs text-muted-foreground">
            <span className="tabular-nums">
              {pagination
                ? `${pagination.total.toLocaleString()} matching immutable record(s)`
                : "Loading immutable ledger…"}
              {isListLoading && logs.length > 0 ? " · Updating…" : ""}
            </span>
            <div className="w-[122px]">
              <Select
                ariaLabel="Rows per page"
                options={PER_PAGE_OPTIONS}
                value={String(perPage)}
                onValueChange={(next) => {
                  const parsed = Number(next);
                  if (parsed === perPage) return;
                  setPerPage(parsed);
                  setPage(1);
                }}
              />
            </div>
          </div>
        }
      >
        {/* Desktop Forensic Table */}
        <div className="hidden overflow-x-auto lg:block">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="bg-secondary text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                <th className="px-3.5 py-3">Timestamp</th>
                <th className="px-3.5 py-3">Severity</th>
                <th className="px-3.5 py-3">Event</th>
                <th className="px-3.5 py-3">Actor</th>
                <th className="px-3.5 py-3">Target</th>
                <th className="px-3.5 py-3">Highlights</th>
                <th className="px-3.5 py-3">IP / Request</th>
                <th className="px-3.5 py-3 text-right">Inspect</th>
              </tr>
            </thead>
            <tbody>
              {logs.map((entry, idx) => (
                <tr
                  key={entry.id}
                  onClick={() => setInspectAuditId(entry.id)}
                  className={`cursor-pointer transition-colors hover:bg-accent ${
                    idx % 2 === 0 ? "bg-card" : "bg-muted"
                  }`}
                >
                  <td className="whitespace-nowrap px-3.5 py-3 align-top">
                    <p
                      className="font-medium tabular-nums text-foreground"
                      title={formatAuditTimestampUtc(entry.created_at)}
                    >
                      {formatRelativeTime(entry.created_at)}
                    </p>
                    <p className="mt-0.5 text-[11px] tabular-nums text-muted-foreground">
                      {formatAuditTimestampLocal(entry.created_at)}
                    </p>
                  </td>

                  <td className="whitespace-nowrap px-3.5 py-3 align-top">
                    <div className="flex flex-col items-start gap-1">
                      <Badge
                        variant={severityBadgeVariant(entry.severity)}
                        dot
                      >
                        {severityLabel(entry.severity)}
                      </Badge>
                      <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
                        {categoryLabel(entry.category)}
                      </span>
                    </div>
                  </td>

                  <td className="px-3.5 py-3 align-top">
                    <p className="font-semibold text-foreground">
                      {formatAuditActionTitle(entry.action)}
                    </p>
                    <p className="mt-0.5 font-mono text-[11px] text-muted-foreground">
                      {entry.action}
                    </p>
                  </td>

                  <td className="px-3.5 py-3 align-top">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="font-medium text-foreground">
                        {entry.actor_username
                          ? `@${entry.actor_username}`
                          : entry.actor_email ?? "System"}
                      </span>
                      <Badge variant={actorRoleBadgeVariant(entry.actor_role)}>
                        {entry.actor_role}
                      </Badge>
                    </div>
                    {entry.actor_email ? (
                      <p className="mt-0.5 max-w-[180px] truncate text-[11px] text-muted-foreground">
                        {entry.actor_email}
                      </p>
                    ) : null}
                  </td>

                  <td className="whitespace-nowrap px-3.5 py-3 align-top">
                    <p className="font-medium text-foreground">
                      {formatEntityTypeLabel(entry.entity_type)}
                    </p>
                    <p className="mt-0.5 font-mono text-[11px] text-muted-foreground">
                      {truncateUuid(entry.entity_id)}
                    </p>
                  </td>

                  <td className="max-w-[260px] px-3.5 py-3 align-top">
                    <p className="line-clamp-2 text-xs text-foreground">
                      {summarizeAuditMetadata(entry.action, entry.metadata)}
                    </p>
                  </td>

                  <td className="whitespace-nowrap px-3.5 py-3 align-top font-mono text-[11px] text-muted-foreground">
                    <p className="text-foreground">
                      {entry.ip_address ?? "—"}
                    </p>
                    <p className="mt-0.5">
                      {entry.request_id && entry.request_id !== "unknown"
                        ? truncateUuid(entry.request_id)
                        : "—"}
                    </p>
                  </td>

                  <td className="whitespace-nowrap px-3.5 py-3 text-right align-top">
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      aria-label={`Inspect audit record ${entry.action}`}
                      leftIcon={<Eye className="h-3.5 w-3.5" />}
                      onClick={(e) => {
                        e.stopPropagation();
                        setInspectAuditId(entry.id);
                      }}
                    >
                      Details
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        {/* Mobile Stacked Borderless List */}
        <div className="space-y-1.5 lg:hidden">
          {logs.map((entry) => (
            <button
              key={entry.id}
              type="button"
              onClick={() => setInspectAuditId(entry.id)}
              className="flex min-h-[44px] w-full flex-col gap-2 bg-muted p-4 text-left transition-colors active:bg-accent"
            >
              <div className="flex items-start justify-between gap-2">
                <div className="flex flex-wrap items-center gap-1.5">
                  <Badge variant={severityBadgeVariant(entry.severity)} dot>
                    {severityLabel(entry.severity)}
                  </Badge>
                  <Badge variant="outline">
                    {categoryLabel(entry.category)}
                  </Badge>
                </div>
                <span className="shrink-0 text-[11px] tabular-nums text-muted-foreground">
                  {formatRelativeTime(entry.created_at)}
                </span>
              </div>

              <div>
                <p className="text-sm font-semibold text-foreground">
                  {formatAuditActionTitle(entry.action)}
                </p>
                <p className="mt-0.5 font-mono text-[11px] text-muted-foreground">
                  {entry.action}
                </p>
              </div>

              <p className="text-xs text-foreground">
                {summarizeAuditMetadata(entry.action, entry.metadata)}
              </p>

              <div className="flex flex-wrap items-center justify-between gap-2 pt-1 text-[11px] text-muted-foreground">
                <span>
                  {entry.actor_username
                    ? `@${entry.actor_username}`
                    : entry.actor_email ?? "System"}{" "}
                  ({entry.actor_role})
                </span>
                <span className="font-mono">
                  {entry.ip_address ?? formatEntityTypeLabel(entry.entity_type)}
                </span>
              </div>
            </button>
          ))}
        </div>
      </DataTableShell>

      {/* Forensic Side Sheet */}
      <AuditDetailSheet
        auditId={inspectAuditId}
        onClose={() => setInspectAuditId(null)}
        onSelectAuditId={(nextId) => setInspectAuditId(nextId)}
        onPivotRequestId={(reqId) => {
          setRequestId(reqId);
          setPage(1);
        }}
        onPivotEntity={(eType, eId) => {
          setEntityType(eType);
          setEntityId(eId);
          setPage(1);
        }}
        onPivotActor={(userId) => {
          setActorUserId(userId);
          setPage(1);
        }}
        onPivotIp={(ip) => {
          setIpAddress(ip);
          setPage(1);
        }}
      />
    </div>
  );
}

export default function AdminAuditLogsPage() {
  return (
    <React.Suspense fallback={<PageSkeleton />}>
      <AdminAuditLogsContent />
    </React.Suspense>
  );
}
