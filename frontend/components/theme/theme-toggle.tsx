"use client";

import * as React from "react";
import { Monitor, Moon, Sun } from "lucide-react";
import { motion } from "motion/react";

import { APPLE_SNAPPY_SPRING } from "@/components/motion/motion-primitives";
import { useTheme, type Theme } from "@/components/theme/theme-provider";
import { DropdownMenu } from "@/components/ui/dropdown-menu";
import { cn } from "@/lib/utils";

const THEME_OPTIONS: {
  value: Theme;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}[] = [
  { value: "light", label: "Light", icon: Sun },
  { value: "system", label: "System", icon: Monitor },
  { value: "dark", label: "Dark", icon: Moon },
];

export interface ThemeToggleProps {
  variant?: "menu" | "segmented";
  className?: string;
}

/**
 * Solid, square theme selector supporting Light, Dark, and System (default).
 */
export function ThemeToggle({
  variant = "menu",
  className,
}: ThemeToggleProps) {
  const { theme, setTheme } = useTheme();
  const layoutId = React.useId();

  if (variant === "segmented") {
    return (
      <div
        role="radiogroup"
        aria-label="Color theme"
        className={cn(
          "inline-flex items-center gap-0.5 bg-secondary p-1",
          className,
        )}
      >
        {THEME_OPTIONS.map((opt) => {
          const Icon = opt.icon;
          const active = theme === opt.value;
          return (
            <button
              key={opt.value}
              type="button"
              role="radio"
              aria-checked={active}
              onClick={() => setTheme(opt.value)}
              className={cn(
                "relative z-10 flex min-h-[36px] items-center gap-1.5 px-3 py-1.5 text-xs font-medium transition-colors sm:min-h-[32px]",
                active
                  ? "text-foreground"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {active ? (
                <motion.span
                  layoutId={`theme-pill-${layoutId}`}
                  transition={APPLE_SNAPPY_SPRING}
                  className="absolute inset-0 -z-10 bg-card"
                />
              ) : null}
              <Icon className="h-3.5 w-3.5" />
              <span>{opt.label}</span>
            </button>
          );
        })}
      </div>
    );
  }

  const ActiveIcon =
    theme === "dark" ? Moon : theme === "light" ? Sun : Monitor;

  return (
    <DropdownMenu
      label="Appearance"
      className={className}
      trigger={
        <motion.button
          type="button"
          aria-label={`Theme: ${theme}`}
          whileTap={{ scale: 0.94 }}
          transition={APPLE_SNAPPY_SPRING}
          className="flex h-9 w-9 items-center justify-center bg-secondary text-foreground transition-colors hover:bg-accent"
        >
          <ActiveIcon className="h-4 w-4" />
        </motion.button>
      }
      items={THEME_OPTIONS.map((opt) => {
        const Icon = opt.icon;
        return {
          id: opt.value,
          label:
            theme === opt.value ? `${opt.label} (Active)` : opt.label,
          icon: <Icon className="h-4 w-4" />,
          onSelect: () => setTheme(opt.value),
        };
      })}
    />
  );
}
