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

type ViewTransitionDoc = Document & {
  startViewTransition?: (cb: () => void) => { finished: Promise<void> };
};

export function ThemeToggle({ className }: { className?: string }) {
  const theme = useSyncExternalStore(subscribe, snapshot, serverSnapshot);
  const next = theme === "dark" ? "light" : "dark";
  const flip = (e: React.MouseEvent<HTMLButtonElement>) => {
    const root = document.documentElement;
    const apply = () => {
      root.dataset.theme = next;
      try {
        localStorage.setItem("theme", next);
      } catch {
        /* storage blocked: the choice lasts for this page */
      }
    };
    const calm =
      window.matchMedia("(prefers-reduced-motion: reduce)").matches || root.dataset.reduceMotion === "true";
    const start = (document as ViewTransitionDoc).startViewTransition;
    if (calm || typeof start !== "function") {
      // No View Transitions: a brief colour transition on every token-driven surface instead (see globals.css).
      root.classList.add("theme-anim");
      apply();
      window.setTimeout(() => root.classList.remove("theme-anim"), 480);
      return;
    }
    // Smooth switch: the new theme is revealed by a circle that grows from the button that was pressed.
    const r = e.currentTarget.getBoundingClientRect();
    root.style.setProperty("--theme-x", `${Math.round(r.left + r.width / 2)}px`);
    root.style.setProperty("--theme-y", `${Math.round(r.top + r.height / 2)}px`);
    const long = Math.hypot(Math.max(r.left, window.innerWidth - r.left), Math.max(r.top, window.innerHeight - r.top)) + 48;
    root.style.setProperty("--theme-r", `${Math.ceil(long)}px`);
    const transition = start.call(document, apply);
    transition.finished.finally(() => {
      root.style.removeProperty("--theme-x");
      root.style.removeProperty("--theme-y");
      root.style.removeProperty("--theme-r");
    });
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
