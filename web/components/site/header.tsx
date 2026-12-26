"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { Menu, X } from "lucide-react";
import { cn } from "@/lib/cn";
import { buttonClass } from "@/components/ui/button";
import { ACCOUNT_LINKS, TOP_LINKS } from "./nav";
import { NavLink } from "./nav-link";
import { SeroMark, Wordmark } from "./wordmark";
import { ThemeToggle } from "./theme-toggle";
import { usePublik } from "@/components/publik/publik-provider";

/**
 * Site header: fixed 56px bar on the paper surface with a hairline bottom rule.
 * The full-screen sheet opens below 1280px. The theme switch sits beside the main action.
 */
export function SiteHeader() {
  const [sheet, setSheet] = useState(false);
  const pathname = usePathname();

  // Close the sheet on navigation (adjust state during render, no effect).
  const [lastPath, setLastPath] = useState(pathname);
  if (pathname !== lastPath) {
    setLastPath(pathname);
    setSheet(false);
  }

  // Dark pages (the reference /how-it-works) get a black header while the sheet is closed.
  const dark = pathname === "/how-it-works" && !sheet;

  if (pathname === "/ai-vision") return <SubBrandHeader />;

  return (
    <>
      <header
        className={cn(
          "fixed inset-x-0 top-0 z-[100] h-14 border-b backdrop-blur-[12px]",
          dark ? "border-white/15 bg-black text-white" : "border-[var(--c-line)] bg-paper/85",
        )}
        data-tone={dark ? "dark" : "light"}
      >
        <div className="container-page flex h-full items-center justify-between">
          <div className="flex items-center gap-8">
            <Wordmark className={dark ? "text-white!" : undefined} />
            <nav aria-label="Main" className="hidden items-center gap-6 xl:flex">
              {TOP_LINKS.map((l) => (
                <NavLink
                  key={l.href}
                  href={l.href}
                  className={cn(
                    "rounded-[5px] text-label-md transition-opacity duration-150 hover:opacity-60 focus-ring",
                    dark ? "text-white" : "text-ink",
                  )}
                >
                  {l.label}
                </NavLink>
              ))}
            </nav>
          </div>

          <div className="hidden items-center gap-2 xl:flex">
            <NavLink href={ACCOUNT_LINKS.bugReport.href} className={buttonClass("ghost", "sm", dark ? "text-white! hover:bg-white/10!" : undefined)}>
              {ACCOUNT_LINKS.bugReport.label}
            </NavLink>
            <Link
              href={ACCOUNT_LINKS.audience.href}
              className={buttonClass("outline-green", "sm", dark ? "text-white! ring-white/30! hover:bg-white/10!" : undefined)}
            >
              {ACCOUNT_LINKS.audience.label}
            </Link>
            <ThemeToggle className={dark ? "text-white! hover:bg-white/10!" : undefined} />
            <AppButton className={buttonClass("dark", "sm", dark ? "bg-white! text-ink!" : undefined)} />
          </div>

          <div className="flex items-center gap-1 xl:hidden">
            <ThemeToggle className={dark ? "text-white!" : undefined} />
            <button
              type="button"
              className={cn("flex size-10 items-center justify-center rounded-[11px] focus-ring", dark ? "text-white" : "text-ink")}
              aria-label="Open menu"
              aria-expanded={sheet}
              onClick={() => setSheet(true)}
            >
              <Menu className="size-5" strokeWidth={1.5} />
            </button>
          </div>
        </div>
      </header>

      {sheet ? <MobileSheet onClose={() => setSheet(false)} /> : null}
    </>
  );
}

/**
 * The primary button on the right. Local version: "Open the app" (the dashboard). Hosted version: "Sign in with publik"
 * until the person signed in (the sign-in opens in a frame over the page), then "Open the app".
 */
function AppButton({ className }: { className: string }) {
  const p = usePublik();
  if (p.hosted && p.state !== "claimed") {
    return (
      <button
        type="button"
        className={className}
        data-testid="header-sign-in"
        disabled={p.framing}
        onClick={() => void p.signIn()}
      >
        Sign in with publik
      </button>
    );
  }
  return (
    <Link href={ACCOUNT_LINKS.openApp.href} className={className} data-testid="header-open-app">
      {ACCOUNT_LINKS.openApp.label}
    </Link>
  );
}

/** AI Vision has its own sub-brand header (top strip + bar), like the reference page. 100px tall, fixed. */
function SubBrandHeader() {
  return (
    <header className="fixed inset-x-0 top-0 z-[100]">
      <div className="flex h-9 items-center justify-center bg-sky-75 px-4 text-center text-body-sm text-ink">
        AI Vision scores a small public sample of posts.&nbsp;
        <Link href="/how-it-works" className="font-medium text-blue-500 underline underline-offset-[3px] hover:opacity-80">
          Read how the detector works
        </Link>
      </div>
      <div className="border-b border-[var(--c-line)] bg-paper/95 backdrop-blur">
        <div className="container-page flex h-16 items-center justify-between">
          <Link href="/ai-vision" className="flex items-center gap-[10px] rounded-[5px] focus-ring">
            <SeroMark className="h-4" />
            <span className="text-title-lg text-ink">AI Vision</span>
            <span className="text-body-sm text-muted">by sero</span>
          </Link>
          <div className="flex items-center gap-2">
            <Link href="/" className="hidden h-9 items-center rounded-[11px] px-[13px] text-label-md text-ink hover:bg-sand sm:inline-flex focus-ring">
              sero home
            </Link>
            <Link href="/dashboard" className={buttonClass("dark", "sm")}>
              Scan a text
            </Link>
          </div>
        </div>
      </div>
    </header>
  );
}

function MobileSheet({ onClose }: { onClose: () => void }) {
  useEffect(() => {
    const overflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", onKey);
    return () => {
      document.body.style.overflow = overflow;
      document.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  const row = "flex h-14 w-full items-center justify-between border-b border-[var(--c-line)] text-title-lg text-ink";
  return (
    <div className="fixed inset-0 z-[150] overflow-hidden bg-paper animate-overlay-in xl:hidden" role="dialog" aria-modal="true" aria-label="Menu">
      <div className="flex h-full flex-col overflow-y-auto">
        <div className="flex h-14 shrink-0 items-center justify-between border-b border-[var(--c-line)] px-5">
          <Wordmark />
          <div className="flex items-center gap-2">
            <ThemeToggle />
            <AppButton className={buttonClass("dark", "sm")} />
            <button type="button" onClick={onClose} aria-label="Close menu" className="ml-1 flex size-8 items-center justify-center rounded-[11px] focus-ring">
              <X className="size-5" strokeWidth={1.5} />
            </button>
          </div>
        </div>
        <nav className="px-2" aria-label="Main">
          {TOP_LINKS.map((l) => (
            <NavLink key={l.href} href={l.href} className={cn(row, "px-3")}>
              {l.label}
            </NavLink>
          ))}
          <NavLink href={ACCOUNT_LINKS.bugReport.href} className={cn(row, "border-b-0 px-3")}>
            {ACCOUNT_LINKS.bugReport.label}
          </NavLink>
        </nav>
      </div>
    </div>
  );
}

export { SeroMark };
