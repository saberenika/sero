"use client";

import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

export interface TabItem {
  key: string;
  label: ReactNode;
  icon?: ReactNode;
  /** small dot after the label (unseen result) */
  dot?: boolean;
  disabled?: boolean;
}

/**
 * Tab bar, cobalt switcher recipe: quiet track with a hairline ring, 3.5px padding, 2px gap.
 * The active segment inverts to ink with surface text; inactive segments are transparent.
 */
export function Tabs({
  items,
  value,
  onChange,
  size = "md",
  className,
  ariaLabel,
}: {
  items: TabItem[];
  value: string;
  onChange: (key: string) => void;
  size?: "sm" | "md";
  className?: string;
  ariaLabel?: string;
}) {
  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      className={cn(
        "flex w-full items-stretch gap-[2px] rounded-[11px] bg-sand p-[3.5px] ring-1 ring-inset ring-[var(--c-stroke)]",
        size === "md" ? "h-11" : "h-[40px]",
        className,
      )}
    >
      {items.map((t) => {
        const active = t.key === value;
        return (
          <button
            key={t.key}
            role="tab"
            type="button"
            aria-selected={active}
            disabled={t.disabled}
            onClick={() => onChange(t.key)}
            className={cn(
              "relative flex min-w-0 flex-1 items-center justify-center gap-[6px] rounded-[9px] px-2 transition-[transform,opacity,background-color] duration-150 active:scale-[0.97] focus-ring",
              size === "md" ? "text-label-md" : "text-label-sm",
              active ? "bg-ink font-medium text-white" : "bg-transparent font-normal text-muted hover:text-ink",
              "disabled:cursor-not-allowed disabled:opacity-50",
            )}
          >
            {t.icon ? <span className="flex size-4 shrink-0 items-center justify-center [&_svg]:size-4">{t.icon}</span> : null}
            <span className="truncate">{t.label}</span>
            {t.dot ? <span className="size-1.5 shrink-0 rounded-full bg-blue-500" aria-label="new result" /> : null}
          </button>
        );
      })}
    </div>
  );
}
