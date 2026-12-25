import { API_BASE_URL, ApiClientError, api, buildQueryString } from "@/lib/api";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  ColumnMapping,
  ColumnMappingTemplate,
  ConfirmImportOutcome,
  ImportGridRow,
  ImportPreviewItem,
  ImportRecord,
  ImportRowError,
  ImportStatus,
} from "@/types/domain";

export interface ListImportsQuery extends PaginationQuery {
  auction_id?: string;
  auction_batch_id?: string;
  status?: ImportStatus | "";
  search?: string;
}

export type ImportRowFilter = "all" | "valid" | "errors" | "edited" | "deleted";

export interface ListImportRowsQuery extends PaginationQuery {
  filter?: ImportRowFilter;
  search?: string;
}

export interface ListImportErrorsQuery extends PaginationQuery {
  error_code?: string;
  row_number?: number;
}

function resolveDownloadBaseUrl(): string {
  if (typeof window === "undefined") return API_BASE_URL;
  if (
    API_BASE_URL.startsWith("http://127.0.0.1:") ||
    API_BASE_URL.startsWith("http://localhost:")
  ) {
    try {
      const configured = new URL(API_BASE_URL);
      const pageHost = window.location.hostname;
      if (
        (pageHost === "localhost" || pageHost === "127.0.0.1") &&
        configured.hostname !== pageHost
      ) {
        return configured.pathname.replace(/\/+$/, "") || "/api/v1";
      }
    } catch {
      return API_BASE_URL;
    }
  }
  return API_BASE_URL;
}

export async function triggerAuthenticatedDownload(
  path: string,
  fallbackFilename: string,
  query?: Record<string, string | undefined>,
): Promise<void> {
  const url = `${resolveDownloadBaseUrl()}${path}${buildQueryString(query)}`;
  const response = await fetch(url, {
    method: "GET",
    credentials: "include",
    cache: "no-store",
  });

  if (!response.ok) {
    throw new ApiClientError({
      status: response.status,
      code: "HTTP_ERROR",
      message: `Download failed (${response.status})`,
    });
  }

  const disposition = response.headers.get("content-disposition") ?? "";
  const match = /filename="([^"]+)"/i.exec(disposition);
  const filename = match?.[1] || fallbackFilename;

  const blob = await response.blob();
  const objectUrl = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = objectUrl;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(objectUrl);
}

export const importsApi = {
  list: (query: ListImportsQuery = {}, signal?: AbortSignal) =>
    api.get<PaginatedResponse<ImportRecord>>("/imports", {
      query: {
        page: query.page,
        per_page: query.per_page,
        auction_id: query.auction_id || undefined,
        auction_batch_id: query.auction_batch_id || undefined,
        status: query.status || undefined,
        search: query.search?.trim() || undefined,
      },
      signal,
      cache: "no-store",
    }),

  upload: (params: {
    auction_batch_id: string;
    file: File;
    worksheet_name?: string;
  }) => {
    const form = new FormData();
    form.append("auction_batch_id", params.auction_batch_id);
    if (params.worksheet_name?.trim()) {
      form.append("worksheet_name", params.worksheet_name.trim());
    }
    form.append("file", params.file);
    return api.post<ApiResponse<ImportRecord>>("/imports", form);
  },

  get: (id: string, signal?: AbortSignal) =>
    api.get<ApiResponse<ImportRecord>>(`/imports/${id}`, {
      signal,
      cache: "no-store",
    }),

  delete: (id: string) => api.delete<void>(`/imports/${id}`),

  listRows: (
    id: string,
    query: ListImportRowsQuery = {},
    signal?: AbortSignal,
  ) =>
    api.get<PaginatedResponse<ImportGridRow>>(`/imports/${id}/rows`, {
      query: {
        page: query.page,
        per_page: query.per_page ?? 50,
        filter: query.filter,
        search: query.search?.trim() || undefined,
      },
      signal,
      cache: "no-store",
    }),

  addRow: (id: string, cells: Record<string, string>) =>
    api.post<ApiResponse<ImportGridRow>>(`/imports/${id}/rows`, { cells }),

  updateRow: (
    id: string,
    rowId: string,
    payload: {
      cells?: Record<string, string>;
      is_deleted?: boolean;
      reset_to_original?: boolean;
    },
  ) => api.patch<ApiResponse<ImportGridRow>>(`/imports/${id}/rows/${rowId}`, payload),

  addColumn: (
    id: string,
    payload: {
      column_name: string;
      default_value?: string;
      insert_after?: string;
    },
  ) => api.post<ApiResponse<ImportRecord>>(`/imports/${id}/columns`, payload),

  renameColumn: (
    id: string,
    payload: { old_name: string; new_name: string },
  ) => api.patch<ApiResponse<ImportRecord>>(`/imports/${id}/columns`, payload),

  removeColumn: (id: string, column_name: string) =>
    api.post<ApiResponse<ImportRecord>>(`/imports/${id}/columns/remove`, {
      column_name,
    }),

  switchWorksheet: (id: string, worksheet_name: string) =>
    api.patch<ApiResponse<ImportRecord>>(`/imports/${id}/worksheet`, {
      worksheet_name,
    }),

  updateMapping: (id: string, column_mapping: ColumnMapping) =>
    api.put<ApiResponse<ImportRecord>>(`/imports/${id}/mapping`, {
      column_mapping,
    }),

  revalidate: (id: string) =>
    api.post<ApiResponse<ImportRecord>>(`/imports/${id}/validate`),

  resetToOriginal: (id: string) =>
    api.post<ApiResponse<ImportRecord>>(`/imports/${id}/reset`),

  preview: (id: string, limit = 15, signal?: AbortSignal) =>
    api.get<ApiResponse<ImportPreviewItem[]>>(`/imports/${id}/preview`, {
      query: { limit },
      signal,
      cache: "no-store",
    }),

  listErrors: (
    id: string,
    query: ListImportErrorsQuery = {},
    signal?: AbortSignal,
  ) =>
    api.get<PaginatedResponse<ImportRowError>>(`/imports/${id}/errors`, {
      query: {
        page: query.page,
        per_page: query.per_page ?? 50,
        error_code: query.error_code || undefined,
        row_number: query.row_number,
      },
      signal,
      cache: "no-store",
    }),

  confirm: (
    id: string,
    payload: { skip_error_rows?: boolean; publish_immediately?: boolean } = {},
  ) =>
    api.post<ApiResponse<ConfirmImportOutcome>>(
      `/imports/${id}/confirm`,
      payload,
    ),

  listMappingTemplates: (signal?: AbortSignal) =>
    api.get<ApiResponse<ColumnMappingTemplate[]>>("/imports/mappings", {
      signal,
      cache: "no-store",
    }),

  createMappingTemplate: (payload: {
    name: string;
    description?: string;
    worksheet_name?: string;
    mapping: ColumnMapping;
    is_default?: boolean;
  }) => api.post<ApiResponse<ColumnMappingTemplate>>("/imports/mappings", payload),

  deleteMappingTemplate: (mappingId: string) =>
    api.delete<void>(`/imports/mappings/${mappingId}`),

  downloadOriginal: (id: string, fallbackFilename: string) =>
    triggerAuthenticatedDownload(`/imports/${id}/original`, fallbackFilename),

  exportConverted: (
    id: string,
    format: "xlsx" | "csv",
    version: "working" | "original" | "bid_sheet",
    fallbackStem: string,
  ) =>
    triggerAuthenticatedDownload(
      `/imports/${id}/export`,
      version === "bid_sheet"
        ? `${fallbackStem}.${format}`
        : `${fallbackStem}_${version}.${format}`,
      { format, version },
    ),

  downloadErrorsCsv: (id: string, fallbackStem: string) =>
    triggerAuthenticatedDownload(
      `/imports/${id}/errors/export`,
      `${fallbackStem}_errors.csv`,
    ),
};
