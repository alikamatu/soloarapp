"use client";

import * as React from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown, Search, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import { APPLE_EASE } from "@/components/motion/motion-primitives";
import { Badge } from "@/components/ui/badge";
import { useFloatingPosition } from "@/hooks/use-floating-position";
import { sanitizeSearchQuery } from "@/lib/sanitize";
import { cn } from "@/lib/utils";
import type { ValidationState } from "@/lib/validation";

export interface ComboboxOption {
  value: string;
  label: string;
  description?: string;
  keywords?: string[];
  disabled?: boolean;
}

export interface ComboboxProps {
  id?: string;
  options: ComboboxOption[];
  values: string[];
  onValuesChange: (values: string[]) => void;
  multiple?: boolean;
  placeholder?: string;
  searchPlaceholder?: string;
  emptyText?: string;
  disabled?: boolean;
  validationState?: ValidationState;
  className?: string;
}

const BOX_STATES: Record<ValidationState, string> = {
  idle: "bg-input focus-within:bg-input-focus",
  valid: "bg-success-soft",
  invalid: "bg-destructive-soft",
  warning: "bg-warning-soft",
};

/**
 * Borderless searchable single or multi-select selector with live sanitized filtering.
 */
export function Combobox({
  id,
  options,
  values,
  onValuesChange,
  multiple = false,
  placeholder = "Choose option…",
  searchPlaceholder = "Filter options…",
  emptyText = "No matching options",
  disabled = false,
  validationState = "idle",
  className,
}: ComboboxProps) {
  const [open, setOpen] = React.useState(false);
  const [query, setQuery] = React.useState("");
  const containerRef = React.useRef<HTMLDivElement>(null);
  const panelRef = React.useRef<HTMLDivElement>(null);
  const searchInputRef = React.useRef<HTMLInputElement>(null);

  const selectedOptions = React.useMemo(
    () => options.filter((opt) => values.includes(opt.value)),
    [options, values],
  );

  const filtered = React.useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return options;
    return options.filter((opt) => {
      const hay = [opt.label, opt.description ?? "", ...(opt.keywords ?? [])]
        .join(" ")
        .toLowerCase();
      return hay.includes(q);
    });
  }, [options, query]);

  const closeMenu = React.useCallback(() => {
    setOpen(false);
    setQuery("");
  }, []);

  const { position, updatePosition } = useFloatingPosition(
    open,
    containerRef,
    panelRef,
    {
      align: "left",
      matchTriggerWidth: true,
      offset: 4,
      preferredMaxHeight: 320,
    },
    closeMenu,
  );

  React.useEffect(() => {
    if (!open) return;
    const frame = requestAnimationFrame(() => searchInputRef.current?.focus());
    function handleOutside(event: MouseEvent) {
      const target = event.target as Node;
      if (
        containerRef.current?.contains(target) ||
        panelRef.current?.contains(target)
      ) {
        return;
      }
      closeMenu();
    }
    function handleKey(event: KeyboardEvent) {
      if (event.key === "Escape") closeMenu();
    }
    document.addEventListener("mousedown", handleOutside);
    document.addEventListener("keydown", handleKey);
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("mousedown", handleOutside);
      document.removeEventListener("keydown", handleKey);
    };
  }, [open, closeMenu]);

  function openMenu() {
    if (disabled) return;
    updatePosition();
    setOpen(true);
  }

  function toggleValue(val: string) {
    if (multiple) {
      if (values.includes(val)) {
        onValuesChange(values.filter((v) => v !== val));
      } else {
        onValuesChange([...values, val]);
      }
    } else {
      onValuesChange(values[0] === val ? [] : [val]);
      closeMenu();
    }
  }

  return (
    <div ref={containerRef} className={cn("relative w-full", className)}>
      <div
        id={id}
        role="combobox"
        tabIndex={disabled ? -1 : 0}
        aria-expanded={open}
        aria-controls={`${id ?? "combobox"}-listbox`}
        aria-disabled={disabled}
        onClick={() => !disabled && (open ? closeMenu() : openMenu())}
        onKeyDown={(event) => {
          if (disabled) return;
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            if (open) closeMenu();
            else openMenu();
          }
        }}
        className={cn(
          "flex min-h-[44px] w-full cursor-pointer items-center justify-between gap-2 rounded-none px-3 py-1.5 text-base outline-none transition-colors duration-150 sm:min-h-[40px] sm:text-sm",
          BOX_STATES[validationState],
          disabled && "cursor-not-allowed bg-secondary text-muted-foreground",
        )}
      >
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
          {selectedOptions.length === 0 ? (
            <span className="truncate text-muted-foreground">
              {placeholder}
            </span>
          ) : multiple ? (
            selectedOptions.map((opt) => (
              <Badge key={opt.value} variant="secondary" className="gap-1 pr-1">
                <span>{opt.label}</span>
                {!disabled ? (
                  <button
                    type="button"
                    aria-label={`Remove ${opt.label}`}
                    onClick={(event) => {
                      event.stopPropagation();
                      onValuesChange(values.filter((v) => v !== opt.value));
                    }}
                    className="bg-secondary p-0.5 hover:bg-accent"
                  >
                    <X className="h-3 w-3" />
                  </button>
                ) : null}
              </Badge>
            ))
          ) : (
            <span className="truncate text-foreground">
              {selectedOptions[0]?.label}
            </span>
          )}
        </div>

        <ChevronDown
          className={cn(
            "h-4 w-4 shrink-0 text-muted-foreground transition-transform duration-200",
            open && "rotate-180",
          )}
        />
      </div>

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
                    width: position.width,
                    maxHeight: position.maxHeight,
                  }}
                  className="z-[80] flex flex-col overflow-hidden rounded-none bg-secondary p-1 text-popover-foreground"
                >
                  <div className="flex items-center gap-2 bg-popover px-3 py-2">
                    <Search className="h-4 w-4 shrink-0 text-muted-foreground" />
                    <input
                      ref={searchInputRef}
                      type="text"
                      value={query}
                      placeholder={searchPlaceholder}
                      onChange={(event) =>
                        setQuery(sanitizeSearchQuery(event.target.value, 80))
                      }
                      className="w-full bg-popover text-base text-foreground outline-none placeholder:text-muted-foreground sm:text-sm"
                    />
                    {query ? (
                      <button
                        type="button"
                        aria-label="Clear filter"
                        onClick={() => setQuery("")}
                        className="bg-accent p-1 text-muted-foreground hover:text-foreground"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    ) : null}
                  </div>

                  <ul
                    id={`${id ?? "combobox"}-listbox`}
                    role="listbox"
                    aria-multiselectable={multiple || undefined}
                    className="mt-1 flex-1 overflow-y-auto bg-popover p-1"
                  >
                    {filtered.length === 0 ? (
                      <li className="px-3 py-6 text-center text-xs text-muted-foreground">
                        {emptyText}
                      </li>
                    ) : (
                      filtered.map((opt) => {
                        const isSelected = values.includes(opt.value);
                        return (
                          <li
                            key={opt.value}
                            role="option"
                            aria-selected={isSelected}
                            aria-disabled={opt.disabled}
                            onClick={() =>
                              !opt.disabled && toggleValue(opt.value)
                            }
                            className={cn(
                              "flex min-h-[40px] cursor-pointer items-center justify-between gap-2 rounded-none px-3 py-2 text-sm transition-colors hover:bg-primary-soft sm:min-h-[36px]",
                              isSelected && "font-medium text-primary",
                              opt.disabled &&
                                "cursor-not-allowed text-muted-foreground",
                            )}
                          >
                            <div className="min-w-0">
                              <p className="truncate">{opt.label}</p>
                              {opt.description ? (
                                <p className="truncate text-xs font-normal text-muted-foreground">
                                  {opt.description}
                                </p>
                              ) : null}
                            </div>
                            {isSelected ? (
                              <Check className="h-4 w-4 shrink-0 text-primary" />
                            ) : null}
                          </li>
                        );
                      })
                    )}
                  </ul>
                </motion.div>
              ) : null}
            </AnimatePresence>,
            document.body,
          )
        : null}
    </div>
  );
}
