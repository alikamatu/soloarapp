"use client";

import * as React from "react";
import {
  ArrowRight,
  CheckCircle2,
  FileSpreadsheet,
  Save,
  Sparkles,
  X,
} from "lucide-react";

import { FormField } from "@/components/forms/form-field";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { FileDropzone } from "@/components/ui/file-dropzone";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { biddersApi } from "@/lib/bidders";
import { formatCurrency } from "@/lib/utils";
import type {
  AdminBidSheetSummary,
  Bidder,
  OfflineBidIssue,
  OfflineBidPreview,
  OfflineBidUploadResult,
} from "@/types/domain";

const NEW_BIDDER = "__new__";
const VISIBLE_ISSUES = 5;

interface QueuedSheet {
  key: string;
  file: File;
  preview: OfflineBidPreview | null;
  importId: string;
  /** Customer ID, `NEW_BIDDER`, or blank while undecided. */
  bidder: string;
  newName: string;
  billTo: string;
  error: string | null;
  result: OfflineBidUploadResult | null;
}

export interface ReturnedSheetsPanelProps {
  auctionId: string;
  sheets: AdminBidSheetSummary[];
  onSaved: () => void;
  onViewAggregated?: () => void;
}

function isReady(item: QueuedSheet): boolean {
  if (!item.preview || item.result) return false;
  if (
    !item.importId ||
    item.preview.matched_lots === 0 ||
    item.preview.priced_lots === 0
  ) {
    return false;
  }
  return item.bidder === NEW_BIDDER
    ? item.newName.trim().length > 0
    : item.bidder.length > 0;
}

/** Two sheets for the same bidder and sale would overwrite each other. */
function targetKey(item: QueuedSheet): string {
  const bidder =
    item.bidder === NEW_BIDDER
      ? `new:${item.newName.trim().toLowerCase()}`
      : item.bidder;
  return `${item.importId}|${bidder}`;
}

function IssueList({ issues }: { issues: OfflineBidIssue[] }) {
  if (issues.length === 0) return null;
  return (
    <div className="space-y-1 bg-warning-soft p-3 text-xs text-foreground">
      <p className="font-semibold">
        {issues.length} row{issues.length === 1 ? "" : "s"} need a look
      </p>
      <ul className="space-y-0.5">
        {issues.slice(0, VISIBLE_ISSUES).map((issue, idx) => (
          <li key={`${issue.row_number}-${idx}`} className="tabular-nums">
            Row {issue.row_number}
            {issue.listing_id ? ` · ${issue.listing_id}` : ""}: {issue.message}
            {issue.raw_value ? ` (“${issue.raw_value}”)` : ""}
          </li>
        ))}
      </ul>
      {issues.length > VISIBLE_ISSUES ? (
        <p>and {issues.length - VISIBLE_ISSUES} more</p>
      ) : null}
    </div>
  );
}

function Figure({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <p className="text-[10px] uppercase text-muted-foreground">{label}</p>
      <p className="mt-0.5 font-mono font-semibold tabular-nums">{value}</p>
    </div>
  );
}

/** Upload of bid sheets sent back by bidders who do not use the platform. */
export function ReturnedSheetsPanel({
  auctionId,
  sheets,
  onSaved,
  onViewAggregated,
}: ReturnedSheetsPanelProps) {
  const { toast } = useToast();
  const [items, setItems] = React.useState<QueuedSheet[]>([]);
  const [bidders, setBidders] = React.useState<Bidder[]>([]);
  const [isSaving, setIsSaving] = React.useState(false);

  React.useEffect(() => {
    const controller = new AbortController();
    biddersApi
      .list(controller.signal)
      .then((res) => setBidders(res.data))
      .catch(() => {});
    return () => controller.abort();
  }, []);

  const patchItem = React.useCallback(
    (key: string, patch: Partial<QueuedSheet>) => {
      setItems((prev) =>
        prev.map((item) => (item.key === key ? { ...item, ...patch } : item)),
      );
    },
    [],
  );

  async function handleFiles(files: File[]) {
    const queued = files.map<QueuedSheet>((file) => ({
      key: crypto.randomUUID(),
      file,
      preview: null,
      importId: "",
      bidder: "",
      newName: "",
      billTo: "",
      error: null,
      result: null,
    }));
    setItems((prev) => [...prev, ...queued]);

    for (const item of queued) {
      try {
        const { data } = await biddersApi.previewSheet(auctionId, item.file);
        patchItem(item.key, {
          preview: data,
          importId: data.import_id ?? "",
          bidder: data.customer_id ?? (data.suggested_name ? NEW_BIDDER : ""),
          newName: data.suggested_name ?? "",
        });
      } catch (err) {
        patchItem(item.key, { error: getErrorMessage(err) });
      }
    }
  }

  async function handleChangeSale(item: QueuedSheet, nextImportId: string) {
    patchItem(item.key, {
      importId: nextImportId,
      preview: null,
      error: null,
    });
    try {
      const { data } = await biddersApi.previewSheet(
        auctionId,
        item.file,
        nextImportId,
      );
      patchItem(item.key, {
        preview: data,
        importId: data.import_id ?? nextImportId,
        bidder:
          item.bidder ||
          data.customer_id ||
          (data.suggested_name ? NEW_BIDDER : ""),
        newName: item.newName || data.suggested_name || "",
      });
    } catch (err) {
      patchItem(item.key, { error: getErrorMessage(err) });
    }
  }

  const targetCounts = new Map<string, number>();
  for (const item of items) {
    if (isReady(item)) {
      const key = targetKey(item);
      targetCounts.set(key, (targetCounts.get(key) ?? 0) + 1);
    }
  }
  const isDuplicate = (item: QueuedSheet) =>
    (targetCounts.get(targetKey(item)) ?? 0) > 1;
  const readyItems = items.filter((item) => isReady(item) && !isDuplicate(item));
  const savedItemsCount = items.filter((item) => item.result !== null).length;

  async function handleSaveAll() {
    setIsSaving(true);
    // A new bidder may have sent several sheets; only the first one creates them.
    const createdByName = new Map<string, string>();
    let saved = 0;

    for (const item of readyItems) {
      const name = item.newName.trim();
      const existingId =
        item.bidder === NEW_BIDDER
          ? createdByName.get(name.toLowerCase())
          : item.bidder;
      try {
        const { data } = await biddersApi.uploadSheet(auctionId, {
          file: item.file,
          importId: item.importId,
          bidder: existingId
            ? { customerId: existingId }
            : { shortName: name, billToName: item.billTo.trim() || undefined },
        });
        createdByName.set(name.toLowerCase(), data.customer_id);
        patchItem(item.key, { result: data, error: null });
        saved += 1;
      } catch (err) {
        patchItem(item.key, { error: getErrorMessage(err) });
      }
    }

    setIsSaving(false);
    if (saved > 0) {
      onSaved();
      biddersApi
        .list()
        .then((res) => setBidders(res.data))
        .catch(() => {});
    }
    toast(
      saved === readyItems.length
        ? {
            variant: "success",
            title: `${saved} sheet${saved === 1 ? "" : "s"} added`,
            description: "Their bids now count alongside platform bids.",
          }
        : {
            variant: "destructive",
            title: `${saved} of ${readyItems.length} sheets added`,
            description: "The reason is shown on each sheet that failed.",
          },
    );
  }

  const bidderOptions = [
    ...bidders.map((b) => ({
      value: b.customer_id,
      label: b.label,
      description: b.is_offline ? "Offline bidder" : "Platform customer",
    })),
    { value: NEW_BIDDER, label: "Add a new bidder" },
  ];

  return (
    <div className="space-y-4">
      <div className="space-y-3">
        <div>
          <h3 className="text-sm font-semibold text-foreground">
            Upload offline client bid files
          </h3>
          <p className="text-xs text-muted-foreground">
            Upload Excel or CSV bid files from clients who do not bid on the
            platform. The client&apos;s name is read automatically from each
            filename, and their offers merge directly into Highest-Bid
            Aggregation.
          </p>
        </div>
        <FileDropzone
          id="returned-sheets-dropzone"
          multiple
          files={[]}
          onFilesChange={(files) => void handleFiles(files)}
          disabled={isSaving || sheets.length === 0}
          title="Drop client bid files (.xlsx, .xls, or .csv)"
          subtitle="e.g. “Mobi 122226-4T.xlsx”, “122226-4T_Acme.xlsx”, or “Acme Wireless.xlsx”"
        />
      </div>

      {items.length > 0 ? (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-xs text-muted-foreground">
            Re-uploading a file replaces that client&apos;s earlier bids on the
            same sale and immediately updates aggregation.
          </p>
          <div className="flex flex-wrap gap-2">
            {savedItemsCount > 0 && onViewAggregated ? (
              <Button
                type="button"
                variant="outline"
                size="sm"
                rightIcon={<ArrowRight className="h-3.5 w-3.5" />}
                onClick={onViewAggregated}
              >
                View Aggregated Bids
              </Button>
            ) : null}
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={isSaving}
              onClick={() => setItems([])}
            >
              Clear List
            </Button>
            <Button
              type="button"
              size="sm"
              isLoading={isSaving}
              loadingText="Saving bids…"
              disabled={readyItems.length === 0}
              leftIcon={<Save className="h-3.5 w-3.5" />}
              onClick={() => void handleSaveAll()}
            >
              Save &amp; Aggregate {readyItems.length} File
              {readyItems.length === 1 ? "" : "s"}
            </Button>
          </div>
        </div>
      ) : null}

      <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
        {items.map((item) => {
          const { preview, result } = item;
          const replacesExisting =
            preview &&
            preview.existing_bid_count > 0 &&
            preview.customer_id === item.bidder &&
            preview.import_id === item.importId;

          return (
            <div key={item.key} className="space-y-3 bg-muted p-4">
              <div className="flex items-start justify-between gap-3">
                <div className="flex min-w-0 items-center gap-2">
                  <FileSpreadsheet className="h-4 w-4 shrink-0 text-primary" />
                  <p className="truncate font-mono text-sm font-bold text-foreground">
                    {item.file.name}
                  </p>
                </div>
                {result ? (
                  <Badge variant="success">
                    <CheckCircle2 className="h-3 w-3" />
                    <span>Saved</span>
                  </Badge>
                ) : (
                  <button
                    type="button"
                    aria-label={`Remove ${item.file.name} from the list`}
                    disabled={isSaving}
                    onClick={() =>
                      setItems((prev) => prev.filter((i) => i.key !== item.key))
                    }
                    className="flex h-8 w-8 shrink-0 items-center justify-center bg-secondary text-muted-foreground hover:bg-accent hover:text-foreground"
                  >
                    <X className="h-4 w-4" />
                  </button>
                )}
              </div>

              {item.error ? (
                <p
                  role="alert"
                  className="bg-destructive-soft p-3 text-xs text-destructive"
                >
                  {item.error}
                </p>
              ) : null}

              {!preview && !item.error ? (
                <Skeleton className="h-28 w-full" />
              ) : null}

              {result ? (
                <div className="space-y-3">
                  <p className="text-xs text-foreground">
                    <strong>{result.bidder}</strong> on {result.sale_code}
                  </p>
                  <div className="grid grid-cols-4 gap-2 bg-card p-3 text-xs">
                    <Figure label="Added" value={String(result.added)} />
                    <Figure label="Changed" value={String(result.changed)} />
                    <Figure label="Same" value={String(result.unchanged)} />
                    <Figure label="Removed" value={String(result.removed)} />
                  </div>
                  <IssueList issues={result.issues} />
                </div>
              ) : null}

              {preview && !result ? (
                <div className="space-y-3">
                  {preview.suggested_name ? (
                    <div className="flex flex-wrap items-center gap-2 bg-card px-3 py-2 text-xs">
                      <Sparkles className="h-3.5 w-3.5 shrink-0 text-primary" />
                      <span className="text-muted-foreground">
                        Client from filename:
                      </span>
                      <span className="font-semibold text-foreground">
                        {preview.suggested_name}
                      </span>
                      {preview.bidder_match === "exact" ? (
                        <Badge variant="success">Matched existing</Badge>
                      ) : preview.bidder_match === "similar" ? (
                        <Badge variant="warning">Similar match</Badge>
                      ) : (
                        <Badge variant="info">New offline client</Badge>
                      )}
                    </div>
                  ) : null}

                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <FormField id={`sale-${item.key}`} label="Sale" required>
                      <Select
                        id={`sale-${item.key}`}
                        value={item.importId}
                        placeholder="Choose the sale…"
                        options={sheets.map((s) => ({
                          value: s.import_id,
                          label: s.original_stem,
                        }))}
                        onValueChange={(importId) =>
                          void handleChangeSale(item, importId)
                        }
                      />
                    </FormField>
                    <FormField
                      id={`bidder-${item.key}`}
                      label="Client / Bidder"
                      required
                      warning={
                        preview.bidder_match === "similar" &&
                        preview.customer_id === item.bidder
                          ? `The file says “${preview.suggested_name ?? ""}”. Check this is the same client.`
                          : undefined
                      }
                    >
                      <Select
                        id={`bidder-${item.key}`}
                        value={item.bidder}
                        placeholder="Choose the client…"
                        options={bidderOptions}
                        onValueChange={(bidder) =>
                          patchItem(item.key, { bidder })
                        }
                      />
                    </FormField>
                    {item.bidder === NEW_BIDDER ? (
                      <>
                        <FormField
                          id={`name-${item.key}`}
                          label="Client Name"
                          hint="Auto-filled from filename"
                          required
                        >
                          <Input
                            id={`name-${item.key}`}
                            value={item.newName}
                            sanitizer="text"
                            maxLength={60}
                            onValueChange={(newName) =>
                              patchItem(item.key, { newName })
                            }
                          />
                        </FormField>
                        <FormField
                          id={`billto-${item.key}`}
                          label="Bill To Name"
                          hint="Printed on Award Invoices"
                          optional
                        >
                          <Input
                            id={`billto-${item.key}`}
                            value={item.billTo}
                            sanitizer="text"
                            maxLength={160}
                            onValueChange={(billTo) =>
                              patchItem(item.key, { billTo })
                            }
                          />
                        </FormField>
                      </>
                    ) : null}
                  </div>

                  <div className="grid grid-cols-3 gap-2 bg-card p-3 text-xs">
                    <Figure
                      label="Lots found"
                      value={preview.matched_lots.toLocaleString()}
                    />
                    <Figure
                      label="With a price"
                      value={preview.priced_lots.toLocaleString()}
                    />
                    <Figure
                      label="Total offer"
                      value={formatCurrency(preview.total_offer_value)}
                    />
                  </div>

                  {preview.matched_lots === 0 ? (
                    <p className="bg-destructive-soft p-3 text-xs text-destructive">
                      {preview.header_position === "missing"
                        ? "No “Listing Id” and “Unit Offer Price” columns were matched in this file."
                        : "None of the Listing Ids in this file belong to the selected sale. Try choosing a different Sale above."}
                    </p>
                  ) : null}
                  {preview.matched_lots > 0 &&
                  preview.header_position === "missing" ? (
                    <p className="bg-warning-soft p-3 text-xs text-foreground">
                      No header row was found — matched{" "}
                      {preview.matched_lots.toLocaleString()} lots using the
                      standard Verizon column order. Verify the total before
                      saving.
                    </p>
                  ) : null}
                  {preview.matched_lots > 0 && preview.priced_lots === 0 ? (
                    <p className="bg-destructive-soft p-3 text-xs text-destructive">
                      Matched {preview.matched_lots.toLocaleString()} lots, but
                      no positive prices were found in the “Unit Offer Price”
                      column.
                    </p>
                  ) : null}
                  {isReady(item) && isDuplicate(item) ? (
                    <p className="bg-destructive-soft p-3 text-xs text-destructive">
                      Another file in this list is for the same client and sale.
                      Remove the one you do not want.
                    </p>
                  ) : null}
                  {replacesExisting ? (
                    <p className="bg-warning-soft p-3 text-xs text-foreground">
                      Replaces {preview.existing_bid_count} bid
                      {preview.existing_bid_count === 1 ? "" : "s"} this client
                      already has on this sale.
                    </p>
                  ) : null}
                  {preview.price_warning_count > 0 ? (
                    <p className="bg-warning-soft p-3 text-xs text-foreground">
                      {preview.price_warning_count} price
                      {preview.price_warning_count === 1 ? " is" : "s are"}{" "}
                      outside the usual range for that device.
                    </p>
                  ) : null}
                  <IssueList issues={preview.issues} />
                </div>
              ) : null}
            </div>
          );
        })}
      </div>
    </div>
  );
}
