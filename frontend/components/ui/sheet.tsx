"use client";

import * as React from "react";
import { X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import { APPLE_SPRING } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export interface SheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  side?: "left" | "right" | "bottom";
  title?: string;
  description?: string;
  children: React.ReactNode;
  className?: string;
}

/**
 * Borderless, sharp-square slide-over drawer over a dark/40 backdrop.
 */
export function Sheet({
  open,
  onOpenChange,
  side = "right",
  title,
  description,
  children,
  className,
}: SheetProps) {
  React.useEffect(() => {
    if (!open) return;
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    function handleKey(event: KeyboardEvent) {
      if (event.key === "Escape") onOpenChange(false);
    }
    document.addEventListener("keydown", handleKey);
    return () => {
      document.body.style.overflow = prevOverflow;
      document.removeEventListener("keydown", handleKey);
    };
  }, [open, onOpenChange]);

  const initialPos =
    side === "left"
      ? { x: "-100%" }
      : side === "right"
        ? { x: "100%" }
        : { y: "100%" };

  const panelClasses =
    side === "left"
      ? "inset-y-0 left-0 h-full w-[86vw] max-w-xs"
      : side === "right"
        ? "inset-y-0 right-0 h-full w-[90vw] max-w-md"
        : "inset-x-0 bottom-0 max-h-[85vh] w-full";

  return (
    <AnimatePresence>
      {open ? (
        <div
          className="fixed inset-0 z-50"
          role="dialog"
          aria-modal="true"
          aria-label={title ?? "Panel"}
        >
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.18 }}
            onClick={() => onOpenChange(false)}
            className="fixed inset-0 bg-black/40"
          />

          <motion.div
            initial={initialPos}
            animate={{ x: 0, y: 0 }}
            exit={initialPos}
            transition={APPLE_SPRING}
            className={cn(
              "fixed z-10 flex flex-col rounded-none bg-card text-card-foreground",
              panelClasses,
              className,
            )}
          >
            {title || description ? (
              <div className="flex items-start justify-between gap-3 bg-muted px-5 py-4">
                <div>
                  {title ? (
                    <h2 className="text-base font-semibold tracking-[-0.015em]">
                      {title}
                    </h2>
                  ) : null}
                  {description ? (
                    <p className="mt-0.5 text-xs text-muted-foreground">
                      {description}
                    </p>
                  ) : null}
                </div>
                <button
                  type="button"
                  aria-label="Close panel"
                  onClick={() => onOpenChange(false)}
                  className="flex h-8 w-8 shrink-0 items-center justify-center rounded-none bg-secondary text-muted-foreground hover:bg-accent hover:text-foreground"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
            ) : null}

            <div className="flex-1 overflow-y-auto p-5 pb-[calc(1.25rem+env(safe-area-inset-bottom))]">
              {children}
            </div>
          </motion.div>
        </div>
      ) : null}
    </AnimatePresence>
  );
}
