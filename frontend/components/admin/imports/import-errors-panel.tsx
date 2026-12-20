"use client";

import * as React from "react";
import { CheckCircle2, Download, Edit3 } from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Select } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { importsApi } from "@/lib/imports";
import type { PaginationMeta } from "@/types/api";
import type { ImportRecord, ImportRowError } from "@/types/domain";

export interface ImportErrorsPanelProps {
  importRecord: ImportRecord;
  onJumpToEditorErrors: () => void;
}

const ERROR_CODE_OPTIONS = [
  { value: "", label: "All error types" },
  { value: "MAPPING_REQUIRED", label: "Mapping required" },
  { value: "MISSING_ITEM_ID", label: "Missing Item ID" },
  { value: "DUPLICATE_IN_FILE", label: "Duplicate in file" },
  { value: "DUPLICATE_IN_BATCH", label: "Duplicate in batch" },
  { value: "INVALID_QUANTITY", label: "Invalid quantity" },
  { value: "INVALID_PRICE", label: "Invalid price" },
];

export function ImportErrorsPanel({
  importRecord,
  onJumpToEditorErrors,
}: ImportErrorsPanelProps) {
  const { toast } = useToast();

  const [errors, setErrors] = React.useState<ImportRowError[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [page, setPage] = React.useState(1);
  const [codeFilter, setCodeFilter] = React.useState("");
  const [isLoading, setIsLoading] = React.useState(true);
  const [loadError, setLoadError] = React.useState<unknown>(null);
  const [isDownloading, setIsDownloading] = React.useState(false);

  React.useEffect(() => {
    const controller = new AbortController();

    importsApi
      .listErrors(
        importRecord.id,
        {
          page,
          per_page: 50,
          error_code: codeFilter || undefined,
        },
        controller.signal,
      )
      .then((res) => {
        setErrors(res.data);
        setPagination(res.pagination);
        setLoadError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setLoadError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsLoading(false);
        }
      });

    return () => controller.abort();
  }, [importRecord.id, importRecord.updated_at, page, codeFilter]);

  async function handleDownloadErrors() {
    setIsDownloading(true);
    try {
      const stem = importRecord.original_filename.replace(/\.[^.]+$/, "");
      await importsApi.downloadErrorsCsv(importRecord.id, stem);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Download failed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsDownloading(false);
    }
  }

  const summary = importRecord.validation_summary ?? {};

  return (
    <div className="space-y-5">
      {/* Breakdown Counters */}
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
        <div className="bg-muted p-3.5">
          <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
            Missing ID
          </p>
          <p className="mt-1 text-xl font-semibold tabular-nums">
            {summary.missing_item_id ?? 0}
          </p>
        </div>
        <div className="bg-muted p-3.5">
          <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
            Dup in File
          </p>
          <p className="mt-1 text-xl font-semibold tabular-nums">
            {summary.duplicate_in_file ?? 0}
          </p>
        </div>
        <div className="bg-muted p-3.5">
          <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
            Dup in Batch
          </p>
          <p className="mt-1 text-xl font-semibold tabular-nums">
            {summary.duplicate_in_batch ?? 0}
          </p>
        </div>
        <div className="bg-muted p-3.5">
          <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
            Bad Quantity
          </p>
          <p className="mt-1 text-xl font-semibold tabular-nums">
            {summary.invalid_quantity ?? 0}
          </p>
        </div>
        <div className="bg-muted p-3.5">
          <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
            Bad Price
          </p>
          <p className="mt-1 text-xl font-semibold tabular-nums">
            {summary.invalid_price ?? 0}
          </p>
        </div>
      </div>

      {/* Controls */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="w-full sm:w-56">
          <Select
            value={codeFilter}
            options={ERROR_CODE_OPTIONS}
            onValueChange={(next) => {
              setCodeFilter(next);
              setPage(1);
              setIsLoading(true);
            }}
            ariaLabel="Filter by error type"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {importRecord.error_rows > 0 &&
          importRecord.status !== "PUBLISHED" ? (
            <Button
              type="button"
              variant="secondary"
              size="sm"
              leftIcon={<Edit3 className="h-3.5 w-3.5" />}
              onClick={onJumpToEditorErrors}
            >
              Fix Rows in Editor
            </Button>
          ) : null}

          <Button
            type="button"
            variant="outline"
            size="sm"
            isLoading={isDownloading}
            disabled={importRecord.error_rows === 0}
            leftIcon={<Download className="h-3.5 w-3.5" />}
            onClick={handleDownloadErrors}
          >
            Download Error Report (.csv)
          </Button>
        </div>
      </div>

      {loadError ? <ApiErrorBanner error={loadError} /> : null}

      <SmoothReveal
        isLoading={isLoading}
        skeleton={
          <div className="space-y-1">
            {[1, 2, 3, 4].map((i) => (
              <Skeleton key={i} className="h-12 w-full" />
            ))}
          </div>
        }
      >
        {errors.length === 0 ? (
          <EmptyState
            icon={<CheckCircle2 className="h-5 w-5 text-success" />}
            title={
              codeFilter
                ? "No errors match this filter"
                : "All rows passed validation"
            }
            description={
              codeFilter
                ? "Switch back to All error types to see other issues."
                : "Zero validation or duplicate errors detected. This import is ready to confirm."
            }
          />
        ) : (
          <div className="space-y-3">
            <div className="-mx-4 overflow-x-auto sm:mx-0">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="bg-muted text-[11px] uppercase tracking-wider text-muted-foreground">
                    <th className="px-3 py-2.5">Row</th>
                    <th className="px-3 py-2.5">Code</th>
                    <th className="px-3 py-2.5">Column</th>
                    <th className="px-3 py-2.5">Item ID</th>
                    <th className="px-3 py-2.5">Message</th>
                    <th className="px-3 py-2.5">Raw Value</th>
                  </tr>
                </thead>
                <tbody>
                  {errors.map((item, idx) => (
                    <tr
                      key={item.id}
                      className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                    >
                      <td className="px-3 py-2.5 font-mono font-semibold tabular-nums">
                        #{item.row_number}
                      </td>
                      <td className="px-3 py-2.5">
                        <Badge variant="destructive" className="font-mono text-[10px]">
                          {item.error_code}
                        </Badge>
                      </td>
                      <td className="px-3 py-2.5 font-medium">
                        {item.column_name ?? "—"}
                      </td>
                      <td className="px-3 py-2.5 font-mono">
                        {item.source_item_id ?? "—"}
                      </td>
                      <td className="px-3 py-2.5 text-foreground">
                        {item.error_message}
                      </td>
                      <td className="max-w-[160px] truncate px-3 py-2.5 font-mono text-muted-foreground">
                        {item.raw_value ?? "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            {pagination && pagination.total_pages > 1 ? (
              <div className="flex items-center justify-between pt-2 text-xs text-muted-foreground">
                <span className="tabular-nums">
                  Page{" "}
                  <strong className="text-foreground">{pagination.page}</strong>{" "}
                  of{" "}
                  <strong className="text-foreground">
                    {pagination.total_pages}
                  </strong>{" "}
                  · {pagination.total.toLocaleString()} errors
                </span>
                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={pagination.page <= 1}
                    onClick={() => {
                      setPage((p) => Math.max(1, p - 1));
                      setIsLoading(true);
                    }}
                  >
                    Previous
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={pagination.page >= pagination.total_pages}
                    onClick={() => {
                      setPage((p) => p + 1);
                      setIsLoading(true);
                    }}
                  >
                    Next
                  </Button>
                </div>
              </div>
            ) : null}
          </div>
        )}
      </SmoothReveal>
    </div>
  );
}
