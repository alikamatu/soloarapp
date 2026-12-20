"use client";

import * as React from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import {
  APPLE_EASE,
  APPLE_SNAPPY_SPRING,
} from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export interface DateRange {
  from?: Date;
  to?: Date;
}

export interface CalendarProps {
  mode?: "single" | "range";
  selected?: Date;
  selectedRange?: DateRange;
  onSelect?: (date: Date) => void;
  onSelectRange?: (range: DateRange) => void;
  minDate?: Date;
  maxDate?: Date;
  className?: string;
}

const WEEKDAYS = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] as const;

function startOfDay(date: Date): Date {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate());
}

function isSameDay(a?: Date, b?: Date): boolean {
  if (!a || !b) return false;
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

function isBetween(day: Date, from?: Date, to?: Date): boolean {
  if (!from || !to) return false;
  const t = startOfDay(day).getTime();
  return t > startOfDay(from).getTime() && t < startOfDay(to).getTime();
}

function buildMonthGrid(year: number, month: number): Date[] {
  const firstOfMonth = new Date(year, month, 1);
  const startDay = firstOfMonth.getDay();
  const gridStart = new Date(year, month, 1 - startDay);
  const days: Date[] = [];
  for (let i = 0; i < 42; i += 1) {
    days.push(
      new Date(
        gridStart.getFullYear(),
        gridStart.getMonth(),
        gridStart.getDate() + i,
      ),
    );
  }
  return days;
}

/**
 * Interactive solid, sharp-square calendar with directional month transitions,
 * single-date and date-range selection, and 44px mobile touch cells.
 */
export function Calendar({
  mode = "single",
  selected,
  selectedRange,
  onSelect,
  onSelectRange,
  minDate,
  maxDate,
  className,
}: CalendarProps) {
  const anchor = selected ?? selectedRange?.from ?? new Date();
  const [viewMonth, setViewMonth] = React.useState(
    () => new Date(anchor.getFullYear(), anchor.getMonth(), 1),
  );
  const [direction, setDirection] = React.useState(1);

  const today = React.useMemo(() => startOfDay(new Date()), []);
  const minTime = minDate ? startOfDay(minDate).getTime() : null;
  const maxTime = maxDate ? startOfDay(maxDate).getTime() : null;

  const year = viewMonth.getFullYear();
  const month = viewMonth.getMonth();
  const days = React.useMemo(() => buildMonthGrid(year, month), [year, month]);

  const monthLabel = React.useMemo(
    () =>
      new Intl.DateTimeFormat(undefined, {
        month: "long",
        year: "numeric",
      }).format(viewMonth),
    [viewMonth],
  );

  function shiftMonth(delta: number) {
    setDirection(delta);
    setViewMonth(
      (prev) => new Date(prev.getFullYear(), prev.getMonth() + delta, 1),
    );
  }

  function handleDayClick(day: Date) {
    if (mode === "single") {
      onSelect?.(day);
      return;
    }

    const current = selectedRange ?? {};
    if (!current.from || (current.from && current.to)) {
      onSelectRange?.({ from: day, to: undefined });
      return;
    }

    if (startOfDay(day).getTime() < startOfDay(current.from).getTime()) {
      onSelectRange?.({ from: day, to: current.from });
    } else {
      onSelectRange?.({ from: current.from, to: day });
    }
  }

  return (
    <div
      className={cn(
        "w-full select-none rounded-none bg-popover p-2 text-popover-foreground",
        className,
      )}
    >
      <div className="mb-3 flex items-center justify-between gap-2">
        <motion.button
          type="button"
          aria-label="Previous month"
          whileTap={{ scale: 0.92 }}
          transition={APPLE_SNAPPY_SPRING}
          onClick={() => shiftMonth(-1)}
          className="flex h-9 w-9 items-center justify-center rounded-none bg-popover text-muted-foreground transition-colors hover:bg-accent hover:text-foreground sm:h-8 sm:w-8"
        >
          <ChevronLeft className="h-4 w-4" />
        </motion.button>

        <button
          type="button"
          onClick={() => {
            setDirection(0);
            setViewMonth(new Date(today.getFullYear(), today.getMonth(), 1));
          }}
          className="rounded-none bg-popover px-2 py-1 text-sm font-semibold tracking-[-0.015em] transition-colors hover:bg-accent"
          title="Jump to current month"
        >
          {monthLabel}
        </button>

        <motion.button
          type="button"
          aria-label="Next month"
          whileTap={{ scale: 0.92 }}
          transition={APPLE_SNAPPY_SPRING}
          onClick={() => shiftMonth(1)}
          className="flex h-9 w-9 items-center justify-center rounded-none bg-popover text-muted-foreground transition-colors hover:bg-accent hover:text-foreground sm:h-8 sm:w-8"
        >
          <ChevronRight className="h-4 w-4" />
        </motion.button>
      </div>

      <div className="mb-1 grid grid-cols-7 text-center">
        {WEEKDAYS.map((weekday) => (
          <span
            key={weekday}
            className="py-1 text-[11px] font-medium uppercase tracking-wider text-muted-foreground"
          >
            {weekday}
          </span>
        ))}
      </div>

      <div className="overflow-hidden">
        <AnimatePresence mode="popLayout" initial={false} custom={direction}>
          <motion.div
            key={`${year}-${month}`}
            custom={direction}
            initial={{ opacity: 0, x: direction * 18 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: direction * -18 }}
            transition={{ duration: 0.2, ease: APPLE_EASE }}
            className="grid grid-cols-7 gap-px"
          >
            {days.map((day) => {
              const inCurrentMonth = day.getMonth() === month;
              const time = startOfDay(day).getTime();
              const isDisabled =
                (minTime !== null && time < minTime) ||
                (maxTime !== null && time > maxTime);
              const isToday = isSameDay(day, today);
              const isSelectedSingle =
                mode === "single" && isSameDay(day, selected);
              const isRangeStart =
                mode === "range" && isSameDay(day, selectedRange?.from);
              const isRangeEnd =
                mode === "range" && isSameDay(day, selectedRange?.to);
              const isInRange =
                mode === "range" &&
                isBetween(day, selectedRange?.from, selectedRange?.to);

              const isEdge = isSelectedSingle || isRangeStart || isRangeEnd;

              return (
                <motion.button
                  key={day.toISOString()}
                  type="button"
                  disabled={isDisabled}
                  aria-pressed={isEdge}
                  whileTap={isDisabled ? undefined : { scale: 0.92 }}
                  transition={APPLE_SNAPPY_SPRING}
                  onClick={() => handleDayClick(day)}
                  className={cn(
                    "relative flex h-10 w-full items-center justify-center rounded-none text-sm tabular-nums transition-colors duration-150 sm:h-9",
                    !inCurrentMonth && "text-muted-foreground",
                    isDisabled && "cursor-not-allowed bg-muted text-muted-foreground",
                    isInRange && "bg-primary-soft text-primary",
                    isEdge
                      ? "bg-primary font-semibold text-primary-foreground"
                      : !isInRange && !isDisabled && "bg-popover hover:bg-accent",
                    isToday &&
                      !isEdge &&
                      "bg-secondary font-semibold text-primary",
                  )}
                >
                  {day.getDate()}
                </motion.button>
              );
            })}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}
