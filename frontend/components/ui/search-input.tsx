"use client";

import * as React from "react";
import { Loader2, Search } from "lucide-react";

import { Input, type InputProps } from "@/components/ui/input";
import { cn } from "@/lib/utils";

export interface SearchInputProps
  extends Omit<InputProps, "type" | "sanitizer" | "leftAddon"> {
  isSearching?: boolean;
  shortcutHint?: string;
}

export const SearchInput = React.forwardRef<HTMLInputElement, SearchInputProps>(
  (
    {
      isSearching = false,
      shortcutHint,
      className,
      placeholder = "Search items, models, or grades…",
      clearable = true,
      showStateIcon = false,
      ...props
    },
    ref,
  ) => (
    <Input
      ref={ref}
      type="search"
      sanitizer="search"
      clearable={clearable}
      showStateIcon={showStateIcon}
      placeholder={placeholder}
      leftAddon={
        isSearching ? (
          <Loader2 className="h-4 w-4 animate-spin text-primary" />
        ) : (
          <Search className="h-4 w-4 text-muted-foreground" />
        )
      }
      rightAddon={
        shortcutHint ? (
          <kbd className="hidden bg-secondary px-1.5 py-0.5 font-mono text-[11px] text-muted-foreground sm:inline-flex">
            {shortcutHint}
          </kbd>
        ) : undefined
      }
      className={cn("rounded-none", className)}
      {...props}
    />
  ),
);
SearchInput.displayName = "SearchInput";
