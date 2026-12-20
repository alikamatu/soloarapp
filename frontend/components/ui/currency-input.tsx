"use client";

import * as React from "react";

import { Input, type InputProps } from "@/components/ui/input";
import { cn } from "@/lib/utils";

export interface CurrencyInputProps
  extends Omit<InputProps, "type" | "sanitizer" | "inputMode"> {
  currencySymbol?: string;
  currencyCode?: string;
}

/**
 * Monetary input for individual and bulk bidding.
 * Enforces numeric decimal sanitization (up to 2 decimal places) and tabular-nums alignment.
 */
export const CurrencyInput = React.forwardRef<
  HTMLInputElement,
  CurrencyInputProps
>(
  (
    {
      currencySymbol = "$",
      currencyCode = "USD",
      className,
      placeholder = "0.00",
      ...props
    },
    ref,
  ) => (
    <Input
      ref={ref}
      type="text"
      inputMode="decimal"
      sanitizer="currency"
      placeholder={placeholder}
      leftAddon={
        <span className="select-none text-sm font-medium text-muted-foreground">
          {currencySymbol}
        </span>
      }
      rightAddon={
        <span className="select-none bg-secondary px-1.5 py-0.5 font-mono text-[11px] font-medium text-muted-foreground">
          {currencyCode}
        </span>
      }
      className={cn("tabular-nums", className)}
      {...props}
    />
  ),
);
CurrencyInput.displayName = "CurrencyInput";
