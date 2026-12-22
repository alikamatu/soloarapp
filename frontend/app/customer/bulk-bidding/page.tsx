"use client";

import * as React from "react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import {
  AlertTriangle,
  CheckCircle2,
  Clock,
  Download,
  FileSpreadsheet,
  Layers,
  Lock,
  RefreshCw,
  Search,
  Send,
  Trash2,
  Upload,
} from "lucide-react";

import {
  formatAuctionDateCompact,
  formatClosingCountdown,
} from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { FileDropzone } from "@/components/ui/file-dropzone";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { Select } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { auctionsApi } from "@/lib/auctions";
import { biddingApi, type CustomerBidFilter } from "@/lib/bidding";
import { pricingApi } from "@/lib/pricing";
import type { PaginationMeta } from "@/types/api";
import type {
  AuctionBidSheets,
  AuctionRecord,
  BidSheetGridRow,
  CustomerBidSheet,
  ImportCustomerPricesResult,
  PriceValidationItem,
} from "@/types/domain";

function formatUsd(raw: string | number | null | undefined): string {
  if (raw === null || raw === undefined || raw === "") return "—";
  const num = typeof raw === "number" ? raw : Number.parseFloat(raw);
  if (!Number.isFinite(num)) return "—";
  return new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(num);
}

/** Sanitize user currency entry in real time (digits + single decimal point, max 2 decimal digits). */
function sanitizeOfferInput(raw: string): string {
  const stripped = raw.replace(/[^0-9.]/g, "");
  const dotIdx = stripped.indexOf(".");
  if (dotIdx === -1) return stripped.slice(0, 10);
  const whole = stripped.slice(0, dotIdx).slice(0, 10);
  const frac = stripped.slice(dotIdx + 1).replace(/\./g, "").slice(0, 2);
  return `${whole}.${frac}`;
}

function validateOfferInput(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  if (!/^\d+(\.\d{1,2})?$/.test(trimmed)) {
    return "Enter a valid dollar amount (max 2 decimals)";
  }
  const num = Number.parseFloat(trimmed);
  if (!Number.isFinite(num) || num <= 0) {
    return "Unit Offer Price must be greater than $0.00";
  }
  if (num >= 100_000_000) {
    return "Price exceeds allowed maximum";
  }
  return null;
}

function CustomerBidSheetsWorkspace() {
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const initialAuctionId = searchParams.get("auction_id") ?? "";
  const initialImportId = searchParams.get("import_id") ?? "";

  // Auctions list & selection
  const [auctions, setAuctions] = React.useState<AuctionRecord[]>([]);
  const [selectedAuctionId, setSelectedAuctionId] =
    React.useState(initialAuctionId);
  const [isLoadingAuctions, setIsLoadingAuctions] = React.useState(true);
  const [auctionsError, setAuctionsError] = React.useState<unknown>(null);

  // Published Verizon bid sheets in selected auction
  const [sheetsPayload, setSheetsPayload] =
    React.useState<AuctionBidSheets | null>(null);
  const [activeImportId, setActiveImportId] = React.useState(initialImportId);
  const [sheetsError, setSheetsError] = React.useState<unknown>(null);
  const [sheetsTick, setSheetsTick] = React.useState(0);
  const [sheetsResolvedKey, setSheetsResolvedKey] = React.useState("");

  // Active Excel-grid rows & filters
  const [rows, setRows] = React.useState<BidSheetGridRow[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [page, setPage] = React.useState(1);
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [bidFilter, setBidFilter] = React.useState<CustomerBidFilter>("all");
  const [rowsError, setRowsError] = React.useState<unknown>(null);
  const [rowsTick, setRowsTick] = React.useState(0);
  const [rowsResolvedKey, setRowsResolvedKey] = React.useState("");

  const sheetsRequestKey = selectedAuctionId
    ? `${selectedAuctionId}:${sheetsTick}`
    : "";
  const isLoadingSheets =
    Boolean(sheetsRequestKey) && sheetsResolvedKey !== sheetsRequestKey;

  const rowsRequestKey =
    selectedAuctionId && activeImportId
      ? `${selectedAuctionId}:${activeImportId}:${page}:${debouncedSearch}:${bidFilter}:${rowsTick}`
      : "";
  const isLoadingRows =
    Boolean(rowsRequestKey) && rowsResolvedKey !== rowsRequestKey;

  // Local edits for the currently visible page (`auction_item_id -> raw input string`)
  const [localPrices, setLocalPrices] = React.useState<Record<string, string>>(
    {},
  );
  const [localErrors, setLocalErrors] = React.useState<Record<string, string>>(
    {},
  );
  const pendingDraftsRef = React.useRef<Map<string, string | null>>(new Map());
  const [pendingDraftCount, setPendingDraftCount] = React.useState(0);
  const saveTimerRef = React.useRef<number | null>(null);
  const [isSavingDrafts, setIsSavingDrafts] = React.useState(false);
  const [lastSavedText, setLastSavedText] = React.useState<string | null>(null);

  // Keyboard refs for Excel-like vertical navigation in the Unit Offer Price column
  const inputRefs = React.useRef<Record<string, HTMLInputElement | null>>({});

  // Single-sheet submit state
  const [isSubmittingSheet, setIsSubmittingSheet] = React.useState(false);
  const [submitError, setSubmitError] = React.useState<unknown>(null);

  // Statistical price-range mistake guard state
  const [priceWarnings, setPriceWarnings] = React.useState<
    Record<string, PriceValidationItem>
  >({});
  const [warningDialogMode, setWarningDialogMode] = React.useState<
    "sheet" | "bulk" | null
  >(null);
  const [warningDialogItems, setWarningDialogItems] = React.useState<
    PriceValidationItem[]
  >([]);
  const [warningAcknowledged, setWarningAcknowledged] = React.useState(false);

  // Bulk submit confirmation dialog
  const [bulkDialogOpen, setBulkDialogOpen] = React.useState(false);
  const [bulkSelectedImports, setBulkSelectedImports] = React.useState<
    string[]
  >([]);
  const [bulkNotes, setBulkNotes] = React.useState("");
  const [isSubmittingBulk, setIsSubmittingBulk] = React.useState(false);

  // Offline Excel/CSV price import helper dialog
  const [priceImportOpen, setPriceImportOpen] = React.useState(false);
  const [priceImportFile, setPriceImportFile] = React.useState<File | null>(
    null,
  );
  const [isImportingPrices, setIsImportingPrices] = React.useState(false);
  const [priceImportError, setPriceImportError] =
    React.useState<unknown>(null);
  const [priceImportResult, setPriceImportResult] =
    React.useState<ImportCustomerPricesResult | null>(null);

  // Debounce search
  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  // Load accessible auctions
  React.useEffect(() => {
    const controller = new AbortController();
    auctionsApi
      .list(
        { per_page: 100, sort_by: "closes_at", sort_dir: "asc" },
        controller.signal,
      )
      .then((res) => {
        setAuctionsError(null);
        setAuctions(res.data);
        setSelectedAuctionId((prev) => {
          if (prev && res.data.some((a) => a.id === prev)) return prev;
          const live = res.data.find((a) => a.status === "published");
          return live?.id ?? res.data[0]?.id ?? "";
        });
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setAuctionsError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setIsLoadingAuctions(false);
      });
    return () => controller.abort();
  }, []);

  // Load published Verizon bid sheets for selected auction
  React.useEffect(() => {
    if (!selectedAuctionId || !sheetsRequestKey) return;
    const controller = new AbortController();
    const requestKey = sheetsRequestKey;

    biddingApi
      .listAuctionBidSheets(selectedAuctionId, controller.signal)
      .then((res) => {
        setSheetsError(null);
        setSheetsPayload(res.data);
        setActiveImportId((prev) => {
          if (prev && res.data.sheets.some((s) => s.import_id === prev)) {
            return prev;
          }
          return res.data.sheets[0]?.import_id ?? "";
        });
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setSheetsPayload(null);
        setSheetsError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setSheetsResolvedKey(requestKey);
      });

    return () => controller.abort();
  }, [selectedAuctionId, sheetsRequestKey]);

  // Load Excel-grid rows for active Verizon sheet
  React.useEffect(() => {
    if (!selectedAuctionId || !activeImportId || !rowsRequestKey) return;
    const controller = new AbortController();
    const requestKey = rowsRequestKey;

    biddingApi
      .listBidSheetRows(
        selectedAuctionId,
        activeImportId,
        {
          page,
          per_page: 100,
          search: debouncedSearch || undefined,
          bid_filter: bidFilter,
        },
        controller.signal,
      )
      .then((res) => {
        setRowsError(null);
        setRows(res.data);
        setPagination(res.pagination);
        const map: Record<string, string> = {};
        for (const row of res.data) {
          map[row.auction_item_id] = row.effective_amount ?? "";
        }
        setLocalPrices(map);
        setLocalErrors({});
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setRows([]);
        setRowsError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setRowsResolvedKey(requestKey);
      });

    return () => controller.abort();
  }, [
    selectedAuctionId,
    activeImportId,
    page,
    debouncedSearch,
    bidFilter,
    rowsRequestKey,
  ]);

  const activeSheet: CustomerBidSheet | null = React.useMemo(
    () =>
      sheetsPayload?.sheets.find((s) => s.import_id === activeImportId) ?? null,
    [sheetsPayload, activeImportId],
  );

  // Flush any queued draft saves immediately to PostgreSQL
  const flushDrafts = React.useCallback(
    async (targetAuctionId: string, targetImportId: string): Promise<boolean> => {
      if (saveTimerRef.current !== null) {
        window.clearTimeout(saveTimerRef.current);
        saveTimerRef.current = null;
      }
      if (!targetAuctionId || !targetImportId) return true;
      if (pendingDraftsRef.current.size === 0) return true;

      const entries = Array.from(pendingDraftsRef.current.entries()).map(
        ([auction_item_id, unit_offer_price]) => ({
          auction_item_id,
          unit_offer_price,
        }),
      );
      pendingDraftsRef.current.clear();
      setPendingDraftCount(0);

      setIsSavingDrafts(true);
      try {
        await biddingApi.saveSheetDrafts(
          targetAuctionId,
          targetImportId,
          entries,
        );
        setLastSavedText("Drafts saved");
        setSheetsTick((t) => t + 1);
        return true;
      } catch (err) {
        toast({
          variant: "destructive",
          title: "Could not save draft price",
          description: getErrorMessage(err),
        });
        return false;
      } finally {
        setIsSavingDrafts(false);
      }
    },
    [toast],
  );

  // Clean up timer on unmount
  React.useEffect(() => {
    return () => {
      if (saveTimerRef.current !== null) {
        window.clearTimeout(saveTimerRef.current);
      }
    };
  }, []);

  // Live deterministic statistical price-range check on entered offers for the visible sheet page
  React.useEffect(() => {
    const entries = rows
      .map((row) => {
        const raw = (localPrices[row.auction_item_id] ?? "").trim();
        if (!raw || validateOfferInput(raw) !== null) return null;
        return {
          auction_item_id: row.auction_item_id,
          unit_offer_price: raw,
        };
      })
      .filter(
        (
          item,
        ): item is { auction_item_id: string; unit_offer_price: string } =>
          item !== null,
      );

    if (entries.length === 0) {
      const clearTimer = window.setTimeout(() => {
        setPriceWarnings({});
      }, 0);
      return () => window.clearTimeout(clearTimer);
    }

    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      pricingApi
        .validatePrices(entries, controller.signal)
        .then((res) => {
          const nextMap: Record<string, PriceValidationItem> = {};
          for (const item of res.data.items) {
            if (item.is_warning) {
              nextMap[item.auction_item_id] = item;
            }
          }
          setPriceWarnings(nextMap);
        })
        .catch(() => {
          // Non-blocking safeguard: ignore transient network or abort errors
        });
    }, 380);

    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [rows, localPrices]);

  const activePageWarnings = React.useMemo(
    () =>
      rows
        .map((r) => priceWarnings[r.auction_item_id])
        .filter((w): w is PriceValidationItem => Boolean(w && w.is_warning)),
    [rows, priceWarnings],
  );

  function handlePriceChange(row: BidSheetGridRow, rawValue: string) {
    const cleaned = sanitizeOfferInput(rawValue);
    setLocalPrices((prev) => ({ ...prev, [row.auction_item_id]: cleaned }));

    const validationErr = validateOfferInput(cleaned);
    setLocalErrors((prev) => {
      const next = { ...prev };
      if (validationErr) {
        next[row.auction_item_id] = validationErr;
      } else {
        delete next[row.auction_item_id];
      }
      return next;
    });

    if (validationErr) return;

    // Queue auto-save to PostgreSQL so switching files never loses edits
    const nextValue = cleaned.trim() === "" ? null : cleaned.trim();
    pendingDraftsRef.current.set(row.auction_item_id, nextValue);
    setPendingDraftCount(pendingDraftsRef.current.size);
    setLastSavedText("Saving…");

    if (saveTimerRef.current !== null) {
      window.clearTimeout(saveTimerRef.current);
    }
    const auctionSnap = selectedAuctionId;
    const importSnap = activeImportId;
    saveTimerRef.current = window.setTimeout(() => {
      void flushDrafts(auctionSnap, importSnap);
    }, 650);
  }

  function handleCellKeyDown(
    event: React.KeyboardEvent<HTMLInputElement>,
    rowIndex: number,
  ) {
    if (event.key === "Enter" || event.key === "ArrowDown") {
      event.preventDefault();
      const nextRow = rows[rowIndex + 1];
      if (nextRow) {
        inputRefs.current[nextRow.auction_item_id]?.focus();
        inputRefs.current[nextRow.auction_item_id]?.select();
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const prevRow = rows[rowIndex - 1];
      if (prevRow) {
        inputRefs.current[prevRow.auction_item_id]?.focus();
        inputRefs.current[prevRow.auction_item_id]?.select();
      }
    }
  }

  async function handleSwitchFile(nextImportId: string) {
    if (nextImportId === activeImportId) return;
    await flushDrafts(selectedAuctionId, activeImportId);
    setActiveImportId(nextImportId);
    setPage(1);
    setLastSavedText(null);
    setSubmitError(null);
  }

  async function executeSubmitCurrentFile(acknowledgeWarnings: boolean) {
    if (!activeSheet || !sheetsPayload?.bidding_open) return;
    setIsSubmittingSheet(true);
    setSubmitError(null);
    try {
      const res = await biddingApi.submitSheet(activeSheet.import_id, {
        idempotency_key: `sheet-${activeSheet.import_id}-${Date.now()}`,
        acknowledge_price_warnings: acknowledgeWarnings,
      });
      const data = res.data;
      toast({
        variant: "success",
        title: `Submitted ${activeSheet.original_stem} as @${data.submitted_username}`,
        description: `${data.total_submitted} new bid(s), ${data.total_revised} revised — Total ${formatUsd(data.total_offer_value)}.`,
      });
      setLastSavedText(null);
      setWarningDialogMode(null);
      setWarningAcknowledged(false);
      setSheetsTick((t) => t + 1);
      setRowsTick((t) => t + 1);
    } catch (err) {
      setSubmitError(err);
    } finally {
      setIsSubmittingSheet(false);
    }
  }

  async function handleSubmitCurrentFile() {
    if (!activeSheet || !sheetsPayload?.bidding_open) return;
    setSubmitError(null);

    if (Object.keys(localErrors).length > 0) {
      toast({
        variant: "destructive",
        title: "Fix invalid offer prices first",
        description:
          "One or more Unit Offer Price inputs on this sheet need correction.",
      });
      return;
    }

    const saved = await flushDrafts(selectedAuctionId, activeSheet.import_id);
    if (!saved) return;

    if (activePageWarnings.length > 0) {
      setWarningDialogItems(activePageWarnings);
      setWarningAcknowledged(false);
      setWarningDialogMode("sheet");
      return;
    }

    await executeSubmitCurrentFile(false);
  }

  async function openBulkSubmitDialog() {
    if (!sheetsPayload?.bidding_open) return;
    if (Object.keys(localErrors).length > 0) {
      toast({
        variant: "destructive",
        title: "Fix invalid prices before bulk submit",
        description: "Correct highlighted Unit Offer Price values first.",
      });
      return;
    }
    await flushDrafts(selectedAuctionId, activeImportId);
    const sheetsWithDrafts = (sheetsPayload?.sheets ?? [])
      .filter((s) => s.draft_count > 0)
      .map((s) => s.import_id);
    setBulkSelectedImports(sheetsWithDrafts);
    setBulkNotes("");
    setSubmitError(null);
    setBulkDialogOpen(true);
  }

  async function executeBulkSubmit(acknowledgeWarnings: boolean) {
    if (!selectedAuctionId || bulkSelectedImports.length === 0) return;
    setIsSubmittingBulk(true);
    setSubmitError(null);
    try {
      const res = await biddingApi.submitBulk({
        auction_id: selectedAuctionId,
        import_ids: bulkSelectedImports,
        idempotency_key: `bulk-${selectedAuctionId}-${Date.now()}`,
        notes: bulkNotes.trim() || undefined,
        acknowledge_price_warnings: acknowledgeWarnings,
      });
      const data = res.data;
      setBulkDialogOpen(false);
      setWarningDialogMode(null);
      setWarningAcknowledged(false);
      toast({
        variant: "success",
        title: `Bulk submitted ${data.files.length} bid file(s) as @${data.submitted_username}`,
        description: `${data.total_submitted} new bid(s), ${data.total_revised} revised — Total ${formatUsd(data.total_offer_value)}.`,
      });
      setSheetsTick((t) => t + 1);
      setRowsTick((t) => t + 1);
    } catch (err) {
      setSubmitError(err);
    } finally {
      setIsSubmittingBulk(false);
    }
  }

  async function handleConfirmBulkSubmit() {
    if (!selectedAuctionId || bulkSelectedImports.length === 0) return;
    if (
      activePageWarnings.length > 0 &&
      bulkSelectedImports.includes(activeImportId)
    ) {
      setBulkDialogOpen(false);
      setWarningDialogItems(activePageWarnings);
      setWarningAcknowledged(false);
      setWarningDialogMode("bulk");
      return;
    }
    await executeBulkSubmit(false);
  }

  async function handleWithdrawBid(row: BidSheetGridRow) {
    if (!row.active_bid_item_id || !sheetsPayload?.bidding_open) return;
    try {
      await biddingApi.withdrawBidItem(row.active_bid_item_id);
      toast({
        variant: "info",
        title: `Withdrew offer on Listing ${row.source_item_id}`,
        description: "Your bid has been withdrawn from this listing.",
      });
      setSheetsTick((t) => t + 1);
      setRowsTick((t) => t + 1);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Could not withdraw bid",
        description: getErrorMessage(err),
      });
    }
  }

  async function handleImportPricesFromFile(event: React.FormEvent) {
    event.preventDefault();
    if (!selectedAuctionId || !activeSheet || !priceImportFile) return;
    setPriceImportError(null);
    setIsImportingPrices(true);
    try {
      const res = await biddingApi.importPricesFromFile(
        selectedAuctionId,
        activeSheet.import_id,
        priceImportFile,
      );
      setPriceImportResult(res.data);
      setPriceImportFile(null);
      setSheetsTick((t) => t + 1);
      setRowsTick((t) => t + 1);
      toast({
        variant: "success",
        title: `Loaded ${res.data.matched_rows} offer price(s) into drafts`,
        description:
          "Review your imported Unit Offer Prices in the sheet, then submit this file or submit bulk.",
      });
    } catch (err) {
      setPriceImportError(err);
    } finally {
      setIsImportingPrices(false);
    }
  }

  const readOnlyHeaders = React.useMemo(() => {
    if (!activeSheet) return [];
    const offerColLower = activeSheet.offer_price_column.toLowerCase();
    return activeSheet.headers.filter(
      (h) => h.toLowerCase() !== offerColLower,
    );
  }, [activeSheet]);

  const pageVisibleStats = React.useMemo(() => {
    let pricedCount = 0;
    let totalValue = 0;
    for (const row of rows) {
      const val = localPrices[row.auction_item_id] ?? "";
      const parsed = Number.parseFloat(val);
      if (Number.isFinite(parsed) && parsed > 0) {
        pricedCount += 1;
        totalValue += parsed * row.quantity;
      }
    }
    return { pricedCount, totalValue };
  }, [rows, localPrices]);

  const sheetsWithDrafts = React.useMemo(
    () => (sheetsPayload?.sheets ?? []).filter((s) => s.draft_count > 0),
    [sheetsPayload],
  );

  if (isLoadingAuctions) {
    return <PageSkeleton />;
  }

  return (
    <div className="space-y-6 pb-20">
      <PageHeader
        title="Bid Sheets Workspace"
        description="View Verizon bid files in Excel-sheet format, enter Unit Offer Price per Listing Id, switch freely between files with auto-saved drafts, and submit each file or bulk-submit all files."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Link href="/customer/my-bids">
              <Button variant="secondary" size="sm">
                My Submitted Files
              </Button>
            </Link>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              leftIcon={<RefreshCw className="h-4 w-4" />}
              onClick={() => {
                setSheetsTick((t) => t + 1);
                setRowsTick((t) => t + 1);
              }}
            >
              Refresh
            </Button>
          </div>
        }
      />

      {/* Auction Selector + Live Window Summary */}
      <div className="grid gap-4 bg-muted p-4 sm:p-5 lg:grid-cols-[1.4fr_1fr]">
        <FormField id="bid-auction-select" label="Active Auction Event">
          <Select
            id="bid-auction-select"
            value={selectedAuctionId}
            placeholder="Select an auction…"
            options={auctions.map((a) => ({
              value: a.id,
              label: a.title,
              description: `${a.status.toUpperCase()}${a.closes_at ? ` · Closes ${formatAuctionDateCompact(a.closes_at)}` : ""}`,
            }))}
            onValueChange={async (next) => {
              if (next === selectedAuctionId) return;
              await flushDrafts(selectedAuctionId, activeImportId);
              setSheetsPayload(null);
              setRows([]);
              setPagination(undefined);
              setSelectedAuctionId(next);
              setActiveImportId("");
              setPage(1);
            }}
          />
        </FormField>

        {sheetsPayload ? (
          <div className="grid grid-cols-3 gap-2">
            <div className="bg-card px-3 py-2.5">
              <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                Username Tag
              </p>
              <p className="mt-1 truncate font-mono text-sm font-semibold text-foreground">
                @{sheetsPayload.customer_username}
              </p>
            </div>
            <div className="bg-card px-3 py-2.5">
              <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                Submitted
              </p>
              <p className="mt-1 text-sm font-semibold tabular-nums text-success">
                {sheetsPayload.total_submitted_count.toLocaleString()}
              </p>
            </div>
            <div className="bg-card px-3 py-2.5">
              <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                Pending Drafts
              </p>
              <p className="mt-1 text-sm font-semibold tabular-nums text-primary">
                {sheetsPayload.total_draft_count.toLocaleString()}
              </p>
            </div>
          </div>
        ) : null}
      </div>

      {auctionsError ? <ApiErrorBanner error={auctionsError} /> : null}
      {sheetsError ? <ApiErrorBanner error={sheetsError} /> : null}
      {submitError ? <ApiErrorBanner error={submitError} /> : null}

      {sheetsPayload && !sheetsPayload.bidding_open ? (
        <Alert variant="warning">
          <AlertTitle className="flex items-center gap-2">
            <Lock className="h-4 w-4" />
            <span>Bidding Window Closed</span>
          </AlertTitle>
          <AlertDescription>
            {sheetsPayload.bidding_closed_reason ??
              "This auction is no longer accepting new bids or revisions. You can still inspect and download your submitted sheets."}
          </AlertDescription>
        </Alert>
      ) : sheetsPayload?.closes_at ? (
        <div className="flex flex-wrap items-center justify-between gap-2 bg-primary-soft px-4 py-2.5 text-xs text-foreground">
          <div className="flex items-center gap-2 font-medium">
            <Clock className="h-3.5 w-3.5 text-primary" />
            <span>
              Bidding Open ·{" "}
              {formatClosingCountdown(sheetsPayload.closes_at).label}
            </span>
          </div>
          <span className="text-muted-foreground">
            Only the <strong>Unit Offer Price</strong> column is editable · Your
            username{" "}
            <code className="font-mono font-semibold text-foreground">
              @{sheetsPayload.customer_username}
            </code>{" "}
            is automatically attached to every submitted bid.
          </span>
        </div>
      ) : null}

      {/* Bid File Switcher (Switch cleanly between 122126-1I, 122126-2T, 122126-3T, 122126-4I) */}
      <SmoothReveal
        isLoading={isLoadingSheets}
        skeleton={
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <Skeleton className="h-24 w-full" />
            <Skeleton className="h-24 w-full" />
            <Skeleton className="h-24 w-full" />
            <Skeleton className="h-24 w-full" />
          </div>
        }
      >
        {!sheetsPayload || sheetsPayload.sheets.length === 0 ? (
          <EmptyState
            icon={<FileSpreadsheet className="h-5 w-5" />}
            title="No published bid sheets in this auction yet"
            description="Once an administrator publishes Verizon bid workbooks for this auction, each file will appear here ready for bidding."
          />
        ) : (
          <div className="space-y-5">
            <div className="space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <Layers className="h-4 w-4 text-primary" />
                  <h2 className="text-sm font-semibold text-foreground">
                    Verizon Bid Files ({sheetsPayload.sheets.length})
                  </h2>
                </div>
                {sheetsPayload.bidding_open && sheetsWithDrafts.length > 0 ? (
                  <Button
                    type="button"
                    size="sm"
                    leftIcon={<Send className="h-3.5 w-3.5" />}
                    onClick={openBulkSubmitDialog}
                  >
                    Submit All Draft Files ({sheetsWithDrafts.length})
                  </Button>
                ) : null}
              </div>

              <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
                {sheetsPayload.sheets.map((sheet) => {
                  const isActive = sheet.import_id === activeImportId;
                  return (
                    <button
                      key={sheet.import_id}
                      type="button"
                      onClick={() => handleSwitchFile(sheet.import_id)}
                      className={`flex flex-col justify-between p-3.5 text-left transition-colors ${
                        isActive
                          ? "bg-primary text-primary-foreground"
                          : "bg-muted text-foreground hover:bg-secondary"
                      }`}
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <p className="truncate font-mono text-sm font-bold">
                            {sheet.original_stem}
                          </p>
                          <p
                            className={`truncate text-[11px] ${
                              isActive
                                ? "text-primary-foreground"
                                : "text-muted-foreground"
                            }`}
                          >
                            {sheet.original_filename} ·{" "}
                            {sheet.total_listings.toLocaleString()} rows
                          </p>
                        </div>
                        <FileSpreadsheet className="h-4 w-4 shrink-0" />
                      </div>

                      <div className="mt-3 flex flex-wrap items-center gap-1.5 text-[11px] font-medium">
                        <span
                          className={`px-1.5 py-0.5 tabular-nums ${
                            isActive
                              ? "bg-background text-foreground"
                              : "bg-card text-foreground"
                          }`}
                        >
                          {sheet.submitted_count}/{sheet.total_listings} bid
                        </span>
                        {sheet.draft_count > 0 ? (
                          <span
                            className={`px-1.5 py-0.5 tabular-nums ${
                              isActive
                                ? "bg-warning text-warning-foreground"
                                : "bg-warning-soft text-warning"
                            }`}
                          >
                            {sheet.draft_count} draft
                          </span>
                        ) : null}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Active Sheet Toolbar */}
            {activeSheet ? (
              <div className="space-y-4">
                <div className="flex flex-col gap-3 bg-muted p-4 lg:flex-row lg:items-center lg:justify-between">
                  <div className="flex flex-wrap items-center gap-2">
                    <div className="w-full sm:w-72">
                      <Input
                        value={searchInput}
                        sanitizer="search"
                        clearable
                        leftAddon={<Search className="h-3.5 w-3.5" />}
                        placeholder={`Search ${activeSheet.original_stem} (Listing Id, SKU, Description)…`}
                        onValueChange={setSearchInput}
                      />
                    </div>
                    <div className="w-full sm:w-44">
                      <Select
                        value={bidFilter}
                        options={[
                          { value: "all", label: "All listings" },
                          { value: "priced", label: "Priced only" },
                          { value: "unpriced", label: "Unpriced only" },
                          { value: "drafts", label: "Unsaved drafts" },
                          { value: "submitted", label: "Submitted bids" },
                        ]}
                        onValueChange={(next) => {
                          setBidFilter(next as CustomerBidFilter);
                          setPage(1);
                        }}
                      />
                    </div>
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    {lastSavedText ? (
                      <span className="bg-card px-2.5 py-1.5 text-xs font-medium text-muted-foreground">
                        {isSavingDrafts ? "Saving drafts…" : lastSavedText}
                      </span>
                    ) : null}

                    {sheetsPayload.bidding_open ? (
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        leftIcon={<Upload className="h-3.5 w-3.5" />}
                        onClick={() => {
                          setPriceImportError(null);
                          setPriceImportResult(null);
                          setPriceImportFile(null);
                          setPriceImportOpen(true);
                        }}
                      >
                        Import Prices (.xlsx/.csv)
                      </Button>
                    ) : null}

                    {activeSheet.submitted_count > 0 ? (
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        leftIcon={<Download className="h-3.5 w-3.5" />}
                        onClick={() =>
                          biddingApi.downloadMyFile(
                            activeSheet.import_id,
                            `${activeSheet.original_stem}_${sheetsPayload.customer_username}.xlsx`,
                            "xlsx",
                          )
                        }
                      >
                        Download My Sheet
                      </Button>
                    ) : null}
                  </div>
                </div>

                {rowsError ? <ApiErrorBanner error={rowsError} /> : null}

                {activePageWarnings.length > 0 ? (
                  <Alert
                    variant={
                      activePageWarnings.some((w) => w.is_severe)
                        ? "destructive"
                        : "warning"
                    }
                  >
                    <AlertTitle>
                      {activePageWarnings.length} unusual offer price
                      {activePageWarnings.length === 1 ? "" : "s"} detected on
                      this sheet
                    </AlertTitle>
                    <AlertDescription>
                      Highlighted cells fall outside the learned historical
                      range for comparable Verizon items. Hover any highlighted
                      cell to inspect the typical range, or review them before
                      submitting.
                    </AlertDescription>
                  </Alert>
                ) : null}

                {/* Excel-Sheet Bidding Grid */}
                <SmoothReveal
                  isLoading={isLoadingRows}
                  skeleton={
                    <div className="space-y-2">
                      <Skeleton className="h-10 w-full" />
                      <Skeleton className="h-12 w-full" />
                      <Skeleton className="h-12 w-full" />
                      <Skeleton className="h-12 w-full" />
                      <Skeleton className="h-12 w-full" />
                    </div>
                  }
                >
                  {rows.length === 0 ? (
                    <EmptyState
                      icon={<Search className="h-5 w-5" />}
                      title="No listings match your filter"
                      description="Try clearing your search or switching the bid status filter."
                    />
                  ) : (
                    <div className="-mx-4 overflow-x-auto sm:mx-0">
                      <table className="w-full min-w-[820px] border-collapse text-left text-xs">
                        <thead>
                          <tr className="bg-secondary text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                            <th className="w-12 px-2.5 py-3 text-right">#</th>
                            {readOnlyHeaders.map((header) => (
                              <th
                                key={header}
                                className="whitespace-nowrap px-3 py-3"
                              >
                                {header}
                              </th>
                            ))}
                            <th className="w-44 whitespace-nowrap bg-primary-soft px-3 py-3 text-primary">
                              {activeSheet.offer_price_column} (Editable)
                            </th>
                            <th className="w-28 whitespace-nowrap px-3 py-3 text-right">
                              Line Total
                            </th>
                            <th className="w-28 whitespace-nowrap px-3 py-3">
                              Status
                            </th>
                          </tr>
                        </thead>
                        <tbody>
                          {rows.map((row, idx) => {
                            const val = localPrices[row.auction_item_id] ?? "";
                            const errMsg = localErrors[row.auction_item_id];
                            const parsedNum = Number.parseFloat(val);
                            const liveTotal =
                              Number.isFinite(parsedNum) && parsedNum > 0
                                ? formatUsd(parsedNum * row.quantity)
                                : "—";
                            const isDirty =
                              val.trim() !== (row.submitted_amount ?? "");
                            const isLocked =
                              !sheetsPayload.bidding_open ||
                              row.submitted_status === "locked" ||
                              row.availability_status !== "published";

                            return (
                              <tr
                                key={row.auction_item_id}
                                className={
                                  idx % 2 === 0 ? "bg-card" : "bg-muted"
                                }
                              >
                                <td className="px-2.5 py-2 text-right font-mono tabular-nums text-muted-foreground">
                                  {row.source_row_number}
                                </td>
                                {readOnlyHeaders.map((header) => {
                                  const cellVal =
                                    row.cells[header] ??
                                    (header.toLowerCase().includes("listing")
                                      ? row.source_item_id
                                      : "");
                                  const isIdCol =
                                    header.toLowerCase().includes("listing") ||
                                    header.toLowerCase().includes("sku");
                                  const isQtyCol =
                                    header.toLowerCase() === "quantity" ||
                                    header.toLowerCase() === "qty";
                                  return (
                                    <td
                                      key={header}
                                      className={`px-3 py-2 ${
                                        isIdCol
                                          ? "whitespace-nowrap font-mono font-semibold text-foreground"
                                          : isQtyCol
                                            ? "whitespace-nowrap text-right font-mono tabular-nums text-foreground"
                                            : "max-w-[260px] truncate text-foreground"
                                      }`}
                                      title={cellVal}
                                    >
                                      {cellVal || "—"}
                                    </td>
                                  );
                                })}

                                {/* ONLY EDITABLE COLUMN: Unit Offer Price */}
                                <td
                                  className={`px-2 py-1.5 ${
                                    priceWarnings[row.auction_item_id]
                                      ?.is_severe
                                      ? "bg-destructive-soft"
                                      : priceWarnings[row.auction_item_id]
                                            ?.is_warning
                                        ? "bg-warning-soft"
                                        : "bg-primary-soft"
                                  }`}
                                >
                                  <div className="space-y-1">
                                    <div className="flex items-center bg-card px-2">
                                      <span className="select-none font-mono text-xs text-muted-foreground">
                                        $
                                      </span>
                                      <input
                                        ref={(el) => {
                                          inputRefs.current[
                                            row.auction_item_id
                                          ] = el;
                                        }}
                                        type="text"
                                        inputMode="decimal"
                                        disabled={isLocked}
                                        value={val}
                                        placeholder="0.00"
                                        aria-label={`Unit Offer Price for Listing ${row.source_item_id}`}
                                        onChange={(e) =>
                                          handlePriceChange(row, e.target.value)
                                        }
                                        onKeyDown={(e) =>
                                          handleCellKeyDown(e, idx)
                                        }
                                        className="h-9 w-full bg-card px-1.5 text-right font-mono text-xs font-semibold tabular-nums text-foreground outline-none placeholder:text-muted-foreground disabled:cursor-not-allowed disabled:text-muted-foreground"
                                      />
                                    </div>
                                    {errMsg ? (
                                      <p className="text-[10px] font-medium text-destructive">
                                        {errMsg}
                                      </p>
                                    ) : priceWarnings[row.auction_item_id] ? (
                                      <p
                                        title={
                                          priceWarnings[row.auction_item_id]
                                            .message ?? undefined
                                        }
                                        className={`flex items-start gap-1 text-[10px] font-medium leading-tight ${
                                          priceWarnings[row.auction_item_id]
                                            .is_severe
                                            ? "text-destructive"
                                            : "text-warning"
                                        }`}
                                      >
                                        <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0" />
                                        <span>
                                          {priceWarnings[row.auction_item_id]
                                            .is_severe
                                            ? "Possible typo"
                                            : "Unusual price"}
                                          {priceWarnings[row.auction_item_id]
                                            .reference
                                            ? ` · Typical ${formatUsd(priceWarnings[row.auction_item_id].reference!.p25_price)}–${formatUsd(priceWarnings[row.auction_item_id].reference!.p75_price)}`
                                            : ""}
                                        </span>
                                      </p>
                                    ) : null}
                                  </div>
                                </td>

                                <td className="whitespace-nowrap px-3 py-2 text-right font-mono font-medium tabular-nums text-foreground">
                                  {liveTotal}
                                </td>

                                <td className="whitespace-nowrap px-3 py-2">
                                  <div className="flex items-center justify-between gap-1.5">
                                    {row.submitted_status === "locked" ? (
                                      <Badge variant="secondary">Locked</Badge>
                                    ) : isDirty && val.trim() !== "" ? (
                                      <Badge variant="warning">Draft</Badge>
                                    ) : row.submitted_status === "revised" ? (
                                      <Badge variant="info">Revised</Badge>
                                    ) : row.submitted_status === "submitted" ? (
                                      <Badge variant="success">Submitted</Badge>
                                    ) : (
                                      <span className="text-muted-foreground">
                                        —
                                      </span>
                                    )}

                                    {row.active_bid_item_id &&
                                    !isLocked &&
                                    row.submitted_status !== "locked" ? (
                                      <button
                                        type="button"
                                        title="Withdraw submitted bid"
                                        aria-label={`Withdraw bid on ${row.source_item_id}`}
                                        onClick={() => handleWithdrawBid(row)}
                                        className="flex h-7 w-7 items-center justify-center bg-secondary text-muted-foreground hover:bg-destructive-soft hover:text-destructive"
                                      >
                                        <Trash2 className="h-3.5 w-3.5" />
                                      </button>
                                    ) : null}
                                  </div>
                                </td>
                              </tr>
                            );
                          })}
                        </tbody>
                      </table>
                    </div>
                  )}

                  {/* Pagination Footer */}
                  {pagination && pagination.total_pages > 1 ? (
                    <div className="flex flex-wrap items-center justify-between gap-3 bg-muted px-4 py-3 text-xs">
                      <p className="tabular-nums text-muted-foreground">
                        Page {pagination.page} of {pagination.total_pages} ·{" "}
                        {pagination.total.toLocaleString()} listing(s)
                      </p>
                      <div className="flex items-center gap-2">
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          disabled={page <= 1}
                          onClick={async () => {
                            await flushDrafts(
                              selectedAuctionId,
                              activeImportId,
                            );
                            setPage((p) => Math.max(1, p - 1));
                          }}
                        >
                          Previous
                        </Button>
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          disabled={page >= pagination.total_pages}
                          onClick={async () => {
                            await flushDrafts(
                              selectedAuctionId,
                              activeImportId,
                            );
                            setPage((p) => p + 1);
                          }}
                        >
                          Next
                        </Button>
                      </div>
                    </div>
                  ) : null}
                </SmoothReveal>

                {/* Sticky Bottom Submission Action Bar */}
                {sheetsPayload.bidding_open ? (
                  <div className="sticky bottom-0 z-20 flex flex-col gap-3 bg-secondary p-4 sm:flex-row sm:items-center sm:justify-between">
                    <div className="space-y-0.5 text-xs">
                      <p className="font-semibold text-foreground">
                        Active File:{" "}
                        <span className="font-mono">
                          {activeSheet.original_stem}
                        </span>{" "}
                        →{" "}
                        <span className="font-mono text-primary">
                          {activeSheet.original_stem}_
                          {sheetsPayload.customer_username}.xlsx
                        </span>
                      </p>
                      <p className="tabular-nums text-muted-foreground">
                        Visible page: {pageVisibleStats.pricedCount} priced (
                        {formatUsd(pageVisibleStats.totalValue)}) · Sheet drafts:{" "}
                        {activeSheet.draft_count} · Total drafts across all
                        files: {sheetsPayload.total_draft_count}
                      </p>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                      <Button
                        type="button"
                        variant="secondary"
                        isLoading={isSubmittingSheet}
                        loadingText="Submitting file…"
                        disabled={
                          isSavingDrafts ||
                          (activeSheet.draft_count === 0 &&
                            pendingDraftCount === 0)
                        }
                        leftIcon={<CheckCircle2 className="h-4 w-4" />}
                        onClick={handleSubmitCurrentFile}
                      >
                        Submit {activeSheet.original_stem}
                      </Button>

                      <Button
                        type="button"
                        disabled={
                          isSavingDrafts ||
                          (sheetsPayload.total_draft_count === 0 &&
                            pendingDraftCount === 0)
                        }
                        leftIcon={<Send className="h-4 w-4" />}
                        onClick={openBulkSubmitDialog}
                      >
                        Submit Bulk ({sheetsWithDrafts.length} File
                        {sheetsWithDrafts.length === 1 ? "" : "s"})
                      </Button>
                    </div>
                  </div>
                ) : null}
              </div>
            ) : null}
          </div>
        )}
      </SmoothReveal>

      {/* Bulk Submit Confirmation Dialog */}
      <Dialog
        open={bulkDialogOpen}
        onOpenChange={setBulkDialogOpen}
        title="Bulk Submit Bid Files"
        description={`Select the Verizon bid files to submit together. Every submitted bid row will automatically carry your username (@${sheetsPayload?.customer_username ?? ""}).`}
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isSubmittingBulk}
              onClick={() => setBulkDialogOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              isLoading={isSubmittingBulk}
              loadingText="Submitting bulk bids…"
              disabled={bulkSelectedImports.length === 0}
              leftIcon={<Send className="h-4 w-4" />}
              onClick={handleConfirmBulkSubmit}
            >
              Submit {bulkSelectedImports.length} File
              {bulkSelectedImports.length === 1 ? "" : "s"}
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {submitError ? <ApiErrorBanner error={submitError} /> : null}

          {sheetsWithDrafts.length === 0 ? (
            <Alert variant="warning">
              <AlertTitle>No pending draft bids</AlertTitle>
              <AlertDescription>
                Enter at least one Unit Offer Price in any bid sheet before bulk
                submitting.
              </AlertDescription>
            </Alert>
          ) : (
            <div className="space-y-2">
              {sheetsWithDrafts.map((sheet) => {
                const checked = bulkSelectedImports.includes(sheet.import_id);
                return (
                  <div
                    key={sheet.import_id}
                    className="flex items-center justify-between gap-3 bg-muted px-3.5 py-3"
                  >
                    <Checkbox
                      checked={checked}
                      onCheckedChange={(next) => {
                        setBulkSelectedImports((prev) =>
                          next
                            ? [...prev, sheet.import_id]
                            : prev.filter((id) => id !== sheet.import_id),
                        );
                      }}
                      label={`${sheet.original_stem}_${sheetsPayload?.customer_username ?? "user"}.xlsx`}
                      description={`${sheet.draft_count} draft offer(s) · Draft total ${formatUsd(sheet.draft_total_value)}`}
                    />
                    <Badge variant="default" className="tabular-nums">
                      {sheet.draft_count} bids
                    </Badge>
                  </div>
                );
              })}
            </div>
          )}

          <FormField id="bulk-notes" label="Submission Notes" optional>
            <Input
              id="bulk-notes"
              value={bulkNotes}
              sanitizer="text"
              maxLength={400}
              placeholder="Optional note for your submission record…"
              onValueChange={setBulkNotes}
            />
          </FormField>
        </div>
      </Dialog>

      {/* Optional Offline Excel/CSV Price Import Helper Dialog */}
      <Dialog
        open={priceImportOpen}
        onOpenChange={setPriceImportOpen}
        title={`Import Prices into ${activeSheet?.original_stem ?? "Sheet"}`}
        description="Upload your filled Verizon Excel (.xlsx/.xls) or CSV file. Only the Unit Offer Price column is read and matched by Listing Id — edits to any other Verizon column are ignored."
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isImportingPrices}
              onClick={() => setPriceImportOpen(false)}
            >
              Close
            </Button>
            <Button
              type="submit"
              form="import-customer-prices-form"
              isLoading={isImportingPrices}
              loadingText="Matching prices…"
              disabled={!priceImportFile}
              leftIcon={<Upload className="h-4 w-4" />}
            >
              Populate Draft Prices
            </Button>
          </>
        }
      >
        <form
          id="import-customer-prices-form"
          onSubmit={handleImportPricesFromFile}
          className="space-y-4"
        >
          {priceImportError ? <ApiErrorBanner error={priceImportError} /> : null}

          <FileDropzone
            id="customer-price-upload"
            file={priceImportFile}
            onFileChange={(f) => {
              setPriceImportFile(f);
              setPriceImportError(null);
            }}
            disabled={isImportingPrices}
            title="Drop your filled Verizon bid sheet (.xlsx, .xls, or .csv)"
            subtitle="Matches Listing Id → Unit Offer Price into your editable drafts"
          />

          {priceImportResult ? (
            <div className="space-y-3 bg-muted p-4 text-xs">
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                <div className="bg-card p-2.5">
                  <p className="text-[10px] uppercase text-muted-foreground">
                    Matched
                  </p>
                  <p className="mt-0.5 text-sm font-bold tabular-nums text-success">
                    {priceImportResult.matched_rows}
                  </p>
                </div>
                <div className="bg-card p-2.5">
                  <p className="text-[10px] uppercase text-muted-foreground">
                    Blank Skipped
                  </p>
                  <p className="mt-0.5 text-sm font-bold tabular-nums">
                    {priceImportResult.blank_rows}
                  </p>
                </div>
                <div className="bg-card p-2.5">
                  <p className="text-[10px] uppercase text-muted-foreground">
                    Unmatched IDs
                  </p>
                  <p className="mt-0.5 text-sm font-bold tabular-nums text-warning">
                    {priceImportResult.unmatched_rows}
                  </p>
                </div>
                <div className="bg-card p-2.5">
                  <p className="text-[10px] uppercase text-muted-foreground">
                    Invalid Prices
                  </p>
                  <p className="mt-0.5 text-sm font-bold tabular-nums text-destructive">
                    {priceImportResult.invalid_rows}
                  </p>
                </div>
              </div>

              {priceImportResult.issues.length > 0 ? (
                <div className="max-h-40 space-y-1 overflow-y-auto">
                  {priceImportResult.issues.map((issue, i) => (
                    <div
                      key={i}
                      className="flex items-start gap-1.5 bg-card px-2.5 py-1.5 text-[11px]"
                    >
                      <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-warning" />
                      <span>
                        Row #{issue.row_number}
                        {issue.listing_id ? ` (${issue.listing_id})` : ""}:{" "}
                        {issue.message}
                      </span>
                    </div>
                  ))}
                </div>
              ) : null}
            </div>
          ) : null}
        </form>
      </Dialog>
      {/* Pre-Submit Price Mistake Review Dialog */}
      <Dialog
        open={warningDialogMode !== null}
        onOpenChange={(open) => {
          if (!open) {
            setWarningDialogMode(null);
            setWarningAcknowledged(false);
          }
        }}
        title="Review Unusual Offer Prices"
        description="Our learned historical price guard flagged one or more offers that look unusually high or low compared to previous Verizon auctions. Please check for typos before submitting."
        footer={
          <>
            <Button
              type="button"
              variant="secondary"
              onClick={() => {
                const firstId = warningDialogItems[0]?.auction_item_id;
                setWarningDialogMode(null);
                setWarningAcknowledged(false);
                if (firstId) {
                  window.setTimeout(() => {
                    inputRefs.current[firstId]?.focus();
                    inputRefs.current[firstId]?.select();
                  }, 120);
                }
              }}
            >
              Go Back &amp; Fix
            </Button>
            <Button
              type="button"
              variant="default"
              disabled={!warningAcknowledged}
              isLoading={isSubmittingSheet || isSubmittingBulk}
              leftIcon={<Send className="h-4 w-4" />}
              onClick={() => {
                if (warningDialogMode === "sheet") {
                  void executeSubmitCurrentFile(true);
                } else if (warningDialogMode === "bulk") {
                  void executeBulkSubmit(true);
                }
              }}
            >
              Submit Anyway
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <div className="max-h-72 space-y-2 overflow-y-auto">
            {warningDialogItems.map((item) => (
              <div
                key={item.auction_item_id}
                className={`space-y-1.5 p-3.5 text-xs ${
                  item.is_severe ? "bg-destructive-soft" : "bg-warning-soft"
                }`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <span className="font-mono font-bold text-foreground">
                      Listing {item.source_item_id}
                    </span>
                    <Badge
                      variant={item.is_severe ? "destructive" : "warning"}
                    >
                      {item.is_severe ? "Possible Typo" : "Outside Range"}
                    </Badge>
                  </div>
                  <span className="font-mono text-sm font-bold tabular-nums text-foreground">
                    Entered: {formatUsd(item.entered_price)}
                  </span>
                </div>
                {item.message ? (
                  <p className="text-foreground">{item.message}</p>
                ) : null}
                {item.reference ? (
                  <p className="font-mono text-[11px] tabular-nums text-muted-foreground">
                    Learned Range ({item.reference.match_tier_label}): Min{" "}
                    {formatUsd(item.reference.min_price)} · Typical{" "}
                    {formatUsd(item.reference.p25_price)}–
                    {formatUsd(item.reference.p75_price)} · Median{" "}
                    {formatUsd(item.reference.median_price)} · Max{" "}
                    {formatUsd(item.reference.max_price)} (
                    {item.reference.observation_count} records)
                  </p>
                ) : null}
              </div>
            ))}
          </div>

          <div className="bg-muted p-3.5">
            <Checkbox
              id="acknowledge-price-warnings"
              checked={warningAcknowledged}
              onCheckedChange={(checked) =>
                setWarningAcknowledged(Boolean(checked))
              }
              label="I have verified these unusual offer prices are intentional and want to submit them as entered."
            />
          </div>
        </div>
      </Dialog>
    </div>
  );
}

export default function CustomerBulkBiddingPage() {
  return (
    <React.Suspense fallback={<PageSkeleton />}>
      <CustomerBidSheetsWorkspace />
    </React.Suspense>
  );
}
