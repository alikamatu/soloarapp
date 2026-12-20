import type { Metadata, Viewport } from "next";
import * as React from "react";

import { SessionProvider } from "@/components/auth/session-provider";
import { MotionProvider } from "@/components/motion/motion-primitives";
import { ThemeProvider } from "@/components/theme/theme-provider";
import { ToastProvider } from "@/components/ui/toast";
import "@/styles/globals.css";

const THEME_INIT_SCRIPT = `(function(){try{var k="verizon-auction-theme";var t=localStorage.getItem(k);var d=t==="dark"||(t!=="light"&&window.matchMedia("(prefers-color-scheme: dark)").matches);document.documentElement.classList.toggle("dark",d);document.documentElement.style.colorScheme=d?"dark":"light";}catch(e){}})();`;

export const metadata: Metadata = {
  title: {
    default: "Verizon Auction Management Platform",
    template: "%s | Verizon Auction Management Platform",
  },
  description:
    "Centralized platform for daily Verizon auction workbooks, inventory search, bidding, statistical price validation, consolidated exports, and results.",
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#ffffff" },
    { media: "(prefers-color-scheme: dark)", color: "#000000" },
  ],
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en" suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: THEME_INIT_SCRIPT }} />
      </head>
      <body className="min-h-screen bg-background text-foreground">
        <ThemeProvider>
          <MotionProvider>
            <ToastProvider>
              <SessionProvider>{children}</SessionProvider>
            </ToastProvider>
          </MotionProvider>
        </ThemeProvider>
      </body>
    </html>
  );
}
