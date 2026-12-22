import * as React from "react";

import { cn } from "@/lib/utils";

export interface WessBidsLogoProps {
  /** Compact icon mark only (used in minimized sidebar, favicons, badges). */
  compact?: boolean;
  size?: "sm" | "md" | "lg";
  className?: string;
}

const MARK_SIZES = {
  sm: "h-7 w-7",
  md: "h-8 w-8",
  lg: "h-10 w-10",
} as const;

const TEXT_SIZES = {
  sm: "text-[15px]",
  md: "text-base",
  lg: "text-xl",
} as const;

/**
 * Architectural WessBids brand monogram and wordmark.
 * Strictly sharp-square (0px radius), borderless, solid tonal surfaces for Light and Dark modes.
 */
export function WessBidsLogo({
  compact = false,
  size = "sm",
  className,
}: WessBidsLogoProps) {
  return (
    <span className={cn("inline-flex items-center gap-2.5", className)}>
      <svg
        xmlns="http://www.w3.org/2000/svg"
        viewBox="0 0 512 512"
        aria-hidden="true"
        className={cn("shrink-0 rounded-none", MARK_SIZES[size])}
      >
        <rect width="512" height="512" fill="#0071E3" />
        <polygon points="512,268 512,512 268,512" fill="#005BB8" />
        <rect x="230" y="100" width="52" height="52" fill="#7AC7FF" />
        <polygon points="138,384 196,384 285,204 227,204" fill="#B8DCFF" />
        <polygon points="76,136 134,136 196,384 138,384" fill="#FFFFFF" />
        <polygon points="227,204 285,204 374,384 316,384" fill="#E3F0FF" />
        <polygon points="316,384 374,384 436,136 378,136" fill="#FFFFFF" />
      </svg>

      {!compact ? (
        <span
          className={cn(
            "font-display font-medium tracking-[-0.028em] text-foreground",
            TEXT_SIZES[size],
          )}
        >
          Wess<span className="text-primary">Bids</span>
        </span>
      ) : null}
    </span>
  );
}
