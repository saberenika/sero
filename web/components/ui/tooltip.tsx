"use client";

import { useId, useState, type ReactNode } from "react";
import { cn } from "@/lib/cn";

/** Hover and focus tooltip: cobalt popover, 18px corner, quiet fill, hairline ring, 6px gap. */
export function Tooltip({
  content,
  children,
  side = "top",
  className,
  width = 260,
}: {
  content: ReactNode;
  children: ReactNode;
  side?: "top" | "bottom";
  className?: string;
  width?: number;
}) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <span
      className={cn("relative inline-flex", className)}
      onMouseEnter={() => setOpen(true)}
      onMouseLeave={() => setOpen(false)}
      onFocus={() => setOpen(true)}
      onBlur={() => setOpen(false)}
      onKeyDown={(e) => e.key === "Escape" && setOpen(false)}
    >
      <span aria-describedby={open ? id : undefined} className="inline-flex">
        {children}
      </span>
      {open ? (
        <span
          role="tooltip"
          id={id}
          style={{ width }}
          className={cn(
            "pointer-events-none absolute left-1/2 z-[120] -translate-x-1/2 rounded-[11px] bg-sand px-3 py-2 text-left text-body-sm font-normal text-ink shadow-popover ring-1 ring-inset ring-[var(--c-popup-stroke)] animate-fade-in",
            side === "top" ? "bottom-full mb-[6px]" : "top-full mt-[6px]",
          )}
        >
          {content}
        </span>
      ) : null}
    </span>
  );
}
