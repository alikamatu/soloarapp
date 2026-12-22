"use client";

import * as React from "react";
import Link from "next/link";
import {
  ArrowRight,
  Calendar,
  Clock,
  Eye,
  Layers,
  RefreshCw,
  Search,
} from "lucide-react";

import {
  auctionStatusLabel,
  auctionStatusVariant,
  batchStatusLabel,
  batchStatusVariant,
  formatAuctionDateCompact,
  formatAuctionDateTime,
  formatBatchDate,
  formatClosingCountdown,
} from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs } from "@/components/ui/tabs";
import { auctionsApi, type ListAuctionsQuery } from "@/lib/auctions";
import type { PaginationMeta } from "@/types/api";
import type { AuctionDetail, AuctionRecord } from "@/types/domain";

type CustomerStatusTab = "" | "published" | "closed";
type CustomerSortKey = "closes_at:asc" | "published_at:desc" | "title:asc";

const CUSTOMER_SORT_OPTIONS: { value: CustomerSortKey; label: string }[] = [
  { value: "closes_at:asc", label: "Closing soonest" },
  { value: "published_at:desc", label: "Recently published" },
  { value: "title:asc", label: "Title (A–Z)" },
];

function parseSortKey(
  key: CustomerSortKey,
): Pick<ListAuctionsQuery, "sort_by" | "sort_dir"> {
  const [sort_by, sort_dir] = key.split(":") as [
    ListAuctionsQuery["sort_by"],
    ListAuctionsQuery["sort_dir"],
  ];
  return { sort_by, sort_dir };
}

export default function CustomerAuctionsPage() {
  const [auctions, setAuctions] = React.useState<AuctionRecord[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [page, setPage] = React.useState(1);
  const [statusTab, setStatusTab] = React.useState<CustomerStatusTab>("");
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [sortKey, setSortKey] = React.useState<CustomerSortKey>("closes_at:asc");
  const [reloadTick, setReloadTick] = React.useState(0);

  const [isLoading, setIsLoading] = React.useState(true);
  const [error, setError] = React.useState<unknown>(null);

  // Inspection drawer
  const [inspectId, setInspectId] = React.useState<string | null>(null);
  const [inspectDetail, setInspectDetail] = React.useState<AuctionDetail | null>(
    null,
  );
  const [inspectError, setInspectError] = React.useState<unknown>(null);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  React.useEffect(() => {
    const controller = new AbortController();
    const { sort_by, sort_dir } = parseSortKey(sortKey);

    auctionsApi
      .list(
        {
          page,
          per_page: 18,
          status: statusTab,
          search: debouncedSearch || undefined,
          sort_by,
          sort_dir,
        },
        controller.signal,
      )
      .then((res) => {
        setAuctions(res.data);
        setPagination(res.pagination);
        setError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsLoading(false);
        }
      });

    return () => controller.abort();
  }, [page, statusTab, debouncedSearch, sortKey, reloadTick]);

  React.useEffect(() => {
    if (!inspectId) return;
    const controller = new AbortController();

    auctionsApi
      .get(inspectId, controller.signal)
      .then((res) => {
        setInspectDetail(res.data);
        setInspectError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setInspectError(err);
      });

    return () => controller.abort();
  }, [inspectId]);

  const currentDetail =
    inspectDetail && inspectDetail.id === inspectId ? inspectDetail : null;
  const isInspectLoading =
    Boolean(inspectId) && !currentDetail && !inspectError;

  function handleRefresh() {
    setIsLoading(true);
    setReloadTick((t) => t + 1);
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Published Auctions"
        description="Browse live and recently closed Verizon auction events made available to your account."
        actions={
          <Button
            type="button"
            variant="ghost"
            size="sm"
            leftIcon={<RefreshCw className="h-4 w-4" />}
            onClick={handleRefresh}
          >
            Refresh
          </Button>
        }
      />

      {/* Filter Toolbar */}
      <div className="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
        <Tabs
          variant="segmented"
          value={statusTab}
          onValueChange={(next) => {
            setStatusTab(next as CustomerStatusTab);
            setPage(1);
            setIsLoading(true);
          }}
          options={[
            { value: "", label: "All Available" },
            { value: "published", label: "Open for Bidding" },
            { value: "closed", label: "Closed" },
          ]}
        />

        <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
          <div className="w-full sm:w-64">
            <Input
              value={searchInput}
              sanitizer="search"
              maxLength={120}
              clearable
              placeholder="Search auctions or code…"
              leftAddon={
                <Search className="h-4 w-4 text-muted-foreground" />
              }
              onValueChange={setSearchInput}
            />
          </div>
          <div className="w-full sm:w-48">
            <Select
              value={sortKey}
              options={CUSTOMER_SORT_OPTIONS}
              onValueChange={(next) => {
                setSortKey(next as CustomerSortKey);
                setPage(1);
                setIsLoading(true);
              }}
              ariaLabel="Sort auctions"
            />
          </div>
        </div>
      </div>

      {error ? <ApiErrorBanner error={error} /> : null}

      <SmoothReveal
        isLoading={isLoading}
        skeleton={
          <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
            {[1, 2, 3, 4, 5, 6].map((i) => (
              <div key={i} className="space-y-3 bg-muted p-5">
                <Skeleton className="h-5 w-24" />
                <Skeleton className="h-6 w-3/4" />
                <Skeleton className="h-12 w-full" />
                <Skeleton className="h-9 w-full" />
              </div>
            ))}
          </div>
        }
      >
        {auctions.length === 0 ? (
          <EmptyState
            title="No auctions available right now"
            description={
              debouncedSearch || statusTab
                ? "Try clearing your search filter or switching tabs to view all available events."
                : "When administrators publish Verizon auctions for your account, they will appear here immediately."
            }
            action={
              debouncedSearch || statusTab ? (
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    setSearchInput("");
                    setDebouncedSearch("");
                    setStatusTab("");
                    setPage(1);
                    setIsLoading(true);
                  }}
                >
                  Show All Available
                </Button>
              ) : undefined
            }
          />
        ) : (
          <div className="space-y-6">
            <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
              {auctions.map((auction) => {
                const isLive = auction.status === "published";
                const countdown = isLive
                  ? formatClosingCountdown(auction.closes_at)
                  : null;
                return (
                  <div
                    key={auction.id}
                    className="flex flex-col justify-between gap-4 bg-muted p-5 transition-colors hover:bg-secondary"
                  >
                    <div className="space-y-3">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <Badge
                          variant={auctionStatusVariant(auction.status)}
                          dot
                        >
                          {isLive
                            ? "Open for Bidding"
                            : auctionStatusLabel(auction.status)}
                        </Badge>
                        {countdown ? (
                          <Badge
                            variant={countdown.urgent ? "warning" : "outline"}
                          >
                            <Clock className="h-3 w-3" />
                            <span>{countdown.label}</span>
                          </Badge>
                        ) : null}
                      </div>

                      <div>
                        <h2 className="text-base font-semibold tracking-[-0.015em] text-foreground">
                          {auction.title}
                        </h2>
                        {auction.reference_code ? (
                          <p className="mt-1 font-mono text-xs text-muted-foreground">
                            {auction.reference_code}
                          </p>
                        ) : null}
                      </div>

                      {auction.description ? (
                        <p className="line-clamp-3 text-xs leading-relaxed text-muted-foreground">
                          {auction.description}
                        </p>
                      ) : null}

                      <div className="grid grid-cols-2 gap-2 bg-card p-3 text-xs tabular-nums">
                        <div>
                          <p className="text-[10px] uppercase text-muted-foreground">
                            Batches
                          </p>
                          <p className="mt-0.5 font-semibold text-foreground">
                            {isLive
                              ? auction.published_batch_count
                              : auction.batch_count}
                          </p>
                        </div>
                        <div>
                          <p className="text-[10px] uppercase text-muted-foreground">
                            Items
                          </p>
                          <p className="mt-0.5 font-semibold text-foreground">
                            {(isLive
                              ? auction.published_item_count
                              : auction.item_count
                            ).toLocaleString()}
                          </p>
                        </div>
                      </div>

                      <div className="space-y-1 text-xs tabular-nums text-muted-foreground">
                        <p>
                          <span className="text-foreground">Closes:</span>{" "}
                          {auction.closes_at
                            ? formatAuctionDateCompact(auction.closes_at)
                            : "Open schedule"}
                        </p>
                        <p>Timezone: {auction.timezone}</p>
                      </div>
                    </div>

                    <div className="flex flex-col gap-2">
                      <Link
                        href={`/customer/bulk-bidding?auction_id=${auction.id}`}
                        className="block"
                      >
                        <Button
                          type="button"
                          variant={isLive ? "default" : "secondary"}
                          size="sm"
                          className="w-full"
                          rightIcon={<ArrowRight className="h-3.5 w-3.5" />}
                        >
                          {isLive ? "Open Bid Sheets" : "View Bid Sheets"}
                        </Button>
                      </Link>
                      <Link
                        href={`/customer/items?auction_id=${auction.id}`}
                        className="block"
                      >
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          className="w-full"
                        >
                          Browse Inventory
                        </Button>
                      </Link>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="w-full"
                        leftIcon={<Eye className="h-3.5 w-3.5" />}
                        onClick={() => {
                          setInspectError(null);
                          setInspectId(auction.id);
                        }}
                      >
                        Inspect Auction &amp; Batches
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>

            {pagination && pagination.total_pages > 1 ? (
              <div className="flex items-center justify-between pt-2 text-xs text-muted-foreground">
                <span className="tabular-nums">
                  Page{" "}
                  <strong className="text-foreground">{pagination.page}</strong>{" "}
                  of{" "}
                  <strong className="text-foreground">
                    {pagination.total_pages}
                  </strong>
                </span>
                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={pagination.page <= 1}
                    onClick={() => {
                      setPage((p) => Math.max(1, p - 1));
                      setIsLoading(true);
                    }}
                  >
                    Previous
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={pagination.page >= pagination.total_pages}
                    onClick={() => {
                      setPage((p) => p + 1);
                      setIsLoading(true);
                    }}
                  >
                    Next
                  </Button>
                </div>
              </div>
            ) : null}
          </div>
        )}
      </SmoothReveal>

      {/* Customer Read-Only Auction Inspection Drawer */}
      <Sheet
        open={Boolean(inspectId)}
        onOpenChange={(next) => {
          if (!next) setInspectId(null);
        }}
        side="right"
        title={currentDetail ? currentDetail.title : "Auction Details"}
        description={
          currentDetail?.reference_code
            ? `Reference ${currentDetail.reference_code} · ${currentDetail.timezone}`
            : currentDetail?.timezone
        }
        className="w-[95vw] max-w-xl"
      >
        <SmoothReveal
          isLoading={isInspectLoading}
          skeleton={
            <div className="space-y-4">
              <Skeleton className="h-8 w-40" />
              <Skeleton className="h-24 w-full" />
              <Skeleton className="h-32 w-full" />
            </div>
          }
        >
          {inspectError ? (
            <ApiErrorBanner error={inspectError} />
          ) : currentDetail ? (
            <div className="space-y-5">
              <div className="flex flex-wrap items-center gap-2">
                <Badge variant={auctionStatusVariant(currentDetail.status)} dot>
                  {currentDetail.status === "published"
                    ? "Open for Bidding"
                    : auctionStatusLabel(currentDetail.status)}
                </Badge>
                {currentDetail.status === "published" &&
                currentDetail.closes_at ? (
                  <Badge
                    variant={
                      formatClosingCountdown(currentDetail.closes_at).urgent
                        ? "warning"
                        : "outline"
                    }
                  >
                    {formatClosingCountdown(currentDetail.closes_at).label}
                  </Badge>
                ) : null}
              </div>

              {currentDetail.description ? (
                <div className="bg-muted p-4">
                  <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                    Overview
                  </p>
                  <p className="mt-1.5 whitespace-pre-wrap text-sm leading-relaxed text-foreground">
                    {currentDetail.description}
                  </p>
                </div>
              ) : null}

              <div className="space-y-2 bg-muted p-4">
                <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  Event Schedule
                </p>
                <dl className="grid gap-3 text-sm sm:grid-cols-2">
                  <div>
                    <dt className="text-xs text-muted-foreground">Opens At</dt>
                    <dd className="mt-0.5 font-medium tabular-nums">
                      {formatAuctionDateTime(
                        currentDetail.opens_at,
                        currentDetail.timezone,
                      )}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-xs text-muted-foreground">Closes At</dt>
                    <dd className="mt-0.5 font-medium tabular-nums">
                      {formatAuctionDateTime(
                        currentDetail.closes_at,
                        currentDetail.timezone,
                      )}
                    </dd>
                  </div>
                </dl>
              </div>

              <div className="space-y-2.5">
                <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  <Layers className="h-3.5 w-3.5" />
                  <span>Published Batches ({currentDetail.batches.length})</span>
                </div>

                {currentDetail.batches.length === 0 ? (
                  <Alert variant="info">
                    <AlertTitle>Batches pending publication</AlertTitle>
                    <AlertDescription>
                      No inventory batches have been published in this auction
                      yet. Check back shortly as daily intake sheets are
                      released.
                    </AlertDescription>
                  </Alert>
                ) : (
                  <div className="space-y-2">
                    {currentDetail.batches.map((batch) => (
                      <div
                        key={batch.id}
                        className="flex flex-wrap items-center justify-between gap-2 bg-muted px-4 py-3"
                      >
                        <div className="min-w-0">
                          <p className="text-sm font-medium text-foreground">
                            {batch.batch_name}
                          </p>
                          <p className="mt-0.5 inline-flex items-center gap-2 text-xs tabular-nums text-muted-foreground">
                            <span className="inline-flex items-center gap-1">
                              <Calendar className="h-3 w-3" />
                              {formatBatchDate(batch.batch_date)}
                            </span>
                            <span>
                              {batch.published_item_count.toLocaleString()} live
                              items ({batch.item_count.toLocaleString()} total)
                            </span>
                          </p>
                        </div>
                        <Badge variant={batchStatusVariant(batch.status)} dot>
                          {batchStatusLabel(batch.status)}
                        </Badge>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          ) : null}
        </SmoothReveal>
      </Sheet>
    </div>
  );
}
