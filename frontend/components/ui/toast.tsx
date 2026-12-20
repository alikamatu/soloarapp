"use client";

import * as React from "react";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  Info,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import { APPLE_SPRING } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export type ToastVariant =
  | "default"
  | "success"
  | "warning"
  | "destructive"
  | "info";

export interface ToastInput {
  title: string;
  description?: string;
  variant?: ToastVariant;
  durationMs?: number;
}

interface ToastItem extends ToastInput {
  id: string;
  variant: ToastVariant;
}

interface ToastContextValue {
  toast: (input: ToastInput) => string;
  dismiss: (id: string) => void;
}

const ToastContext = React.createContext<ToastContextValue | null>(null);

const TOAST_STYLES: Record<
  ToastVariant,
  {
    icon: React.ComponentType<{ className?: string }>;
    accent: string;
    surface: string;
  }
> = {
  default: {
    icon: Info,
    accent: "text-foreground",
    surface: "bg-popover text-popover-foreground",
  },
  info: {
    icon: Info,
    accent: "text-info",
    surface: "bg-info-soft text-foreground",
  },
  success: {
    icon: CheckCircle2,
    accent: "text-success",
    surface: "bg-success-soft text-foreground",
  },
  warning: {
    icon: AlertTriangle,
    accent: "text-warning",
    surface: "bg-warning-soft text-foreground",
  },
  destructive: {
    icon: AlertCircle,
    accent: "text-destructive",
    surface: "bg-destructive-soft text-foreground",
  },
};

export function ToastProvider({ children }: { children: React.ReactNode }) {
  const [toasts, setToasts] = React.useState<ToastItem[]>([]);
  const timersRef = React.useRef<Map<string, ReturnType<typeof setTimeout>>>(
    new Map(),
  );

  const dismiss = React.useCallback((id: string) => {
    const timer = timersRef.current.get(id);
    if (timer) {
      clearTimeout(timer);
      timersRef.current.delete(id);
    }
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const toast = React.useCallback(
    ({ durationMs = 4500, variant = "default", ...rest }: ToastInput) => {
      const id =
        typeof crypto !== "undefined" && "randomUUID" in crypto
          ? crypto.randomUUID()
          : `${Date.now()}-${Math.random()}`;
      setToasts((prev) => [{ id, variant, ...rest }, ...prev].slice(0, 4));
      if (durationMs > 0) {
        const timer = setTimeout(() => dismiss(id), durationMs);
        timersRef.current.set(id, timer);
      }
      return id;
    },
    [dismiss],
  );

  React.useEffect(() => {
    const timers = timersRef.current;
    return () => {
      timers.forEach((timer) => clearTimeout(timer));
      timers.clear();
    };
  }, []);

  return (
    <ToastContext.Provider value={{ toast, dismiss }}>
      {children}
      <div
        aria-live="polite"
        aria-label="Notifications"
        className="pointer-events-none fixed inset-x-0 top-0 z-50 flex flex-col items-center gap-2 p-2 sm:left-auto sm:right-4 sm:top-4 sm:w-full sm:max-w-sm sm:items-end sm:p-0"
      >
        <AnimatePresence initial={false}>
          {toasts.map((item) => {
            const { icon: Icon, accent, surface } = TOAST_STYLES[item.variant];
            return (
              <motion.div
                key={item.id}
                layout
                initial={{ opacity: 0, y: -14 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -10 }}
                transition={APPLE_SPRING}
                className={cn(
                  "pointer-events-auto flex w-full items-start gap-3 rounded-none p-3.5",
                  surface,
                )}
              >
                <Icon
                  className={cn("mt-0.5 h-4 w-4 shrink-0", accent)}
                  aria-hidden="true"
                />
                <div className="min-w-0 flex-1">
                  <p className="text-sm font-semibold tracking-[-0.01em] text-foreground">
                    {item.title}
                  </p>
                  {item.description ? (
                    <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                      {item.description}
                    </p>
                  ) : null}
                </div>
                <button
                  type="button"
                  aria-label="Close notification"
                  onClick={() => dismiss(item.id)}
                  className="flex h-7 w-7 shrink-0 items-center justify-center rounded-none bg-secondary text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </motion.div>
            );
          })}
        </AnimatePresence>
      </div>
    </ToastContext.Provider>
  );
}

export function useToast(): ToastContextValue {
  const ctx = React.useContext(ToastContext);
  if (!ctx) {
    throw new Error("useToast must be used within a ToastProvider");
  }
  return ctx;
}
