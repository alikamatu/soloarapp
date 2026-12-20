import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

/**
 * Format a UTC ISO-8601 timestamp from the API in the user's local timezone.
 */
export function formatUtcToLocal(isoTimestamp: string): string {
  const date = new Date(isoTimestamp);
  if (Number.isNaN(date.getTime())) {
    return isoTimestamp;
  }

  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}

/**
 * Format decimal amounts returned by the backend for display.
 */
export function formatCurrency(
  amount: number | string,
  currency = "USD",
): string {
  const numeric = typeof amount === "string" ? Number(amount) : amount;
  if (!Number.isFinite(numeric)) {
    return String(amount);
  }

  return new Intl.NumberFormat(undefined, {
    style: "currency",
    currency,
  }).format(numeric);
}
