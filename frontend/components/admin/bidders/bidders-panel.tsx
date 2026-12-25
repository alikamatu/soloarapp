"use client";

import * as React from "react";
import { Plus, Save, Users } from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { biddersApi } from "@/lib/bidders";
import type { Bidder } from "@/types/domain";

function BidderRow({
  bidder,
  onSaved,
}: {
  bidder: Bidder;
  onSaved: () => void;
}) {
  const { toast } = useToast();
  const [shortName, setShortName] = React.useState(bidder.short_name ?? "");
  const [billTo, setBillTo] = React.useState(bidder.bill_to_name);
  const [email, setEmail] = React.useState("");
  const [isSaving, setIsSaving] = React.useState(false);
  const [error, setError] = React.useState<unknown>(null);

  const isDirty =
    shortName.trim() !== (bidder.short_name ?? "") ||
    billTo.trim() !== bidder.bill_to_name ||
    email.trim().length > 0;
  const id = `bidder-${bidder.customer_id}`;

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setError(null);
    setIsSaving(true);
    try {
      await biddersApi.update(bidder.customer_id, {
        short_name: shortName.trim() || undefined,
        bill_to_name: billTo.trim() || undefined,
        login_email: email.trim() || undefined,
      });
      toast({
        variant: "success",
        title: email.trim()
          ? "Login added. They can set a password with “Forgot password”."
          : "Bidder saved",
      });
      onSaved();
    } catch (err) {
      setError(err);
    } finally {
      setIsSaving(false);
    }
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-3 bg-muted p-4">
      <div className="flex items-center justify-between gap-2">
        <p className="min-w-0 truncate text-sm font-semibold text-foreground">
          {bidder.label}
        </p>
        <Badge variant={bidder.is_offline ? "outline" : "secondary"}>
          {bidder.is_offline ? "Offline" : "Platform"}
        </Badge>
      </div>
      {error ? <ApiErrorBanner error={error} /> : null}
      <div className="grid items-end grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-[1fr_1fr_1fr_auto]">
        <FormField id={`${id}-short`} label="Short Name">
          <Input
            id={`${id}-short`}
            value={shortName}
            sanitizer="text"
            maxLength={60}
            placeholder={bidder.label}
            onValueChange={setShortName}
          />
        </FormField>
        <FormField id={`${id}-billto`} label="Bill To Name">
          <Input
            id={`${id}-billto`}
            value={billTo}
            sanitizer="text"
            maxLength={160}
            onValueChange={setBillTo}
          />
        </FormField>
        {bidder.is_offline ? (
          <FormField id={`${id}-email`} label="Give Them a Login" optional>
            <Input
              id={`${id}-email`}
              type="email"
              value={email}
              sanitizer="email"
              placeholder="Email address"
              onValueChange={setEmail}
            />
          </FormField>
        ) : (
          <FormField id={`${id}-email`} label="Login Email">
            <Input id={`${id}-email`} value={bidder.email ?? ""} disabled />
          </FormField>
        )}
        <Button
          type="submit"
          variant={isDirty ? "default" : "secondary"}
          disabled={!isDirty}
          isLoading={isSaving}
          leftIcon={<Save className="h-3.5 w-3.5" />}
        >
          Save
        </Button>
      </div>
    </form>
  );
}

function NewBidderForm({ onSaved }: { onSaved: () => void }) {
  const { toast } = useToast();
  const [shortName, setShortName] = React.useState("");
  const [billTo, setBillTo] = React.useState("");
  const [isSaving, setIsSaving] = React.useState(false);
  const [error, setError] = React.useState<unknown>(null);

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setError(null);
    setIsSaving(true);
    try {
      await biddersApi.create({
        short_name: shortName.trim(),
        bill_to_name: billTo.trim() || undefined,
      });
      setShortName("");
      setBillTo("");
      toast({ variant: "success", title: "Bidder added" });
      onSaved();
    } catch (err) {
      setError(err);
    } finally {
      setIsSaving(false);
    }
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-3 bg-muted p-4">
      <p className="text-sm font-semibold text-foreground">
        Add an offline bidder
      </p>
      {error ? <ApiErrorBanner error={error} /> : null}
      <div className="grid items-end grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-[1fr_1fr_auto]">
        <FormField id="new-bidder-short" label="Short Name" required>
          <Input
            id="new-bidder-short"
            value={shortName}
            sanitizer="text"
            maxLength={60}
            onValueChange={setShortName}
          />
        </FormField>
        <FormField id="new-bidder-billto" label="Bill To Name" optional>
          <Input
            id="new-bidder-billto"
            value={billTo}
            sanitizer="text"
            maxLength={160}
            onValueChange={setBillTo}
          />
        </FormField>
        <Button
          type="submit"
          disabled={!shortName.trim()}
          isLoading={isSaving}
          leftIcon={<Plus className="h-4 w-4" />}
        >
          Add Bidder
        </Button>
      </div>
    </form>
  );
}

/** Names used on bid files and invoices, for platform and offline bidders. */
export function BiddersPanel() {
  const [bidders, setBidders] = React.useState<Bidder[] | null>(null);
  const [error, setError] = React.useState<unknown>(null);
  const [reloadTick, setReloadTick] = React.useState(0);
  const reload = React.useCallback(() => setReloadTick((t) => t + 1), []);

  React.useEffect(() => {
    const controller = new AbortController();
    biddersApi
      .list(controller.signal)
      .then((res) => {
        setError(null);
        setBidders(res.data);
      })
      .catch((err) => {
        if (controller.signal.aborted) return;
        setError(err);
        setBidders([]);
      });
    return () => controller.abort();
  }, [reloadTick]);

  return (
    <div className="space-y-4">
      <p className="text-xs text-muted-foreground">
        The short name goes in filenames, like “Mobi 122226-4T.xlsx”. The Bill
        To name is printed on Award Invoices.
      </p>
      <NewBidderForm onSaved={reload} />
      {error ? <ApiErrorBanner error={error} /> : null}
      <SmoothReveal
        isLoading={bidders === null}
        skeleton={
          <div className="space-y-2">
            <Skeleton className="h-28 w-full" />
            <Skeleton className="h-28 w-full" />
          </div>
        }
      >
        {bidders?.length ? (
          <div className="space-y-2">
            {bidders.map((bidder) => (
              <BidderRow
                key={JSON.stringify(bidder)}
                bidder={bidder}
                onSaved={reload}
              />
            ))}
          </div>
        ) : (
          <EmptyState
            icon={<Users className="h-5 w-5" />}
            title="No bidders yet"
            description="Add one above, or upload a returned sheet on the Bids page."
          />
        )}
      </SmoothReveal>
    </div>
  );
}
