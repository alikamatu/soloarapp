import * as React from "react";

import { cn } from "@/lib/utils";

export interface SeparatorProps extends React.HTMLAttributes<HTMLDivElement> {
  orientation?: "horizontal" | "vertical";
  label?: string;
}

/**
 * Borderless spatial separator using clean whitespace (or subtle uppercase section label).
 */
export function Separator({
  className,
  orientation = "horizontal",
  label,
  ...props
}: SeparatorProps) {
  if (label && orientation === "horizontal") {
    return (
      <div
        role="separator"
        className={cn("py-2 text-center text-xs text-muted-foreground", className)}
        {...props}
      >
        {label}
      </div>
    );
  }

  return (
    <div
      role="separator"
      aria-orientation={orientation}
      className={cn(
        "shrink-0",
        orientation === "horizontal" ? "h-2 w-full" : "h-full w-2",
        className,
      )}
      {...props}
    />
  );
}
