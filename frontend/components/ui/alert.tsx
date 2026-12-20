"use client";

import * as React from "react";
import { cva, type VariantProps } from "class-variance-authority";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  Info,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import { APPLE_EASE } from "@/components/motion/motion-primitives";
import { cn } from "@/lib/utils";

const alertVariants = cva(
  "relative flex w-full items-start gap-3 rounded-none px-4 py-3 text-sm",
  {
    variants: {
      variant: {
        default: "bg-muted text-foreground",
        info: "bg-info-soft text-info",
        success: "bg-success-soft text-success",
        warning: "bg-warning-soft text-warning-foreground",
        destructive: "bg-destructive-soft text-destructive",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  },
);

const ALERT_ICONS = {
  default: Info,
  info: Info,
  success: CheckCircle2,
  warning: AlertTriangle,
  destructive: AlertCircle,
} as const;

export interface AlertProps
  extends React.HTMLAttributes<HTMLDivElement>,
    VariantProps<typeof alertVariants> {
  hideIcon?: boolean;
  dismissible?: boolean;
  onDismiss?: () => void;
}

export function Alert({
  className,
  variant = "default",
  hideIcon = false,
  dismissible = false,
  onDismiss,
  children,
  ...props
}: AlertProps) {
  const [dismissed, setDismissed] = React.useState(false);
  const key = variant ?? "default";
  const Icon = ALERT_ICONS[key];

  return (
    <AnimatePresence initial={false}>
      {!dismissed ? (
        <motion.div
          initial={{ opacity: 0, y: -4 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.2, ease: APPLE_EASE }}
        >
          <div
            role={
              key === "destructive" || key === "warning" ? "alert" : "status"
            }
            className={cn(alertVariants({ variant }), className)}
            {...props}
          >
            {!hideIcon ? (
              <Icon className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
            ) : null}
            <div className="min-w-0 flex-1 space-y-0.5">{children}</div>
            {dismissible ? (
              <button
                type="button"
                aria-label="Dismiss notification"
                onClick={() => {
                  setDismissed(true);
                  onDismiss?.();
                }}
                className="-mr-1 -mt-1 flex h-7 w-7 shrink-0 items-center justify-center rounded-none text-current transition-colors hover:bg-secondary"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            ) : null}
          </div>
        </motion.div>
      ) : null}
    </AnimatePresence>
  );
}

export function AlertTitle({
  className,
  ...props
}: React.HTMLAttributes<HTMLHeadingElement>) {
  return (
    <h5
      className={cn(
        "text-sm font-semibold leading-snug tracking-[-0.01em]",
        className,
      )}
      {...props}
    />
  );
}

export function AlertDescription({
  className,
  ...props
}: React.HTMLAttributes<HTMLDivElement>) {
  return (
    <div className={cn("text-[13px] leading-relaxed", className)} {...props} />
  );
}
