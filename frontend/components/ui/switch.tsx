"use client";

import * as React from "react";
import { motion } from "motion/react";

import { APPLE_SNAPPY_SPRING } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export interface SwitchProps {
  id?: string;
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  label?: string;
  description?: string;
  disabled?: boolean;
  className?: string;
}

/**
 * Architectural sharp-square spring toggle switch (zero shadow, solid colors).
 */
export function Switch({
  id,
  checked,
  onCheckedChange,
  label,
  description,
  disabled = false,
  className,
}: SwitchProps) {
  const autoId = React.useId();
  const controlId = id ?? autoId;

  return (
    <div
      className={cn(
        "flex items-center justify-between gap-4",
        disabled && "text-muted-foreground",
        className,
      )}
    >
      {label || description ? (
        <label htmlFor={controlId} className="cursor-pointer select-none">
          {label ? (
            <span className="block text-sm font-medium text-foreground">
              {label}
            </span>
          ) : null}
          {description ? (
            <span className="mt-0.5 block text-xs text-muted-foreground">
              {description}
            </span>
          ) : null}
        </label>
      ) : null}

      <button
        id={controlId}
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => !disabled && onCheckedChange(!checked)}
        className={cn(
          "relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-none p-0.5 transition-colors duration-200 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-2 focus-visible:ring-offset-background disabled:cursor-not-allowed",
          checked ? "bg-success" : "bg-switch-off",
        )}
      >
        <motion.span
          layout
          transition={APPLE_SNAPPY_SPRING}
          className={cn(
            "block h-6 w-6 rounded-none bg-background",
            checked ? "ml-auto" : "mr-auto",
          )}
        />
      </button>
    </div>
  );
}
