import { api } from "@/lib/api";
import { triggerAuthenticatedDownload } from "@/lib/imports";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  AdminAggregatedBid,
  AdminAuctionBidOverview,
  AdminCustomerSheetPreviewRow,
  AuctionBidSheets,
  AuctionDeductions,
  BidRevision,
  BidSheetGridRow,
  BidSubmissionResult,
  CompetingBid,
  CustomerSubmittedFile,
  ExportFileFormat,
  ImportCustomerPricesResult,
  MyBidItem,
  SaveDraftsResult,
  WinnerRule,
} from "@/types/domain";

export type CustomerBidFilter =
  | "all"
  | "priced"
  | "unpriced"
  | "drafts"
  | "submitted";

export interface BidSheetRowsQuery extends PaginationQuery {
  search?: string;
  category?: string;
  grade?: string;
  bid_filter?: CustomerBidFilter;
}

export interface MyBidsQuery extends PaginationQuery {
  auction_id?: string;
  import_id?: string;
  status?: string;
  search?: string;
}

export type AdminAggregatedFilter = "all" | "with_bids" | "unbid" | "ties_only";

export interface AdminAggregatedBidsQuery extends PaginationQuery {
  import_id?: string;
  search?: string;
  category?: string;
  grade?: string;
  filter?: AdminAggregatedFilter;
}

export const biddingApi = {
  // Customer Verizon Excel-sheet bidding
  listAuctionBidSheets: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<AuctionBidSheets>>(
      `/auctions/${auctionId}/bid-sheets`,
      { signal, cache: "no-store" },
    ),

  listBidSheetRows: (
    auctionId: string,
    importId: string,
    query: BidSheetRowsQuery = {},
    signal?: AbortSignal,
  ) =>
    api.get<PaginatedResponse<BidSheetGridRow>>(
      `/auctions/${auctionId}/bid-sheets/${importId}/rows`,
      {
        query: {
          page: query.page,
          per_page: query.per_page ?? 100,
          search: query.search?.trim() || undefined,
          category: query.category || undefined,
          grade: query.grade || undefined,
          bid_filter:
            query.bid_filter && query.bid_filter !== "all"
              ? query.bid_filter
              : undefined,
        },
        signal,
        cache: "no-store",
      },
    ),

  saveSheetDrafts: (
    auctionId: string,
    importId: string,
    entries: { auction_item_id: string; unit_offer_price: string | null }[],
  ) =>
    api.put<ApiResponse<SaveDraftsResult>>(
      `/auctions/${auctionId}/bid-sheets/${importId}/drafts`,
      { entries },
    ),

  importPricesFromFile: (auctionId: string, importId: string, file: File) => {
    const form = new FormData();
    form.append("file", file);
    return api.post<ApiResponse<ImportCustomerPricesResult>>(
      `/auctions/${auctionId}/bid-sheets/${importId}/import-prices`,
      form,
    );
  },

  submitSheet: (
    importId: string,
    payload: {
      entries?: { auction_item_id: string; unit_offer_price: string }[];
      idempotency_key?: string;
      notes?: string;
      acknowledge_price_warnings?: boolean;
    } = {},
  ) =>
    api.post<ApiResponse<BidSubmissionResult>>(
      `/bids/sheets/${importId}/submit`,
      payload,
    ),

  submitBulk: (payload: {
    auction_id: string;
    import_ids?: string[];
    entries?: { auction_item_id: string; unit_offer_price: string }[];
    idempotency_key?: string;
    notes?: string;
    acknowledge_price_warnings?: boolean;
  }) => api.post<ApiResponse<BidSubmissionResult>>("/bids/bulk", payload),

  withdrawBidItem: (bidItemId: string) =>
    api.delete<ApiResponse<{ message: string }>>(`/bids/items/${bidItemId}`),

  listMyFiles: (auctionId?: string, signal?: AbortSignal) =>
    api.get<ApiResponse<CustomerSubmittedFile[]>>("/bids/my-files", {
      query: { auction_id: auctionId || undefined },
      signal,
      cache: "no-store",
    }),

  downloadMyFile: (
    importId: string,
    fallbackFilename: string,
    format: ExportFileFormat = "xlsx",
    includeUnbidRows = true,
  ) =>
    triggerAuthenticatedDownload(
      `/bids/my-files/${importId}/download`,
      fallbackFilename,
      {
        format,
        include_unbid_rows: includeUnbidRows ? "true" : "false",
      },
    ),

  listMyBids: (query: MyBidsQuery = {}, signal?: AbortSignal) =>
    api.get<PaginatedResponse<MyBidItem>>("/bids/my-bids", {
      query: {
        page: query.page,
        per_page: query.per_page ?? 50,
        auction_id: query.auction_id || undefined,
        import_id: query.import_id || undefined,
        status: query.status || undefined,
        search: query.search?.trim() || undefined,
      },
      signal,
      cache: "no-store",
    }),

  listBidRevisions: (bidItemId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<BidRevision[]>>(`/bids/items/${bidItemId}/revisions`, {
      signal,
      cache: "no-store",
    }),

  // Admin aggregation, tie review & individual customer bid files
  getAdminBidOverview: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<AdminAuctionBidOverview>>(
      `/admin/auctions/${auctionId}/bid-overview`,
      { signal, cache: "no-store" },
    ),

  listAdminAggregatedBids: (
    auctionId: string,
    query: AdminAggregatedBidsQuery = {},
    signal?: AbortSignal,
  ) =>
    api.get<PaginatedResponse<AdminAggregatedBid>>(
      `/admin/auctions/${auctionId}/aggregated-bids`,
      {
        query: {
          page: query.page,
          per_page: query.per_page ?? 100,
          import_id: query.import_id || undefined,
          search: query.search?.trim() || undefined,
          category: query.category || undefined,
          grade: query.grade || undefined,
          filter:
            query.filter && query.filter !== "all" ? query.filter : undefined,
        },
        signal,
        cache: "no-store",
      },
    ),

  previewAdminCustomerSheet: (
    auctionId: string,
    importId: string,
    customerId: string,
    includeUnbidRows = false,
    signal?: AbortSignal,
  ) =>
    api.get<ApiResponse<AdminCustomerSheetPreviewRow[]>>(
      `/admin/auctions/${auctionId}/bid-sheets/${importId}/customers/${customerId}`,
      {
        query: { include_unbid_rows: includeUnbidRows ? "true" : "false" },
        signal,
        cache: "no-store",
      },
    ),

  downloadAdminCustomerSheet: (
    auctionId: string,
    importId: string,
    customerId: string,
    fallbackFilename: string,
    format: ExportFileFormat = "xlsx",
    includeUnbidRows = true,
  ) =>
    triggerAuthenticatedDownload(
      `/admin/auctions/${auctionId}/bid-sheets/${importId}/customers/${customerId}/download`,
      fallbackFilename,
      {
        format,
        include_unbid_rows: includeUnbidRows ? "true" : "false",
      },
    ),

  listCompetingBids: (auctionItemId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<CompetingBid[]>>(
      `/admin/bid-items/${auctionItemId}/competing`,
      { signal, cache: "no-store" },
    ),

  setTieOverride: (
    auctionItemId: string,
    payload: { selected_bid_item_id: string; reason?: string; force?: boolean },
  ) =>
    api.put<ApiResponse<CompetingBid[]>>(
      `/admin/bid-items/${auctionItemId}/tie-override`,
      payload,
    ),

  clearWinnerOverride: (auctionItemId: string) =>
    api.delete<ApiResponse<CompetingBid[]>>(
      `/admin/bid-items/${auctionItemId}/tie-override`,
    ),

  setSubmissionPrice: (auctionItemId: string, unitPrice: string | null) =>
    api.put<ApiResponse<unknown>>(
      `/admin/bid-items/${auctionItemId}/submission-price`,
      { unit_price: unitPrice },
    ),

  getAuctionDeductions: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<AuctionDeductions>>(
      `/admin/auctions/${auctionId}/deductions`,
      { signal, cache: "no-store" },
    ),

  updateAuctionDeductions: (
    auctionId: string,
    payload: {
      global_deduction: string | null;
      file_deductions: { import_id: string; deduction_amount: string | null }[];
      customer_deductions?: {
        customer_id: string;
        deduction_amount: string | null;
      }[];
      winner_rule?: WinnerRule;
      notes?: string;
    },
  ) =>
    api.put<ApiResponse<AuctionDeductions>>(
      `/admin/auctions/${auctionId}/deductions`,
      payload,
    ),

  clearAuctionDeductions: (auctionId: string) =>
    api.delete<ApiResponse<AuctionDeductions>>(
      `/admin/auctions/${auctionId}/deductions`,
    ),
};
