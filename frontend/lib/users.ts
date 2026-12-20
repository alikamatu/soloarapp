import { api } from "@/lib/api";
import type {
  ApiResponse,
  PaginatedResponse,
  PaginationQuery,
} from "@/types/api";
import type {
  AdminActionEmailResponse,
  BulkStatusUpdateResponse,
  RevokeSessionsResponse,
  UserActivityRecord,
  UserRecord,
  UserRole,
  UserSessionRecord,
  UserStats,
  UserStatus,
} from "@/types/domain";

export interface ListUsersQuery extends PaginationQuery {
  role?: UserRole | "";
  status?: UserStatus | "";
  search?: string;
  sort_by?: "created_at" | "full_name" | "email" | "last_login_at";
  sort_dir?: "asc" | "desc";
}

export interface CreateUserPayload {
  email: string;
  username: string;
  password: string;
  confirm_password: string;
  role?: UserRole;
  status?: UserStatus;
  must_change_password?: boolean;
  send_verification_email?: boolean;
}

export interface UpdateUserPayload {
  username?: string;
  email?: string;
  full_name?: string;
  company_name?: string;
  role?: UserRole;
  new_password?: string;
  must_change_password?: boolean;
}

export interface UpdateUserStatusPayload {
  status: UserStatus;
  reason?: string;
  notify_user?: boolean;
}

export interface BulkStatusUpdatePayload {
  user_ids: string[];
  status: UserStatus;
  reason?: string;
  notify_user?: boolean;
}

export interface SendPasswordResetPayload {
  revoke_sessions?: boolean;
}

export const usersApi = {
  list: (query: ListUsersQuery = {}, signal?: AbortSignal) =>
    api.get<PaginatedResponse<UserRecord>>("/users", {
      query: {
        page: query.page,
        per_page: query.per_page,
        role: query.role || undefined,
        status: query.status || undefined,
        search: query.search?.trim() || undefined,
        sort_by: query.sort_by,
        sort_dir: query.sort_dir,
      },
      signal,
      cache: "no-store",
    }),

  stats: (signal?: AbortSignal) =>
    api.get<ApiResponse<UserStats>>("/users/stats", {
      signal,
      cache: "no-store",
    }),

  get: (id: string, signal?: AbortSignal) =>
    api.get<ApiResponse<UserRecord>>(`/users/${id}`, {
      signal,
      cache: "no-store",
    }),

  create: (payload: CreateUserPayload) =>
    api.post<ApiResponse<UserRecord>>("/users", payload),

  update: (id: string, payload: UpdateUserPayload) =>
    api.patch<ApiResponse<UserRecord>>(`/users/${id}`, payload),

  updateStatus: (id: string, payload: UpdateUserStatusPayload) =>
    api.patch<ApiResponse<UserRecord>>(`/users/${id}/status`, payload),

  bulkUpdateStatus: (payload: BulkStatusUpdatePayload) =>
    api.post<ApiResponse<BulkStatusUpdateResponse>>(
      "/users/bulk-status",
      payload,
    ),

  listSessions: (id: string, signal?: AbortSignal) =>
    api.get<ApiResponse<UserSessionRecord[]>>(`/users/${id}/sessions`, {
      signal,
      cache: "no-store",
    }),

  revokeSingleSession: (id: string, sessionId: string) =>
    api.delete<void>(`/users/${id}/sessions/${sessionId}`),

  revokeSessions: (id: string) =>
    api.post<ApiResponse<RevokeSessionsResponse>>(
      `/users/${id}/revoke-sessions`,
    ),

  sendPasswordReset: (id: string, payload: SendPasswordResetPayload = {}) =>
    api.post<ApiResponse<AdminActionEmailResponse>>(
      `/users/${id}/send-password-reset`,
      payload,
    ),

  resendVerification: (id: string) =>
    api.post<ApiResponse<AdminActionEmailResponse>>(
      `/users/${id}/resend-verification`,
    ),

  listActivity: (id: string, limit = 25, signal?: AbortSignal) =>
    api.get<ApiResponse<UserActivityRecord[]>>(`/users/${id}/activity`, {
      query: { limit },
      signal,
      cache: "no-store",
    }),
};
