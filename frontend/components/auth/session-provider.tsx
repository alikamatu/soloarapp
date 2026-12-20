"use client";

import * as React from "react";

import { ApiClientError } from "@/lib/api";
import { authApi } from "@/lib/auth";
import type { SessionUser } from "@/types/domain";

export interface SessionContextValue {
  user: SessionUser | null;
  isLoading: boolean;
  error: string | null;
  refresh: () => Promise<SessionUser | null>;
  setUser: React.Dispatch<React.SetStateAction<SessionUser | null>>;
  logout: () => Promise<void>;
}

const SessionContext = React.createContext<SessionContextValue | null>(null);

export function SessionProvider({ children }: { children: React.ReactNode }) {
  const [user, setUser] = React.useState<SessionUser | null>(null);
  const [isLoading, setIsLoading] = React.useState(true);
  const [error, setError] = React.useState<string | null>(null);

  React.useEffect(() => {
    const controller = new AbortController();

    authApi
      .me(controller.signal)
      .then((response) => {
        setUser(response.data);
        setError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") {
          return;
        }
        if (err instanceof ApiClientError && err.status === 401) {
          setUser(null);
          setError(null);
        } else {
          setUser(null);
          setError(
            err instanceof Error
              ? err.message
              : "Unable to verify current session",
          );
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsLoading(false);
        }
      });

    return () => controller.abort();
  }, []);

  const refresh = React.useCallback(async (): Promise<SessionUser | null> => {
    setIsLoading(true);
    setError(null);
    try {
      const response = await authApi.me();
      setUser(response.data);
      return response.data;
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 401) {
        setUser(null);
        return null;
      }
      setError(
        err instanceof Error ? err.message : "Unable to load current session",
      );
      return null;
    } finally {
      setIsLoading(false);
    }
  }, []);

  const logout = React.useCallback(async () => {
    try {
      await authApi.logout();
    } catch (err) {
      if (!(err instanceof ApiClientError && err.status === 401)) {
        throw err;
      }
    } finally {
      setUser(null);
      setError(null);
    }
  }, []);

  const value = React.useMemo<SessionContextValue>(
    () => ({
      user,
      isLoading,
      error,
      refresh,
      setUser,
      logout,
    }),
    [user, isLoading, error, refresh, logout],
  );

  return (
    <SessionContext.Provider value={value}>{children}</SessionContext.Provider>
  );
}

export function useSessionContext(): SessionContextValue {
  const ctx = React.useContext(SessionContext);
  if (!ctx) {
    throw new Error("useSessionContext must be used inside <SessionProvider>");
  }
  return ctx;
}
