"use client";

import * as React from "react";
import { useSearchParams } from "next/navigation";
import {
  Archive,
  Edit3,
  Eye,
  Globe,
  Layers,
  Lock,
  MoreHorizontal,
  Plus,
  RefreshCw,
  Rocket,
  Search,
  Trash2,
} from "lucide-react";

import { AuctionDetailSheet } from "@/components/admin/auctions/auction-detail-sheet";
import { AuctionFormDialog } from "@/components/admin/auctions/auction-form-dialog";
import {
  accessScopeLabel,
  auctionStatusLabel,
  auctionStatusVariant,
  formatAuctionDateCompact,
  formatClosingCountdown,
} from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { PageHeader } from "@/components/layout/page-header";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import {
  DropdownMenu,
  type DropdownMenuItem,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { Select } from "@/components/ui/select";
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { auctionsApi, type ListAuctionsQuery } from "@/lib/auctions";
import type { PaginationMeta } from "@/types/api";
import type {
  AuctionAccessScope,
  AuctionDashboardStats,
  AuctionRecord,
  AuctionStatus,
} from "@/types/domain";

type SortKey =
  | "created_at:desc"
  | "closes_at:asc"
  | "published_at:desc"
  | "title:asc";

const SORT_OPTIONS: { value: SortKey; label: string }[] = [
  { value: "created_at:desc", label: "Newest created" },
  { value: "closes_at:asc", label: "Closing soonest" },
  { value: "published_at:desc", label: "Recently published" },
  { value: "title:asc", label: "Title (A–Z)" },
];

const SCOPE_FILTER_OPTIONS = [
  { value: "", label: "All visibility scopes" },
  { value: "all_customers", label: "All Active Customers" },
  { value: "selected_customers", label: "Selected Customers Only" },
];

const VALID_STATUSES = new Set<AuctionStatus>([
  "draft",
  "published",
  "closed",
  "archived",
]);

function parseSortKey(
  key: SortKey,
): Pick<ListAuctionsQuery, "sort_by" | "sort_dir"> {
  const [sort_by, sort_dir] = key.split(":") as [
    ListAuctionsQuery["sort_by"],
    ListAuctionsQuery["sort_dir"],
  ];
  return { sort_by, sort_dir };
}

interface QuickActionState {
  action: "publish" | "close" | "archive" | "delete";
  auction: AuctionRecord;
}

function AdminAuctionsContent() {
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const initialStatusParam = searchParams.get("status");
  const initialStatus: AuctionStatus | "" =
    initialStatusParam &&
    VALID_STATUSES.has(initialStatusParam as AuctionStatus)
      ? (initialStatusParam as AuctionStatus)
      : "";

  const [auctions, setAuctions] = React.useState<AuctionRecord[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [stats, setStats] = React.useState<AuctionDashboardStats | null>(null);

  const [page, setPage] = React.useState(1);
  const [statusFilter, setStatusFilter] = React.useState<AuctionStatus | "">(
    initialStatus,
  );
  const [scopeFilter, setScopeFilter] = React.useState<AuctionAccessScope | "">(
    "",
  );
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [sortKey, setSortKey] = React.useState<SortKey>("created_at:desc");
  const [reloadTick, setReloadTick] = React.useState(0);

  const [isLoadingList, setIsLoadingList] = React.useState(true);
  const [listError, setListError] = React.useState<unknown>(null);

  const [createOpen, setCreateOpen] = React.useState(false);
  const [editingAuction, setEditingAuction] =
    React.useState<AuctionRecord | null>(null);
  const [inspectAuctionId, setInspectAuctionId] = React.useState<string | null>(
    null,
  );

  const [quickAction, setQuickAction] = React.useState<QuickActionState | null>(
    null,
  );
  const [publishAllBatches, setPublishAllBatches] = React.useState(true);
  const [actionError, setActionError] = React.useState<unknown>(null);
  const [isMutating, setIsMutating] = React.useState(false);

  // Debounce search input
  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  // Fetch paginated auction list
  React.useEffect(() => {
    const controller = new AbortController();
    const { sort_by, sort_dir } = parseSortKey(sortKey);

    auctionsApi
      .list(
        {
          page,
          per_page: 20,
          status: statusFilter,
          access_scope: scopeFilter,
          search: debouncedSearch || undefined,
          sort_by,
          sort_dir,
        },
        controller.signal,
      )
      .then((res) => {
        setAuctions(res.data);
        setPagination(res.pagination);
        setListError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setListError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsLoadingList(false);
        }
      });

    return () => controller.abort();
  }, [page, statusFilter, scopeFilter, debouncedSearch, sortKey, reloadTick]);

  // Fetch live counts for status tabs
  React.useEffect(() => {
    const controller = new AbortController();
    auctionsApi
      .summary(controller.signal)
      .then((res) => {
        setStats(res.data.stats);
      })
      .catch(() => {
        // Non-blocking tab counters
      });
    return () => controller.abort();
  }, [reloadTick]);

  function refreshAll() {
    setIsLoadingList(true);
    setReloadTick((t) => t + 1);
  }

  function clearFilters() {
    setSearchInput("");
    setDebouncedSearch("");
    setStatusFilter("");
    setScopeFilter("");
    setSortKey("created_at:desc");
    setPage(1);
    setIsLoadingList(true);
  }

  const hasActiveFilters = Boolean(
    searchInput.trim() || statusFilter || scopeFilter,
  );

  function buildRowMenuItems(auction: AuctionRecord): DropdownMenuItem[] {
    const items: DropdownMenuItem[] = [
      {
        id: "inspect",
        label: "Inspect & Manage Batches",
        icon: <Eye className="h-4 w-4" />,
        onSelect: () => setInspectAuctionId(auction.id),
      },
    ];

    if (auction.status !== "archived") {
      items.push({
        id: "edit",
        label: "Edit Details",
        icon: <Edit3 className="h-4 w-4" />,
        onSelect: () => setEditingAuction(auction),
      });
    }

    if (auction.status === "draft") {
      items.push({
        id: "publish",
        label: "Publish Auction",
        icon: <Rocket className="h-4 w-4" />,
        dividerBefore: true,
        onSelect: () => {
          setActionError(null);
          setPublishAllBatches(true);
          setQuickAction({ action: "publish", auction });
        },
      });
      items.push({
        id: "archive",
        label: "Archive Draft",
        icon: <Archive className="h-4 w-4" />,
        onSelect: () => {
          setActionError(null);
          setQuickAction({ action: "archive", auction });
        },
      });
      if (auction.item_count === 0 && auction.bid_count === 0) {
        items.push({
          id: "delete",
          label: "Delete Empty Draft",
          icon: <Trash2 className="h-4 w-4" />,
          destructive: true,
          dividerBefore: true,
          onSelect: () => {
            setActionError(null);
            setQuickAction({ action: "delete", auction });
          },
        });
      }
    } else if (auction.status === "published") {
      items.push({
        id: "close",
        label: "Close Auction & Lock Bids",
        icon: <Lock className="h-4 w-4" />,
        destructive: true,
        dividerBefore: true,
        onSelect: () => {
          setActionError(null);
          setQuickAction({ action: "close", auction });
        },
      });
    } else if (auction.status === "closed") {
      items.push({
        id: "archive",
        label: "Archive Auction",
        icon: <Archive className="h-4 w-4" />,
        dividerBefore: true,
        onSelect: () => {
          setActionError(null);
          setQuickAction({ action: "archive", auction });
        },
      });
    }

    return items;
  }

  async function handleConfirmQuickAction() {
    if (!quickAction) return;
    setActionError(null);
    setIsMutating(true);
    const { action, auction } = quickAction;
    try {
      if (action === "publish") {
        const res = await auctionsApi.publish(auction.id, {
          publish_all_batches: publishAllBatches,
        });
        toast({
          variant: "success",
          title: "Auction published",
          description: res.data.message,
        });
      } else if (action === "close") {
        const res = await auctionsApi.close(auction.id);
        toast({
          variant: "success",
          title: "Auction closed",
          description: res.data.message,
        });
      } else if (action === "archive") {
        const res = await auctionsApi.archive(auction.id);
        toast({
          variant: "info",
          title: "Auction archived",
          description: res.data.message,
        });
      } else if (action === "delete") {
        await auctionsApi.delete(auction.id);
        toast({
          variant: "success",
          title: "Draft auction deleted",
          description: `"${auction.title}" has been permanently removed.`,
        });
      }
      setQuickAction(null);
      refreshAll();
    } catch (err) {
      setActionError(err);
      toast({
        variant: "destructive",
        title: "Lifecycle action failed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsMutating(false);
    }
  }

  const restrictedMissingCustomers = Boolean(
    quickAction?.action === "publish" &&
      quickAction.auction.access_scope === "selected_customers" &&
      quickAction.auction.selected_customer_count === 0,
  );

  return (
    <div className="space-y-6">
      <PageHeader
        title="Auction Management"
        description="Create Verizon auction events, organize daily intake batches, configure customer publication controls, and manage the full auction lifecycle."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              leftIcon={<RefreshCw className="h-4 w-4" />}
              onClick={refreshAll}
            >
              Refresh
            </Button>
            <Button
              type="button"
              size="sm"
              leftIcon={<Plus className="h-4 w-4" />}
              onClick={() => {
                setEditingAuction(null);
                setCreateOpen(true);
              }}
            >
              New Auction
            </Button>
          </div>
        }
      />

      {/* Status Lifecycle Tabs */}
      <Tabs
        variant="underline"
        value={statusFilter}
        onValueChange={(next) => {
          setStatusFilter(next as AuctionStatus | "");
          setPage(1);
          setIsLoadingList(true);
        }}
        options={[
          {
            value: "",
            label: "All",
            count: stats?.total_auctions,
          },
          {
            value: "draft",
            label: "Draft",
            count: stats?.draft_auctions,
          },
          {
            value: "published",
            label: "Published",
            count: stats?.published_auctions,
          },
          {
            value: "closed",
            label: "Closed",
            count: stats?.closed_auctions,
          },
          {
            value: "archived",
            label: "Archived",
            count: stats?.archived_auctions,
          },
        ]}
      />

      {listError ? <ApiErrorBanner error={listError} /> : null}

      <DataTableShell
        isLoading={isLoadingList}
        isEmpty={auctions.length === 0}
        pagination={pagination}
        onPageChange={(nextPage) => {
          setPage(nextPage);
          setIsLoadingList(true);
        }}
        emptyTitle={
          hasActiveFilters
            ? "No matching auctions found"
            : "No auction events yet"
        }
        emptyDescription={
          hasActiveFilters
            ? "Try broadening your search query or clearing status and visibility filters."
            : "Create your first draft Verizon auction to begin organizing daily intake batches."
        }
        emptyAction={
          hasActiveFilters ? (
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={clearFilters}
            >
              Clear Filters
            </Button>
          ) : (
            <Button
              type="button"
              size="sm"
              leftIcon={<Plus className="h-4 w-4" />}
              onClick={() => {
                setEditingAuction(null);
                setCreateOpen(true);
              }}
            >
              Create Draft Auction
            </Button>
          )
        }
        toolbar={
          <div className="flex w-full flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
            <div className="relative w-full lg:max-w-sm">
              <Input
                value={searchInput}
                sanitizer="search"
                maxLength={120}
                clearable
                placeholder="Search title, reference code, description…"
                leftAddon={
                  <Search className="h-4 w-4 text-muted-foreground" />
                }
                onValueChange={setSearchInput}
              />
            </div>

            <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
              <div className="w-full sm:w-52">
                <Select
                  value={scopeFilter}
                  options={SCOPE_FILTER_OPTIONS}
                  onValueChange={(next) => {
                    setScopeFilter(next as AuctionAccessScope | "");
                    setPage(1);
                    setIsLoadingList(true);
                  }}
                  ariaLabel="Filter by visibility scope"
                />
              </div>

              <div className="w-full sm:w-48">
                <Select
                  value={sortKey}
                  options={SORT_OPTIONS}
                  onValueChange={(next) => {
                    setSortKey(next as SortKey);
                    setPage(1);
                    setIsLoadingList(true);
                  }}
                  ariaLabel="Sort auctions"
                />
              </div>

              {hasActiveFilters ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={clearFilters}
                >
                  Reset
                </Button>
              ) : null}
            </div>
          </div>
        }
      >
        {/* Desktop Table */}
        <div className="hidden md:block">
          <table className="w-full text-left text-sm">
            <thead>
              <tr className="bg-muted text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                <th className="px-4 py-3">Auction</th>
                <th className="px-4 py-3">Status</th>
                <th className="px-4 py-3">Visibility</th>
                <th className="px-4 py-3">Schedule</th>
                <th className="px-4 py-3 text-right">Batches / Items</th>
                <th className="px-4 py-3 text-right">Bids</th>
                <th className="px-4 py-3 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="space-y-1">
              {auctions.map((auction, idx) => {
                const countdown =
                  auction.status === "published" && auction.closes_at
                    ? formatClosingCountdown(auction.closes_at)
                    : null;
                return (
                  <tr
                    key={auction.id}
                    className={
                      idx % 2 === 0
                        ? "bg-card transition-colors hover:bg-secondary"
                        : "bg-muted transition-colors hover:bg-secondary"
                    }
                  >
                    <td className="max-w-xs px-4 py-3.5 align-top">
                      <button
                        type="button"
                        onClick={() => setInspectAuctionId(auction.id)}
                        className="block text-left"
                      >
                        <p className="font-semibold text-foreground hover:text-primary">
                          {auction.title}
                        </p>
                        <div className="mt-1 flex flex-wrap items-center gap-1.5">
                          {auction.reference_code ? (
                            <span className="bg-secondary px-1.5 py-0.5 font-mono text-[11px] text-muted-foreground">
                              {auction.reference_code}
                            </span>
                          ) : null}
                          {countdown ? (
                            <span
                              className={
                                countdown.urgent
                                  ? "text-[11px] font-medium text-warning"
                                  : "text-[11px] text-muted-foreground"
                              }
                            >
                              {countdown.label}
                            </span>
                          ) : null}
                        </div>
                      </button>
                    </td>

                    <td className="px-4 py-3.5 align-top">
                      <Badge variant={auctionStatusVariant(auction.status)} dot>
                        {auctionStatusLabel(auction.status)}
                      </Badge>
                    </td>

                    <td className="px-4 py-3.5 align-top">
                      <div className="inline-flex items-center gap-1.5 text-xs text-foreground">
                        {auction.access_scope === "selected_customers" ? (
                          <Lock className="h-3.5 w-3.5 text-muted-foreground" />
                        ) : (
                          <Globe className="h-3.5 w-3.5 text-muted-foreground" />
                        )}
                        <span>{accessScopeLabel(auction.access_scope)}</span>
                      </div>
                      {auction.access_scope === "selected_customers" ? (
                        <p className="mt-0.5 text-[11px] tabular-nums text-muted-foreground">
                          {auction.selected_customer_count} assigned
                        </p>
                      ) : null}
                    </td>

                    <td className="px-4 py-3.5 align-top text-xs tabular-nums">
                      <p className="text-foreground">
                        Closes:{" "}
                        {auction.closes_at
                          ? formatAuctionDateCompact(auction.closes_at)
                          : "Unscheduled"}
                      </p>
                      <p className="mt-0.5 text-muted-foreground">
                        {auction.timezone}
                      </p>
                    </td>

                    <td className="px-4 py-3.5 text-right align-top text-xs tabular-nums">
                      <p className="font-medium text-foreground">
                        {auction.batch_count} batch
                        {auction.batch_count === 1 ? "" : "es"}
                      </p>
                      <p className="mt-0.5 text-muted-foreground">
                        {auction.published_item_count.toLocaleString()} /{" "}
                        {auction.item_count.toLocaleString()} items live
                      </p>
                    </td>

                    <td className="px-4 py-3.5 text-right align-top font-medium tabular-nums">
                      {auction.bid_count.toLocaleString()}
                    </td>

                    <td className="px-4 py-3.5 text-right align-top">
                      <div className="inline-flex items-center justify-end gap-1">
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          onClick={() => setInspectAuctionId(auction.id)}
                        >
                          Manage
                        </Button>
                        <DropdownMenu
                          align="right"
                          label="Auction actions"
                          items={buildRowMenuItems(auction)}
                          trigger={
                            <button
                              type="button"
                              aria-label={`Actions for ${auction.title}`}
                              className="flex h-9 w-9 items-center justify-center bg-secondary text-foreground transition-colors hover:bg-accent"
                            >
                              <MoreHorizontal className="h-4 w-4" />
                            </button>
                          }
                        />
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>

        {/* Mobile Stacked List */}
        <div className="space-y-2 px-4 md:hidden">
          {auctions.map((auction) => {
            const countdown =
              auction.status === "published" && auction.closes_at
                ? formatClosingCountdown(auction.closes_at)
                : null;
            return (
              <div key={auction.id} className="space-y-3 bg-muted p-4">
                <div className="flex items-start justify-between gap-3">
                  <button
                    type="button"
                    onClick={() => setInspectAuctionId(auction.id)}
                    className="min-w-0 flex-1 text-left"
                  >
                    <p className="font-semibold text-foreground">
                      {auction.title}
                    </p>
                    <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                      <Badge variant={auctionStatusVariant(auction.status)} dot>
                        {auctionStatusLabel(auction.status)}
                      </Badge>
                      {auction.reference_code ? (
                        <span className="bg-secondary px-1.5 py-0.5 font-mono text-[11px] text-muted-foreground">
                          {auction.reference_code}
                        </span>
                      ) : null}
                      {countdown ? (
                        <Badge
                          variant={countdown.urgent ? "warning" : "secondary"}
                        >
                          {countdown.label}
                        </Badge>
                      ) : null}
                    </div>
                  </button>

                  <DropdownMenu
                    align="right"
                    label="Auction actions"
                    items={buildRowMenuItems(auction)}
                    trigger={
                      <button
                        type="button"
                        aria-label={`Actions for ${auction.title}`}
                        className="flex h-10 w-10 shrink-0 items-center justify-center bg-secondary text-foreground"
                      >
                        <MoreHorizontal className="h-4 w-4" />
                      </button>
                    }
                  />
                </div>

                <div className="grid grid-cols-3 gap-2 bg-card p-2.5 text-center text-xs tabular-nums">
                  <div>
                    <p className="text-[10px] uppercase text-muted-foreground">
                      Batches
                    </p>
                    <p className="mt-0.5 font-semibold">{auction.batch_count}</p>
                  </div>
                  <div>
                    <p className="text-[10px] uppercase text-muted-foreground">
                      Items
                    </p>
                    <p className="mt-0.5 font-semibold">
                      {auction.item_count.toLocaleString()}
                    </p>
                  </div>
                  <div>
                    <p className="text-[10px] uppercase text-muted-foreground">
                      Bids
                    </p>
                    <p className="mt-0.5 font-semibold">
                      {auction.bid_count.toLocaleString()}
                    </p>
                  </div>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                  <span className="inline-flex items-center gap-1">
                    {auction.access_scope === "selected_customers" ? (
                      <Lock className="h-3 w-3" />
                    ) : (
                      <Globe className="h-3 w-3" />
                    )}
                    {accessScopeLabel(auction.access_scope)}
                    {auction.access_scope === "selected_customers"
                      ? ` (${auction.selected_customer_count})`
                      : ""}
                  </span>
                  <span className="tabular-nums">
                    {auction.closes_at
                      ? `Closes ${formatAuctionDateCompact(auction.closes_at)}`
                      : auction.timezone}
                  </span>
                </div>

                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  className="w-full"
                  leftIcon={<Layers className="h-3.5 w-3.5" />}
                  onClick={() => setInspectAuctionId(auction.id)}
                >
                  Open Auction &amp; Batches
                </Button>
              </div>
            );
          })}
        </div>
      </DataTableShell>

      <AuctionFormDialog
        open={createOpen || Boolean(editingAuction)}
        onOpenChange={(next) => {
          if (!next) {
            setCreateOpen(false);
            setEditingAuction(null);
          }
        }}
        auction={editingAuction}
        onSaved={(saved) => {
          refreshAll();
          setInspectAuctionId(saved.id);
        }}
      />

      <AuctionDetailSheet
        auctionId={inspectAuctionId}
        open={Boolean(inspectAuctionId)}
        onOpenChange={(next) => {
          if (!next) setInspectAuctionId(null);
        }}
        onEdit={(detail) => setEditingAuction(detail)}
        onMutated={refreshAll}
      />

      {/* Row Quick Lifecycle Confirmation Dialog */}
      <Dialog
        open={Boolean(quickAction)}
        onOpenChange={(next) => {
          if (!next && !isMutating) setQuickAction(null);
        }}
        title={
          quickAction?.action === "publish"
            ? "Publish Auction"
            : quickAction?.action === "close"
              ? "Close Auction & Lock Bids"
              : quickAction?.action === "archive"
                ? "Archive Auction"
                : "Delete Empty Draft Auction"
        }
        description={
          quickAction ? `Auction: ${quickAction.auction.title}` : undefined
        }
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isMutating}
              onClick={() => setQuickAction(null)}
            >
              Cancel
            </Button>
            {restrictedMissingCustomers && quickAction ? (
              <Button
                type="button"
                onClick={() => {
                  const id = quickAction.auction.id;
                  setQuickAction(null);
                  setInspectAuctionId(id);
                }}
              >
                Open Publication &amp; Access
              </Button>
            ) : (
              <Button
                type="button"
                variant={
                  quickAction?.action === "close" ||
                  quickAction?.action === "delete"
                    ? "destructive"
                    : "default"
                }
                isLoading={isMutating}
                onClick={handleConfirmQuickAction}
              >
                {quickAction?.action === "publish"
                  ? "Publish Now"
                  : quickAction?.action === "close"
                    ? "Close Auction"
                    : quickAction?.action === "archive"
                      ? "Archive Permanently"
                      : "Delete Draft"}
              </Button>
            )}
          </>
        }
      >
        <div className="space-y-4">
          {actionError ? <ApiErrorBanner error={actionError} /> : null}

          {quickAction?.action === "publish" ? (
            <>
              {restrictedMissingCustomers ? (
                <Alert variant="destructive">
                  <AlertTitle>Assign at least one customer first</AlertTitle>
                  <AlertDescription>
                    This restricted auction has 0 assigned customers. Open
                    Publication &amp; Access to assign customers or switch
                    visibility to All Active Customers.
                  </AlertDescription>
                </Alert>
              ) : null}
              {quickAction.auction.item_count === 0 ? (
                <Alert variant="warning">
                  <AlertTitle>0 inventory items attached</AlertTitle>
                  <AlertDescription>
                    You can publish this auction now and publish daily intake
                    batches later as spreadsheets are uploaded.
                  </AlertDescription>
                </Alert>
              ) : null}
              {!restrictedMissingCustomers ? (
                <Checkbox
                  checked={publishAllBatches}
                  onCheckedChange={setPublishAllBatches}
                  label="Publish all open batches and draft items immediately"
                  description={`${quickAction.auction.batch_count} batch(es) and ${quickAction.auction.item_count.toLocaleString()} item(s) currently attached.`}
                />
              ) : null}
            </>
          ) : null}

          {quickAction?.action === "close" ? (
            <Alert variant="warning">
              <AlertTitle>Closing stops all bidding and locks bids</AlertTitle>
              <AlertDescription>
                All open batches and published items will be closed, and every
                submitted or revised customer bid will be locked atomically.
              </AlertDescription>
            </Alert>
          ) : null}

          {quickAction?.action === "archive" ? (
            <Alert variant="info">
              <AlertTitle>Permanent read-only archive</AlertTitle>
              <AlertDescription>
                Archiving locks this auction and all its batches as immutable
                historical records.
              </AlertDescription>
            </Alert>
          ) : null}

          {quickAction?.action === "delete" ? (
            <Alert variant="destructive">
              <AlertTitle>Delete unused draft</AlertTitle>
              <AlertDescription>
                This empty draft auction will be permanently removed while
                preserving the audit trail.
              </AlertDescription>
            </Alert>
          ) : null}
        </div>
      </Dialog>
    </div>
  );
}

export default function AdminAuctionsPage() {
  return (
    <React.Suspense fallback={<PageSkeleton variant="table" />}>
      <AdminAuctionsContent />
    </React.Suspense>
  );
}
