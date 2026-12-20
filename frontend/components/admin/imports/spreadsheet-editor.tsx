"use client";

import * as React from "react";
import {
  AlertCircle,
  Columns,
  Edit3,
  MoreVertical,
  Plus,
  RotateCcw,
  Save,
  Search,
  Trash2,
  Undo2,
} from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { DropdownMenu } from "@/components/ui/dropdown-menu";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { importsApi, type ImportRowFilter } from "@/lib/imports";
import { cn } from "@/lib/utils";
import type { PaginationMeta } from "@/types/api";
import type {
  ColumnMapping,
  ImportGridRow,
  ImportRecord,
} from "@/types/domain";

export interface SpreadsheetEditorProps {
  importRecord: ImportRecord;
  initialFilter?: ImportRowFilter;
  onImportUpdated: (updated: ImportRecord) => void;
}

function getMappedFieldLabel(
  columnName: string,
  mapping: ColumnMapping,
): string | null {
  if (mapping.source_item_id === columnName) return "Item ID";
  if (mapping.model === columnName) return "Model";
  if (mapping.category === columnName) return "Category";
  if (mapping.grade === columnName) return "Grade";
  if (mapping.condition === columnName) return "Condition";
  if (mapping.description === columnName) return "Description";
  if (mapping.quantity === columnName) return "Quantity";
  if (mapping.reference_price === columnName) return "Ref Price";
  return null;
}

export function SpreadsheetEditor({
  importRecord,
  initialFilter = "all",
  onImportUpdated,
}: SpreadsheetEditorProps) {
  const { toast } = useToast();
  const isLocked = importRecord.status === "PUBLISHED";

  const [rows, setRows] = React.useState<ImportGridRow[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [page, setPage] = React.useState(1);
  const [filter, setFilter] = React.useState<ImportRowFilter>(initialFilter);
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [reloadTick, setReloadTick] = React.useState(0);
  const [isLoadingRows, setIsLoadingRows] = React.useState(true);
  const [rowsError, setRowsError] = React.useState<unknown>(null);

  // Inline cell editing
  const [editingCell, setEditingCell] = React.useState<{
    rowId: string;
    column: string;
  } | null>(null);
  const [cellDraft, setCellDraft] = React.useState("");
  const [savingRowId, setSavingRowId] = React.useState<string | null>(null);

  // Column management modals
  const [addColOpen, setAddColOpen] = React.useState(false);
  const [newColName, setNewColName] = React.useState("");
  const [newColDefault, setNewColDefault] = React.useState("");
  const [newColAfter, setNewColAfter] = React.useState("");

  const [renameTarget, setRenameTarget] = React.useState<string | null>(null);
  const [renameNextName, setRenameNextName] = React.useState("");

  const [removeTarget, setRemoveTarget] = React.useState<string | null>(null);

  // Add row modal
  const [addRowOpen, setAddRowOpen] = React.useState(false);
  const [newRowCells, setNewRowCells] = React.useState<Record<string, string>>(
    {},
  );

  // Reset entire sheet confirmation
  const [resetOpen, setResetOpen] = React.useState(false);

  const [modalError, setModalError] = React.useState<unknown>(null);
  const [isMutating, setIsMutating] = React.useState(false);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 240);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  React.useEffect(() => {
    const controller = new AbortController();

    importsApi
      .listRows(
        importRecord.id,
        {
          page,
          per_page: 40,
          filter,
          search: debouncedSearch || undefined,
        },
        controller.signal,
      )
      .then((res) => {
        setRows(res.data);
        setPagination(res.pagination);
        setRowsError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setRowsError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsLoadingRows(false);
        }
      });

    return () => controller.abort();
  }, [
    importRecord.id,
    importRecord.updated_at,
    page,
    filter,
    debouncedSearch,
    reloadTick,
  ]);

  async function refreshParentAndRows() {
    try {
      const fresh = await importsApi.get(importRecord.id);
      onImportUpdated(fresh.data);
    } catch {
      // Fall back to row reload
    }
    setReloadTick((t) => t + 1);
  }

  function startEditingCell(row: ImportGridRow, column: string) {
    if (isLocked || row.is_deleted) return;
    setEditingCell({ rowId: row.id, column });
    setCellDraft(row.working_data[column] ?? "");
  }

  async function commitCellEdit(row: ImportGridRow, column: string) {
    const previous = row.working_data[column] ?? "";
    const trimmedNext = cellDraft.trim();
    setEditingCell(null);

    if (trimmedNext === previous) return;

    setSavingRowId(row.id);
    try {
      const res = await importsApi.updateRow(importRecord.id, row.id, {
        cells: { [column]: trimmedNext },
      });
      setRows((prev) => prev.map((r) => (r.id === row.id ? res.data : r)));
      const fresh = await importsApi.get(importRecord.id);
      onImportUpdated(fresh.data);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Failed to save cell",
        description: getErrorMessage(err),
      });
    } finally {
      setSavingRowId(null);
    }
  }

  async function handleToggleDeleteRow(row: ImportGridRow) {
    setSavingRowId(row.id);
    try {
      await importsApi.updateRow(importRecord.id, row.id, {
        is_deleted: !row.is_deleted,
      });
      toast({
        variant: "info",
        title: row.is_deleted ? "Row restored" : "Row removed from working sheet",
        description: row.is_deleted
          ? `Row #${row.row_number} is active again.`
          : `Row #${row.row_number} moved to Deleted tab (original file preserved).`,
      });
      await refreshParentAndRows();
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Could not update row",
        description: getErrorMessage(err),
      });
    } finally {
      setSavingRowId(null);
    }
  }

  async function handleRevertRow(row: ImportGridRow) {
    setSavingRowId(row.id);
    try {
      const res = await importsApi.updateRow(importRecord.id, row.id, {
        reset_to_original: true,
      });
      setRows((prev) => prev.map((r) => (r.id === row.id ? res.data : r)));
      const fresh = await importsApi.get(importRecord.id);
      onImportUpdated(fresh.data);
      toast({
        variant: "success",
        title: "Row reverted",
        description: `Row #${row.row_number} restored to original uploaded values.`,
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Could not revert row",
        description: getErrorMessage(err),
      });
    } finally {
      setSavingRowId(null);
    }
  }

  async function handleAddColumn(event: React.FormEvent) {
    event.preventDefault();
    setModalError(null);
    const cleaned = newColName.trim();
    if (!cleaned) {
      toast({
        variant: "destructive",
        title: "Column name required",
        description: "Enter a name for the new column.",
      });
      return;
    }

    setIsMutating(true);
    try {
      const res = await importsApi.addColumn(importRecord.id, {
        column_name: cleaned,
        default_value: newColDefault.trim() || undefined,
        insert_after: newColAfter || undefined,
      });
      onImportUpdated(res.data);
      setAddColOpen(false);
      setNewColName("");
      setNewColDefault("");
      setNewColAfter("");
      setReloadTick((t) => t + 1);
      toast({
        variant: "success",
        title: "Column added",
        description: `Added "${cleaned}" to working spreadsheet.`,
      });
    } catch (err) {
      setModalError(err);
    } finally {
      setIsMutating(false);
    }
  }

  async function handleRenameColumn(event: React.FormEvent) {
    event.preventDefault();
    if (!renameTarget) return;
    setModalError(null);
    const cleaned = renameNextName.trim();
    if (!cleaned) return;

    setIsMutating(true);
    try {
      const res = await importsApi.renameColumn(importRecord.id, {
        old_name: renameTarget,
        new_name: cleaned,
      });
      onImportUpdated(res.data);
      setRenameTarget(null);
      setRenameNextName("");
      setReloadTick((t) => t + 1);
      toast({
        variant: "success",
        title: "Column renamed",
        description: `Renamed "${renameTarget}" to "${cleaned}".`,
      });
    } catch (err) {
      setModalError(err);
    } finally {
      setIsMutating(false);
    }
  }

  async function handleRemoveColumn() {
    if (!removeTarget) return;
    setModalError(null);
    setIsMutating(true);
    try {
      const res = await importsApi.removeColumn(importRecord.id, removeTarget);
      onImportUpdated(res.data);
      const removed = removeTarget;
      setRemoveTarget(null);
      setReloadTick((t) => t + 1);
      toast({
        variant: "info",
        title: "Column removed",
        description: `Removed "${removed}" from the working sheet (original file untouched).`,
      });
    } catch (err) {
      setModalError(err);
    } finally {
      setIsMutating(false);
    }
  }

  async function handleAddRow(event: React.FormEvent) {
    event.preventDefault();
    setModalError(null);
    setIsMutating(true);
    try {
      await importsApi.addRow(importRecord.id, newRowCells);
      setAddRowOpen(false);
      setNewRowCells({});
      await refreshParentAndRows();
      toast({
        variant: "success",
        title: "Row added",
        description: "New row appended and validated.",
      });
    } catch (err) {
      setModalError(err);
    } finally {
      setIsMutating(false);
    }
  }

  async function handleResetAll() {
    setModalError(null);
    setIsMutating(true);
    try {
      const res = await importsApi.resetToOriginal(importRecord.id);
      onImportUpdated(res.data);
      setResetOpen(false);
      setFilter("all");
      setPage(1);
      setReloadTick((t) => t + 1);
      toast({
        variant: "success",
        title: "Spreadsheet reset",
        description:
          "All columns and rows restored to the exact original uploaded content.",
      });
    } catch (err) {
      setModalError(err);
    } finally {
      setIsMutating(false);
    }
  }

  const originalHeaderSet = React.useMemo(
    () => new Set(importRecord.original_headers),
    [importRecord.original_headers],
  );

  const summary = importRecord.validation_summary ?? {};
  const editedCount = summary.edited_rows ?? 0;
  const deletedCount = summary.deleted_rows ?? 0;

  return (
    <div className="space-y-4">
      {isLocked ? (
        <Alert variant="info">
          <AlertTitle>Import confirmed &amp; published</AlertTitle>
          <AlertDescription>
            This working spreadsheet is read-only because its rows have already
            been persisted to auction inventory. You can still convert/export it
            to Excel or CSV, or download the original uploaded file.
          </AlertDescription>
        </Alert>
      ) : null}

      {/* Editor Toolbar */}
      <div className="flex flex-col gap-3 xl:flex-row xl:items-center xl:justify-between">
        <Tabs
          variant="segmented"
          value={filter}
          onValueChange={(next) => {
            setFilter(next as ImportRowFilter);
            setPage(1);
            setIsLoadingRows(true);
          }}
          options={[
            {
              value: "all",
              label: "Active",
              count: importRecord.total_rows,
            },
            {
              value: "errors",
              label: "Errors",
              count: importRecord.error_rows,
            },
            {
              value: "edited",
              label: "Edited",
              count: editedCount,
            },
            {
              value: "deleted",
              label: "Deleted",
              count: deletedCount,
            },
          ]}
        />

        <div className="flex flex-wrap items-center gap-2">
          <div className="w-full sm:w-60">
            <Input
              value={searchInput}
              sanitizer="search"
              maxLength={120}
              clearable
              placeholder="Search cell values…"
              leftAddon={<Search className="h-4 w-4 text-muted-foreground" />}
              onValueChange={setSearchInput}
            />
          </div>

          {!isLocked ? (
            <>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                leftIcon={<Columns className="h-3.5 w-3.5" />}
                onClick={() => {
                  setModalError(null);
                  setNewColName("");
                  setNewColDefault("");
                  setNewColAfter("");
                  setAddColOpen(true);
                }}
              >
                Add Column
              </Button>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                leftIcon={<Plus className="h-3.5 w-3.5" />}
                onClick={() => {
                  setModalError(null);
                  setNewRowCells({});
                  setAddRowOpen(true);
                }}
              >
                Add Row
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
                onClick={() => {
                  setModalError(null);
                  setResetOpen(true);
                }}
              >
                Reset to Original
              </Button>
            </>
          ) : null}
        </div>
      </div>

      {!isLocked ? (
        <p className="text-xs text-muted-foreground">
          Click any cell to edit inline (<kbd className="font-mono">Enter</kbd>{" "}
          to save, <kbd className="font-mono">Esc</kbd> to cancel). Use column
          menus to rename or remove columns. Original uploaded values are always
          preserved.
        </p>
      ) : null}

      {rowsError ? <ApiErrorBanner error={rowsError} /> : null}

      <SmoothReveal
        isLoading={isLoadingRows}
        skeleton={
          <div className="space-y-1">
            {[1, 2, 3, 4, 5, 6].map((i) => (
              <Skeleton key={i} className="h-11 w-full" />
            ))}
          </div>
        }
      >
        {rows.length === 0 ? (
          <EmptyState
            title={
              filter === "errors"
                ? "Zero validation errors"
                : filter === "edited"
                  ? "No edited rows yet"
                  : filter === "deleted"
                    ? "No deleted rows"
                    : "No matching rows"
            }
            description={
              filter === "errors"
                ? "All active rows passed validation and are ready to import."
                : "Adjust your row filter or search term to inspect spreadsheet rows."
            }
          />
        ) : (
          <div className="space-y-3">
            <div className="-mx-4 overflow-x-auto sm:mx-0">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="bg-secondary text-foreground">
                    <th className="sticky left-0 z-10 w-20 bg-secondary px-3 py-2.5 font-semibold uppercase tracking-wider text-muted-foreground">
                      Row
                    </th>
                    {importRecord.working_headers.map((col) => {
                      const mappedLabel = getMappedFieldLabel(
                        col,
                        importRecord.column_mapping,
                      );
                      const isAddedCol = !originalHeaderSet.has(col);
                      return (
                        <th
                          key={col}
                          className="min-w-[165px] max-w-[260px] px-3 py-2.5 align-top font-semibold"
                        >
                          <div className="flex items-start justify-between gap-1.5">
                            <div className="min-w-0 space-y-1">
                              <p className="truncate text-xs font-semibold text-foreground">
                                {col}
                              </p>
                              <div className="flex flex-wrap items-center gap-1">
                                {mappedLabel ? (
                                  <Badge variant="default" className="text-[10px]">
                                    {mappedLabel}
                                  </Badge>
                                ) : (
                                  <Badge
                                    variant="outline"
                                    className="text-[10px]"
                                  >
                                    Attribute
                                  </Badge>
                                )}
                                {isAddedCol ? (
                                  <Badge variant="info" className="text-[10px]">
                                    Added
                                  </Badge>
                                ) : null}
                              </div>
                            </div>

                            {!isLocked ? (
                              <DropdownMenu
                                align="right"
                                label={`Column: ${col}`}
                                items={[
                                  {
                                    id: "rename",
                                    label: "Rename Column",
                                    icon: <Edit3 className="h-3.5 w-3.5" />,
                                    onSelect: () => {
                                      setModalError(null);
                                      setRenameTarget(col);
                                      setRenameNextName(col);
                                    },
                                  },
                                  {
                                    id: "remove",
                                    label: "Delete Column",
                                    icon: <Trash2 className="h-3.5 w-3.5" />,
                                    destructive: true,
                                    dividerBefore: true,
                                    disabled:
                                      importRecord.working_headers.length <= 1,
                                    onSelect: () => {
                                      setModalError(null);
                                      setRemoveTarget(col);
                                    },
                                  },
                                ]}
                                trigger={
                                  <button
                                    type="button"
                                    aria-label={`Column options for ${col}`}
                                    className="flex h-6 w-6 shrink-0 items-center justify-center bg-muted text-muted-foreground hover:bg-accent hover:text-foreground"
                                  >
                                    <MoreVertical className="h-3.5 w-3.5" />
                                  </button>
                                }
                              />
                            ) : null}
                          </div>
                        </th>
                      );
                    })}
                    {!isLocked ? (
                      <th className="w-24 px-3 py-2.5 text-right font-semibold uppercase tracking-wider text-muted-foreground">
                        Row
                      </th>
                    ) : null}
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row, idx) => {
                    const isSaving = savingRowId === row.id;
                    const rowBg = row.is_deleted
                      ? "bg-secondary text-muted-foreground"
                      : idx % 2 === 0
                        ? "bg-card"
                        : "bg-muted";

                    return (
                      <tr key={row.id} className={rowBg}>
                        <td
                          className={cn(
                            "sticky left-0 z-10 px-3 py-2 align-top font-mono tabular-nums",
                            rowBg,
                          )}
                        >
                          <div className="flex flex-col gap-1">
                            <span className="font-semibold text-foreground">
                              #{row.row_number}
                            </span>
                            {!row.is_valid && !row.is_deleted ? (
                              <Badge
                                variant="destructive"
                                className="text-[10px]"
                              >
                                <AlertCircle className="h-2.5 w-2.5" />
                                {row.errors.length}
                              </Badge>
                            ) : null}
                            {row.is_added ? (
                              <Badge variant="info" className="text-[10px]">
                                New
                              </Badge>
                            ) : row.is_edited ? (
                              <Badge variant="warning" className="text-[10px]">
                                Edited
                              </Badge>
                            ) : null}
                          </div>
                        </td>

                        {importRecord.working_headers.map((col) => {
                          const currentVal = row.working_data[col] ?? "";
                          const origVal = row.original_data[col] ?? "";
                          const cellEdited =
                            !row.is_added &&
                            originalHeaderSet.has(col) &&
                            currentVal !== origVal;
                          const cellError = row.errors.find(
                            (e) => e.column_name === col,
                          );
                          const isEditingThis =
                            editingCell?.rowId === row.id &&
                            editingCell?.column === col;

                          return (
                            <td
                              key={col}
                              className={cn(
                                "min-w-[165px] max-w-[260px] px-2.5 py-2 align-top",
                                cellError && !row.is_deleted
                                  ? "bg-destructive-soft"
                                  : cellEdited && !row.is_deleted
                                    ? "bg-warning-soft"
                                    : undefined,
                              )}
                            >
                              {isEditingThis ? (
                                <div className="space-y-1">
                                  <input
                                    type="text"
                                    autoFocus
                                    value={cellDraft}
                                    onChange={(e) =>
                                      setCellDraft(e.target.value)
                                    }
                                    onBlur={() => commitCellEdit(row, col)}
                                    onKeyDown={(e) => {
                                      if (e.key === "Enter") {
                                        e.preventDefault();
                                        commitCellEdit(row, col);
                                      } else if (e.key === "Escape") {
                                        setEditingCell(null);
                                      }
                                    }}
                                    className="w-full bg-input-focus px-2 py-1 text-xs text-foreground outline-none"
                                  />
                                  {cellEdited ? (
                                    <p className="truncate text-[10px] text-muted-foreground">
                                      Original: {origVal || "(blank)"}
                                    </p>
                                  ) : null}
                                </div>
                              ) : (
                                <button
                                  type="button"
                                  disabled={
                                    isLocked || row.is_deleted || isSaving
                                  }
                                  onClick={() => startEditingCell(row, col)}
                                  className={cn(
                                    "block w-full px-1.5 py-1 text-left transition-colors",
                                    !isLocked &&
                                      !row.is_deleted &&
                                      "cursor-text hover:bg-primary-soft",
                                    row.is_deleted && "line-through",
                                  )}
                                >
                                  <span
                                    className={cn(
                                      "block truncate text-xs",
                                      currentVal
                                        ? "text-foreground"
                                        : "text-muted-foreground",
                                    )}
                                  >
                                    {currentVal || "—"}
                                  </span>
                                  {cellError ? (
                                    <span className="mt-0.5 block text-[10px] font-medium text-destructive">
                                      {cellError.error_message}
                                    </span>
                                  ) : cellEdited ? (
                                    <span className="mt-0.5 block truncate text-[10px] text-muted-foreground">
                                      Orig: {origVal || "(blank)"}
                                    </span>
                                  ) : null}
                                </button>
                              )}
                            </td>
                          );
                        })}

                        {!isLocked ? (
                          <td className="px-3 py-2 text-right align-top">
                            <div className="inline-flex items-center justify-end gap-1">
                              {row.is_edited &&
                              !row.is_added &&
                              !row.is_deleted ? (
                                <button
                                  type="button"
                                  title="Revert row to original uploaded values"
                                  aria-label={`Revert row ${row.row_number}`}
                                  disabled={isSaving}
                                  onClick={() => handleRevertRow(row)}
                                  className="flex h-7 w-7 items-center justify-center bg-secondary text-muted-foreground hover:bg-accent hover:text-foreground"
                                >
                                  <Undo2 className="h-3.5 w-3.5" />
                                </button>
                              ) : null}
                              <button
                                type="button"
                                title={
                                  row.is_deleted
                                    ? "Restore row"
                                    : "Remove row from working sheet"
                                }
                                aria-label={
                                  row.is_deleted
                                    ? `Restore row ${row.row_number}`
                                    : `Delete row ${row.row_number}`
                                }
                                disabled={isSaving}
                                onClick={() => handleToggleDeleteRow(row)}
                                className={cn(
                                  "flex h-7 w-7 items-center justify-center bg-secondary transition-colors",
                                  row.is_deleted
                                    ? "text-primary hover:bg-primary-soft"
                                    : "text-muted-foreground hover:bg-destructive-soft hover:text-destructive",
                                )}
                              >
                                {row.is_deleted ? (
                                  <RotateCcw className="h-3.5 w-3.5" />
                                ) : (
                                  <Trash2 className="h-3.5 w-3.5" />
                                )}
                              </button>
                            </div>
                          </td>
                        ) : null}
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>

            {pagination && pagination.total_pages > 1 ? (
              <div className="flex flex-wrap items-center justify-between gap-2 pt-2 text-xs text-muted-foreground">
                <span className="tabular-nums">
                  Page{" "}
                  <strong className="text-foreground">{pagination.page}</strong>{" "}
                  of{" "}
                  <strong className="text-foreground">
                    {pagination.total_pages}
                  </strong>{" "}
                  · {pagination.total.toLocaleString()} rows
                </span>
                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={pagination.page <= 1}
                    onClick={() => {
                      setPage((p) => Math.max(1, p - 1));
                      setIsLoadingRows(true);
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
                      setIsLoadingRows(true);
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

      {/* Add Column Dialog */}
      <Dialog
        open={addColOpen}
        onOpenChange={setAddColOpen}
        title="Add Column to Working Sheet"
        description="Adds a new editable column without modifying the preserved original uploaded file."
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isMutating}
              onClick={() => setAddColOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              form="add-column-form"
              isLoading={isMutating}
              leftIcon={<Plus className="h-4 w-4" />}
            >
              Add Column
            </Button>
          </>
        }
      >
        <form
          id="add-column-form"
          onSubmit={handleAddColumn}
          className="space-y-4"
        >
          {modalError ? <ApiErrorBanner error={modalError} /> : null}
          <FormField
            id="add-col-name"
            label="Column Name"
            required
            hint="You can map this new column to any inventory field or keep it as a custom attribute."
          >
            <Input
              id="add-col-name"
              value={newColName}
              sanitizer="text"
              maxLength={100}
              placeholder="e.g. Warehouse Location"
              onValueChange={setNewColName}
            />
          </FormField>

          <FormField
            id="add-col-default"
            label="Default Value for Existing Rows"
            optional
          >
            <Input
              id="add-col-default"
              value={newColDefault}
              sanitizer="text"
              maxLength={500}
              placeholder="Optional initial cell value"
              onValueChange={setNewColDefault}
            />
          </FormField>

          <FormField
            id="add-col-after"
            label="Position"
            optional
            hint="Insert at the end or right after an existing column."
          >
            <Select
              id="add-col-after"
              value={newColAfter}
              onValueChange={setNewColAfter}
              options={[
                { value: "", label: "Append to end of table" },
                ...importRecord.working_headers.map((h) => ({
                  value: h,
                  label: `After "${h}"`,
                })),
              ]}
            />
          </FormField>
        </form>
      </Dialog>

      {/* Rename Column Dialog */}
      <Dialog
        open={Boolean(renameTarget)}
        onOpenChange={(next) => {
          if (!next) setRenameTarget(null);
        }}
        title="Rename Column"
        description={
          renameTarget
            ? `Rename "${renameTarget}" in the working sheet. Any active field mapping updates automatically.`
            : undefined
        }
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isMutating}
              onClick={() => setRenameTarget(null)}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              form="rename-column-form"
              isLoading={isMutating}
              leftIcon={<Save className="h-4 w-4" />}
            >
              Rename Column
            </Button>
          </>
        }
      >
        <form
          id="rename-column-form"
          onSubmit={handleRenameColumn}
          className="space-y-4"
        >
          {modalError ? <ApiErrorBanner error={modalError} /> : null}
          <FormField id="rename-col-input" label="New Column Name" required>
            <Input
              id="rename-col-input"
              value={renameNextName}
              sanitizer="text"
              maxLength={100}
              onValueChange={setRenameNextName}
            />
          </FormField>
        </form>
      </Dialog>

      {/* Delete Column Confirmation Dialog */}
      <Dialog
        open={Boolean(removeTarget)}
        onOpenChange={(next) => {
          if (!next) setRemoveTarget(null);
        }}
        title="Delete Working Column"
        description={
          removeTarget
            ? `Remove column "${removeTarget}" from the working sheet.`
            : undefined
        }
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isMutating}
              onClick={() => setRemoveTarget(null)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              variant="destructive"
              isLoading={isMutating}
              leftIcon={<Trash2 className="h-4 w-4" />}
              onClick={handleRemoveColumn}
            >
              Delete Column
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {modalError ? <ApiErrorBanner error={modalError} /> : null}
          <Alert variant="warning">
            <AlertTitle>Original file content stays preserved</AlertTitle>
            <AlertDescription>
              Removing this column deletes it from the working spreadsheet and
              clears any field mapping pointing to it. You can restore all
              original columns at any time with Reset to Original.
            </AlertDescription>
          </Alert>
        </div>
      </Dialog>

      {/* Add Row Dialog */}
      <Dialog
        open={addRowOpen}
        onOpenChange={setAddRowOpen}
        title="Add Spreadsheet Row"
        description="Append a new inventory row directly inside the working sheet."
        className="sm:max-w-2xl"
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isMutating}
              onClick={() => setAddRowOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              form="add-row-form"
              isLoading={isMutating}
              leftIcon={<Plus className="h-4 w-4" />}
            >
              Add Row
            </Button>
          </>
        }
      >
        <form
          id="add-row-form"
          onSubmit={handleAddRow}
          className="grid gap-3 sm:grid-cols-2"
        >
          {modalError ? (
            <div className="sm:col-span-2">
              <ApiErrorBanner error={modalError} />
            </div>
          ) : null}
          {importRecord.working_headers.map((col) => {
            const mapped = getMappedFieldLabel(
              col,
              importRecord.column_mapping,
            );
            return (
              <FormField
                key={col}
                id={`new-row-${col}`}
                label={mapped ? `${col} (${mapped})` : col}
                required={mapped === "Item ID"}
              >
                <Input
                  id={`new-row-${col}`}
                  value={newRowCells[col] ?? ""}
                  sanitizer="text"
                  maxLength={500}
                  onValueChange={(next) =>
                    setNewRowCells((prev) => ({ ...prev, [col]: next }))
                  }
                />
              </FormField>
            );
          })}
        </form>
      </Dialog>

      {/* Reset to Original Confirmation Dialog */}
      <Dialog
        open={resetOpen}
        onOpenChange={setResetOpen}
        title="Reset Spreadsheet to Original File"
        description="Discard all working column edits, cell changes, added rows, and deleted rows."
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isMutating}
              onClick={() => setResetOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              variant="destructive"
              isLoading={isMutating}
              leftIcon={<RotateCcw className="h-4 w-4" />}
              onClick={handleResetAll}
            >
              Reset Working Sheet
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {modalError ? <ApiErrorBanner error={modalError} /> : null}
          <Alert variant="warning">
            <AlertTitle>Restores exact uploaded columns &amp; values</AlertTitle>
            <AlertDescription>
              Every cell, column header, and row in this working workspace will
              be reset to match the preserved original uploaded file, and
              validation will re-run automatically.
            </AlertDescription>
          </Alert>
        </div>
      </Dialog>
    </div>
  );
}
