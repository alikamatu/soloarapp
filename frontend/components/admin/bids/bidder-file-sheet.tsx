"use client";

import * as React from "react";
import { Download, Pencil, Save, Trash2 } from "lucide-react";

import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { biddersApi } from "@/lib/bidders";
import { biddingApi } from "@/lib/bidding";
import { sanitizeCurrencyInput } from "@/lib/sanitize";
import { formatCurrency } from "@/lib/utils";
import type {
  AdminCustomerSheetPreviewRow,
  CustomerSubmittedFile,
  ExportFileFormat,
} from "@/types/domain";

interface BidderFileProps {
  file: CustomerSubmittedFile;
  onClose: () => void;
  onChanged: () => void;
}

function BidderFile({ file, onClose, onChanged }: BidderFileProps) {
  const { toast } = useToast();
  const [rows, setRows] = React.useState<AdminCustomerSheetPreviewRow[] | null>(
    null,
  );
  const [isEditing, setIsEditing] = React.useState(false);
  const [edits, setEdits] = React.useState<Record<string, string>>({});
  const [search, setSearch] = React.useState("");
  const [confirmRemove, setConfirmRemove] = React.useState(false);
  const [isSaving, setIsSaving] = React.useState(false);

  React.useEffect(() => {
    const controller = new AbortController();
    biddingApi
      .previewAdminCustomerSheet(
        file.auction_id,
        file.import_id,
        file.customer_id,
        true,
        controller.signal,
      )
      .then((res) => setRows(res.data))
      .catch(() => {
        if (!controller.signal.aborted) setRows([]);
      });
    return () => controller.abort();
  }, [file.auction_id, file.import_id, file.customer_id]);

  const changes = (rows ?? []).filter((row) => {
    const edited = edits[row.auction_item_id];
    if (edited === undefined) return false;
    const before = row.unit_offer_price;
    if (!edited.trim()) return before !== null;
    return before === null || Number(edited) !== Number(before);
  });

  const query = search.trim().toLowerCase();
  const visibleRows = (rows ?? []).filter(
    (row) =>
      (isEditing || row.unit_offer_price !== null) &&
      (!query ||
        row.source_item_id.toLowerCase().includes(query) ||
        (row.cells["Description"] ?? "").toLowerCase().includes(query)),
  );

  async function run(action: () => Promise<unknown>, message: string) {
    setIsSaving(true);
    try {
      await action();
      toast({ variant: "success", title: message });
      onChanged();
      onClose();
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Could not save the change",
        description: getErrorMessage(err),
      });
    } finally {
      setIsSaving(false);
      setConfirmRemove(false);
    }
  }

  function download(format: ExportFileFormat) {
    biddingApi
      .downloadAdminCustomerSheet(
        file.auction_id,
        file.import_id,
        file.customer_id,
        file.customer_filename.replace(/\.xlsx$/i, `.${format}`),
        format,
      )
      .catch((err) =>
        toast({
          variant: "destructive",
          title: "Download failed",
          description: getErrorMessage(err),
        }),
      );
  }

  return (
    <div className="space-y-4">
      {isEditing ? (
        <div className="sticky -top-5 z-10 space-y-3 bg-muted p-4">
          <p className="text-xs text-muted-foreground">
            Type a price to add or change a bid. Clear the box to remove it.
          </p>
          <div className="flex flex-wrap gap-2">
            <Button
              type="button"
              size="sm"
              isLoading={isSaving}
              disabled={changes.length === 0}
              leftIcon={<Save className="h-3.5 w-3.5" />}
              onClick={() =>
                void run(
                  () =>
                    biddersApi.editBids(
                      file.auction_id,
                      file.import_id,
                      file.customer_id,
                      changes.map((row) => ({
                        auction_item_id: row.auction_item_id,
                        unit_offer_price:
                          edits[row.auction_item_id]?.trim() || null,
                      })),
                    ),
                  `${changes.length} bid${changes.length === 1 ? "" : "s"} updated`,
                )
              }
            >
              Save {changes.length} Change{changes.length === 1 ? "" : "s"}
            </Button>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={isSaving}
              onClick={() => {
                setIsEditing(false);
                setEdits({});
              }}
            >
              Cancel
            </Button>
          </div>
        </div>
      ) : (
        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            size="sm"
            leftIcon={<Download className="h-3.5 w-3.5" />}
            onClick={() => download("xlsx")}
          >
            Excel
          </Button>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            leftIcon={<Download className="h-3.5 w-3.5" />}
            onClick={() => download("csv")}
          >
            CSV
          </Button>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            leftIcon={<Pencil className="h-3.5 w-3.5" />}
            onClick={() => setIsEditing(true)}
          >
            Edit Bids
          </Button>
          <Button
            type="button"
            variant="destructive"
            size="sm"
            leftIcon={<Trash2 className="h-3.5 w-3.5" />}
            onClick={() => setConfirmRemove(true)}
          >
            Remove All
          </Button>
        </div>
      )}

      {confirmRemove ? (
        <div role="alertdialog" className="space-y-3 bg-destructive-soft p-4">
          <p className="text-sm text-foreground">
            Remove all {file.bid_count} bids from {file.username} on{" "}
            {file.original_stem}? Lots they were winning go to the next bidder.
          </p>
          <div className="flex flex-wrap gap-2">
            <Button
              type="button"
              variant="destructive"
              size="sm"
              isLoading={isSaving}
              onClick={() =>
                void run(
                  () =>
                    biddersApi.removeBids(
                      file.auction_id,
                      file.import_id,
                      file.customer_id,
                    ),
                  "Bids removed",
                )
              }
            >
              Remove Bids
            </Button>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={isSaving}
              onClick={() => setConfirmRemove(false)}
            >
              Keep Bids
            </Button>
          </div>
        </div>
      ) : null}

      <Input
        value={search}
        sanitizer="search"
        clearable
        aria-label="Search lots"
        placeholder="Search Listing Id or description…"
        onValueChange={setSearch}
      />

      <SmoothReveal
        isLoading={rows === null}
        skeleton={
          <div className="space-y-2">
            <Skeleton className="h-12 w-full" />
            <Skeleton className="h-12 w-full" />
            <Skeleton className="h-12 w-full" />
          </div>
        }
      >
        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="bg-secondary text-[11px] uppercase tracking-wider text-muted-foreground">
                <th className="px-2.5 py-2.5">Listing Id</th>
                <th className="px-2.5 py-2.5">Description</th>
                <th className="px-2.5 py-2.5 text-right">Qty</th>
                <th className="px-2.5 py-2.5 text-right">Unit Offer</th>
              </tr>
            </thead>
            <tbody>
              {visibleRows.map((row, idx) => (
                <tr
                  key={row.auction_item_id}
                  className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                >
                  <td className="whitespace-nowrap px-2.5 py-2 font-mono font-semibold">
                    {row.source_item_id}
                  </td>
                  <td
                    className="max-w-[260px] truncate px-2.5 py-2"
                    title={row.cells["Description"]}
                  >
                    {row.cells["Description"] ?? "—"}
                  </td>
                  <td className="px-2.5 py-2 text-right font-mono tabular-nums">
                    {row.quantity}
                  </td>
                  <td className="whitespace-nowrap px-2.5 py-2 text-right font-mono font-semibold tabular-nums text-primary">
                    {isEditing ? (
                      <input
                        type="text"
                        inputMode="decimal"
                        aria-label={`Unit offer for ${row.source_item_id}`}
                        value={
                          edits[row.auction_item_id] ??
                          row.unit_offer_price ??
                          ""
                        }
                        onChange={(e) => {
                          const value = sanitizeCurrencyInput(e.target.value);
                          setEdits((prev) => ({
                            ...prev,
                            [row.auction_item_id]: value,
                          }));
                        }}
                        placeholder="0.00"
                        className="h-11 w-24 bg-input px-2 text-right tabular-nums text-foreground outline-none placeholder:text-muted-foreground focus:bg-input-focus sm:h-8"
                      />
                    ) : (
                      formatCurrency(row.unit_offer_price ?? "")
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </SmoothReveal>
    </div>
  );
}

export interface BidderFileSheetProps {
  file: CustomerSubmittedFile | null;
  onClose: () => void;
  onChanged: () => void;
}

/** One bidder's sheet for one sale: view, download, edit, or remove its bids. */
export function BidderFileSheet({
  file,
  onClose,
  onChanged,
}: BidderFileSheetProps) {
  return (
    <Sheet
      open={file !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={file?.customer_filename}
      description={
        file
          ? `${file.bid_count} bids · Total ${formatCurrency(file.total_offer_value)}`
          : undefined
      }
      className="max-w-2xl"
    >
      {file ? (
        <BidderFile
          key={`${file.import_id}:${file.customer_id}`}
          file={file}
          onClose={onClose}
          onChanged={onChanged}
        />
      ) : null}
    </Sheet>
  );
}
