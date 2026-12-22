"use client";

import * as React from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import {
  ClipboardList,
  Download,
  FileSpreadsheet,
  Gavel,
  History,
  LayoutDashboard,
  Layers,
  LogOut,
  Maximize2,
  Menu,
  Minimize2,
  Package,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  ShieldCheck,
  Sparkles,
  Trophy,
  Users,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import { WessBidsLogo } from "@/components/brand/wessbids-logo";
import type { NavItem } from "@/components/layout/nav-config";
import {
  APPLE_EASE,
  APPLE_SNAPPY_SPRING,
} from "@/components/motion/motion-primitives";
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
  results: Trophy,
  exports: Download,
  audit: ShieldCheck,
  settings: Settings,
  items: Package,
  bulk: Layers,
  history: History,
};

type SidebarMode = "expanded" | "collapsed" | "hidden";

const SIDEBAR_STORAGE_KEY = "wessbids_sidebar_mode";
const sidebarListeners = new Set<() => void>();

function readSidebarMode(): SidebarMode {
  if (typeof window === "undefined") return "expanded";
  try {
    const raw = window.localStorage.getItem(SIDEBAR_STORAGE_KEY);
    if (raw === "collapsed" || raw === "hidden" || raw === "expanded") {
      return raw;
    }
  } catch {
    // Ignore storage access errors in private contexts
  }
  return "expanded";
}

function writeSidebarMode(mode: SidebarMode) {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(SIDEBAR_STORAGE_KEY, mode);
  } catch {
    // Ignore storage quota errors
  }
  for (const listener of sidebarListeners) {
    listener();
  }
}

function subscribeSidebarMode(callback: () => void) {
  sidebarListeners.add(callback);
  function handleStorage(event: StorageEvent) {
    if (event.key === SIDEBAR_STORAGE_KEY) {
      callback();
    }
  }
  window.addEventListener("storage", handleStorage);
  return () => {
    sidebarListeners.delete(callback);
    window.removeEventListener("storage", handleStorage);
  };
}

function getServerSidebarMode(): SidebarMode {
  return "expanded";
}

export interface AppShellProps {
  role: UserRole;
  items: NavItem[];
  children: React.ReactNode;
}

/**
 * Completely borderless, solid, sharp-square, mobile-first WessBids portal shell
 * with smooth motion-animated sidebar minimization & Full View canvas expansion.
 */
export function AppShell({ role, items, children }: AppShellProps) {
  const pathname = usePathname();
  const router = useRouter();
  const { toast } = useToast();
  const { user, logout } = useSession();
  const [mobileNavOpen, setMobileNavOpen] = React.useState(false);
  const [isSigningOut, setIsSigningOut] = React.useState(false);

  const sidebarMode = React.useSyncExternalStore(
    subscribeSidebarMode,
    readSidebarMode,
    getServerSidebarMode,
  );
  const isCollapsed = sidebarMode === "collapsed";
  const isFullView = sidebarMode === "hidden";
  const isAdmin = role === "admin";

  const toggleSidebarCollapse = React.useCallback(() => {
    const current = readSidebarMode();
    writeSidebarMode(current === "expanded" ? "collapsed" : "expanded");
  }, []);

  const toggleFullView = React.useCallback(() => {
    const current = readSidebarMode();
    writeSidebarMode(current === "hidden" ? "expanded" : "hidden");
  }, []);

  // Keyboard shortcut: Cmd/Ctrl + B toggles sidebar minimize/expand
  React.useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "b") {
        const target = event.target as HTMLElement | null;
        const tag = target?.tagName?.toLowerCase();
        if (
          tag === "input" ||
          tag === "textarea" ||
          target?.isContentEditable
        ) {
          return;
        }
        event.preventDefault();
        toggleSidebarCollapse();
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [toggleSidebarCollapse]);

  const portalLabel = isAdmin ? "Admin" : "Customer";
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

  function renderNavLinks(
    layoutScope: string,
    compact = false,
    onNavigate?: () => void,
  ) {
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
              title={compact ? item.label : undefined}
              aria-label={compact ? item.label : undefined}
              onClick={onNavigate}
              className={cn(
                "relative flex min-h-[44px] items-center rounded-none py-2 text-sm font-medium transition-colors duration-150 active:bg-accent sm:min-h-[40px]",
                compact ? "justify-center px-0" : "gap-3 px-5",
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
              <AnimatePresence initial={false}>
                {!compact ? (
                  <motion.span
                    key="label"
                    initial={{ opacity: 0, x: -6 }}
                    animate={{ opacity: 1, x: 0 }}
                    exit={{ opacity: 0, x: -4 }}
                    transition={{ duration: 0.16, ease: APPLE_EASE }}
                    className="truncate whitespace-nowrap"
                  >
                    {item.label}
                  </motion.span>
                ) : null}
              </AnimatePresence>
            </Link>
          );
        })}
      </nav>
    );
  }

  const sidebarTargetWidth = isFullView ? 0 : isCollapsed ? 64 : 240;

  return (
    <div className="flex min-h-screen bg-background text-foreground">
      {/* Desktop persistent motion-animated minimizable & Full-View collapsible sidebar */}
      <motion.aside
        initial={false}
        animate={{
          width: sidebarTargetWidth,
          opacity: isFullView ? 0 : 1,
        }}
        transition={{ duration: 0.28, ease: APPLE_EASE }}
        aria-hidden={isFullView || undefined}
        className={cn(
          "hidden shrink-0 overflow-hidden bg-muted md:sticky md:top-0 md:flex md:h-screen md:flex-col",
          isFullView && "pointer-events-none select-none",
        )}
      >
        <div
          className={cn(
            "flex h-14 shrink-0 items-center",
            isCollapsed ? "justify-center px-2" : "justify-between px-5",
          )}
        >
          <Link
            href={`/${role}/dashboard`}
            title="WessBids"
            className="flex min-w-0 items-center"
          >
            <WessBidsLogo compact={isCollapsed} size="sm" />
          </Link>
          {!isCollapsed ? (
            <Badge variant="default" className="shrink-0">
              {portalLabel}
            </Badge>
          ) : null}
        </div>

        {renderNavLinks("desktop", isCollapsed)}

        <div className="shrink-0 py-2">
          {!isCollapsed ? (
            <div className="px-5 py-2">
              <p className="truncate text-xs font-medium text-foreground">
                {displayName}
              </p>
              <p className="truncate text-[11px] text-muted-foreground">
                {displaySubtitle}
              </p>
            </div>
          ) : null}

          {isAdmin ? (
            <Link
              href="/design-system"
              title={isCollapsed ? "UI Components" : undefined}
              aria-label={isCollapsed ? "UI Components" : undefined}
              className={cn(
                "flex min-h-[40px] items-center py-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground",
                isCollapsed ? "justify-center px-0" : "gap-3 px-5",
              )}
            >
              <Sparkles className="h-4 w-4 shrink-0" />
              {!isCollapsed ? (
                <span className="whitespace-nowrap">UI Components</span>
              ) : null}
            </Link>
          ) : null}

          <button
            type="button"
            disabled={isSigningOut}
            title={isCollapsed ? "Sign out" : undefined}
            aria-label={isCollapsed ? "Sign out" : undefined}
            onClick={handleSignOut}
            className={cn(
              "flex min-h-[40px] w-full items-center py-2 text-left text-sm font-medium text-muted-foreground transition-colors hover:bg-destructive-soft hover:text-destructive disabled:cursor-not-allowed",
              isCollapsed ? "justify-center px-0" : "gap-3 px-5",
            )}
          >
            <LogOut className="h-4 w-4 shrink-0" />
            {!isCollapsed ? (
              <span className="whitespace-nowrap">
                {isSigningOut ? "Signing out…" : "Sign out"}
              </span>
            ) : null}
          </button>
        </div>
      </motion.aside>

      {/* Mobile slide-over navigation drawer */}
      <Sheet
        open={mobileNavOpen}
        onOpenChange={setMobileNavOpen}
        side="left"
        title="WessBids"
        description={`${displayName} · ${portalLabel}`}
      >
        <div className="-m-5 flex h-full flex-col bg-card">
          {renderNavLinks("mobile", false, () => setMobileNavOpen(false))}
          <div className="bg-muted py-2">
            {isAdmin ? (
              <Link
                href="/design-system"
                onClick={() => setMobileNavOpen(false)}
                className="flex min-h-[44px] items-center gap-3 px-5 py-2 text-sm font-medium text-muted-foreground hover:bg-secondary hover:text-foreground"
              >
                <Sparkles className="h-4 w-4" />
                <span>UI Components</span>
              </Link>
            ) : null}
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

      <motion.div
        layout
        transition={{ duration: 0.28, ease: APPLE_EASE }}
        className="flex min-w-0 flex-1 flex-col"
      >
        {/* Solid borderless sticky header */}
        <header
          className={cn(
            "sticky top-0 z-30 flex h-14 items-center justify-between gap-3 bg-muted px-4 transition-[padding] duration-300 ease-out md:bg-background",
            isFullView ? "md:px-6" : "md:px-8",
          )}
        >
          <div className="flex min-w-0 items-center gap-2">
            {/* Mobile drawer button */}
            <button
              type="button"
              aria-label="Open navigation menu"
              onClick={() => setMobileNavOpen(true)}
              className="-ml-2 flex h-10 w-10 items-center justify-center rounded-none bg-muted text-foreground transition-colors hover:bg-secondary md:hidden"
            >
              <Menu className="h-5 w-5" />
            </button>

            {/* Desktop sidebar minimize / expand button */}
            <motion.button
              type="button"
              whileTap={{ scale: 0.94 }}
              transition={APPLE_SNAPPY_SPRING}
              onClick={toggleSidebarCollapse}
              title={
                sidebarMode === "expanded"
                  ? "Minimize sidebar (⌘B)"
                  : "Expand sidebar (⌘B)"
              }
              aria-label={
                sidebarMode === "expanded"
                  ? "Minimize sidebar"
                  : "Expand sidebar"
              }
              className="hidden h-9 w-9 items-center justify-center rounded-none bg-secondary text-foreground transition-colors hover:bg-accent md:flex"
            >
              {sidebarMode === "expanded" ? (
                <PanelLeftClose className="h-4 w-4" />
              ) : (
                <PanelLeftOpen className="h-4 w-4" />
              )}
            </motion.button>

            {/* Desktop Full View (edge-to-edge) toggle with smooth spring feedback */}
            <motion.button
              type="button"
              whileTap={{ scale: 0.96 }}
              transition={APPLE_SNAPPY_SPRING}
              onClick={toggleFullView}
              title={
                isFullView
                  ? "Restore sidebar navigation"
                  : "Hide sidebar for full-width view"
              }
              className={cn(
                "hidden h-9 items-center gap-1.5 rounded-none px-2.5 text-xs font-medium transition-colors md:inline-flex",
                isFullView
                  ? "bg-primary-soft text-primary hover:bg-secondary"
                  : "bg-secondary text-muted-foreground hover:bg-accent hover:text-foreground",
              )}
            >
              {isFullView ? (
                <>
                  <Minimize2 className="h-3.5 w-3.5" />
                  <span className="hidden lg:inline">Exit Full View</span>
                </>
              ) : (
                <>
                  <Maximize2 className="h-3.5 w-3.5" />
                  <span className="hidden lg:inline">Full View</span>
                </>
              )}
            </motion.button>

            <span className="truncate text-[15px] font-semibold tracking-[-0.02em] md:hidden">
              {activeItem?.label ?? "WessBids"}
            </span>

            <AnimatePresence mode="wait" initial={false}>
              {isFullView ? (
                <motion.div
                  key="fullview-brand"
                  initial={{ opacity: 0, x: -8 }}
                  animate={{ opacity: 1, x: 0 }}
                  exit={{ opacity: 0, x: -6 }}
                  transition={{ duration: 0.2, ease: APPLE_EASE }}
                  className="hidden items-center gap-2.5 pl-1 md:flex"
                >
                  <WessBidsLogo compact size="sm" />
                  <span className="truncate text-xs font-semibold text-foreground">
                    {activeItem?.label ?? "WessBids"}
                  </span>
                </motion.div>
              ) : (
                <motion.div
                  key="session-badge"
                  initial={{ opacity: 0, x: -6 }}
                  animate={{ opacity: 1, x: 0 }}
                  exit={{ opacity: 0, x: -6 }}
                  transition={{ duration: 0.18, ease: APPLE_EASE }}
                  className="hidden md:block"
                >
                  <Badge variant="secondary" dot>
                    {portalLabel} session verified
                  </Badge>
                </motion.div>
              )}
            </AnimatePresence>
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
                ...(isAdmin
                  ? [
                      {
                        id: "ui-kit",
                        label: "UI Component Library",
                        icon: <Sparkles className="h-4 w-4" />,
                        onSelect: () => router.push("/design-system"),
                      },
                    ]
                  : []),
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

        <main
          className={cn(
            "w-full flex-1 bg-background px-4 py-6 pb-24 transition-[padding] duration-300 ease-out sm:px-6 md:py-8 md:pb-12",
            isFullView ? "md:px-6" : "md:px-10",
          )}
        >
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
      </motion.div>
    </div>
  );
}
