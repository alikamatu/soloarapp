"use client";

import * as React from "react";
import { useSearchParams } from "next/navigation";
import {
  CheckCircle2,
  Database,
  Download,
  FileSpreadsheet,
  RefreshCw,
  Save,
  Search,
  Settings2,
  ShieldCheck,
  Sliders,
} from "lucide-react";

import { formatAuctionDateTime } from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { Select } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { auctionsApi } from "@/lib/auctions";
import { biddingApi } from "@/lib/bidding";
import { exportsApi } from "@/lib/exports";
import type { PaginationMeta } from "@/types/api";
import type {
  AdminAuctionBidOverview,
  AuctionRecord,
  AvailableExportColumns,
  ExportFileFormat,
  ExportRecord,
  ExportSettings,
  ExportType,
  HighestBidSnapshot,
} from "@/types/domain";

function formatUsd(raw: string | number | null | undefined): string {
  if (raw === null || raw === undefined || raw === "") return "—";
  const num = typeof raw === "number" ? raw : Number.parseFloat(raw);
  if (!Number.isFinite(num)) return "—";
  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(num);
}

function formatBytes(bytes: number | null): string {
  if (!bytes) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function exportTypeLabel(t: ExportType): string {
  switch (t) {
    case "aggregated_highest":
      return "Aggregated Highest Bids";
    case "individual_customer":
      return "Individual Customer File";
    case "all_bids_detail":
      return "All Individual Bids";
    case "wess_submission":
      return "WESS File";
    case "verizon_sheet":
      return "Verizon Sheet";
  }
}

/** These follow one sale's file layout, so they always need a sheet. */
function isSubmissionType(t: ExportType): boolean {
  return t === "wess_submission" || t === "verizon_sheet";
}

type ExportStudioTab = "builder" | "history" | "defaults";

function AdminExportsStudio() {
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const initialAuctionId = searchParams.get("auction_id") ?? "";
  const initialImportId = searchParams.get("import_id") ?? "";

  const [activeTab, setActiveTab] = React.useState<ExportStudioTab>("builder");

  // Shared lookup data
  const [auctions, setAuctions] = React.useState<AuctionRecord[]>([]);
  const [selectedAuctionId, setSelectedAuctionId] =
    React.useState(initialAuctionId);
  const [overview, setOverview] =
    React.useState<AdminAuctionBidOverview | null>(null);
  const [isLoadingInitial, setIsLoadingInitial] = React.useState(true);

  // Saved Default Download Settings
  const [savedSettings, setSavedSettings] =
    React.useState<ExportSettings | null>(null);
  const [settingsForm, setSettingsForm] = React.useState<
    Omit<ExportSettings, "updated_at">
  >({
    default_format: "xlsx",
    excluded_columns: [],
    default_filename_pattern: "{original_name}_highest_bids",
    include_unbid_rows: true,
    preserve_worksheet_name: true,
    multi_sheet_default: true,
  });
  const [defaultExcludedInput, setDefaultExcludedInput] = React.useState("");
  const [isSavingSettings, setIsSavingSettings] = React.useState(false);
  const [settingsError, setSettingsError] = React.useState<unknown>(null);

  // Builder state
  const [exportType, setExportType] =
    React.useState<ExportType>("aggregated_highest");
  const [selectedImportId, setSelectedImportId] =
    React.useState(initialImportId);
  const [selectedCustomerId, setSelectedCustomerId] = React.useState("");
  const [format, setFormat] = React.useState<ExportFileFormat>("xlsx");
  const [customFilename, setCustomFilename] = React.useState("");
  const [excludedColumns, setExcludedColumns] = React.useState<string[]>([]);
  const [includeUnbidRows, setIncludeUnbidRows] = React.useState(true);
  const [multiSheet, setMultiSheet] = React.useState(true);
  const [applyDeductions, setApplyDeductions] = React.useState(true);
  const [saveAsDefault, setSaveAsDefault] = React.useState(false);

  const [availableColumns, setAvailableColumns] =
    React.useState<AvailableExportColumns | null>(null);
  const [isCreatingExport, setIsCreatingExport] = React.useState(false);
  const [createError, setCreateError] = React.useState<unknown>(null);

  // Export history
  const [exportsList, setExportsList] = React.useState<ExportRecord[]>([]);
  const [historyPagination, setHistoryPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [historyPage, setHistoryPage] = React.useState(1);
  const [isLoadingHistory, setIsLoadingHistory] = React.useState(true);
  const [historyError, setHistoryError] = React.useState<unknown>(null);
  const [historyTick, setHistoryTick] = React.useState(0);

  // Winner snapshot viewer drawer
  const [snapshotExport, setSnapshotExport] =
    React.useState<ExportRecord | null>(null);
  const [snapshots, setSnapshots] = React.useState<HighestBidSnapshot[]>([]);
  const [snapshotPagination, setSnapshotPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [snapshotPage, setSnapshotPage] = React.useState(1);
  const [snapshotSearch, setSnapshotSearch] = React.useState("");
  const [snapshotWinnersOnly, setSnapshotWinnersOnly] = React.useState(true);
  const [snapshotResolvedKey, setSnapshotResolvedKey] = React.useState("");

  const snapshotRequestKey = snapshotExport
    ? `${snapshotExport.id}:${snapshotPage}:${snapshotSearch.trim()}:${snapshotWinnersOnly}`
    : "";
  const isLoadingSnapshots =
    Boolean(snapshotRequestKey) && snapshotResolvedKey !== snapshotRequestKey;

  // Load auctions + saved admin default download settings on mount
  React.useEffect(() => {
    const controller = new AbortController();
    Promise.all([
      auctionsApi.list(
        { per_page: 100, sort_by: "created_at", sort_dir: "desc" },
        controller.signal,
      ),
      exportsApi.getSettings(controller.signal),
    ])
      .then(([aucRes, settingsRes]) => {
        setAuctions(aucRes.data);
        setSelectedAuctionId((prev) => {
          if (prev && aucRes.data.some((a) => a.id === prev)) return prev;
          return aucRes.data[0]?.id ?? "";
        });

        const s = settingsRes.data;
        setSavedSettings(s);
        setSettingsForm({
          default_format: s.default_format,
          excluded_columns: s.excluded_columns,
          default_filename_pattern: s.default_filename_pattern,
          include_unbid_rows: s.include_unbid_rows,
          preserve_worksheet_name: s.preserve_worksheet_name,
          multi_sheet_default: s.multi_sheet_default,
        });
        setDefaultExcludedInput(s.excluded_columns.join(", "));

        // Pre-populate builder with admin's saved default download preferences
        setFormat(s.default_format);
        setExcludedColumns(s.excluded_columns);
        setIncludeUnbidRows(s.include_unbid_rows);
        setMultiSheet(s.multi_sheet_default);
      })
      .catch(() => {})
      .finally(() => {
        if (!controller.signal.aborted) setIsLoadingInitial(false);
      });
    return () => controller.abort();
  }, []);

  // Load sheets + customer list for selected auction
  React.useEffect(() => {
    if (!selectedAuctionId) return;
    const controller = new AbortController();
    biddingApi
      .getAdminBidOverview(selectedAuctionId, controller.signal)
      .then((res) => setOverview(res.data))
      .catch(() => {});
    return () => controller.abort();
  }, [selectedAuctionId]);

  // Load available columns whenever scope changes
  React.useEffect(() => {
    if (!selectedAuctionId) return;
    const controller = new AbortController();
    exportsApi
      .listAvailableColumns(
        {
          auction_id: selectedAuctionId,
          import_id: selectedImportId || undefined,
          export_type: exportType,
        },
        controller.signal,
      )
      .then((res) => setAvailableColumns(res.data))
      .catch(() => {});
    return () => controller.abort();
  }, [selectedAuctionId, selectedImportId, exportType]);

  // Load export history
  React.useEffect(() => {
    const controller = new AbortController();
    exportsApi
      .list(
        {
          page: historyPage,
          per_page: 25,
          auction_id: selectedAuctionId || undefined,
        },
        controller.signal,
      )
      .then((res) => {
        setExportsList(res.data);
        setHistoryPagination(res.pagination);
        setHistoryError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setHistoryError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setIsLoadingHistory(false);
      });
    return () => controller.abort();
  }, [selectedAuctionId, historyPage, historyTick]);

  // Load snapshots for inspected export
  React.useEffect(() => {
    if (!snapshotExport || !snapshotRequestKey) return;
    const controller = new AbortController();
    const requestKey = snapshotRequestKey;
    exportsApi
      .listSnapshots(
        snapshotExport.id,
        {
          page: snapshotPage,
          per_page: 100,
          search: snapshotSearch.trim() || undefined,
          winners_only: snapshotWinnersOnly,
        },
        controller.signal,
      )
      .then((res) => {
        setSnapshots(res.data);
        setSnapshotPagination(res.pagination);
      })
      .catch(() => {})
      .finally(() => {
        if (!controller.signal.aborted) setSnapshotResolvedKey(requestKey);
      });
    return () => controller.abort();
  }, [
    snapshotExport,
    snapshotPage,
    snapshotSearch,
    snapshotWinnersOnly,
    snapshotRequestKey,
  ]);

  function toggleExcludedColumn(colName: string) {
    setExcludedColumns((prev) => {
      const exists = prev.some(
        (c) => c.toLowerCase() === colName.toLowerCase(),
      );
      if (exists) {
        return prev.filter((c) => c.toLowerCase() !== colName.toLowerCase());
      }
      return [...prev, colName];
    });
  }

  function applyVerizonSubmissionPreset() {
    if (!availableColumns) return;
    setExcludedColumns(availableColumns.verizon_preset_excluded);
    setIncludeUnbidRows(true);
    toast({
      variant: "info",
      title: "Applied Verizon Submission Preset",
      description:
        "Excluded Username & internal summary columns. Exact columns A–G kept; winner snapshot still retained internally.",
    });
  }

  function applyInternalWinnerPreset() {
    setExcludedColumns([]);
    toast({
      variant: "info",
      title: "Applied Internal Winner Record Preset",
      description:
        "All original Verizon columns plus Username, Extended Total, Bid Count, and Runner-Up Price are included.",
    });
  }

  const selectedStem =
    overview?.sheets.find((s) => s.import_id === selectedImportId)
      ?.original_stem ?? "122126-4I";
  const submissionFilename =
    exportType === "wess_submission"
      ? `${selectedStem}-WESS.${format}`
      : `${selectedStem}.${format}`;
  const needsSheet =
    exportType === "individual_customer" || isSubmissionType(exportType);

  async function handleGenerateExport(event: React.FormEvent) {
    event.preventDefault();
    if (!selectedAuctionId) return;
    setCreateError(null);
    setIsCreatingExport(true);

    try {
      const res = await exportsApi.create({
        auction_id: selectedAuctionId,
        import_id: selectedImportId || null,
        customer_id:
          exportType === "individual_customer"
            ? selectedCustomerId || null
            : null,
        export_type: exportType,
        format,
        filename: customFilename.trim() || undefined,
        excluded_columns: excludedColumns,
        include_unbid_rows: includeUnbidRows,
        multi_sheet: multiSheet,
        apply_deductions:
          exportType === "aggregated_highest" ? applyDeductions : false,
        save_as_default: saveAsDefault,
      });

      const created = res.data;
      setHistoryTick((t) => t + 1);

      if (saveAsDefault) {
        const refreshed = await exportsApi.getSettings();
        setSavedSettings(refreshed.data);
        setSettingsForm({
          default_format: refreshed.data.default_format,
          excluded_columns: refreshed.data.excluded_columns,
          default_filename_pattern: refreshed.data.default_filename_pattern,
          include_unbid_rows: refreshed.data.include_unbid_rows,
          preserve_worksheet_name: refreshed.data.preserve_worksheet_name,
          multi_sheet_default: refreshed.data.multi_sheet_default,
        });
        setDefaultExcludedInput(refreshed.data.excluded_columns.join(", "));
      }

      // Immediately stream the generated file to the browser
      await exportsApi.download(created.id, created.filename);

      toast({
        variant: "success",
        title: `Exported ${created.filename}`,
        description:
          created.snapshot_count > 0
            ? `${created.row_count.toLocaleString()} rows exported · ${created.snapshot_count.toLocaleString()} permanent highest-bid winner snapshot rows saved.`
            : `${created.row_count.toLocaleString()} rows exported successfully.`,
      });
    } catch (err) {
      setCreateError(err);
    } finally {
      setIsCreatingExport(false);
    }
  }

  async function handleSaveDefaultSettings(event: React.FormEvent) {
    event.preventDefault();
    setSettingsError(null);
    setIsSavingSettings(true);

    const parsedExcluded = defaultExcludedInput
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);

    try {
      const res = await exportsApi.updateSettings({
        ...settingsForm,
        excluded_columns: parsedExcluded,
      });
      setSavedSettings(res.data);
      setSettingsForm({
        default_format: res.data.default_format,
        excluded_columns: res.data.excluded_columns,
        default_filename_pattern: res.data.default_filename_pattern,
        include_unbid_rows: res.data.include_unbid_rows,
        preserve_worksheet_name: res.data.preserve_worksheet_name,
        multi_sheet_default: res.data.multi_sheet_default,
      });
      setFormat(res.data.default_format);
      setExcludedColumns(res.data.excluded_columns);
      setIncludeUnbidRows(res.data.include_unbid_rows);
      setMultiSheet(res.data.multi_sheet_default);

      toast({
        variant: "success",
        title: "Default download settings saved",
        description:
          "Future exports will automatically load these format, filename, and column-exclusion defaults.",
      });
    } catch (err) {
      setSettingsError(err);
    } finally {
      setIsSavingSettings(false);
    }
  }

  // Unique customers who submitted bids on the selected sheet (for Individual Customer mode)
  const customersForSelectedSheet = React.useMemo(() => {
    const files = overview?.customer_files ?? [];
    const filtered = selectedImportId
      ? files.filter((f) => f.import_id === selectedImportId)
      : files;
    const map = new Map<string, { id: string; label: string; desc: string }>();
    for (const f of filtered) {
      if (!map.has(f.customer_id)) {
        map.set(f.customer_id, {
          id: f.customer_id,
          label: `@${f.username} (${f.customer_full_name})`,
          desc: `${f.bid_count} bids · ${formatUsd(f.total_offer_value)}`,
        });
      }
    }
    return Array.from(map.values());
  }, [overview, selectedImportId]);

  if (isLoadingInitial) {
    return <PageSkeleton />;
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Export Studio & Winner Snapshots"
        description="Export Aggregated Highest Bids or individual customer files as Excel (.xlsx) or CSV, exclude any columns, name files freely, save default download settings, and retain permanent highest-bid winner snapshots."
        actions={
          <Button
            type="button"
            variant="ghost"
            size="sm"
            leftIcon={<RefreshCw className="h-4 w-4" />}
            onClick={() => setHistoryTick((t) => t + 1)}
          >
            Refresh
          </Button>
        }
      />

      <Tabs
        value={activeTab}
        onValueChange={(v) => setActiveTab(v as ExportStudioTab)}
        options={[
          { value: "builder", label: "Custom Export Builder" },
          {
            value: "history",
            label: "Export History & Winner Snapshots",
            count: exportsList.length,
          },
          { value: "defaults", label: "Default Download Settings" },
        ]}
      />

      {/* TAB 1: CUSTOM EXPORT BUILDER */}
      {activeTab === "builder" ? (
        <form onSubmit={handleGenerateExport} className="space-y-6">
          {createError ? <ApiErrorBanner error={createError} /> : null}

          <div className="grid gap-6 lg:grid-cols-[1.35fr_1fr]">
            {/* Left Column: Scope, Format, Custom Filename */}
            <div className="space-y-5 bg-muted p-5">
              <div className="flex items-center gap-2">
                <FileSpreadsheet className="h-4 w-4 text-primary" />
                <h2 className="text-sm font-semibold text-foreground">
                  1. Dataset, Format &amp; File Name
                </h2>
              </div>

              <div className="grid gap-4 sm:grid-cols-2">
                <FormField id="export-auction" label="Auction Event" required>
                  <Select
                    id="export-auction"
                    value={selectedAuctionId}
                    placeholder="Select auction…"
                    options={auctions.map((a) => ({
                      value: a.id,
                      label: a.title,
                      description: `${a.status.toUpperCase()}${a.reference_code ? ` · ${a.reference_code}` : ""}`,
                    }))}
                    onValueChange={(next) => {
                      setSelectedAuctionId(next);
                      setSelectedImportId("");
                      setSelectedCustomerId("");
                    }}
                  />
                </FormField>

                <FormField id="export-type" label="Export Dataset" required>
                  <Select
                    id="export-type"
                    value={exportType}
                    options={[
                      {
                        value: "aggregated_highest",
                        label: "Aggregated Highest Bids",
                        description:
                          "Highest Unit Offer Price per Listing Id + saves Winner Snapshot",
                      },
                      {
                        value: "wess_submission",
                        label: "WESS File",
                        description:
                          "Winning bids for one sale, with your price and the bidder's price side by side",
                      },
                      {
                        value: "verizon_sheet",
                        label: "Verizon Sheet",
                        description:
                          "Verizon's own sheet for one sale with the final prices filled in",
                      },
                      {
                        value: "individual_customer",
                        label: "Individual Customer Bid File",
                        description:
                          "Single customer's sheet with Username column",
                      },
                      {
                        value: "all_bids_detail",
                        label: "All Individual Bids (Audit)",
                        description:
                          "Every bid from every customer across selected file(s)",
                      },
                    ]}
                    onValueChange={(next) => {
                      const type = next as ExportType;
                      setExportType(type);
                      if (isSubmissionType(type) && !selectedImportId) {
                        setSelectedImportId(
                          overview?.sheets[0]?.import_id ?? "",
                        );
                      }
                    }}
                  />
                </FormField>

                <FormField
                  id="export-sheet"
                  label="Verizon Bid Sheet"
                  required={needsSheet}
                >
                  <Select
                    id="export-sheet"
                    value={selectedImportId}
                    options={[
                      ...(!needsSheet
                        ? [
                            {
                              value: "",
                              label: "All Verizon Sheets in Auction",
                              description:
                                "Multi-sheet Excel tabs or combined CSV",
                            },
                          ]
                        : []),
                      ...(overview?.sheets ?? []).map((s) => ({
                        value: s.import_id,
                        label: s.original_stem,
                        description: `${s.original_filename} · ${s.listings_with_bids}/${s.total_listings} bid`,
                      })),
                    ]}
                    onValueChange={setSelectedImportId}
                  />
                </FormField>

                {exportType === "individual_customer" ? (
                  <FormField
                    id="export-customer"
                    label="Customer Account"
                    required
                  >
                    <Select
                      id="export-customer"
                      value={selectedCustomerId}
                      placeholder="Select customer…"
                      options={customersForSelectedSheet.map((c) => ({
                        value: c.id,
                        label: c.label,
                        description: c.desc,
                      }))}
                      onValueChange={setSelectedCustomerId}
                    />
                  </FormField>
                ) : (
                  <FormField id="export-format" label="File Format" required>
                    <Select
                      id="export-format"
                      value={format}
                      options={[
                        {
                          value: "xlsx",
                          label: "Excel Workbook (.xlsx)",
                          description:
                            "Preserves original Verizon sheet names & currency formatting",
                        },
                        {
                          value: "csv",
                          label: "CSV Spreadsheet (.csv)",
                          description: "UTF-8 RFC-4180 plain-text CSV",
                        },
                      ]}
                      onValueChange={(next) =>
                        setFormat(next as ExportFileFormat)
                      }
                    />
                  </FormField>
                )}
              </div>

              {exportType === "individual_customer" ? (
                <FormField id="export-format-ind" label="File Format" required>
                  <Select
                    id="export-format-ind"
                    value={format}
                    options={[
                      { value: "xlsx", label: "Excel Workbook (.xlsx)" },
                      { value: "csv", label: "CSV Spreadsheet (.csv)" },
                    ]}
                    onValueChange={(next) =>
                      setFormat(next as ExportFileFormat)
                    }
                  />
                </FormField>
              ) : null}

              <FormField
                id="export-custom-filename"
                label="Custom Export Filename"
                optional
                hint={
                  isSubmissionType(exportType)
                    ? `Leave blank to use ${submissionFilename}.`
                    : `Leave blank to use your saved default pattern (${savedSettings?.default_filename_pattern ?? "{original_name}_highest_bids"}). Extension (.${format}) is appended automatically.`
                }
              >
                <Input
                  id="export-custom-filename"
                  value={customFilename}
                  sanitizer="text"
                  maxLength={140}
                  placeholder={
                    isSubmissionType(exportType)
                      ? submissionFilename
                      : selectedImportId
                      ? `${overview?.sheets.find((s) => s.import_id === selectedImportId)?.original_stem ?? "122126-4I"}_verizon_submit`
                      : "Verizon_Daily_Highest_Bids"
                  }
                  onValueChange={setCustomFilename}
                />
              </FormField>

              <div className="space-y-2.5 bg-card p-4">
                {exportType === "aggregated_highest" ? (
                  <Checkbox
                    checked={applyDeductions}
                    onCheckedChange={setApplyDeductions}
                    label="Apply invisible unit price deductions to exported Unit Offer Price"
                    description={
                      overview?.has_any_deductions
                        ? `Active on this auction: Verizon Net Total ${formatUsd(overview.adjusted_bid_total_value)} · Invisible Spread ${formatUsd(overview.total_margin_value)} (stored invisibly in Winner Snapshot for add-back when Verizon awards return).`
                        : "Defaults ON — deducts configured global/per-file amounts from Unit Offer Price while storing the invisible deduction for post-award add-back."
                    }
                  />
                ) : null}
                <Checkbox
                  checked={includeUnbidRows}
                  onCheckedChange={setIncludeUnbidRows}
                  label="Keep all original Verizon rows (leave unbid Unit Offer Price blank)"
                  description="Recommended ON for Verizon submissions so Verizon's original Listing Id row structure stays untouched."
                />
                {format === "xlsx" &&
                exportType === "aggregated_highest" &&
                !selectedImportId ? (
                  <Checkbox
                    checked={multiSheet}
                    onCheckedChange={setMultiSheet}
                    label="Create separate Excel tabs per Verizon file (122126-1I, 122126-2T, 122126-3T, 122126-4I)"
                    description="Uncheck to combine all Verizon sheets into a single flat Excel worksheet."
                  />
                ) : null}
                <Checkbox
                  checked={saveAsDefault}
                  onCheckedChange={setSaveAsDefault}
                  label="Save these format, column-exclusion, and row choices as my default download settings"
                />
              </div>

              {exportType === "aggregated_highest" ? (
                <Alert variant="info">
                  <AlertTitle className="flex items-center gap-1.5">
                    <ShieldCheck className="h-4 w-4" />
                    <span>Permanent Highest-Bid Winner Snapshot Guaranteed</span>
                  </AlertTitle>
                  <AlertDescription>
                    Even when you exclude <code className="font-mono">Username</code>{" "}
                    from the Verizon submission file, this export permanently
                    snapshots every <code className="font-mono">Listing Id → Winning Username</code>{" "}
                    record in PostgreSQL for instant Verizon Won-Bids matching.
                  </AlertDescription>
                </Alert>
              ) : null}
            </div>

            {/* Right Column: Except Columns (Column Exclusion Picker) */}
            <div className="space-y-4 bg-muted p-5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <Sliders className="h-4 w-4 text-primary" />
                  <h2 className="text-sm font-semibold text-foreground">
                    2. Columns to Include / Except ({excludedColumns.length}{" "}
                    excluded)
                  </h2>
                </div>
              </div>

              <p className="text-xs text-muted-foreground">
                Uncheck any column you want to <strong>except (exclude)</strong>{" "}
                from the exported spreadsheet, or click a one-click preset:
              </p>

              <div className="flex flex-wrap gap-2">
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  onClick={applyVerizonSubmissionPreset}
                >
                  Verizon Submission (Hide Username)
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={applyInternalWinnerPreset}
                >
                  Internal Winner Record (Keep All)
                </Button>
              </div>

              <div className="space-y-1.5">
                {(availableColumns?.columns ?? []).map((col) => {
                  const isExcluded = excludedColumns.some(
                    (c) => c.toLowerCase() === col.name.toLowerCase(),
                  );
                  return (
                    <div
                      key={col.name}
                      className={`flex items-center justify-between gap-3 px-3 py-2.5 ${
                        isExcluded ? "bg-secondary" : "bg-card"
                      }`}
                    >
                      <Checkbox
                        checked={!isExcluded}
                        onCheckedChange={() => toggleExcludedColumn(col.name)}
                        label={col.name}
                      />
                      <div className="flex items-center gap-1.5">
                        <Badge
                          variant={
                            col.source === "verizon_original"
                              ? "outline"
                              : "secondary"
                          }
                        >
                          {col.source === "verizon_original"
                            ? "Verizon"
                            : "Added"}
                        </Badge>
                        {isExcluded ? (
                          <Badge variant="destructive">Excluded</Badge>
                        ) : (
                          <Badge variant="success">Included</Badge>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>

              <div className="pt-2">
                <Button
                  type="submit"
                  className="w-full"
                  isLoading={isCreatingExport}
                  loadingText="Generating & snapshotting…"
                  disabled={
                    !selectedAuctionId ||
                    (needsSheet && !selectedImportId) ||
                    (exportType === "individual_customer" &&
                      (!selectedImportId || !selectedCustomerId))
                  }
                  leftIcon={<Download className="h-4 w-4" />}
                >
                  Generate &amp; Download .{format.toUpperCase()}
                </Button>
              </div>
            </div>
          </div>
        </form>
      ) : null}

      {/* TAB 2: EXPORT HISTORY & WINNER SNAPSHOTS */}
      {activeTab === "history" ? (
        <div className="space-y-4">
          {historyError ? <ApiErrorBanner error={historyError} /> : null}

          <DataTableShell
            isLoading={isLoadingHistory}
            isEmpty={exportsList.length === 0}
            pagination={historyPagination}
            onPageChange={setHistoryPage}
            emptyTitle="No exports generated yet"
            emptyDescription="Use the Custom Export Builder to generate an Aggregated Highest-Bid Excel or CSV file and save its permanent winner snapshot."
            emptyAction={
              <Button
                type="button"
                size="sm"
                onClick={() => setActiveTab("builder")}
              >
                Open Export Builder
              </Button>
            }
          >
            <table className="w-full min-w-[880px] text-left text-xs">
              <thead>
                <tr className="bg-secondary text-[11px] uppercase tracking-wider text-muted-foreground">
                  <th className="px-3 py-3">Export Filename</th>
                  <th className="px-3 py-3">Type</th>
                  <th className="px-3 py-3">Format</th>
                  <th className="px-3 py-3 text-right">Rows</th>
                  <th className="px-3 py-3">Excluded Columns</th>
                  <th className="px-3 py-3 text-right">Winner Snapshot</th>
                  <th className="px-3 py-3">Created</th>
                  <th className="px-3 py-3 text-right">Actions</th>
                </tr>
              </thead>
              <tbody>
                {exportsList.map((exp, idx) => (
                  <tr
                    key={exp.id}
                    className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                  >
                    <td className="px-3 py-2.5">
                      <p className="font-mono font-semibold text-foreground">
                        {exp.filename}
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        {exp.auction_title} · {formatBytes(exp.byte_size)}
                      </p>
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5">
                      {exportTypeLabel(exp.export_type)}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5">
                      <Badge variant="outline">
                        .{exp.format.toUpperCase()}
                      </Badge>
                    </td>
                    <td className="px-3 py-2.5 text-right font-mono tabular-nums">
                      {exp.row_count.toLocaleString()}
                    </td>
                    <td className="px-3 py-2.5">
                      {exp.excluded_columns.length === 0 ? (
                        <span className="text-muted-foreground">None</span>
                      ) : (
                        <div className="flex flex-wrap gap-1">
                          {exp.excluded_columns.slice(0, 3).map((c) => (
                            <span
                              key={c}
                              className="bg-secondary px-1.5 py-0.5 text-[10px]"
                            >
                              -{c}
                            </span>
                          ))}
                          {exp.excluded_columns.length > 3 ? (
                            <span className="text-[10px] text-muted-foreground">
                              +{exp.excluded_columns.length - 3}
                            </span>
                          ) : null}
                        </div>
                      )}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-right">
                      {exp.snapshot_count > 0 ? (
                        <Badge variant="success">
                          <CheckCircle2 className="h-3 w-3" />
                          <span>{exp.snapshot_count.toLocaleString()}</span>
                        </Badge>
                      ) : (
                        <span className="text-muted-foreground">—</span>
                      )}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-[11px] text-muted-foreground">
                      {formatAuctionDateTime(exp.created_at)}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-right">
                      <div className="flex items-center justify-end gap-1.5">
                        {exp.snapshot_count > 0 ? (
                          <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            leftIcon={<Database className="h-3.5 w-3.5" />}
                            onClick={() => {
                              setSnapshotExport(exp);
                              setSnapshotPage(1);
                              setSnapshotSearch("");
                            }}
                          >
                            Snapshot
                          </Button>
                        ) : null}
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          leftIcon={<Download className="h-3.5 w-3.5" />}
                          onClick={() =>
                            exportsApi.download(exp.id, exp.filename)
                          }
                        >
                          Download
                        </Button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </DataTableShell>
        </div>
      ) : null}

      {/* TAB 3: DEFAULT DOWNLOAD SETTINGS */}
      {activeTab === "defaults" ? (
        <form
          onSubmit={handleSaveDefaultSettings}
          className="space-y-5 bg-muted p-5 sm:p-6"
        >
          <div className="flex items-center gap-2">
            <Settings2 className="h-4 w-4 text-primary" />
            <div>
              <h2 className="text-base font-semibold text-foreground">
                Default Download &amp; Export Preferences
              </h2>
              <p className="text-xs text-muted-foreground">
                Automatically pre-fills your Export Builder every time you
                download Verizon or internal bid sheets.
              </p>
            </div>
          </div>

          {settingsError ? <ApiErrorBanner error={settingsError} /> : null}

          <div className="grid gap-4 sm:grid-cols-2">
            <FormField id="def-format" label="Default Export Format" required>
              <Select
                id="def-format"
                value={settingsForm.default_format}
                options={[
                  { value: "xlsx", label: "Excel Workbook (.xlsx)" },
                  { value: "csv", label: "CSV Spreadsheet (.csv)" },
                ]}
                onValueChange={(next) =>
                  setSettingsForm((prev) => ({
                    ...prev,
                    default_format: next as ExportFileFormat,
                  }))
                }
              />
            </FormField>

            <FormField
              id="def-pattern"
              label="Default Filename Pattern"
              required
              hint="Tokens: {original_name}, {auction_code}, {date}, {username}"
            >
              <Input
                id="def-pattern"
                value={settingsForm.default_filename_pattern}
                sanitizer="text"
                maxLength={120}
                onValueChange={(val) =>
                  setSettingsForm((prev) => ({
                    ...prev,
                    default_filename_pattern: val,
                  }))
                }
              />
            </FormField>
          </div>

          <FormField
            id="def-excluded"
            label="Default Excluded Columns (Comma-Separated)"
            optional
            hint="Example for clean Verizon uploads: Username, Bid Count, Runner-Up Price, Extended Total, Tie Flag, Source File"
          >
            <Input
              id="def-excluded"
              value={defaultExcludedInput}
              sanitizer="text"
              maxLength={400}
              placeholder="Username, Bid Count, Runner-Up Price, Tie Flag"
              onValueChange={setDefaultExcludedInput}
            />
          </FormField>

          <div className="space-y-3 bg-card p-4">
            <Checkbox
              checked={settingsForm.include_unbid_rows}
              onCheckedChange={(v) =>
                setSettingsForm((prev) => ({ ...prev, include_unbid_rows: v }))
              }
              label="Keep unbid Verizon rows blank by default"
            />
            <Checkbox
              checked={settingsForm.preserve_worksheet_name}
              onCheckedChange={(v) =>
                setSettingsForm((prev) => ({
                  ...prev,
                  preserve_worksheet_name: v,
                }))
              }
              label="Preserve original Verizon worksheet names (e.g. 122126-4I)"
            />
            <Checkbox
              checked={settingsForm.multi_sheet_default}
              onCheckedChange={(v) =>
                setSettingsForm((prev) => ({
                  ...prev,
                  multi_sheet_default: v,
                }))
              }
              label="Use multi-sheet Excel tabs when exporting all files in an auction"
            />
          </div>

          <div className="flex justify-end">
            <Button
              type="submit"
              isLoading={isSavingSettings}
              leftIcon={<Save className="h-4 w-4" />}
            >
              Save Default Download Settings
            </Button>
          </div>
        </form>
      ) : null}

      {/* Immutable Highest-Bid Winner Snapshot Sheet */}
      <Sheet
        open={Boolean(snapshotExport)}
        onOpenChange={(open) => {
          if (!open) setSnapshotExport(null);
        }}
        title={
          snapshotExport
            ? `Winner Snapshot · ${snapshotExport.filename}`
            : "Winner Snapshot"
        }
        description="Permanent highest-bid record per Listing Id (always retains winning Username for Verizon Won-Bids reconciliation)."
      >
        {snapshotExport ? (
          <div className="space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  type="button"
                  size="sm"
                  leftIcon={<Download className="h-3.5 w-3.5" />}
                  onClick={() =>
                    exportsApi.downloadSnapshots(
                      snapshotExport.id,
                      snapshotExport.original_filename_stem ?? "snapshot",
                      "xlsx",
                      snapshotWinnersOnly,
                    )
                  }
                >
                  Download Snapshot (.xlsx)
                </Button>
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  leftIcon={<Download className="h-3.5 w-3.5" />}
                  onClick={() =>
                    exportsApi.downloadSnapshots(
                      snapshotExport.id,
                      snapshotExport.original_filename_stem ?? "snapshot",
                      "csv",
                      snapshotWinnersOnly,
                    )
                  }
                >
                  CSV
                </Button>
              </div>
              <Checkbox
                checked={snapshotWinnersOnly}
                onCheckedChange={(v) => {
                  setSnapshotWinnersOnly(v);
                  setSnapshotPage(1);
                }}
                label="Bids only"
              />
            </div>

            <Input
              value={snapshotSearch}
              sanitizer="search"
              clearable
              leftAddon={<Search className="h-3.5 w-3.5" />}
              placeholder="Search Listing Id, winning username, file…"
              onValueChange={(val) => {
                setSnapshotSearch(val);
                setSnapshotPage(1);
              }}
            />

            <SmoothReveal
              isLoading={isLoadingSnapshots}
              skeleton={
                <div className="space-y-2">
                  <Skeleton className="h-10 w-full" />
                  <Skeleton className="h-10 w-full" />
                  <Skeleton className="h-10 w-full" />
                </div>
              }
            >
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead>
                    <tr className="bg-secondary text-[11px] uppercase tracking-wider text-muted-foreground">
                      <th className="px-2.5 py-2.5">Listing Id</th>
                      <th className="px-2.5 py-2.5">Winner</th>
                      <th className="px-2.5 py-2.5 text-right">Cust. Bid</th>
                      <th className="px-2.5 py-2.5 text-right">Deduct</th>
                      <th className="px-2.5 py-2.5 text-right">Verizon</th>
                      <th className="px-2.5 py-2.5 text-right">Qty</th>
                    </tr>
                  </thead>
                  <tbody>
                    {snapshots.map((snap, idx) => (
                      <tr
                        key={snap.id}
                        className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                      >
                        <td className="whitespace-nowrap px-2.5 py-2 font-mono font-semibold">
                          {snap.source_item_id}
                        </td>
                        <td className="whitespace-nowrap px-2.5 py-2 font-mono font-semibold text-primary">
                          {snap.winning_username ? (
                            `@${snap.winning_username}`
                          ) : (
                            <span className="text-muted-foreground">—</span>
                          )}
                        </td>
                        <td className="whitespace-nowrap px-2.5 py-2 text-right font-mono tabular-nums">
                          {formatUsd(snap.winning_unit_price)}
                        </td>
                        <td className="whitespace-nowrap px-2.5 py-2 text-right font-mono tabular-nums text-success">
                          {Number.parseFloat(snap.deduction_amount) > 0
                            ? `-${formatUsd(snap.deduction_amount)}`
                            : "—"}
                        </td>
                        <td className="whitespace-nowrap px-2.5 py-2 text-right font-mono font-semibold tabular-nums text-foreground">
                          {formatUsd(
                            snap.adjusted_unit_price ?? snap.winning_unit_price,
                          )}
                        </td>
                        <td className="px-2.5 py-2 text-right font-mono tabular-nums">
                          {snap.quantity}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>

              {snapshotPagination && snapshotPagination.total_pages > 1 ? (
                <div className="mt-3 flex items-center justify-between text-xs">
                  <span className="tabular-nums text-muted-foreground">
                    Page {snapshotPagination.page} /{" "}
                    {snapshotPagination.total_pages}
                  </span>
                  <div className="flex gap-1.5">
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      disabled={snapshotPage <= 1}
                      onClick={() => setSnapshotPage((p) => Math.max(1, p - 1))}
                    >
                      Prev
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      disabled={snapshotPage >= snapshotPagination.total_pages}
                      onClick={() => setSnapshotPage((p) => p + 1)}
                    >
                      Next
                    </Button>
                  </div>
                </div>
              ) : null}
            </SmoothReveal>
          </div>
        ) : null}
      </Sheet>
    </div>
  );
}

export default function AdminExportsPage() {
  return (
    <React.Suspense fallback={<PageSkeleton />}>
      <AdminExportsStudio />
    </React.Suspense>
  );
}
