import { api } from "@/lib/api";
import { triggerAuthenticatedDownload } from "@/lib/imports";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  AuctionResultRecord,
  AwardInvoice,
  CustomerBidOutcome,
  CustomerHistoryResponse,
  CustomerWinnerSummary,
  ExportFileFormat,
  MatchVerizonWonResult,
  OutcomeStatus,
} from "@/types/domain";

export interface ListResultsQuery extends PaginationQuery {
  auction_id?: string;
  customer_id?: string;
  outcome_status?: OutcomeStatus | "";
  search?: string;
}

export interface CustomerHistoryQuery extends PaginationQuery {
  auction_id?: string;
  outcome?: CustomerBidOutcome | "all" | "";
  search?: string;
}

export const resultsApi = {
  matchVerizonWonBids: (params: {
    auction_id: string;
    file: File;
    export_id?: string;
  }) => {
    const form = new FormData();
    form.append("auction_id", params.auction_id);
    if (params.export_id?.trim()) {
      form.append("export_id", params.export_id.trim());
    }
    form.append("file", params.file);
    return api.post<ApiResponse<MatchVerizonWonResult>>(
      "/results/match-won-bids",
      form,
    );
  },

  list: (query: ListResultsQuery = {}, signal?: AbortSignal) =>
    api.get<PaginatedResponse<AuctionResultRecord>>("/results", {
      query: {
        page: query.page,
        per_page: query.per_page ?? 50,
        auction_id: query.auction_id || undefined,
        customer_id: query.customer_id || undefined,
        outcome_status: query.outcome_status || undefined,
        search: query.search?.trim() || undefined,
      },
      signal,
      cache: "no-store",
    }),

  listAuctionWinners: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<CustomerWinnerSummary[]>>(
      `/results/auctions/${auctionId}/winners`,
      { signal, cache: "no-store" },
    ),

  downloadAuctionWinners: (
    auctionId: string,
    fallbackFilename: string,
    format: ExportFileFormat = "xlsx",
    customerId?: string,
    mode?: "customer" | "internal",
  ) =>
    triggerAuthenticatedDownload(
      `/results/auctions/${auctionId}/winners/download`,
      fallbackFilename,
      {
        format,
        customer_id: customerId || undefined,
        mode: mode || undefined,
      },
    ),

  editOutcome: (
    resultId: string,
    payload: {
      outcome_status: "won" | "lost";
      unit_price?: string;
      quantity?: number;
    },
  ) => api.put<ApiResponse<unknown>>(`/results/${resultId}/outcome`, payload),

  listInvoices: (auctionId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<AwardInvoice[]>>(
      `/results/auctions/${auctionId}/invoices`,
      { signal, cache: "no-store" },
    ),

  downloadInvoice: (invoice: AwardInvoice) =>
    triggerAuthenticatedDownload(
      `/results/invoices/${invoice.import_id}/${invoice.customer_id}/download`,
      invoice.filename,
    ),

  listMyInvoices: (signal?: AbortSignal) =>
    api.get<ApiResponse<AwardInvoice[]>>("/results/my-invoices", {
      signal,
      cache: "no-store",
    }),

  downloadMyInvoice: (invoice: AwardInvoice) =>
    triggerAuthenticatedDownload(
      `/results/my-invoices/${invoice.import_id}/download`,
      invoice.filename,
    ),

  getMyHistory: (query: CustomerHistoryQuery = {}, signal?: AbortSignal) =>
    api.get<ApiResponse<CustomerHistoryResponse>>("/results/my-history", {
      query: {
        page: query.page ?? 1,
        per_page: query.per_page ?? 50,
        auction_id: query.auction_id || undefined,
        outcome:
          query.outcome && query.outcome !== "all" ? query.outcome : undefined,
        search: query.search?.trim() || undefined,
      },
      signal,
      cache: "no-store",
    }),

  downloadMyHistory: (
    format: ExportFileFormat = "xlsx",
    params: { auction_id?: string; outcome?: CustomerBidOutcome | "all" | "" } = {},
  ) => {
    const suffix = params.outcome === "won" ? "won_lots" : "auction_history";
    const dateStamp = new Date().toISOString().slice(0, 10).replace(/-/g, "");
    return triggerAuthenticatedDownload(
      "/results/my-history/download",
      `my_${suffix}_${dateStamp}.${format}`,
      {
        format,
        auction_id: params.auction_id || undefined,
        outcome:
          params.outcome && params.outcome !== "all"
            ? params.outcome
            : undefined,
      },
    );
  },
};
