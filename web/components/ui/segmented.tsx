"use client";

import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

export interface SegmentItem {
  key: string;
  label: ReactNode;
  icon?: ReactNode;
  badge?: ReactNode;
}

/**
 * Segmented control, cobalt switcher recipe: quiet track with a hairline ring, 3.5px padding, 2px gap.
 * The active segment inverts to ink with surface text. Both variants share the same recipe;
 * "toggle" keeps the shorter 38px controls.
 */
export function Segmented({
  items,
  value,
  onChange,
  variant = "track",
  className,
  ariaLabel,
}: {
  items: SegmentItem[];
  value: string;
  onChange: (key: string) => void;
  variant?: "track" | "toggle";
  className?: string;
  ariaLabel?: string;
}) {
  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      className={cn(
        "flex items-center gap-[2px] rounded-[11px] bg-sand p-[3.5px] ring-1 ring-inset ring-[var(--c-stroke)]",
        variant === "track" ? "h-11" : "h-[40px]",
        className,
      )}
    >
      {items.map((it) => {
        const active = it.key === value;
        return (
          <button
            key={it.key}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => onChange(it.key)}
            className={cn(
              "flex h-full flex-1 items-center justify-center gap-[6px] whitespace-nowrap rounded-[9px] px-3 text-label-md max-sm:gap-1.5 max-sm:px-2 transition-[transform,opacity,background-color] duration-150 active:scale-[0.97] focus-ring",
              active ? "bg-ink font-medium text-white" : "bg-transparent font-normal text-muted hover:text-ink",
            )}
          >
            {it.icon ? <span className={cn("flex [&_svg]:size-4", variant === "track" && "max-sm:hidden")}>{it.icon}</span> : null}
            {it.label}
            {it.badge}
          </button>
        );
      })}
    </div>
  );
}
