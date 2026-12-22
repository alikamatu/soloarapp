import { api } from "@/lib/api";
import { triggerAuthenticatedDownload } from "@/lib/imports";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  AvailableExportColumns,
  ExportFileFormat,
  ExportRecord,
  ExportSettings,
  ExportType,
  HighestBidSnapshot,
} from "@/types/domain";

export interface ListExportsQuery extends PaginationQuery {
  auction_id?: string;
  export_type?: ExportType | "";
  format?: ExportFileFormat | "";
}

export interface ListSnapshotsQuery extends PaginationQuery {
  search?: string;
  winners_only?: boolean;
}

export interface CreateExportPayload {
  auction_id: string;
  import_id?: string | null;
  customer_id?: string | null;
  export_type: ExportType;
  format?: ExportFileFormat;
  filename?: string;
  excluded_columns?: string[];
  include_unbid_rows?: boolean;
  multi_sheet?: boolean;
  apply_deductions?: boolean;
  save_as_default?: boolean;
}

export const exportsApi = {
  getSettings: (signal?: AbortSignal) =>
    api.get<ApiResponse<ExportSettings>>("/exports/settings", {
      signal,
      cache: "no-store",
    }),

  updateSettings: (payload: Omit<ExportSettings, "updated_at">) =>
    api.put<ApiResponse<ExportSettings>>("/exports/settings", payload),

  listAvailableColumns: (
    params: {
      auction_id: string;
      import_id?: string;
      export_type?: ExportType;
    },
    signal?: AbortSignal,
  ) =>
    api.get<ApiResponse<AvailableExportColumns>>("/exports/columns", {
      query: {
        auction_id: params.auction_id,
        import_id: params.import_id || undefined,
        export_type: params.export_type || undefined,
      },
      signal,
      cache: "no-store",
    }),

  create: (payload: CreateExportPayload) =>
    api.post<ApiResponse<ExportRecord>>("/exports", payload),

  list: (query: ListExportsQuery = {}, signal?: AbortSignal) =>
    api.get<PaginatedResponse<ExportRecord>>("/exports", {
      query: {
        page: query.page,
        per_page: query.per_page ?? 25,
        auction_id: query.auction_id || undefined,
        export_type: query.export_type || undefined,
        format: query.format || undefined,
      },
      signal,
      cache: "no-store",
    }),

  get: (id: string, signal?: AbortSignal) =>
    api.get<ApiResponse<ExportRecord>>(`/exports/${id}`, {
      signal,
      cache: "no-store",
    }),

  download: (id: string, fallbackFilename: string) =>
    triggerAuthenticatedDownload(`/exports/${id}/download`, fallbackFilename),

  listSnapshots: (
    exportId: string,
    query: ListSnapshotsQuery = {},
    signal?: AbortSignal,
  ) =>
    api.get<PaginatedResponse<HighestBidSnapshot>>(
      `/exports/${exportId}/snapshots`,
      {
        query: {
          page: query.page,
          per_page: query.per_page ?? 100,
          search: query.search?.trim() || undefined,
          winners_only: query.winners_only ? "true" : undefined,
        },
        signal,
        cache: "no-store",
      },
    ),

  downloadSnapshots: (
    exportId: string,
    fallbackStem: string,
    format: ExportFileFormat = "xlsx",
    winnersOnly = false,
  ) =>
    triggerAuthenticatedDownload(
      `/exports/${exportId}/snapshots/download`,
      `${fallbackStem}_winner_snapshot.${format}`,
      {
        format,
        winners_only: winnersOnly ? "true" : "false",
      },
    ),
};
