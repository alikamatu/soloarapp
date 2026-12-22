"use client";

import * as React from "react";
import Link from "next/link";
import {
  AlertTriangle,
  ArrowRight,
  BarChart3,
  DollarSign,
  Layers,
  ShieldCheck,
  TrendingUp,
  Users,
} from "lucide-react";

import {
  auctionStatusLabel,
  auctionStatusVariant,
} from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Badge } from "@/components/ui/badge";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, type TabOption } from "@/components/ui/tabs";
import { auctionsApi, type AnalyticsRange } from "@/lib/auctions";
import type {
  AdminDashboardAnalytics,
  AuctionStatus,
  DailyBidActivityPoint,
  InventoryDemandBreakdown,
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

function formatUsdCompact(raw: string | number | null | undefined): string {
  if (raw === null || raw === undefined || raw === "") return "$0";
  const num = typeof raw === "number" ? raw : Number.parseFloat(raw);
  if (!Number.isFinite(num)) return "$0";
  if (Math.abs(num) >= 1_000_000) {
    return `$${(num / 1_000_000).toFixed(2)}M`;
  }
  if (Math.abs(num) >= 10_000) {
    return `$${(num / 1_000).toFixed(1)}k`;
  }
  return formatUsd(num);
}

function formatShortDay(ymd: string): string {
  const parts = ymd.split("-");
  if (parts.length !== 3) return ymd;
  const date = new Date(
    Date.UTC(Number(parts[0]), Number(parts[1]) - 1, Number(parts[2])),
  );
  if (Number.isNaN(date.getTime())) return ymd;
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  }).format(date);
}

const RANGE_OPTIONS: { value: AnalyticsRange; label: string }[] = [
  { value: "7d", label: "7D" },
  { value: "30d", label: "30D" },
  { value: "90d", label: "90D" },
  { value: "all", label: "All Time" },
];

export interface DashboardAnalyticsSectionProps {
  reloadTick: number;
}

export function DashboardAnalyticsSection({
  reloadTick,
}: DashboardAnalyticsSectionProps) {
  const [range, setRange] = React.useState<AnalyticsRange>("30d");
  const [analytics, setAnalytics] =
    React.useState<AdminDashboardAnalytics | null>(null);
  const [error, setError] = React.useState<unknown>(null);
  const [resolvedKey, setResolvedKey] = React.useState("");
  const [chartMetric, setChartMetric] = React.useState<"value" | "bids">(
    "value",
  );
  const [hoveredDay, setHoveredDay] =
    React.useState<DailyBidActivityPoint | null>(null);
  const [demandTab, setDemandTab] = React.useState<"category" | "grade">(
    "category",
  );

  const requestKey = `${range}:${reloadTick}`;

  React.useEffect(() => {
    const controller = new AbortController();
    auctionsApi
      .analytics(range, controller.signal)
      .then((res) => {
        setAnalytics(res.data);
        setError(null);
        setResolvedKey(requestKey);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setError(err);
        setResolvedKey(requestKey);
      });
    return () => controller.abort();
  }, [range, requestKey]);

  const isLoading = requestKey !== resolvedKey;
  const isInitialLoading = analytics === null && !error;

  const dailyPoints = React.useMemo(
    () => analytics?.daily_activity ?? [],
    [analytics],
  );
  const maxBarValue = React.useMemo(() => {
    if (dailyPoints.length === 0) return 1;
    const maxVal = Math.max(
      ...dailyPoints.map((d) =>
        chartMetric === "value" ? d.total_bid_value_num : d.bid_count,
      ),
    );
    return maxVal > 0 ? maxVal : 1;
  }, [dailyPoints, chartMetric]);

  const activeDemandRows = React.useMemo<InventoryDemandBreakdown[]>(
    () =>
      demandTab === "category"
        ? (analytics?.category_breakdown ?? [])
        : (analytics?.grade_breakdown ?? []),
    [demandTab, analytics],
  );

  const maxDemandValue = React.useMemo(() => {
    if (activeDemandRows.length === 0) return 1;
    const vals = activeDemandRows.map(
      (r) => Number.parseFloat(r.gross_bid_value) || 0,
    );
    const top = Math.max(...vals);
    return top > 0 ? top : 1;
  }, [activeDemandRows]);

  const demandTabs: TabOption[] = [
    {
      value: "category",
      label: "By OEM / Category",
      count: analytics?.category_breakdown.length,
    },
    {
      value: "grade",
      label: "By Disposition / Grade",
      count: analytics?.grade_breakdown.length,
    },
  ];

  const activePoint =
    hoveredDay ??
    (dailyPoints.length > 0 ? dailyPoints[dailyPoints.length - 1] : null);

  return (
    <section className="space-y-6">
      {/* Analytics Header + Window Selector */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2">
            <BarChart3 className="h-4 w-4 text-primary" />
            <h2 className="text-base font-semibold tracking-[-0.015em]">
              Financial, Coverage &amp; Demand Analytics
            </h2>
            {isLoading && analytics ? (
              <span className="text-[11px] text-muted-foreground">
                Updating…
              </span>
            ) : null}
          </div>
          <p className="text-xs text-muted-foreground">
            Gross customer demand, realized Verizon margin, coverage rates,
            customer leaderboard, and price-guard telemetry.
          </p>
        </div>

        <div
          className="inline-flex bg-muted p-1"
          role="group"
          aria-label="Analytics time range"
        >
          {RANGE_OPTIONS.map((opt) => (
            <button
              key={opt.value}
              type="button"
              onClick={() => {
                if (opt.value === range) return;
                setHoveredDay(null);
                setRange(opt.value);
              }}
              className={`min-h-[34px] px-3 text-xs font-medium transition-colors ${
                range === opt.value
                  ? "bg-primary text-primary-foreground"
                  : "text-muted-foreground hover:bg-secondary hover:text-foreground"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      <ApiErrorBanner error={error} />

      <SmoothReveal
        isLoading={isInitialLoading}
        skeleton={
          <div className="space-y-4">
            <div className="grid grid-cols-2 gap-2 lg:grid-cols-6">
              {[1, 2, 3, 4, 5, 6].map((i) => (
                <div key={i} className="space-y-2 bg-muted p-4">
                  <Skeleton className="h-3 w-20" />
                  <Skeleton className="h-7 w-24" />
                  <Skeleton className="h-3 w-28" />
                </div>
              ))}
            </div>
            <Skeleton className="h-56 w-full" />
          </div>
        }
      >
        {analytics ? (
          <div className="space-y-6">
            {/* Executive Financial & Price-Guard KPI Strip */}
            <div className="grid grid-cols-2 gap-2 lg:grid-cols-6">
              <div className="bg-muted p-4">
                <div className="flex items-center justify-between gap-1.5">
                  <p className="text-xs text-muted-foreground">
                    Gross Bid Pipeline
                  </p>
                  <DollarSign className="h-3.5 w-3.5 text-primary" />
                </div>
                <p className="mt-1.5 text-xl font-semibold tracking-[-0.02em] tabular-nums">
                  {formatUsdCompact(analytics.kpis.total_gross_bid_value)}
                </p>
                <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                  {analytics.kpis.total_active_bids.toLocaleString()} active
                  bids
                </p>
              </div>

              <div className="bg-muted p-4">
                <p className="text-xs text-muted-foreground">
                  Customer Won Value
                </p>
                <p className="mt-1.5 text-xl font-semibold tracking-[-0.02em] tabular-nums">
                  {formatUsdCompact(analytics.kpis.total_won_customer_value)}
                </p>
                <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                  {analytics.kpis.won_lots_count.toLocaleString()} won lot(s)
                </p>
              </div>

              <div className="bg-muted p-4">
                <p className="text-xs text-muted-foreground">Verizon Cost</p>
                <p className="mt-1.5 text-xl font-semibold tracking-[-0.02em] tabular-nums">
                  {formatUsdCompact(analytics.kpis.total_verizon_award_cost)}
                </p>
                <p className="mt-1 text-[11px] text-muted-foreground">
                  Matched award spend
                </p>
              </div>

              <div className="bg-success-soft p-4">
                <div className="flex items-center justify-between gap-1.5">
                  <p className="text-xs font-medium text-success">
                    Realized Margin
                  </p>
                  <TrendingUp className="h-3.5 w-3.5 text-success" />
                </div>
                <p className="mt-1.5 text-xl font-semibold tracking-[-0.02em] tabular-nums text-success">
                  {formatUsdCompact(analytics.kpis.total_realized_margin)}
                </p>
                <p className="mt-1 text-[11px] font-medium tabular-nums text-success">
                  {analytics.kpis.margin_percent}% margin rate
                </p>
              </div>

              <div className="bg-muted p-4">
                <div className="flex items-center justify-between gap-1.5">
                  <p className="text-xs text-muted-foreground">Bid Coverage</p>
                  <Layers className="h-3.5 w-3.5 text-info" />
                </div>
                <p className="mt-1.5 text-xl font-semibold tracking-[-0.02em] tabular-nums">
                  {analytics.kpis.bid_coverage_percent}%
                </p>
                <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                  {analytics.kpis.avg_bids_per_covered_listing} bids / lot ·{" "}
                  {analytics.kpis.participating_customers} bidders
                </p>
              </div>

              <Link
                href="/admin/settings"
                className="bg-muted p-4 transition-colors hover:bg-secondary"
              >
                <div className="flex items-center justify-between gap-1.5">
                  <p className="text-xs text-muted-foreground">Price Guard</p>
                  {analytics.kpis.price_warnings_caught > 0 ? (
                    <AlertTriangle className="h-3.5 w-3.5 text-warning" />
                  ) : (
                    <ShieldCheck className="h-3.5 w-3.5 text-success" />
                  )}
                </div>
                <p className="mt-1.5 text-xl font-semibold tracking-[-0.02em] tabular-nums">
                  {analytics.kpis.learned_price_profiles.toLocaleString()}
                </p>
                <p className="mt-1 text-[11px] tabular-nums text-muted-foreground">
                  {analytics.kpis.price_warnings_caught} outlier(s) caught
                </p>
              </Link>
            </div>

            {/* Daily Bid Velocity & Value Trend */}
            <div className="space-y-4 bg-muted p-5">
              <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <div>
                  <h3 className="text-sm font-semibold text-foreground">
                    Daily Bid Activity Trend
                  </h3>
                  {activePoint ? (
                    <p className="mt-0.5 text-xs tabular-nums text-muted-foreground">
                      <span className="font-semibold text-foreground">
                        {formatShortDay(activePoint.date)}
                      </span>{" "}
                      · {activePoint.bid_count.toLocaleString()} bid(s) from{" "}
                      {activePoint.unique_bidders} customer(s) ·{" "}
                      <span className="font-mono font-semibold text-foreground">
                        {formatUsd(activePoint.total_bid_value)}
                      </span>
                    </p>
                  ) : (
                    <p className="mt-0.5 text-xs text-muted-foreground">
                      No bid submissions recorded in this time window yet.
                    </p>
                  )}
                </div>

                <div className="inline-flex bg-secondary p-0.5 text-xs">
                  <button
                    type="button"
                    onClick={() => setChartMetric("value")}
                    className={`px-3 py-1.5 font-medium transition-colors ${
                      chartMetric === "value"
                        ? "bg-card text-foreground"
                        : "text-muted-foreground hover:text-foreground"
                    }`}
                  >
                    Bid Value ($)
                  </button>
                  <button
                    type="button"
                    onClick={() => setChartMetric("bids")}
                    className={`px-3 py-1.5 font-medium transition-colors ${
                      chartMetric === "bids"
                        ? "bg-card text-foreground"
                        : "text-muted-foreground hover:text-foreground"
                    }`}
                  >
                    Bid Count
                  </button>
                </div>
              </div>

              {dailyPoints.length === 0 ? (
                <div className="flex h-36 items-center justify-center bg-secondary text-xs text-muted-foreground">
                  Submit customer bids to visualize daily volume and dollar
                  trends.
                </div>
              ) : (
                <div className="space-y-2">
                  <div className="flex h-40 items-end gap-1 bg-card p-3">
                    {dailyPoints.map((pt) => {
                      const raw =
                        chartMetric === "value"
                          ? pt.total_bid_value_num
                          : pt.bid_count;
                      const heightPct = Math.max(
                        6,
                        Math.round((raw / maxBarValue) * 100),
                      );
                      const isSelected = activePoint?.date === pt.date;

                      return (
                        <button
                          key={pt.date}
                          type="button"
                          onMouseEnter={() => setHoveredDay(pt)}
                          onFocus={() => setHoveredDay(pt)}
                          onClick={() => setHoveredDay(pt)}
                          aria-label={`${pt.date}: ${pt.bid_count} bids, ${formatUsd(pt.total_bid_value)}`}
                          className="group flex h-full flex-1 flex-col justify-end"
                        >
                          <div
                            style={{ height: `${heightPct}%` }}
                            className={`w-full transition-colors ${
                              isSelected
                                ? "bg-primary"
                                : "bg-primary-soft group-hover:bg-primary"
                            }`}
                          />
                        </button>
                      );
                    })}
                  </div>
                  <div className="flex items-center justify-between text-[11px] tabular-nums text-muted-foreground">
                    <span>{formatShortDay(dailyPoints[0].date)}</span>
                    <span>
                      {dailyPoints.length > 2
                        ? formatShortDay(
                            dailyPoints[Math.floor(dailyPoints.length / 2)]
                              .date,
                          )
                        : ""}
                    </span>
                    <span>
                      {formatShortDay(dailyPoints[dailyPoints.length - 1].date)}
                    </span>
                  </div>
                </div>
              )}
            </div>

            {/* Auction Performance Comparison Table */}
            {analytics.auction_performance.length > 0 ? (
              <div className="space-y-2.5">
                <div className="flex items-center justify-between gap-2">
                  <h3 className="text-sm font-semibold text-foreground">
                    Auction Performance &amp; Realized Margin
                  </h3>
                  <Link
                    href="/admin/results"
                    className="inline-flex items-center gap-1 text-xs font-medium text-primary hover:underline"
                  >
                    Results &amp; Winners
                    <ArrowRight className="h-3.5 w-3.5" />
                  </Link>
                </div>

                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead>
                      <tr className="bg-secondary text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                        <th className="px-3.5 py-2.5">Auction</th>
                        <th className="px-3.5 py-2.5">Status</th>
                        <th className="px-3.5 py-2.5 text-right">Coverage</th>
                        <th className="px-3.5 py-2.5 text-right">Bidders</th>
                        <th className="px-3.5 py-2.5 text-right">
                          Gross Highest Bids
                        </th>
                        <th className="px-3.5 py-2.5 text-right">Won Value</th>
                        <th className="px-3.5 py-2.5 text-right">Margin</th>
                      </tr>
                    </thead>
                    <tbody>
                      {analytics.auction_performance.map((row, idx) => (
                        <tr
                          key={row.auction_id}
                          className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                        >
                          <td className="px-3.5 py-2.5 font-medium text-foreground">
                            <Link
                              href={`/admin/bids?auction_id=${row.auction_id}`}
                              className="hover:text-primary hover:underline"
                            >
                              {row.title}
                            </Link>
                          </td>
                          <td className="whitespace-nowrap px-3.5 py-2.5">
                            <Badge
                              variant={auctionStatusVariant(
                                row.status as AuctionStatus,
                              )}
                              dot
                            >
                              {auctionStatusLabel(row.status as AuctionStatus)}
                            </Badge>
                          </td>
                          <td className="whitespace-nowrap px-3.5 py-2.5 text-right tabular-nums">
                            <span className="font-medium text-foreground">
                              {row.coverage_percent}%
                            </span>
                            <span className="ml-1 text-[11px] text-muted-foreground">
                              ({row.covered_listings}/{row.total_listings})
                            </span>
                          </td>
                          <td className="whitespace-nowrap px-3.5 py-2.5 text-right tabular-nums">
                            {row.active_bidders}
                          </td>
                          <td className="whitespace-nowrap px-3.5 py-2.5 text-right font-mono tabular-nums">
                            {formatUsd(row.gross_highest_bid_value)}
                          </td>
                          <td className="whitespace-nowrap px-3.5 py-2.5 text-right font-mono tabular-nums">
                            {formatUsd(row.won_customer_value)}
                          </td>
                          <td className="whitespace-nowrap px-3.5 py-2.5 text-right font-mono font-semibold tabular-nums text-success">
                            {formatUsd(row.realized_margin)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : null}

            {/* Top Customers & OEM/Grade Demand Breakdown */}
            <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
              {/* Top Customers Leaderboard */}
              <div className="space-y-3 bg-muted p-5 lg:col-span-6">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Users className="h-4 w-4 text-primary" />
                    <h3 className="text-sm font-semibold text-foreground">
                      Top Bidding &amp; Winning Customers
                    </h3>
                  </div>
                  <Link
                    href="/admin/customers"
                    className="text-xs font-medium text-primary hover:underline"
                  >
                    Manage
                  </Link>
                </div>

                {analytics.top_customers.length === 0 ? (
                  <p className="bg-card p-4 text-xs text-muted-foreground">
                    Customer leaderboard will populate once bids are submitted.
                  </p>
                ) : (
                  <div className="space-y-1.5">
                    {analytics.top_customers.map((cust, idx) => (
                      <Link
                        key={cust.customer_id}
                        href={`/admin/audit-logs?actor_user_id=${cust.customer_id}`}
                        className="flex items-center justify-between gap-3 bg-card px-3.5 py-2.5 transition-colors hover:bg-secondary"
                      >
                        <div className="flex min-w-0 items-center gap-3">
                          <span className="flex h-6 w-6 shrink-0 items-center justify-center bg-secondary font-mono text-[11px] font-semibold text-muted-foreground">
                            {idx + 1}
                          </span>
                          <div className="min-w-0">
                            <p className="truncate text-xs font-semibold text-foreground">
                              @{cust.username}{" "}
                              <span className="font-normal text-muted-foreground">
                                · {cust.full_name}
                              </span>
                            </p>
                            <p className="text-[11px] tabular-nums text-muted-foreground">
                              {cust.bids_placed} bids · {cust.won_lots} won (
                              {cust.win_rate_percent}%)
                            </p>
                          </div>
                        </div>
                        <div className="shrink-0 text-right font-mono text-xs tabular-nums">
                          <p className="font-semibold text-foreground">
                            {formatUsdCompact(
                              Number.parseFloat(cust.total_won_value) > 0
                                ? cust.total_won_value
                                : cust.total_bid_value,
                            )}
                          </p>
                          <p className="text-[10px] text-muted-foreground">
                            {Number.parseFloat(cust.total_won_value) > 0
                              ? "Won"
                              : "Bid Total"}
                          </p>
                        </div>
                      </Link>
                    ))}
                  </div>
                )}
              </div>

              {/* OEM & Disposition Demand Breakdown */}
              <div className="space-y-3 bg-muted p-5 lg:col-span-6">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h3 className="text-sm font-semibold text-foreground">
                    Inventory Demand &amp; Avg Price
                  </h3>
                  <Tabs
                    options={demandTabs}
                    value={demandTab}
                    onValueChange={(next) => {
                      const typed = next as "category" | "grade";
                      if (typed === demandTab) return;
                      setDemandTab(typed);
                    }}
                  />
                </div>

                {activeDemandRows.length === 0 ? (
                  <p className="bg-card p-4 text-xs text-muted-foreground">
                    Import and publish Verizon sheets to see OEM and Disposition
                    demand breakdown.
                  </p>
                ) : (
                  <div className="space-y-2">
                    {activeDemandRows.map((row) => {
                      const numericVal =
                        Number.parseFloat(row.gross_bid_value) || 0;
                      const widthPct = Math.max(
                        4,
                        Math.round((numericVal / maxDemandValue) * 100),
                      );
                      return (
                        <div
                          key={row.label}
                          className="space-y-1.5 bg-card p-3 text-xs"
                        >
                          <div className="flex items-center justify-between gap-2">
                            <span className="font-semibold text-foreground">
                              {row.label}
                            </span>
                            <span className="font-mono text-[11px] tabular-nums text-muted-foreground">
                              Avg {formatUsd(row.avg_unit_price)} ·{" "}
                              <strong className="text-foreground">
                                {formatUsdCompact(row.gross_bid_value)}
                              </strong>
                            </span>
                          </div>
                          <div className="h-1.5 w-full bg-secondary">
                            <div
                              style={{ width: `${widthPct}%` }}
                              className="h-full bg-primary"
                            />
                          </div>
                          <div className="flex items-center justify-between text-[11px] tabular-nums text-muted-foreground">
                            <span>
                              {row.covered_listings}/{row.listings_count}{" "}
                              listings covered ({row.coverage_percent}%)
                            </span>
                            <span>{row.total_bids} bids</span>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          </div>
        ) : null}
      </SmoothReveal>
    </section>
  );
}
