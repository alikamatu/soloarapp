"use client";

import * as React from "react";
import { Check, Minus } from "lucide-react";
import { motion } from "motion/react";

import { APPLE_SNAPPY_SPRING } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export interface CheckboxProps {
  id?: string;
  checked: boolean;
  indeterminate?: boolean;
  onCheckedChange: (checked: boolean) => void;
  label?: React.ReactNode;
  description?: React.ReactNode;
  disabled?: boolean;
  invalid?: boolean;
  className?: string;
}

export function Checkbox({
  id,
  checked,
  indeterminate = false,
  onCheckedChange,
  label,
  description,
  disabled = false,
  invalid = false,
  className,
}: CheckboxProps) {
  const autoId = React.useId();
  const controlId = id ?? autoId;
  const active = checked || indeterminate;

  return (
    <label
      htmlFor={controlId}
      className={cn(
        "group inline-flex min-h-[36px] cursor-pointer select-none items-start gap-3",
        disabled && "cursor-not-allowed text-muted-foreground",
        className,
      )}
    >
      <motion.button
        id={controlId}
        type="button"
        role="checkbox"
        aria-checked={indeterminate ? "mixed" : checked}
        aria-invalid={invalid || undefined}
        disabled={disabled}
        whileTap={disabled ? undefined : { scale: 0.9 }}
        transition={APPLE_SNAPPY_SPRING}
        onClick={() => !disabled && onCheckedChange(!checked)}
        className={cn(
          "mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-none transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-2 focus-visible:ring-offset-background",
          active
            ? "bg-primary text-primary-foreground"
            : invalid
              ? "bg-destructive-soft"
              : "bg-secondary group-hover:bg-accent",
        )}
      >
        {active ? (
          <motion.span
            initial={{ scale: 0.5, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            transition={APPLE_SNAPPY_SPRING}
          >
            {indeterminate ? (
              <Minus className="h-3.5 w-3.5 stroke-[2.75]" />
            ) : (
              <Check className="h-3.5 w-3.5 stroke-[2.75]" />
            )}
          </motion.span>
        ) : null}
      </motion.button>

      {label || description ? (
        <span className="flex flex-col">
          {label ? (
            <span className="text-sm font-medium leading-snug text-foreground">
              {label}
            </span>
          ) : null}
          {description ? (
            <span className="text-xs leading-relaxed text-muted-foreground">
              {description}
            </span>
          ) : null}
        </span>
      ) : null}
    </label>
  );
}
