import { api } from "@/lib/api";
import { triggerAuthenticatedDownload } from "@/lib/imports";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  AuditActorRoleFilter,
  AuditLogDetail,
  AuditLogRecord,
  AuditSeverity,
  AuditSummary,
  ExportFileFormat,
} from "@/types/domain";

export interface ListAuditLogsQuery extends PaginationQuery {
  search?: string;
  category?: string;
  action?: string;
  severity?: AuditSeverity | "";
  entity_type?: string;
  entity_id?: string;
  actor_user_id?: string;
  actor_role?: AuditActorRoleFilter;
  ip_address?: string;
  request_id?: string;
  from?: string;
  to?: string;
}

function buildFilterParams(
  query: ListAuditLogsQuery,
): Record<string, string | number | undefined> {
  return {
    search: query.search?.trim() || undefined,
    category:
      query.category && query.category !== "all" ? query.category : undefined,
    action: query.action?.trim() || undefined,
    severity: query.severity || undefined,
    entity_type: query.entity_type?.trim() || undefined,
    entity_id: query.entity_id?.trim() || undefined,
    actor_user_id: query.actor_user_id?.trim() || undefined,
    actor_role: query.actor_role || undefined,
    ip_address: query.ip_address?.trim() || undefined,
    request_id: query.request_id?.trim() || undefined,
    from: query.from?.trim() || undefined,
    to: query.to?.trim() || undefined,
  };
}

export const auditApi = {
  list: (query: ListAuditLogsQuery = {}, signal?: AbortSignal) =>
    api.get<PaginatedResponse<AuditLogRecord>>("/audit-logs", {
      query: {
        page: query.page ?? 1,
        per_page: query.per_page ?? 25,
        ...buildFilterParams(query),
      },
      signal,
      cache: "no-store",
    }),

  summary: (signal?: AbortSignal) =>
    api.get<ApiResponse<AuditSummary>>("/audit-logs/summary", {
      signal,
      cache: "no-store",
    }),

  getDetail: (id: string, signal?: AbortSignal) =>
    api.get<ApiResponse<AuditLogDetail>>(`/audit-logs/${id}`, {
      signal,
      cache: "no-store",
    }),

  downloadExport: (
    format: ExportFileFormat,
    filters: ListAuditLogsQuery = {},
  ) => {
    const dateStamp = new Date().toISOString().slice(0, 10).replace(/-/g, "");
    const params: Record<string, string> = { format };
    const built = buildFilterParams(filters);
    for (const [key, val] of Object.entries(built)) {
      if (val !== undefined && val !== "") {
        params[key] = String(val);
      }
    }
    return triggerAuthenticatedDownload(
      "/audit-logs/export",
      `audit_logs_${dateStamp}.${format}`,
      params,
    );
  },
};
