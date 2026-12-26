import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

/** Badges, cobalt: 5px corner, 0 5px padding, 11px/500 uppercase. Colour lives in the tint and text. */
export function Badge({
  children,
  variant = "yellow",
  className,
}: {
  children: ReactNode;
  variant?: "yellow" | "green" | "white" | "purple" | "blue" | "gray" | "red";
  className?: string;
}) {
  const v = {
    yellow: "bg-ai-100 text-ai-700",
    green: "bg-human-100 text-human-700",
    white: "bg-transparent text-muted ring-1 ring-inset ring-[var(--c-stroke)]",
    purple: "bg-mixed-100 text-mixed-700",
    blue: "bg-blue-100 text-blue-600",
    gray: "bg-sand text-muted",
    red: "bg-red-100 text-red-500",
  }[variant];
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded-[5px] px-[5px] py-[1px] text-label-xs uppercase leading-[1.86] tracking-[0.06em]",
        v,
        className,
      )}
    >
      {children}
    </span>
  );
}
