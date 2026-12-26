import Link from "next/link";
import { cn } from "@/lib/cn";

/**
 * sero mark: a prompt chevron and a cursor underscore in a 24 x 16 box, drawn in currentColor.
 * Sharp corners, one weight, no rounding. Own design, in the spirit of the cobalt design system
 * (cobalt's double chevron is imput's mark and is not used here; see the credit in the footer).
 */
export function SeroMark({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 16" className={cn("h-4 w-auto", className)} fill="none" aria-hidden>
      <path d="M2.5 2.25 8.75 8l-6.25 5.75" stroke="currentColor" strokeWidth="2.4" strokeLinecap="square" strokeLinejoin="miter" />
      <rect x="11.5" y="11.6" width="10" height="2.4" fill="currentColor" />
    </svg>
  );
}

/** Wordmark: mark + lowercase "sero". `size` = rendered height of the text line. */
export function Wordmark({
  className,
  href = "/",
  size = "md",
}: {
  className?: string;
  href?: string | null;
  size?: "sm" | "md";
}) {
  const inner = (
    <span className={cn("inline-flex items-center gap-[10px] text-ink", className)}>
      <SeroMark className={size === "sm" ? "h-[13px]" : "h-4"} />
      <span className={cn("font-medium tracking-[-0.5px]", size === "sm" ? "text-[16px] leading-5" : "text-[19px] leading-6")}>
        sero
      </span>
    </span>
  );
  if (href === null) return inner;
  return (
    <Link href={href} aria-label="sero home" className="inline-flex rounded-[5px] focus-ring">
      {inner}
    </Link>
  );
}
