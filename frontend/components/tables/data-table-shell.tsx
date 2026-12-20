import * as React from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";

import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Skeleton } from "@/components/ui/skeleton";
import type { PaginationMeta } from "@/types/api";

export interface DataTableShellProps {
  toolbar?: React.ReactNode;
  pagination?: PaginationMeta;
  onPageChange?: (page: number) => void;
  isLoading?: boolean;
  isEmpty?: boolean;
  emptyTitle?: string;
  emptyDescription?: string;
  emptyAction?: React.ReactNode;
  children: React.ReactNode;
}

/**
 * Borderless, cardless, full-bleed mobile-first table shell with smooth skeleton reveal.
 */
export function DataTableShell({
  toolbar,
  pagination,
  onPageChange,
  isLoading = false,
  isEmpty = false,
  emptyTitle = "No records found",
  emptyDescription = "Adjust your search or filters to view matching records.",
  emptyAction,
  children,
}: DataTableShellProps) {
  return (
    <div className="w-full rounded-none">
      {toolbar ? (
        <div className="flex flex-col gap-3 pb-4 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between">
          {toolbar}
        </div>
      ) : null}

      <SmoothReveal
        isLoading={isLoading}
        skeleton={
          <div className="space-y-1">
            {[1, 2, 3, 4].map((row) => (
              <div
                key={row}
                className="grid grid-cols-4 gap-4 bg-muted px-4 py-3.5"
              >
                <Skeleton className="h-4 w-20" />
                <Skeleton className="h-4 w-full" />
                <Skeleton className="h-4 w-16" />
                <Skeleton className="ml-auto h-4 w-20" />
              </div>
            ))}
          </div>
        }
      >
        {isEmpty ? (
          <EmptyState
            title={emptyTitle}
            description={emptyDescription}
            action={emptyAction}
          />
        ) : (
          <div className="-mx-4 overflow-x-auto sm:mx-0">{children}</div>
        )}
      </SmoothReveal>

      {pagination ? (
        <div className="flex flex-col gap-3 pt-4 text-xs text-muted-foreground sm:flex-row sm:items-center sm:justify-between">
          <span className="tabular-nums">
            Page <strong className="text-foreground">{pagination.page}</strong>{" "}
            of{" "}
            <strong className="text-foreground">
              {Math.max(pagination.total_pages, 1)}
            </strong>{" "}
            · {pagination.total.toLocaleString()} total
          </span>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              leftIcon={<ChevronLeft className="h-3.5 w-3.5" />}
              disabled={pagination.page <= 1 || !onPageChange}
              onClick={() => onPageChange?.(pagination.page - 1)}
            >
              Previous
            </Button>
            <Button
              variant="outline"
              size="sm"
              rightIcon={<ChevronRight className="h-3.5 w-3.5" />}
              disabled={
                pagination.page >= pagination.total_pages || !onPageChange
              }
              onClick={() => onPageChange?.(pagination.page + 1)}
            >
              Next
            </Button>
          </div>
        </div>
      ) : null}
    </div>
  );
}
