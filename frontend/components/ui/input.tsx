"use client";

import * as React from "react";
import { AlertCircle, AlertTriangle, CheckCircle2, X } from "lucide-react";

import { applySanitizer, type InputSanitizerKind } from "@/lib/sanitize";
import { cn } from "@/lib/utils";
import type { ValidationState } from "@/lib/validation";

export interface InputProps
  extends Omit<React.InputHTMLAttributes<HTMLInputElement>, "size"> {
  validationState?: ValidationState;
  sanitizer?: InputSanitizerKind;
  onValueChange?: (sanitizedValue: string) => void;
  leftAddon?: React.ReactNode;
  rightAddon?: React.ReactNode;
  clearable?: boolean;
  onClear?: () => void;
  showStateIcon?: boolean;
}

const STATE_STYLES: Record<ValidationState, string> = {
  idle: "bg-input focus-within:bg-input-focus",
  valid: "bg-success-soft",
  invalid: "bg-destructive-soft",
  warning: "bg-warning-soft",
};

export const Input = React.forwardRef<HTMLInputElement, InputProps>(
  (
    {
      className,
      type = "text",
      validationState = "idle",
      sanitizer = "none",
      maxLength,
      onChange,
      onValueChange,
      leftAddon,
      rightAddon,
      clearable = false,
      onClear,
      showStateIcon = true,
      disabled,
      value,
      ...props
    },
    ref,
  ) => {
    const hasValue =
      typeof value === "string"
        ? value.length > 0
        : typeof value === "number"
          ? true
          : false;

    function handleChange(event: React.ChangeEvent<HTMLInputElement>) {
      const raw = event.target.value;
      const sanitized =
        sanitizer !== "none"
          ? applySanitizer(raw, sanitizer, maxLength)
          : raw;

      if (sanitized !== raw) {
        event.target.value = sanitized;
      }
      onChange?.(event);
      onValueChange?.(sanitized);
    }

    return (
      <div
        className={cn(
          "group flex min-h-[44px] w-full items-center gap-2.5 rounded-none px-3 transition-colors duration-150 sm:min-h-[40px]",
          STATE_STYLES[validationState],
          disabled && "cursor-not-allowed bg-secondary text-muted-foreground",
          className,
        )}
      >
        {leftAddon ? (
          <span className="flex shrink-0 items-center text-muted-foreground">
            {leftAddon}
          </span>
        ) : null}

        <input
          ref={ref}
          type={type}
          value={value}
          maxLength={maxLength}
          disabled={disabled}
          aria-invalid={validationState === "invalid" || undefined}
          onChange={handleChange}
          className="h-full w-full min-w-0 bg-inherit py-2 text-base text-foreground outline-none placeholder:text-muted-foreground disabled:cursor-not-allowed sm:text-sm"
          {...props}
        />

        {clearable && hasValue && !disabled ? (
          <button
            type="button"
            tabIndex={-1}
            aria-label="Clear input"
            onClick={() => {
              onValueChange?.("");
              onClear?.();
            }}
            className="flex h-6 w-6 shrink-0 items-center justify-center rounded-none bg-secondary text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        ) : null}

        {showStateIcon && validationState === "valid" ? (
          <CheckCircle2
            className="h-4 w-4 shrink-0 text-success"
            aria-hidden="true"
          />
        ) : null}
        {showStateIcon && validationState === "invalid" ? (
          <AlertCircle
            className="h-4 w-4 shrink-0 text-destructive"
            aria-hidden="true"
          />
        ) : null}
        {showStateIcon && validationState === "warning" ? (
          <AlertTriangle
            className="h-4 w-4 shrink-0 text-warning"
            aria-hidden="true"
          />
        ) : null}

        {rightAddon ? (
          <span className="flex shrink-0 items-center text-muted-foreground">
            {rightAddon}
          </span>
        ) : null}
      </div>
    );
  },
);
Input.displayName = "Input";
