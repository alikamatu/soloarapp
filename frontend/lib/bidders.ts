import { api } from "@/lib/api";
import type { ApiResponse } from "@/types/api";
import type {
  Bidder,
  OfflineBidPreview,
  OfflineBidUploadResult,
  SaleDetails,
} from "@/types/domain";

export const biddersApi = {
  list: (signal?: AbortSignal) =>
    api.get<ApiResponse<Bidder[]>>("/admin/bidders", {
      signal,
      cache: "no-store",
    }),

  create: (payload: { short_name: string; bill_to_name?: string }) =>
    api.post<ApiResponse<Bidder>>("/admin/bidders", payload),

  update: (
    customerId: string,
    payload: {
      short_name?: string;
      bill_to_name?: string;
      login_email?: string;
    },
  ) => api.put<ApiResponse<Bidder>>(`/admin/bidders/${customerId}`, payload),

  /** Reads a returned sheet and reports what it contains without saving anything. */
  previewSheet: (auctionId: string, file: File, importId?: string) => {
    const form = new FormData();
    if (importId) {
      form.append("import_id", importId);
    }
    form.append("file", file);
    return api.post<ApiResponse<OfflineBidPreview>>(
      `/admin/auctions/${auctionId}/offline-bids/preview`,
      form,
    );
  },

  /** Saves a returned sheet, replacing the bidder's earlier bids on that sale. */
  uploadSheet: (
    auctionId: string,
    params: {
      file: File;
      importId: string;
      bidder:
        | { customerId: string }
        | { shortName: string; billToName?: string };
    },
  ) => {
    const form = new FormData();
    form.append("import_id", params.importId);
    if ("customerId" in params.bidder) {
      form.append("customer_id", params.bidder.customerId);
    } else {
      form.append("new_bidder_name", params.bidder.shortName);
      if (params.bidder.billToName) {
        form.append("bill_to_name", params.bidder.billToName);
      }
    }
    form.append("file", params.file);
    return api.post<ApiResponse<OfflineBidUploadResult>>(
      `/admin/auctions/${auctionId}/offline-bids`,
      form,
    );
  },

  editBids: (
    auctionId: string,
    importId: string,
    customerId: string,
    entries: { auction_item_id: string; unit_offer_price: string | null }[],
  ) =>
    api.put<ApiResponse<{ saved: number; removed: number }>>(
      `/admin/auctions/${auctionId}/bid-sheets/${importId}/customers/${customerId}/bids`,
      { entries },
    ),

  removeBids: (auctionId: string, importId: string, customerId: string) =>
    api.delete<ApiResponse<{ saved: number; removed: number }>>(
      `/admin/auctions/${auctionId}/bid-sheets/${importId}/customers/${customerId}/bids`,
    ),

  listSales: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<SaleDetails[]>>(`/admin/auctions/${auctionId}/sales`, {
      signal,
      cache: "no-store",
    }),

  updateSale: (
    auctionId: string,
    importId: string,
    payload: {
      sale_code: string | null;
      lot_number: string | null;
      award_date: string | null;
    },
  ) =>
    api.put<ApiResponse<SaleDetails[]>>(
      `/admin/auctions/${auctionId}/sales/${importId}`,
      payload,
    ),
};
