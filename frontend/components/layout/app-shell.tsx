"use client";

import * as React from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import {
  BarChart3,
  Bell,
  ClipboardList,
  Download,
  FileSpreadsheet,
  Gavel,
  History,
  LayoutDashboard,
  Layers,
  LogOut,
  Menu,
  Package,
  Scale,
  Settings,
  ShieldCheck,
  Sparkles,
  Trophy,
  Users,
} from "lucide-react";
import { motion } from "motion/react";

import type { NavItem } from "@/components/layout/nav-config";
import { APPLE_SNAPPY_SPRING } from "@/components/motion/motion-primitives";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { DropdownMenu } from "@/components/ui/dropdown-menu";
import { Sheet } from "@/components/ui/sheet";
import { useToast } from "@/components/ui/toast";
import { useSession } from "@/hooks/use-session";
import { getErrorMessage } from "@/lib/api";
import { cn } from "@/lib/utils";
import type { UserRole } from "@/types/domain";

const ICON_MAP: Record<
  NavItem["icon"],
  React.ComponentType<{ className?: string }>
> = {
  dashboard: LayoutDashboard,
  auctions: Gavel,
  imports: FileSpreadsheet,
  customers: Users,
  bids: ClipboardList,
  pricing: Scale,
  results: Trophy,
  exports: Download,
  reports: BarChart3,
  audit: ShieldCheck,
  settings: Settings,
  items: Package,
  bulk: Layers,
  history: History,
  notifications: Bell,
};

export interface AppShellProps {
  role: UserRole;
  items: NavItem[];
  children: React.ReactNode;
}

/**
 * Completely borderless, solid, sharp-square, mobile-first portal shell
 * wired to live session identity and server-side logout.
 */
export function AppShell({ role, items, children }: AppShellProps) {
  const pathname = usePathname();
  const router = useRouter();
  const { toast } = useToast();
  const { user, logout } = useSession();
  const [mobileNavOpen, setMobileNavOpen] = React.useState(false);
  const [isSigningOut, setIsSigningOut] = React.useState(false);

  const portalLabel = role === "admin" ? "Admin" : "Customer";
  const displayName = user?.full_name || portalLabel;
  const displaySubtitle = user?.username
    ? `@${user.username}`
    : (user?.email ?? `${portalLabel} Account`);

  const mobilePrimaryItems = React.useMemo(() => items.slice(0, 4), [items]);
  const activeItem = items.find(
    (item) => pathname === item.href || pathname.startsWith(`${item.href}/`),
  );

  async function handleSignOut() {
    if (isSigningOut) return;
    setIsSigningOut(true);
    setMobileNavOpen(false);
    try {
      await logout();
      toast({
        variant: "success",
        title: "Signed out",
        description: "Your session has been ended securely.",
      });
      router.replace("/login");
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Sign out failed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsSigningOut(false);
    }
  }

  function renderNavLinks(layoutScope: string, onNavigate?: () => void) {
    return (
      <nav
        className="flex-1 overflow-y-auto py-2"
        aria-label={`${portalLabel} navigation`}
      >
        {items.map((item) => {
          const Icon = ICON_MAP[item.icon];
          const isActive =
            pathname === item.href || pathname.startsWith(`${item.href}/`);

          return (
            <Link
              key={item.href}
              href={item.href}
              onClick={onNavigate}
              className={cn(
                "relative flex min-h-[44px] items-center gap-3 rounded-none px-5 py-2 text-sm font-medium transition-colors duration-150 active:bg-accent sm:min-h-[40px]",
                isActive
                  ? "bg-primary-soft text-primary"
                  : "text-muted-foreground hover:bg-secondary hover:text-foreground",
              )}
            >
              {isActive ? (
                <motion.span
                  layoutId={`nav-rail-${layoutScope}-${role}`}
                  transition={APPLE_SNAPPY_SPRING}
                  className="absolute inset-y-0 left-0 w-0.5 bg-primary"
                />
              ) : null}
              <Icon className="h-4 w-4 shrink-0" />
              <span className="truncate">{item.label}</span>
            </Link>
          );
        })}
      </nav>
    );
  }

  return (
    <div className="flex min-h-screen bg-background text-foreground">
      {/* Desktop persistent borderless tonal sidebar */}
      <aside className="hidden w-60 shrink-0 bg-muted md:sticky md:top-0 md:flex md:h-screen md:flex-col">
        <div className="flex h-14 items-center justify-between px-5">
          <Link
            href="/"
            className="text-[15px] font-semibold tracking-[-0.02em]"
          >
            Verizon Auctions
          </Link>
          <Badge variant="default">{portalLabel}</Badge>
        </div>

        {renderNavLinks("desktop")}

        <div className="py-2">
          <div className="px-5 py-2">
            <p className="truncate text-xs font-medium text-foreground">
              {displayName}
            </p>
            <p className="truncate text-[11px] text-muted-foreground">
              {displaySubtitle}
            </p>
          </div>
          <Link
            href="/design-system"
            className="flex min-h-[40px] items-center gap-3 px-5 py-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
          >
            <Sparkles className="h-4 w-4 shrink-0" />
            <span>UI Components</span>
          </Link>
          <button
            type="button"
            disabled={isSigningOut}
            onClick={handleSignOut}
            className="flex min-h-[40px] w-full items-center gap-3 px-5 py-2 text-left text-sm font-medium text-muted-foreground transition-colors hover:bg-destructive-soft hover:text-destructive disabled:cursor-not-allowed"
          >
            <LogOut className="h-4 w-4 shrink-0" />
            <span>{isSigningOut ? "Signing out…" : "Sign out"}</span>
          </button>
        </div>
      </aside>

      {/* Mobile slide-over navigation drawer */}
      <Sheet
        open={mobileNavOpen}
        onOpenChange={setMobileNavOpen}
        side="left"
        title="Verizon Auctions"
        description={`${displayName} · ${portalLabel}`}
      >
        <div className="-m-5 flex h-full flex-col bg-card">
          {renderNavLinks("mobile", () => setMobileNavOpen(false))}
          <div className="bg-muted py-2">
            <Link
              href="/design-system"
              onClick={() => setMobileNavOpen(false)}
              className="flex min-h-[44px] items-center gap-3 px-5 py-2 text-sm font-medium text-muted-foreground hover:bg-secondary hover:text-foreground"
            >
              <Sparkles className="h-4 w-4" />
              <span>UI Components</span>
            </Link>
            <button
              type="button"
              disabled={isSigningOut}
              onClick={handleSignOut}
              className="flex min-h-[44px] w-full items-center gap-3 px-5 py-2 text-left text-sm font-medium text-destructive hover:bg-destructive-soft disabled:cursor-not-allowed"
            >
              <LogOut className="h-4 w-4" />
              <span>{isSigningOut ? "Signing out…" : "Sign out"}</span>
            </button>
          </div>
        </div>
      </Sheet>

      <div className="flex min-w-0 flex-1 flex-col">
        {/* Solid borderless sticky header */}
        <header className="sticky top-0 z-30 flex h-14 items-center justify-between gap-3 bg-muted px-4 md:bg-background md:px-8">
          <div className="flex min-w-0 items-center gap-2">
            <button
              type="button"
              aria-label="Open navigation menu"
              onClick={() => setMobileNavOpen(true)}
              className="-ml-2 flex h-10 w-10 items-center justify-center rounded-none bg-muted text-foreground transition-colors hover:bg-secondary md:hidden"
            >
              <Menu className="h-5 w-5" />
            </button>
            <span className="truncate text-[15px] font-semibold tracking-[-0.02em] md:hidden">
              {activeItem?.label ?? "Verizon Auctions"}
            </span>
            <Badge variant="secondary" dot className="hidden md:inline-flex">
              {portalLabel} session verified
            </Badge>
          </div>

          <div className="flex items-center gap-2">
            <ThemeToggle variant="menu" />

            <DropdownMenu
              label={displaySubtitle}
              trigger={
                <button
                  type="button"
                  aria-label="Account menu"
                  className="flex items-center gap-2 rounded-none bg-secondary px-1.5 py-1 transition-colors hover:bg-accent"
                >
                  <Avatar name={displayName} size="sm" />
                  <span className="hidden max-w-[140px] truncate pr-1 text-xs font-medium text-foreground sm:inline">
                    {displayName}
                  </span>
                </button>
              }
              items={[
                {
                  id: "settings",
                  label: "Account Settings",
                  icon: <Settings className="h-4 w-4" />,
                  onSelect: () => router.push(`/${role}/settings`),
                },
                {
                  id: "ui-kit",
                  label: "UI Component Library",
                  icon: <Sparkles className="h-4 w-4" />,
                  onSelect: () => router.push("/design-system"),
                },
                {
                  id: "sign-out",
                  label: isSigningOut ? "Signing out…" : "Sign out",
                  icon: <LogOut className="h-4 w-4" />,
                  destructive: true,
                  dividerBefore: true,
                  disabled: isSigningOut,
                  onSelect: () => {
                    void handleSignOut();
                  },
                },
              ]}
            />
          </div>
        </header>

        <main className="flex-1 bg-background px-4 py-6 pb-24 sm:px-6 md:px-10 md:py-8 md:pb-12">
          {children}
        </main>

        {/* Solid borderless mobile bottom tab bar */}
        <nav
          aria-label="Quick navigation"
          className="fixed inset-x-0 bottom-0 z-30 grid grid-cols-4 bg-muted pb-[env(safe-area-inset-bottom)] md:hidden"
        >
          {mobilePrimaryItems.map((item) => {
            const Icon = ICON_MAP[item.icon];
            const isActive =
              pathname === item.href || pathname.startsWith(`${item.href}/`);
            return (
              <Link
                key={item.href}
                href={item.href}
                className={cn(
                  "relative flex flex-col items-center justify-center gap-1 bg-muted py-2.5 text-[11px] font-medium transition-colors active:bg-secondary",
                  isActive ? "text-primary" : "text-muted-foreground",
                )}
              >
                {isActive ? (
                  <motion.span
                    layoutId={`bottom-tab-bar-${role}`}
                    transition={APPLE_SNAPPY_SPRING}
                    className="absolute inset-x-4 top-0 h-0.5 bg-primary"
                  />
                ) : null}
                <Icon className="h-5 w-5" />
                <span className="max-w-full truncate px-1">{item.label}</span>
              </Link>
            );
          })}
        </nav>
      </div>
    </div>
  );
}
