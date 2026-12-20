"use client";

import * as React from "react";
import { AnimatePresence, motion } from "motion/react";

import { APPLE_EASE } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

export interface DropdownMenuItem {
  id: string;
  label: string;
  icon?: React.ReactNode;
  shortcut?: string;
  destructive?: boolean;
  disabled?: boolean;
  dividerBefore?: boolean;
  onSelect: () => void;
}

export interface DropdownMenuProps {
  trigger: React.ReactNode;
  items: DropdownMenuItem[];
  align?: "left" | "right";
  label?: string;
  className?: string;
}

export function DropdownMenu({
  trigger,
  items,
  align = "right",
  label,
  className,
}: DropdownMenuProps) {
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

  return (
    <div ref={containerRef} className={cn("relative inline-flex", className)}>
      <div onClick={() => setOpen((prev) => !prev)}>{trigger}</div>

      <AnimatePresence>
        {open ? (
          <motion.div
            role="menu"
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.16, ease: APPLE_EASE }}
            className={cn(
              "absolute top-full z-40 mt-1.5 min-w-[210px] rounded-none bg-popover p-1 text-popover-foreground",
              align === "right" ? "right-0" : "left-0",
            )}
          >
            {label ? (
              <div className="px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                {label}
              </div>
            ) : null}

            {items.map((item) => (
              <React.Fragment key={item.id}>
                {item.dividerBefore ? (
                  <div className="my-1.5 h-1 bg-background" role="separator" />
                ) : null}
                <button
                  type="button"
                  role="menuitem"
                  disabled={item.disabled}
                  onClick={() => {
                    if (item.disabled) return;
                    item.onSelect();
                    setOpen(false);
                  }}
                  className={cn(
                    "flex min-h-[38px] w-full items-center justify-between gap-3 rounded-none bg-popover px-3 py-1.5 text-left text-sm transition-colors active:scale-[0.99] disabled:cursor-not-allowed disabled:text-muted-foreground",
                    item.destructive
                      ? "text-destructive hover:bg-destructive-soft"
                      : "text-foreground hover:bg-primary-soft",
                  )}
                >
                  <span className="flex items-center gap-2.5">
                    {item.icon ? (
                      <span className="shrink-0">{item.icon}</span>
                    ) : null}
                    <span>{item.label}</span>
                  </span>
                  {item.shortcut ? (
                    <kbd className="font-mono text-[11px] text-muted-foreground">
                      {item.shortcut}
                    </kbd>
                  ) : null}
                </button>
              </React.Fragment>
            ))}
          </motion.div>
        ) : null}
      </AnimatePresence>
    </div>
  );
}
