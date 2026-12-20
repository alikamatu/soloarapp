"use client";

import * as React from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { ArrowRight, LogOut, RefreshCw, ShieldAlert, WifiOff } from "lucide-react";

import { FadeIn } from "@/components/motion/motion-primitives";
import { Button } from "@/components/ui/button";
import { buttonVariants } from "@/components/ui/button-variants";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { useToast } from "@/components/ui/toast";
import { useSession } from "@/hooks/use-session";
import { getDefaultHomeRoute } from "@/lib/auth";
import type { UserRole } from "@/types/domain";

export interface RoleGuardProps {
  allowedRole: UserRole;
  children: React.ReactNode;
}

/**
 * Portal route guard reflecting backend-enforced RBAC.
 * Displays a smooth borderless skeleton while verifying session state,
 * redirects unauthenticated users to `/login?next=...`, and blocks cross-role portal access.
 */
export function RoleGuard({ allowedRole, children }: RoleGuardProps) {
  const pathname = usePathname();
  const router = useRouter();
  const { toast } = useToast();
  const { user, isLoading, error, refresh, logout } = useSession();
  const [signingOut, setSigningOut] = React.useState(false);

  const settingsPath = user ? `/${user.role}/settings` : "/login";
  const needsPasswordRotation = Boolean(
    user &&
      user.role === allowedRole &&
      user.must_change_password &&
      pathname !== settingsPath,
  );

  React.useEffect(() => {
    if (!isLoading && !user && !error) {
      const next =
        pathname && pathname !== "/"
          ? `?next=${encodeURIComponent(pathname)}`
          : "";
      router.replace(`/login${next}`);
      return;
    }

    if (!isLoading && needsPasswordRotation) {
      router.replace(`${settingsPath}?forcePasswordChange=1`);
    }
  }, [
    isLoading,
    user,
    error,
    pathname,
    router,
    needsPasswordRotation,
    settingsPath,
  ]);

  if (isLoading) {
    return (
      <div className="min-h-screen bg-background px-4 py-8 sm:px-6 md:px-10">
        <PageSkeleton variant="default" />
      </div>
    );
  }

  if (!user && error) {
    return (
      <div className="flex min-h-screen flex-col items-center justify-center bg-background px-4 py-12">
        <FadeIn className="w-full max-w-md space-y-6 bg-muted p-6 sm:p-8">
          <div className="flex h-12 w-12 items-center justify-center bg-warning-soft text-warning">
            <WifiOff className="h-6 w-6" />
          </div>
          <div className="space-y-2">
            <h1 className="text-xl font-semibold tracking-[-0.02em] text-foreground">
              Connection interrupted
            </h1>
            <p className="text-sm leading-relaxed text-muted-foreground">
              {error}
            </p>
          </div>
          <div className="flex flex-col gap-2.5 sm:flex-row">
            <Button
              type="button"
              leftIcon={<RefreshCw className="h-4 w-4" />}
              onClick={() => {
                void refresh();
              }}
              className="w-full sm:w-auto"
            >
              Retry session check
            </Button>
            <Link
              href="/login"
              className={buttonVariants({
                variant: "secondary",
                className: "w-full sm:w-auto",
              })}
            >
              Go to Sign In
            </Link>
          </div>
        </FadeIn>
      </div>
    );
  }

  if (!user) {
    return (
      <div className="min-h-screen bg-background px-4 py-8 sm:px-6 md:px-10">
        <PageSkeleton variant="default" />
      </div>
    );
  }

  if (user.role !== allowedRole) {
    const homeHref = getDefaultHomeRoute(user.role);
    const homeLabel =
      user.role === "admin"
        ? "Go to Administrator Portal"
        : "Go to Customer Portal";

    async function handleSwitchAccount() {
      setSigningOut(true);
      try {
        await logout();
        toast({
          variant: "info",
          title: "Signed out",
          description: "Sign in with an authorized account to continue.",
        });
        router.replace(`/login?next=${encodeURIComponent(pathname)}`);
      } finally {
        setSigningOut(false);
      }
    }

    return (
      <div className="flex min-h-screen flex-col items-center justify-center bg-background px-4 py-12">
        <FadeIn className="w-full max-w-md space-y-6 bg-muted p-6 sm:p-8">
          <div className="flex h-12 w-12 items-center justify-center bg-destructive-soft text-destructive">
            <ShieldAlert className="h-6 w-6" />
          </div>

          <div className="space-y-2">
            <h1 className="text-xl font-semibold tracking-[-0.02em] text-foreground">
              Access restricted
            </h1>
            <p className="text-sm leading-relaxed text-muted-foreground">
              You are signed in as{" "}
              <strong className="font-medium text-foreground">
                {user.email}
              </strong>{" "}
              ({user.role}), which does not have permission to view the{" "}
              {allowedRole} portal.
            </p>
          </div>

          <div className="flex flex-col gap-2.5 sm:flex-row">
            <Link
              href={homeHref}
              className={buttonVariants({ className: "w-full sm:w-auto" })}
            >
              <span>{homeLabel}</span>
              <ArrowRight className="h-4 w-4" />
            </Link>
            <Button
              type="button"
              variant="secondary"
              leftIcon={<LogOut className="h-4 w-4" />}
              isLoading={signingOut}
              loadingText="Signing out…"
              onClick={handleSwitchAccount}
              className="w-full sm:w-auto"
            >
              Switch account
            </Button>
          </div>
        </FadeIn>
      </div>
    );
  }

  if (needsPasswordRotation) {
    return (
      <div className="min-h-screen bg-background px-4 py-8 sm:px-6 md:px-10">
        <PageSkeleton variant="default" />
      </div>
    );
  }

  return <>{children}</>;
}
