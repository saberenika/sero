"use client";

import { useSyncExternalStore } from "react";
import { Moon, Sun } from "lucide-react";
import { cn } from "@/lib/cn";

/**
 * Theme switch (cobalt design system): one attribute on <html> flips every token.
 * Saved choice -> OS preference -> light, applied before first paint in app/layout.tsx.
 * The choice lives in localStorage["theme"]. The current theme is read from the attribute itself
 * (useSyncExternalStore), so a change made anywhere on the page updates every switch.
 */
function subscribe(onChange: () => void) {
  const mo = new MutationObserver(onChange);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  window.addEventListener("storage", onChange);
  return () => {
    mo.disconnect();
    window.removeEventListener("storage", onChange);
  };
}
const snapshot = () => (document.documentElement.dataset.theme === "dark" ? "dark" : "light");
const serverSnapshot = () => "light";

export function ThemeToggle({ className }: { className?: string }) {
  const theme = useSyncExternalStore(subscribe, snapshot, serverSnapshot);
  const next = theme === "dark" ? "light" : "dark";
  const flip = () => {
    document.documentElement.dataset.theme = next;
    try {
      localStorage.setItem("theme", next);
    } catch {
      /* storage blocked: the choice lasts for this page */
    }
  };
  return (
    <button
      type="button"
      onClick={flip}
      aria-label={`switch to ${next} theme`}
      title={`switch to ${next} theme`}
      data-testid="theme-toggle"
      className={cn(
        "inline-flex size-9 items-center justify-center rounded-[11px] text-ink transition-[transform] duration-150 active:scale-95 hover:bg-sand-dark focus-ring",
        className,
      )}
    >
      {theme === "dark" ? <Sun className="size-[18px]" strokeWidth={1.5} aria-hidden /> : <Moon className="size-[18px]" strokeWidth={1.5} aria-hidden />}
    </button>
  );
}
