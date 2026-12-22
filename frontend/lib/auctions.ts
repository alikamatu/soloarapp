import { api } from "@/lib/api";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  AdminDashboardAnalytics,
  AuctionAccessControl,
  AuctionAccessScope,
  AuctionBatchRecord,
  AuctionDashboardSummary,
  AuctionDetail,
  AuctionLifecycleOutcome,
  AuctionRecord,
  AuctionStatus,
  BatchStatus,
} from "@/types/domain";

export type AnalyticsRange = "7d" | "30d" | "90d" | "all";

export interface ListAuctionsQuery extends PaginationQuery {
  status?: AuctionStatus | "";
  access_scope?: AuctionAccessScope | "";
  search?: string;
  sort_by?: "created_at" | "closes_at" | "published_at" | "title";
  sort_dir?: "asc" | "desc";
}

export interface CreateAuctionPayload {
  title: string;
  reference_code?: string;
  description?: string;
  access_scope?: AuctionAccessScope;
  timezone?: string;
  opens_at?: string;
  closes_at?: string;
  customer_ids?: string[];
  initial_batch_name?: string;
  initial_batch_date?: string;
}

export interface UpdateAuctionPayload {
  title?: string;
  reference_code?: string;
  description?: string;
  access_scope?: AuctionAccessScope;
  timezone?: string;
  opens_at?: string;
  clear_opens_at?: boolean;
  closes_at?: string;
  clear_closes_at?: boolean;
}

export interface PublishAuctionPayload {
  publish_all_batches?: boolean;
  batch_ids?: string[];
}

export interface CreateBatchPayload {
  batch_name: string;
  batch_date?: string;
}

export interface UpdateBatchPayload {
  batch_name?: string;
  batch_date?: string;
  clear_batch_date?: boolean;
  status?: BatchStatus;
}

export interface UpdateAuctionAccessPayload {
  access_scope: AuctionAccessScope;
  customer_ids: string[];
}

export const auctionsApi = {
  list: (query: ListAuctionsQuery = {}, signal?: AbortSignal) =>
    api.get<PaginatedResponse<AuctionRecord>>("/auctions", {
      query: {
        page: query.page,
        per_page: query.per_page,
        status: query.status || undefined,
        access_scope: query.access_scope || undefined,
        search: query.search?.trim() || undefined,
        sort_by: query.sort_by,
        sort_dir: query.sort_dir,
      },
      signal,
      cache: "no-store",
    }),

  summary: (signal?: AbortSignal) =>
    api.get<ApiResponse<AuctionDashboardSummary>>("/auctions/summary", {
      signal,
      cache: "no-store",
    }),

  analytics: (range: AnalyticsRange = "30d", signal?: AbortSignal) =>
    api.get<ApiResponse<AdminDashboardAnalytics>>("/auctions/analytics", {
      query: { range },
      signal,
      cache: "no-store",
    }),

  get: (id: string, signal?: AbortSignal) =>
    api.get<ApiResponse<AuctionDetail>>(`/auctions/${id}`, {
      signal,
      cache: "no-store",
    }),

  create: (payload: CreateAuctionPayload) =>
    api.post<ApiResponse<AuctionDetail>>("/auctions", payload),

  update: (id: string, payload: UpdateAuctionPayload) =>
    api.patch<ApiResponse<AuctionDetail>>(`/auctions/${id}`, payload),

  delete: (id: string) => api.delete<void>(`/auctions/${id}`),

  publish: (id: string, payload: PublishAuctionPayload = { publish_all_batches: true }) =>
    api.post<ApiResponse<AuctionLifecycleOutcome>>(
      `/auctions/${id}/publish`,
      payload,
    ),

  close: (id: string) =>
    api.post<ApiResponse<AuctionLifecycleOutcome>>(`/auctions/${id}/close`),

  archive: (id: string) =>
    api.post<ApiResponse<AuctionLifecycleOutcome>>(`/auctions/${id}/archive`),

  listBatches: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<AuctionBatchRecord[]>>(
      `/auctions/${auctionId}/batches`,
      {
        signal,
        cache: "no-store",
      },
    ),

  createBatch: (auctionId: string, payload: CreateBatchPayload) =>
    api.post<ApiResponse<AuctionBatchRecord>>(
      `/auctions/${auctionId}/batches`,
      payload,
    ),

  updateBatch: (
    auctionId: string,
    batchId: string,
    payload: UpdateBatchPayload,
  ) =>
    api.patch<ApiResponse<AuctionBatchRecord>>(
      `/auctions/${auctionId}/batches/${batchId}`,
      payload,
    ),

  publishBatch: (auctionId: string, batchId: string) =>
    api.post<ApiResponse<AuctionBatchRecord>>(
      `/auctions/${auctionId}/batches/${batchId}/publish`,
    ),

  closeBatch: (auctionId: string, batchId: string) =>
    api.post<ApiResponse<AuctionBatchRecord>>(
      `/auctions/${auctionId}/batches/${batchId}/close`,
    ),

  deleteBatch: (auctionId: string, batchId: string) =>
    api.delete<void>(`/auctions/${auctionId}/batches/${batchId}`),

  getAccess: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<AuctionAccessControl>>(`/auctions/${auctionId}/access`, {
      signal,
      cache: "no-store",
    }),

  updateAccess: (auctionId: string, payload: UpdateAuctionAccessPayload) =>
    api.put<ApiResponse<AuctionAccessControl>>(
      `/auctions/${auctionId}/access`,
      payload,
    ),
};
