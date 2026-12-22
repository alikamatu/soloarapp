"use client";

import * as React from "react";
import Link from "next/link";
import {
  Activity,
  Archive,
  ArrowRight,
  Clock,
  FileSpreadsheet,
  Gavel,
  Globe,
  Layers,
  Lock,
  Plus,
  RefreshCw,
  Sparkles,
  Users,
} from "lucide-react";

import { AuctionDetailSheet } from "@/components/admin/auctions/auction-detail-sheet";
import { AuctionFormDialog } from "@/components/admin/auctions/auction-form-dialog";
import { DashboardAnalyticsSection } from "@/components/admin/dashboard/dashboard-analytics-section";
import {
  accessScopeLabel,
  auctionStatusLabel,
  auctionStatusVariant,
  formatAuctionDateCompact,
  formatAuditActionLabel,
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
import { auctionsApi } from "@/lib/auctions";
import type { AuctionDashboardSummary, AuctionRecord } from "@/types/domain";

export default function AdminDashboardPage() {
  const [summary, setSummary] = React.useState<AuctionDashboardSummary | null>(
    null,
  );
  const [error, setError] = React.useState<unknown>(null);
  const [reloadTick, setReloadTick] = React.useState(0);
  const [isRefreshing, setIsRefreshing] = React.useState(false);

  const [createOpen, setCreateOpen] = React.useState(false);
  const [editingAuction, setEditingAuction] =
    React.useState<AuctionRecord | null>(null);
  const [inspectAuctionId, setInspectAuctionId] = React.useState<string | null>(
    null,
  );

  React.useEffect(() => {
    const controller = new AbortController();

    auctionsApi
      .summary(controller.signal)
      .then((res) => {
        setSummary(res.data);
        setError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsRefreshing(false);
        }
      });

    return () => controller.abort();
  }, [reloadTick]);

  const isInitialLoading = summary === null && !error;

  function refreshDashboard() {
    setIsRefreshing(true);
    setReloadTick((t) => t + 1);
  }

  return (
    <div className="space-y-8">
      <PageHeader
        title="Auction Dashboard"
        description="Live WessBids operational overview of auction events, Verizon inventory batches, closing deadlines, and platform activity."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Link href="/design-system">
              <Button
                type="button"
                variant="ghost"
                size="sm"
                leftIcon={<Sparkles className="h-3.5 w-3.5" />}
              >
                UI Components
              </Button>
            </Link>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              isLoading={isRefreshing}
              leftIcon={<RefreshCw className="h-4 w-4" />}
              onClick={refreshDashboard}
            >
              Refresh
            </Button>
            <Link href="/admin/auctions">
              <Button
                type="button"
                variant="outline"
                size="sm"
                rightIcon={<ArrowRight className="h-3.5 w-3.5" />}
              >
                All Auctions
              </Button>
            </Link>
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

      {error ? (
        <div className="space-y-3">
          <ApiErrorBanner error={error} />
          <Button
            type="button"
            variant="outline"
            size="sm"
            leftIcon={<RefreshCw className="h-3.5 w-3.5" />}
            onClick={refreshDashboard}
          >
            Retry
          </Button>
        </div>
      ) : null}

      <SmoothReveal
        isLoading={isInitialLoading}
        skeleton={
          <div className="space-y-8">
            <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
              {[1, 2, 3, 4].map((i) => (
                <div key={i} className="space-y-2 bg-muted p-5">
                  <Skeleton className="h-3 w-24" />
                  <Skeleton className="h-8 w-16" />
                  <Skeleton className="h-3 w-32" />
                </div>
              ))}
            </div>
            <div className="grid gap-6 lg:grid-cols-[1.35fr_1fr]">
              <div className="space-y-3">
                {[1, 2, 3].map((i) => (
                  <Skeleton key={i} className="h-24 w-full" />
                ))}
              </div>
              <div className="space-y-3">
                {[1, 2, 3, 4].map((i) => (
                  <Skeleton key={i} className="h-16 w-full" />
                ))}
              </div>
            </div>
          </div>
        }
      >
        {summary ? (
          <div className="space-y-8">
            {/* Primary KPI Strip */}
            <section
              aria-label="Key auction metrics"
              className="grid grid-cols-2 gap-3 lg:grid-cols-4"
            >
              <Link
                href="/admin/auctions?status=published"
                className="block bg-muted p-5 transition-colors hover:bg-secondary"
              >
                <div className="flex items-center justify-between text-xs font-medium text-muted-foreground">
                  <span>Live Auctions</span>
                  <Gavel className="h-4 w-4 text-primary" />
                </div>
                <p className="mt-2 text-3xl font-semibold tracking-tight tabular-nums">
                  {summary.stats.published_auctions.toLocaleString()}
                </p>
                <p className="mt-1 text-xs tabular-nums text-muted-foreground">
                  {summary.stats.closing_within_48h > 0 ? (
                    <span className="font-medium text-warning">
                      {summary.stats.closing_within_48h} closing within 48h
                    </span>
                  ) : (
                    `${summary.stats.total_auctions} total events`
                  )}
                </p>
              </Link>

              <Link
                href="/admin/auctions?status=draft"
                className="block bg-muted p-5 transition-colors hover:bg-secondary"
              >
                <div className="flex items-center justify-between text-xs font-medium text-muted-foreground">
                  <span>Draft Queue</span>
                  <Layers className="h-4 w-4 text-warning" />
                </div>
                <p className="mt-2 text-3xl font-semibold tracking-tight tabular-nums">
                  {summary.stats.draft_auctions.toLocaleString()}
                </p>
                <p className="mt-1 text-xs tabular-nums text-muted-foreground">
                  {summary.stats.draft_batches} draft / review batch
                  {summary.stats.draft_batches === 1 ? "" : "es"}
                </p>
              </Link>

              <div className="bg-muted p-5">
                <div className="flex items-center justify-between text-xs font-medium text-muted-foreground">
                  <span>Published Inventory</span>
                  <FileSpreadsheet className="h-4 w-4 text-success" />
                </div>
                <p className="mt-2 text-3xl font-semibold tracking-tight tabular-nums">
                  {summary.stats.published_items.toLocaleString()}
                </p>
                <p className="mt-1 text-xs tabular-nums text-muted-foreground">
                  {summary.stats.total_items.toLocaleString()} total items ·{" "}
                  {summary.stats.published_batches} live batch
                  {summary.stats.published_batches === 1 ? "" : "es"}
                </p>
              </div>

              <Link
                href="/admin/customers"
                className="block bg-muted p-5 transition-colors hover:bg-secondary"
              >
                <div className="flex items-center justify-between text-xs font-medium text-muted-foreground">
                  <span>Active Customers</span>
                  <Users className="h-4 w-4 text-info" />
                </div>
                <p className="mt-2 text-3xl font-semibold tracking-tight tabular-nums">
                  {summary.stats.active_customers.toLocaleString()}
                </p>
                <p className="mt-1 text-xs tabular-nums text-muted-foreground">
                  {summary.stats.total_bids.toLocaleString()} bids ·{" "}
                  {summary.stats.pending_customers} pending approval
                </p>
              </Link>
            </section>

            {/* Operational Panels */}
            <div className="grid gap-8 lg:grid-cols-[1.35fr_1fr]">
              {/* Left Column: Live & Closing Soon */}
              <section className="space-y-3">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Clock className="h-4 w-4 text-primary" />
                    <h2 className="text-base font-semibold tracking-[-0.015em]">
                      Live &amp; Closing Soon
                    </h2>
                  </div>
                  <Link
                    href="/admin/auctions?status=published"
                    className="text-xs font-medium text-primary hover:underline"
                  >
                    View live auctions
                  </Link>
                </div>

                {summary.closing_soon.length === 0 ? (
                  <EmptyState
                    title="No live auctions right now"
                    description="Publish a draft auction to open inventory for customer bidding."
                    action={
                      <Button
                        type="button"
                        size="sm"
                        leftIcon={<Plus className="h-3.5 w-3.5" />}
                        onClick={() => {
                          setEditingAuction(null);
                          setCreateOpen(true);
                        }}
                      >
                        Create Draft Auction
                      </Button>
                    }
                  />
                ) : (
                  <div className="space-y-2">
                    {summary.closing_soon.map((auction) => {
                      const countdown = formatClosingCountdown(
                        auction.closes_at,
                      );
                      return (
                        <button
                          key={auction.id}
                          type="button"
                          onClick={() => setInspectAuctionId(auction.id)}
                          className="flex w-full flex-col gap-3 bg-muted p-4 text-left transition-colors hover:bg-secondary sm:flex-row sm:items-center sm:justify-between"
                        >
                          <div className="min-w-0 space-y-1.5">
                            <div className="flex flex-wrap items-center gap-2">
                              <p className="truncate text-sm font-semibold text-foreground">
                                {auction.title}
                              </p>
                              {auction.reference_code ? (
                                <span className="bg-secondary px-1.5 py-0.5 font-mono text-[11px] text-muted-foreground">
                                  {auction.reference_code}
                                </span>
                              ) : null}
                            </div>
                            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs tabular-nums text-muted-foreground">
                              <span className="inline-flex items-center gap-1">
                                {auction.access_scope ===
                                "selected_customers" ? (
                                  <Lock className="h-3 w-3" />
                                ) : (
                                  <Globe className="h-3 w-3" />
                                )}
                                {accessScopeLabel(auction.access_scope)}
                                {auction.access_scope === "selected_customers"
                                  ? ` (${auction.selected_customer_count})`
                                  : ""}
                              </span>
                              <span>
                                {auction.published_batch_count}/
                                {auction.batch_count} batches live
                              </span>
                              <span>
                                {auction.published_item_count.toLocaleString()}{" "}
                                live items
                              </span>
                              <span>
                                {auction.bid_count.toLocaleString()} bids
                              </span>
                            </div>
                          </div>

                          <div className="flex shrink-0 items-center justify-between gap-2 sm:flex-col sm:items-end">
                            <Badge
                              variant={countdown.urgent ? "warning" : "success"}
                              dot
                            >
                              {countdown.label}
                            </Badge>
                            <span className="text-[11px] tabular-nums text-muted-foreground">
                              {auction.closes_at
                                ? formatAuctionDateCompact(auction.closes_at)
                                : auction.timezone}
                            </span>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                )}
              </section>

              {/* Right Column: Operational Breakdown + Draft Queue */}
              <div className="space-y-8">
                {/* Operational Health Tiles */}
                <section className="space-y-3">
                  <div className="flex items-center gap-2">
                    <Archive className="h-4 w-4 text-muted-foreground" />
                    <h2 className="text-base font-semibold tracking-[-0.015em]">
                      Operational Breakdown
                    </h2>
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <Link
                      href="/admin/auctions?status=closed"
                      className="bg-muted p-4 transition-colors hover:bg-secondary"
                    >
                      <p className="text-xs text-muted-foreground">
                        Closed Auctions
                      </p>
                      <p className="mt-1 text-2xl font-semibold tabular-nums">
                        {summary.stats.closed_auctions}
                      </p>
                    </Link>
                    <Link
                      href="/admin/auctions?status=archived"
                      className="bg-muted p-4 transition-colors hover:bg-secondary"
                    >
                      <p className="text-xs text-muted-foreground">
                        Archived Events
                      </p>
                      <p className="mt-1 text-2xl font-semibold tabular-nums">
                        {summary.stats.archived_auctions}
                      </p>
                    </Link>
                    <Link
                      href="/admin/imports"
                      className="bg-muted p-4 transition-colors hover:bg-secondary"
                    >
                      <p className="text-xs text-muted-foreground">
                        Active Imports
                      </p>
                      <p className="mt-1 text-2xl font-semibold tabular-nums">
                        {summary.stats.pending_imports}
                      </p>
                      {summary.stats.failed_imports > 0 ? (
                        <p className="mt-0.5 text-[11px] font-medium text-destructive">
                          {summary.stats.failed_imports} failed
                        </p>
                      ) : null}
                    </Link>
                    <Link
                      href="/admin/customers"
                      className="bg-muted p-4 transition-colors hover:bg-secondary"
                    >
                      <p className="text-xs text-muted-foreground">
                        Pending Customers
                      </p>
                      <p className="mt-1 text-2xl font-semibold tabular-nums">
                        {summary.stats.pending_customers}
                      </p>
                    </Link>
                  </div>
                </section>

                {/* Draft Queue */}
                <section className="space-y-3">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <Layers className="h-4 w-4 text-warning" />
                      <h2 className="text-base font-semibold tracking-[-0.015em]">
                        Draft Queue
                      </h2>
                    </div>
                    <Link
                      href="/admin/auctions?status=draft"
                      className="text-xs font-medium text-primary hover:underline"
                    >
                      Manage drafts
                    </Link>
                  </div>

                  {summary.draft_queue.length === 0 ? (
                    <div className="bg-muted px-4 py-6 text-center text-xs text-muted-foreground">
                      No draft auctions waiting for setup.
                    </div>
                  ) : (
                    <div className="space-y-2">
                      {summary.draft_queue.map((auction) => (
                        <button
                          key={auction.id}
                          type="button"
                          onClick={() => setInspectAuctionId(auction.id)}
                          className="flex w-full items-center justify-between gap-4 bg-muted px-4 py-3.5 text-left transition-colors hover:bg-secondary"
                        >
                          <div className="min-w-0 space-y-1">
                            <div className="flex flex-wrap items-center gap-2">
                              <p className="truncate text-sm font-medium text-foreground">
                                {auction.title}
                              </p>
                              <Badge
                                variant={auctionStatusVariant(auction.status)}
                              >
                                {auctionStatusLabel(auction.status)}
                              </Badge>
                            </div>
                            <p className="text-xs tabular-nums text-muted-foreground">
                              {auction.batch_count} batch
                              {auction.batch_count === 1 ? "" : "es"} ·{" "}
                              {auction.item_count.toLocaleString()} items ·{" "}
                              {accessScopeLabel(auction.access_scope)}
                            </p>
                          </div>
                          <span className="shrink-0 text-xs font-medium text-primary">
                            Configure →
                          </span>
                        </button>
                      ))}
                    </div>
                  )}
                </section>
              </div>
            </div>

            {/* Executive Financial, Coverage, Customer & Demand Analytics */}
            <DashboardAnalyticsSection reloadTick={reloadTick} />

            {/* Full-Width Bottom Recent Activity Feed */}
            <section className="space-y-3">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <Activity className="h-4 w-4 text-primary" />
                  <h2 className="text-base font-semibold tracking-[-0.015em]">
                    Recent Activity
                  </h2>
                </div>
                <Link
                  href="/admin/audit-logs"
                  className="inline-flex items-center gap-1 text-xs font-medium text-primary hover:underline"
                >
                  View all audit logs
                  <ArrowRight className="h-3.5 w-3.5" />
                </Link>
              </div>

              {summary.recent_activity.length === 0 ? (
                <div className="bg-muted px-4 py-8 text-center text-xs text-muted-foreground">
                  No platform audit activity recorded yet.
                </div>
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead>
                      <tr className="bg-secondary text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                        <th className="px-4 py-2.5">Event</th>
                        <th className="px-4 py-2.5">Action Code</th>
                        <th className="px-4 py-2.5">Actor</th>
                        <th className="px-4 py-2.5">Target Entity</th>
                        <th className="px-4 py-2.5 text-right">Time</th>
                      </tr>
                    </thead>
                    <tbody>
                      {summary.recent_activity.map((entry, idx) => (
                        <tr
                          key={entry.id}
                          className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                        >
                          <td className="px-4 py-3 font-medium text-foreground">
                            <Link
                              href={`/admin/audit-logs?action=${encodeURIComponent(entry.action)}`}
                              className="hover:text-primary hover:underline"
                            >
                              {formatAuditActionLabel(entry.action)}
                            </Link>
                          </td>
                          <td className="whitespace-nowrap px-4 py-3 font-mono text-[11px] text-muted-foreground">
                            {entry.action}
                          </td>
                          <td className="whitespace-nowrap px-4 py-3 text-foreground">
                            {entry.actor_email ?? "System"}
                          </td>
                          <td className="whitespace-nowrap px-4 py-3">
                            <Badge variant="outline">
                              <span className="font-mono">
                                {entry.entity_type}
                              </span>
                            </Badge>
                          </td>
                          <td className="whitespace-nowrap px-4 py-3 text-right tabular-nums text-muted-foreground">
                            <span title={formatAuctionDateCompact(entry.created_at)}>
                              {formatRelativeTime(entry.created_at)}
                            </span>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>
          </div>
        ) : null}
      </SmoothReveal>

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
          setReloadTick((t) => t + 1);
          setInspectAuctionId(saved.id);
        }}
      />

      <AuctionDetailSheet
        auctionId={inspectAuctionId}
        open={Boolean(inspectAuctionId)}
        onOpenChange={(next) => {
          if (!next) setInspectAuctionId(null);
        }}
        onEdit={(detail) => {
          setEditingAuction(detail);
        }}
        onMutated={() => setReloadTick((t) => t + 1)}
      />
    </div>
  );
}
