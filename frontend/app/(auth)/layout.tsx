import * as React from "react";
import Link from "next/link";

import { FadeIn } from "@/components/motion/motion-primitives";
import { ThemeToggle } from "@/components/theme/theme-toggle";

export default function AuthLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <div className="flex min-h-screen flex-col bg-background">
      <header className="flex h-14 items-center justify-between bg-muted px-4 sm:px-6">
        <Link
          href="/"
          className="text-[15px] font-semibold tracking-[-0.02em] text-foreground"
        >
          Verizon Auctions
        </Link>
        <ThemeToggle variant="menu" />
      </header>

      <div className="flex flex-1 flex-col items-center justify-center px-4 py-10">
        <FadeIn className="w-full max-w-md space-y-6">{children}</FadeIn>
      </div>
    </div>
  );
}
