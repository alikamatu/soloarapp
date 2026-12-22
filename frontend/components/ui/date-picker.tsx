"use client";

import * as React from "react";
import { createPortal } from "react-dom";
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
import { useFloatingPosition } from "@/hooks/use-floating-position";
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
  const panelRef = React.useRef<HTMLDivElement>(null);

  const closeMenu = React.useCallback(() => setOpen(false), []);

  const { position, updatePosition } = useFloatingPosition(
    open,
    containerRef,
    panelRef,
    {
      align: "left",
      matchTriggerWidth: false,
      minWidth: 304,
      offset: 4,
      preferredMaxHeight: 400,
    },
    closeMenu,
  );

  React.useEffect(() => {
    if (!open) return;
    function handleOutside(event: MouseEvent) {
      const target = event.target as Node;
      if (
        containerRef.current?.contains(target) ||
        panelRef.current?.contains(target)
      ) {
        return;
      }
      setOpen(false);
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

  function toggleOpen() {
    if (disabled) return;
    if (!open) {
      updatePosition();
      setOpen(true);
    } else {
      setOpen(false);
    }
  }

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
        onClick={toggleOpen}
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

      {typeof document !== "undefined"
        ? createPortal(
            <AnimatePresence>
              {open && position ? (
                <motion.div
                  ref={panelRef}
                  initial={{
                    opacity: 0,
                    y: position.placement === "top" ? 6 : -6,
                  }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{
                    opacity: 0,
                    y: position.placement === "top" ? 4 : -4,
                  }}
                  transition={{ duration: 0.16, ease: APPLE_EASE }}
                  style={{
                    position: "fixed",
                    top: position.top,
                    left: position.left,
                    width: Math.min(320, window.innerWidth - 16),
                    maxHeight: position.maxHeight,
                  }}
                  className="z-[80] overflow-y-auto rounded-none bg-secondary p-1 text-popover-foreground"
                >
                  <div className="bg-popover">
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
                  </div>
                </motion.div>
              ) : null}
            </AnimatePresence>,
            document.body,
          )
        : null}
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
  const panelRef = React.useRef<HTMLDivElement>(null);

  const closeMenu = React.useCallback(() => setOpen(false), []);

  const { position, updatePosition } = useFloatingPosition(
    open,
    containerRef,
    panelRef,
    {
      align: "left",
      matchTriggerWidth: false,
      minWidth: 304,
      offset: 4,
      preferredMaxHeight: 400,
    },
    closeMenu,
  );

  React.useEffect(() => {
    if (!open) return;
    function handleOutside(event: MouseEvent) {
      const target = event.target as Node;
      if (
        containerRef.current?.contains(target) ||
        panelRef.current?.contains(target)
      ) {
        return;
      }
      setOpen(false);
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

  function toggleOpen() {
    if (disabled) return;
    if (!open) {
      updatePosition();
      setOpen(true);
    } else {
      setOpen(false);
    }
  }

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
        onClick={toggleOpen}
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

      {typeof document !== "undefined"
        ? createPortal(
            <AnimatePresence>
              {open && position ? (
                <motion.div
                  ref={panelRef}
                  initial={{
                    opacity: 0,
                    y: position.placement === "top" ? 6 : -6,
                  }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{
                    opacity: 0,
                    y: position.placement === "top" ? 4 : -4,
                  }}
                  transition={{ duration: 0.16, ease: APPLE_EASE }}
                  style={{
                    position: "fixed",
                    top: position.top,
                    left: position.left,
                    width: Math.min(320, window.innerWidth - 16),
                    maxHeight: position.maxHeight,
                  }}
                  className="z-[80] overflow-y-auto rounded-none bg-secondary p-1 text-popover-foreground"
                >
                  <div className="bg-popover">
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
                  </div>
                </motion.div>
              ) : null}
            </AnimatePresence>,
            document.body,
          )
        : null}
    </div>
  );
}
