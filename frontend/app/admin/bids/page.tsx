"use client";

import * as React from "react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  Eye,
  EyeOff,
  FileSpreadsheet,
  MinusCircle,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  Users,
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
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { Select } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { auctionsApi } from "@/lib/auctions";
import {
  biddingApi,
  type AdminAggregatedFilter,
} from "@/lib/bidding";
import type { PaginationMeta } from "@/types/api";
import type {
  AdminAggregatedBid,
  AdminAuctionBidOverview,
  AdminCustomerSheetPreviewRow,
  AuctionRecord,
  CompetingBid,
  CustomerSubmittedFile,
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

function sanitizeDeductionInput(raw: string): string {
  const stripped = raw.replace(/[^0-9.]/g, "");
  const dotIdx = stripped.indexOf(".");
  if (dotIdx === -1) return stripped.slice(0, 10);
  const whole = stripped.slice(0, dotIdx).slice(0, 10);
  const frac = stripped.slice(dotIdx + 1).replace(/\./g, "").slice(0, 2);
  return `${whole}.${frac}`;
}

type AdminBidsTab = "aggregated" | "customer_files";
type DeductionMode = "global" | "per_file";

function AdminBidsConsole() {
  const searchParams = useSearchParams();
  const { toast } = useToast();
  const initialAuctionId = searchParams.get("auction_id") ?? "";

  const [auctions, setAuctions] = React.useState<AuctionRecord[]>([]);
  const [selectedAuctionId, setSelectedAuctionId] =
    React.useState(initialAuctionId);
  const [isLoadingAuctions, setIsLoadingAuctions] = React.useState(true);

  const [overview, setOverview] =
    React.useState<AdminAuctionBidOverview | null>(null);
  const [overviewError, setOverviewError] = React.useState<unknown>(null);
  const [reloadTick, setReloadTick] = React.useState(0);
  const [overviewResolvedKey, setOverviewResolvedKey] = React.useState("");

  const [activeTab, setActiveTab] = React.useState<AdminBidsTab>("aggregated");

  // Aggregated highest-bids filters
  const [selectedImportId, setSelectedImportId] = React.useState<string>("");
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [aggFilter, setAggFilter] =
    React.useState<AdminAggregatedFilter>("all");
  const [page, setPage] = React.useState(1);

  const [aggRows, setAggRows] = React.useState<AdminAggregatedBid[]>([]);
  const [aggPagination, setAggPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [aggError, setAggError] = React.useState<unknown>(null);
  const [aggResolvedKey, setAggResolvedKey] = React.useState("");

  const overviewRequestKey = selectedAuctionId
    ? `${selectedAuctionId}:${reloadTick}`
    : "";
  const isLoadingOverview =
    Boolean(overviewRequestKey) && overviewResolvedKey !== overviewRequestKey;

  const aggRequestKey = selectedAuctionId
    ? `${selectedAuctionId}:${selectedImportId}:${debouncedSearch}:${aggFilter}:${page}:${reloadTick}`
    : "";
  const isLoadingAgg =
    Boolean(aggRequestKey) && aggResolvedKey !== aggRequestKey;

  // Competing bids & tie-breaker drawer
  const [inspectItem, setInspectItem] =
    React.useState<AdminAggregatedBid | null>(null);
  const [competingBids, setCompetingBids] = React.useState<
    CompetingBid[] | null
  >(null);
  const [overrideReason, setOverrideReason] = React.useState("");
  const [isOverriding, setIsOverriding] = React.useState(false);

  // Individual customer files filter + preview drawer
  const [customerFileSearch, setCustomerFileSearch] = React.useState("");
  const [customerFileSheetFilter, setCustomerFileSheetFilter] =
    React.useState("");
  const [previewFile, setPreviewFile] =
    React.useState<CustomerSubmittedFile | null>(null);
  const [previewRows, setPreviewRows] = React.useState<
    AdminCustomerSheetPreviewRow[] | null
  >(null);

  // Invisible unit price deduction controls (Global across all aggregation OR different per file)
  const [deductionMode, setDeductionMode] =
    React.useState<DeductionMode>("global");
  const [globalDeductionInput, setGlobalDeductionInput] = React.useState("");
  const [fileDeductionInputs, setFileDeductionInputs] = React.useState<
    Record<string, string>
  >({});
  const [isSavingDeductions, setIsSavingDeductions] = React.useState(false);
  const [deductionError, setDeductionError] = React.useState<unknown>(null);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  // Load auctions
  React.useEffect(() => {
    const controller = new AbortController();
    auctionsApi
      .list(
        { per_page: 100, sort_by: "created_at", sort_dir: "desc" },
        controller.signal,
      )
      .then((res) => {
        setAuctions(res.data);
        setSelectedAuctionId((prev) => {
          if (prev && res.data.some((a) => a.id === prev)) return prev;
          const live = res.data.find((a) => a.status === "published");
          return live?.id ?? res.data[0]?.id ?? "";
        });
      })
      .catch(() => {})
      .finally(() => {
        if (!controller.signal.aborted) setIsLoadingAuctions(false);
      });
    return () => controller.abort();
  }, []);

  // Load auction bid overview (sheets + customer files + KPIs)
  React.useEffect(() => {
    if (!selectedAuctionId || !overviewRequestKey) return;
    const controller = new AbortController();
    const requestKey = overviewRequestKey;
    biddingApi
      .getAdminBidOverview(selectedAuctionId, controller.signal)
      .then((res) => {
        setOverviewError(null);
        setOverview(res.data);
        setGlobalDeductionInput(res.data.global_deduction ?? "");
        const perFileMap: Record<string, string> = {};
        for (const sheet of res.data.sheets) {
          perFileMap[sheet.import_id] = sheet.configured_deduction ?? "";
        }
        setFileDeductionInputs(perFileMap);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setOverview(null);
        setOverviewError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setOverviewResolvedKey(requestKey);
      });
    return () => controller.abort();
  }, [selectedAuctionId, overviewRequestKey]);

  // Load aggregated highest bids
  React.useEffect(() => {
    if (!selectedAuctionId || !aggRequestKey) return;
    const controller = new AbortController();
    const requestKey = aggRequestKey;
    biddingApi
      .listAdminAggregatedBids(
        selectedAuctionId,
        {
          import_id: selectedImportId || undefined,
          search: debouncedSearch || undefined,
          filter: aggFilter,
          page,
          per_page: 100,
        },
        controller.signal,
      )
      .then((res) => {
        setAggError(null);
        setAggRows(res.data);
        setAggPagination(res.pagination);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setAggRows([]);
        setAggError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setAggResolvedKey(requestKey);
      });
    return () => controller.abort();
  }, [
    selectedAuctionId,
    selectedImportId,
    debouncedSearch,
    aggFilter,
    page,
    aggRequestKey,
  ]);

  // Load competing bids for inspected row
  React.useEffect(() => {
    if (!inspectItem) return;
    const controller = new AbortController();
    biddingApi
      .listCompetingBids(inspectItem.auction_item_id, controller.signal)
      .then((res) => setCompetingBids(res.data))
      .catch(() => {
        if (!controller.signal.aborted) setCompetingBids([]);
      });
    return () => controller.abort();
  }, [inspectItem, reloadTick]);

  // Load customer sheet preview
  React.useEffect(() => {
    if (!previewFile) return;
    const controller = new AbortController();
    biddingApi
      .previewAdminCustomerSheet(
        previewFile.auction_id,
        previewFile.import_id,
        previewFile.customer_id,
        false,
        controller.signal,
      )
      .then((res) => setPreviewRows(res.data))
      .catch(() => {
        if (!controller.signal.aborted) setPreviewRows([]);
      });
    return () => controller.abort();
  }, [previewFile]);

  async function handleSelectTieWinner(bid: CompetingBid) {
    if (!inspectItem) return;
    setIsOverriding(true);
    try {
      const res = await biddingApi.setTieOverride(inspectItem.auction_item_id, {
        selected_bid_item_id: bid.bid_item_id,
        reason: overrideReason.trim() || undefined,
      });
      setCompetingBids(res.data);
      setOverrideReason("");
      setReloadTick((t) => t + 1);
      toast({
        variant: "success",
        title: `Selected @${bid.username} as tie winner`,
        description: `Listing ${inspectItem.source_item_id} at ${formatUsd(bid.unit_offer_price)} updated across aggregation and exports.`,
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Tie override failed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsOverriding(false);
    }
  }

  async function handleSaveDeductions(event: React.FormEvent) {
    event.preventDefault();
    if (!selectedAuctionId || !overview) return;
    setDeductionError(null);
    setIsSavingDeductions(true);

    try {
      const globalVal = globalDeductionInput.trim() || null;
      const fileEntries = overview.sheets.map((sheet) => ({
        import_id: sheet.import_id,
        deduction_amount: (fileDeductionInputs[sheet.import_id] ?? "").trim() || null,
      }));

      await biddingApi.updateAuctionDeductions(selectedAuctionId, {
        global_deduction: globalVal,
        file_deductions: fileEntries,
      });

      setReloadTick((t) => t + 1);
      toast({
        variant: "success",
        title: "Invisible unit price deductions updated",
        description:
          "Aggregated Verizon offers updated immediately. Original customer bids remain untouched and deductions will be added back when Verizon awards return.",
      });
    } catch (err) {
      setDeductionError(err);
    } finally {
      setIsSavingDeductions(false);
    }
  }

  async function handleClearDeductions() {
    if (!selectedAuctionId) return;
    setDeductionError(null);
    setIsSavingDeductions(true);
    try {
      await biddingApi.clearAuctionDeductions(selectedAuctionId);
      setGlobalDeductionInput("");
      setFileDeductionInputs({});
      setReloadTick((t) => t + 1);
      toast({
        variant: "info",
        title: "All unit price deductions cleared",
        description:
          "Aggregated offers now match raw customer highest bids ($0.00 deduction).",
      });
    } catch (err) {
      setDeductionError(err);
    } finally {
      setIsSavingDeductions(false);
    }
  }

  const filteredCustomerFiles = React.useMemo(() => {
    const list = overview?.customer_files ?? [];
    return list.filter((f) => {
      if (customerFileSheetFilter && f.import_id !== customerFileSheetFilter) {
        return false;
      }
      if (customerFileSearch.trim()) {
        const q = customerFileSearch.trim().toLowerCase();
        return (
          f.username.toLowerCase().includes(q) ||
          f.customer_full_name.toLowerCase().includes(q) ||
          (f.customer_company_name ?? "").toLowerCase().includes(q) ||
          f.original_filename.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [overview, customerFileSheetFilter, customerFileSearch]);

  if (isLoadingAuctions) {
    return <PageSkeleton />;
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Bids & Highest-Bid Aggregation"
        description="Inspect the highest Unit Offer Price per Listing Id across all Verizon sheets, resolve tied highest offers, and review or download every individual customer's bid file."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            {selectedAuctionId ? (
              <Link
                href={`/admin/exports?auction_id=${selectedAuctionId}${selectedImportId ? `&import_id=${selectedImportId}` : ""}`}
              >
                <Button size="sm" leftIcon={<Download className="h-4 w-4" />}>
                  Export Studio
                </Button>
              </Link>
            ) : null}
            <Button
              type="button"
              variant="ghost"
              size="sm"
              leftIcon={<RefreshCw className="h-4 w-4" />}
              onClick={() => setReloadTick((t) => t + 1)}
            >
              Refresh
            </Button>
          </div>
        }
      />

      {/* Auction Selector + Overview KPIs */}
      <div className="space-y-4 bg-muted p-4 sm:p-5">
        <div className="max-w-lg">
          <FormField id="admin-bids-auction" label="Selected Auction">
            <Select
              id="admin-bids-auction"
              value={selectedAuctionId}
              placeholder="Choose an auction…"
              options={auctions.map((a) => ({
                value: a.id,
                label: a.title,
                description: `${a.status.toUpperCase()}${a.reference_code ? ` · ${a.reference_code}` : ""}`,
              }))}
              onValueChange={(next) => {
                if (next === selectedAuctionId) return;
                setOverview(null);
                setAggRows([]);
                setAggPagination(undefined);
                setSelectedAuctionId(next);
                setSelectedImportId("");
                setCustomerFileSheetFilter("");
                setPage(1);
              }}
            />
          </FormField>
        </div>

        {overviewError ? <ApiErrorBanner error={overviewError} /> : null}

        <SmoothReveal
          isLoading={isLoadingOverview}
          skeleton={
            <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-5">
              <Skeleton className="h-20 w-full" />
              <Skeleton className="h-20 w-full" />
              <Skeleton className="h-20 w-full" />
              <Skeleton className="h-20 w-full" />
              <Skeleton className="h-20 w-full" />
            </div>
          }
        >
          {overview ? (
            <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-5">
              <div className="bg-card p-3.5">
                <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                  Customer Highest Total
                </p>
                <p className="mt-1 font-mono text-xl font-bold tabular-nums text-foreground">
                  {formatUsd(overview.highest_bid_total_value)}
                </p>
                <p className="text-[11px] text-muted-foreground">
                  {overview.listings_with_bids.toLocaleString()} /{" "}
                  {overview.total_listings.toLocaleString()} lots bid (
                  {overview.total_sheets} files)
                </p>
              </div>
              <div className="bg-card p-3.5">
                <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                  Verizon Adjusted Total
                </p>
                <p className="mt-1 font-mono text-xl font-bold tabular-nums text-primary">
                  {formatUsd(overview.adjusted_bid_total_value)}
                </p>
                <p className="text-[11px] text-muted-foreground">
                  {overview.has_any_deductions
                    ? "Net offer sent to Verizon"
                    : "No deduction active"}
                </p>
              </div>
              <div className="bg-card p-3.5">
                <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                  Invisible Spread / Margin
                </p>
                <p className="mt-1 font-mono text-xl font-bold tabular-nums text-success">
                  {formatUsd(overview.total_margin_value)}
                </p>
                <p className="text-[11px] text-muted-foreground">
                  {overview.deduction_skipped_count > 0
                    ? `${overview.deduction_skipped_count} low-price lot(s) skipped`
                    : "Added back on award return"}
                </p>
              </div>
              <div className="bg-card p-3.5">
                <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                  Bidding Customers
                </p>
                <p className="mt-1 text-xl font-bold tabular-nums text-foreground">
                  {overview.participating_customers}
                </p>
                <p className="text-[11px] text-muted-foreground">
                  {overview.customer_files.length} submitted file(s)
                </p>
              </div>
              <div className="bg-card p-3.5">
                <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                  Highest-Bid Ties
                </p>
                <p
                  className={`mt-1 text-xl font-bold tabular-nums ${
                    overview.tied_listings > 0
                      ? "text-warning"
                      : "text-foreground"
                  }`}
                >
                  {overview.tied_listings}
                </p>
                <p className="text-[11px] text-muted-foreground">
                  Earliest timestamp wins by default
                </p>
              </div>
            </div>
          ) : null}
        </SmoothReveal>
      </div>

      {/* Main View Tabs */}
      <Tabs
        value={activeTab}
        onValueChange={(v) => setActiveTab(v as AdminBidsTab)}
        options={[
          {
            value: "aggregated",
            label: "Aggregated Highest Bids",
            count: overview?.listings_with_bids,
          },
          {
            value: "customer_files",
            label: "Individual Customer Bid Files",
            count: overview?.customer_files.length,
          },
        ]}
      />

      {/* TAB 1: AGGREGATED HIGHEST BIDS */}
      {activeTab === "aggregated" ? (
        <div className="space-y-4">
          {/* Invisible Unit Price Deduction Control Panel */}
          {overview && overview.sheets.length > 0 ? (
            <form
              onSubmit={handleSaveDeductions}
              className="space-y-4 bg-muted p-4 sm:p-5"
            >
              <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <div className="space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <MinusCircle className="h-4 w-4 text-primary" />
                    <h3 className="text-sm font-semibold text-foreground">
                      Unit Price Deductions (Invisible Internal Field)
                    </h3>
                    <Badge variant="secondary">
                      <EyeOff className="h-3 w-3" />
                      <span>Hidden from Verizon &amp; Customers</span>
                    </Badge>
                  </div>
                  <p className="text-xs text-muted-foreground">
                    Deduct a fixed dollar amount per unit from aggregated
                    highest bids — either across all files or differently per
                    Verizon file. Stored invisibly and added back automatically
                    when Verizon&apos;s award winners file returns. Lots where
                    Customer Bid &le; Deduction are skipped automatically.
                  </p>
                </div>

                <div className="flex shrink-0 items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setDeductionMode("global")}
                    className={`px-3 py-2 text-xs font-semibold transition-colors ${
                      deductionMode === "global"
                        ? "bg-primary text-primary-foreground"
                        : "bg-card text-foreground hover:bg-secondary"
                    }`}
                  >
                    All Aggregation
                  </button>
                  <button
                    type="button"
                    onClick={() => setDeductionMode("per_file")}
                    className={`px-3 py-2 text-xs font-semibold transition-colors ${
                      deductionMode === "per_file"
                        ? "bg-primary text-primary-foreground"
                        : "bg-card text-foreground hover:bg-secondary"
                    }`}
                  >
                    Different Per File ({overview.sheets.length})
                  </button>
                </div>
              </div>

              {deductionError ? (
                <ApiErrorBanner error={deductionError} />
              ) : null}

              {deductionMode === "global" ? (
                <div className="flex flex-col gap-3 bg-card p-4 sm:flex-row sm:items-end">
                  <div className="w-full sm:w-72">
                    <FormField
                      id="global-unit-deduction"
                      label="Global Deduction ($ per unit across all files)"
                      hint="Files with a per-file override keep their own amount; all others inherit this."
                    >
                      <div className="flex items-center bg-input px-3">
                        <span className="select-none font-mono text-xs text-muted-foreground">
                          -$
                        </span>
                        <input
                          id="global-unit-deduction"
                          type="text"
                          inputMode="decimal"
                          value={globalDeductionInput}
                          placeholder="0.00"
                          onChange={(e) =>
                            setGlobalDeductionInput(
                              sanitizeDeductionInput(e.target.value),
                            )
                          }
                          className="h-10 w-full bg-input px-1.5 font-mono text-sm font-semibold tabular-nums text-foreground outline-none placeholder:text-muted-foreground"
                        />
                      </div>
                    </FormField>
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    <Button
                      type="submit"
                      size="sm"
                      isLoading={isSavingDeductions}
                      leftIcon={<Save className="h-3.5 w-3.5" />}
                    >
                      Apply Global Deduction
                    </Button>
                    {overview.has_any_deductions ? (
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        disabled={isSavingDeductions}
                        leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
                        onClick={handleClearDeductions}
                      >
                        Clear All ($0)
                      </Button>
                    ) : null}
                  </div>
                </div>
              ) : (
                <div className="space-y-3">
                  <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
                    {overview.sheets.map((sheet) => {
                      const val = fileDeductionInputs[sheet.import_id] ?? "";
                      return (
                        <div
                          key={sheet.import_id}
                          className="space-y-2 bg-card p-3.5"
                        >
                          <div className="flex items-center justify-between gap-2">
                            <span className="truncate font-mono text-xs font-bold text-foreground">
                              {sheet.original_stem}
                            </span>
                            <Badge
                              variant={
                                sheet.deduction_scope === "per_file"
                                  ? "default"
                                  : sheet.deduction_scope === "global"
                                    ? "secondary"
                                    : "outline"
                              }
                            >
                              {sheet.deduction_scope === "per_file"
                                ? "File"
                                : sheet.deduction_scope === "global"
                                  ? "Global"
                                  : "None"}
                            </Badge>
                          </div>
                          <div className="flex items-center bg-input px-2.5">
                            <span className="select-none font-mono text-xs text-muted-foreground">
                              -$
                            </span>
                            <input
                              type="text"
                              inputMode="decimal"
                              value={val}
                              aria-label={`Deduction per unit for ${sheet.original_stem}`}
                              placeholder={
                                overview.global_deduction
                                  ? `Inherits $${overview.global_deduction}`
                                  : "0.00"
                              }
                              onChange={(e) =>
                                setFileDeductionInputs((prev) => ({
                                  ...prev,
                                  [sheet.import_id]: sanitizeDeductionInput(
                                    e.target.value,
                                  ),
                                }))
                              }
                              className="h-9 w-full bg-input px-1.5 font-mono text-xs font-semibold tabular-nums text-foreground outline-none placeholder:text-muted-foreground"
                            />
                          </div>
                          <p className="text-[10px] tabular-nums text-muted-foreground">
                            Effective: -{formatUsd(sheet.effective_deduction)} ·
                            Spread: {formatUsd(sheet.margin_total_value)}
                          </p>
                        </div>
                      );
                    })}
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <p className="text-[11px] text-muted-foreground">
                      Leave a file blank to inherit Global (
                      {overview.global_deduction
                        ? `-$${overview.global_deduction}`
                        : "$0.00"}
                      ), or enter <code className="font-mono">0</code> to
                      explicitly exempt a file.
                    </p>
                    <div className="flex flex-wrap items-center gap-2">
                      {overview.has_any_deductions ? (
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          disabled={isSavingDeductions}
                          leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
                          onClick={handleClearDeductions}
                        >
                          Clear All ($0)
                        </Button>
                      ) : null}
                      <Button
                        type="submit"
                        size="sm"
                        isLoading={isSavingDeductions}
                        leftIcon={<Save className="h-3.5 w-3.5" />}
                      >
                        Save Per-File Deductions
                      </Button>
                    </div>
                  </div>
                </div>
              )}

              {overview.deduction_skipped_count > 0 ? (
                <Alert variant="warning">
                  <AlertTitle className="flex items-center gap-1.5">
                    <AlertTriangle className="h-4 w-4" />
                    <span>
                      {overview.deduction_skipped_count} Low-Price Listing(s)
                      Skipped
                    </span>
                  </AlertTitle>
                  <AlertDescription>
                    Listings whose highest customer bid is less than or equal to
                    the configured deduction keep their original customer price
                    so Verizon never receives $0.00 or negative unit offers.
                  </AlertDescription>
                </Alert>
              ) : null}
            </form>
          ) : null}

          {/* File Switcher */}
          {overview && overview.sheets.length > 0 ? (
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => {
                  setSelectedImportId("");
                  setPage(1);
                }}
                className={`px-3.5 py-2 text-xs font-semibold transition-colors ${
                  selectedImportId === ""
                    ? "bg-primary text-primary-foreground"
                    : "bg-muted text-foreground hover:bg-secondary"
                }`}
              >
                All Files Combined ({overview.total_listings.toLocaleString()})
              </button>
              {overview.sheets.map((sheet) => {
                const active = selectedImportId === sheet.import_id;
                return (
                  <button
                    key={sheet.import_id}
                    type="button"
                    onClick={() => {
                      setSelectedImportId(sheet.import_id);
                      setPage(1);
                    }}
                    className={`flex items-center gap-2 px-3.5 py-2 text-xs font-semibold transition-colors ${
                      active
                        ? "bg-primary text-primary-foreground"
                        : "bg-muted text-foreground hover:bg-secondary"
                    }`}
                  >
                    <span className="font-mono">{sheet.original_stem}</span>
                    <span
                      className={`px-1.5 py-0.5 text-[10px] tabular-nums ${
                        active
                          ? "bg-background text-foreground"
                          : "bg-card text-muted-foreground"
                      }`}
                    >
                      {sheet.listings_with_bids}/{sheet.total_listings}
                    </span>
                    {Number.parseFloat(sheet.effective_deduction) > 0 ? (
                      <span
                        className={`px-1.5 py-0.5 font-mono text-[10px] tabular-nums ${
                          active
                            ? "bg-background text-primary"
                            : "bg-primary-soft text-primary"
                        }`}
                      >
                        -${sheet.effective_deduction}
                      </span>
                    ) : null}
                    {sheet.tied_listings > 0 ? (
                      <span className="bg-warning px-1.5 py-0.5 text-[10px] tabular-nums text-warning-foreground">
                        {sheet.tied_listings} tie
                      </span>
                    ) : null}
                  </button>
                );
              })}
            </div>
          ) : null}

          {/* Filters Bar */}
          <div className="flex flex-col gap-3 bg-muted p-4 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex flex-wrap items-center gap-2">
              <div className="w-full sm:w-72">
                <Input
                  value={searchInput}
                  sanitizer="search"
                  clearable
                  leftAddon={<Search className="h-3.5 w-3.5" />}
                  placeholder="Search Listing Id, Description, Winning Username…"
                  onValueChange={setSearchInput}
                />
              </div>
              <div className="w-full sm:w-44">
                <Select
                  value={aggFilter}
                  options={[
                    { value: "all", label: "All listings" },
                    { value: "with_bids", label: "With bids only" },
                    { value: "unbid", label: "Unbid only" },
                    { value: "ties_only", label: "Tied highest bids" },
                  ]}
                  onValueChange={(next) => {
                    setAggFilter(next as AdminAggregatedFilter);
                    setPage(1);
                  }}
                />
              </div>
            </div>

            {selectedAuctionId ? (
              <Link
                href={`/admin/exports?auction_id=${selectedAuctionId}${selectedImportId ? `&import_id=${selectedImportId}` : ""}`}
              >
                <Button
                  type="button"
                  size="sm"
                  leftIcon={<Download className="h-3.5 w-3.5" />}
                >
                  Configure &amp; Export Highest Bids
                </Button>
              </Link>
            ) : null}
          </div>

          {aggError ? <ApiErrorBanner error={aggError} /> : null}

          <DataTableShell
            isLoading={isLoadingAgg}
            isEmpty={aggRows.length === 0}
            pagination={aggPagination}
            onPageChange={setPage}
            emptyTitle="No aggregated listings match this filter"
            emptyDescription="Publish Verizon bid sheets and wait for customer offers, or clear your current filters."
          >
            <table className="w-full min-w-[1140px] text-left text-xs">
              <thead>
                <tr className="bg-secondary text-[11px] uppercase tracking-wider text-muted-foreground">
                  <th className="px-3 py-3">File</th>
                  <th className="px-3 py-3">Listing Id</th>
                  <th className="px-3 py-3">OEM</th>
                  <th className="px-3 py-3">SKU</th>
                  <th className="px-3 py-3">Description</th>
                  <th className="px-3 py-3">Disp.</th>
                  <th className="px-3 py-3 text-right">Qty</th>
                  <th className="px-3 py-3 text-right">Customer Bid</th>
                  <th className="px-3 py-3 text-right">Invisible Deduction</th>
                  <th className="bg-primary-soft px-3 py-3 text-right text-primary">
                    Verizon Unit Offer
                  </th>
                  <th className="px-3 py-3">Winning Username</th>
                  <th className="px-3 py-3 text-right">Verizon Total</th>
                  <th className="px-3 py-3 text-right">Bids</th>
                  <th className="px-3 py-3 text-right">Runner-Up</th>
                </tr>
              </thead>
              <tbody>
                {aggRows.map((row, idx) => (
                  <tr
                    key={row.auction_item_id}
                    onClick={() => {
                      if (row.bid_count > 0) {
                        setCompetingBids(null);
                        setInspectItem(row);
                      }
                    }}
                    className={`${idx % 2 === 0 ? "bg-card" : "bg-muted"} ${
                      row.bid_count > 0
                        ? "cursor-pointer hover:bg-accent"
                        : ""
                    }`}
                  >
                    <td className="whitespace-nowrap px-3 py-2.5 font-mono text-[11px] text-muted-foreground">
                      {row.original_stem}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 font-mono font-semibold text-foreground">
                      {row.source_item_id}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5">
                      {row.cells["OEM"] ?? row.category ?? "—"}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 font-mono text-[11px]">
                      {row.cells["SKU"] ?? "—"}
                    </td>
                    <td
                      className="max-w-[200px] truncate px-3 py-2.5"
                      title={row.description ?? ""}
                    >
                      {row.cells["Description"] ?? row.description ?? "—"}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5">
                      {row.cells["Disposition"] ?? row.grade ?? "—"}
                    </td>
                    <td className="px-3 py-2.5 text-right font-mono tabular-nums">
                      {row.quantity}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono tabular-nums text-foreground">
                      {formatUsd(row.winning_unit_price)}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono tabular-nums">
                      {row.deduction_skipped ? (
                        <Badge variant="warning">Skipped</Badge>
                      ) : Number.parseFloat(row.deduction_amount) > 0 ? (
                        <div className="inline-flex items-center gap-1">
                          <span className="text-success">
                            -{formatUsd(row.deduction_amount)}
                          </span>
                          <span className="bg-secondary px-1 py-0.5 text-[9px] uppercase text-muted-foreground">
                            {row.deduction_scope === "per_file" ? "File" : "All"}
                          </span>
                        </div>
                      ) : (
                        <span className="text-muted-foreground">—</span>
                      )}
                    </td>
                    <td className="whitespace-nowrap bg-primary-soft px-3 py-2.5 text-right font-mono font-bold tabular-nums text-primary">
                      {formatUsd(row.adjusted_unit_price)}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5">
                      <div className="flex items-center gap-1.5">
                        {row.winning_username ? (
                          <span className="font-mono font-semibold text-foreground">
                            {row.winning_username}
                          </span>
                        ) : (
                          <span className="text-muted-foreground">—</span>
                        )}
                        {row.has_tie ? (
                          <Badge variant="warning">
                            TIE ({row.tied_bid_count})
                          </Badge>
                        ) : null}
                        {row.has_tie_override ? (
                          <Badge variant="info">Override</Badge>
                        ) : null}
                        {row.price_warning_triggered ? (
                          <span title={row.price_warning_summary ?? "Outside historical price range"}>
                            <Badge variant="warning">Price Outlier</Badge>
                          </span>
                        ) : null}
                      </div>
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono tabular-nums text-foreground">
                      {formatUsd(row.adjusted_extended_total)}
                    </td>
                    <td className="px-3 py-2.5 text-right font-mono tabular-nums">
                      {row.bid_count > 0 ? (
                        <Badge variant="secondary">{row.bid_count}</Badge>
                      ) : (
                        <span className="text-muted-foreground">0</span>
                      )}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono tabular-nums text-muted-foreground">
                      {formatUsd(row.runner_up_price)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </DataTableShell>
        </div>
      ) : null}

      {/* TAB 2: INDIVIDUAL CUSTOMER BID FILES */}
      {activeTab === "customer_files" ? (
        <div className="space-y-4">
          <div className="flex flex-col gap-3 bg-muted p-4 sm:flex-row sm:items-center">
            <div className="w-full sm:w-72">
              <Input
                value={customerFileSearch}
                sanitizer="search"
                clearable
                leftAddon={<Search className="h-3.5 w-3.5" />}
                placeholder="Search customer username, name, file…"
                onValueChange={setCustomerFileSearch}
              />
            </div>
            <div className="w-full sm:w-56">
              <Select
                value={customerFileSheetFilter}
                options={[
                  { value: "", label: "All Verizon files" },
                  ...(overview?.sheets ?? []).map((s) => ({
                    value: s.import_id,
                    label: s.original_stem,
                    description: s.original_filename,
                  })),
                ]}
                onValueChange={setCustomerFileSheetFilter}
              />
            </div>
          </div>

          {filteredCustomerFiles.length === 0 ? (
            <EmptyState
              icon={<Users className="h-5 w-5" />}
              title="No individual customer bid files submitted yet"
              description="As customers submit bids per file or in bulk, every customer's file (with their username attached) appears here for preview and download."
            />
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {filteredCustomerFiles.map((file) => (
                <div
                  key={`${file.import_id}-${file.customer_id}`}
                  className="flex flex-col justify-between gap-4 bg-muted p-4"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <p className="truncate font-mono text-sm font-bold text-foreground">
                        {file.customer_filename}
                      </p>
                      <p className="mt-0.5 truncate text-xs text-muted-foreground">
                        Customer:{" "}
                        <span className="font-mono font-semibold text-foreground">
                          @{file.username}
                        </span>{" "}
                        ({file.customer_full_name}
                        {file.customer_company_name
                          ? ` · ${file.customer_company_name}`
                          : ""}
                        )
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        Source Sheet: {file.original_filename}
                      </p>
                    </div>
                    <FileSpreadsheet className="h-4 w-4 shrink-0 text-primary" />
                  </div>

                  <div className="grid grid-cols-3 gap-2 bg-card p-3 text-xs">
                    <div>
                      <p className="text-[10px] uppercase text-muted-foreground">
                        Bids
                      </p>
                      <p className="mt-0.5 font-semibold tabular-nums">
                        {file.bid_count.toLocaleString()}
                      </p>
                    </div>
                    <div>
                      <p className="text-[10px] uppercase text-muted-foreground">
                        Units
                      </p>
                      <p className="mt-0.5 font-semibold tabular-nums">
                        {file.total_units.toLocaleString()}
                      </p>
                    </div>
                    <div>
                      <p className="text-[10px] uppercase text-muted-foreground">
                        Total Offer
                      </p>
                      <p className="mt-0.5 font-mono font-semibold tabular-nums text-primary">
                        {formatUsd(file.total_offer_value)}
                      </p>
                    </div>
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-[11px] text-muted-foreground">
                      Submitted {formatAuctionDateTime(file.last_submitted_at)}
                    </span>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        leftIcon={<Eye className="h-3.5 w-3.5" />}
                        onClick={() => {
                          setPreviewRows(null);
                          setPreviewFile(file);
                        }}
                      >
                        Preview
                      </Button>
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        leftIcon={<Download className="h-3.5 w-3.5" />}
                        onClick={() =>
                          biddingApi.downloadAdminCustomerSheet(
                            file.auction_id,
                            file.import_id,
                            file.customer_id,
                            file.customer_filename,
                            "xlsx",
                          )
                        }
                      >
                        Excel
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        leftIcon={<Download className="h-3.5 w-3.5" />}
                        onClick={() =>
                          biddingApi.downloadAdminCustomerSheet(
                            file.auction_id,
                            file.import_id,
                            file.customer_id,
                            file.customer_filename.replace(/\.xlsx$/i, ".csv"),
                            "csv",
                          )
                        }
                      >
                        CSV
                      </Button>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      ) : null}

      {/* Competing Bids & Tie-Breaker Drawer */}
      <Sheet
        open={Boolean(inspectItem)}
        onOpenChange={(open) => {
          if (!open) {
            setInspectItem(null);
            setOverrideReason("");
          }
        }}
        title={
          inspectItem
            ? `Competing Offers · Listing ${inspectItem.source_item_id}`
            : "Competing Offers"
        }
        description={
          inspectItem
            ? `${inspectItem.original_stem} · ${inspectItem.description ?? ""} · Qty ${inspectItem.quantity}`
            : undefined
        }
      >
        <div className="space-y-4">
          {inspectItem?.has_tie ? (
            <Alert variant="warning">
              <AlertTitle className="flex items-center gap-1.5">
                <AlertTriangle className="h-4 w-4" />
                <span>Tie Detected ({inspectItem.tied_bid_count} bidders)</span>
              </AlertTitle>
              <AlertDescription>
                By default, the earliest submission timestamp wins. You can
                override the tie winner below if needed.
              </AlertDescription>
            </Alert>
          ) : null}

          {inspectItem?.has_tie ? (
            <FormField id="tie-override-reason" label="Override Reason" optional>
              <Input
                id="tie-override-reason"
                value={overrideReason}
                sanitizer="text"
                maxLength={250}
                placeholder="Optional note for audit trail…"
                onValueChange={setOverrideReason}
              />
            </FormField>
          ) : null}

          <SmoothReveal
            isLoading={competingBids === null}
            skeleton={
              <div className="space-y-2">
                <Skeleton className="h-20 w-full" />
                <Skeleton className="h-20 w-full" />
              </div>
            }
          >
            <div className="space-y-2.5">
              {(competingBids ?? []).map((bid) => {
                const isTiedHighest =
                  inspectItem?.winning_unit_price === bid.unit_offer_price;
                return (
                  <div
                    key={bid.bid_item_id}
                    className={`space-y-2 p-3.5 text-xs ${
                      bid.is_current_winner ? "bg-primary-soft" : "bg-muted"
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div>
                        <p className="font-mono text-sm font-bold text-foreground">
                          @{bid.username}
                        </p>
                        <p className="text-[11px] text-muted-foreground">
                          {bid.full_name}
                          {bid.company_name ? ` · ${bid.company_name}` : ""}
                        </p>
                      </div>
                      <p className="font-mono text-base font-bold tabular-nums text-primary">
                        {formatUsd(bid.unit_offer_price)}
                      </p>
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex flex-wrap items-center gap-1.5">
                        {bid.is_current_winner ? (
                          <Badge variant="success">
                            <CheckCircle2 className="h-3 w-3" />
                            <span>Current Winner</span>
                          </Badge>
                        ) : null}
                        {bid.is_tie_override ? (
                          <Badge variant="info">Manual Override</Badge>
                        ) : null}
                        {bid.price_warning_triggered ? (
                          <span title={bid.price_warning_summary ?? "Outside historical price range"}>
                            <Badge variant="warning">Price Outlier</Badge>
                          </span>
                        ) : null}
                        <Badge variant="secondary">{bid.status}</Badge>
                        {bid.revision_count > 0 ? (
                          <span className="text-[11px] text-muted-foreground">
                            {bid.revision_count} rev
                          </span>
                        ) : null}
                      </div>
                      <span className="text-[11px] text-muted-foreground">
                        {formatAuctionDateTime(bid.submitted_at)}
                      </span>
                    </div>

                    {inspectItem?.has_tie &&
                    isTiedHighest &&
                    !bid.is_current_winner ? (
                      <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        isLoading={isOverriding}
                        onClick={() => handleSelectTieWinner(bid)}
                      >
                        Select @{bid.username} as Tie Winner
                      </Button>
                    ) : null}
                  </div>
                );
              })}
            </div>
          </SmoothReveal>
        </div>
      </Sheet>

      {/* Individual Customer Bid File Preview Drawer */}
      <Sheet
        open={Boolean(previewFile)}
        onOpenChange={(open) => {
          if (!open) setPreviewFile(null);
        }}
        title={previewFile ? previewFile.customer_filename : "Customer Bid Sheet"}
        description={
          previewFile
            ? `@${previewFile.username} (${previewFile.customer_full_name}) · ${previewFile.bid_count} submitted bids · Total ${formatUsd(previewFile.total_offer_value)}`
            : undefined
        }
      >
        <div className="space-y-4">
          {previewFile ? (
            <div className="flex flex-wrap gap-2">
              <Button
                type="button"
                size="sm"
                leftIcon={<Download className="h-3.5 w-3.5" />}
                onClick={() =>
                  biddingApi.downloadAdminCustomerSheet(
                    previewFile.auction_id,
                    previewFile.import_id,
                    previewFile.customer_id,
                    previewFile.customer_filename,
                    "xlsx",
                  )
                }
              >
                Download Excel (.xlsx)
              </Button>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                leftIcon={<Download className="h-3.5 w-3.5" />}
                onClick={() =>
                  biddingApi.downloadAdminCustomerSheet(
                    previewFile.auction_id,
                    previewFile.import_id,
                    previewFile.customer_id,
                    previewFile.customer_filename.replace(/\.xlsx$/i, ".csv"),
                    "csv",
                  )
                }
              >
                Download CSV (.csv)
              </Button>
            </div>
          ) : null}

          <SmoothReveal
            isLoading={previewRows === null}
            skeleton={
              <div className="space-y-2">
                <Skeleton className="h-12 w-full" />
                <Skeleton className="h-12 w-full" />
                <Skeleton className="h-12 w-full" />
              </div>
            }
          >
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="bg-secondary text-[11px] uppercase tracking-wider text-muted-foreground">
                    <th className="px-2.5 py-2.5">Listing Id</th>
                    <th className="px-2.5 py-2.5">Description</th>
                    <th className="px-2.5 py-2.5 text-right">Qty</th>
                    <th className="px-2.5 py-2.5 text-right">Unit Offer</th>
                    <th className="px-2.5 py-2.5">Username</th>
                  </tr>
                </thead>
                <tbody>
                  {(previewRows ?? []).map((row, idx) => (
                    <tr
                      key={row.auction_item_id}
                      className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                    >
                      <td className="whitespace-nowrap px-2.5 py-2 font-mono font-semibold">
                        {row.source_item_id}
                      </td>
                      <td className="max-w-[180px] truncate px-2.5 py-2">
                        {row.cells["Description"] ?? "—"}
                      </td>
                      <td className="px-2.5 py-2 text-right font-mono tabular-nums">
                        {row.quantity}
                      </td>
                      <td className="whitespace-nowrap px-2.5 py-2 text-right font-mono font-semibold tabular-nums text-primary">
                        {formatUsd(row.unit_offer_price)}
                      </td>
                      <td className="whitespace-nowrap px-2.5 py-2 font-mono text-muted-foreground">
                        {row.username ?? "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </SmoothReveal>
        </div>
      </Sheet>
    </div>
  );
}

export default function AdminBidsPage() {
  return (
    <React.Suspense fallback={<PageSkeleton />}>
      <AdminBidsConsole />
    </React.Suspense>
  );
}
