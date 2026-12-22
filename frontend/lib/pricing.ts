import { api } from "@/lib/api";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  PriceObservationRecord,
  PriceProfileRecord,
  PriceRangeSummary,
  PricingThresholdConfig,
  RecalculateProfilesResult,
  ValidatePricesResponse,
} from "@/types/domain";

export interface ValidatePriceEntry {
  auction_item_id: string;
  unit_offer_price: string;
}

export interface UpdatePricingThresholdPayload {
  is_enabled: boolean;
  min_sample_size: number;
  low_iqr_multiplier: string;
  high_iqr_multiplier: string;
  fallback_pct_low: string;
  fallback_pct_high: string;
  severe_low_ratio: string;
  severe_high_ratio: string;
}

export interface ListPriceProfilesQuery extends PaginationQuery {
  search?: string;
  match_tier?: string;
  observation_type?: string;
}

export const pricingApi = {
  validatePrices: (entries: ValidatePriceEntry[], signal?: AbortSignal) =>
    api.post<ApiResponse<ValidatePricesResponse>>(
      "/pricing/validate",
      { entries },
      { signal },
    ),

  getItemReference: (auctionItemId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<PriceRangeSummary | null>>(
      `/pricing/items/${auctionItemId}`,
      { signal, cache: "no-store" },
    ),

  getThresholds: (signal?: AbortSignal) =>
    api.get<ApiResponse<PricingThresholdConfig>>("/pricing/thresholds", {
      signal,
      cache: "no-store",
    }),

  updateThresholds: (payload: UpdatePricingThresholdPayload) =>
    api.put<ApiResponse<PricingThresholdConfig>>(
      "/pricing/thresholds",
      payload,
    ),

  listProfiles: (query: ListPriceProfilesQuery = {}, signal?: AbortSignal) =>
    api.get<PaginatedResponse<PriceProfileRecord>>("/pricing/profiles", {
      query: {
        page: query.page ?? 1,
        per_page: query.per_page ?? 25,
        search: query.search?.trim() || undefined,
        match_tier:
          query.match_tier && query.match_tier !== "all"
            ? query.match_tier
            : undefined,
        observation_type:
          query.observation_type && query.observation_type !== "all"
            ? query.observation_type
            : undefined,
      },
      signal,
      cache: "no-store",
    }),

  recalculateProfiles: () =>
    api.post<ApiResponse<RecalculateProfilesResult>>(
      "/pricing/recalculate",
      {},
    ),

  listProfileObservations: (profileId: string, signal?: AbortSignal) =>
    api.get<ApiResponse<PriceObservationRecord[]>>(
      `/pricing/profiles/${profileId}/observations`,
      { signal, cache: "no-store" },
    ),

  setObservationExcluded: (
    observationId: string,
    payload: { is_excluded: boolean; reason?: string },
  ) =>
    api.patch<ApiResponse<PriceObservationRecord>>(
      `/pricing/observations/${observationId}/exclude`,
      payload,
    ),
};
