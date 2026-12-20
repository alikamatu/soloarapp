"use client";

import * as React from "react";
import { AlertCircle, AlertTriangle, CheckCircle2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import { APPLE_EASE } from "@/components/motion/motion-primitives";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";
import type { ValidationState } from "@/lib/validation";

export interface FormFieldProps {
  id: string;
  label: string;
  hint?: string;
  error?: string;
  warning?: string;
  successMessage?: string;
  state?: ValidationState;
  required?: boolean;
  optional?: boolean;
  characterCount?: { current: number; max: number };
  className?: string;
  children: React.ReactNode;
}

export function FormField({
  id,
  label,
  hint,
  error,
  warning,
  successMessage,
  state,
  required,
  optional,
  characterCount,
  className,
  children,
}: FormFieldProps) {
  const effectiveState: ValidationState =
    state ??
    (error
      ? "invalid"
      : warning
        ? "warning"
        : successMessage
          ? "valid"
          : "idle");

  return (
    <div className={cn("flex flex-col gap-1.5", className)}>
      <div className="flex items-center justify-between gap-2">
        <Label htmlFor={id} className="flex items-center gap-1">
          <span>{label}</span>
          {required ? (
            <span className="text-destructive" aria-hidden="true">
              *
            </span>
          ) : optional ? (
            <span className="text-[11px] font-normal text-muted-foreground">
              Optional
            </span>
          ) : null}
        </Label>
        {characterCount ? (
          <span
            className={cn(
              "text-[11px] tabular-nums text-muted-foreground",
              characterCount.current >= characterCount.max &&
                "font-medium text-warning",
            )}
          >
            {characterCount.current}/{characterCount.max}
          </span>
        ) : null}
      </div>

      <div className={cn(effectiveState === "invalid" && "animate-shake")}>
        {children}
      </div>

      <AnimatePresence mode="wait" initial={false}>
        {error ? (
          <motion.p
            key="error"
            role="alert"
            initial={{ opacity: 0, y: -3 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -3 }}
            transition={{ duration: 0.16, ease: APPLE_EASE }}
            className="flex items-center gap-1.5 text-xs font-medium text-destructive"
          >
            <AlertCircle className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <span>{error}</span>
          </motion.p>
        ) : warning ? (
          <motion.p
            key="warning"
            role="status"
            initial={{ opacity: 0, y: -3 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -3 }}
            transition={{ duration: 0.16, ease: APPLE_EASE }}
            className="flex items-center gap-1.5 text-xs font-medium text-warning"
          >
            <AlertTriangle
              className="h-3.5 w-3.5 shrink-0"
              aria-hidden="true"
            />
            <span>{warning}</span>
          </motion.p>
        ) : successMessage ? (
          <motion.p
            key="success"
            initial={{ opacity: 0, y: -3 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -3 }}
            transition={{ duration: 0.16, ease: APPLE_EASE }}
            className="flex items-center gap-1.5 text-xs text-success"
          >
            <CheckCircle2
              className="h-3.5 w-3.5 shrink-0"
              aria-hidden="true"
            />
            <span>{successMessage}</span>
          </motion.p>
        ) : hint ? (
          <p key="hint" className="text-xs text-muted-foreground">
            {hint}
          </p>
        ) : null}
      </AnimatePresence>
    </div>
  );
}
