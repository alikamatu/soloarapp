"use client";

import * as React from "react";

export interface FloatingPosition {
  top: number;
  left: number;
  width?: number;
  minWidth?: number;
  maxHeight: number;
  placement: "bottom" | "top";
}

export interface ComputeFloatingOptions {
  align?: "left" | "right";
  matchTriggerWidth?: boolean;
  minWidth?: number;
  offset?: number;
  preferredMaxHeight?: number;
  viewportPadding?: number;
}

/**
 * Compute viewport-fixed coordinates for a portaled popover/menu so it never clips
 * inside `overflow-x-auto` tables, sheets, or modals and flips upward near the bottom edge.
 */
export function computeFloatingPosition(
  triggerEl: HTMLElement,
  floatingEl: HTMLElement | null,
  options: ComputeFloatingOptions = {},
): FloatingPosition {
  const {
    align = "left",
    matchTriggerWidth = false,
    minWidth = 200,
    offset = 6,
    preferredMaxHeight = 360,
    viewportPadding = 8,
  } = options;

  const rect = triggerEl.getBoundingClientRect();
  const vw = window.innerWidth;
  const vh = window.innerHeight;

  const targetWidth = matchTriggerWidth
    ? Math.min(rect.width, vw - viewportPadding * 2)
    : Math.max(floatingEl?.offsetWidth ?? minWidth, minWidth);

  const clampedWidth = Math.min(targetWidth, vw - viewportPadding * 2);

  const naturalHeight =
    floatingEl && floatingEl.scrollHeight > 0
      ? Math.min(floatingEl.scrollHeight, preferredMaxHeight)
      : Math.min(preferredMaxHeight, 260);

  const spaceBelow = vh - rect.bottom - offset - viewportPadding;
  const spaceAbove = rect.top - offset - viewportPadding;
  const openUpward = naturalHeight > spaceBelow && spaceAbove > spaceBelow;

  const placement: "bottom" | "top" = openUpward ? "top" : "bottom";
  const availableSpace = openUpward ? spaceAbove : spaceBelow;
  const maxHeight = Math.max(
    112,
    Math.min(preferredMaxHeight, availableSpace, vh - viewportPadding * 2),
  );
  const renderedHeight = Math.min(naturalHeight, maxHeight);

  const top = openUpward
    ? Math.max(viewportPadding, rect.top - offset - renderedHeight)
    : Math.min(vh - viewportPadding - renderedHeight, rect.bottom + offset);

  const rawLeft = align === "right" ? rect.right - clampedWidth : rect.left;
  const left = Math.max(
    viewportPadding,
    Math.min(rawLeft, vw - clampedWidth - viewportPadding),
  );

  return {
    top,
    left,
    width: matchTriggerWidth ? clampedWidth : undefined,
    minWidth: matchTriggerWidth ? undefined : Math.min(minWidth, vw - viewportPadding * 2),
    maxHeight,
    placement,
  };
}

export function isTriggerOutsideViewport(triggerEl: HTMLElement): boolean {
  const rect = triggerEl.getBoundingClientRect();
  return (
    rect.bottom < 0 ||
    rect.top > window.innerHeight ||
    rect.right < 0 ||
    rect.left > window.innerWidth
  );
}

/**
 * Track viewport-fixed coordinates for a portaled floating element while open,
 * automatically repositioning on ancestor scroll, window resize, and content resize.
 */
export function useFloatingPosition(
  open: boolean,
  triggerRef: React.RefObject<HTMLElement | null>,
  floatingRef: React.RefObject<HTMLElement | null>,
  options: ComputeFloatingOptions,
  onOutOfView?: () => void,
) {
  const [position, setPosition] = React.useState<FloatingPosition | null>(null);

  const align = options.align ?? "left";
  const matchTriggerWidth = options.matchTriggerWidth ?? false;
  const minWidth = options.minWidth ?? 200;
  const offset = options.offset ?? 6;
  const preferredMaxHeight = options.preferredMaxHeight ?? 360;
  const viewportPadding = options.viewportPadding ?? 8;

  const updatePosition = React.useCallback(() => {
    const triggerEl = triggerRef.current;
    if (!triggerEl) return;
    if (onOutOfView && isTriggerOutsideViewport(triggerEl)) {
      onOutOfView();
      return;
    }
    const next = computeFloatingPosition(triggerEl, floatingRef.current, {
      align,
      matchTriggerWidth,
      minWidth,
      offset,
      preferredMaxHeight,
      viewportPadding,
    });
    setPosition((prev) => {
      if (
        prev &&
        prev.top === next.top &&
        prev.left === next.left &&
        prev.width === next.width &&
        prev.minWidth === next.minWidth &&
        prev.maxHeight === next.maxHeight &&
        prev.placement === next.placement
      ) {
        return prev;
      }
      return next;
    });
  }, [
    triggerRef,
    floatingRef,
    align,
    matchTriggerWidth,
    minWidth,
    offset,
    preferredMaxHeight,
    viewportPadding,
    onOutOfView,
  ]);

  React.useEffect(() => {
    if (!open) return;

    const rafId = window.requestAnimationFrame(() => {
      updatePosition();
    });

    const handleScrollOrResize = () => {
      updatePosition();
    };

    window.addEventListener("scroll", handleScrollOrResize, true);
    window.addEventListener("resize", handleScrollOrResize);

    let observer: ResizeObserver | null = null;
    if (typeof ResizeObserver !== "undefined") {
      observer = new ResizeObserver(() => {
        updatePosition();
      });
      if (floatingRef.current) {
        observer.observe(floatingRef.current);
      }
      if (triggerRef.current) {
        observer.observe(triggerRef.current);
      }
    }

    return () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener("scroll", handleScrollOrResize, true);
      window.removeEventListener("resize", handleScrollOrResize);
      observer?.disconnect();
    };
  }, [open, updatePosition, floatingRef, triggerRef]);

  return { position, updatePosition };
}
