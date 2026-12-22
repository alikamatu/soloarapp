"use client";

import * as React from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";

import { APPLE_EASE } from "@/components/motion/motion-primitives";
import { useFloatingPosition } from "@/hooks/use-floating-position";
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

/**
 * Borderless, sharp-square viewport-portaled dropdown menu.
 * Escapes scrollable tables (`overflow-x-auto`), sticky headers, and drawers without clipping.
 */
export function DropdownMenu({
  trigger,
  items,
  align = "right",
  label,
  className,
}: DropdownMenuProps) {
  const [open, setOpen] = React.useState(false);
  const triggerRef = React.useRef<HTMLDivElement>(null);
  const menuRef = React.useRef<HTMLDivElement>(null);

  const closeMenu = React.useCallback(() => {
    setOpen(false);
  }, []);

  const { position, updatePosition } = useFloatingPosition(
    open,
    triggerRef,
    menuRef,
    {
      align,
      matchTriggerWidth: false,
      minWidth: 216,
      offset: 6,
      preferredMaxHeight: 380,
    },
    closeMenu,
  );

  React.useEffect(() => {
    if (!open) return;
    function handleOutside(event: MouseEvent) {
      const target = event.target as Node;
      if (
        triggerRef.current?.contains(target) ||
        menuRef.current?.contains(target)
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

  function handleTriggerClick(event: React.MouseEvent<HTMLDivElement>) {
    event.stopPropagation();
    if (!open) {
      updatePosition();
      setOpen(true);
    } else {
      setOpen(false);
    }
  }

  const isTop = position?.placement === "top";

  return (
    <div ref={triggerRef} className={cn("relative inline-flex", className)}>
      <div onClick={handleTriggerClick}>{trigger}</div>

      {typeof document !== "undefined"
        ? createPortal(
            <AnimatePresence>
              {open && position ? (
                <motion.div
                  ref={menuRef}
                  role="menu"
                  initial={{ opacity: 0, y: isTop ? 6 : -6 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: isTop ? 4 : -4 }}
                  transition={{ duration: 0.16, ease: APPLE_EASE }}
                  style={{
                    position: "fixed",
                    top: position.top,
                    left: position.left,
                    minWidth: position.minWidth,
                    maxHeight: position.maxHeight,
                  }}
                  onClick={(event) => event.stopPropagation()}
                  className="z-[80] overflow-y-auto rounded-none bg-secondary p-1 text-popover-foreground"
                >
                  {label ? (
                    <div className="bg-secondary px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                      {label}
                    </div>
                  ) : null}

                  <div className="space-y-0.5">
                    {items.map((item) => (
                      <React.Fragment key={item.id}>
                        {item.dividerBefore ? (
                          <div
                            className="my-1 h-1 bg-secondary"
                            role="separator"
                          />
                        ) : null}
                        <button
                          type="button"
                          role="menuitem"
                          disabled={item.disabled}
                          onClick={(event) => {
                            event.stopPropagation();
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
