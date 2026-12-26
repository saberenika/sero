import type { ComponentPropsWithoutRef, ReactNode } from "react";
import { cn } from "@/lib/cn";

/** Card, cobalt: 18px corner, quiet surface, 1px inset hairline ring, no shadow. */
export function Card({ className, ...rest }: ComponentPropsWithoutRef<"div">) {
  return (
    <div
      className={cn("rounded-[18px] bg-paper ring-1 ring-inset ring-[var(--c-stroke)]", className)}
      {...rest}
    />
  );
}

/** Feature card: media area on the dotted canvas, then a footer with title and one line. */
export function FeatureCard({
  media,
  title,
  text,
  className,
  mediaClassName,
}: {
  media: ReactNode;
  title: ReactNode;
  text: ReactNode;
  className?: string;
  mediaClassName?: string;
}) {
  return (
    <div className={cn("flex flex-col overflow-hidden rounded-[18px] bg-paper ring-1 ring-inset ring-[var(--c-stroke)]", className)}>
      <div className={cn("dot-grid relative h-[220px] overflow-hidden", mediaClassName)}>{media}</div>
      <div className="border-t border-[var(--c-line)] p-5">
        <h3 className="text-title-md text-ink">{title}</h3>
        <p className="mt-1 text-body-md text-muted">{text}</p>
      </div>
    </div>
  );
}
