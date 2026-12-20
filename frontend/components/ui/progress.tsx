"use client";

import * as React from "react";
import { motion } from "motion/react";

import { APPLE_SPRING } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export interface ProgressProps {
  value: number;
  max?: number;
  variant?: "default" | "success" | "warning" | "destructive";
  label?: string;
  showPercent?: boolean;
  className?: string;
}

const PROGRESS_TONES = {
  default: "bg-primary",
  success: "bg-success",
  warning: "bg-warning",
  destructive: "bg-destructive",
} as const;

export function Progress({
  value,
  max = 100,
  variant = "default",
  label,
  showPercent = false,
  className,
}: ProgressProps) {
  const pct = Math.min(100, Math.max(0, max > 0 ? (value / max) * 100 : 0));

  return (
    <div className={cn("space-y-1.5", className)}>
      {label || showPercent ? (
        <div className="flex items-center justify-between text-xs">
          <span className="text-muted-foreground">{label}</span>
          {showPercent ? (
            <span className="font-medium tabular-nums text-foreground">
              {Math.round(pct)}%
            </span>
          ) : null}
        </div>
      ) : null}
      <div
        role="progressbar"
        aria-valuenow={Math.round(pct)}
        aria-valuemin={0}
        aria-valuemax={100}
        className="h-1.5 w-full overflow-hidden rounded-none bg-secondary"
      >
        <motion.div
          initial={false}
          animate={{ width: `${pct}%` }}
          transition={APPLE_SPRING}
          className={cn("h-full rounded-none", PROGRESS_TONES[variant])}
        />
      </div>
    </div>
  );
}
