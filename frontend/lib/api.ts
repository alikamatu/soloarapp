import type { ApiErrorCode, ErrorResponse, FieldError } from "@/types/api";

export const API_BASE_URL = (
  process.env.NEXT_PUBLIC_API_BASE_URL ?? "/api/v1"
).replace(/\/+$/, "");

function resolveApiBaseUrl(): string {
  if (typeof window === "undefined") {
    return API_BASE_URL;
  }

  // Prevent browser cross-site cookie loss when `frontend/.env` points to `127.0.0.1`
  // while the page is opened on `localhost` (or vice versa): route through same-origin `/api/v1`.
  if (
    API_BASE_URL.startsWith("http://127.0.0.1:") ||
    API_BASE_URL.startsWith("http://localhost:")
  ) {
    try {
      const configured = new URL(API_BASE_URL);
      const pageHost = window.location.hostname;
      const isLoopbackPage =
        pageHost === "localhost" || pageHost === "127.0.0.1";
      if (isLoopbackPage && configured.hostname !== pageHost) {
        return configured.pathname.replace(/\/+$/, "") || "/api/v1";
      }
    } catch {
      return API_BASE_URL;
    }
  }

  return API_BASE_URL;
}

const MUTATING_METHODS = new Set(["POST", "PUT", "PATCH", "DELETE"]);

let cachedCsrfToken: string | undefined;

export function clearCachedCsrfToken(): void {
  cachedCsrfToken = undefined;
}

export class ApiClientError extends Error {
  public readonly status: number;
  public readonly code: ApiErrorCode;
  public readonly fields: FieldError[];
  public readonly details?: Record<string, unknown>;
  public readonly requestId?: string;

  constructor(params: {
    status: number;
    code: ApiErrorCode;
    message: string;
    fields?: FieldError[];
    details?: Record<string, unknown>;
    requestId?: string;
  }) {
    super(params.message);
    this.name = "ApiClientError";
    this.status = params.status;
    this.code = params.code;
    this.fields = params.fields ?? [];
    this.details = params.details;
    this.requestId = params.requestId;
  }

  /** Map structured field errors into a `{ [field]: message }` lookup for form inputs. */
  public getFieldErrors(): Record<string, string> {
    const map: Record<string, string> = {};
    for (const item of this.fields) {
      if (!(item.field in map)) {
        map[item.field] = item.message;
      }
    }
    return map;
  }

  public isUnauthorized(): boolean {
    return this.status === 401 || this.code === "UNAUTHORIZED";
  }

  public isForbidden(): boolean {
    return this.status === 403 || this.code === "FORBIDDEN";
  }

  public isNotFound(): boolean {
    return this.status === 404 || this.code === "NOT_FOUND";
  }

  public isValidationError(): boolean {
    return (
      this.status === 422 ||
      this.status === 400 ||
      this.code === "VALIDATION_ERROR"
    );
  }

  public isConflict(): boolean {
    return this.status === 409 || this.code === "CONFLICT";
  }

  public isRateLimited(): boolean {
    return this.status === 429 || this.code === "TOO_MANY_REQUESTS";
  }

  public isServerError(): boolean {
    return this.status >= 500 || this.code === "INTERNAL_ERROR";
  }
}

export function isApiClientError(err: unknown): err is ApiClientError {
  return err instanceof ApiClientError;
}

export function getErrorMessage(
  err: unknown,
  fallback = "An unexpected error occurred. Please try again.",
): string {
  if (err instanceof ApiClientError) {
    return err.message;
  }
  if (err instanceof Error && err.message.trim().length > 0) {
    return err.message;
  }
  return fallback;
}

export interface ApiRequestOptions extends Omit<RequestInit, "body"> {
  body?: unknown;
  query?: Record<string, string | number | boolean | undefined | null>;
  csrfToken?: string;
}

export function buildQueryString(
  query?: Record<string, string | number | boolean | undefined | null>,
): string {
  if (!query) return "";
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== null && value !== "") {
      params.set(key, String(value));
    }
  }
  const encoded = params.toString();
  return encoded ? `?${encoded}` : "";
}

function readBrowserCookie(name: string): string | undefined {
  if (typeof document === "undefined") return undefined;
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = document.cookie.match(new RegExp(`(?:^|;\\s*)${escaped}=([^;]*)`));
  return match ? decodeURIComponent(match[1]) : undefined;
}

export async function apiRequest<T>(
  path: string,
  options: ApiRequestOptions = {},
): Promise<T> {
  const { body, query, csrfToken, headers: customHeaders, ...init } = options;
  const method = (init.method ?? "GET").toUpperCase();
  const normalizedPath = path.startsWith("/") ? path : `/${path}`;
  const url = `${resolveApiBaseUrl()}${normalizedPath}${buildQueryString(query)}`;

  const headers = new Headers(customHeaders);
  headers.set("Accept", "application/json");

  let serializedBody: BodyInit | undefined;
  if (body instanceof FormData) {
    serializedBody = body;
  } else if (body !== undefined) {
    if (!headers.has("Content-Type")) {
      headers.set("Content-Type", "application/json");
    }
    serializedBody = JSON.stringify(body);
  }

  if (MUTATING_METHODS.has(method)) {
    const token = csrfToken ?? readBrowserCookie("csrf_token") ?? cachedCsrfToken;
    if (token && !headers.has("X-CSRF-Token")) {
      headers.set("X-CSRF-Token", token);
    }
  }

  let response: Response;
  try {
    response = await fetch(url, {
      ...init,
      method,
      headers,
      body: serializedBody,
      credentials: "include",
    });
  } catch (err) {
    if (err instanceof DOMException && err.name === "AbortError") {
      throw err;
    }
    throw new ApiClientError({
      status: 0,
      code: "NETWORK_ERROR",
      message: "Unable to connect to the server. Check your connection and try again.",
    });
  }

  const headerRequestId = response.headers.get("x-request-id") ?? undefined;
  const responseCsrf = response.headers.get("x-csrf-token");
  if (responseCsrf) {
    cachedCsrfToken = responseCsrf;
  }
  const contentType = response.headers.get("content-type") ?? "";
  const isJson = contentType.includes("application/json");

  if (!response.ok) {
    if (isJson) {
      const payload = (await response.json().catch(() => null)) as
        | ErrorResponse
        | null;
      if (payload?.error) {
        throw new ApiClientError({
          status: response.status,
          code: payload.error.code,
          message: payload.error.message,
          fields: payload.error.fields,
          details: payload.error.details,
          requestId: payload.error.request_id ?? headerRequestId,
        });
      }
    }

    throw new ApiClientError({
      status: response.status,
      code: "HTTP_ERROR",
      message: response.statusText || `Request failed with status ${response.status}`,
      requestId: headerRequestId,
    });
  }

  if (response.status === 204 || !isJson) {
    return undefined as T;
  }

  return (await response.json()) as T;
}

export const api = {
  get: <T>(path: string, options?: Omit<ApiRequestOptions, "method" | "body">) =>
    apiRequest<T>(path, { ...options, method: "GET" }),
  post: <T>(
    path: string,
    body?: unknown,
    options?: Omit<ApiRequestOptions, "method" | "body">,
  ) => apiRequest<T>(path, { ...options, method: "POST", body }),
  patch: <T>(
    path: string,
    body?: unknown,
    options?: Omit<ApiRequestOptions, "method" | "body">,
  ) => apiRequest<T>(path, { ...options, method: "PATCH", body }),
  put: <T>(
    path: string,
    body?: unknown,
    options?: Omit<ApiRequestOptions, "method" | "body">,
  ) => apiRequest<T>(path, { ...options, method: "PUT", body }),
  delete: <T>(path: string, options?: Omit<ApiRequestOptions, "method" | "body">) =>
    apiRequest<T>(path, { ...options, method: "DELETE" }),
};
