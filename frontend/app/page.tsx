import Link from "next/link";
import {
  ArrowRight,
  Gavel,
  ShieldCheck,
  Sparkles,
  Users,
} from "lucide-react";

import {
  FadeIn,
  InteractivePress,
  StaggerItem,
  StaggerList,
} from "@/components/motion/motion-primitives";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { Badge } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button-variants";

const PORTAL_LINKS = [
  {
    href: "/login",
    title: "Sign In",
    description:
      "Server-side sessions, Argon2id hashing, CSRF protection, and live client-side sanitization.",
    icon: ShieldCheck,
    cta: "Open Login",
  },
  {
    href: "/admin/dashboard",
    title: "Administrator Portal",
    description:
      "Manage auctions, Excel imports, customer access, bids, price references, results, exports, and audit logs.",
    icon: Gavel,
    cta: "Open Admin",
  },
  {
    href: "/customer/dashboard",
    title: "Customer Portal",
    description:
      "Search published inventory, submit individual or bulk bids, and review personal bid history and outcomes.",
    icon: Users,
    cta: "Open Customer",
  },
] as const;

export default function HomePage() {
  return (
    <div className="flex min-h-screen flex-col bg-background">
      <header className="sticky top-0 z-30 bg-muted">
        <div className="mx-auto flex h-14 max-w-5xl items-center justify-between px-4 sm:px-6 md:px-10">
          <span className="text-[15px] font-semibold tracking-[-0.02em]">
            Verizon Auctions
          </span>
          <ThemeToggle variant="segmented" />
        </div>
      </header>

      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col justify-center px-4 py-12 sm:px-6 md:px-10">
        <FadeIn className="mb-12 space-y-5">
          <Badge variant="default" dot>
            Verizon Auction Management · Modular Monolith
          </Badge>
          <h1 className="max-w-3xl text-3xl font-semibold leading-[1.08] tracking-[-0.032em] sm:text-5xl">
            Precision auction workflows, built for speed and clarity.
          </h1>
          <p className="max-w-2xl text-[15px] leading-relaxed text-muted-foreground sm:text-lg">
            Manage daily Verizon Excel spreadsheets, publish verified inventory,
            collect individual and bulk bids with deterministic statistical
            price checks, and export consolidated workbooks.
          </p>
          <div className="flex flex-wrap items-center gap-3 pt-1">
            <Link href="/login" className={buttonVariants({ size: "lg" })}>
              Sign In
              <ArrowRight className="h-4 w-4" />
            </Link>
            <Link
              href="/register"
              className={buttonVariants({ variant: "secondary", size: "lg" })}
            >
              Create Customer Account
            </Link>
            <Link
              href="/design-system"
              className={buttonVariants({ variant: "outline", size: "lg" })}
            >
              <Sparkles className="h-4 w-4" />
              UI Component Library
            </Link>
          </div>
        </FadeIn>

        <StaggerList className="space-y-1.5">
          {PORTAL_LINKS.map((item) => {
            const Icon = item.icon;
            return (
              <StaggerItem key={item.href}>
                <InteractivePress>
                  <Link
                    href={item.href}
                    className="group flex flex-col gap-3 bg-muted p-4 transition-colors hover:bg-secondary sm:flex-row sm:items-center sm:justify-between sm:p-5"
                  >
                    <div className="flex items-start gap-4">
                      <div className="flex h-10 w-10 shrink-0 items-center justify-center bg-secondary text-foreground transition-colors group-hover:bg-primary group-hover:text-primary-foreground">
                        <Icon className="h-5 w-5" />
                      </div>
                      <div className="space-y-1">
                        <h2 className="text-base font-semibold tracking-[-0.015em] text-foreground">
                          {item.title}
                        </h2>
                        <p className="max-w-xl text-sm leading-relaxed text-muted-foreground">
                          {item.description}
                        </p>
                      </div>
                    </div>
                    <span className="inline-flex shrink-0 items-center gap-1.5 pl-14 text-sm font-medium text-primary sm:pl-0">
                      <span>{item.cta}</span>
                      <ArrowRight className="h-4 w-4 transition-transform duration-150 group-hover:translate-x-1" />
                    </span>
                  </Link>
                </InteractivePress>
              </StaggerItem>
            );
          })}
        </StaggerList>
      </main>
    </div>
  );
}
