"use client";

import * as React from "react";
import { BookmarkPlus, CheckCircle2, Save, Trash2 } from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { importsApi } from "@/lib/imports";
import type {
  ColumnMapping,
  ColumnMappingTemplate,
  ImportPreviewItem,
  ImportRecord,
} from "@/types/domain";

export interface ColumnMappingPanelProps {
  importRecord: ImportRecord;
  onImportUpdated: (updated: ImportRecord) => void;
}

const CANONICAL_FIELDS: {
  key: keyof ColumnMapping;
  label: string;
  required?: boolean;
  hint: string;
}[] = [
  {
    key: "source_item_id",
    label: "Listing Id (Primary Key)",
    required: true,
    hint: "Unique Verizon Listing Id used for bidding, duplicate detection, and won-bid matching.",
  },
  {
    key: "offer_price_column",
    label: "Unit Offer Price (Editable Bid Column)",
    hint: "The ONLY column customers edit when submitting offers (defaults to Unit Offer Price).",
  },
  {
    key: "category",
    label: "OEM / Category",
    hint: "Manufacturer or product category (e.g., APPLE, SAMSUNG, GOOGLE).",
  },
  {
    key: "grade",
    label: "Disposition / Grade",
    hint: "Verizon disposition or tier grade (e.g., DNA, DNB, DNC, DND, DNE).",
  },
  {
    key: "description",
    label: "Description / Specs",
    hint: "Device description shown in customer bid sheets.",
  },
  {
    key: "quantity",
    label: "Quantity",
    hint: "Whole number greater than 0 (defaults to 1 if unmapped or blank).",
  },
  {
    key: "model",
    label: "Model / Product Name",
    hint: "Optional separate model name column (leave unmapped to preserve SKU as attribute).",
  },
  {
    key: "condition",
    label: "Condition",
    hint: "Optional functional or inspection condition label.",
  },
  {
    key: "reference_price",
    label: "Reference / Floor Price (USD)",
    hint: "Optional reference price — do NOT map Unit Offer Price here.",
  },
];

function MappingEditorInner({
  importRecord,
  templates,
  onImportUpdated,
  onTemplatesChanged,
}: {
  importRecord: ImportRecord;
  templates: ColumnMappingTemplate[];
  onImportUpdated: (updated: ImportRecord) => void;
  onTemplatesChanged: () => void;
}) {
  const { toast } = useToast();
  const isLocked = importRecord.status === "PUBLISHED";

  const [mapping, setMapping] = React.useState<ColumnMapping>(
    () => ({ ...importRecord.column_mapping }),
  );
  const [error, setError] = React.useState<unknown>(null);
  const [isSaving, setIsSaving] = React.useState(false);

  const [preview, setPreview] = React.useState<ImportPreviewItem[] | null>(
    null,
  );
  const [saveTplOpen, setSaveTplOpen] = React.useState(false);
  const [tplName, setTplName] = React.useState("");
  const [tplDesc, setTplDesc] = React.useState("");
  const [tplDefault, setTplDefault] = React.useState(false);
  const [tplError, setTplError] = React.useState<unknown>(null);
  const [isSavingTpl, setIsSavingTpl] = React.useState(false);

  React.useEffect(() => {
    const controller = new AbortController();
    importsApi
      .preview(importRecord.id, 10, controller.signal)
      .then((res) => setPreview(res.data))
      .catch(() => {
        if (!controller.signal.aborted) setPreview([]);
      });
    return () => controller.abort();
  }, [importRecord.id, importRecord.updated_at]);

  const columnOptions = React.useMemo(
    () => [
      { value: "", label: "— Unmapped (keep as attribute if present) —" },
      ...importRecord.working_headers.map((header) => ({
        value: header,
        label: header,
      })),
    ],
    [importRecord.working_headers],
  );

  const mappedColumns = React.useMemo(() => {
    const set = new Set<string>();
    for (const val of Object.values(mapping)) {
      if (typeof val === "string" && val.trim()) {
        set.add(val);
      }
    }
    return set;
  }, [mapping]);

  const unmappedColumns = React.useMemo(
    () => importRecord.working_headers.filter((h) => !mappedColumns.has(h)),
    [importRecord.working_headers, mappedColumns],
  );

  async function handleSaveMapping() {
    setError(null);
    setIsSaving(true);
    try {
      const res = await importsApi.updateMapping(importRecord.id, mapping);
      onImportUpdated(res.data);
      toast({
        variant: "success",
        title: "Column mapping applied",
        description: `Re-validated ${res.data.total_rows} active row(s): ${res.data.valid_rows} valid, ${res.data.error_rows} error(s).`,
      });
    } catch (err) {
      setError(err);
    } finally {
      setIsSaving(false);
    }
  }

  function applyTemplate(tpl: ColumnMappingTemplate) {
    const headerSet = new Set(importRecord.working_headers);
    const filtered: ColumnMapping = {};
    for (const field of CANONICAL_FIELDS) {
      const candidate = tpl.mapping[field.key];
      if (candidate && headerSet.has(candidate)) {
        filtered[field.key] = candidate;
      } else {
        filtered[field.key] = null;
      }
    }
    setMapping(filtered);
    toast({
      variant: "info",
      title: `Applied template "${tpl.name}"`,
      description: "Click Apply Mapping & Validate to run validation.",
    });
  }

  async function handleCreateTemplate(event: React.FormEvent) {
    event.preventDefault();
    setTplError(null);
    if (tplName.trim().length < 2) return;

    setIsSavingTpl(true);
    try {
      await importsApi.createMappingTemplate({
        name: tplName.trim(),
        description: tplDesc.trim() || undefined,
        worksheet_name: importRecord.worksheet_name || undefined,
        mapping,
        is_default: tplDefault,
      });
      setSaveTplOpen(false);
      setTplName("");
      setTplDesc("");
      setTplDefault(false);
      onTemplatesChanged();
      toast({
        variant: "success",
        title: "Mapping template saved",
        description: "You can reuse this template on future Verizon uploads.",
      });
    } catch (err) {
      setTplError(err);
    } finally {
      setIsSavingTpl(false);
    }
  }

  async function handleDeleteTemplate(tpl: ColumnMappingTemplate) {
    try {
      await importsApi.deleteMappingTemplate(tpl.id);
      onTemplatesChanged();
      toast({
        variant: "info",
        title: "Template deleted",
        description: `"${tpl.name}" removed.`,
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Could not delete template",
        description: getErrorMessage(err),
      });
    }
  }

  return (
    <div className="space-y-6">
      {error ? <ApiErrorBanner error={error} /> : null}

      <div className="grid gap-6 lg:grid-cols-[1.4fr_1fr]">
        {/* Mapping Selectors */}
        <div className="space-y-4 bg-muted p-5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-semibold text-foreground">
                Field Column Mapping
              </h3>
              <p className="text-xs text-muted-foreground">
                Map any column from your working spreadsheet (including newly
                added columns) to platform inventory fields.
              </p>
            </div>
            {!isLocked ? (
              <div className="flex items-center gap-2">
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  leftIcon={<BookmarkPlus className="h-3.5 w-3.5" />}
                  onClick={() => {
                    setTplError(null);
                    setSaveTplOpen(true);
                  }}
                >
                  Save Template
                </Button>
                <Button
                  type="button"
                  size="sm"
                  isLoading={isSaving}
                  leftIcon={<Save className="h-3.5 w-3.5" />}
                  onClick={handleSaveMapping}
                >
                  Apply &amp; Validate
                </Button>
              </div>
            ) : null}
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            {CANONICAL_FIELDS.map((field) => (
              <FormField
                key={field.key}
                id={`map-${field.key}`}
                label={field.label}
                required={field.required}
                hint={field.hint}
              >
                <Select
                  id={`map-${field.key}`}
                  value={mapping[field.key] ?? ""}
                  options={columnOptions}
                  disabled={isLocked || isSaving}
                  onValueChange={(next) =>
                    setMapping((prev) => ({
                      ...prev,
                      [field.key]: next || null,
                    }))
                  }
                />
              </FormField>
            ))}
          </div>
        </div>

        {/* Unmapped Columns + Saved Templates */}
        <div className="space-y-4">
          <div className="space-y-3 bg-muted p-5">
            <h3 className="text-sm font-semibold text-foreground">
              Preserved Custom Attributes ({unmappedColumns.length})
            </h3>
            <p className="text-xs leading-relaxed text-muted-foreground">
              Every unmapped working column is automatically preserved in both{" "}
              <code className="font-mono">item_attributes</code> and{" "}
              <code className="font-mono">raw_row_data</code> so no Verizon
              column is ever lost.
            </p>
            {unmappedColumns.length === 0 ? (
              <p className="text-xs text-muted-foreground">
                All columns are mapped to canonical fields.
              </p>
            ) : (
              <div className="flex flex-wrap gap-1.5">
                {unmappedColumns.map((col) => (
                  <Badge key={col} variant="secondary">
                    {col}
                  </Badge>
                ))}
              </div>
            )}
          </div>

          <div className="space-y-3 bg-muted p-5">
            <h3 className="text-sm font-semibold text-foreground">
              Saved Mapping Templates ({templates.length})
            </h3>
            {templates.length === 0 ? (
              <p className="text-xs text-muted-foreground">
                No templates saved yet. Configure a mapping and click Save
                Template to reuse it across daily uploads.
              </p>
            ) : (
              <div className="space-y-2">
                {templates.map((tpl) => (
                  <div
                    key={tpl.id}
                    className="flex items-center justify-between gap-2 bg-card px-3 py-2.5"
                  >
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5">
                        <p className="truncate text-xs font-semibold text-foreground">
                          {tpl.name}
                        </p>
                        {tpl.is_default ? (
                          <Badge variant="default" className="text-[10px]">
                            Default
                          </Badge>
                        ) : null}
                      </div>
                      {tpl.description ? (
                        <p className="truncate text-[11px] text-muted-foreground">
                          {tpl.description}
                        </p>
                      ) : null}
                    </div>
                    <div className="flex shrink-0 items-center gap-1">
                      {!isLocked ? (
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          onClick={() => applyTemplate(tpl)}
                        >
                          Apply
                        </Button>
                      ) : null}
                      <button
                        type="button"
                        aria-label={`Delete template ${tpl.name}`}
                        onClick={() => handleDeleteTemplate(tpl)}
                        className="flex h-8 w-8 items-center justify-center bg-secondary text-muted-foreground hover:bg-destructive-soft hover:text-destructive"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Live Normalized Preview */}
      <div className="space-y-3">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold text-foreground">
              Normalized Inventory Preview
            </h3>
            <p className="text-xs text-muted-foreground">
              Preview of how valid working rows will be stored in{" "}
              <code className="font-mono">auction_items</code> once confirmed.
            </p>
          </div>
          <Badge variant="success">
            <CheckCircle2 className="h-3 w-3" />
            <span>{importRecord.valid_rows.toLocaleString()} valid rows</span>
          </Badge>
        </div>

        <SmoothReveal
          isLoading={preview === null}
          skeleton={<Skeleton className="h-32 w-full" />}
        >
          {preview && preview.length === 0 ? (
            <Alert variant="warning">
              <AlertTitle>No valid preview rows yet</AlertTitle>
              <AlertDescription>
                Map a column to Item ID and resolve row errors to inspect
                normalized inventory items.
              </AlertDescription>
            </Alert>
          ) : (
            <div className="-mx-4 overflow-x-auto sm:mx-0">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="bg-muted text-[11px] uppercase tracking-wider text-muted-foreground">
                    <th className="px-3 py-2.5">Row</th>
                    <th className="px-3 py-2.5">Item ID</th>
                    <th className="px-3 py-2.5">Model</th>
                    <th className="px-3 py-2.5">Category</th>
                    <th className="px-3 py-2.5">Grade</th>
                    <th className="px-3 py-2.5">Condition</th>
                    <th className="px-3 py-2.5 text-right">Qty</th>
                    <th className="px-3 py-2.5 text-right">Ref Price</th>
                    <th className="px-3 py-2.5">Extra Attributes</th>
                  </tr>
                </thead>
                <tbody>
                  {(preview ?? []).map((item, idx) => {
                    const attrEntries = Object.entries(item.attributes);
                    return (
                      <tr
                        key={item.row_number}
                        className={idx % 2 === 0 ? "bg-card" : "bg-muted"}
                      >
                        <td className="px-3 py-2.5 font-mono tabular-nums text-muted-foreground">
                          #{item.row_number}
                        </td>
                        <td className="px-3 py-2.5 font-mono font-semibold text-foreground">
                          {item.source_item_id}
                        </td>
                        <td className="px-3 py-2.5">{item.model ?? "—"}</td>
                        <td className="px-3 py-2.5">{item.category ?? "—"}</td>
                        <td className="px-3 py-2.5">
                          {item.grade ? (
                            <Badge variant="outline">{item.grade}</Badge>
                          ) : (
                            "—"
                          )}
                        </td>
                        <td className="px-3 py-2.5">{item.condition ?? "—"}</td>
                        <td className="px-3 py-2.5 text-right tabular-nums">
                          {item.quantity}
                        </td>
                        <td className="px-3 py-2.5 text-right font-mono tabular-nums">
                          {item.reference_price
                            ? `$${item.reference_price}`
                            : "—"}
                        </td>
                        <td className="px-3 py-2.5">
                          {attrEntries.length === 0 ? (
                            <span className="text-muted-foreground">—</span>
                          ) : (
                            <div className="flex flex-wrap gap-1">
                              {attrEntries.slice(0, 3).map(([k, v]) => (
                                <span
                                  key={k}
                                  className="bg-secondary px-1.5 py-0.5 text-[10px]"
                                >
                                  {k}: {v}
                                </span>
                              ))}
                              {attrEntries.length > 3 ? (
                                <span className="text-[10px] text-muted-foreground">
                                  +{attrEntries.length - 3} more
                                </span>
                              ) : null}
                            </div>
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </SmoothReveal>
      </div>

      {/* Save Template Dialog */}
      <Dialog
        open={saveTplOpen}
        onOpenChange={setSaveTplOpen}
        title="Save Column Mapping Template"
        description="Reuse this column mapping on future daily Verizon spreadsheet imports."
        footer={
          <>
            <Button
              type="button"
              variant="ghost"
              disabled={isSavingTpl}
              onClick={() => setSaveTplOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              form="save-mapping-template-form"
              isLoading={isSavingTpl}
              leftIcon={<Save className="h-4 w-4" />}
            >
              Save Template
            </Button>
          </>
        }
      >
        <form
          id="save-mapping-template-form"
          onSubmit={handleCreateTemplate}
          className="space-y-4"
        >
          {tplError ? <ApiErrorBanner error={tplError} /> : null}
          <FormField id="tpl-name" label="Template Name" required>
            <Input
              id="tpl-name"
              value={tplName}
              sanitizer="text"
              maxLength={100}
              placeholder="Verizon Standard Wireless Sheet"
              onValueChange={setTplName}
            />
          </FormField>
          <FormField id="tpl-desc" label="Description" optional>
            <Input
              id="tpl-desc"
              value={tplDesc}
              sanitizer="text"
              maxLength={300}
              placeholder="Daily smartphone & tablet wholesale feed"
              onValueChange={setTplDesc}
            />
          </FormField>
          <Checkbox
            checked={tplDefault}
            onCheckedChange={setTplDefault}
            label="Set as default mapping template"
          />
        </form>
      </Dialog>
    </div>
  );
}

export function ColumnMappingPanel({
  importRecord,
  onImportUpdated,
}: ColumnMappingPanelProps) {
  const [templates, setTemplates] = React.useState<ColumnMappingTemplate[]>([]);
  const [tplTick, setTplTick] = React.useState(0);

  React.useEffect(() => {
    const controller = new AbortController();
    importsApi
      .listMappingTemplates(controller.signal)
      .then((res) => setTemplates(res.data))
      .catch(() => {});
    return () => controller.abort();
  }, [tplTick]);

  return (
    <MappingEditorInner
      key={`${importRecord.id}-${importRecord.updated_at}`}
      importRecord={importRecord}
      templates={templates}
      onImportUpdated={onImportUpdated}
      onTemplatesChanged={() => setTplTick((t) => t + 1)}
    />
  );
}
