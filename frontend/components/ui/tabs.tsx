"use client";

import * as React from "react";
import { motion } from "motion/react";

import { APPLE_SNAPPY_SPRING } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export interface TabOption {
  value: string;
  label: string;
  count?: number;
  disabled?: boolean;
}

export interface TabsProps {
  options: TabOption[];
  value: string;
  onValueChange: (value: string) => void;
  variant?: "segmented" | "underline";
  className?: string;
}

/**
 * Borderless sharp-square Segmented Control / underline tab switcher with spring indicator.
 */
export function Tabs({
  options,
  value,
  onValueChange,
  variant = "segmented",
  className,
}: TabsProps) {
  const layoutGroupId = React.useId();

  if (variant === "underline") {
    return (
      <div
        role="tablist"
        className={cn("flex items-center gap-1 overflow-x-auto", className)}
      >
        {options.map((option) => {
          const active = option.value === value;
          return (
            <button
              key={option.value}
              type="button"
              role="tab"
              aria-selected={active}
              disabled={option.disabled}
              onClick={() => !option.disabled && onValueChange(option.value)}
              className={cn(
                "relative whitespace-nowrap rounded-none bg-background px-3.5 py-2.5 text-sm font-medium transition-colors disabled:text-muted-foreground",
                active
                  ? "text-primary"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <span className="flex items-center gap-1.5">
                <span>{option.label}</span>
                {option.count !== undefined ? (
                  <span className="bg-secondary px-1.5 py-0.5 text-[11px] tabular-nums text-muted-foreground">
                    {option.count}
                  </span>
                ) : null}
              </span>
              {active ? (
                <motion.span
                  layoutId={`tab-underline-${layoutGroupId}`}
                  transition={APPLE_SNAPPY_SPRING}
                  className="absolute inset-x-0 bottom-0 h-0.5 rounded-none bg-primary"
                />
              ) : null}
            </button>
          );
        })}
      </div>
    );
  }

  return (
    <div
      role="tablist"
      className={cn(
        "inline-flex max-w-full items-center gap-0.5 overflow-x-auto rounded-none bg-secondary p-1",
        className,
      )}
    >
      {options.map((option) => {
        const active = option.value === value;
        return (
          <button
            key={option.value}
            type="button"
            role="tab"
            aria-selected={active}
            disabled={option.disabled}
            onClick={() => !option.disabled && onValueChange(option.value)}
            className={cn(
              "relative z-10 flex min-h-[36px] items-center justify-center gap-1.5 whitespace-nowrap rounded-none px-3.5 py-1.5 text-sm font-medium transition-colors disabled:text-muted-foreground sm:min-h-[32px] sm:text-xs",
              active
                ? "text-foreground"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            {active ? (
              <motion.span
                layoutId={`tab-pill-${layoutGroupId}`}
                transition={APPLE_SNAPPY_SPRING}
                className="absolute inset-0 -z-10 rounded-none bg-card"
              />
            ) : null}
            <span>{option.label}</span>
            {option.count !== undefined ? (
              <span className="bg-muted px-1.5 py-0.5 text-[10px] tabular-nums text-muted-foreground">
                {option.count}
              </span>
            ) : null}
          </button>
        );
      })}
    </div>
  );
}
