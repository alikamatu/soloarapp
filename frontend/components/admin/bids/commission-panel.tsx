"use client";

import * as React from "react";
import {
  AlertTriangle,
  EyeOff,
  MinusCircle,
  RotateCcw,
  Save,
} from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { biddingApi } from "@/lib/bidding";
import { sanitizeCurrencyInput } from "@/lib/sanitize";
import type { AuctionDeductions, WinnerRule } from "@/types/domain";

const WINNER_RULES: { value: WinnerRule; label: string; description: string }[] =
  [
    {
      value: "highest_bid",
      label: "Highest original bid",
      description: "The bidder who offered the most wins the lot.",
    },
    {
      value: "highest_after_commission",
      label: "Highest after commission",
      description: "The bid that sends Verizon the most wins the lot.",
    },
  ];

interface AmountInputProps {
  id: string;
  label: string;
  value: string;
  placeholder: string;
  tag?: string;
  onChange: (value: string) => void;
}

function AmountInput({
  id,
  label,
  value,
  placeholder,
  tag,
  onChange,
}: AmountInputProps) {
  return (
    <div className="space-y-2 bg-card p-3.5">
      <div className="flex min-h-6 items-center justify-between gap-2">
        <label
          htmlFor={id}
          className="truncate text-xs font-bold text-foreground"
        >
          {label}
        </label>
        {tag ? <Badge variant="outline">{tag}</Badge> : null}
      </div>
      <div className="flex items-center bg-input px-2.5">
        <span className="select-none font-mono text-xs text-muted-foreground">
          -$
        </span>
        <input
          id={id}
          type="text"
          inputMode="decimal"
          value={value}
          placeholder={placeholder}
          onChange={(e) => onChange(sanitizeCurrencyInput(e.target.value))}
          className="h-11 w-full bg-input px-1.5 font-mono text-sm font-semibold tabular-nums text-foreground outline-none placeholder:text-muted-foreground sm:h-9"
        />
      </div>
    </div>
  );
}

interface CommissionFormProps {
  auctionId: string;
  deductions: AuctionDeductions;
  skippedCount: number;
  onSaved: () => void;
}

function CommissionForm({
  auctionId,
  deductions,
  skippedCount,
  onSaved,
}: CommissionFormProps) {
  const { toast } = useToast();
  const [globalAmount, setGlobalAmount] = React.useState(
    deductions.global_deduction ?? "",
  );
  const [byFile, setByFile] = React.useState<Record<string, string>>(() =>
    Object.fromEntries(
      deductions.files.map((f) => [f.import_id, f.override_amount ?? ""]),
    ),
  );
  const [byBidder, setByBidder] = React.useState<Record<string, string>>(() =>
    Object.fromEntries(
      deductions.bidders.map((b) => [b.customer_id, b.override_amount ?? ""]),
    ),
  );
  const [winnerRule, setWinnerRule] = React.useState(deductions.winner_rule);
  const [isSaving, setIsSaving] = React.useState(false);
  const [error, setError] = React.useState<unknown>(null);

  const hasAny =
    deductions.global_deduction !== null ||
    deductions.files.some((f) => f.override_amount !== null) ||
    deductions.bidders.some((b) => b.override_amount !== null);
  const inherited = globalAmount.trim() ? `Uses $${globalAmount}` : "0.00";

  async function run(action: () => Promise<unknown>, message: string) {
    setError(null);
    setIsSaving(true);
    try {
      await action();
      onSaved();
      toast({ variant: "success", title: message });
    } catch (err) {
      setError(err);
    } finally {
      setIsSaving(false);
    }
  }

  function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    void run(
      () =>
        biddingApi.updateAuctionDeductions(auctionId, {
          global_deduction: globalAmount.trim() || null,
          file_deductions: deductions.files.map((f) => ({
            import_id: f.import_id,
            deduction_amount: byFile[f.import_id]?.trim() || null,
          })),
          customer_deductions: deductions.bidders.map((b) => ({
            customer_id: b.customer_id,
            deduction_amount: byBidder[b.customer_id]?.trim() || null,
          })),
          winner_rule: winnerRule,
        }),
      "Commission saved",
    );
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-5 bg-muted p-4 sm:p-5">
      <div className="space-y-1">
        <div className="flex flex-wrap items-center gap-2">
          <MinusCircle className="h-4 w-4 text-primary" />
          <h3 className="text-sm font-semibold text-foreground">Commission</h3>
          <Badge variant="secondary">
            <EyeOff className="h-3 w-3" />
            <span>Never shown to bidders</span>
          </Badge>
        </div>
        <p className="text-xs text-muted-foreground">
          Taken off each unit before prices go to Verizon and added back when
          awards return. A bidder&apos;s own amount is used first, then the
          file&apos;s, then the amount for everyone. Leave a box blank to
          inherit, or enter 0 for no commission.
        </p>
      </div>

      {error ? <ApiErrorBanner error={error} /> : null}

      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
        <AmountInput
          id="commission-global"
          label="Everyone, per unit"
          value={globalAmount}
          placeholder="0.00"
          onChange={setGlobalAmount}
        />
      </div>

      <section className="space-y-2">
        <h4 className="text-xs font-semibold text-foreground">Per bidder</h4>
        {deductions.bidders.length > 0 ? (
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
            {deductions.bidders.map((b) => (
              <AmountInput
                key={b.customer_id}
                id={`commission-bidder-${b.customer_id}`}
                label={b.label}
                tag={b.is_offline ? "Offline" : undefined}
                value={byBidder[b.customer_id] ?? ""}
                placeholder={inherited}
                onChange={(value) =>
                  setByBidder((prev) => ({ ...prev, [b.customer_id]: value }))
                }
              />
            ))}
          </div>
        ) : (
          <p className="text-xs text-muted-foreground">
            Bidders appear here once they have bids on this auction.
          </p>
        )}
      </section>

      <section className="space-y-2">
        <h4 className="text-xs font-semibold text-foreground">Per file</h4>
        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
          {deductions.files.map((f) => (
            <AmountInput
              key={f.import_id}
              id={`commission-file-${f.import_id}`}
              label={f.original_stem}
              value={byFile[f.import_id] ?? ""}
              placeholder={inherited}
              onChange={(value) =>
                setByFile((prev) => ({ ...prev, [f.import_id]: value }))
              }
            />
          ))}
        </div>
      </section>

      <fieldset className="space-y-2">
        <legend className="text-xs font-semibold text-foreground">
          Who wins a lot
        </legend>
        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          {WINNER_RULES.map((rule) => {
            const active = winnerRule === rule.value;
            return (
              <button
                key={rule.value}
                type="button"
                aria-pressed={active}
                onClick={() => setWinnerRule(rule.value)}
                className={`space-y-0.5 p-3.5 text-left transition-colors ${
                  active
                    ? "bg-primary text-primary-foreground"
                    : "bg-card text-foreground hover:bg-secondary"
                }`}
              >
                <span className="block text-xs font-semibold">
                  {rule.label}
                </span>
                <span className="block text-[11px]">{rule.description}</span>
              </button>
            );
          })}
        </div>
        <p className="text-[11px] tabular-nums text-muted-foreground">
          {deductions.winner_rule_affected_lots === 0
            ? "With the saved commission, both rules pick the same winners."
            : `With the saved commission, ${deductions.winner_rule_affected_lots} lot(s) would go to a different bidder under the other rule.`}
        </p>
      </fieldset>

      {skippedCount > 0 ? (
        <Alert variant="warning">
          <AlertTitle className="flex items-center gap-1.5">
            <AlertTriangle className="h-4 w-4" />
            <span>{skippedCount} lot(s) priced too low for commission</span>
          </AlertTitle>
          <AlertDescription>
            Their bid is no more than the commission, so the original bid is
            sent to Verizon unchanged.
          </AlertDescription>
        </Alert>
      ) : null}

      <div className="flex flex-wrap justify-end gap-2">
        {hasAny ? (
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={isSaving}
            leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
            onClick={() =>
              void run(
                () => biddingApi.clearAuctionDeductions(auctionId),
                "All commission cleared",
              )
            }
          >
            Clear All
          </Button>
        ) : null}
        <Button
          type="submit"
          size="sm"
          isLoading={isSaving}
          leftIcon={<Save className="h-3.5 w-3.5" />}
        >
          Save Commission
        </Button>
      </div>
    </form>
  );
}

export interface CommissionPanelProps {
  auctionId: string;
  /** Changes whenever bids or rules may have changed. */
  reloadTick: number;
  skippedCount: number;
  onSaved: () => void;
}

/** Commission per unit for everyone, per bidder, and per file, plus the winner rule. */
export function CommissionPanel({
  auctionId,
  reloadTick,
  skippedCount,
  onSaved,
}: CommissionPanelProps) {
  const [deductions, setDeductions] = React.useState<AuctionDeductions | null>(
    null,
  );
  const [error, setError] = React.useState<unknown>(null);

  React.useEffect(() => {
    const controller = new AbortController();
    biddingApi
      .getAuctionDeductions(auctionId, controller.signal)
      .then((res) => {
        setError(null);
        setDeductions(res.data);
      })
      .catch((err) => {
        if (!controller.signal.aborted) setError(err);
      });
    return () => controller.abort();
  }, [auctionId, reloadTick]);

  if (error) return <ApiErrorBanner error={error} />;
  if (!deductions || deductions.auction_id !== auctionId) {
    return <Skeleton className="h-64 w-full" />;
  }

  // Remount only when saved values change, so other edits on the page keep unsaved input.
  const savedValues = JSON.stringify([
    deductions.auction_id,
    deductions.global_deduction,
    deductions.files,
    deductions.bidders,
    deductions.winner_rule,
  ]);
  return (
    <CommissionForm
      key={savedValues}
      auctionId={auctionId}
      deductions={deductions}
      skippedCount={skippedCount}
      onSaved={onSaved}
    />
  );
}
