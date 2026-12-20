"use client";

import * as React from "react";
import { motion } from "motion/react";

import { APPLE_SNAPPY_SPRING } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export interface RadioOption {
  value: string;
  label: string;
  description?: string;
  disabled?: boolean;
}

export interface RadioGroupProps {
  name: string;
  options: RadioOption[];
  value: string;
  onValueChange: (value: string) => void;
  variant?: "default" | "cards";
  className?: string;
}

export function RadioGroup({
  name,
  options,
  value,
  onValueChange,
  variant = "default",
  className,
}: RadioGroupProps) {
  return (
    <div
      role="radiogroup"
      aria-label={name}
      className={cn(
        variant === "cards"
          ? "grid gap-2 sm:grid-cols-2"
          : "flex flex-col gap-2",
        className,
      )}
    >
      {options.map((option) => {
        const selected = option.value === value;
        return (
          <motion.button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={selected}
            disabled={option.disabled}
            whileTap={option.disabled ? undefined : { scale: 0.99 }}
            transition={APPLE_SNAPPY_SPRING}
            onClick={() => !option.disabled && onValueChange(option.value)}
            className={cn(
              "flex items-start gap-3 rounded-none text-left transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-2 focus-visible:ring-offset-background disabled:cursor-not-allowed disabled:bg-secondary disabled:text-muted-foreground",
              variant === "cards"
                ? cn(
                    "p-3.5",
                    selected
                      ? "bg-primary-soft"
                      : "bg-muted hover:bg-secondary",
                  )
                : "min-h-[36px] bg-background px-1 py-1",
            )}
          >
            <span
              className={cn(
                "mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-none transition-colors",
                selected ? "bg-primary" : "bg-secondary",
              )}
            >
              {selected ? (
                <motion.span
                  initial={{ scale: 0 }}
                  animate={{ scale: 1 }}
                  transition={APPLE_SNAPPY_SPRING}
                  className="h-2 w-2 rounded-none bg-primary-foreground"
                />
              ) : null}
            </span>

            <span className="min-w-0 flex-1">
              <span className="block text-sm font-medium text-foreground">
                {option.label}
              </span>
              {option.description ? (
                <span className="mt-0.5 block text-xs leading-relaxed text-muted-foreground">
                  {option.description}
                </span>
              ) : null}
            </span>
          </motion.button>
        );
      })}
    </div>
  );
}
