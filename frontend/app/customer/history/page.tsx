"use client";

import * as React from "react";
import { useSearchParams } from "next/navigation";
import {
  CheckCircle2,
  Clock,
  Download,
  FileSpreadsheet,
  History,
  RefreshCw,
  RotateCcw,
  Trophy,
} from "lucide-react";

import {
  auctionStatusLabel,
  auctionStatusVariant,
  formatAuctionDateCompact,
  formatRelativeTime,
} from "@/components/admin/auctions/auction-ui-helpers";
import { MyInvoices } from "@/components/customer/my-invoices";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { SearchInput } from "@/components/ui/search-input";
import { Select, type SelectOption } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, type TabOption } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { biddingApi } from "@/lib/bidding";
import { resultsApi } from "@/lib/results";
import type {
  AuctionStatus,
  BidRevision,
  CustomerBidOutcome,
  CustomerHistoryItem,
  CustomerHistoryResponse,
  ExportFileFormat,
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

function outcomeBadgeVariant(outcome: CustomerBidOutcome) {
  switch (outcome) {
    case "won":
      return "success" as const;
    case "active":
      return "default" as const;
    case "pending":
      return "warning" as const;
    case "not_awarded":
      return "secondary" as const;
    case "withdrawn":
      return "outline" as const;
  }
}

function outcomeLabel(outcome: CustomerBidOutcome): string {
  switch (outcome) {
    case "won":
      return "Won";
    case "active":
      return "Active Bid";
    case "pending":
      return "Pending Results";
    case "not_awarded":
      return "Not Awarded";
    case "withdrawn":
      return "Withdrawn";
  }
}

function CustomerHistoryContent() {
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const [viewMode, setViewMode] = React.useState<"auctions" | "outcomes">(
    () => (searchParams.get("outcome") ? "outcomes" : "auctions"),
  );
  const [auctionId, setAuctionId] = React.useState<string>(
    () => searchParams.get("auction_id") || "",
  );
  const [outcome, setOutcome] = React.useState<CustomerBidOutcome | "all">(
    () => {
      const raw = searchParams.get("outcome");
      if (
        raw === "won" ||
        raw === "not_awarded" ||
        raw === "pending" ||
        raw === "active" ||
        raw === "withdrawn"
      ) {
        return raw;
      }
      return "all";
    },
  );
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [page, setPage] = React.useState(1);
  const [reloadTick, setReloadTick] = React.useState(0);

  const [data, setData] = React.useState<CustomerHistoryResponse | null>(null);
  const [error, setError] = React.useState<unknown>(null);
  const [resolvedKey, setResolvedKey] = React.useState("");

  const [downloadingKey, setDownloadingKey] = React.useState<string | null>(
    null,
  );

  // Revision drawer state
  const [inspectItem, setInspectItem] =
    React.useState<CustomerHistoryItem | null>(null);
  const [revisions, setRevisions] = React.useState<BidRevision[]>([]);
  const [revisionsError, setRevisionsError] = React.useState<unknown>(null);
  const [revisionsResolvedId, setRevisionsResolvedId] = React.useState<
    string | null
  >(null);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      const next = searchInput.trim();
      setDebouncedSearch((prev) => {
        if (prev !== next) setPage(1);
        return next;
      });
    }, 260);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  const requestKey = React.useMemo(
    () =>
      JSON.stringify({
        auctionId,
        outcome,
        debouncedSearch,
        page,
        reloadTick,
      }),
    [auctionId, outcome, debouncedSearch, page, reloadTick],
  );

  React.useEffect(() => {
    const controller = new AbortController();
    resultsApi
      .getMyHistory(
        {
          auction_id: auctionId || undefined,
          outcome,
          search: debouncedSearch || undefined,
          page,
          per_page: 50,
        },
        controller.signal,
      )
      .then((res) => {
        setData(res.data);
        setError(null);
        setResolvedKey(requestKey);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setError(err);
        setResolvedKey(requestKey);
      });
    return () => controller.abort();
  }, [auctionId, outcome, debouncedSearch, page, requestKey]);

  React.useEffect(() => {
    if (!inspectItem) return;
    const controller = new AbortController();
    biddingApi
      .listBidRevisions(inspectItem.bid_item_id, controller.signal)
      .then((res) => {
        setRevisions(res.data);
        setRevisionsError(null);
        setRevisionsResolvedId(inspectItem.bid_item_id);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setRevisionsError(err);
        setRevisionsResolvedId(inspectItem.bid_item_id);
      });
    return () => controller.abort();
  }, [inspectItem]);

  const isLoading = requestKey !== resolvedKey;
  const isInitialLoading = data === null && !error;
  const isLoadingRevisions = Boolean(
    inspectItem && revisionsResolvedId !== inspectItem.bid_item_id,
  );

  const summary = data?.summary;
  const auctionOptions = React.useMemo<SelectOption[]>(() => {
    const base: SelectOption[] = [{ value: "", label: "All Auctions" }];
    for (const a of data?.auction_summaries ?? []) {
      base.push({
        value: a.auction_id,
        label: a.auction_title,
        description: `${a.total_bids} bids · ${a.won_count} won`,
      });
    }
    return base;
  }, [data?.auction_summaries]);

  const outcomeTabs = React.useMemo<TabOption[]>(
    () => [
      { value: "all", label: "All Outcomes", count: summary?.total_bids },
      { value: "won", label: "Won", count: summary?.won_count },
      {
        value: "not_awarded",
        label: "Not Awarded",
        count: summary?.not_awarded_count,
      },
      {
        value: "pending",
        label: "Pending Results",
        count: summary?.pending_count,
      },
      { value: "active", label: "Active", count: summary?.active_count },
      {
        value: "withdrawn",
        label: "Withdrawn",
        count: summary?.withdrawn_count,
      },
    ],
    [summary],
  );

  const viewTabs: TabOption[] = [
    {
      value: "auctions",
      label: "By Auction",
      count: data?.auction_summaries.length,
    },
    {
      value: "outcomes",
      label: "All Bid Outcomes",
      count: summary?.total_bids,
    },
  ];

  async function handleDownload(
    format: ExportFileFormat,
    opts: { auction_id?: string; outcome?: CustomerBidOutcome | "all" } = {},
    keyLabel: string,
  ) {
    setDownloadingKey(keyLabel);
    try {
      await resultsApi.downloadMyHistory(format, opts);
      toast({
        variant: "success",
        title: `History exported (${format.toUpperCase()})`,
        description: "Your download has started.",
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Download failed",
        description: getErrorMessage(err),
      });
    } finally {
      setDownloadingKey(null);
    }
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Auction History & Outcomes"
        description="Review every Verizon auction you participated in, inspect winning and unsuccessful outcomes, check bid revisions, and download clean reports."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              variant="secondary"
              size="sm"
              isLoading={isLoading}
              leftIcon={<RefreshCw className="h-4 w-4" />}
              onClick={() => setReloadTick((t) => t + 1)}
            >
              Refresh
            </Button>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              isLoading={downloadingKey === "top-csv"}
              leftIcon={<Download className="h-4 w-4" />}
              onClick={() =>
                handleDownload(
                  "csv",
                  { auction_id: auctionId || undefined, outcome },
                  "top-csv",
                )
              }
            >
              Export CSV
            </Button>
            <Button
              type="button"
              variant="default"
              size="sm"
              isLoading={downloadingKey === "top-xlsx"}
              leftIcon={<FileSpreadsheet className="h-4 w-4" />}
              onClick={() =>
                handleDownload(
                  "xlsx",
                  { auction_id: auctionId || undefined, outcome },
                  "top-xlsx",
                )
              }
            >
              Export Excel
            </Button>
          </div>
        }
      />

      <ApiErrorBanner error={error} />

      {/* Personal Summary KPI Strip */}
      <SmoothReveal
        isLoading={isInitialLoading}
        skeleton={
          <div className="grid grid-cols-2 gap-2 lg:grid-cols-5">
            {[1, 2, 3, 4, 5].map((i) => (
              <div key={i} className="space-y-2 bg-muted p-4">
                <Skeleton className="h-3 w-24" />
                <Skeleton className="h-7 w-20" />
                <Skeleton className="h-3 w-28" />
              </div>
            ))}
          </div>
        }
      >
        {summary ? (
          <div className="grid grid-cols-2 gap-2 lg:grid-cols-5">
            <div className="bg-muted p-4">
              <p className="text-xs text-muted-foreground">Auctions Entered</p>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {summary.auctions_participated.toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                {summary.total_bids.toLocaleString()} total bids placed
              </p>
            </div>

            <button
              type="button"
              onClick={() => {
                setViewMode("outcomes");
                setOutcome("won");
                setPage(1);
              }}
              className="bg-muted p-4 text-left transition-colors hover:bg-success-soft"
            >
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">Won Lots</p>
                <Trophy className="h-3.5 w-3.5 text-success" />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums text-success">
                {summary.won_count.toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] text-muted-foreground">
                Click to view all wins
              </p>
            </button>

            <div className="bg-muted p-4">
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">Win Rate</p>
                <CheckCircle2 className="h-3.5 w-3.5 text-primary" />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {summary.win_rate_percent}%
              </p>
              <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                {summary.not_awarded_count.toLocaleString()} not awarded
              </p>
            </div>

            <div className="bg-muted p-4">
              <p className="text-xs text-muted-foreground">Total Won Spend</p>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {formatUsd(summary.total_won_value)}
              </p>
              <p className="mt-1 text-[11px] text-muted-foreground">
                Confirmed awarded total
              </p>
            </div>

            <div className="col-span-2 bg-muted p-4 lg:col-span-1">
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">
                  Pending &amp; Active
                </p>
                <Clock className="h-3.5 w-3.5 text-warning" />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {(summary.pending_count + summary.active_count).toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                {formatUsd(summary.total_active_bid_value)} open value
              </p>
            </div>
          </div>
        ) : null}
      </SmoothReveal>

      <MyInvoices reloadTick={reloadTick} />

      {/* Top View Mode Tabs */}
      <Tabs
        options={viewTabs}
        value={viewMode}
        onValueChange={(next) => {
          const typed = next as "auctions" | "outcomes";
          if (typed === viewMode) return;
          setViewMode(typed);
        }}
      />

      {viewMode === "auctions" ? (
        <SmoothReveal
          isLoading={isInitialLoading}
          skeleton={
            <div className="space-y-2">
              {[1, 2, 3].map((i) => (
                <Skeleton key={i} className="h-28 w-full" />
              ))}
            </div>
          }
        >
          {!data || data.auction_summaries.length === 0 ? (
            <EmptyState
              title="No auction participation yet"
              description="Once you submit bids on a Verizon auction event, your participation record and outcomes will appear here."
            />
          ) : (
            <div className="space-y-2">
              {data.auction_summaries.map((auction) => (
                <div
                  key={auction.auction_id}
                  className="flex flex-col gap-4 bg-muted p-5 lg:flex-row lg:items-center lg:justify-between"
                >
                  <div className="min-w-0 space-y-2">
                    <div className="flex flex-wrap items-center gap-2">
                      <h3 className="text-base font-semibold tracking-[-0.015em] text-foreground">
                        {auction.auction_title}
                      </h3>
                      <Badge
                        variant={auctionStatusVariant(
                          auction.auction_status as AuctionStatus,
                        )}
                        dot
                      >
                        {auctionStatusLabel(
                          auction.auction_status as AuctionStatus,
                        )}
                      </Badge>
                    </div>

                    <div className="flex flex-wrap items-center gap-x-5 gap-y-1.5 text-xs text-muted-foreground">
                      <span>
                        <strong className="font-semibold tabular-nums text-foreground">
                          {auction.sheets_bid}
                        </strong>{" "}
                        file(s) bid
                      </span>
                      <span>
                        <strong className="font-semibold tabular-nums text-foreground">
                          {auction.total_bids}
                        </strong>{" "}
                        lot(s) bid ({formatUsd(auction.total_bid_value)})
                      </span>
                      <span>
                        <strong className="font-semibold tabular-nums text-success">
                          {auction.won_count}
                        </strong>{" "}
                        won ({formatUsd(auction.total_won_value)})
                      </span>
                      {auction.not_awarded_count > 0 ? (
                        <span>{auction.not_awarded_count} not awarded</span>
                      ) : null}
                      {auction.pending_count > 0 ? (
                        <span className="text-warning">
                          {auction.pending_count} awaiting results
                        </span>
                      ) : null}
                    </div>

                    <p className="text-[11px] text-muted-foreground">
                      Last bid submitted{" "}
                      {formatAuctionDateCompact(auction.last_submitted_at)}
                      {auction.last_result_date
                        ? ` · Results posted ${formatAuctionDateCompact(auction.last_result_date)}`
                        : ""}
                    </p>
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    {auction.won_count > 0 ? (
                      <Button
                        type="button"
                        variant="default"
                        size="sm"
                        isLoading={
                          downloadingKey === `won-${auction.auction_id}`
                        }
                        leftIcon={<Download className="h-3.5 w-3.5" />}
                        onClick={() =>
                          handleDownload(
                            "xlsx",
                            { auction_id: auction.auction_id, outcome: "won" },
                            `won-${auction.auction_id}`,
                          )
                        }
                      >
                        Download Won Lots
                      </Button>
                    ) : null}
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      onClick={() => {
                        setAuctionId(auction.auction_id);
                        setOutcome("all");
                        setPage(1);
                        setViewMode("outcomes");
                      }}
                    >
                      Inspect Bids ({auction.total_bids})
                    </Button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </SmoothReveal>
      ) : (
        <div className="space-y-4">
          <Tabs
            options={outcomeTabs}
            value={outcome}
            onValueChange={(next) => {
              const typed = next as CustomerBidOutcome | "all";
              if (typed === outcome) return;
              setOutcome(typed);
              setPage(1);
            }}
          />

          <div className="grid grid-cols-1 gap-2.5 bg-muted p-4 sm:grid-cols-12">
            <div className="sm:col-span-6">
              <SearchInput
                value={searchInput}
                onValueChange={setSearchInput}
                placeholder="Search Listing Id, SKU, OEM, Description, or file…"
                aria-label="Search auction history"
              />
            </div>
            <div className="sm:col-span-4">
              <Select
                ariaLabel="Filter by auction"
                options={auctionOptions}
                value={auctionId}
                onValueChange={(next) => {
                  if (next === auctionId) return;
                  setAuctionId(next);
                  setPage(1);
                }}
              />
            </div>
            <div className="flex items-center justify-end sm:col-span-2">
              {auctionId || outcome !== "all" || debouncedSearch ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
                  onClick={() => {
                    setAuctionId("");
                    setOutcome("all");
                    setSearchInput("");
                    setDebouncedSearch("");
                    setPage(1);
                  }}
                >
                  Reset
                </Button>
              ) : null}
            </div>
          </div>

          <DataTableShell
            isLoading={isLoading && (data?.items.length ?? 0) === 0}
            isEmpty={!isLoading && (data?.items.length ?? 0) === 0 && !error}
            emptyTitle="No matching bid history records"
            emptyDescription="Try selecting a different outcome filter or auction event."
            pagination={data?.pagination}
            onPageChange={(nextPage) => setPage(nextPage)}
          >
            {/* Desktop Table */}
            <div className="hidden overflow-x-auto lg:block">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="bg-secondary text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                    <th className="px-3.5 py-3">Listing Id</th>
                    <th className="px-3.5 py-3">Auction / File</th>
                    <th className="px-3.5 py-3">Item Details</th>
                    <th className="px-3.5 py-3 text-right">Qty</th>
                    <th className="px-3.5 py-3 text-right">Your Offer</th>
                    <th className="px-3.5 py-3 text-right">Awarded</th>
                    <th className="px-3.5 py-3">Outcome</th>
                    <th className="px-3.5 py-3">Date</th>
                    <th className="px-3.5 py-3 text-right">Revisions</th>
                  </tr>
                </thead>
                <tbody>
                  {(data?.items ?? []).map((item, idx) => (
                    <tr
                      key={item.bid_item_id}
                      className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                    >
                      <td className="whitespace-nowrap px-3.5 py-3 align-top font-mono font-semibold text-foreground">
                        {item.source_item_id}
                        {item.sku ? (
                          <p className="mt-0.5 text-[11px] font-normal text-muted-foreground">
                            {item.sku}
                          </p>
                        ) : null}
                      </td>
                      <td className="px-3.5 py-3 align-top">
                        <p className="font-medium text-foreground">
                          {item.auction_title}
                        </p>
                        <p className="mt-0.5 font-mono text-[11px] text-muted-foreground">
                          {item.original_filename ?? "—"}
                        </p>
                      </td>
                      <td className="max-w-[260px] px-3.5 py-3 align-top">
                        <p className="line-clamp-2 text-foreground">
                          {item.description ?? "—"}
                        </p>
                        <p className="mt-0.5 text-[11px] text-muted-foreground">
                          {[item.category, item.grade]
                            .filter(Boolean)
                            .join(" · ") || "—"}
                        </p>
                      </td>
                      <td className="whitespace-nowrap px-3.5 py-3 text-right align-top tabular-nums">
                        {item.quantity}
                      </td>
                      <td className="whitespace-nowrap px-3.5 py-3 text-right align-top font-mono tabular-nums">
                        <p className="font-medium text-foreground">
                          {formatUsd(item.your_unit_offer)}
                        </p>
                        <p className="text-[11px] text-muted-foreground">
                          {formatUsd(item.your_extended_offer)}
                        </p>
                      </td>
                      <td className="whitespace-nowrap px-3.5 py-3 text-right align-top font-mono tabular-nums">
                        {item.outcome === "won" && item.awarded_unit_price ? (
                          <>
                            <p className="font-semibold text-success">
                              {formatUsd(item.awarded_unit_price)}
                            </p>
                            <p className="text-[11px] text-muted-foreground">
                              {formatUsd(item.awarded_extended_total)}
                            </p>
                          </>
                        ) : (
                          <span className="text-muted-foreground">—</span>
                        )}
                      </td>
                      <td className="whitespace-nowrap px-3.5 py-3 align-top">
                        <Badge variant={outcomeBadgeVariant(item.outcome)} dot>
                          {outcomeLabel(item.outcome)}
                        </Badge>
                      </td>
                      <td className="whitespace-nowrap px-3.5 py-3 align-top text-muted-foreground">
                        <p className="tabular-nums text-foreground">
                          {formatRelativeTime(
                            item.result_date ?? item.submitted_at,
                          )}
                        </p>
                        <p className="text-[11px] tabular-nums">
                          {formatAuctionDateCompact(item.submitted_at)}
                        </p>
                      </td>
                      <td className="whitespace-nowrap px-3.5 py-3 text-right align-top">
                        {item.revision_count > 0 ? (
                          <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            leftIcon={<History className="h-3.5 w-3.5" />}
                            onClick={() => setInspectItem(item)}
                          >
                            {item.revision_count}
                          </Button>
                        ) : (
                          <span className="text-muted-foreground">0</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            {/* Mobile Stacked View */}
            <div className="space-y-1.5 lg:hidden">
              {(data?.items ?? []).map((item) => (
                <div key={item.bid_item_id} className="space-y-2 bg-muted p-4">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <p className="font-mono text-sm font-semibold text-foreground">
                        {item.source_item_id}
                      </p>
                      <p className="text-xs text-muted-foreground">
                        {item.auction_title}
                      </p>
                    </div>
                    <Badge variant={outcomeBadgeVariant(item.outcome)} dot>
                      {outcomeLabel(item.outcome)}
                    </Badge>
                  </div>
                  <p className="text-xs text-foreground">
                    {item.description ?? "—"}
                  </p>
                  <div className="grid grid-cols-2 gap-2 bg-secondary p-2.5 text-xs">
                    <div>
                      <p className="text-[11px] text-muted-foreground">
                        Your Offer (×{item.quantity})
                      </p>
                      <p className="font-mono font-semibold tabular-nums">
                        {formatUsd(item.your_unit_offer)}
                      </p>
                    </div>
                    <div>
                      <p className="text-[11px] text-muted-foreground">
                        Awarded Total
                      </p>
                      <p className="font-mono font-semibold tabular-nums text-success">
                        {item.outcome === "won"
                          ? formatUsd(item.awarded_extended_total)
                          : "—"}
                      </p>
                    </div>
                  </div>
                  {item.revision_count > 0 ? (
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      leftIcon={<History className="h-3.5 w-3.5" />}
                      onClick={() => setInspectItem(item)}
                    >
                      View {item.revision_count} Revision(s)
                    </Button>
                  ) : null}
                </div>
              ))}
            </div>
          </DataTableShell>
        </div>
      )}

      {/* Bid Revision History Drawer */}
      <Sheet
        open={Boolean(inspectItem)}
        onOpenChange={(open) => {
          if (!open) setInspectItem(null);
        }}
        side="right"
        title={
          inspectItem
            ? `Revisions · ${inspectItem.source_item_id}`
            : "Bid Revisions"
        }
        description={
          inspectItem
            ? `${inspectItem.auction_title} · Current offer ${formatUsd(inspectItem.your_unit_offer)}`
            : undefined
        }
      >
        <SmoothReveal
          isLoading={isLoadingRevisions}
          skeleton={
            <div className="space-y-2">
              {[1, 2, 3].map((i) => (
                <Skeleton key={i} className="h-16 w-full" />
              ))}
            </div>
          }
        >
          {revisionsError ? (
            <ApiErrorBanner error={revisionsError} />
          ) : revisions.length === 0 ? (
            <p className="bg-muted p-4 text-xs text-muted-foreground">
              No prior revisions recorded for this bid item.
            </p>
          ) : (
            <div className="space-y-2">
              {revisions.map((rev) => (
                <div key={rev.id} className="space-y-1 bg-muted p-3.5 text-xs">
                  <div className="flex items-center justify-between gap-2">
                    <Badge variant="outline">
                      Revision #{rev.revision_number}
                    </Badge>
                    <span className="tabular-nums text-[11px] text-muted-foreground">
                      {formatAuctionDateCompact(rev.created_at)}
                    </span>
                  </div>
                  <p className="font-mono text-sm font-semibold tabular-nums">
                    <span className="text-muted-foreground">
                      {formatUsd(rev.previous_amount)}
                    </span>{" "}
                    →{" "}
                    <span className="text-foreground">
                      {formatUsd(rev.new_amount)}
                    </span>
                  </p>
                  {rev.reason ? (
                    <p className="text-muted-foreground">Note: {rev.reason}</p>
                  ) : null}
                </div>
              ))}
            </div>
          )}
        </SmoothReveal>
      </Sheet>
    </div>
  );
}

export default function CustomerHistoryPage() {
  return (
    <React.Suspense fallback={<PageSkeleton />}>
      <CustomerHistoryContent />
    </React.Suspense>
  );
}
