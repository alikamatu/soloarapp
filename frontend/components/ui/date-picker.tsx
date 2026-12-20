"use client";

import * as React from "react";
import {
  AlertCircle,
  Calendar as CalendarIcon,
  CheckCircle2,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import {
  APPLE_EASE,
  APPLE_SNAPPY_SPRING,
} from "@/components/motion/motion-primitives";
import { Calendar, type DateRange } from "@/components/ui/calendar";
import { cn } from "@/lib/utils";
import type { ValidationState } from "@/lib/validation";

function formatDisplayDate(date: Date): string {
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
  }).format(date);
}

const TRIGGER_STATES: Record<ValidationState, string> = {
  idle: "bg-input focus-visible:bg-input-focus",
  valid: "bg-success-soft",
  invalid: "bg-destructive-soft",
  warning: "bg-warning-soft",
};

export interface DatePickerProps {
  id?: string;
  value?: Date;
  onValueChange: (date: Date | undefined) => void;
  placeholder?: string;
  minDate?: Date;
  maxDate?: Date;
  disabled?: boolean;
  clearable?: boolean;
  validationState?: ValidationState;
  className?: string;
}

export function DatePicker({
  id,
  value,
  onValueChange,
  placeholder = "Select date…",
  minDate,
  maxDate,
  disabled = false,
  clearable = true,
  validationState = "idle",
  className,
}: DatePickerProps) {
  const [open, setOpen] = React.useState(false);
  const containerRef = React.useRef<HTMLDivElement>(null);

  React.useEffect(() => {
    if (!open) return;
    function handleOutside(event: MouseEvent) {
      if (
        containerRef.current &&
        !containerRef.current.contains(event.target as Node)
      ) {
        setOpen(false);
      }
    }
    function handleKey(event: KeyboardEvent) {
      if (event.key === "Escape") setOpen(false);
    }
    document.addEventListener("mousedown", handleOutside);
    document.addEventListener("keydown", handleKey);
    return () => {
      document.removeEventListener("mousedown", handleOutside);
      document.removeEventListener("keydown", handleKey);
    };
  }, [open]);

  function selectPreset(daysFromToday: number) {
    const now = new Date();
    const next = new Date(
      now.getFullYear(),
      now.getMonth(),
      now.getDate() + daysFromToday,
    );
    onValueChange(next);
    setOpen(false);
  }

  return (
    <div ref={containerRef} className={cn("relative w-full", className)}>
      <motion.button
        id={id}
        type="button"
        disabled={disabled}
        aria-expanded={open}
        aria-invalid={validationState === "invalid" || undefined}
        whileTap={disabled ? undefined : { scale: 0.992 }}
        transition={APPLE_SNAPPY_SPRING}
        onClick={() => !disabled && setOpen((prev) => !prev)}
        className={cn(
          "flex min-h-[44px] w-full items-center justify-between gap-2 rounded-none px-3 text-left text-base outline-none transition-colors duration-150 disabled:cursor-not-allowed disabled:bg-secondary disabled:text-muted-foreground sm:min-h-[40px] sm:text-sm",
          TRIGGER_STATES[validationState],
        )}
      >
        <span className="flex min-w-0 items-center gap-2.5">
          <CalendarIcon className="h-4 w-4 shrink-0 text-muted-foreground" />
          <span
            className={cn(
              "truncate tabular-nums",
              value ? "text-foreground" : "text-muted-foreground",
            )}
          >
            {value ? formatDisplayDate(value) : placeholder}
          </span>
        </span>

        <span className="flex shrink-0 items-center gap-1.5">
          {clearable && value && !disabled ? (
            <span
              role="button"
              tabIndex={-1}
              aria-label="Clear date"
              onClick={(event) => {
                event.stopPropagation();
                onValueChange(undefined);
              }}
              className="flex h-5 w-5 items-center justify-center rounded-none bg-secondary text-muted-foreground hover:bg-accent hover:text-foreground"
            >
              <X className="h-3 w-3" />
            </span>
          ) : null}
          {validationState === "valid" ? (
            <CheckCircle2 className="h-4 w-4 text-success" aria-hidden="true" />
          ) : validationState === "invalid" ? (
            <AlertCircle
              className="h-4 w-4 text-destructive"
              aria-hidden="true"
            />
          ) : null}
        </span>
      </motion.button>

      <AnimatePresence>
        {open ? (
          <motion.div
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.16, ease: APPLE_EASE }}
            className="absolute left-0 z-40 mt-1 w-full min-w-[292px] max-w-[328px] overflow-hidden rounded-none bg-popover text-popover-foreground"
          >
            <div className="flex items-center gap-1 bg-secondary px-2.5 py-2">
              <button
                type="button"
                onClick={() => selectPreset(0)}
                className="rounded-none bg-popover px-2.5 py-1 text-xs font-medium text-foreground transition-colors hover:bg-accent"
              >
                Today
              </button>
              <button
                type="button"
                onClick={() => selectPreset(1)}
                className="rounded-none bg-popover px-2.5 py-1 text-xs font-medium text-foreground transition-colors hover:bg-accent"
              >
                Tomorrow
              </button>
              <button
                type="button"
                onClick={() => selectPreset(7)}
                className="rounded-none bg-popover px-2.5 py-1 text-xs font-medium text-foreground transition-colors hover:bg-accent"
              >
                +7 Days
              </button>
            </div>

            <Calendar
              mode="single"
              selected={value}
              minDate={minDate}
              maxDate={maxDate}
              onSelect={(date) => {
                onValueChange(date);
                setOpen(false);
              }}
            />
          </motion.div>
        ) : null}
      </AnimatePresence>
    </div>
  );
}

export interface DateRangePickerProps {
  id?: string;
  value?: DateRange;
  onValueChange: (range: DateRange) => void;
  placeholder?: string;
  minDate?: Date;
  maxDate?: Date;
  disabled?: boolean;
  validationState?: ValidationState;
  className?: string;
}

export function DateRangePicker({
  id,
  value,
  onValueChange,
  placeholder = "Select date range…",
  minDate,
  maxDate,
  disabled = false,
  validationState = "idle",
  className,
}: DateRangePickerProps) {
  const [open, setOpen] = React.useState(false);
  const containerRef = React.useRef<HTMLDivElement>(null);

  React.useEffect(() => {
    if (!open) return;
    function handleOutside(event: MouseEvent) {
      if (
        containerRef.current &&
        !containerRef.current.contains(event.target as Node)
      ) {
        setOpen(false);
      }
    }
    function handleKey(event: KeyboardEvent) {
      if (event.key === "Escape") setOpen(false);
    }
    document.addEventListener("mousedown", handleOutside);
    document.addEventListener("keydown", handleKey);
    return () => {
      document.removeEventListener("mousedown", handleOutside);
      document.removeEventListener("keydown", handleKey);
    };
  }, [open]);

  const label = value?.from
    ? value.to
      ? `${formatDisplayDate(value.from)} – ${formatDisplayDate(value.to)}`
      : `${formatDisplayDate(value.from)} – …`
    : placeholder;

  return (
    <div ref={containerRef} className={cn("relative w-full", className)}>
      <motion.button
        id={id}
        type="button"
        disabled={disabled}
        aria-expanded={open}
        whileTap={disabled ? undefined : { scale: 0.992 }}
        transition={APPLE_SNAPPY_SPRING}
        onClick={() => !disabled && setOpen((prev) => !prev)}
        className={cn(
          "flex min-h-[44px] w-full items-center justify-between gap-2 rounded-none px-3 text-left text-base outline-none transition-colors duration-150 disabled:cursor-not-allowed disabled:bg-secondary disabled:text-muted-foreground sm:min-h-[40px] sm:text-sm",
          TRIGGER_STATES[validationState],
        )}
      >
        <span className="flex min-w-0 items-center gap-2.5">
          <CalendarIcon className="h-4 w-4 shrink-0 text-muted-foreground" />
          <span
            className={cn(
              "truncate tabular-nums",
              value?.from ? "text-foreground" : "text-muted-foreground",
            )}
          >
            {label}
          </span>
        </span>

        {value?.from && !disabled ? (
          <span
            role="button"
            tabIndex={-1}
            aria-label="Clear date range"
            onClick={(event) => {
              event.stopPropagation();
              onValueChange({});
            }}
            className="flex h-5 w-5 shrink-0 items-center justify-center rounded-none bg-secondary text-muted-foreground hover:bg-accent hover:text-foreground"
          >
            <X className="h-3 w-3" />
          </span>
        ) : null}
      </motion.button>

      <AnimatePresence>
        {open ? (
          <motion.div
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.16, ease: APPLE_EASE }}
            className="absolute left-0 z-40 mt-1 w-full min-w-[292px] max-w-[328px] overflow-hidden rounded-none bg-popover text-popover-foreground"
          >
            <Calendar
              mode="range"
              selectedRange={value}
              minDate={minDate}
              maxDate={maxDate}
              onSelectRange={(next) => {
                onValueChange(next);
                if (next.from && next.to) {
                  setOpen(false);
                }
              }}
            />
          </motion.div>
        ) : null}
      </AnimatePresence>
    </div>
  );
}
