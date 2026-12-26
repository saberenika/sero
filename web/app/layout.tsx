import type { Metadata, Viewport } from "next";
import "./globals.css";
import { plexMono } from "./fonts";
import { ToastProvider } from "@/components/ui/toast";
import { PublikProvider } from "@/components/publik/publik-provider";
import { isHosted } from "@/lib/publik/hosted";

export const metadata: Metadata = {
  title: {
    default: "sero: ai text detector and humanizer",
    template: "%s | sero",
  },
  description: isHosted()
    ? "sero tells you if a text is human, ai or a mix, sentence by sentence, and rewrites ai writing so it reads like a person. open source. sign in with publik to use it."
    : "sero tells you if a text is human, ai or a mix, sentence by sentence, and rewrites ai writing so it reads like a person. open source, and it runs on your own computer.",
  icons: { icon: "/icon.svg" },
};

export const viewport: Viewport = {
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#ffffff" },
    { media: "(prefers-color-scheme: dark)", color: "#000000" },
  ],
};

// Theme before first paint: saved choice, then the OS preference, then light (cobalt rule).
const THEME_SCRIPT = `(function(){try{var s=localStorage.getItem("theme");var d=window.matchMedia("(prefers-color-scheme: dark)").matches;document.documentElement.dataset.theme=(s==="light"||s==="dark")?s:(d?"dark":"light");}catch(e){document.documentElement.dataset.theme="light";}})();`;

// The hosted flag and the address of publik's embed.js (not secrets) go to the browser; the app token never does.
const PUBLIK_EMBED_JS = `${(process.env.PUBLIK_ORIGIN || "https://publikhq.com").replace(/\/+$/, "")}/embed.js`;

export default function RootLayout({ children }: { children: React.ReactNode }) {
  const hosted = isHosted();
  return (
    <html lang="en" className={plexMono.variable} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: THEME_SCRIPT }} />
      </head>
      <body className="min-h-screen bg-paper font-sans text-ink antialiased">
        <PublikProvider hosted={hosted} embedScript={hosted ? PUBLIK_EMBED_JS : ""}>
          <ToastProvider>{children}</ToastProvider>
        </PublikProvider>
      </body>
    </html>
  );
}
