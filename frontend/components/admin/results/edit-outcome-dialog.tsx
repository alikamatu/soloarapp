"use client";

import * as React from "react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { Button } from "@/components/ui/button";
import { CurrencyInput } from "@/components/ui/currency-input";
import { Dialog } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { resultsApi } from "@/lib/results";
import type { AuctionResultRecord } from "@/types/domain";

interface OutcomeFormProps {
  result: AuctionResultRecord;
  onClose: () => void;
  onSaved: () => void;
}

function OutcomeForm({ result, onClose, onSaved }: OutcomeFormProps) {
  const { toast } = useToast();
  const [outcome, setOutcome] = React.useState<"won" | "lost">(
    result.outcome_status === "won" ? "won" : "lost",
  );
  const [price, setPrice] = React.useState(
    result.final_price ?? result.winning_bid_amount ?? "",
  );
  const [quantity, setQuantity] = React.useState(String(result.quantity));
  const [isSaving, setIsSaving] = React.useState(false);
  const [error, setError] = React.useState<unknown>(null);

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setError(null);
    setIsSaving(true);
    try {
      await resultsApi.editOutcome(
        result.id,
        outcome === "won"
          ? {
              outcome_status: "won",
              unit_price: price.trim() || undefined,
              quantity: Number(quantity) || undefined,
            }
          : { outcome_status: "lost" },
      );
      toast({ variant: "success", title: "Result updated" });
      onSaved();
      onClose();
    } catch (err) {
      setError(err);
      setIsSaving(false);
    }
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-4 pb-3">
      {error ? <ApiErrorBanner error={error} /> : null}
      <Tabs
        value={outcome}
        onValueChange={(value) => setOutcome(value as "won" | "lost")}
        options={[
          { value: "won", label: "Won" },
          { value: "lost", label: "Lost" },
        ]}
      />
      {outcome === "won" ? (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <FormField
            id="outcome-price"
            label="Price the bidder pays"
            hint="Per unit, printed on their invoice"
          >
            <CurrencyInput
              id="outcome-price"
              value={price}
              onValueChange={setPrice}
            />
          </FormField>
          <FormField id="outcome-quantity" label="Units awarded">
            <Input
              id="outcome-quantity"
              value={quantity}
              sanitizer="integer"
              inputMode="numeric"
              onValueChange={setQuantity}
            />
          </FormField>
        </div>
      ) : null}
      <div className="flex justify-end gap-2">
        <Button type="button" variant="secondary" size="sm" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" size="sm" isLoading={isSaving}>
          Save Result
        </Button>
      </div>
    </form>
  );
}

export interface EditOutcomeDialogProps {
  result: AuctionResultRecord | null;
  onClose: () => void;
  onSaved: () => void;
}

/** Corrects one lot's result by hand. */
export function EditOutcomeDialog({
  result,
  onClose,
  onSaved,
}: EditOutcomeDialogProps) {
  return (
    <Dialog
      open={result !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={result ? `Listing ${result.source_item_id}` : ""}
      description={
        result?.winning_username
          ? `Bid by ${result.winning_username}`
          : "Nobody bid on this lot"
      }
    >
      {result ? (
        <OutcomeForm
          key={result.id}
          result={result}
          onClose={onClose}
          onSaved={onSaved}
        />
      ) : null}
    </Dialog>
  );
}
