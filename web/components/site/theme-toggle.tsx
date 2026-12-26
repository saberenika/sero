"use client";

import { useEffect, useState } from "react";
import { Moon, Sun } from "lucide-react";
import { cn } from "@/lib/cn";

/**
 * Theme switch (cobalt design system): one attribute on <html> flips every token.
 * Saved choice -> OS preference -> light, applied before first paint in app/layout.tsx.
 * The choice lives in localStorage["theme"].
 */
export function ThemeToggle({ className }: { className?: string }) {
  const [theme, setTheme] = useState<"light" | "dark">("light");
  useEffect(() => {
    setTheme(document.documentElement.dataset.theme === "dark" ? "dark" : "light");
  }, []);
  const next = theme === "dark" ? "light" : "dark";
  const flip = () => {
    document.documentElement.dataset.theme = next;
    try {
      localStorage.setItem("theme", next);
    } catch {
      /* storage blocked: the choice lasts for this page */
    }
    setTheme(next);
  };
  return (
    <button
      type="button"
      onClick={flip}
      aria-label={`switch to ${next} theme`}
      title={`switch to ${next} theme`}
      data-testid="theme-toggle"
      className={cn(
        "inline-flex size-9 items-center justify-center rounded-[11px] text-ink transition-transform active:scale-95 hover:bg-black/5 focus-ring dark:hover:bg-white/10",
        className,
      )}
    >
      {theme === "dark" ? <Sun className="size-[18px]" strokeWidth={1.5} aria-hidden /> : <Moon className="size-[18px]" strokeWidth={1.5} aria-hidden />}
    </button>
  );
}
