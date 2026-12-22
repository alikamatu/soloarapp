import type { MetadataRoute } from "next";

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "WessBids — Wholesale Auction & Bidding Platform",
    short_name: "WessBids",
    description:
      "Precision wholesale auction operations, spreadsheet inventory intake, bulk bidding with statistical price protection, and consolidated exports.",
    start_url: "/",
    display: "standalone",
    background_color: "#ffffff",
    theme_color: "#0071e3",
    icons: [
      {
        src: "/brand/wessbids-mark-192.png",
        sizes: "192x192",
        type: "image/png",
      },
      {
        src: "/brand/wessbids-mark-512.png",
        sizes: "512x512",
        type: "image/png",
      },
      {
        src: "/brand/wessbids-mark.svg",
        sizes: "any",
        type: "image/svg+xml",
      },
    ],
  };
}
