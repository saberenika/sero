import Link from "next/link";
import type { ReactNode } from "react";
import { ArrowRight } from "lucide-react";
import { cn } from "@/lib/cn";

/** Text link with a trailing arrow; the arrow moves 2px right on hover. Underlined so it never relies on colour. */
export function TextLink({
  href,
  children,
  className,
  tone = "ink",
  external,
}: {
  href: string;
  children: ReactNode;
  className?: string;
  tone?: "ink" | "green" | "blue";
  external?: boolean;
}) {
  const toneClass = tone === "green" ? "text-human-700" : tone === "blue" ? "text-blue-500" : "text-ink";
  const cls = cn(
    "group inline-flex items-center gap-1 text-label-md underline decoration-[var(--c-line)] underline-offset-[3px] hover:decoration-current focus-ring rounded-[5px]",
    toneClass,
    className,
  );
  const inner = (
    <>
      {children}
      <ArrowRight className="ml-1 size-[16px] transition-transform duration-200 group-hover:translate-x-0.5" strokeWidth={1.5} aria-hidden />
    </>
  );
  return external ? (
    <a href={href} className={cls} target="_blank" rel="noreferrer">
      {inner}
    </a>
  ) : (
    <Link href={href} className={cls}>
      {inner}
    </Link>
  );
}
