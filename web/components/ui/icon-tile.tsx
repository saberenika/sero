import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

/** Icon tile, cobalt: 38px, 11px corner, quiet fill, hairline ring, 20px outline icon in ink. */
export function IconTile({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <span
      className={cn(
        "flex size-[38px] shrink-0 items-center justify-center rounded-[11px] bg-sand text-ink ring-1 ring-inset ring-[var(--c-stroke)] [&_svg]:size-5",
        className,
      )}
    >
      {children}
    </span>
  );
}
