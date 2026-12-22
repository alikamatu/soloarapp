"use client";

import * as React from "react";
import { createPortal } from "react-dom";
import {
  AlertCircle,
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronDown,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import {
  APPLE_EASE,
  APPLE_SNAPPY_SPRING,
} from "@/components/motion/motion-primitives";
import { useFloatingPosition } from "@/hooks/use-floating-position";
import { cn } from "@/lib/utils";
import type { ValidationState } from "@/lib/validation";

export interface SelectOption {
  value: string;
  label: string;
  description?: string;
  disabled?: boolean;
}

export interface SelectProps {
  id?: string;
  options: SelectOption[];
  value?: string;
  onValueChange: (value: string) => void;
  placeholder?: string;
  disabled?: boolean;
  clearable?: boolean;
  validationState?: ValidationState;
  className?: string;
  ariaLabel?: string;
}

const TRIGGER_STATES: Record<ValidationState, string> = {
  idle: "bg-input focus-visible:bg-input-focus",
  valid: "bg-success-soft",
  invalid: "bg-destructive-soft",
  warning: "bg-warning-soft",
};

export function Select({
  id,
  options,
  value,
  onValueChange,
  placeholder = "Select an option…",
  disabled = false,
  clearable = false,
  validationState = "idle",
  className,
  ariaLabel,
}: SelectProps) {
  const [open, setOpen] = React.useState(false);
  const [activeIndex, setActiveIndex] = React.useState(0);
  const containerRef = React.useRef<HTMLDivElement>(null);
  const listRef = React.useRef<HTMLUListElement>(null);
  const listId = React.useId();

  const closeMenu = React.useCallback(() => {
    setOpen(false);
  }, []);

  const { position, updatePosition } = useFloatingPosition(
    open,
    containerRef,
    listRef,
    {
      align: "left",
      matchTriggerWidth: true,
      offset: 4,
      preferredMaxHeight: 264,
    },
    closeMenu,
  );

  const selected = React.useMemo(
    () => options.find((opt) => opt.value === value),
    [options, value],
  );

  React.useEffect(() => {
    if (!open) return;
    function handleOutside(event: MouseEvent) {
      const target = event.target as Node;
      if (
        containerRef.current?.contains(target) ||
        listRef.current?.contains(target)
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

  function openMenu() {
    if (disabled) return;
    const selectedIdx = options.findIndex(
      (o) => o.value === value && !o.disabled,
    );
    const firstEnabled = options.findIndex((o) => !o.disabled);
    setActiveIndex(selectedIdx >= 0 ? selectedIdx : Math.max(firstEnabled, 0));
    updatePosition();
    setOpen(true);
  }

  function moveActive(delta: number) {
    if (options.length === 0) return;
    let next = activeIndex;
    for (let i = 0; i < options.length; i += 1) {
      next = (next + delta + options.length) % options.length;
      if (!options[next]?.disabled) {
        setActiveIndex(next);
        return;
      }
    }
  }

  function handleKeyDown(event: React.KeyboardEvent<HTMLButtonElement>) {
    if (disabled) return;
    if (event.key === "Escape") {
      setOpen(false);
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (!open) openMenu();
      else moveActive(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) openMenu();
      else moveActive(-1);
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      if (!open) {
        openMenu();
      } else {
        const option = options[activeIndex];
        if (option && !option.disabled) {
          onValueChange(option.value);
          setOpen(false);
        }
      }
    }
  }

  const isTop = position?.placement === "top";

  return (
    <div ref={containerRef} className={cn("relative w-full", className)}>
      <motion.button
        id={id}
        type="button"
        role="combobox"
        aria-expanded={open}
        aria-controls={listId}
        aria-label={ariaLabel}
        aria-invalid={validationState === "invalid" || undefined}
        disabled={disabled}
        whileTap={disabled ? undefined : { scale: 0.992 }}
        transition={APPLE_SNAPPY_SPRING}
        onClick={() => (open ? setOpen(false) : openMenu())}
        onKeyDown={handleKeyDown}
        className={cn(
          "flex min-h-[44px] w-full items-center justify-between gap-2 rounded-none px-3 text-left text-base outline-none transition-colors duration-150 disabled:cursor-not-allowed disabled:bg-secondary disabled:text-muted-foreground sm:min-h-[40px] sm:text-sm",
          TRIGGER_STATES[validationState],
        )}
      >
        <span
          className={cn(
            "truncate",
            selected ? "text-foreground" : "text-muted-foreground",
          )}
        >
          {selected ? selected.label : placeholder}
        </span>

        <span className="flex shrink-0 items-center gap-1.5">
          {clearable && selected && !disabled ? (
            <span
              role="button"
              tabIndex={-1}
              aria-label="Clear selection"
              onClick={(event) => {
                event.stopPropagation();
                onValueChange("");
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
          ) : validationState === "warning" ? (
            <AlertTriangle
              className="h-4 w-4 text-warning"
              aria-hidden="true"
            />
          ) : null}

          <ChevronDown
            className={cn(
              "h-4 w-4 text-muted-foreground transition-transform duration-200",
              open && "rotate-180",
            )}
            aria-hidden="true"
          />
        </span>
      </motion.button>

      {typeof document !== "undefined"
        ? createPortal(
            <AnimatePresence>
              {open && position ? (
                <motion.ul
                  ref={listRef}
                  id={listId}
                  role="listbox"
                  initial={{ opacity: 0, y: isTop ? 6 : -6 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: isTop ? 4 : -4 }}
                  transition={{ duration: 0.16, ease: APPLE_EASE }}
                  style={{
                    position: "fixed",
                    top: position.top,
                    left: position.left,
                    width: position.width,
                    maxHeight: position.maxHeight,
                  }}
                  className="z-[80] overflow-y-auto rounded-none bg-secondary p-1 text-popover-foreground"
                >
                  {options.map((option, idx) => {
                    const isSelected = option.value === value;
                    const isHighlighted = idx === activeIndex;
                    return (
                      <li
                        key={option.value}
                        role="option"
                        aria-selected={isSelected}
                        aria-disabled={option.disabled}
                        onMouseEnter={() => {
                          if (!option.disabled) setActiveIndex(idx);
                        }}
                        onClick={() => {
                          if (option.disabled) return;
                          onValueChange(option.value);
                          setOpen(false);
                        }}
                        className={cn(
                          "flex min-h-[40px] cursor-pointer items-center justify-between gap-2 rounded-none bg-popover px-3 py-2 text-sm transition-colors sm:min-h-[36px]",
                          isHighlighted &&
                            !option.disabled &&
                            "bg-primary-soft text-foreground",
                          isSelected && "font-medium text-primary",
                          option.disabled &&
                            "cursor-not-allowed text-muted-foreground",
                        )}
                      >
                        <div className="min-w-0">
                          <p className="truncate">{option.label}</p>
                          {option.description ? (
                            <p className="truncate text-xs font-normal text-muted-foreground">
                              {option.description}
                            </p>
                          ) : null}
                        </div>
                        {isSelected ? (
                          <Check className="h-4 w-4 shrink-0 text-primary" />
                        ) : null}
                      </li>
                    );
                  })}
                </motion.ul>
              ) : null}
            </AnimatePresence>,
            document.body,
          )
        : null}
    </div>
  );
}
