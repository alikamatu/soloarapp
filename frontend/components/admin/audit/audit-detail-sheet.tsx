"use client";

import * as React from "react";
import {
  Activity,
  Check,
  Code2,
  Copy,
  Filter,
  Globe,
  Hash,
  Layers,
  Monitor,
  ShieldAlert,
  User,
} from "lucide-react";

import {
  actorRoleBadgeVariant,
  categoryLabel,
  formatAuditActionTitle,
  formatAuditTimestampLocal,
  formatAuditTimestampUtc,
  formatEntityTypeLabel,
  formatMetadataKey,
  parseUserAgentSummary,
  severityBadgeVariant,
  severityLabel,
  summarizeAuditMetadata,
  truncateUuid,
} from "@/components/admin/audit/audit-helpers";
import { formatRelativeTime } from "@/components/admin/auctions/auction-ui-helpers";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { auditApi } from "@/lib/audit";
import type { AuditLogDetail, AuditLogRecord } from "@/types/domain";

export interface AuditDetailSheetProps {
  auditId: string | null;
  onClose: () => void;
  onSelectAuditId: (id: string) => void;
  onPivotRequestId: (requestId: string) => void;
  onPivotEntity: (entityType: string, entityId: string) => void;
  onPivotActor: (actorUserId: string) => void;
  onPivotIp: (ipAddress: string) => void;
}

interface RevisionSample {
  listing_id?: string;
  original_filename?: string;
  previous_price?: string;
  new_price?: string;
}

function formatScalarValue(value: unknown): string {
  if (value === null || value === undefined) return "—";
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (typeof value === "string") return value;
  if (typeof value === "number") return String(value);
  return JSON.stringify(value);
}

export function AuditDetailSheet({
  auditId,
  onClose,
  onSelectAuditId,
  onPivotRequestId,
  onPivotEntity,
  onPivotActor,
  onPivotIp,
}: AuditDetailSheetProps) {
  const { toast } = useToast();
  const [detail, setDetail] = React.useState<AuditLogDetail | null>(null);
  const [resolvedId, setResolvedId] = React.useState<string | null>(null);
  const [error, setError] = React.useState<unknown>(null);
  const [showRawJson, setShowRawJson] = React.useState(false);
  const [copiedField, setCopiedField] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!auditId) return;
    const controller = new AbortController();

    auditApi
      .getDetail(auditId, controller.signal)
      .then((res) => {
        setDetail(res.data);
        setError(null);
        setResolvedId(auditId);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setError(err);
        setDetail(null);
        setResolvedId(auditId);
      });

    return () => controller.abort();
  }, [auditId]);

  const isLoading = Boolean(auditId && resolvedId !== auditId);
  const event: AuditLogRecord | null =
    detail && detail.event.id === auditId ? detail.event : null;

  async function copyText(field: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedField(field);
      toast({
        variant: "success",
        title: "Copied to clipboard",
        description: `${field} copied.`,
      });
      window.setTimeout(() => {
        setCopiedField((prev) => (prev === field ? null : prev));
      }, 1800);
    } catch {
      toast({
        variant: "destructive",
        title: "Copy failed",
        description: "Clipboard permissions are not available in this browser.",
      });
    }
  }

  const metadataEntries = React.useMemo(() => {
    if (!event?.metadata || typeof event.metadata !== "object") return [];
    return Object.entries(event.metadata).filter(
      ([key]) => key !== "revisions",
    );
  }, [event]);

  const revisionSamples = React.useMemo<RevisionSample[]>(() => {
    if (!event?.metadata || !Array.isArray(event.metadata.revisions)) return [];
    return event.metadata.revisions as RevisionSample[];
  }, [event]);

  return (
    <Sheet
      open={Boolean(auditId)}
      onOpenChange={(open) => {
        if (!open) {
          setShowRawJson(false);
          onClose();
        }
      }}
      side="right"
      title={
        event ? formatAuditActionTitle(event.action) : "Forensic Audit Record"
      }
      description={
        event
          ? `${event.action} · ${formatAuditTimestampUtc(event.created_at)}`
          : "Inspect immutable audit payload, request forensics, and correlated timeline."
      }
      className="sm:max-w-xl"
    >
      <SmoothReveal
        isLoading={isLoading}
        skeleton={
          <div className="space-y-4">
            <div className="space-y-2.5 bg-muted p-4">
              <Skeleton className="h-5 w-44" />
              <Skeleton className="h-4 w-64" />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <Skeleton className="h-16 w-full" />
              <Skeleton className="h-16 w-full" />
            </div>
            <Skeleton className="h-32 w-full" />
            <Skeleton className="h-28 w-full" />
          </div>
        }
      >
        {error ? (
          <ApiErrorBanner error={error} />
        ) : event && detail ? (
          <div className="space-y-6">
            {/* Classification & Timestamp Strip */}
            <div className="space-y-3 bg-muted p-4">
              <div className="flex flex-wrap items-center gap-2">
                <Badge variant={severityBadgeVariant(event.severity)} dot>
                  {severityLabel(event.severity)}
                </Badge>
                <Badge variant="outline">{categoryLabel(event.category)}</Badge>
                <span className="font-mono text-xs text-muted-foreground">
                  {event.action}
                </span>
              </div>

              <div className="grid grid-cols-1 gap-2 text-xs sm:grid-cols-2">
                <div className="bg-secondary p-2.5">
                  <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                    Local Timestamp
                  </p>
                  <p className="mt-0.5 font-medium tabular-nums text-foreground">
                    {formatAuditTimestampLocal(event.created_at)}
                  </p>
                </div>
                <div className="bg-secondary p-2.5">
                  <p className="text-[11px] uppercase tracking-wider text-muted-foreground">
                    UTC Timestamp
                  </p>
                  <p className="mt-0.5 font-mono text-[11px] tabular-nums text-foreground">
                    {formatAuditTimestampUtc(event.created_at)}
                  </p>
                </div>
              </div>
            </div>

            {/* Actor Block */}
            <section className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <h3 className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  <User className="h-3.5 w-3.5" />
                  Actor
                </h3>
                {event.actor_user_id ? (
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    leftIcon={<Filter className="h-3.5 w-3.5" />}
                    onClick={() => {
                      onPivotActor(event.actor_user_id!);
                      onClose();
                    }}
                  >
                    Filter by Actor
                  </Button>
                ) : null}
              </div>

              <div className="space-y-2 bg-muted p-4 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="min-w-0">
                    <p className="text-sm font-semibold text-foreground">
                      {event.actor_username
                        ? `@${event.actor_username}`
                        : event.actor_email ?? "System / Unauthenticated"}
                    </p>
                    {event.actor_full_name || event.actor_email ? (
                      <p className="mt-0.5 truncate text-xs text-muted-foreground">
                        {[event.actor_full_name, event.actor_email]
                          .filter(Boolean)
                          .join(" · ")}
                      </p>
                    ) : null}
                  </div>
                  <Badge variant={actorRoleBadgeVariant(event.actor_role)}>
                    {event.actor_role}
                  </Badge>
                </div>
                {event.actor_user_id ? (
                  <p className="font-mono text-[11px] text-muted-foreground">
                    User ID: {event.actor_user_id}
                  </p>
                ) : null}
              </div>
            </section>

            {/* Target Entity & Request Forensics */}
            <section className="space-y-2">
              <h3 className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                <Globe className="h-3.5 w-3.5" />
                Entity &amp; Request Forensics
              </h3>

              <div className="space-y-2 bg-muted p-4 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2 bg-secondary p-3">
                  <div className="min-w-0">
                    <p className="text-[11px] text-muted-foreground">
                      Target Entity ({formatEntityTypeLabel(event.entity_type)})
                    </p>
                    <p className="mt-0.5 truncate font-mono text-xs text-foreground">
                      {event.entity_id ?? "Platform-wide / No entity UUID"}
                    </p>
                  </div>
                  {event.entity_id ? (
                    <div className="flex items-center gap-1.5">
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        onClick={() =>
                          copyText("Entity ID", event.entity_id ?? "")
                        }
                        leftIcon={
                          copiedField === "Entity ID" ? (
                            <Check className="h-3.5 w-3.5 text-success" />
                          ) : (
                            <Copy className="h-3.5 w-3.5" />
                          )
                        }
                      >
                        Copy
                      </Button>
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        leftIcon={<Layers className="h-3.5 w-3.5" />}
                        onClick={() => {
                          onPivotEntity(event.entity_type, event.entity_id!);
                          onClose();
                        }}
                      >
                        Timeline
                      </Button>
                    </div>
                  ) : null}
                </div>

                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <div className="flex items-center justify-between gap-2 bg-secondary p-3">
                    <div className="min-w-0">
                      <p className="text-[11px] text-muted-foreground">
                        IP Address
                      </p>
                      <p className="mt-0.5 truncate font-mono text-xs text-foreground">
                        {event.ip_address ?? "Not recorded"}
                      </p>
                    </div>
                    {event.ip_address ? (
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        onClick={() => {
                          onPivotIp(event.ip_address!);
                          onClose();
                        }}
                      >
                        Filter
                      </Button>
                    ) : null}
                  </div>

                  <div className="flex items-center justify-between gap-2 bg-secondary p-3">
                    <div className="min-w-0">
                      <p className="text-[11px] text-muted-foreground">
                        Request ID
                      </p>
                      <p className="mt-0.5 truncate font-mono text-xs text-foreground">
                        {event.request_id
                          ? truncateUuid(event.request_id)
                          : "—"}
                      </p>
                    </div>
                    {event.request_id && event.request_id !== "unknown" ? (
                      <div className="flex shrink-0 items-center gap-1">
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          aria-label="Copy request ID"
                          onClick={() =>
                            copyText("Request ID", event.request_id!)
                          }
                        >
                          {copiedField === "Request ID" ? (
                            <Check className="h-3.5 w-3.5 text-success" />
                          ) : (
                            <Copy className="h-3.5 w-3.5" />
                          )}
                        </Button>
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          onClick={() => {
                            onPivotRequestId(event.request_id!);
                            onClose();
                          }}
                        >
                          Trace
                        </Button>
                      </div>
                    ) : null}
                  </div>
                </div>

                <div className="bg-secondary p-3">
                  <p className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                    <Monitor className="h-3.5 w-3.5" />
                    Client · {parseUserAgentSummary(event.user_agent)}
                  </p>
                  <p className="mt-1 break-all font-mono text-[11px] text-muted-foreground">
                    {event.user_agent ?? "No user-agent header captured"}
                  </p>
                </div>
              </div>
            </section>

            {/* Metadata Payload */}
            <section className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <h3 className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  <Hash className="h-3.5 w-3.5" />
                  Structured Metadata
                </h3>
                <div className="flex items-center gap-1.5">
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    leftIcon={<Code2 className="h-3.5 w-3.5" />}
                    onClick={() => setShowRawJson((prev) => !prev)}
                  >
                    {showRawJson ? "Formatted" : "Raw JSON"}
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    leftIcon={
                      copiedField === "Metadata JSON" ? (
                        <Check className="h-3.5 w-3.5 text-success" />
                      ) : (
                        <Copy className="h-3.5 w-3.5" />
                      )
                    }
                    onClick={() =>
                      copyText(
                        "Metadata JSON",
                        JSON.stringify(event.metadata ?? {}, null, 2),
                      )
                    }
                  >
                    Copy JSON
                  </Button>
                </div>
              </div>

              {showRawJson ? (
                <pre className="max-h-72 overflow-auto bg-muted p-4 font-mono text-[11px] leading-relaxed text-foreground">
                  {JSON.stringify(event.metadata ?? {}, null, 2)}
                </pre>
              ) : (
                <div className="space-y-2">
                  {metadataEntries.length === 0 &&
                  revisionSamples.length === 0 ? (
                    <div className="bg-muted p-4 text-xs text-muted-foreground">
                      No additional structured metadata recorded on this event.
                    </div>
                  ) : (
                    <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                      {metadataEntries.map(([key, value]) => (
                        <div key={key} className="bg-muted p-3 text-xs">
                          <p className="text-[11px] text-muted-foreground">
                            {formatMetadataKey(key)}
                          </p>
                          <p className="mt-0.5 break-all font-mono text-xs text-foreground">
                            {formatScalarValue(value)}
                          </p>
                        </div>
                      ))}
                    </div>
                  )}

                  {revisionSamples.length > 0 ? (
                    <div className="space-y-1.5 bg-muted p-3">
                      <p className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                        Itemized Bid Price Revisions ({revisionSamples.length})
                      </p>
                      <div className="space-y-1">
                        {revisionSamples.map((rev, idx) => (
                          <div
                            key={`${rev.listing_id ?? idx}-${idx}`}
                            className="flex flex-wrap items-center justify-between gap-2 bg-secondary px-3 py-2 text-xs"
                          >
                            <div className="min-w-0">
                              <span className="font-mono font-medium text-foreground">
                                {rev.listing_id ?? "Listing"}
                              </span>
                              {rev.original_filename ? (
                                <span className="ml-2 text-[11px] text-muted-foreground">
                                  {rev.original_filename}
                                </span>
                              ) : null}
                            </div>
                            <span className="font-mono text-xs tabular-nums">
                              <span className="text-muted-foreground">
                                ${rev.previous_price ?? "—"}
                              </span>{" "}
                              →{" "}
                              <span className="font-semibold text-foreground">
                                ${rev.new_price ?? "—"}
                              </span>
                            </span>
                          </div>
                        ))}
                      </div>
                    </div>
                  ) : null}
                </div>
              )}
            </section>

            {/* Correlated Same-Request Events */}
            {detail.request_events.length > 1 ? (
              <section className="space-y-2">
                <h3 className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  <ShieldAlert className="h-3.5 w-3.5" />
                  Correlated Events in Same HTTP Request (
                  {detail.request_events.length})
                </h3>
                <div className="space-y-1">
                  {detail.request_events.map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => onSelectAuditId(item.id)}
                      className={`flex w-full items-center justify-between gap-3 px-3.5 py-2.5 text-left transition-colors ${
                        item.id === event.id
                          ? "bg-primary-soft text-foreground"
                          : "bg-muted hover:bg-secondary"
                      }`}
                    >
                      <div className="min-w-0">
                        <p className="text-xs font-medium text-foreground">
                          {formatAuditActionTitle(item.action)}
                        </p>
                        <p className="truncate text-[11px] text-muted-foreground">
                          {summarizeAuditMetadata(item.action, item.metadata)}
                        </p>
                      </div>
                      <Badge variant={severityBadgeVariant(item.severity)}>
                        {severityLabel(item.severity)}
                      </Badge>
                    </button>
                  ))}
                </div>
              </section>
            ) : null}

            {/* Entity Chronological Timeline */}
            {detail.entity_timeline.length > 1 ? (
              <section className="space-y-2">
                <h3 className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  <Activity className="h-3.5 w-3.5" />
                  Recent Entity Timeline ({detail.entity_timeline.length})
                </h3>
                <div className="space-y-1">
                  {detail.entity_timeline.map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => onSelectAuditId(item.id)}
                      className={`flex w-full items-center justify-between gap-3 px-3.5 py-2.5 text-left transition-colors ${
                        item.id === event.id
                          ? "bg-primary-soft text-foreground"
                          : "bg-muted hover:bg-secondary"
                      }`}
                    >
                      <div className="min-w-0">
                        <p className="text-xs font-medium text-foreground">
                          {formatAuditActionTitle(item.action)}
                        </p>
                        <p className="truncate text-[11px] text-muted-foreground">
                          {item.actor_username
                            ? `@${item.actor_username}`
                            : item.actor_email ?? "System"}{" "}
                          · {summarizeAuditMetadata(item.action, item.metadata)}
                        </p>
                      </div>
                      <span className="shrink-0 text-[11px] tabular-nums text-muted-foreground">
                        {formatRelativeTime(item.created_at)}
                      </span>
                    </button>
                  ))}
                </div>
              </section>
            ) : null}

            <div className="bg-muted px-3.5 py-2.5 font-mono text-[11px] text-muted-foreground">
              Audit Record ID: {event.id}
            </div>
          </div>
        ) : null}
      </SmoothReveal>
    </Sheet>
  );
}
