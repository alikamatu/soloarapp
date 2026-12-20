"use client";

import * as React from "react";

import { applySanitizer, type InputSanitizerKind } from "@/lib/sanitize";
import { cn } from "@/lib/utils";
import type { ValidationState } from "@/lib/validation";

export interface TextareaProps
  extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  validationState?: ValidationState;
  sanitizer?: InputSanitizerKind;
  onValueChange?: (sanitizedValue: string) => void;
  showCounter?: boolean;
}

const TEXTAREA_STATES: Record<ValidationState, string> = {
  idle: "bg-input focus:bg-input-focus",
  valid: "bg-success-soft",
  invalid: "bg-destructive-soft",
  warning: "bg-warning-soft",
};

export const Textarea = React.forwardRef<HTMLTextAreaElement, TextareaProps>(
  (
    {
      className,
      validationState = "idle",
      sanitizer = "multiline",
      maxLength,
      showCounter = false,
      value,
      onChange,
      onValueChange,
      rows = 4,
      ...props
    },
    ref,
  ) => {
    const currentLength = typeof value === "string" ? value.length : 0;

    function handleChange(event: React.ChangeEvent<HTMLTextAreaElement>) {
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
      <div className="space-y-1.5">
        <textarea
          ref={ref}
          rows={rows}
          value={value}
          maxLength={maxLength}
          aria-invalid={validationState === "invalid" || undefined}
          onChange={handleChange}
          className={cn(
            "flex w-full rounded-none px-3 py-2.5 text-base text-foreground outline-none transition-colors duration-150 placeholder:text-muted-foreground disabled:cursor-not-allowed disabled:bg-secondary disabled:text-muted-foreground sm:text-sm",
            TEXTAREA_STATES[validationState],
            className,
          )}
          {...props}
        />
        {showCounter && maxLength ? (
          <div className="flex justify-end text-[11px] tabular-nums text-muted-foreground">
            <span
              className={cn(
                currentLength >= maxLength && "font-medium text-warning",
              )}
            >
              {currentLength} / {maxLength}
            </span>
          </div>
        ) : null}
      </div>
    );
  },
);
Textarea.displayName = "Textarea";
