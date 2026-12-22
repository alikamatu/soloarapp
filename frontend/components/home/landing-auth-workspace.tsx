"use client";

import * as React from "react";
import { ArrowRight } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import { WessBidsLogo } from "@/components/brand/wessbids-logo";
import {
  LoginPanel,
  RegisterPanel,
  ResetPasswordPanel,
  VerifyEmailPanel,
  type LandingView,
} from "@/components/home/auth-panels";
import { TiltedBidSheetStage } from "@/components/home/tilted-bid-sheet-stage";
import { APPLE_EASE } from "@/components/motion/motion-primitives";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { Button } from "@/components/ui/button";
import { PageSkeleton } from "@/components/ui/page-skeleton";

const VIEW_DEPTH: Record<LandingView, number> = {
  hero: 0,
  login: 1,
  register: 2,
  "reset-password": 2,
  "verify-email": 3,
};

const LEFT_SECTION_VARIANTS = {
  enter: (direction: number) => ({
    opacity: 0,
    x: direction >= 0 ? 28 : -28,
  }),
  center: {
    opacity: 1,
    x: 0,
  },
  exit: (direction: number) => ({
    opacity: 0,
    x: direction >= 0 ? -28 : 28,
  }),
};

export interface LandingAuthWorkspaceProps {
  initialView?: LandingView;
}

export function LandingAuthWorkspace({
  initialView = "hero",
}: LandingAuthWorkspaceProps) {
  const [viewState, setViewState] = React.useState<{
    view: LandingView;
    direction: number;
    prefillEmail?: string;
  }>({
    view: initialView,
    direction: 1,
  });

  const navigateTo = React.useCallback(
    (nextView: LandingView, emailHint?: string) => {
      setViewState((prev) => {
        if (prev.view === nextView && emailHint === undefined) return prev;
        const dir = VIEW_DEPTH[nextView] >= VIEW_DEPTH[prev.view] ? 1 : -1;
        return {
          view: nextView,
          direction: dir,
          prefillEmail: emailHint ?? prev.prefillEmail,
        };
      });
    },
    [],
  );

  const { view, direction, prefillEmail } = viewState;

  return (
    <div className="flex min-h-dvh w-full flex-col justify-between overflow-x-hidden bg-background text-foreground lg:h-dvh lg:overflow-hidden">
      {/* Minimal Borderless Top Bar */}
      <header className="w-full shrink-0 bg-background">
        <div className="mx-auto flex h-16 max-w-7xl items-center justify-between px-5 sm:h-20 sm:px-8 lg:px-12">
          <button
            type="button"
            onClick={() => navigateTo("hero")}
            className="inline-flex items-center bg-background text-left"
            aria-label="WessBids overview"
          >
            <WessBidsLogo size="md" />
          </button>

          <div className="flex items-center">
            <ThemeToggle variant="menu" className="sm:hidden" />
            <ThemeToggle variant="segmented" className="hidden sm:inline-flex" />
          </div>
        </div>
      </header>

      {/* Single-Screen Split Stage: Animated Left Workspace + Persistent Tilted SVG Bid Sheet */}
      <main className="mx-auto grid min-h-0 w-full max-w-7xl flex-1 grid-cols-1 items-center gap-6 px-5 pt-3 pb-0 sm:px-8 sm:pt-5 lg:grid-cols-12 lg:gap-10 lg:px-12 lg:py-0">
        {/* Left Section: Motion-Morphing Hero <-> Auth Views */}
        <div className="flex w-full items-center py-2 lg:col-span-6 lg:-mx-2 lg:max-h-full lg:overflow-y-auto lg:px-2 lg:py-6">
          <AnimatePresence mode="wait" custom={direction} initial={false}>
            <motion.div
              key={view}
              custom={direction}
              variants={LEFT_SECTION_VARIANTS}
              initial="enter"
              animate="center"
              exit="exit"
              transition={{ duration: 0.32, ease: APPLE_EASE }}
              className="w-full"
            >
              {view === "hero" ? (
                <div className="space-y-5 sm:space-y-6">
                  <div className="inline-flex items-center gap-2.5">
                    <span className="h-2 w-2 bg-primary" aria-hidden="true" />
                    <span className="font-mono text-[11px] font-medium uppercase tracking-[0.2em] text-muted-foreground">
                      Wholesale Bid Platform
                    </span>
                  </div>

                  <h1 className="font-display text-[3.15rem] leading-[0.94] font-normal tracking-[-0.045em] text-foreground sm:text-[4.75rem] md:text-[5.5rem] lg:text-[5.35rem] xl:text-[6.35rem]">
                    Bid sheets,
                    <br />
                    <span className="text-muted-foreground">elevated</span>
                    <span className="text-primary">.</span>
                  </h1>

                  <p className="max-w-md text-base leading-[1.45] font-normal tracking-[-0.015em] text-muted-foreground sm:text-lg">
                    Live Excel-grid bidding, price-guard protection, and instant
                    reconciliation.
                  </p>

                  <div className="pt-1 sm:pt-2">
                    <Button
                      type="button"
                      size="lg"
                      onClick={() => navigateTo("login")}
                      rightIcon={
                        <ArrowRight className="h-4 w-4 transition-transform duration-200 group-hover:translate-x-1" />
                      }
                      className="group h-[52px] min-w-[168px] px-8 text-base font-normal"
                    >
                      Log in
                    </Button>
                  </div>
                </div>
              ) : (
                <React.Suspense
                  fallback={
                    <div className="w-full max-w-md">
                      <PageSkeleton variant="form" />
                    </div>
                  }
                >
                  {view === "login" ? (
                    <LoginPanel
                      onNavigate={navigateTo}
                      prefillEmail={prefillEmail}
                    />
                  ) : view === "register" ? (
                    <RegisterPanel
                      onNavigate={navigateTo}
                      prefillEmail={prefillEmail}
                    />
                  ) : view === "reset-password" ? (
                    <ResetPasswordPanel
                      onNavigate={navigateTo}
                      prefillEmail={prefillEmail}
                    />
                  ) : (
                    <VerifyEmailPanel
                      onNavigate={navigateTo}
                      prefillEmail={prefillEmail}
                    />
                  )}
                </React.Suspense>
              )}
            </motion.div>
          </AnimatePresence>
        </div>

        {/* Right Section: Persistently Mounted 3D-Tilted & Slide-Fading SVG Bid Sheet */}
        <div className="w-full lg:col-span-6">
          <TiltedBidSheetStage />
        </div>
      </main>
    </div>
  );
}
