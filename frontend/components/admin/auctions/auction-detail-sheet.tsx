"use client";

import * as React from "react";
import Link from "next/link";
import {
  Archive,
  Calendar,
  CheckCircle2,
  ClipboardCheck,
  Edit3,
  FileSpreadsheet,
  Globe,
  Layers,
  Lock,
  Plus,
  RefreshCw,
  Rocket,
  Save,
  Trash2,
  Users,
  X,
} from "lucide-react";

import {
  ACCESS_SCOPE_OPTIONS,
  accessScopeLabel,
  auctionStatusLabel,
  auctionStatusVariant,
  batchStatusLabel,
  batchStatusVariant,
  formatAuctionDateTime,
  formatBatchDate,
  formatClosingCountdown,
  formatDateToYmd,
  parseYmdToDate,
} from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Combobox, type ComboboxOption } from "@/components/ui/combobox";
import { DatePicker } from "@/components/ui/date-picker";
import { Dialog } from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { auctionsApi } from "@/lib/auctions";
import { usersApi } from "@/lib/users";
import { cn } from "@/lib/utils";
import { batchNameSchema, validateWithSchema } from "@/lib/validation";
import type {
  AuctionAccessScope,
  AuctionBatchRecord,
  AuctionDetail,
  AuctionStatus,
  UserRecord,
} from "@/types/domain";

export interface AuctionDetailSheetProps {
  auctionId: string | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onEdit: (auction: AuctionDetail) => void;
  onMutated: () => void;
}

type DetailTab = "overview" | "batches" | "access";

const LIFECYCLE_STAGES: { status: AuctionStatus; label: string }[] = [
  { status: "draft", label: "Draft" },
  { status: "published", label: "Published" },
  { status: "closed", label: "Closed" },
  { status: "archived", label: "Archived" },
];

function stageRank(status: AuctionStatus): number {
  return LIFECYCLE_STAGES.findIndex((s) => s.status === status);
}

interface AccessControlEditorProps {
  detail: AuctionDetail;
  allCustomers: UserRecord[];
  isLoadingCustomers: boolean;
  onSaved: () => void;
}

function AccessControlEditor({
  detail,
  allCustomers,
  isLoadingCustomers,
  onSaved,
}: AccessControlEditorProps) {
  const { toast } = useToast();
  const [scope, setScope] = React.useState<AuctionAccessScope>(
    detail.access_scope,
  );
  const [selectedIds, setSelectedIds] = React.useState<string[]>(() =>
    detail.selected_customers.map((c) => c.customer_id),
  );
  const [error, setError] = React.useState<unknown>(null);
  const [isSaving, setIsSaving] = React.useState(false);

  const isArchived = detail.status === "archived";

  const customerOptions: ComboboxOption[] = React.useMemo(() => {
    const map = new Map<string, ComboboxOption>();
    for (const c of allCustomers) {
      map.set(c.id, {
        value: c.id,
        label: c.full_name || c.username || c.email,
        description: c.company_name
          ? `${c.email} · ${c.company_name}`
          : c.email,
        keywords: [c.email, c.username ?? "", c.company_name ?? ""],
      });
    }
    // Ensure already-assigned customers remain representable even if suspended/filtered out
    for (const assigned of detail.selected_customers) {
      if (!map.has(assigned.customer_id)) {
        map.set(assigned.customer_id, {
          value: assigned.customer_id,
          label: assigned.full_name || assigned.username || assigned.email,
          description: `${assigned.email} (${assigned.status})`,
          keywords: [assigned.email, assigned.username ?? ""],
        });
      }
    }
    return Array.from(map.values());
  }, [allCustomers, detail.selected_customers]);

  const initialIds = React.useMemo(
    () =>
      detail.selected_customers
        .map((c) => c.customer_id)
        .slice()
        .sort()
        .join(","),
    [detail.selected_customers],
  );
  const currentIds = React.useMemo(
    () => selectedIds.slice().sort().join(","),
    [selectedIds],
  );
  const isDirty = scope !== detail.access_scope || initialIds !== currentIds;

  async function handleSave() {
    setError(null);
    setIsSaving(true);
    try {
      const res = await auctionsApi.updateAccess(detail.id, {
        access_scope: scope,
        customer_ids: scope === "selected_customers" ? selectedIds : [],
      });
      toast({
        variant: "success",
        title: "Publication controls updated",
        description:
          res.data.access_scope === "all_customers"
            ? "All active customers will have access when published."
            : `${res.data.customers.length} customer account(s) assigned.`,
      });
      onSaved();
    } catch (err) {
      setError(err);
    } finally {
      setIsSaving(false);
    }
  }

  return (
    <div className="space-y-4">
      {isArchived ? (
        <Alert variant="info">
          <AlertTitle>Archived auction</AlertTitle>
          <AlertDescription>
            Publication access controls are locked once an auction is archived.
          </AlertDescription>
        </Alert>
      ) : null}

      {error ? <ApiErrorBanner error={error} /> : null}

      <div className="space-y-4 bg-muted p-4">
        <FormField
          label="Visibility Scope"
          id="sheet-access-scope"
          hint="Control whether all active customers or only selected accounts can access this auction."
        >
          <Select
            id="sheet-access-scope"
            value={scope}
            options={ACCESS_SCOPE_OPTIONS}
            disabled={isArchived || isSaving}
            onValueChange={(next) => setScope(next as AuctionAccessScope)}
            ariaLabel="Visibility scope"
          />
        </FormField>

        {scope === "selected_customers" ? (
          <FormField
            label="Assigned Customers"
            id="sheet-assigned-customers"
            hint={
              detail.status === "published"
                ? "At least one customer must remain assigned while this restricted auction is published."
                : "Assign at least one customer before publishing a restricted auction."
            }
          >
            <Combobox
              id="sheet-assigned-customers"
              multiple
              options={customerOptions}
              values={selectedIds}
              onValuesChange={setSelectedIds}
              disabled={isArchived || isSaving || isLoadingCustomers}
              placeholder={
                isLoadingCustomers
                  ? "Loading active customers…"
                  : "Search and select customers…"
              }
              searchPlaceholder="Search by name, username, email, or company…"
              emptyText="No matching customers found"
            />
          </FormField>
        ) : (
          <Alert variant="success">
            <AlertTitle>Open to all active customers</AlertTitle>
            <AlertDescription>
              Every active, verified customer account can inspect published
              batches and submit bids once this auction is published.
            </AlertDescription>
          </Alert>
        )}

        {!isArchived ? (
          <div className="flex items-center justify-end gap-2 pt-1">
            <Button
              type="button"
              size="sm"
              isLoading={isSaving}
              disabled={!isDirty}
              leftIcon={<Save className="h-3.5 w-3.5" />}
              onClick={handleSave}
            >
              Save Publication Controls
            </Button>
          </div>
        ) : null}
      </div>

      {scope === "selected_customers" ? (
        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              Currently Saved Access Grants ({detail.selected_customers.length})
            </h3>
          </div>

          {detail.selected_customers.length === 0 ? (
            <EmptyState
              title="No customers assigned yet"
              description="Select one or more customers above and save publication controls."
            />
          ) : (
            <div className="space-y-1.5">
              {detail.selected_customers.map((grant) => (
                <div
                  key={grant.customer_id}
                  className="flex items-center justify-between gap-3 bg-muted px-3.5 py-2.5"
                >
                  <div className="min-w-0">
                    <p className="truncate text-sm font-medium text-foreground">
                      {grant.full_name || grant.username || grant.email}
                    </p>
                    <p className="truncate text-xs text-muted-foreground">
                      {grant.email}
                      {grant.company_name ? ` · ${grant.company_name}` : ""}
                    </p>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <Badge
                      variant={
                        grant.status === "active"
                          ? "success"
                          : grant.status === "suspended"
                            ? "destructive"
                            : "warning"
                      }
                    >
                      {grant.status}
                    </Badge>
                    {!isArchived ? (
                      <button
                        type="button"
                        aria-label={`Remove ${grant.email} from selection`}
                        onClick={() =>
                          setSelectedIds((prev) =>
                            prev.filter((id) => id !== grant.customer_id),
                          )
                        }
                        className="flex h-7 w-7 items-center justify-center bg-secondary text-muted-foreground transition-colors hover:bg-destructive-soft hover:text-destructive"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    ) : null}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      ) : null}
    </div>
  );
}

export function AuctionDetailSheet({
  auctionId,
  open,
  onOpenChange,
  onEdit,
  onMutated,
}: AuctionDetailSheetProps) {
  const { toast } = useToast();

  const [detail, setDetail] = React.useState<AuctionDetail | null>(null);
  const [loadError, setLoadError] = React.useState<unknown>(null);
  const [activeTab, setActiveTab] = React.useState<DetailTab>("overview");
  const [reloadTick, setReloadTick] = React.useState(0);

  const [customers, setCustomers] = React.useState<UserRecord[] | null>(null);

  // Batch creation state
  const [newBatchName, setNewBatchName] = React.useState("");
  const [newBatchDate, setNewBatchDate] = React.useState<Date | undefined>(
    undefined,
  );
  const [batchTouched, setBatchTouched] = React.useState(false);
  const [batchError, setBatchError] = React.useState<unknown>(null);
  const [isCreatingBatch, setIsCreatingBatch] = React.useState(false);

  // Inline batch editing state
  const [editingBatchId, setEditingBatchId] = React.useState<string | null>(
    null,
  );
  const [editBatchName, setEditBatchName] = React.useState("");
  const [editBatchDate, setEditBatchDate] = React.useState<Date | undefined>(
    undefined,
  );
  const [busyBatchId, setBusyBatchId] = React.useState<string | null>(null);

  // Lifecycle confirmation modal states
  const [confirmMode, setConfirmMode] = React.useState<
    "publish" | "close" | "archive" | "delete" | null
  >(null);
  const [publishAllBatches, setPublishAllBatches] = React.useState(true);
  const [lifecycleError, setLifecycleError] = React.useState<unknown>(null);
  const [isRunningLifecycle, setIsRunningLifecycle] = React.useState(false);

  React.useEffect(() => {
    if (!open || !auctionId) return;
    const controller = new AbortController();

    auctionsApi
      .get(auctionId, controller.signal)
      .then((res) => {
        setDetail(res.data);
        setLoadError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setLoadError(err);
      });

    return () => controller.abort();
  }, [open, auctionId, reloadTick]);

  // Load active customers lazily when Access tab is opened
  React.useEffect(() => {
    if (!open || activeTab !== "access" || customers !== null) return;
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
  }, [open, activeTab, customers]);

  const isLoading =
    open && Boolean(auctionId) && (!detail || detail.id !== auctionId) && !loadError;

  const currentDetail =
    detail && detail.id === auctionId ? detail : null;

  function triggerReload() {
    setReloadTick((t) => t + 1);
    onMutated();
  }

  async function handleCreateBatch(event: React.FormEvent) {
    event.preventDefault();
    if (!currentDetail) return;
    setBatchTouched(true);
    setBatchError(null);

    const check = validateWithSchema(batchNameSchema, newBatchName);
    if (!check.valid || !check.value) return;

    setIsCreatingBatch(true);
    try {
      await auctionsApi.createBatch(currentDetail.id, {
        batch_name: check.value,
        batch_date: formatDateToYmd(newBatchDate),
      });
      setNewBatchName("");
      setNewBatchDate(undefined);
      setBatchTouched(false);
      toast({
        variant: "success",
        title: "Daily batch added",
        description: `Batch "${check.value}" created in draft status.`,
      });
      triggerReload();
    } catch (err) {
      setBatchError(err);
    } finally {
      setIsCreatingBatch(false);
    }
  }

  function startEditingBatch(batch: AuctionBatchRecord) {
    setEditingBatchId(batch.id);
    setEditBatchName(batch.batch_name);
    setEditBatchDate(parseYmdToDate(batch.batch_date));
    setBatchError(null);
  }

  async function handleSaveBatchEdit(batch: AuctionBatchRecord) {
    if (!currentDetail) return;
    const check = validateWithSchema(batchNameSchema, editBatchName);
    if (!check.valid || !check.value) {
      toast({
        variant: "destructive",
        title: "Invalid batch name",
        description: check.error ?? "Batch name must be at least 2 characters.",
      });
      return;
    }

    setBusyBatchId(batch.id);
    setBatchError(null);
    try {
      const nextDate = formatDateToYmd(editBatchDate);
      await auctionsApi.updateBatch(currentDetail.id, batch.id, {
        batch_name: check.value,
        batch_date: nextDate,
        clear_batch_date: !nextDate && Boolean(batch.batch_date),
      });
      setEditingBatchId(null);
      toast({
        variant: "success",
        title: "Batch updated",
        description: `"${check.value}" changes saved.`,
      });
      triggerReload();
    } catch (err) {
      setBatchError(err);
    } finally {
      setBusyBatchId(null);
    }
  }

  async function handleToggleBatchReview(batch: AuctionBatchRecord) {
    if (!currentDetail) return;
    const nextStatus =
      batch.status === "draft" ? "ready_for_review" : "draft";
    setBusyBatchId(batch.id);
    setBatchError(null);
    try {
      await auctionsApi.updateBatch(currentDetail.id, batch.id, {
        status: nextStatus,
      });
      toast({
        variant: "info",
        title:
          nextStatus === "ready_for_review"
            ? "Batch marked ready for review"
            : "Batch returned to draft",
        description: `"${batch.batch_name}" updated.`,
      });
      triggerReload();
    } catch (err) {
      setBatchError(err);
    } finally {
      setBusyBatchId(null);
    }
  }

  async function handlePublishBatch(batch: AuctionBatchRecord) {
    if (!currentDetail) return;
    setBusyBatchId(batch.id);
    setBatchError(null);
    try {
      await auctionsApi.publishBatch(currentDetail.id, batch.id);
      toast({
        variant: "success",
        title: "Batch published",
        description: `"${batch.batch_name}" and its draft items are now live.`,
      });
      triggerReload();
    } catch (err) {
      setBatchError(err);
    } finally {
      setBusyBatchId(null);
    }
  }

  async function handleCloseBatch(batch: AuctionBatchRecord) {
    if (!currentDetail) return;
    setBusyBatchId(batch.id);
    setBatchError(null);
    try {
      await auctionsApi.closeBatch(currentDetail.id, batch.id);
      toast({
        variant: "info",
        title: "Batch closed",
        description: `"${batch.batch_name}" and its live items have been closed.`,
      });
      triggerReload();
    } catch (err) {
      setBatchError(err);
    } finally {
      setBusyBatchId(null);
    }
  }

  async function handleDeleteBatch(batch: AuctionBatchRecord) {
    if (!currentDetail) return;
    setBusyBatchId(batch.id);
    setBatchError(null);
    try {
      await auctionsApi.deleteBatch(currentDetail.id, batch.id);
      toast({
        variant: "success",
        title: "Draft batch deleted",
        description: `"${batch.batch_name}" was removed.`,
      });
      triggerReload();
    } catch (err) {
      setBatchError(err);
    } finally {
      setBusyBatchId(null);
    }
  }

  async function handleConfirmLifecycle() {
    if (!currentDetail || !confirmMode) return;
    setLifecycleError(null);
    setIsRunningLifecycle(true);
    try {
      if (confirmMode === "publish") {
        const res = await auctionsApi.publish(currentDetail.id, {
          publish_all_batches: publishAllBatches,
        });
        toast({
          variant: "success",
          title: "Auction published",
          description: res.data.message,
        });
        setConfirmMode(null);
        triggerReload();
      } else if (confirmMode === "close") {
        const res = await auctionsApi.close(currentDetail.id);
        toast({
          variant: "success",
          title: "Auction closed",
          description: res.data.message,
        });
        setConfirmMode(null);
        triggerReload();
      } else if (confirmMode === "archive") {
        const res = await auctionsApi.archive(currentDetail.id);
        toast({
          variant: "info",
          title: "Auction archived",
          description: res.data.message,
        });
        setConfirmMode(null);
        triggerReload();
      } else if (confirmMode === "delete") {
        await auctionsApi.delete(currentDetail.id);
        toast({
          variant: "success",
          title: "Draft auction deleted",
          description: `"${currentDetail.title}" has been permanently removed.`,
        });
        setConfirmMode(null);
        onMutated();
        onOpenChange(false);
      }
    } catch (err) {
      setLifecycleError(err);
      toast({
        variant: "destructive",
        title: "Action could not be completed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsRunningLifecycle(false);
    }
  }

  const newBatchCheck = validateWithSchema(batchNameSchema, newBatchName);
  const newBatchValidationError =
    batchTouched && !newBatchCheck.valid ? newBatchCheck.error : undefined;

  const restrictedWithoutCustomers = Boolean(
    currentDetail &&
      currentDetail.access_scope === "selected_customers" &&
      currentDetail.selected_customers.length === 0,
  );

  return (
    <>
      <Sheet
        open={open}
        onOpenChange={(next) => {
          if (!next) {
            setEditingBatchId(null);
            setBatchError(null);
          }
          onOpenChange(next);
        }}
        side="right"
        title={currentDetail ? currentDetail.title : "Auction Details"}
        description={
          currentDetail
            ? [
                currentDetail.reference_code
                  ? `Ref ${currentDetail.reference_code}`
                  : "No reference code",
                currentDetail.timezone,
              ].join(" · ")
            : "Loading auction configuration, daily batches, and publication controls"
        }
        className="w-[96vw] max-w-2xl"
      >
        <SmoothReveal
          isLoading={isLoading}
          skeleton={
            <div className="space-y-4">
              <div className="grid grid-cols-4 gap-2">
                {[1, 2, 3, 4].map((i) => (
                  <Skeleton key={i} className="h-10 w-full" />
                ))}
              </div>
              <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                {[1, 2, 3, 4].map((i) => (
                  <Skeleton key={i} className="h-20 w-full" />
                ))}
              </div>
              <Skeleton className="h-40 w-full" />
            </div>
          }
        >
          {loadError ? (
            <div className="space-y-4">
              <ApiErrorBanner error={loadError} />
              <Button
                variant="outline"
                size="sm"
                leftIcon={<RefreshCw className="h-3.5 w-3.5" />}
                onClick={() => setReloadTick((t) => t + 1)}
              >
                Retry
              </Button>
            </div>
          ) : currentDetail ? (
            <div className="space-y-5">
              {/* Top status bar & quick edit */}
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-wrap items-center gap-2">
                  <Badge
                    variant={auctionStatusVariant(currentDetail.status)}
                    dot
                  >
                    {auctionStatusLabel(currentDetail.status)}
                  </Badge>
                  <Badge variant="outline">
                    {currentDetail.access_scope === "selected_customers" ? (
                      <Lock className="h-3 w-3" />
                    ) : (
                      <Globe className="h-3 w-3" />
                    )}
                    <span>{accessScopeLabel(currentDetail.access_scope)}</span>
                  </Badge>
                  {currentDetail.status === "published" &&
                  currentDetail.closes_at ? (
                    <Badge
                      variant={
                        formatClosingCountdown(currentDetail.closes_at).urgent
                          ? "warning"
                          : "secondary"
                      }
                    >
                      {formatClosingCountdown(currentDetail.closes_at).label}
                    </Badge>
                  ) : null}
                </div>

                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    leftIcon={<RefreshCw className="h-3.5 w-3.5" />}
                    onClick={() => setReloadTick((t) => t + 1)}
                  >
                    Refresh
                  </Button>
                  {currentDetail.status !== "archived" ? (
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      leftIcon={<Edit3 className="h-3.5 w-3.5" />}
                      onClick={() => onEdit(currentDetail)}
                    >
                      Edit
                    </Button>
                  ) : null}
                </div>
              </div>

              <Tabs
                variant="segmented"
                value={activeTab}
                onValueChange={(next) => setActiveTab(next as DetailTab)}
                options={[
                  { value: "overview", label: "Overview" },
                  {
                    value: "batches",
                    label: "Batches",
                    count: currentDetail.batches.length,
                  },
                  {
                    value: "access",
                    label: "Publication & Access",
                    count:
                      currentDetail.access_scope === "selected_customers"
                        ? currentDetail.selected_customers.length
                        : undefined,
                  },
                ]}
              />

              {/* TAB 1: OVERVIEW & LIFECYCLE */}
              {activeTab === "overview" ? (
                <div className="space-y-5">
                  {/* Lifecycle Progression */}
                  <div className="space-y-2">
                    <p className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                      Auction Lifecycle
                    </p>
                    <div className="grid grid-cols-4 gap-1">
                      {LIFECYCLE_STAGES.map((stage, idx) => {
                        const currentIdx = stageRank(currentDetail.status);
                        const isCurrent = idx === currentIdx;
                        const isPassed = idx < currentIdx;
                        return (
                          <div
                            key={stage.status}
                            className={cn(
                              "px-2.5 py-2 text-center text-xs font-medium",
                              isCurrent
                                ? "bg-primary text-primary-foreground"
                                : isPassed
                                  ? "bg-success-soft text-success"
                                  : "bg-muted text-muted-foreground",
                            )}
                          >
                            {stage.label}
                          </div>
                        );
                      })}
                    </div>
                  </div>

                  {/* Quick Counters */}
                  <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                    <div className="bg-muted p-3.5">
                      <p className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                        Batches
                      </p>
                      <p className="mt-1 text-xl font-semibold tabular-nums">
                        {currentDetail.batch_count}
                      </p>
                      <p className="text-[11px] text-muted-foreground tabular-nums">
                        {currentDetail.published_batch_count} live
                      </p>
                    </div>
                    <div className="bg-muted p-3.5">
                      <p className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                        Items
                      </p>
                      <p className="mt-1 text-xl font-semibold tabular-nums">
                        {currentDetail.item_count.toLocaleString()}
                      </p>
                      <p className="text-[11px] text-muted-foreground tabular-nums">
                        {currentDetail.published_item_count.toLocaleString()} live
                      </p>
                    </div>
                    <div className="bg-muted p-3.5">
                      <p className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                        Bids
                      </p>
                      <p className="mt-1 text-xl font-semibold tabular-nums">
                        {currentDetail.bid_count.toLocaleString()}
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        {currentDetail.status === "closed" ||
                        currentDetail.status === "archived"
                          ? "Locked"
                          : "Recorded"}
                      </p>
                    </div>
                    <div className="bg-muted p-3.5">
                      <p className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                        Audience
                      </p>
                      <p className="mt-1 text-xl font-semibold tabular-nums">
                        {currentDetail.access_scope === "all_customers"
                          ? "All"
                          : currentDetail.selected_customer_count}
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        {currentDetail.access_scope === "all_customers"
                          ? "Active customers"
                          : "Assigned"}
                      </p>
                    </div>
                  </div>

                  {/* Lifecycle Controls */}
                  {currentDetail.status === "archived" ? (
                    <Alert variant="info">
                      <AlertTitle>Archived historical record</AlertTitle>
                      <AlertDescription>
                        This auction and all its daily batches are archived in
                        read-only mode to preserve historical pricing and audit
                        integrity.
                      </AlertDescription>
                    </Alert>
                  ) : (
                    <div className="space-y-3 bg-muted p-4">
                      <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                        Lifecycle Actions
                      </p>
                      <div className="flex flex-wrap gap-2">
                        {currentDetail.status === "draft" ? (
                          <>
                            <Button
                              type="button"
                              size="sm"
                              leftIcon={<Rocket className="h-3.5 w-3.5" />}
                              onClick={() => {
                                setLifecycleError(null);
                                setPublishAllBatches(true);
                                setConfirmMode("publish");
                              }}
                            >
                              Publish Auction
                            </Button>
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              leftIcon={<Archive className="h-3.5 w-3.5" />}
                              onClick={() => {
                                setLifecycleError(null);
                                setConfirmMode("archive");
                              }}
                            >
                              Archive Draft
                            </Button>
                            {currentDetail.item_count === 0 &&
                            currentDetail.bid_count === 0 ? (
                              <Button
                                type="button"
                                variant="destructive"
                                size="sm"
                                leftIcon={<Trash2 className="h-3.5 w-3.5" />}
                                onClick={() => {
                                  setLifecycleError(null);
                                  setConfirmMode("delete");
                                }}
                              >
                                Delete Draft
                              </Button>
                            ) : null}
                          </>
                        ) : null}

                        {currentDetail.status === "published" ? (
                          <Button
                            type="button"
                            variant="destructive"
                            size="sm"
                            leftIcon={<Lock className="h-3.5 w-3.5" />}
                            onClick={() => {
                              setLifecycleError(null);
                              setConfirmMode("close");
                            }}
                          >
                            Close Auction &amp; Lock Bids
                          </Button>
                        ) : null}

                        {currentDetail.status === "closed" ? (
                          <Button
                            type="button"
                            size="sm"
                            leftIcon={<Archive className="h-3.5 w-3.5" />}
                            onClick={() => {
                              setLifecycleError(null);
                              setConfirmMode("archive");
                            }}
                          >
                            Archive Auction
                          </Button>
                        ) : null}
                      </div>
                    </div>
                  )}

                  {/* Metadata & Schedule */}
                  <div className="space-y-3 bg-muted p-4">
                    <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                      Schedule &amp; Metadata
                    </p>
                    <dl className="grid gap-3 text-sm sm:grid-cols-2">
                      <div>
                        <dt className="text-xs text-muted-foreground">
                          Opens At
                        </dt>
                        <dd className="mt-0.5 font-medium tabular-nums">
                          {formatAuctionDateTime(
                            currentDetail.opens_at,
                            currentDetail.timezone,
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt className="text-xs text-muted-foreground">
                          Closes At
                        </dt>
                        <dd className="mt-0.5 font-medium tabular-nums">
                          {formatAuctionDateTime(
                            currentDetail.closes_at,
                            currentDetail.timezone,
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt className="text-xs text-muted-foreground">
                          Timezone
                        </dt>
                        <dd className="mt-0.5 font-mono text-xs">
                          {currentDetail.timezone}
                        </dd>
                      </div>
                      <div>
                        <dt className="text-xs text-muted-foreground">
                          Created By
                        </dt>
                        <dd className="mt-0.5 truncate">
                          {currentDetail.created_by_email ?? "System"}
                        </dd>
                      </div>
                      {currentDetail.published_at ? (
                        <div>
                          <dt className="text-xs text-muted-foreground">
                            Published At
                          </dt>
                          <dd className="mt-0.5 tabular-nums">
                            {formatAuctionDateTime(currentDetail.published_at)}
                          </dd>
                        </div>
                      ) : null}
                      {currentDetail.closed_at ? (
                        <div>
                          <dt className="text-xs text-muted-foreground">
                            Closed At
                          </dt>
                          <dd className="mt-0.5 tabular-nums">
                            {formatAuctionDateTime(currentDetail.closed_at)}
                          </dd>
                        </div>
                      ) : null}
                      {currentDetail.archived_at ? (
                        <div>
                          <dt className="text-xs text-muted-foreground">
                            Archived At
                          </dt>
                          <dd className="mt-0.5 tabular-nums">
                            {formatAuctionDateTime(currentDetail.archived_at)}
                          </dd>
                        </div>
                      ) : null}
                    </dl>

                    {currentDetail.description ? (
                      <div className="pt-2">
                        <p className="text-xs text-muted-foreground">
                          Description
                        </p>
                        <p className="mt-1 whitespace-pre-wrap text-sm leading-relaxed text-foreground">
                          {currentDetail.description}
                        </p>
                      </div>
                    ) : null}
                  </div>
                </div>
              ) : null}

              {/* TAB 2: DAILY BATCHES */}
              {activeTab === "batches" ? (
                <div className="space-y-4">
                  {batchError ? <ApiErrorBanner error={batchError} /> : null}

                  {currentDetail.status === "draft" ||
                  currentDetail.status === "published" ? (
                    <form
                      onSubmit={handleCreateBatch}
                      className="space-y-3 bg-muted p-4"
                      noValidate
                    >
                      <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                        <Layers className="h-3.5 w-3.5" />
                        <span>Add Daily / Supplemental Batch</span>
                      </div>

                      <div className="grid gap-3 sm:grid-cols-[1fr_180px]">
                        <FormField
                          label="Batch Name"
                          id="new-batch-name"
                          required
                          error={newBatchValidationError}
                        >
                          <Input
                            id="new-batch-name"
                            value={newBatchName}
                            sanitizer="text"
                            maxLength={120}
                            placeholder="Day 2 Verizon Intake"
                            validationState={
                              newBatchValidationError ? "invalid" : "idle"
                            }
                            onValueChange={setNewBatchName}
                            onBlur={() => setBatchTouched(true)}
                          />
                        </FormField>

                        <FormField
                          label="Batch Date"
                          id="new-batch-date"
                        >
                          <DatePicker
                            id="new-batch-date"
                            value={newBatchDate}
                            onValueChange={setNewBatchDate}
                            placeholder="Optional date"
                          />
                        </FormField>
                      </div>

                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <Link
                          href={`/admin/imports?auction_id=${currentDetail.id}`}
                          className="inline-flex items-center gap-1.5 text-xs font-medium text-primary hover:underline"
                        >
                          <FileSpreadsheet className="h-3.5 w-3.5" />
                          <span>Upload Excel / CSV to this auction →</span>
                        </Link>
                        <Button
                          type="submit"
                          size="sm"
                          isLoading={isCreatingBatch}
                          leftIcon={<Plus className="h-3.5 w-3.5" />}
                        >
                          Add Batch
                        </Button>
                      </div>
                    </form>
                  ) : (
                    <Alert variant="info">
                      <AlertTitle>Batches are locked</AlertTitle>
                      <AlertDescription>
                        New batches cannot be added once an auction is closed or
                        archived.
                      </AlertDescription>
                    </Alert>
                  )}

                  {currentDetail.batches.length === 0 ? (
                    <EmptyState
                      title="No batches created yet"
                      description="Create a daily intake batch above to organize Verizon workbook uploads and stage items for publication."
                    />
                  ) : (
                    <div className="space-y-2">
                      {currentDetail.batches.map((batch) => {
                        const isEditing = editingBatchId === batch.id;
                        const isBusy = busyBatchId === batch.id;
                        const canEditBatch =
                          currentDetail.status !== "archived" &&
                          batch.status !== "closed" &&
                          batch.status !== "archived";

                        return (
                          <div key={batch.id} className="bg-muted p-4">
                            {isEditing ? (
                              <div className="space-y-3">
                                <div className="grid gap-3 sm:grid-cols-[1fr_180px]">
                                  <FormField
                                    label="Batch Name"
                                    id={`edit-batch-${batch.id}`}
                                  >
                                    <Input
                                      id={`edit-batch-${batch.id}`}
                                      value={editBatchName}
                                      sanitizer="text"
                                      maxLength={120}
                                      onValueChange={setEditBatchName}
                                    />
                                  </FormField>
                                  <FormField
                                    label="Batch Date"
                                    id={`edit-batch-date-${batch.id}`}
                                  >
                                    <DatePicker
                                      id={`edit-batch-date-${batch.id}`}
                                      value={editBatchDate}
                                      onValueChange={setEditBatchDate}
                                      placeholder="Optional date"
                                    />
                                  </FormField>
                                </div>
                                <div className="flex justify-end gap-2">
                                  <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => setEditingBatchId(null)}
                                  >
                                    Cancel
                                  </Button>
                                  <Button
                                    type="button"
                                    size="sm"
                                    isLoading={isBusy}
                                    leftIcon={<Save className="h-3.5 w-3.5" />}
                                    onClick={() => handleSaveBatchEdit(batch)}
                                  >
                                    Save Batch
                                  </Button>
                                </div>
                              </div>
                            ) : (
                              <div className="space-y-3">
                                <div className="flex flex-wrap items-start justify-between gap-2">
                                  <div className="min-w-0">
                                    <div className="flex flex-wrap items-center gap-2">
                                      <p className="text-sm font-semibold text-foreground">
                                        {batch.batch_name}
                                      </p>
                                      <Badge
                                        variant={batchStatusVariant(
                                          batch.status,
                                        )}
                                        dot
                                      >
                                        {batchStatusLabel(batch.status)}
                                      </Badge>
                                    </div>
                                    <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground tabular-nums">
                                      <span className="inline-flex items-center gap-1">
                                        <Calendar className="h-3 w-3" />
                                        {formatBatchDate(batch.batch_date)}
                                      </span>
                                      <span>
                                        {batch.item_count.toLocaleString()} items (
                                        {batch.published_item_count.toLocaleString()}{" "}
                                        live)
                                      </span>
                                      <span>
                                        {batch.import_count} import
                                        {batch.import_count === 1 ? "" : "s"}
                                      </span>
                                    </div>
                                  </div>

                                  {canEditBatch ? (
                                    <Button
                                      type="button"
                                      variant="ghost"
                                      size="sm"
                                      disabled={isBusy}
                                      leftIcon={
                                        <Edit3 className="h-3.5 w-3.5" />
                                      }
                                      onClick={() => startEditingBatch(batch)}
                                    >
                                      Edit
                                    </Button>
                                  ) : null}
                                </div>

                                <div className="flex flex-wrap items-center gap-2">
                                  {batch.status === "draft" ? (
                                    <Button
                                      type="button"
                                      variant="secondary"
                                      size="sm"
                                      isLoading={isBusy}
                                      leftIcon={
                                        <ClipboardCheck className="h-3.5 w-3.5" />
                                      }
                                      onClick={() =>
                                        handleToggleBatchReview(batch)
                                      }
                                    >
                                      Ready for Review
                                    </Button>
                                  ) : null}

                                  {batch.status === "ready_for_review" ? (
                                    <Button
                                      type="button"
                                      variant="ghost"
                                      size="sm"
                                      isLoading={isBusy}
                                      onClick={() =>
                                        handleToggleBatchReview(batch)
                                      }
                                    >
                                      Return to Draft
                                    </Button>
                                  ) : null}

                                  {(batch.status === "draft" ||
                                    batch.status === "ready_for_review") &&
                                  currentDetail.status === "published" ? (
                                    <Button
                                      type="button"
                                      size="sm"
                                      isLoading={isBusy}
                                      leftIcon={
                                        <Rocket className="h-3.5 w-3.5" />
                                      }
                                      onClick={() => handlePublishBatch(batch)}
                                    >
                                      Publish Batch
                                    </Button>
                                  ) : null}

                                  {batch.status === "published" ? (
                                    <Button
                                      type="button"
                                      variant="outline"
                                      size="sm"
                                      isLoading={isBusy}
                                      leftIcon={
                                        <Lock className="h-3.5 w-3.5" />
                                      }
                                      onClick={() => handleCloseBatch(batch)}
                                    >
                                      Close Batch
                                    </Button>
                                  ) : null}

                                  {batch.status === "draft" &&
                                  batch.item_count === 0 &&
                                  batch.import_count === 0 ? (
                                    <Button
                                      type="button"
                                      variant="destructive"
                                      size="sm"
                                      isLoading={isBusy}
                                      leftIcon={
                                        <Trash2 className="h-3.5 w-3.5" />
                                      }
                                      onClick={() => handleDeleteBatch(batch)}
                                    >
                                      Delete
                                    </Button>
                                  ) : null}
                                </div>
                              </div>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              ) : null}

              {/* TAB 3: PUBLICATION & ACCESS */}
              {activeTab === "access" ? (
                <AccessControlEditor
                  key={`${currentDetail.id}-${currentDetail.updated_at}-${currentDetail.selected_customers.length}`}
                  detail={currentDetail}
                  allCustomers={customers ?? []}
                  isLoadingCustomers={customers === null}
                  onSaved={triggerReload}
                />
              ) : null}
            </div>
          ) : null}
        </SmoothReveal>
      </Sheet>

      {/* Lifecycle Confirmation Dialogs */}
      <Dialog
        open={confirmMode === "publish" && Boolean(currentDetail)}
        onOpenChange={(next) => {
          if (!next) setConfirmMode(null);
        }}
        title="Publish Auction"
        description={
          currentDetail
            ? `Make "${currentDetail.title}" live for ${
                currentDetail.access_scope === "all_customers"
                  ? "all active customers"
                  : `${currentDetail.selected_customers.length} assigned customer(s)`
              }.`
            : undefined
        }
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isRunningLifecycle}
              onClick={() => setConfirmMode(null)}
            >
              Cancel
            </Button>
            {restrictedWithoutCustomers ? (
              <Button
                type="button"
                leftIcon={<Users className="h-4 w-4" />}
                onClick={() => {
                  setConfirmMode(null);
                  setActiveTab("access");
                }}
              >
                Assign Customers
              </Button>
            ) : (
              <Button
                type="button"
                isLoading={isRunningLifecycle}
                leftIcon={<Rocket className="h-4 w-4" />}
                onClick={handleConfirmLifecycle}
              >
                Publish Now
              </Button>
            )}
          </>
        }
      >
        <div className="space-y-4">
          {lifecycleError ? <ApiErrorBanner error={lifecycleError} /> : null}

          {restrictedWithoutCustomers ? (
            <Alert variant="destructive">
              <AlertTitle>Customer assignment required</AlertTitle>
              <AlertDescription>
                This auction is restricted to Selected Customers, but zero
                customers are currently assigned. Assign at least one customer
                in Publication &amp; Access or change visibility to All Active
                Customers.
              </AlertDescription>
            </Alert>
          ) : null}

          {currentDetail && currentDetail.item_count === 0 ? (
            <Alert variant="warning">
              <AlertTitle>No inventory items imported yet</AlertTitle>
              <AlertDescription>
                This auction currently has 0 items. You can still publish it now
                and publish additional daily batches once spreadsheets are
                uploaded.
              </AlertDescription>
            </Alert>
          ) : null}

          {currentDetail && !restrictedWithoutCustomers ? (
            <Checkbox
              checked={publishAllBatches}
              onCheckedChange={setPublishAllBatches}
              label="Publish all open batches and draft inventory immediately"
              description={
                currentDetail.batch_count > 0
                  ? `${currentDetail.batch_count} batch(es) and ${currentDetail.item_count.toLocaleString()} item(s) currently attached.`
                  : "No batches attached yet; you can add and publish daily batches at any time."
              }
            />
          ) : null}
        </div>
      </Dialog>

      <Dialog
        open={confirmMode === "close" && Boolean(currentDetail)}
        onOpenChange={(next) => {
          if (!next) setConfirmMode(null);
        }}
        title="Close Auction & Lock Bids"
        description={
          currentDetail
            ? `Close "${currentDetail.title}" immediately and stop all customer bidding.`
            : undefined
        }
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isRunningLifecycle}
              onClick={() => setConfirmMode(null)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              variant="destructive"
              isLoading={isRunningLifecycle}
              leftIcon={<Lock className="h-4 w-4" />}
              onClick={handleConfirmLifecycle}
            >
              Close Auction
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {lifecycleError ? <ApiErrorBanner error={lifecycleError} /> : null}
          <Alert variant="warning">
            <AlertTitle>This action is forward-only</AlertTitle>
            <AlertDescription>
              Closing this auction atomically marks all open batches and live
              items as closed and locks all submitted or revised customer bids
              so consolidated Verizon export sheets can be generated safely.
            </AlertDescription>
          </Alert>
          {currentDetail ? (
            <div className="grid grid-cols-3 gap-2 bg-muted p-3.5 text-center">
              <div>
                <p className="text-[11px] uppercase text-muted-foreground">
                  Live Batches
                </p>
                <p className="mt-1 text-lg font-semibold tabular-nums">
                  {currentDetail.published_batch_count}
                </p>
              </div>
              <div>
                <p className="text-[11px] uppercase text-muted-foreground">
                  Live Items
                </p>
                <p className="mt-1 text-lg font-semibold tabular-nums">
                  {currentDetail.published_item_count.toLocaleString()}
                </p>
              </div>
              <div>
                <p className="text-[11px] uppercase text-muted-foreground">
                  Recorded Bids
                </p>
                <p className="mt-1 text-lg font-semibold tabular-nums">
                  {currentDetail.bid_count.toLocaleString()}
                </p>
              </div>
            </div>
          ) : null}
        </div>
      </Dialog>

      <Dialog
        open={confirmMode === "archive" && Boolean(currentDetail)}
        onOpenChange={(next) => {
          if (!next) setConfirmMode(null);
        }}
        title="Archive Auction"
        description={
          currentDetail
            ? `Move "${currentDetail.title}" and all its batches into permanent read-only archive storage.`
            : undefined
        }
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isRunningLifecycle}
              onClick={() => setConfirmMode(null)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              isLoading={isRunningLifecycle}
              leftIcon={<Archive className="h-4 w-4" />}
              onClick={handleConfirmLifecycle}
            >
              Archive Permanently
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {lifecycleError ? <ApiErrorBanner error={lifecycleError} /> : null}
          <Alert variant="info">
            <AlertTitle>Read-only historical record</AlertTitle>
            <AlertDescription>
              Archived auctions remain queryable for historical pricing and
              audit reporting, but cannot be edited, reopened, or deleted.
            </AlertDescription>
          </Alert>
        </div>
      </Dialog>

      <Dialog
        open={confirmMode === "delete" && Boolean(currentDetail)}
        onOpenChange={(next) => {
          if (!next) setConfirmMode(null);
        }}
        title="Delete Empty Draft Auction"
        description={
          currentDetail
            ? `Permanently delete "${currentDetail.title}".`
            : undefined
        }
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isRunningLifecycle}
              onClick={() => setConfirmMode(null)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              variant="destructive"
              isLoading={isRunningLifecycle}
              leftIcon={<Trash2 className="h-4 w-4" />}
              onClick={handleConfirmLifecycle}
            >
              Delete Draft
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {lifecycleError ? <ApiErrorBanner error={lifecycleError} /> : null}
          <Alert variant="destructive">
            <AlertTitle>Permanent removal</AlertTitle>
            <AlertDescription>
              This empty draft auction and any empty draft batches inside it
              will be permanently deleted. An immutable audit record will still
              be kept.
            </AlertDescription>
          </Alert>
          {currentDetail ? (
            <div className="flex items-center gap-2 bg-muted px-3.5 py-2.5 text-xs text-muted-foreground">
              <CheckCircle2 className="h-4 w-4 shrink-0 text-success" />
              <span>
                Verified safe to delete: 0 inventory items and 0 bids attached.
              </span>
            </div>
          ) : null}
        </div>
      </Dialog>
    </>
  );
}
