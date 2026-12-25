"use client";

import * as React from "react";
import { useSearchParams } from "next/navigation";
import {
  AlertTriangle,
  Award,
  CheckCircle2,
  Download,
  RefreshCw,
  Search,
  Trophy,
  Upload,
} from "lucide-react";

import { formatAuctionDateTime } from "@/components/admin/auctions/auction-ui-helpers";
import { AwardInvoicesPanel } from "@/components/admin/results/award-invoices-panel";
import { EditOutcomeDialog } from "@/components/admin/results/edit-outcome-dialog";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { FileDropzone } from "@/components/ui/file-dropzone";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { Select } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { auctionsApi } from "@/lib/auctions";
import { exportsApi } from "@/lib/exports";
import { resultsApi } from "@/lib/results";
import type { PaginationMeta } from "@/types/api";
import type {
  AuctionRecord,
  AuctionResultRecord,
  CustomerWinnerSummary,
  ExportRecord,
  MatchVerizonWonResult,
  OutcomeStatus,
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

const OUTCOME_BADGES: Partial<
  Record<
    OutcomeStatus,
    { label: string; variant: "success" | "secondary" | "warning" }
  >
> = {
  won: { label: "Won", variant: "success" },
  lost: { label: "Lost", variant: "secondary" },
  pending: { label: "Needs review", variant: "warning" },
};

function AdminResultsConsole() {
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const initialAuctionId = searchParams.get("auction_id") ?? "";

  const [auctions, setAuctions] = React.useState<AuctionRecord[]>([]);
  const [selectedAuctionId, setSelectedAuctionId] =
    React.useState(initialAuctionId);
  const [auctionExports, setAuctionExports] = React.useState<ExportRecord[]>(
    [],
  );
  const [selectedExportId, setSelectedExportId] = React.useState("");
  const [isLoadingInitial, setIsLoadingInitial] = React.useState(true);

  // Upload Verizon Won Bids state
  const [wonFile, setWonFile] = React.useState<File | null>(null);
  const [isMatching, setIsMatching] = React.useState(false);
  const [matchError, setMatchError] = React.useState<unknown>(null);
  const [lastMatch, setLastMatch] =
    React.useState<MatchVerizonWonResult | null>(null);

  // Per-customer winners breakdown
  const [winners, setWinners] = React.useState<CustomerWinnerSummary[]>([]);

  // Persisted auction results list
  const [results, setResults] = React.useState<AuctionResultRecord[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [page, setPage] = React.useState(1);
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [customerFilter, setCustomerFilter] = React.useState("");
  const [outcomeFilter, setOutcomeFilter] = React.useState<OutcomeStatus | "">(
    "won",
  );
  const [editingResult, setEditingResult] =
    React.useState<AuctionResultRecord | null>(null);
  const [resultsError, setResultsError] = React.useState<unknown>(null);
  const [reloadTick, setReloadTick] = React.useState(0);
  const [winnersResolvedKey, setWinnersResolvedKey] = React.useState("");
  const [resultsResolvedKey, setResultsResolvedKey] = React.useState("");

  const winnersRequestKey = selectedAuctionId
    ? `${selectedAuctionId}:${reloadTick}`
    : "";
  const isLoadingWinners =
    Boolean(winnersRequestKey) && winnersResolvedKey !== winnersRequestKey;

  const resultsRequestKey = selectedAuctionId
    ? `${selectedAuctionId}:${customerFilter}:${outcomeFilter}:${debouncedSearch}:${page}:${reloadTick}`
    : "";
  const isLoadingResults =
    Boolean(resultsRequestKey) && resultsResolvedKey !== resultsRequestKey;

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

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
          return res.data[0]?.id ?? "";
        });
      })
      .catch(() => {})
      .finally(() => {
        if (!controller.signal.aborted) setIsLoadingInitial(false);
      });
    return () => controller.abort();
  }, []);

  // Load saved aggregated exports (winner snapshots) for selected auction
  React.useEffect(() => {
    if (!selectedAuctionId) return;
    const controller = new AbortController();
    exportsApi
      .list(
        {
          auction_id: selectedAuctionId,
          per_page: 50,
        },
        controller.signal,
      )
      .then((res) => {
        setAuctionExports(res.data.filter((e) => e.snapshot_count > 0));
      })
      .catch(() => {});
    return () => controller.abort();
  }, [selectedAuctionId, reloadTick]);

  // Load grouped winning customers for auction
  React.useEffect(() => {
    if (!selectedAuctionId || !winnersRequestKey) return;
    const controller = new AbortController();
    const requestKey = winnersRequestKey;
    resultsApi
      .listAuctionWinners(selectedAuctionId, controller.signal)
      .then((res) => setWinners(res.data))
      .catch(() => {
        if (!controller.signal.aborted) setWinners([]);
      })
      .finally(() => {
        if (!controller.signal.aborted) setWinnersResolvedKey(requestKey);
      });
    return () => controller.abort();
  }, [selectedAuctionId, winnersRequestKey]);

  // Load paginated results table
  React.useEffect(() => {
    if (!selectedAuctionId || !resultsRequestKey) return;
    const controller = new AbortController();
    const requestKey = resultsRequestKey;
    resultsApi
      .list(
        {
          auction_id: selectedAuctionId,
          customer_id: customerFilter || undefined,
          outcome_status: outcomeFilter,
          search: debouncedSearch || undefined,
          page,
          per_page: 50,
        },
        controller.signal,
      )
      .then((res) => {
        setResults(res.data);
        setPagination(res.pagination);
        setResultsError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setResults([]);
        setResultsError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setResultsResolvedKey(requestKey);
      });
    return () => controller.abort();
  }, [
    selectedAuctionId,
    customerFilter,
    outcomeFilter,
    debouncedSearch,
    page,
    resultsRequestKey,
  ]);

  async function handleMatchWonBids(event: React.FormEvent) {
    event.preventDefault();
    if (!selectedAuctionId || !wonFile) return;
    setMatchError(null);
    setIsMatching(true);
    try {
      const res = await resultsApi.matchVerizonWonBids({
        auction_id: selectedAuctionId,
        file: wonFile,
        export_id: selectedExportId || undefined,
      });
      setLastMatch(res.data);
      setWonFile(null);
      setReloadTick((t) => t + 1);
      toast({
        variant: "success",
        title: `Matched ${res.data.matched_won_count} won listing(s)`,
        description: `Identified ${res.data.winners_by_customer.length} winning customer(s) totaling ${formatUsd(res.data.total_won_value)}.`,
      });
    } catch (err) {
      setMatchError(err);
    } finally {
      setIsMatching(false);
    }
  }

  if (isLoadingInitial) {
    return <PageSkeleton />;
  }

  return (
    <div className="space-y-8">
      <PageHeader
        title="Verizon Won-Bids & Winner Attribution"
        description="Upload Verizon's returned Won-Bids file to automatically match every won Listing Id against your permanent highest-bid snapshots, identify individual customer winners, and export per-customer winner sheets."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            {selectedAuctionId && winners.length > 0 ? (
              <>
                <Button
                  type="button"
                  size="sm"
                  leftIcon={<Download className="h-4 w-4" />}
                  onClick={() =>
                    resultsApi.downloadAuctionWinners(
                      selectedAuctionId,
                      "auction_all_winners_internal.xlsx",
                      "xlsx",
                      undefined,
                      "internal",
                    )
                  }
                >
                  Admin Margin Report (.xlsx)
                </Button>
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  leftIcon={<Download className="h-4 w-4" />}
                  onClick={() =>
                    resultsApi.downloadAuctionWinners(
                      selectedAuctionId,
                      "auction_all_winners.xlsx",
                      "xlsx",
                      undefined,
                      "customer",
                    )
                  }
                >
                  All Winners Clean (.xlsx)
                </Button>
              </>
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

      {/* Upload Verizon Won-Bids Matcher */}
      <form onSubmit={handleMatchWonBids} className="space-y-5 bg-muted p-5">
        <div className="flex items-center gap-2">
          <Trophy className="h-4 w-4 text-primary" />
          <div>
            <h2 className="text-base font-semibold text-foreground">
              Match Verizon Returned Won-Bids File
            </h2>
            <p className="text-xs text-muted-foreground">
              Upload Verizon&apos;s won lots spreadsheet (containing{" "}
              <code className="font-mono">Listing Id</code> and optional won
              price). Winners are resolved from your locked highest-bid
              snapshots.
            </p>
          </div>
        </div>

        {matchError ? <ApiErrorBanner error={matchError} /> : null}

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <FormField id="results-auction" label="Target Auction" required>
            <Select
              id="results-auction"
              value={selectedAuctionId}
              placeholder="Select auction…"
              options={auctions.map((a) => ({
                value: a.id,
                label: a.title,
                description: `${a.status.toUpperCase()}${a.reference_code ? ` · ${a.reference_code}` : ""}`,
              }))}
              onValueChange={(next) => {
                if (next === selectedAuctionId) return;
                setAuctionExports([]);
                setWinners([]);
                setResults([]);
                setPagination(undefined);
                setSelectedAuctionId(next);
                setSelectedExportId("");
                setCustomerFilter("");
                setLastMatch(null);
                setPage(1);
              }}
            />
          </FormField>

          <FormField
            id="results-snapshot"
            label="Highest-Bid Snapshot Reference"
            optional
            hint="Defaults automatically to the latest saved highest-bid snapshot per Listing Id."
          >
            <Select
              id="results-snapshot"
              value={selectedExportId}
              options={[
                {
                  value: "",
                  label: "Latest Saved Highest-Bid Snapshot (Recommended)",
                },
                ...auctionExports.map((e) => ({
                  value: e.id,
                  label: e.filename,
                  description: `${e.snapshot_count} snapshot rows · ${formatAuctionDateTime(e.created_at)}`,
                })),
              ]}
              onValueChange={setSelectedExportId}
            />
          </FormField>
        </div>

        <FileDropzone
          id="verizon-won-dropzone"
          file={wonFile}
          onFileChange={(f) => {
            setWonFile(f);
            setMatchError(null);
          }}
          disabled={isMatching}
          title="Drop Verizon's returned Won-Bids Excel or CSV file"
          subtitle="Matches Listing Id against saved highest-bid snapshots and records winning customers"
        />

        <div className="flex justify-end">
          <Button
            type="submit"
            isLoading={isMatching}
            loadingText="Matching Verizon winners…"
            disabled={!selectedAuctionId || !wonFile}
            leftIcon={<Upload className="h-4 w-4" />}
          >
            Match Winners Automatically
          </Button>
        </div>

        {/* Immediate Match Summary Banner */}
        {lastMatch ? (
          <div className="space-y-3 bg-card p-4 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2 font-semibold text-foreground">
                <CheckCircle2 className="h-4 w-4 text-success" />
                <span>Reconciled {lastMatch.uploaded_filename}</span>
              </div>
              <Badge variant="success">
                Total Won Value: {formatUsd(lastMatch.total_won_value)}
              </Badge>
            </div>

            <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
              <div className="bg-muted p-2.5">
                <p className="text-[10px] uppercase text-muted-foreground">
                  Matched Won
                </p>
                <p className="mt-0.5 text-base font-bold tabular-nums text-success">
                  {lastMatch.matched_won_count}
                </p>
              </div>
              <div className="bg-muted p-2.5">
                <p className="text-[10px] uppercase text-muted-foreground">
                  Lost to a higher bid
                </p>
                <p className="mt-0.5 text-base font-bold tabular-nums text-foreground">
                  {lastMatch.lost_count}
                </p>
              </div>
              <div className="bg-muted p-2.5">
                <p className="text-[10px] uppercase text-muted-foreground">
                  Newly missing from file
                </p>
                <p className="mt-0.5 text-base font-bold tabular-nums text-foreground">
                  {lastMatch.not_awarded_count}
                </p>
              </div>
              <div className="bg-muted p-2.5">
                <p className="text-[10px] uppercase text-muted-foreground">
                  Needs review
                </p>
                <p className="mt-0.5 text-base font-bold tabular-nums text-warning">
                  {lastMatch.review_count}
                </p>
              </div>
              <div className="bg-muted p-2.5">
                <p className="text-[10px] uppercase text-muted-foreground">
                  Verizon Award Cost
                </p>
                <p className="mt-0.5 font-mono text-sm font-bold tabular-nums text-foreground">
                  {formatUsd(lastMatch.total_verizon_cost)}
                </p>
              </div>
              <div className="bg-muted p-2.5">
                <p className="text-[10px] uppercase text-muted-foreground">
                  Commission Added Back
                </p>
                <p className="mt-0.5 font-mono text-sm font-bold tabular-nums text-success">
                  +{formatUsd(lastMatch.total_deduction_added_back)}
                </p>
              </div>
              <div className="bg-muted p-2.5">
                <p className="text-[10px] uppercase text-muted-foreground">
                  Bidders Pay
                </p>
                <p className="mt-0.5 font-mono text-sm font-bold tabular-nums text-primary">
                  {formatUsd(lastMatch.total_won_value)}
                </p>
              </div>
              <div className="bg-muted p-2.5">
                <p className="text-[10px] uppercase text-muted-foreground">
                  Unmatched IDs
                </p>
                <p className="mt-0.5 text-base font-bold tabular-nums text-destructive">
                  {lastMatch.unmatched_count}
                </p>
              </div>
            </div>

            {lastMatch.review_count > 0 ? (
              <Alert variant="warning">
                <AlertTitle className="flex items-center gap-1.5">
                  <AlertTriangle className="h-4 w-4" />
                  <span>
                    {lastMatch.review_count} lot(s) came back below your price
                  </span>
                </AlertTitle>
                <AlertDescription>
                  Filter the list below by “Needs review” and mark each one won
                  or lost.
                </AlertDescription>
              </Alert>
            ) : null}

            {lastMatch.unmatched_rows.length > 0 ? (
              <Alert variant="warning">
                <AlertTitle className="flex items-center gap-1.5">
                  <AlertTriangle className="h-4 w-4" />
                  <span>
                    {lastMatch.unmatched_rows.length} Unmatched Listing ID(s)
                  </span>
                </AlertTitle>
                <AlertDescription>
                  {lastMatch.unmatched_rows
                    .slice(0, 6)
                    .map((u) => `Row #${u.row_number} (${u.listing_id ?? "blank"})`)
                    .join(", ")}
                  {lastMatch.unmatched_rows.length > 6 ? "…" : ""}
                </AlertDescription>
              </Alert>
            ) : null}
          </div>
        ) : null}
      </form>

      {/* Per-Customer Winners Breakdown */}
      <section className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-base font-semibold tracking-[-0.015em] text-foreground">
              Individual Winning Customers ({winners.length})
            </h2>
            <p className="text-xs text-muted-foreground">
              Click any customer to filter their won lots below or download
              their dedicated won-bids spreadsheet.
            </p>
          </div>
          {customerFilter ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => setCustomerFilter("")}
            >
              Show All Customers
            </Button>
          ) : null}
        </div>

        <SmoothReveal
          isLoading={isLoadingWinners}
          skeleton={
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
              <Skeleton className="h-32 w-full" />
              <Skeleton className="h-32 w-full" />
              <Skeleton className="h-32 w-full" />
            </div>
          }
        >
          {winners.length === 0 ? (
            <EmptyState
              icon={<Award className="h-5 w-5" />}
              title="No won bids recorded for this auction yet"
              description="Upload Verizon's returned Won-Bids sheet above to automatically map every won Listing Id to its winning customer."
            />
          ) : (
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
              {winners.map((w) => {
                const isSelected = customerFilter === w.customer_id;
                return (
                  <div
                    key={w.customer_id}
                    className={`flex flex-col justify-between gap-3 p-4 ${
                      isSelected ? "bg-primary-soft" : "bg-muted"
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <p className="truncate font-mono text-sm font-bold text-foreground">
                          {w.username}
                        </p>
                        <p className="truncate text-xs text-muted-foreground">
                          {w.full_name}
                          {w.company_name ? ` · ${w.company_name}` : ""}
                        </p>
                        <p className="truncate text-[11px] text-muted-foreground">
                          {w.email || "Offline bidder"}
                        </p>
                      </div>
                      <Badge variant="success">{w.won_listings} won</Badge>
                    </div>

                    <div className="grid grid-cols-3 gap-2 bg-card p-2.5 text-xs">
                      <div>
                        <p className="text-[10px] uppercase text-muted-foreground">
                          Won Units
                        </p>
                        <p className="mt-0.5 font-mono font-semibold tabular-nums">
                          {w.total_units.toLocaleString()}
                        </p>
                      </div>
                      <div>
                        <p className="text-[10px] uppercase text-muted-foreground">
                          Customer Total
                        </p>
                        <p className="mt-0.5 font-mono font-semibold tabular-nums text-primary">
                          {formatUsd(w.total_won_value)}
                        </p>
                      </div>
                      <div>
                        <p className="text-[10px] uppercase text-muted-foreground">
                          Commission
                        </p>
                        <p className="mt-0.5 font-mono font-semibold tabular-nums text-success">
                          +{formatUsd(w.margin_total)}
                        </p>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5">
                      <Button
                        type="button"
                        variant={isSelected ? "default" : "secondary"}
                        size="sm"
                        onClick={() => {
                          setCustomerFilter(isSelected ? "" : w.customer_id);
                          setPage(1);
                        }}
                      >
                        {isSelected ? "Filtered" : "View Lots"}
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        leftIcon={<Download className="h-3.5 w-3.5" />}
                        onClick={() =>
                          resultsApi.downloadAuctionWinners(
                            selectedAuctionId,
                            `won_${w.username}.xlsx`,
                            "xlsx",
                            w.customer_id,
                            "customer",
                          )
                        }
                      >
                        Customer Excel
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        leftIcon={<Download className="h-3.5 w-3.5" />}
                        onClick={() =>
                          resultsApi.downloadAuctionWinners(
                            selectedAuctionId,
                            `won_${w.username}.csv`,
                            "csv",
                            w.customer_id,
                            "customer",
                          )
                        }
                      >
                        CSV
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </SmoothReveal>
      </section>

      {selectedAuctionId ? (
        <AwardInvoicesPanel
          auctionId={selectedAuctionId}
          reloadTick={reloadTick}
        />
      ) : null}

      {/* Persisted Results Table */}
      <section className="space-y-4">
        <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h2 className="text-base font-semibold tracking-[-0.015em] text-foreground">
              Results by Lot
            </h2>
            <p className="text-xs text-muted-foreground">
              Every lot matched back to its bidder. Edit a lot to correct its
              result.
            </p>
          </div>
          <div className="flex w-full flex-col gap-2 sm:w-auto sm:flex-row">
            <div className="w-full sm:w-44">
              <Select
                value={outcomeFilter}
                ariaLabel="Filter by result"
                options={[
                  { value: "won", label: "Won" },
                  { value: "lost", label: "Lost" },
                  { value: "pending", label: "Needs review" },
                  { value: "", label: "All results" },
                ]}
                onValueChange={(next) => {
                  setOutcomeFilter(next as OutcomeStatus | "");
                  setPage(1);
                }}
              />
            </div>
            <div className="w-full sm:w-72">
              <Input
                value={searchInput}
                sanitizer="search"
                clearable
                leftAddon={<Search className="h-3.5 w-3.5" />}
                placeholder="Search Listing Id, username, description…"
                onValueChange={setSearchInput}
              />
            </div>
          </div>
        </div>

        {resultsError ? <ApiErrorBanner error={resultsError} /> : null}

        <DataTableShell
          isLoading={isLoadingResults}
          isEmpty={results.length === 0}
          pagination={pagination}
          onPageChange={setPage}
          emptyTitle="No matched results to display"
          emptyDescription="Reconciled Verizon won listings will appear here."
        >
          <table className="w-full min-w-[1040px] text-left text-xs">
            <thead>
              <tr className="bg-secondary text-[11px] uppercase tracking-wider text-muted-foreground">
                <th className="px-3 py-3">File</th>
                <th className="px-3 py-3">Listing Id</th>
                <th className="px-3 py-3">Description</th>
                <th className="px-3 py-3">Disp.</th>
                <th className="px-3 py-3 text-right">Qty</th>
                <th className="px-3 py-3">Result</th>
                <th className="px-3 py-3">Bidder</th>
                <th className="px-3 py-3 text-right">Verizon Award</th>
                <th className="px-3 py-3 text-right">Added Back</th>
                <th className="bg-primary-soft px-3 py-3 text-right text-primary">
                  Customer Price
                </th>
                <th className="px-3 py-3 text-right">Customer Total</th>
                <th className="px-3 py-3 text-right">Commission</th>
                <th className="px-3 py-3" aria-label="Edit" />
              </tr>
            </thead>
            <tbody>
              {results.map((row, idx) => (
                <tr
                  key={row.id}
                  className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                >
                  <td className="whitespace-nowrap px-3 py-2.5 font-mono text-[11px] text-muted-foreground">
                    {row.original_filename ?? "—"}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 font-mono font-semibold text-foreground">
                    {row.source_item_id}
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
                  <td className="whitespace-nowrap px-3 py-2.5">
                    <Badge
                      variant={
                        OUTCOME_BADGES[row.outcome_status]?.variant ??
                        "secondary"
                      }
                    >
                      {OUTCOME_BADGES[row.outcome_status]?.label ??
                        row.outcome_status}
                    </Badge>
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5">
                    {row.winning_username ? (
                      <div>
                        <p className="font-mono font-semibold text-primary">
                          {row.winning_username}
                        </p>
                        {row.winning_full_name ? (
                          <p className="text-[10px] text-muted-foreground">
                            {row.winning_full_name}
                          </p>
                        ) : null}
                      </div>
                    ) : (
                      <span className="text-muted-foreground">Unassigned</span>
                    )}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono tabular-nums text-muted-foreground">
                    {formatUsd(row.verizon_award_price)}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono tabular-nums text-success">
                    {row.applied_deduction &&
                    Number.parseFloat(row.applied_deduction) > 0
                      ? `+${formatUsd(row.applied_deduction)}`
                      : "—"}
                  </td>
                  <td className="whitespace-nowrap bg-primary-soft px-3 py-2.5 text-right font-mono font-bold tabular-nums text-primary">
                    {formatUsd(row.final_price)}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono font-semibold tabular-nums text-foreground">
                    {formatUsd(row.extended_total)}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono font-semibold tabular-nums text-success">
                    {row.margin_total && Number.parseFloat(row.margin_total) > 0
                      ? `+${formatUsd(row.margin_total)}`
                      : "—"}
                  </td>
                  <td className="px-3 py-1.5 text-right">
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      disabled={!row.winning_customer_id}
                      aria-label={`Edit result for ${row.source_item_id}`}
                      onClick={() => setEditingResult(row)}
                    >
                      Edit
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </DataTableShell>
      </section>

      <EditOutcomeDialog
        result={editingResult}
        onClose={() => setEditingResult(null)}
        onSaved={() => setReloadTick((t) => t + 1)}
      />
    </div>
  );
}

export default function AdminResultsPage() {
  return (
    <React.Suspense fallback={<PageSkeleton />}>
      <AdminResultsConsole />
    </React.Suspense>
  );
}
