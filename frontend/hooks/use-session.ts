"use client";

import {
  useSessionContext,
  type SessionContextValue,
} from "@/components/auth/session-provider";

export type UseSessionResult = SessionContextValue;

/**
 * Accesses the live authenticated session fetched from the Rust backend (`/api/v1/auth/me`).
 * Authorization is always enforced server-side; this hook drives portal navigation and display.
 */
export function useSession(): UseSessionResult {
  return useSessionContext();
}
