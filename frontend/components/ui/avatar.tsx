import * as React from "react";

import { cn } from "@/lib/utils";

export interface AvatarProps {
  name: string;
  size?: "sm" | "default" | "lg";
  className?: string;
}

const AVATAR_SIZES = {
  sm: "h-7 w-7 text-[11px]",
  default: "h-9 w-9 text-xs",
  lg: "h-11 w-11 text-sm",
} as const;

function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

export function Avatar({ name, size = "default", className }: AvatarProps) {
  return (
    <span
      aria-label={name}
      className={cn(
        "inline-flex shrink-0 select-none items-center justify-center rounded-none bg-primary-soft font-semibold tracking-tight text-primary",
        AVATAR_SIZES[size],
        className,
      )}
    >
      {getInitials(name)}
    </span>
  );
}
