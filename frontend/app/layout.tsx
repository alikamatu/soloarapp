import type { Metadata, Viewport } from "next";
import * as React from "react";

import { SessionProvider } from "@/components/auth/session-provider";
import { MotionProvider } from "@/components/motion/motion-primitives";
import { ThemeProvider } from "@/components/theme/theme-provider";
import { ToastProvider } from "@/components/ui/toast";
import "@/styles/globals.css";

const THEME_INIT_SCRIPT = `(function(){try{var k="verizon-auction-theme";var t=localStorage.getItem(k);var d=t==="dark"||(t!=="light"&&window.matchMedia("(prefers-color-scheme: dark)").matches);document.documentElement.classList.toggle("dark",d);document.documentElement.style.colorScheme=d?"dark":"light";}catch(e){}})();`;

export const metadata: Metadata = {
  metadataBase: new URL(
    process.env.NEXT_PUBLIC_APP_URL || "http://localhost:3000",
  ),
  applicationName: "WessBids",
  title: {
    default: "WessBids — Wholesale Auction & Bidding Platform",
    template: "%s | WessBids",
  },
  description:
    "WessBids centralizes daily wholesale auction workbooks, inventory intake, bulk bidding with deterministic statistical price protection, consolidated exports, and winner reconciliation.",
  icons: {
    icon: [
      { url: "/icon.svg", type: "image/svg+xml" },
      { url: "/favicon.ico", sizes: "any" },
      { url: "/favicon-32x32.png", sizes: "32x32", type: "image/png" },
      { url: "/favicon-16x16.png", sizes: "16x16", type: "image/png" },
    ],
    shortcut: [{ url: "/favicon.ico" }],
    apple: [{ url: "/apple-icon.png", sizes: "180x180", type: "image/png" }],
  },
  openGraph: {
    title: "WessBids — Wholesale Auction & Bidding Platform",
    description:
      "Precision wholesale bidding, spreadsheet inventory management, statistical price protection, and consolidated auction exports.",
    siteName: "WessBids",
    type: "website",
    images: [
      {
        url: "/brand/wessbids-og.png",
        width: 1200,
        height: 630,
        alt: "WessBids — Wholesale Auction & Bidding Platform",
      },
    ],
  },
  twitter: {
    card: "summary_large_image",
    title: "WessBids — Wholesale Auction & Bidding Platform",
    description:
      "Precision wholesale bidding, spreadsheet inventory management, and statistical price protection.",
    images: ["/brand/wessbids-og.png"],
  },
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
