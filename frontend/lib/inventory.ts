import { api } from "@/lib/api";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  InventoryFacets,
  InventoryItemDetail,
  InventoryItemRecord,
  ItemAvailabilityStatus,
} from "@/types/domain";

export interface ListInventoryQuery extends PaginationQuery {
  search?: string;
  grade?: string;
  category?: string;
  condition?: string;
  auction_batch_id?: string;
  availability_status?: ItemAvailabilityStatus | "";
  sort_by?:
    | "source_row_number"
    | "source_item_id"
    | "model"
    | "grade"
    | "quantity"
    | "reference_price"
    | "created_at";
  sort_dir?: "asc" | "desc";
}

export interface UpdateInventoryItemPayload {
  model?: string;
  category?: string;
  grade?: string;
  condition?: string;
  description?: string;
  quantity?: number;
  reference_price?: string;
  clear_reference_price?: boolean;
  availability_status?: ItemAvailabilityStatus;
  attributes?: Record<string, string>;
}

export const inventoryApi = {
  listByAuction: (
    auctionId: string,
    query: ListInventoryQuery = {},
    signal?: AbortSignal,
  ) =>
    api.get<PaginatedResponse<InventoryItemRecord>>(
      `/auctions/${auctionId}/items`,
      {
        query: {
          page: query.page,
          per_page: query.per_page ?? 25,
          search: query.search?.trim() || undefined,
          grade: query.grade || undefined,
          category: query.category || undefined,
          condition: query.condition || undefined,
          auction_batch_id: query.auction_batch_id || undefined,
          availability_status: query.availability_status || undefined,
          sort_by: query.sort_by,
          sort_dir: query.sort_dir,
        },
        signal,
        cache: "no-store",
      },
    ),

  facets: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<InventoryFacets>>(
      `/auctions/${auctionId}/items/facets`,
      {
        signal,
        cache: "no-store",
      },
    ),

  get: (itemId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<InventoryItemDetail>>(`/items/${itemId}`, {
      signal,
      cache: "no-store",
    }),

  update: (itemId: string, payload: UpdateInventoryItemPayload) =>
    api.patch<ApiResponse<InventoryItemDetail>>(`/items/${itemId}`, payload),
};
