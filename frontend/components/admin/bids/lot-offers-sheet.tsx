"use client";

import * as React from "react";
import { AlertTriangle, CheckCircle2, RotateCcw, Save } from "lucide-react";

import { formatAuctionDateTime } from "@/components/admin/auctions/auction-ui-helpers";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { CurrencyInput } from "@/components/ui/currency-input";
import { Input } from "@/components/ui/input";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { biddingApi } from "@/lib/bidding";
import { formatCurrency } from "@/lib/utils";
import type { AdminAggregatedBid, CompetingBid } from "@/types/domain";

interface LotOffersProps {
  lot: AdminAggregatedBid;
  reloadTick: number;
  onChanged: () => void;
}

function LotOffers({ lot, reloadTick, onChanged }: LotOffersProps) {
  const { toast } = useToast();
  const [bids, setBids] = React.useState<CompetingBid[] | null>(null);
  const [reason, setReason] = React.useState("");
  const [price, setPrice] = React.useState(lot.adjusted_unit_price ?? "");
  const [busyKey, setBusyKey] = React.useState<string | null>(null);

  React.useEffect(() => {
    const controller = new AbortController();
    biddingApi
      .listCompetingBids(lot.auction_item_id, controller.signal)
      .then((res) => setBids(res.data))
      .catch(() => {
        if (!controller.signal.aborted) setBids([]);
      });
    return () => controller.abort();
  }, [lot.auction_item_id, reloadTick]);

  async function run(
    key: string,
    action: () => Promise<unknown>,
    message: string,
  ) {
    setBusyKey(key);
    try {
      await action();
      onChanged();
      toast({ variant: "success", title: message });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Could not save the change",
        description: getErrorMessage(err),
      });
    } finally {
      setBusyKey(null);
    }
  }

  const isManualPrice = lot.deduction_scope === "manual";
  const priceChanged = price.trim() !== (lot.adjusted_unit_price ?? "");

  return (
    <div className="space-y-5">
      {lot.has_tie && !lot.has_tie_override ? (
        <Alert variant="warning">
          <AlertTitle className="flex items-center gap-1.5">
            <AlertTriangle className="h-4 w-4" />
            <span>{lot.tied_bid_count} bidders are tied</span>
          </AlertTitle>
          <AlertDescription>
            The earliest bid wins unless you choose another one below.
          </AlertDescription>
        </Alert>
      ) : null}

      <section className="space-y-3 bg-muted p-4">
        <FormField
          id="submission-price"
          label="Unit price sent to Verizon"
          hint={
            isManualPrice
              ? "Set by hand for this lot."
              : "Worked out from the winning bid and your commission."
          }
        >
          <CurrencyInput
            id="submission-price"
            value={price}
            onValueChange={setPrice}
          />
        </FormField>
        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            size="sm"
            disabled={!priceChanged || !price.trim() || busyKey !== null}
            isLoading={busyKey === "price"}
            leftIcon={<Save className="h-3.5 w-3.5" />}
            onClick={() =>
              void run(
                "price",
                () =>
                  biddingApi.setSubmissionPrice(
                    lot.auction_item_id,
                    price.trim(),
                  ),
                "Verizon price saved",
              )
            }
          >
            Save Price
          </Button>
          {isManualPrice ? (
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={busyKey !== null}
              isLoading={busyKey === "price-reset"}
              leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
              onClick={() =>
                void run(
                  "price-reset",
                  () => biddingApi.setSubmissionPrice(lot.auction_item_id, null),
                  "Back to the commission price",
                )
              }
            >
              Use Commission Price
            </Button>
          ) : null}
        </div>
      </section>

      <section className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold text-foreground">Bids</h3>
          {lot.has_tie_override ? (
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={busyKey !== null}
              isLoading={busyKey === "winner-reset"}
              leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
              onClick={() =>
                void run(
                  "winner-reset",
                  () => biddingApi.clearWinnerOverride(lot.auction_item_id),
                  "Winner is chosen automatically again",
                )
              }
            >
              Choose Automatically
            </Button>
          ) : null}
        </div>

        {lot.bid_count > 1 ? (
          <FormField id="winner-reason" label="Reason for a change" optional>
            <Input
              id="winner-reason"
              value={reason}
              sanitizer="text"
              maxLength={250}
              placeholder="Kept in the audit log"
              onValueChange={setReason}
            />
          </FormField>
        ) : null}

        <SmoothReveal
          isLoading={bids === null}
          skeleton={
            <div className="space-y-2">
              <Skeleton className="h-20 w-full" />
              <Skeleton className="h-20 w-full" />
            </div>
          }
        >
          <div className="space-y-2.5">
            {(bids ?? []).map((bid) => (
              <div
                key={bid.bid_item_id}
                className={`space-y-2 p-3.5 text-xs ${
                  bid.is_current_winner ? "bg-primary-soft" : "bg-muted"
                }`}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <p className="truncate text-sm font-bold text-foreground">
                      {bid.username}
                    </p>
                    <p className="truncate text-[11px] text-muted-foreground">
                      {bid.company_name ?? bid.full_name}
                    </p>
                  </div>
                  <p className="font-mono text-base font-bold tabular-nums text-primary">
                    {formatCurrency(bid.unit_offer_price)}
                  </p>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    {bid.is_current_winner ? (
                      <Badge variant="success">
                        <CheckCircle2 className="h-3 w-3" />
                        <span>Winner</span>
                      </Badge>
                    ) : null}
                    {bid.is_tie_override ? (
                      <Badge variant="info">Chosen by hand</Badge>
                    ) : null}
                    {bid.price_warning_triggered ? (
                      <span
                        title={
                          bid.price_warning_summary ??
                          "Outside historical price range"
                        }
                      >
                        <Badge variant="warning">Price Outlier</Badge>
                      </span>
                    ) : null}
                    {bid.revision_count > 0 ? (
                      <span className="text-[11px] text-muted-foreground">
                        {bid.revision_count} change
                        {bid.revision_count === 1 ? "" : "s"}
                      </span>
                    ) : null}
                  </div>
                  <span className="text-[11px] text-muted-foreground">
                    {formatAuctionDateTime(bid.submitted_at)}
                  </span>
                </div>

                {!bid.is_current_winner ? (
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    disabled={busyKey !== null}
                    isLoading={busyKey === bid.bid_item_id}
                    onClick={() =>
                      void run(
                        bid.bid_item_id,
                        () =>
                          biddingApi.setTieOverride(lot.auction_item_id, {
                            selected_bid_item_id: bid.bid_item_id,
                            reason: reason.trim() || undefined,
                            force: true,
                          }),
                        `${bid.username} now wins this lot`,
                      )
                    }
                  >
                    Make {bid.username} the Winner
                  </Button>
                ) : null}
              </div>
            ))}
          </div>
        </SmoothReveal>
      </section>
    </div>
  );
}

export interface LotOffersSheetProps {
  lot: AdminAggregatedBid | null;
  reloadTick: number;
  onClose: () => void;
  onChanged: () => void;
}

/** All bids on one lot, with control over its winner and the price sent to Verizon. */
export function LotOffersSheet({
  lot,
  reloadTick,
  onClose,
  onChanged,
}: LotOffersSheetProps) {
  return (
    <Sheet
      open={lot !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={lot ? `Listing ${lot.source_item_id}` : undefined}
      description={
        lot
          ? `${lot.original_stem} · ${lot.description ?? ""} · Qty ${lot.quantity}`
          : undefined
      }
    >
      {lot ? (
        <LotOffers
          key={`${lot.auction_item_id}:${lot.adjusted_unit_price ?? ""}`}
          lot={lot}
          reloadTick={reloadTick}
          onChanged={onChanged}
        />
      ) : null}
    </Sheet>
  );
}
