"use client";

import * as React from "react";
import Link from "next/link";
import {
  ArrowUpRight,
  Download,
  FileSpreadsheet,
  History,
  RefreshCw,
  Search,
  Trash2,
} from "lucide-react";

import { formatAuctionDateTime } from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { biddingApi } from "@/lib/bidding";
import type { PaginationMeta } from "@/types/api";
import type {
  BidRevision,
  BidStatus,
  CustomerSubmittedFile,
  MyBidItem,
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

function bidStatusVariant(status: BidStatus) {
  switch (status) {
    case "submitted":
      return "success" as const;
    case "revised":
      return "info" as const;
    case "locked":
      return "secondary" as const;
    case "withdrawn":
      return "destructive" as const;
  }
}

export default function CustomerMyBidsPage() {
  const { toast } = useToast();

  // Submitted files
  const [files, setFiles] = React.useState<CustomerSubmittedFile[]>([]);
  const [isLoadingFiles, setIsLoadingFiles] = React.useState(true);
  const [filesError, setFilesError] = React.useState<unknown>(null);

  // Line-item bid history
  const [items, setItems] = React.useState<MyBidItem[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [page, setPage] = React.useState(1);
  const [statusFilter, setStatusFilter] = React.useState("");
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [isLoadingItems, setIsLoadingItems] = React.useState(true);
  const [itemsError, setItemsError] = React.useState<unknown>(null);
  const [reloadTick, setReloadTick] = React.useState(0);

  // Revision drawer
  const [revisionTarget, setRevisionTarget] = React.useState<MyBidItem | null>(
    null,
  );
  const [revisions, setRevisions] = React.useState<BidRevision[] | null>(null);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  React.useEffect(() => {
    const controller = new AbortController();
    biddingApi
      .listMyFiles(undefined, controller.signal)
      .then((res) => {
        setFiles(res.data);
        setFilesError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setFilesError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setIsLoadingFiles(false);
      });
    return () => controller.abort();
  }, [reloadTick]);

  React.useEffect(() => {
    const controller = new AbortController();
    biddingApi
      .listMyBids(
        {
          page,
          per_page: 50,
          status: statusFilter || undefined,
          search: debouncedSearch || undefined,
        },
        controller.signal,
      )
      .then((res) => {
        setItems(res.data);
        setPagination(res.pagination);
        setItemsError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setItemsError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setIsLoadingItems(false);
      });
    return () => controller.abort();
  }, [page, statusFilter, debouncedSearch, reloadTick]);

  React.useEffect(() => {
    if (!revisionTarget) return;
    const controller = new AbortController();
    biddingApi
      .listBidRevisions(revisionTarget.bid_item_id, controller.signal)
      .then((res) => setRevisions(res.data))
      .catch(() => {
        if (!controller.signal.aborted) setRevisions([]);
      });
    return () => controller.abort();
  }, [revisionTarget]);

  async function handleWithdraw(item: MyBidItem) {
    try {
      await biddingApi.withdrawBidItem(item.bid_item_id);
      toast({
        variant: "info",
        title: `Withdrew offer on Listing ${item.source_item_id}`,
      });
      setReloadTick((t) => t + 1);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Could not withdraw bid",
        description: getErrorMessage(err),
      });
    }
  }

  return (
    <div className="space-y-8">
      <PageHeader
        title="My Bids & Submitted Files"
        description="Review and download your submitted Verizon bid files (preserving original names with your username column attached) and inspect revision history."
        actions={
          <div className="flex items-center gap-2">
            <Link href="/customer/bulk-bidding">
              <Button size="sm" leftIcon={<FileSpreadsheet className="h-4 w-4" />}>
                Open Bid Sheets
              </Button>
            </Link>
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

      {/* Section 1: Submitted Bid Files */}
      <section className="space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-base font-semibold tracking-[-0.015em] text-foreground">
              Submitted Bid Files ({files.length})
            </h2>
            <p className="text-xs text-muted-foreground">
              Each file retains its original Verizon filename with your username
              and an appended <code className="font-mono">Username</code> column
              on every bid row.
            </p>
          </div>
        </div>

        {filesError ? <ApiErrorBanner error={filesError} /> : null}

        <SmoothReveal
          isLoading={isLoadingFiles}
          skeleton={
            <div className="grid gap-3 md:grid-cols-2">
              <Skeleton className="h-36 w-full" />
              <Skeleton className="h-36 w-full" />
            </div>
          }
        >
          {files.length === 0 ? (
            <EmptyState
              icon={<FileSpreadsheet className="h-5 w-5" />}
              title="No submitted bid files yet"
              description="Open an active auction's Bid Sheets Workspace to enter Unit Offer Prices and submit your first bid sheet."
              action={
                <Link href="/customer/bulk-bidding">
                  <Button size="sm">Start Bidding</Button>
                </Link>
              }
            />
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {files.map((file) => (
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
                        Original: {file.original_filename} ·{" "}
                        {file.auction_title}
                      </p>
                    </div>
                    <Badge
                      variant={file.has_locked_bids ? "secondary" : "success"}
                    >
                      {file.has_locked_bids ? "Locked" : "Active"}
                    </Badge>
                  </div>

                  <div className="grid grid-cols-3 gap-2 bg-card p-3 text-xs">
                    <div>
                      <p className="text-[10px] uppercase text-muted-foreground">
                        Bids Submitted
                      </p>
                      <p className="mt-0.5 font-semibold tabular-nums">
                        {file.bid_count.toLocaleString()}
                      </p>
                    </div>
                    <div>
                      <p className="text-[10px] uppercase text-muted-foreground">
                        Total Units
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
                      Updated {formatAuctionDateTime(file.last_submitted_at)}
                    </span>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        leftIcon={<Download className="h-3.5 w-3.5" />}
                        onClick={() =>
                          biddingApi.downloadMyFile(
                            file.import_id,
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
                          biddingApi.downloadMyFile(
                            file.import_id,
                            file.customer_filename.replace(/\.xlsx$/i, ".csv"),
                            "csv",
                          )
                        }
                      >
                        CSV
                      </Button>
                      {file.auction_status === "published" &&
                      !file.has_locked_bids ? (
                        <Link
                          href={`/customer/bulk-bidding?auction_id=${file.auction_id}&import_id=${file.import_id}`}
                        >
                          <Button
                            type="button"
                            size="sm"
                            rightIcon={<ArrowUpRight className="h-3.5 w-3.5" />}
                          >
                            Revise
                          </Button>
                        </Link>
                      ) : null}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </SmoothReveal>
      </section>

      {/* Section 2: Line-Item Bid History */}
      <section className="space-y-4">
        <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h2 className="text-base font-semibold tracking-[-0.015em] text-foreground">
              Individual Listing Offers
            </h2>
            <p className="text-xs text-muted-foreground">
              Every bid row submitted under your username, with full revision
              history.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <div className="w-full sm:w-64">
              <Input
                value={searchInput}
                sanitizer="search"
                clearable
                leftAddon={<Search className="h-3.5 w-3.5" />}
                placeholder="Search Listing Id, file, description…"
                onValueChange={setSearchInput}
              />
            </div>
            <div className="w-full sm:w-40">
              <Select
                value={statusFilter}
                options={[
                  { value: "", label: "All statuses" },
                  { value: "submitted", label: "Submitted" },
                  { value: "revised", label: "Revised" },
                  { value: "locked", label: "Locked" },
                  { value: "withdrawn", label: "Withdrawn" },
                ]}
                onValueChange={(next) => {
                  setStatusFilter(next);
                  setPage(1);
                }}
              />
            </div>
          </div>
        </div>

        {itemsError ? <ApiErrorBanner error={itemsError} /> : null}

        <DataTableShell
          isLoading={isLoadingItems}
          isEmpty={items.length === 0}
          pagination={pagination}
          onPageChange={setPage}
          emptyTitle="No submitted offers found"
          emptyDescription="Submitted offers across all Verizon sheets will appear here."
        >
          <table className="w-full min-w-[780px] text-left text-xs">
            <thead>
              <tr className="bg-secondary text-[11px] uppercase tracking-wider text-muted-foreground">
                <th className="px-3 py-3">File</th>
                <th className="px-3 py-3">Listing Id</th>
                <th className="px-3 py-3">Description</th>
                <th className="px-3 py-3">Disp.</th>
                <th className="px-3 py-3 text-right">Qty</th>
                <th className="px-3 py-3 text-right">Unit Offer Price</th>
                <th className="px-3 py-3 text-right">Line Total</th>
                <th className="px-3 py-3">Username</th>
                <th className="px-3 py-3">Status</th>
                <th className="px-3 py-3 text-right">Actions</th>
              </tr>
            </thead>
            <tbody>
              {items.map((item, idx) => (
                <tr
                  key={item.bid_item_id}
                  className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                >
                  <td className="whitespace-nowrap px-3 py-2.5 font-mono text-[11px] text-muted-foreground">
                    {item.original_filename ?? "—"}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 font-mono font-semibold text-foreground">
                    {item.source_item_id}
                  </td>
                  <td
                    className="max-w-[220px] truncate px-3 py-2.5"
                    title={item.description ?? ""}
                  >
                    {item.description ?? "—"}
                  </td>
                  <td className="px-3 py-2.5">{item.grade ?? "—"}</td>
                  <td className="px-3 py-2.5 text-right font-mono tabular-nums">
                    {item.quantity}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono font-semibold tabular-nums text-foreground">
                    {formatUsd(item.unit_offer_price)}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono tabular-nums text-primary">
                    {formatUsd(item.line_total)}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 font-mono text-muted-foreground">
                    {item.submitted_username}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5">
                    <Badge variant={bidStatusVariant(item.status)}>
                      {item.status}
                    </Badge>
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right">
                    <div className="flex items-center justify-end gap-1.5">
                      {item.revision_count > 0 ? (
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          leftIcon={<History className="h-3.5 w-3.5" />}
                          onClick={() => {
                            setRevisions(null);
                            setRevisionTarget(item);
                          }}
                        >
                          {item.revision_count}
                        </Button>
                      ) : null}
                      {item.auction_status === "published" &&
                      (item.status === "submitted" ||
                        item.status === "revised") ? (
                        <button
                          type="button"
                          title="Withdraw bid"
                          onClick={() => handleWithdraw(item)}
                          className="flex h-8 w-8 items-center justify-center bg-secondary text-muted-foreground hover:bg-destructive-soft hover:text-destructive"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      ) : null}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </DataTableShell>
      </section>

      {/* Immutable Revision History Sheet */}
      <Sheet
        open={Boolean(revisionTarget)}
        onOpenChange={(open) => {
          if (!open) {
            setRevisionTarget(null);
            setRevisions(null);
          }
        }}
        title={
          revisionTarget
            ? `Revision History · Listing ${revisionTarget.source_item_id}`
            : "Revision History"
        }
        description={
          revisionTarget
            ? `Current Unit Offer Price: ${formatUsd(revisionTarget.unit_offer_price)}`
            : undefined
        }
      >
        <SmoothReveal
          isLoading={revisions === null}
          skeleton={
            <div className="space-y-2">
              <Skeleton className="h-16 w-full" />
              <Skeleton className="h-16 w-full" />
            </div>
          }
        >
          {revisions && revisions.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              No revisions recorded for this bid item.
            </p>
          ) : (
            <div className="space-y-2.5">
              {(revisions ?? []).map((rev) => (
                <div key={rev.id} className="space-y-1 bg-muted p-3.5 text-xs">
                  <div className="flex items-center justify-between">
                    <span className="font-semibold text-foreground">
                      Revision #{rev.revision_number}
                    </span>
                    <span className="text-[11px] text-muted-foreground">
                      {formatAuctionDateTime(rev.created_at)}
                    </span>
                  </div>
                  <p className="font-mono tabular-nums">
                    <span className="text-muted-foreground line-through">
                      {formatUsd(rev.previous_amount)}
                    </span>{" "}
                    →{" "}
                    <span className="font-semibold text-primary">
                      {formatUsd(rev.new_amount)}
                    </span>
                  </p>
                  {rev.reason ? (
                    <p className="text-muted-foreground">{rev.reason}</p>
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
