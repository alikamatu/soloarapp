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
  file: File | null;
  onFileChange: (file: File | null, sanitizedName?: string) => void;
  onError?: (error: string | null) => void;
  disabled?: boolean;
  className?: string;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

/**
 * Borderless, solid, sharp-square drag-and-drop Excel (.xlsx) upload zone.
 */
export function FileDropzone({
  id,
  maxBytes = 25 * 1024 * 1024,
  file,
  onFileChange,
  onError,
  disabled = false,
  className,
}: FileDropzoneProps) {
  const inputRef = React.useRef<HTMLInputElement>(null);
  const [dragging, setDragging] = React.useState(false);
  const [localError, setLocalError] = React.useState<string | null>(null);
  const [sanitizedName, setSanitizedName] = React.useState<string | null>(null);

  function handleSelectedFile(candidate: File | null) {
    if (!candidate) {
      setLocalError(null);
      setSanitizedName(null);
      onError?.(null);
      onFileChange(null);
      return;
    }

    const result = validateExcelFile(candidate, maxBytes);
    if (!result.valid) {
      const err = result.error ?? "Invalid file selected.";
      setLocalError(err);
      setSanitizedName(null);
      onError?.(err);
      onFileChange(null);
      return;
    }

    setLocalError(null);
    setSanitizedName(result.sanitizedName);
    onError?.(null);
    onFileChange(candidate, result.sanitizedName);
  }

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
          const dropped = event.dataTransfer.files?.[0] ?? null;
          handleSelectedFile(dropped);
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
          "flex cursor-pointer flex-col items-center justify-center rounded-none px-4 py-8 text-center transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-2 focus-visible:ring-offset-background",
          dragging
            ? "bg-primary-soft"
            : localError
              ? "bg-destructive-soft"
              : file
                ? "bg-success-soft"
                : "bg-muted hover:bg-secondary",
          disabled && "cursor-not-allowed bg-secondary text-muted-foreground",
        )}
      >
        <input
          id={id}
          ref={inputRef}
          type="file"
          accept=".xlsx,.xls,.csv,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,application/vnd.ms-excel,text/csv"
          disabled={disabled}
          className="sr-only"
          onChange={(event) => {
            handleSelectedFile(event.target.files?.[0] ?? null);
            event.target.value = "";
          }}
        />

        {file ? (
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
                handleSelectedFile(null);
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
              Drop Verizon Excel or CSV spreadsheet, or tap to browse
            </p>
            <p className="mt-1 text-xs text-muted-foreground">
              Supports `.xlsx`, `.xls`, and `.csv` up to{" "}
              {Math.round(maxBytes / (1024 * 1024))} MB · Original file retained
              unmodified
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
