"use client";

import * as React from "react";
import { useSearchParams } from "next/navigation";
import {
  Eye,
  Package,
  RefreshCw,
  Search,
  SlidersHorizontal,
} from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { Select } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { auctionsApi } from "@/lib/auctions";
import { inventoryApi, type ListInventoryQuery } from "@/lib/inventory";
import type { PaginationMeta } from "@/types/api";
import type {
  AuctionRecord,
  InventoryFacets,
  InventoryItemDetail,
  InventoryItemRecord,
  ItemAvailabilityStatus,
} from "@/types/domain";

type InventorySortKey =
  | "source_row_number:asc"
  | "source_item_id:asc"
  | "model:asc"
  | "grade:asc"
  | "reference_price:asc"
  | "reference_price:desc"
  | "quantity:desc";

const SORT_OPTIONS: { value: InventorySortKey; label: string }[] = [
  { value: "source_row_number:asc", label: "Sheet order" },
  { value: "source_item_id:asc", label: "Item ID (A–Z)" },
  { value: "model:asc", label: "Model (A–Z)" },
  { value: "grade:asc", label: "Grade (A–Z)" },
  { value: "reference_price:asc", label: "Reference Price (Low–High)" },
  { value: "reference_price:desc", label: "Reference Price (High–Low)" },
  { value: "quantity:desc", label: "Quantity (High–Low)" },
];

function parseSort(
  key: InventorySortKey,
): Pick<ListInventoryQuery, "sort_by" | "sort_dir"> {
  const [sort_by, sort_dir] = key.split(":") as [
    ListInventoryQuery["sort_by"],
    ListInventoryQuery["sort_dir"],
  ];
  return { sort_by, sort_dir };
}

function itemStatusVariant(status: ItemAvailabilityStatus) {
  switch (status) {
    case "published":
      return "success" as const;
    case "closed":
      return "info" as const;
    case "draft":
      return "warning" as const;
    case "unavailable":
      return "secondary" as const;
  }
}

function CustomerItemsContent() {
  const searchParams = useSearchParams();
  const initialAuctionId = searchParams.get("auction_id") ?? "";

  const [auctions, setAuctions] = React.useState<AuctionRecord[] | null>(null);
  const [selectedAuctionId, setSelectedAuctionId] =
    React.useState(initialAuctionId);

  const [facets, setFacets] = React.useState<InventoryFacets | null>(null);
  const [items, setItems] = React.useState<InventoryItemRecord[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);

  const [page, setPage] = React.useState(1);
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [batchFilter, setBatchFilter] = React.useState("");
  const [gradeFilter, setGradeFilter] = React.useState("");
  const [categoryFilter, setCategoryFilter] = React.useState("");
  const [conditionFilter, setConditionFilter] = React.useState("");
  const [sortKey, setSortKey] = React.useState<InventorySortKey>(
    "source_row_number:asc",
  );
  const [reloadTick, setReloadTick] = React.useState(0);

  const [isLoadingItems, setIsLoadingItems] = React.useState(false);
  const [loadError, setLoadError] = React.useState<unknown>(null);

  // Item Detail Sheet
  const [inspectItemId, setInspectItemId] = React.useState<string | null>(null);
  const [inspectDetail, setInspectDetail] =
    React.useState<InventoryItemDetail | null>(null);
  const [inspectError, setInspectError] = React.useState<unknown>(null);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 240);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  // Load authorized auctions
  React.useEffect(() => {
    const controller = new AbortController();
    auctionsApi
      .list({ per_page: 50, sort_by: "published_at", sort_dir: "desc" }, controller.signal)
      .then((res) => {
        setAuctions(res.data);
        setSelectedAuctionId((prev) =>
          prev && res.data.some((a) => a.id === prev)
            ? prev
            : (res.data[0]?.id ?? ""),
        );
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setAuctions([]);
        setLoadError(err);
      });
    return () => controller.abort();
  }, []);

  // Load facets when selected auction changes
  React.useEffect(() => {
    if (!selectedAuctionId) return;
    const controller = new AbortController();
    inventoryApi
      .facets(selectedAuctionId, controller.signal)
      .then((res) => setFacets(res.data))
      .catch(() => {
        if (!controller.signal.aborted) setFacets(null);
      });
    return () => controller.abort();
  }, [selectedAuctionId, reloadTick]);

  // Load paginated items for selected auction
  React.useEffect(() => {
    if (!selectedAuctionId) return;
    const controller = new AbortController();
    const { sort_by, sort_dir } = parseSort(sortKey);

    inventoryApi
      .listByAuction(
        selectedAuctionId,
        {
          page,
          per_page: 25,
          search: debouncedSearch || undefined,
          auction_batch_id: batchFilter || undefined,
          grade: gradeFilter || undefined,
          category: categoryFilter || undefined,
          condition: conditionFilter || undefined,
          sort_by,
          sort_dir,
        },
        controller.signal,
      )
      .then((res) => {
        setItems(res.data);
        setPagination(res.pagination);
        setLoadError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setLoadError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsLoadingItems(false);
        }
      });

    return () => controller.abort();
  }, [
    selectedAuctionId,
    page,
    debouncedSearch,
    batchFilter,
    gradeFilter,
    categoryFilter,
    conditionFilter,
    sortKey,
    reloadTick,
  ]);

  // Load single item detail when sheet opens
  React.useEffect(() => {
    if (!inspectItemId) return;
    const controller = new AbortController();
    inventoryApi
      .get(inspectItemId, controller.signal)
      .then((res) => {
        setInspectDetail(res.data);
        setInspectError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setInspectError(err);
      });
    return () => controller.abort();
  }, [inspectItemId]);

  const isLoadingAuctions = auctions === null;
  const hasFilters = Boolean(
    searchInput.trim() ||
      batchFilter ||
      gradeFilter ||
      categoryFilter ||
      conditionFilter,
  );

  function clearFilters() {
    setSearchInput("");
    setDebouncedSearch("");
    setBatchFilter("");
    setGradeFilter("");
    setCategoryFilter("");
    setConditionFilter("");
    setPage(1);
    setIsLoadingItems(true);
  }

  const currentDetail =
    inspectDetail && inspectDetail.id === inspectItemId ? inspectDetail : null;
  const isInspectLoading =
    Boolean(inspectItemId) && !currentDetail && !inspectError;

  return (
    <div className="space-y-6">
      <PageHeader
        title="Auction Inventory"
        description="Search, filter by grade, category, condition, or daily batch, and inspect full specifications for published auction inventory."
        actions={
          <Button
            type="button"
            variant="ghost"
            size="sm"
            leftIcon={<RefreshCw className="h-4 w-4" />}
            onClick={() => {
              setIsLoadingItems(true);
              setReloadTick((t) => t + 1);
            }}
          >
            Refresh
          </Button>
        }
      />

      {loadError ? <ApiErrorBanner error={loadError} /> : null}

      <SmoothReveal
        isLoading={isLoadingAuctions}
        skeleton={<PageSkeleton variant="table" />}
      >
        {auctions && auctions.length === 0 ? (
          <EmptyState
            icon={<Package className="h-5 w-5 text-muted-foreground" />}
            title="No published auction inventory yet"
            description="Once administrators publish auctions and upload inventory sheets for your account, items will appear here for searching and bidding."
          />
        ) : (
          <div className="space-y-5">
            {/* Auction Selector Bar */}
            <div className="flex flex-col gap-3 bg-muted p-4 sm:flex-row sm:items-center sm:justify-between">
              <div className="w-full sm:max-w-md">
                <Select
                  value={selectedAuctionId}
                  options={(auctions ?? []).map((a) => ({
                    value: a.id,
                    label: a.title,
                    description: `${a.status === "published" ? "Open" : "Closed"} · ${a.published_item_count.toLocaleString()} live items`,
                  }))}
                  onValueChange={(next) => {
                    setSelectedAuctionId(next);
                    setBatchFilter("");
                    setGradeFilter("");
                    setCategoryFilter("");
                    setConditionFilter("");
                    setPage(1);
                    setIsLoadingItems(true);
                  }}
                  ariaLabel="Select auction event"
                />
              </div>

              <div className="flex items-center gap-2 text-xs text-muted-foreground tabular-nums">
                <SlidersHorizontal className="h-3.5 w-3.5" />
                <span>
                  {pagination
                    ? `${pagination.total.toLocaleString()} matching item(s)`
                    : "Loading items…"}
                </span>
              </div>
            </div>

            <DataTableShell
              isLoading={isLoadingItems}
              isEmpty={items.length === 0}
              pagination={pagination}
              onPageChange={(nextPage) => {
                setPage(nextPage);
                setIsLoadingItems(true);
              }}
              emptyTitle={
                hasFilters
                  ? "No items match your filters"
                  : "No inventory items published in this auction yet"
              }
              emptyDescription={
                hasFilters
                  ? "Try clearing one or more filters or broadening your search term."
                  : "Check back shortly as daily inventory batches are published."
              }
              emptyAction={
                hasFilters ? (
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={clearFilters}
                  >
                    Clear Filters
                  </Button>
                ) : undefined
              }
              toolbar={
                <div className="flex w-full flex-col gap-3">
                  <div className="flex flex-col gap-2 lg:flex-row lg:items-center lg:justify-between">
                    <div className="w-full lg:max-w-sm">
                      <Input
                        value={searchInput}
                        sanitizer="search"
                        maxLength={120}
                        clearable
                        placeholder="Search Item ID, model, description…"
                        leftAddon={
                          <Search className="h-4 w-4 text-muted-foreground" />
                        }
                        onValueChange={setSearchInput}
                      />
                    </div>

                    <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:flex lg:flex-wrap lg:items-center">
                      {facets && facets.batches.length > 0 ? (
                        <div className="lg:w-44">
                          <Select
                            value={batchFilter}
                            options={[
                              { value: "", label: "All batches" },
                              ...facets.batches.map((b) => ({
                                value: b.id,
                                label: `${b.batch_name} (${b.item_count})`,
                              })),
                            ]}
                            onValueChange={(next) => {
                              setBatchFilter(next);
                              setPage(1);
                              setIsLoadingItems(true);
                            }}
                            ariaLabel="Filter by batch"
                          />
                        </div>
                      ) : null}

                      {facets && facets.grades.length > 0 ? (
                        <div className="lg:w-36">
                          <Select
                            value={gradeFilter}
                            options={[
                              { value: "", label: "All grades" },
                              ...facets.grades.map((g) => ({
                                value: g,
                                label: `Grade ${g}`,
                              })),
                            ]}
                            onValueChange={(next) => {
                              setGradeFilter(next);
                              setPage(1);
                              setIsLoadingItems(true);
                            }}
                            ariaLabel="Filter by grade"
                          />
                        </div>
                      ) : null}

                      {facets && facets.categories.length > 0 ? (
                        <div className="lg:w-40">
                          <Select
                            value={categoryFilter}
                            options={[
                              { value: "", label: "All categories" },
                              ...facets.categories.map((c) => ({
                                value: c,
                                label: c,
                              })),
                            ]}
                            onValueChange={(next) => {
                              setCategoryFilter(next);
                              setPage(1);
                              setIsLoadingItems(true);
                            }}
                            ariaLabel="Filter by category"
                          />
                        </div>
                      ) : null}

                      {facets && facets.conditions.length > 0 ? (
                        <div className="lg:w-40">
                          <Select
                            value={conditionFilter}
                            options={[
                              { value: "", label: "All conditions" },
                              ...facets.conditions.map((c) => ({
                                value: c,
                                label: c,
                              })),
                            ]}
                            onValueChange={(next) => {
                              setConditionFilter(next);
                              setPage(1);
                              setIsLoadingItems(true);
                            }}
                            ariaLabel="Filter by condition"
                          />
                        </div>
                      ) : null}

                      <div className="col-span-2 sm:col-span-1 lg:w-48">
                        <Select
                          value={sortKey}
                          options={SORT_OPTIONS}
                          onValueChange={(next) => {
                            setSortKey(next as InventorySortKey);
                            setPage(1);
                            setIsLoadingItems(true);
                          }}
                          ariaLabel="Sort inventory items"
                        />
                      </div>

                      {hasFilters ? (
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
                </div>
              }
            >
              {/* Desktop Table */}
              <div className="hidden md:block">
                <table className="w-full text-left text-sm">
                  <thead>
                    <tr className="bg-muted text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                      <th className="px-4 py-3">Item ID</th>
                      <th className="px-4 py-3">Model &amp; Description</th>
                      <th className="px-4 py-3">Category</th>
                      <th className="px-4 py-3">Grade / Condition</th>
                      <th className="px-4 py-3">Batch</th>
                      <th className="px-4 py-3 text-right">Qty</th>
                      <th className="px-4 py-3 text-right">Ref Price</th>
                      <th className="px-4 py-3 text-right">Inspect</th>
                    </tr>
                  </thead>
                  <tbody>
                    {items.map((item, idx) => (
                      <tr
                        key={item.id}
                        className={
                          idx % 2 === 0
                            ? "bg-card transition-colors hover:bg-secondary"
                            : "bg-muted transition-colors hover:bg-secondary"
                        }
                      >
                        <td className="px-4 py-3.5 align-top font-mono text-xs font-semibold text-foreground">
                          <button
                            type="button"
                            onClick={() => {
                              setInspectError(null);
                              setInspectItemId(item.id);
                            }}
                            className="text-left hover:text-primary"
                          >
                            {item.source_item_id}
                          </button>
                          <div className="mt-1">
                            <Badge
                              variant={itemStatusVariant(
                                item.availability_status,
                              )}
                              dot
                            >
                              {item.availability_status}
                            </Badge>
                          </div>
                        </td>
                        <td className="max-w-xs px-4 py-3.5 align-top">
                          <p className="font-medium text-foreground">
                            {item.model ?? "Unnamed item"}
                          </p>
                          {item.description ? (
                            <p className="mt-0.5 line-clamp-2 text-xs text-muted-foreground">
                              {item.description}
                            </p>
                          ) : null}
                        </td>
                        <td className="px-4 py-3.5 align-top text-xs text-foreground">
                          {item.category ?? "—"}
                        </td>
                        <td className="px-4 py-3.5 align-top text-xs">
                          <div className="flex flex-wrap items-center gap-1.5">
                            {item.grade ? (
                              <Badge variant="outline">Grade {item.grade}</Badge>
                            ) : null}
                            {item.condition ? (
                              <span className="text-muted-foreground">
                                {item.condition}
                              </span>
                            ) : null}
                            {!item.grade && !item.condition ? "—" : null}
                          </div>
                        </td>
                        <td className="px-4 py-3.5 align-top text-xs text-muted-foreground">
                          {item.batch_name}
                        </td>
                        <td className="px-4 py-3.5 text-right align-top font-medium tabular-nums">
                          {item.quantity.toLocaleString()}
                        </td>
                        <td className="px-4 py-3.5 text-right align-top font-mono text-xs tabular-nums">
                          {item.reference_price
                            ? `$${item.reference_price}`
                            : "—"}
                        </td>
                        <td className="px-4 py-3.5 text-right align-top">
                          <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            leftIcon={<Eye className="h-3.5 w-3.5" />}
                            onClick={() => {
                              setInspectError(null);
                              setInspectItemId(item.id);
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

              {/* Mobile Cards */}
              <div className="space-y-2 px-4 md:hidden">
                {items.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => {
                      setInspectError(null);
                      setInspectItemId(item.id);
                    }}
                    className="block w-full space-y-2.5 bg-muted p-4 text-left transition-colors hover:bg-secondary"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <p className="font-mono text-xs font-semibold text-primary">
                          {item.source_item_id}
                        </p>
                        <p className="mt-0.5 font-semibold text-foreground">
                          {item.model ?? "Unnamed item"}
                        </p>
                      </div>
                      <Badge
                        variant={itemStatusVariant(item.availability_status)}
                        dot
                      >
                        {item.availability_status}
                      </Badge>
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
                      {item.grade ? (
                        <Badge variant="outline">Grade {item.grade}</Badge>
                      ) : null}
                      {item.category ? <span>{item.category}</span> : null}
                      {item.condition ? <span>· {item.condition}</span> : null}
                    </div>

                    <div className="flex items-center justify-between bg-card px-3 py-2 text-xs tabular-nums">
                      <span>Qty: {item.quantity.toLocaleString()}</span>
                      <span className="font-mono font-medium">
                        {item.reference_price
                          ? `$${item.reference_price}`
                          : "No ref price"}
                      </span>
                    </div>
                  </button>
                ))}
              </div>
            </DataTableShell>
          </div>
        )}
      </SmoothReveal>

      {/* Item Detail Sheet */}
      <Sheet
        open={Boolean(inspectItemId)}
        onOpenChange={(next) => {
          if (!next) setInspectItemId(null);
        }}
        side="right"
        title={currentDetail ? currentDetail.source_item_id : "Item Details"}
        description={
          currentDetail
            ? `${currentDetail.auction_title} · ${currentDetail.batch_name}`
            : undefined
        }
        className="w-[95vw] max-w-xl"
      >
        <SmoothReveal
          isLoading={isInspectLoading}
          skeleton={
            <div className="space-y-4">
              <Skeleton className="h-8 w-40" />
              <Skeleton className="h-24 w-full" />
              <Skeleton className="h-40 w-full" />
            </div>
          }
        >
          {inspectError ? (
            <ApiErrorBanner error={inspectError} />
          ) : currentDetail ? (
            <div className="space-y-5">
              <div className="flex flex-wrap items-center gap-2">
                <Badge
                  variant={itemStatusVariant(currentDetail.availability_status)}
                  dot
                >
                  {currentDetail.availability_status}
                </Badge>
                {currentDetail.grade ? (
                  <Badge variant="outline">Grade {currentDetail.grade}</Badge>
                ) : null}
                <Badge variant="secondary" className="font-mono">
                  Row #{currentDetail.source_row_number}
                </Badge>
              </div>

              <div className="space-y-3 bg-muted p-4">
                <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  Item Specification
                </p>
                <dl className="grid gap-3 text-sm sm:grid-cols-2">
                  <div>
                    <dt className="text-xs text-muted-foreground">Model</dt>
                    <dd className="mt-0.5 font-medium">
                      {currentDetail.model ?? "—"}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-xs text-muted-foreground">Category</dt>
                    <dd className="mt-0.5 font-medium">
                      {currentDetail.category ?? "—"}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-xs text-muted-foreground">Condition</dt>
                    <dd className="mt-0.5 font-medium">
                      {currentDetail.condition ?? "—"}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-xs text-muted-foreground">Quantity</dt>
                    <dd className="mt-0.5 font-medium tabular-nums">
                      {currentDetail.quantity.toLocaleString()}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-xs text-muted-foreground">
                      Reference Price
                    </dt>
                    <dd className="mt-0.5 font-mono font-medium tabular-nums">
                      {currentDetail.reference_price
                        ? `$${currentDetail.reference_price}`
                        : "—"}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-xs text-muted-foreground">
                      Daily Batch
                    </dt>
                    <dd className="mt-0.5 font-medium">
                      {currentDetail.batch_name}
                    </dd>
                  </div>
                </dl>

                {currentDetail.description ? (
                  <div className="pt-2">
                    <p className="text-xs text-muted-foreground">Description</p>
                    <p className="mt-1 whitespace-pre-wrap text-sm leading-relaxed text-foreground">
                      {currentDetail.description}
                    </p>
                  </div>
                ) : null}
              </div>

              {Object.keys(currentDetail.attributes).length > 0 ? (
                <div className="space-y-2.5 bg-muted p-4">
                  <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                    Additional Attributes
                  </p>
                  <dl className="grid gap-2.5 text-xs sm:grid-cols-2">
                    {Object.entries(currentDetail.attributes).map(
                      ([key, val]) => (
                        <div key={key} className="bg-card p-2.5">
                          <dt className="text-[11px] text-muted-foreground">
                            {key}
                          </dt>
                          <dd className="mt-0.5 font-medium text-foreground">
                            {val}
                          </dd>
                        </div>
                      ),
                    )}
                  </dl>
                </div>
              ) : null}
            </div>
          ) : null}
        </SmoothReveal>
      </Sheet>
    </div>
  );
}

export default function CustomerItemsPage() {
  return (
    <React.Suspense fallback={<PageSkeleton variant="table" />}>
      <CustomerItemsContent />
    </React.Suspense>
  );
}
