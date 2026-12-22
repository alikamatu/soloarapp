"use client";

import * as React from "react";
import Link from "next/link";
import {
  ArrowRight,
  Clock,
  FileSpreadsheet,
  Gavel,
  History,
  Layers,
  RefreshCw,
  Trophy,
} from "lucide-react";

import {
  auctionStatusLabel,
  auctionStatusVariant,
  formatAuctionDateCompact,
  formatClosingCountdown,
  formatRelativeTime,
} from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Skeleton } from "@/components/ui/skeleton";
import { useSession } from "@/hooks/use-session";
import { auctionsApi } from "@/lib/auctions";
import { resultsApi } from "@/lib/results";
import type {
  AuctionRecord,
  CustomerBidOutcome,
  CustomerHistoryResponse,
} from "@/types/domain";

function formatUsd(raw: string | number | null | undefined): string {
  if (raw === null || raw === undefined || raw === "") return "$0.00";
  const num = typeof raw === "number" ? raw : Number.parseFloat(raw);
  if (!Number.isFinite(num)) return "$0.00";
  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(num);
}

function outcomeVariant(outcome: CustomerBidOutcome) {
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
      return "Active";
    case "pending":
      return "Pending Results";
    case "not_awarded":
      return "Not Awarded";
    case "withdrawn":
      return "Withdrawn";
  }
}

export default function CustomerDashboardPage() {
  const { user } = useSession();
  const [auctions, setAuctions] = React.useState<AuctionRecord[]>([]);
  const [history, setHistory] = React.useState<CustomerHistoryResponse | null>(
    null,
  );
  const [error, setError] = React.useState<unknown>(null);
  const [reloadTick, setReloadTick] = React.useState(0);
  const [resolvedTick, setResolvedTick] = React.useState(-1);

  React.useEffect(() => {
    const controller = new AbortController();

    Promise.all([
      auctionsApi.list(
        { page: 1, per_page: 6, sort_by: "closes_at", sort_dir: "asc" },
        controller.signal,
      ),
      resultsApi.getMyHistory({ page: 1, per_page: 6 }, controller.signal),
    ])
      .then(([auctionsRes, historyRes]) => {
        setAuctions(auctionsRes.data);
        setHistory(historyRes.data);
        setError(null);
        setResolvedTick(reloadTick);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setError(err);
        setResolvedTick(reloadTick);
      });

    return () => controller.abort();
  }, [reloadTick]);

  const isLoading = resolvedTick !== reloadTick;
  const isInitialLoading = resolvedTick === -1 && !error;
  const openAuctions = React.useMemo(
    () => auctions.filter((a) => a.status === "published"),
    [auctions],
  );
  const summary = history?.summary;

  return (
    <div className="space-y-8">
      <PageHeader
        title={
          user?.full_name
            ? `Welcome back, ${user.full_name.split(" ")[0]}`
            : "Customer Overview"
        }
        description="Track live Verizon auctions open for your account, jump straight into Excel bid sheets, and review your submitted offers and wins."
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
            <Link
              href="/customer/bulk-bidding"
              className="inline-flex min-h-[38px] items-center gap-2 bg-primary px-4 text-sm font-medium text-primary-foreground transition-colors hover:bg-primary-hover"
            >
              <Layers className="h-4 w-4" />
              Open Bid Sheets
            </Link>
          </div>
        }
      />

      <ApiErrorBanner error={error} />

      <SmoothReveal
        isLoading={isInitialLoading}
        skeleton={
          <div className="space-y-6">
            <div className="grid grid-cols-2 gap-2 lg:grid-cols-4">
              {[1, 2, 3, 4].map((i) => (
                <div key={i} className="space-y-2 bg-muted p-4">
                  <Skeleton className="h-3 w-24" />
                  <Skeleton className="h-7 w-20" />
                  <Skeleton className="h-3 w-28" />
                </div>
              ))}
            </div>
            <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
              <div className="space-y-2 lg:col-span-7">
                {[1, 2, 3].map((i) => (
                  <Skeleton key={i} className="h-24 w-full" />
                ))}
              </div>
              <div className="space-y-2 lg:col-span-5">
                {[1, 2, 3].map((i) => (
                  <Skeleton key={i} className="h-20 w-full" />
                ))}
              </div>
            </div>
          </div>
        }
      >
        <div className="space-y-8">
          {/* Personal KPI Strip */}
          <div className="grid grid-cols-2 gap-2 lg:grid-cols-4">
            <Link
              href="/customer/auctions"
              className="bg-muted p-4 transition-colors hover:bg-secondary"
            >
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">Live Auctions</p>
                <Gavel className="h-4 w-4 text-primary" />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {openAuctions.length}
              </p>
              <p className="mt-1 text-[11px] text-muted-foreground">
                Open for bidding right now
              </p>
            </Link>

            <Link
              href="/customer/my-bids"
              className="bg-muted p-4 transition-colors hover:bg-secondary"
            >
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">Active Offers</p>
                <FileSpreadsheet className="h-4 w-4 text-info" />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {(summary?.active_count ?? 0) + (summary?.pending_count ?? 0)}
              </p>
              <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                {formatUsd(summary?.total_active_bid_value)} active &amp;
                pending
              </p>
            </Link>

            <Link
              href="/customer/history?outcome=won"
              className="bg-muted p-4 transition-colors hover:bg-secondary"
            >
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">Won Lots</p>
                <Trophy className="h-4 w-4 text-success" />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums text-success">
                {(summary?.won_count ?? 0).toLocaleString()}
              </p>
              <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                {summary?.win_rate_percent ?? "0.0"}% resolved win rate
              </p>
            </Link>

            <Link
              href="/customer/history"
              className="bg-muted p-4 transition-colors hover:bg-secondary"
            >
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">
                  Total Won Value
                </p>
                <History className="h-4 w-4 text-muted-foreground" />
              </div>
              <p className="mt-1.5 text-2xl font-semibold tracking-[-0.02em] tabular-nums">
                {formatUsd(summary?.total_won_value)}
              </p>
              <p className="mt-1 text-[11px] text-muted-foreground">
                Across {summary?.auctions_participated ?? 0} auction(s)
              </p>
            </Link>
          </div>

          <div className="grid grid-cols-1 gap-8 lg:grid-cols-12">
            {/* Available Verizon Auctions */}
            <section className="space-y-3 lg:col-span-7">
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-base font-semibold tracking-[-0.015em]">
                  Available Auctions
                </h2>
                <Link
                  href="/customer/auctions"
                  className="inline-flex items-center gap-1 text-xs font-medium text-primary hover:underline"
                >
                  View all auctions
                  <ArrowRight className="h-3.5 w-3.5" />
                </Link>
              </div>

              {auctions.length === 0 ? (
                <EmptyState
                  title="No auctions available yet"
                  description="Published Verizon auction events assigned to your account will appear here."
                />
              ) : (
                <div className="space-y-1.5">
                  {auctions.map((auction) => {
                    const countdown =
                      auction.status === "published" && auction.closes_at
                        ? formatClosingCountdown(auction.closes_at)
                        : null;
                    return (
                      <div
                        key={auction.id}
                        className="flex flex-col gap-3 bg-muted p-4 sm:flex-row sm:items-center sm:justify-between"
                      >
                        <div className="min-w-0 space-y-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <p className="truncate text-sm font-semibold text-foreground">
                              {auction.title}
                            </p>
                            <Badge
                              variant={auctionStatusVariant(auction.status)}
                              dot
                            >
                              {auctionStatusLabel(auction.status)}
                            </Badge>
                          </div>
                          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
                            <span>
                              {auction.published_item_count.toLocaleString()}{" "}
                              listings live
                            </span>
                            {countdown ? (
                              <span
                                className={`inline-flex items-center gap-1 font-medium ${
                                  countdown.urgent
                                    ? "text-warning"
                                    : "text-foreground"
                                }`}
                              >
                                <Clock className="h-3 w-3" />
                                {countdown.label}
                              </span>
                            ) : auction.closes_at ? (
                              <span>
                                Closed{" "}
                                {formatAuctionDateCompact(auction.closes_at)}
                              </span>
                            ) : null}
                          </div>
                        </div>

                        <div className="flex shrink-0 items-center gap-2">
                          {auction.status === "published" ? (
                            <Link
                              href={`/customer/bulk-bidding?auction_id=${auction.id}`}
                              className="inline-flex min-h-[38px] items-center gap-1.5 bg-primary px-3.5 text-xs font-medium text-primary-foreground transition-colors hover:bg-primary-hover"
                            >
                              Bid Sheets
                              <ArrowRight className="h-3.5 w-3.5" />
                            </Link>
                          ) : (
                            <Link
                              href={`/customer/history?auction_id=${auction.id}`}
                              className="inline-flex min-h-[38px] items-center gap-1.5 bg-secondary px-3.5 text-xs font-medium text-foreground transition-colors hover:bg-accent"
                            >
                              View Outcomes
                            </Link>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>

            {/* Recent Bid Activity & Outcomes */}
            <section className="space-y-3 lg:col-span-5">
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-base font-semibold tracking-[-0.015em]">
                  Recent Bids &amp; Outcomes
                </h2>
                <Link
                  href="/customer/history"
                  className="inline-flex items-center gap-1 text-xs font-medium text-primary hover:underline"
                >
                  Full history
                  <ArrowRight className="h-3.5 w-3.5" />
                </Link>
              </div>

              {!history || history.items.length === 0 ? (
                <div className="bg-muted p-6 text-center text-xs text-muted-foreground">
                  Your submitted offers and auction outcomes will appear here
                  once you submit bids.
                </div>
              ) : (
                <div className="space-y-1.5">
                  {history.items.map((item) => (
                    <div
                      key={item.bid_item_id}
                      className="flex items-start justify-between gap-3 bg-muted px-4 py-3"
                    >
                      <div className="min-w-0 space-y-0.5">
                        <div className="flex items-center gap-2">
                          <span className="font-mono text-xs font-semibold text-foreground">
                            {item.source_item_id}
                          </span>
                          <Badge variant={outcomeVariant(item.outcome)}>
                            {outcomeLabel(item.outcome)}
                          </Badge>
                        </div>
                        <p className="truncate text-xs text-muted-foreground">
                          {item.description ?? item.auction_title}
                        </p>
                        <p className="text-[11px] tabular-nums text-muted-foreground">
                          Offer {formatUsd(item.your_unit_offer)} ×{" "}
                          {item.quantity} ·{" "}
                          {formatRelativeTime(item.submitted_at)}
                        </p>
                      </div>
                      <span className="shrink-0 font-mono text-xs font-semibold tabular-nums text-foreground">
                        {item.outcome === "won" && item.awarded_extended_total
                          ? formatUsd(item.awarded_extended_total)
                          : formatUsd(item.your_extended_offer)}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </div>
        </div>
      </SmoothReveal>
    </div>
  );
}
