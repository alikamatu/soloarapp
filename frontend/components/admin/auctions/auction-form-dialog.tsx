"use client";

import * as React from "react";
import { Calendar, Globe, Layers, Lock, Plus, Save } from "lucide-react";

import {
  ACCESS_SCOPE_OPTIONS,
  TIMEZONE_OPTIONS,
  combineDateAndTimeToIso,
  formatDateToYmd,
  splitIsoToDateAndTime,
} from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Combobox, type ComboboxOption } from "@/components/ui/combobox";
import { DatePicker } from "@/components/ui/date-picker";
import { Dialog } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/components/ui/toast";
import { isApiClientError } from "@/lib/api";
import { auctionsApi } from "@/lib/auctions";
import { usersApi } from "@/lib/users";
import {
  auctionDescriptionSchema,
  auctionReferenceCodeSchema,
  auctionTitleSchema,
  optionalBatchNameSchema,
  validateWithSchema,
} from "@/lib/validation";
import type {
  AuctionAccessScope,
  AuctionDetail,
  AuctionRecord,
  UserRecord,
} from "@/types/domain";

export interface AuctionFormDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** When provided, edits this auction; otherwise creates a new draft auction. */
  auction?: AuctionRecord | null;
  onSaved: (detail: AuctionDetail) => void;
}

interface InnerFormProps {
  auction?: AuctionRecord | null;
  customers: UserRecord[];
  isLoadingCustomers: boolean;
  onSubmittingChange: (submitting: boolean) => void;
  onClose: () => void;
  onSaved: (detail: AuctionDetail) => void;
}

function AuctionFormInner({
  auction,
  customers,
  isLoadingCustomers,
  onSubmittingChange,
  onClose,
  onSaved,
}: InnerFormProps) {
  const { toast } = useToast();
  const isEdit = Boolean(auction);

  const initialOpens = React.useMemo(
    () => splitIsoToDateAndTime(auction?.opens_at ?? null, "09:00"),
    [auction?.opens_at],
  );
  const initialCloses = React.useMemo(
    () => splitIsoToDateAndTime(auction?.closes_at ?? null, "17:00"),
    [auction?.closes_at],
  );

  const [title, setTitle] = React.useState(auction?.title ?? "");
  const [referenceCode, setReferenceCode] = React.useState(
    auction?.reference_code ?? "",
  );
  const [description, setDescription] = React.useState(
    auction?.description ?? "",
  );
  const [timezone, setTimezone] = React.useState(
    auction?.timezone ?? "America/New_York",
  );
  const [accessScope, setAccessScope] = React.useState<AuctionAccessScope>(
    auction?.access_scope ?? "all_customers",
  );
  const [selectedCustomerIds, setSelectedCustomerIds] = React.useState<
    string[]
  >([]);

  const [opensDate, setOpensDate] = React.useState<Date | undefined>(
    initialOpens.date,
  );
  const [opensTime, setOpensTime] = React.useState(initialOpens.time);
  const [closesDate, setClosesDate] = React.useState<Date | undefined>(
    initialCloses.date,
  );
  const [closesTime, setClosesTime] = React.useState(initialCloses.time);

  const [initialBatchName, setInitialBatchName] = React.useState("");
  const [initialBatchDate, setInitialBatchDate] = React.useState<
    Date | undefined
  >(undefined);

  const [touched, setTouched] = React.useState<Record<string, boolean>>({});
  const [serverFieldErrors, setServerFieldErrors] = React.useState<
    Record<string, string>
  >({});
  const [submitError, setSubmitError] = React.useState<unknown>(null);

  const customerOptions: ComboboxOption[] = React.useMemo(
    () =>
      customers.map((customer) => ({
        value: customer.id,
        label: customer.full_name || customer.username || customer.email,
        description: customer.company_name
          ? `${customer.email} · ${customer.company_name}`
          : customer.email,
        keywords: [
          customer.email,
          customer.username ?? "",
          customer.company_name ?? "",
        ],
      })),
    [customers],
  );

  const timezoneOptions = React.useMemo(() => {
    const exists = TIMEZONE_OPTIONS.some((opt) => opt.value === timezone);
    if (exists) return TIMEZONE_OPTIONS;
    return [{ value: timezone, label: timezone }, ...TIMEZONE_OPTIONS];
  }, [timezone]);

  const titleCheck = validateWithSchema(auctionTitleSchema, title);
  const refCheck = validateWithSchema(
    auctionReferenceCodeSchema,
    referenceCode,
  );
  const descCheck = validateWithSchema(auctionDescriptionSchema, description);
  const batchCheck = validateWithSchema(
    optionalBatchNameSchema,
    initialBatchName,
  );

  const opensIso = combineDateAndTimeToIso(opensDate, opensTime);
  const closesIso = combineDateAndTimeToIso(closesDate, closesTime);
  const windowInvalid = Boolean(
    opensIso && closesIso && new Date(closesIso) <= new Date(opensIso),
  );

  const titleError =
    serverFieldErrors.title ??
    (touched.title && !titleCheck.valid ? titleCheck.error : undefined);
  const refError =
    serverFieldErrors.reference_code ??
    (touched.reference_code && !refCheck.valid ? refCheck.error : undefined);
  const descError =
    serverFieldErrors.description ??
    (touched.description && !descCheck.valid ? descCheck.error : undefined);
  const batchError =
    serverFieldErrors.initial_batch_name ??
    (touched.initial_batch_name && !batchCheck.valid
      ? batchCheck.error
      : undefined);
  const closesError =
    serverFieldErrors.closes_at ??
    (windowInvalid
      ? "Closing date and time must be after the opening date and time"
      : undefined);

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setTouched({
      title: true,
      reference_code: true,
      description: true,
      initial_batch_name: true,
    });
    setServerFieldErrors({});
    setSubmitError(null);

    if (
      !titleCheck.valid ||
      !refCheck.valid ||
      !descCheck.valid ||
      (!isEdit && !batchCheck.valid) ||
      windowInvalid
    ) {
      return;
    }

    onSubmittingChange(true);
    try {
      let saved: AuctionDetail;
      if (isEdit && auction) {
        const res = await auctionsApi.update(auction.id, {
          title: titleCheck.value ?? title.trim(),
          reference_code: refCheck.value ?? "",
          description: descCheck.value ?? "",
          timezone,
          access_scope: accessScope,
          opens_at: opensIso,
          clear_opens_at: !opensIso && Boolean(auction.opens_at),
          closes_at: closesIso,
          clear_closes_at: !closesIso && Boolean(auction.closes_at),
        });
        saved = res.data;
        toast({
          variant: "success",
          title: "Auction updated",
          description: `"${saved.title}" changes have been saved.`,
        });
      } else {
        const res = await auctionsApi.create({
          title: titleCheck.value ?? title.trim(),
          reference_code: refCheck.value || undefined,
          description: descCheck.value || undefined,
          timezone,
          access_scope: accessScope,
          opens_at: opensIso,
          closes_at: closesIso,
          customer_ids:
            accessScope === "selected_customers" &&
            selectedCustomerIds.length > 0
              ? selectedCustomerIds
              : undefined,
          initial_batch_name: batchCheck.value || undefined,
          initial_batch_date: batchCheck.value
            ? formatDateToYmd(initialBatchDate)
            : undefined,
        });
        saved = res.data;
        toast({
          variant: "success",
          title: "Draft auction created",
          description: `"${saved.title}" is ready for daily batches and inventory imports.`,
        });
      }

      onSaved(saved);
      onClose();
    } catch (err) {
      if (isApiClientError(err)) {
        setServerFieldErrors(err.getFieldErrors());
      }
      setSubmitError(err);
    } finally {
      onSubmittingChange(false);
    }
  }

  return (
    <form
      id="auction-upsert-form"
      onSubmit={handleSubmit}
      className="space-y-5"
      noValidate
    >
      {submitError ? <ApiErrorBanner error={submitError} /> : null}

      <div className="space-y-4">
        <FormField
          label="Auction Title"
          id="auction-title"
          required
          error={titleError}
          successMessage={
            touched.title && titleCheck.valid && !serverFieldErrors.title
              ? "Title looks good"
              : undefined
          }
          hint="Use a clear Verizon event title visible to administrators and authorized customers."
        >
          <Input
            id="auction-title"
            value={title}
            sanitizer="text"
            maxLength={160}
            placeholder="Verizon Wireless Q4 Flagship Liquidation"
            validationState={
              titleError
                ? "invalid"
                : touched.title && titleCheck.valid
                  ? "valid"
                  : "idle"
            }
            onValueChange={(next) => {
              setTitle(next);
              if (serverFieldErrors.title) {
                setServerFieldErrors((prev) => ({ ...prev, title: "" }));
              }
            }}
            onBlur={() => setTouched((prev) => ({ ...prev, title: true }))}
          />
        </FormField>

        <div className="grid gap-4 sm:grid-cols-2">
          <FormField
            label="Reference Code"
            id="auction-reference-code"
            error={refError}
            hint="Optional unique identifier (auto-uppercased)."
          >
            <Input
              id="auction-reference-code"
              value={referenceCode}
              sanitizer="referenceCode"
              maxLength={64}
              placeholder="VZ-2026-Q4-01"
              className="font-mono uppercase"
              validationState={
                refError
                  ? "invalid"
                  : touched.reference_code &&
                      referenceCode.length > 0 &&
                      refCheck.valid
                    ? "valid"
                    : "idle"
              }
              onValueChange={(next) => {
                setReferenceCode(next);
                if (serverFieldErrors.reference_code) {
                  setServerFieldErrors((prev) => ({
                    ...prev,
                    reference_code: "",
                  }));
                }
              }}
              onBlur={() =>
                setTouched((prev) => ({ ...prev, reference_code: true }))
              }
            />
          </FormField>

          <FormField
            label="Auction Timezone"
            id="auction-timezone"
            error={serverFieldErrors.timezone}
            hint="Used when displaying event schedule windows."
          >
            <Select
              id="auction-timezone"
              options={timezoneOptions}
              value={timezone}
              onValueChange={setTimezone}
              ariaLabel="Auction timezone"
            />
          </FormField>
        </div>

        <FormField
          label="Description & Operational Notes"
          id="auction-description"
          error={descError}
          hint="Optional summary of inventory categories, grade expectations, or bidding instructions."
        >
          <Textarea
            id="auction-description"
            rows={3}
            maxLength={2000}
            showCounter
            value={description}
            placeholder="Daily Verizon smartphone & tablet intake batches with grade A–C devices…"
            validationState={descError ? "invalid" : "idle"}
            onValueChange={setDescription}
            onBlur={() =>
              setTouched((prev) => ({ ...prev, description: true }))
            }
          />
        </FormField>
      </div>

      {/* Schedule Window */}
      <div className="space-y-3 bg-muted p-4">
        <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          <Calendar className="h-3.5 w-3.5" />
          <span>Auction Window</span>
        </div>

        <div className="grid gap-4 sm:grid-cols-2">
          <FormField label="Opens At" id="auction-opens-date">
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-[1fr_112px]">
              <DatePicker
                id="auction-opens-date"
                value={opensDate}
                onValueChange={setOpensDate}
                placeholder="Open date"
              />
              <Input
                type="time"
                aria-label="Opening time"
                sanitizer="none"
                value={opensTime}
                disabled={!opensDate}
                onChange={(e) => setOpensTime(e.target.value)}
              />
            </div>
          </FormField>

          <FormField
            label="Closes At"
            id="auction-closes-date"
            error={closesError}
          >
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-[1fr_112px]">
              <DatePicker
                id="auction-closes-date"
                value={closesDate}
                onValueChange={setClosesDate}
                minDate={opensDate}
                placeholder="Close date"
                validationState={closesError ? "invalid" : "idle"}
              />
              <Input
                type="time"
                aria-label="Closing time"
                sanitizer="none"
                value={closesTime}
                disabled={!closesDate}
                validationState={closesError ? "invalid" : "idle"}
                onChange={(e) => setClosesTime(e.target.value)}
              />
            </div>
          </FormField>
        </div>
      </div>

      {/* Publication Controls */}
      <div className="space-y-3 bg-muted p-4">
        <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          {accessScope === "selected_customers" ? (
            <Lock className="h-3.5 w-3.5" />
          ) : (
            <Globe className="h-3.5 w-3.5" />
          )}
          <span>Publication Visibility</span>
        </div>

        <FormField
          label="Customer Access Scope"
          id="auction-access-scope"
          error={serverFieldErrors.access_scope}
        >
          <Select
            id="auction-access-scope"
            value={accessScope}
            options={ACCESS_SCOPE_OPTIONS}
            onValueChange={(next) => setAccessScope(next as AuctionAccessScope)}
            ariaLabel="Customer access scope"
          />
        </FormField>

        {!isEdit && accessScope === "selected_customers" ? (
          <FormField
            label="Initial Assigned Customers"
            id="auction-initial-customers"
            error={serverFieldErrors.customer_ids}
            hint={
              isLoadingCustomers
                ? "Loading active customers…"
                : "Assign customers now or manage assignments later in Publication & Access before publishing."
            }
          >
            <Combobox
              id="auction-initial-customers"
              multiple
              options={customerOptions}
              values={selectedCustomerIds}
              onValuesChange={setSelectedCustomerIds}
              placeholder={
                isLoadingCustomers
                  ? "Loading active customers…"
                  : "Select authorized customers…"
              }
              searchPlaceholder="Search by name, username, email, or company…"
              emptyText="No active customer accounts found"
              disabled={isLoadingCustomers}
            />
          </FormField>
        ) : null}

        {isEdit && accessScope === "selected_customers" ? (
          <Alert variant="info">
            <AlertTitle>Manage customer list in Publication &amp; Access</AlertTitle>
            <AlertDescription>
              After saving, open the auction drawer&apos;s Publication &amp;
              Access tab to add or remove individual customer grants.
            </AlertDescription>
          </Alert>
        ) : null}
      </div>

      {/* Optional Initial Daily Batch (Create Mode Only) */}
      {!isEdit ? (
        <div className="space-y-3 bg-muted p-4">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
            <Layers className="h-3.5 w-3.5" />
            <span>Optional Initial Daily Batch</span>
          </div>
          <p className="text-xs leading-relaxed text-muted-foreground">
            Optionally create the first daily intake batch right away so Excel
            imports can be attached immediately.
          </p>

          <div className="grid gap-4 sm:grid-cols-2">
            <FormField
              label="First Batch Name"
              id="auction-initial-batch-name"
              error={batchError}
            >
              <Input
                id="auction-initial-batch-name"
                value={initialBatchName}
                sanitizer="text"
                maxLength={120}
                placeholder="Day 1 Intake"
                validationState={batchError ? "invalid" : "idle"}
                onValueChange={setInitialBatchName}
                onBlur={() =>
                  setTouched((prev) => ({
                    ...prev,
                    initial_batch_name: true,
                  }))
                }
              />
            </FormField>

            <FormField
              label="Batch Date"
              id="auction-initial-batch-date"
              hint="Applied when a batch name is provided."
            >
              <DatePicker
                id="auction-initial-batch-date"
                value={initialBatchDate}
                onValueChange={setInitialBatchDate}
                placeholder="Optional batch date"
                disabled={!initialBatchName.trim()}
              />
            </FormField>
          </div>
        </div>
      ) : null}

      {/* Hidden submit trigger so Enter submits natively */}
      <button type="submit" className="hidden" aria-hidden="true" />
    </form>
  );
}

export function AuctionFormDialog({
  open,
  onOpenChange,
  auction,
  onSaved,
}: AuctionFormDialogProps) {
  const [customers, setCustomers] = React.useState<UserRecord[] | null>(null);
  const [isSubmitting, setIsSubmitting] = React.useState(false);

  React.useEffect(() => {
    if (!open || auction) return;
    const controller = new AbortController();

    usersApi
      .list(
        {
          role: "customer",
          status: "active",
          per_page: 100,
          sort_by: "full_name",
          sort_dir: "asc",
        },
        controller.signal,
      )
      .then((res) => {
        setCustomers(res.data);
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setCustomers([]);
        }
      });

    return () => controller.abort();
  }, [open, auction]);

  const isEdit = Boolean(auction);
  const isLoadingCustomers = open && !isEdit && customers === null;
  const formKey = auction
    ? `edit-${auction.id}-${auction.updated_at}`
    : `create-${open ? "open" : "closed"}`;

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          setIsSubmitting(false);
        }
        onOpenChange(next);
      }}
      title={isEdit ? "Edit Auction" : "Create Draft Auction"}
      description={
        isEdit
          ? "Update schedule, reference code, description, or visibility settings."
          : "Configure a new Verizon auction event in draft status, optionally with an initial daily batch."
      }
      className="sm:max-w-2xl"
      footer={
        <>
          <Button
            type="button"
            variant="ghost"
            disabled={isSubmitting}
            onClick={() => onOpenChange(false)}
          >
            Cancel
          </Button>
          <Button
            type="submit"
            form="auction-upsert-form"
            isLoading={isSubmitting}
            leftIcon={
              isEdit ? (
                <Save className="h-4 w-4" />
              ) : (
                <Plus className="h-4 w-4" />
              )
            }
          >
            {isEdit ? "Save Changes" : "Create Draft Auction"}
          </Button>
        </>
      }
    >
      <AuctionFormInner
        key={formKey}
        auction={auction}
        customers={customers ?? []}
        isLoadingCustomers={isLoadingCustomers}
        onSubmittingChange={setIsSubmitting}
        onClose={() => onOpenChange(false)}
        onSaved={onSaved}
      />
    </Dialog>
  );
}
