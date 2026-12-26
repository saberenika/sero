import localFont from "next/font/local";

// cobalt design system: one typeface for everything (IBM Plex Mono, SIL OFL 1.1, self-hosted).
// Weights 400, 400 italic and 500 only. Licenses: app/fonts/LICENSE-*.txt.
export const plexMono = localFont({
  src: [
    { path: "./fonts/ibm-plex-mono-latin-400-normal.woff2", weight: "400", style: "normal" },
    { path: "./fonts/ibm-plex-mono-latin-400-italic.woff2", weight: "400", style: "italic" },
    { path: "./fonts/ibm-plex-mono-latin-500-normal.woff2", weight: "500", style: "normal" },
  ],
  variable: "--font-plex",
  display: "swap",
  fallback: ["ui-monospace", "SFMono-Regular", "Menlo", "Consolas", "monospace"],
  adjustFontFallback: false,
});

// Old export names stay so existing imports keep working; every one of them now resolves to IBM Plex Mono.
export const inter = plexMono;
export const jetbrainsMono = plexMono;
