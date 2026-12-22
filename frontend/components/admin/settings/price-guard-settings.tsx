"use client";

import * as React from "react";
import {
  Ban,
  Eye,
  RefreshCw,
  RotateCcw,
  Save,
  Scale,
  ShieldCheck,
} from "lucide-react";

import { formatAuctionDateCompact } from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { SearchInput } from "@/components/ui/search-input";
import { Select, type SelectOption } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { pricingApi } from "@/lib/pricing";
import type { PaginationMeta } from "@/types/api";
import type {
  PriceObservationRecord,
  PriceProfileRecord,
  PricingThresholdConfig,
} from "@/types/domain";

function formatUsd(raw: string | null | undefined): string {
  if (!raw) return "—";
  const num = Number.parseFloat(raw);
  if (!Number.isFinite(num)) return "—";
  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(num);
}

const TIER_OPTIONS: SelectOption[] = [
  { value: "all", label: "All Match Tiers" },
  { value: "sku_grade", label: "SKU + Grade" },
  { value: "desc_grade", label: "Model / Description + Grade" },
  { value: "category_grade", label: "OEM + Grade (Broad)" },
];

const OBS_TYPE_OPTIONS: SelectOption[] = [
  { value: "all", label: "All Sources" },
  { value: "winning_price", label: "Winning Prices" },
  { value: "final_price", label: "Final Awarded Prices" },
  { value: "submitted_bid", label: "Submitted Bids" },
];

export function PriceGuardSettingsSection() {
  const { toast } = useToast();

  // Threshold form state
  const [config, setConfig] = React.useState<PricingThresholdConfig | null>(
    null,
  );
  const [configError, setConfigError] = React.useState<unknown>(null);
  const [isEnabled, setIsEnabled] = React.useState(true);
  const [minSampleSize, setMinSampleSize] = React.useState("3");
  const [lowIqr, setLowIqr] = React.useState("1.50");
  const [highIqr, setHighIqr] = React.useState("1.50");
  const [fallbackLow, setFallbackLow] = React.useState("0.35");
  const [fallbackHigh, setFallbackHigh] = React.useState("0.35");
  const [severeLow, setSevereLow] = React.useState("0.40");
  const [severeHigh, setSevereHigh] = React.useState("2.50");

  const [isSaving, setIsSaving] = React.useState(false);
  const [isRecalculating, setIsRecalculating] = React.useState(false);

  // Learned profiles explorer state
  const [profiles, setProfiles] = React.useState<PriceProfileRecord[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [matchTier, setMatchTier] = React.useState("all");
  const [obsType, setObsType] = React.useState("all");
  const [page, setPage] = React.useState(1);
  const [reloadTick, setReloadTick] = React.useState(0);
  const [resolvedKey, setResolvedKey] = React.useState("");
  const [profilesError, setProfilesError] = React.useState<unknown>(null);

  // Observation inspector sheet
  const [inspectProfile, setInspectProfile] =
    React.useState<PriceProfileRecord | null>(null);
  const [observations, setObservations] = React.useState<
    PriceObservationRecord[]
  >([]);
  const [obsResolvedId, setObsResolvedId] = React.useState<string | null>(null);
  const [obsError, setObsError] = React.useState<unknown>(null);
  const [togglingObsId, setTogglingObsId] = React.useState<string | null>(null);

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

  React.useEffect(() => {
    const controller = new AbortController();
    pricingApi
      .getThresholds(controller.signal)
      .then((res) => {
        const d = res.data;
        setConfig(d);
        setIsEnabled(d.is_enabled);
        setMinSampleSize(String(d.min_sample_size));
        setLowIqr(d.low_iqr_multiplier);
        setHighIqr(d.high_iqr_multiplier);
        setFallbackLow(d.fallback_pct_low);
        setFallbackHigh(d.fallback_pct_high);
        setSevereLow(d.severe_low_ratio);
        setSevereHigh(d.severe_high_ratio);
        setConfigError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setConfigError(err);
      });
    return () => controller.abort();
  }, [reloadTick]);

  const requestKey = JSON.stringify({
    debouncedSearch,
    matchTier,
    obsType,
    page,
    reloadTick,
  });

  React.useEffect(() => {
    const controller = new AbortController();
    pricingApi
      .listProfiles(
        {
          search: debouncedSearch || undefined,
          match_tier: matchTier,
          observation_type: obsType,
          page,
          per_page: 20,
        },
        controller.signal,
      )
      .then((res) => {
        setProfiles(res.data);
        setPagination(res.pagination);
        setProfilesError(null);
        setResolvedKey(requestKey);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setProfilesError(err);
        setResolvedKey(requestKey);
      });
    return () => controller.abort();
  }, [debouncedSearch, matchTier, obsType, page, requestKey]);

  React.useEffect(() => {
    if (!inspectProfile) return;
    const controller = new AbortController();
    pricingApi
      .listProfileObservations(inspectProfile.id, controller.signal)
      .then((res) => {
        setObservations(res.data);
        setObsError(null);
        setObsResolvedId(inspectProfile.id);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setObsError(err);
        setObsResolvedId(inspectProfile.id);
      });
    return () => controller.abort();
  }, [inspectProfile, reloadTick]);

  const isLoadingProfiles = requestKey !== resolvedKey;
  const isLoadingObs = Boolean(
    inspectProfile && obsResolvedId !== inspectProfile.id,
  );

  async function handleSaveConfig(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const parsedMin = Number.parseInt(minSampleSize, 10);
    if (!Number.isFinite(parsedMin) || parsedMin < 1 || parsedMin > 100) {
      toast({
        variant: "destructive",
        title: "Invalid sample size",
        description: "Minimum sample size must be an integer between 1 and 100.",
      });
      return;
    }

    setIsSaving(true);
    try {
      const res = await pricingApi.updateThresholds({
        is_enabled: isEnabled,
        min_sample_size: parsedMin,
        low_iqr_multiplier: lowIqr.trim(),
        high_iqr_multiplier: highIqr.trim(),
        fallback_pct_low: fallbackLow.trim(),
        fallback_pct_high: fallbackHigh.trim(),
        severe_low_ratio: severeLow.trim(),
        severe_high_ratio: severeHigh.trim(),
      });
      setConfig(res.data);
      toast({
        variant: "success",
        title: "Price Guard updated",
        description:
          "Statistical mistake detection thresholds have been saved and logged.",
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Failed to save thresholds",
        description: getErrorMessage(err),
      });
    } finally {
      setIsSaving(false);
    }
  }

  async function handleRecalculate() {
    setIsRecalculating(true);
    try {
      const res = await pricingApi.recalculateProfiles();
      toast({
        variant: "success",
        title: "Learned price ranges refreshed",
        description: `Synced ${res.data.observations_synced.toLocaleString()} observations across ${res.data.profiles_updated.toLocaleString()} SKU/model profiles.`,
      });
      setReloadTick((t) => t + 1);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Recalculation failed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsRecalculating(false);
    }
  }

  async function handleToggleObservationExcluded(obs: PriceObservationRecord) {
    setTogglingObsId(obs.id);
    try {
      const nextExcluded = !obs.is_excluded;
      const res = await pricingApi.setObservationExcluded(obs.id, {
        is_excluded: nextExcluded,
        reason: nextExcluded
          ? "Excluded anomalous outlier via Admin Settings"
          : undefined,
      });
      setObservations((prev) =>
        prev.map((row) => (row.id === obs.id ? res.data : row)),
      );
      setReloadTick((t) => t + 1);
      toast({
        variant: "success",
        title: nextExcluded ? "Observation excluded" : "Observation restored",
        description: "Price profile percentiles were recomputed automatically.",
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Update failed",
        description: getErrorMessage(err),
      });
    } finally {
      setTogglingObsId(null);
    }
  }

  return (
    <section className="space-y-6">
      {/* Header & Quick Actions */}
      <div className="flex flex-col gap-4 bg-muted p-5 sm:flex-row sm:items-center sm:justify-between sm:p-6">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <Scale className="h-4 w-4 text-primary" />
            <h2 className="text-base font-semibold tracking-[-0.015em]">
              Statistical Price-Range Guard &amp; Learned Ranges
            </h2>
            <Badge variant={isEnabled ? "success" : "secondary"} dot>
              {isEnabled ? "Active" : "Paused"}
            </Badge>
          </div>
          <p className="text-sm text-muted-foreground">
            Deterministically learns normal unit price ranges (P25, Median, P75)
            per Verizon SKU, Model/Description, and OEM Disposition from past
            bids and matched wins to catch customer typos before submission.
          </p>
          {config ? (
            <p className="text-xs tabular-nums text-muted-foreground">
              {config.total_profiles.toLocaleString()} learned profile(s) ·{" "}
              {config.total_observations.toLocaleString()} active historical
              observation(s)
            </p>
          ) : null}
        </div>

        <Button
          type="button"
          variant="default"
          size="sm"
          isLoading={isRecalculating}
          leftIcon={<RefreshCw className="h-4 w-4" />}
          onClick={handleRecalculate}
        >
          Learn / Recalculate Ranges
        </Button>
      </div>

      <ApiErrorBanner error={configError} />

      {/* Threshold Configuration Form */}
      <SmoothReveal
        isLoading={config === null && !configError}
        skeleton={
          <div className="space-y-3 bg-muted p-6">
            <Skeleton className="h-6 w-48" />
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <Skeleton className="h-14 w-full" />
              <Skeleton className="h-14 w-full" />
              <Skeleton className="h-14 w-full" />
            </div>
          </div>
        }
      >
        <form onSubmit={handleSaveConfig} className="space-y-5 bg-muted p-5 sm:p-6">
          <div className="flex flex-wrap items-center justify-between gap-3 bg-secondary p-4">
            <div className="space-y-0.5">
              <p className="text-sm font-semibold text-foreground">
                Enable Real-Time Customer Mistake Warnings
              </p>
              <p className="text-xs text-muted-foreground">
                Shows inline warnings and a pre-submit confirmation dialog when
                a customer enters a price far outside the learned historical
                range.
              </p>
            </div>
            <Switch
              checked={isEnabled}
              onCheckedChange={setIsEnabled}
              aria-label="Enable price range guard"
            />
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <FormField
              id="pg-min-samples"
              label="Min Observations"
              hint="Samples needed before warning activates (default: 3)"
            >
              <Input
                id="pg-min-samples"
                type="number"
                min={1}
                max={100}
                value={minSampleSize}
                onChange={(e) => setMinSampleSize(e.target.value)}
              />
            </FormField>

            <FormField
              id="pg-low-iqr"
              label="Low IQR Multiplier"
              hint="Below P25 − k × IQR (default: 1.50)"
            >
              <Input
                id="pg-low-iqr"
                value={lowIqr}
                onChange={(e) => setLowIqr(e.target.value)}
              />
            </FormField>

            <FormField
              id="pg-high-iqr"
              label="High IQR Multiplier"
              hint="Above P75 + k × IQR (default: 1.50)"
            >
              <Input
                id="pg-high-iqr"
                value={highIqr}
                onChange={(e) => setHighIqr(e.target.value)}
              />
            </FormField>

            <FormField
              id="pg-fallback-low"
              label="Tight-Cluster Fallback (±)"
              hint="Used when IQR = 0 (0.35 = ±35%)"
            >
              <div className="grid grid-cols-2 gap-2">
                <Input
                  id="pg-fallback-low"
                  aria-label="Fallback low percent"
                  value={fallbackLow}
                  onChange={(e) => setFallbackLow(e.target.value)}
                />
                <Input
                  id="pg-fallback-high"
                  aria-label="Fallback high percent"
                  value={fallbackHigh}
                  onChange={(e) => setFallbackHigh(e.target.value)}
                />
              </div>
            </FormField>

            <FormField
              id="pg-severe-low"
              label="Severe Low Typo Ratio"
              hint="Flags missing-zero typos (0.40 = ≤40% of median)"
            >
              <Input
                id="pg-severe-low"
                value={severeLow}
                onChange={(e) => setSevereLow(e.target.value)}
              />
            </FormField>

            <FormField
              id="pg-severe-high"
              label="Severe High Typo Ratio"
              hint="Flags extra-zero typos (2.50 = ≥2.5× median)"
            >
              <Input
                id="pg-severe-high"
                value={severeHigh}
                onChange={(e) => setSevereHigh(e.target.value)}
              />
            </FormField>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
            <p className="flex items-center gap-1.5 text-xs text-muted-foreground">
              <ShieldCheck className="h-3.5 w-3.5 text-success" />
              Winning prices are always prioritized over unaccepted submitted
              bids.
            </p>
            <Button
              type="submit"
              variant="default"
              size="sm"
              isLoading={isSaving}
              leftIcon={<Save className="h-4 w-4" />}
            >
              Save Thresholds
            </Button>
          </div>
        </form>
      </SmoothReveal>

      {/* Learned Profiles Explorer */}
      <div className="space-y-3">
        <div className="flex flex-col gap-2.5 bg-muted p-4 sm:flex-row sm:items-center">
          <div className="flex-1">
            <SearchInput
              value={searchInput}
              onValueChange={setSearchInput}
              placeholder="Search SKU, device model, OEM, or disposition grade…"
              aria-label="Search learned price profiles"
            />
          </div>
          <div className="w-full sm:w-48">
            <Select
              ariaLabel="Filter by match tier"
              options={TIER_OPTIONS}
              value={matchTier}
              onValueChange={(next) => {
                if (next === matchTier) return;
                setMatchTier(next);
                setPage(1);
              }}
            />
          </div>
          <div className="w-full sm:w-48">
            <Select
              ariaLabel="Filter by observation source"
              options={OBS_TYPE_OPTIONS}
              value={obsType}
              onValueChange={(next) => {
                if (next === obsType) return;
                setObsType(next);
                setPage(1);
              }}
            />
          </div>
        </div>

        <ApiErrorBanner error={profilesError} />

        <DataTableShell
          isLoading={isLoadingProfiles && profiles.length === 0}
          isEmpty={
            !isLoadingProfiles && profiles.length === 0 && !profilesError
          }
          emptyTitle="No learned price ranges yet"
          emptyDescription="Click 'Learn / Recalculate Ranges' to analyze existing bids and won results, or submit new bids to start learning automatically."
          pagination={pagination}
          onPageChange={(nextPage) => setPage(nextPage)}
        >
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead>
                <tr className="bg-secondary text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                  <th className="px-3.5 py-3">Item / Comparable Group</th>
                  <th className="px-3.5 py-3">Tier &amp; Source</th>
                  <th className="px-3.5 py-3 text-right">Samples</th>
                  <th className="px-3.5 py-3 text-right">Min</th>
                  <th className="px-3.5 py-3 text-right">Typical (P25–P75)</th>
                  <th className="px-3.5 py-3 text-right">Median</th>
                  <th className="px-3.5 py-3 text-right">Max</th>
                  <th className="px-3.5 py-3 text-right">Inspect</th>
                </tr>
              </thead>
              <tbody>
                {profiles.map((prof, idx) => (
                  <tr
                    key={prof.id}
                    className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                  >
                    <td className="max-w-[280px] px-3.5 py-3 align-top">
                      <p className="font-semibold text-foreground">
                        {prof.display_label || prof.comparable_key}
                      </p>
                      <p className="mt-0.5 truncate font-mono text-[11px] text-muted-foreground">
                        {prof.comparable_key}
                      </p>
                    </td>
                    <td className="whitespace-nowrap px-3.5 py-3 align-top">
                      <div className="flex flex-col items-start gap-1">
                        <Badge variant="outline">{prof.match_tier_label}</Badge>
                        <Badge
                          variant={
                            prof.observation_type === "winning_price"
                              ? "success"
                              : prof.observation_type === "final_price"
                                ? "info"
                                : "secondary"
                          }
                        >
                          {prof.observation_type.replace("_", " ")}
                        </Badge>
                      </div>
                    </td>
                    <td className="whitespace-nowrap px-3.5 py-3 text-right align-top font-mono font-semibold tabular-nums">
                      {prof.observation_count}
                    </td>
                    <td className="whitespace-nowrap px-3.5 py-3 text-right align-top font-mono tabular-nums text-muted-foreground">
                      {formatUsd(prof.min_price)}
                    </td>
                    <td className="whitespace-nowrap px-3.5 py-3 text-right align-top font-mono font-medium tabular-nums text-foreground">
                      {formatUsd(prof.p25_price)} – {formatUsd(prof.p75_price)}
                    </td>
                    <td className="whitespace-nowrap px-3.5 py-3 text-right align-top font-mono font-semibold tabular-nums text-primary">
                      {formatUsd(prof.median_price)}
                    </td>
                    <td className="whitespace-nowrap px-3.5 py-3 text-right align-top font-mono tabular-nums text-muted-foreground">
                      {formatUsd(prof.max_price)}
                    </td>
                    <td className="whitespace-nowrap px-3.5 py-3 text-right align-top">
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        leftIcon={<Eye className="h-3.5 w-3.5" />}
                        onClick={() => setInspectProfile(prof)}
                      >
                        History
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </DataTableShell>
      </div>

      {/* Underlying Observations Inspector Drawer */}
      <Sheet
        open={Boolean(inspectProfile)}
        onOpenChange={(open) => {
          if (!open) setInspectProfile(null);
        }}
        side="right"
        title={
          inspectProfile
            ? inspectProfile.display_label || inspectProfile.comparable_key
            : "Price Observations"
        }
        description={
          inspectProfile
            ? `${inspectProfile.match_tier_label} · ${inspectProfile.observation_type.replace("_", " ")} · Exclude bad anomalies to keep ranges accurate.`
            : undefined
        }
        className="sm:max-w-lg"
      >
        <SmoothReveal
          isLoading={isLoadingObs}
          skeleton={
            <div className="space-y-2">
              {[1, 2, 3, 4].map((i) => (
                <Skeleton key={i} className="h-16 w-full" />
              ))}
            </div>
          }
        >
          {obsError ? (
            <ApiErrorBanner error={obsError} />
          ) : observations.length === 0 ? (
            <p className="bg-muted p-4 text-xs text-muted-foreground">
              No underlying price observations found.
            </p>
          ) : (
            <div className="space-y-1.5">
              {observations.map((obs) => (
                <div
                  key={obs.id}
                  className={`flex items-center justify-between gap-3 p-3.5 text-xs ${
                    obs.is_excluded ? "bg-destructive-soft" : "bg-muted"
                  }`}
                >
                  <div className="min-w-0 space-y-0.5">
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-sm font-semibold tabular-nums text-foreground">
                        {formatUsd(obs.price)}
                      </span>
                      {obs.is_excluded ? (
                        <Badge variant="destructive">Excluded</Badge>
                      ) : null}
                    </div>
                    <p className="truncate text-[11px] text-muted-foreground">
                      {obs.source_reference ?? "Historical record"} ·{" "}
                      {formatAuctionDateCompact(obs.observed_at)}
                    </p>
                  </div>
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    isLoading={togglingObsId === obs.id}
                    leftIcon={
                      obs.is_excluded ? (
                        <RotateCcw className="h-3.5 w-3.5" />
                      ) : (
                        <Ban className="h-3.5 w-3.5" />
                      )
                    }
                    onClick={() => handleToggleObservationExcluded(obs)}
                  >
                    {obs.is_excluded ? "Restore" : "Exclude"}
                  </Button>
                </div>
              ))}
            </div>
          )}
        </SmoothReveal>
      </Sheet>
    </section>
  );
}
