"use client";

import * as React from "react";
import {
  AlertCircle,
  CheckCircle2,
  FileSpreadsheet,
  Upload,
  X,
} from "lucide-react";

import { validateExcelFile } from "@/lib/sanitize";
import { cn } from "@/lib/utils";

export interface FileDropzoneProps {
  id?: string;
  maxBytes?: number;
  /** Single-file mode (legacy/default). */
  file?: File | null;
  onFileChange?: (file: File | null, sanitizedName?: string) => void;
  /** Multi-file mode: drop or select multiple Verizon Excel/CSV files at once. */
  multiple?: boolean;
  files?: File[];
  onFilesChange?: (files: File[]) => void;
  onError?: (error: string | null) => void;
  disabled?: boolean;
  title?: string;
  subtitle?: string;
  className?: string;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

/**
 * Borderless, solid, sharp-square drag-and-drop Excel (.xlsx/.xls) & CSV upload zone.
 */
export function FileDropzone({
  id,
  maxBytes = 25 * 1024 * 1024,
  file = null,
  onFileChange,
  multiple = false,
  files = [],
  onFilesChange,
  onError,
  disabled = false,
  title,
  subtitle,
  className,
}: FileDropzoneProps) {
  const inputRef = React.useRef<HTMLInputElement>(null);
  const [dragging, setDragging] = React.useState(false);
  const [localError, setLocalError] = React.useState<string | null>(null);
  const [sanitizedName, setSanitizedName] = React.useState<string | null>(null);

  function handleSelectedFiles(candidateList: FileList | File[] | null) {
    const incoming = candidateList ? Array.from(candidateList) : [];

    if (multiple && onFilesChange) {
      if (incoming.length === 0) {
        setLocalError(null);
        onError?.(null);
        onFilesChange([]);
        return;
      }

      const validFiles: File[] = [...files];
      const existingNames = new Set(validFiles.map((f) => `${f.name}:${f.size}`));
      const errors: string[] = [];

      for (const candidate of incoming) {
        const result = validateExcelFile(candidate, maxBytes);
        if (!result.valid) {
          errors.push(`${candidate.name}: ${result.error ?? "Invalid file"}`);
          continue;
        }
        const key = `${candidate.name}:${candidate.size}`;
        if (!existingNames.has(key)) {
          existingNames.add(key);
          validFiles.push(candidate);
        }
      }

      const errMsg = errors.length > 0 ? errors.join(" · ") : null;
      setLocalError(errMsg);
      onError?.(errMsg);
      onFilesChange(validFiles);
      return;
    }

    const candidate = incoming[0] ?? null;
    if (!candidate) {
      setLocalError(null);
      setSanitizedName(null);
      onError?.(null);
      onFileChange?.(null);
      return;
    }

    const result = validateExcelFile(candidate, maxBytes);
    if (!result.valid) {
      const err = result.error ?? "Invalid file selected.";
      setLocalError(err);
      setSanitizedName(null);
      onError?.(err);
      onFileChange?.(null);
      return;
    }

    setLocalError(null);
    setSanitizedName(result.sanitizedName);
    onError?.(null);
    onFileChange?.(candidate, result.sanitizedName);
  }

  function removeMultiFile(index: number) {
    if (!onFilesChange) return;
    const next = files.filter((_, i) => i !== index);
    onFilesChange(next);
  }

  const hasSelection = multiple ? files.length > 0 : Boolean(file);

  return (
    <div className={cn("space-y-2", className)}>
      <div
        onDragOver={(event) => {
          event.preventDefault();
          if (!disabled) setDragging(true);
        }}
        onDragLeave={() => setDragging(false)}
        onDrop={(event) => {
          event.preventDefault();
          setDragging(false);
          if (disabled) return;
          handleSelectedFiles(event.dataTransfer.files);
        }}
        onClick={() => !disabled && inputRef.current?.click()}
        role="button"
        tabIndex={disabled ? -1 : 0}
        onKeyDown={(event) => {
          if (!disabled && (event.key === "Enter" || event.key === " ")) {
            event.preventDefault();
            inputRef.current?.click();
          }
        }}
        className={cn(
          "flex cursor-pointer flex-col items-center justify-center rounded-none px-4 py-7 text-center transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-2 focus-visible:ring-offset-background",
          dragging
            ? "bg-primary-soft"
            : localError
              ? "bg-destructive-soft"
              : hasSelection
                ? "bg-success-soft"
                : "bg-muted hover:bg-secondary",
          disabled && "cursor-not-allowed bg-secondary text-muted-foreground",
        )}
      >
        <input
          id={id}
          ref={inputRef}
          type="file"
          multiple={multiple}
          accept=".xlsx,.xls,.csv,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,application/vnd.ms-excel,text/csv"
          disabled={disabled}
          className="sr-only"
          onChange={(event) => {
            handleSelectedFiles(event.target.files);
            event.target.value = "";
          }}
        />

        {multiple && files.length > 0 ? (
          <div className="w-full max-w-2xl space-y-2 text-left">
            <div className="flex items-center justify-between gap-2 pb-1">
              <p className="text-xs font-semibold text-foreground">
                {files.length} spreadsheet{files.length === 1 ? "" : "s"} queued
                — tap anywhere here to add more
              </p>
              <button
                type="button"
                onClick={(event) => {
                  event.stopPropagation();
                  handleSelectedFiles(null);
                }}
                className="bg-secondary px-2.5 py-1 text-[11px] font-medium text-muted-foreground hover:bg-accent hover:text-foreground"
              >
                Clear all
              </button>
            </div>
            <div className="grid gap-2 sm:grid-cols-2">
              {files.map((item, idx) => (
                <div
                  key={`${item.name}-${item.size}-${idx}`}
                  className="flex items-center justify-between gap-2 bg-card px-3 py-2"
                >
                  <div className="flex min-w-0 items-center gap-2.5">
                    <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-none bg-success-soft text-success">
                      <FileSpreadsheet className="h-4 w-4" />
                    </div>
                    <div className="min-w-0">
                      <p className="truncate text-xs font-semibold text-foreground">
                        {item.name}
                      </p>
                      <p className="flex items-center gap-1 text-[11px] tabular-nums text-muted-foreground">
                        <CheckCircle2 className="h-3 w-3 text-success" />
                        <span>{formatBytes(item.size)}</span>
                      </p>
                    </div>
                  </div>
                  <button
                    type="button"
                    aria-label={`Remove ${item.name}`}
                    onClick={(event) => {
                      event.stopPropagation();
                      removeMultiFile(idx);
                    }}
                    className="flex h-7 w-7 shrink-0 items-center justify-center rounded-none bg-secondary text-muted-foreground hover:bg-accent hover:text-foreground"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))}
            </div>
          </div>
        ) : !multiple && file ? (
          <div className="flex w-full max-w-md items-center justify-between gap-3 bg-card px-3.5 py-2.5 text-left">
            <div className="flex min-w-0 items-center gap-3">
              <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-none bg-success-soft text-success">
                <FileSpreadsheet className="h-4 w-4" />
              </div>
              <div className="min-w-0">
                <p className="truncate text-sm font-medium text-foreground">
                  {sanitizedName ?? file.name}
                </p>
                <p className="flex items-center gap-1.5 text-xs tabular-nums text-muted-foreground">
                  <CheckCircle2 className="h-3.5 w-3.5 text-success" />
                  <span>Validated · {formatBytes(file.size)}</span>
                </p>
              </div>
            </div>
            <button
              type="button"
              aria-label="Remove selected file"
              onClick={(event) => {
                event.stopPropagation();
                handleSelectedFiles(null);
              }}
              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-none bg-secondary text-muted-foreground hover:bg-accent hover:text-foreground"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        ) : (
          <>
            <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-none bg-secondary text-foreground">
              <Upload className="h-4 w-4" />
            </div>
            <p className="text-sm font-semibold tracking-[-0.01em] text-foreground">
              {title ??
                (multiple
                  ? "Drop one or multiple Verizon Excel/CSV sheets, or tap to browse"
                  : "Drop Verizon Excel or CSV spreadsheet, or tap to browse")}
            </p>
            <p className="mt-1 text-xs text-muted-foreground">
              {subtitle ??
                `Supports .xlsx, .xls, and .csv up to ${Math.round(maxBytes / (1024 * 1024))} MB · Original filenames retained unmodified`}
            </p>
          </>
        )}
      </div>

      {localError ? (
        <p
          role="alert"
          className="flex items-center gap-1.5 text-xs font-medium text-destructive"
        >
          <AlertCircle className="h-3.5 w-3.5 shrink-0" />
          <span>{localError}</span>
        </p>
      ) : null}
    </div>
  );
}
