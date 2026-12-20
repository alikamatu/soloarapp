import { api, clearCachedCsrfToken } from "@/lib/api";
import type { ApiResponse, MessageResponse } from "@/types/api";
import type {
  RegisterResponse,
  SessionUser,
  UserRole,
  UserSessionRecord,
  VerifyResetTokenResponse,
} from "@/types/domain";

export interface LoginPayload {
  email: string;
  password: string;
}

export interface RegisterPayload {
  email: string;
  username: string;
  password: string;
  confirm_password: string;
  accept_terms: boolean;
  accept_privacy_policy: boolean;
}

export interface VerifyEmailPayload {
  token: string;
}

export interface ResendVerificationPayload {
  email: string;
}

export interface ForgotPasswordPayload {
  email: string;
}

export interface ResetPasswordPayload {
  token: string;
  new_password: string;
}

export interface VerifyResetTokenPayload {
  token: string;
}

export interface ChangePasswordPayload {
  current_password: string;
  new_password: string;
}

export interface UpdateProfilePayload {
  full_name: string;
  company_name?: string;
}

export const authApi = {
  me: (signal?: AbortSignal) =>
    api.get<ApiResponse<SessionUser>>("/auth/me", {
      signal,
      cache: "no-store",
    }),

  updateProfile: (payload: UpdateProfilePayload) =>
    api.patch<ApiResponse<SessionUser>>("/auth/me", payload),

  listSessions: (signal?: AbortSignal) =>
    api.get<ApiResponse<UserSessionRecord[]>>("/auth/sessions", {
      signal,
      cache: "no-store",
    }),

  revokeSession: (sessionId: string) =>
    api.delete<void>(`/auth/sessions/${sessionId}`),

  login: (payload: LoginPayload) =>
    api.post<ApiResponse<SessionUser>>("/auth/login", payload),

  register: (payload: RegisterPayload) =>
    api.post<ApiResponse<RegisterResponse>>("/auth/register", payload),

  verifyEmail: (payload: VerifyEmailPayload) =>
    api.post<ApiResponse<MessageResponse>>("/auth/verify-email", payload),

  resendVerification: (payload: ResendVerificationPayload) =>
    api.post<ApiResponse<MessageResponse>>("/auth/resend-verification", payload),

  logout: async () => {
    try {
      await api.post<void>("/auth/logout");
    } finally {
      clearCachedCsrfToken();
    }
  },

  changePassword: (payload: ChangePasswordPayload) =>
    api.post<ApiResponse<MessageResponse>>("/auth/change-password", payload),

  forgotPassword: (payload: ForgotPasswordPayload) =>
    api.post<ApiResponse<MessageResponse>>("/auth/forgot-password", payload),

  verifyResetToken: (payload: VerifyResetTokenPayload, signal?: AbortSignal) =>
    api.post<ApiResponse<VerifyResetTokenResponse>>(
      "/auth/reset-password/verify-token",
      payload,
      { signal },
    ),

  resetPassword: (payload: ResetPasswordPayload) =>
    api.post<ApiResponse<MessageResponse>>("/auth/reset-password", payload),
};

export function getDefaultHomeRoute(role: UserRole): string {
  return role === "admin" ? "/admin/dashboard" : "/customer/dashboard";
}

/**
 * Validates that a post-login redirect target is an internal path belonging to the user's role.
 */
export function getSafePostLoginRoute(
  nextParam: string | null | undefined,
  role: UserRole,
): string {
  if (!nextParam) return getDefaultHomeRoute(role);
  const trimmed = nextParam.trim();
  if (!trimmed.startsWith("/") || trimmed.startsWith("//")) {
    return getDefaultHomeRoute(role);
  }
  const requiredPrefix = role === "admin" ? "/admin" : "/customer";
  if (trimmed === requiredPrefix || trimmed.startsWith(`${requiredPrefix}/`)) {
    return trimmed;
  }
  return getDefaultHomeRoute(role);
}
