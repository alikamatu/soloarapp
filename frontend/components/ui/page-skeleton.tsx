"use client";

import * as React from "react";
import { motion } from "motion/react";

import { APPLE_EASE } from "@/components/motion/motion-primitives";
import { Skeleton } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";

export interface PageSkeletonProps {
  variant?: "default" | "table" | "form" | "hero";
  className?: string;
}

/**
 * Default borderless, square skeleton page loader with smooth fade appear.
 */
export function PageSkeleton({
  variant = "default",
  className,
}: PageSkeletonProps) {
  return (
    <motion.div
      role="status"
      aria-label="Loading page content"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      transition={{ duration: 0.22, ease: APPLE_EASE }}
      className={cn("w-full space-y-6", className)}
    >
      {variant === "form" ? (
        <div className="mx-auto w-full max-w-md space-y-6 py-8">
          <div className="space-y-2">
            <Skeleton className="h-7 w-40" />
            <Skeleton className="h-4 w-64" />
          </div>
          <div className="space-y-4">
            <div className="space-y-2">
              <Skeleton className="h-3.5 w-24" />
              <Skeleton className="h-11 w-full" />
            </div>
            <div className="space-y-2">
              <Skeleton className="h-3.5 w-20" />
              <Skeleton className="h-11 w-full" />
            </div>
            <Skeleton className="h-11 w-full" />
          </div>
        </div>
      ) : variant === "hero" ? (
        <div className="mx-auto max-w-5xl space-y-10 py-8">
          <div className="space-y-4">
            <Skeleton className="h-5 w-44" />
            <Skeleton className="h-12 w-full max-w-2xl" />
            <Skeleton className="h-5 w-full max-w-xl" />
            <div className="flex gap-3 pt-2">
              <Skeleton className="h-11 w-32" />
              <Skeleton className="h-11 w-48" />
            </div>
          </div>
          <div className="space-y-2">
            {[1, 2, 3].map((row) => (
              <div
                key={row}
                className="flex flex-col gap-3 bg-muted p-5 sm:flex-row sm:items-center sm:justify-between"
              >
                <div className="space-y-2">
                  <Skeleton className="h-5 w-44" />
                  <Skeleton className="h-4 w-72" />
                </div>
                <Skeleton className="h-10 w-36" />
              </div>
            ))}
          </div>
        </div>
      ) : variant === "table" ? (
        <div className="space-y-6">
          <div className="flex flex-wrap items-end justify-between gap-4 pb-2">
            <div className="space-y-2">
              <Skeleton className="h-7 w-48" />
              <Skeleton className="h-4 w-80 max-w-full" />
            </div>
            <Skeleton className="h-10 w-32" />
          </div>
          <div className="flex flex-wrap gap-3">
            <Skeleton className="h-10 min-w-[200px] flex-1" />
            <Skeleton className="h-10 w-36" />
            <Skeleton className="h-10 w-36" />
          </div>
          <div className="space-y-1">
            {[1, 2, 3, 4, 5, 6].map((row) => (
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
        </div>
      ) : (
        <div className="space-y-8">
          <div className="flex flex-wrap items-end justify-between gap-4 pb-2">
            <div className="space-y-2">
              <Skeleton className="h-7 w-52" />
              <Skeleton className="h-4 w-80 max-w-full" />
            </div>
            <Skeleton className="h-6 w-24" />
          </div>

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            {[1, 2, 3, 4].map((stat) => (
              <div key={stat} className="space-y-2 bg-muted p-4">
                <Skeleton className="h-3.5 w-20" />
                <Skeleton className="h-7 w-24" />
              </div>
            ))}
          </div>

          <div className="space-y-1">
            {[1, 2, 3, 4].map((item) => (
              <div
                key={item}
                className="flex items-center justify-between gap-4 bg-muted px-4 py-4"
              >
                <div className="space-y-2">
                  <Skeleton className="h-4 w-48" />
                  <Skeleton className="h-3.5 w-72 max-w-[65vw]" />
                </div>
                <Skeleton className="h-8 w-20 shrink-0" />
              </div>
            ))}
          </div>
        </div>
      )}
    </motion.div>
  );
}
