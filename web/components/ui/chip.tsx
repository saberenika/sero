import type { ComponentPropsWithoutRef } from "react";
import { cn } from "@/lib/cn";

export type ChipTone = "ai" | "human" | "mixed" | "neutral";

const tones: Record<ChipTone, string> = {
  ai: "bg-ai-75",
  human: "bg-human-75",
  mixed: "bg-mixed-75",
  neutral: "bg-sand",
};

/** Example chip, cobalt control recipe: 11px corner, hairline ring, quiet fill, hover/active fill values. */
export function Chip({
  tone = "neutral",
  className,
  ...rest
}: { tone?: ChipTone } & ComponentPropsWithoutRef<"button">) {
  return (
    <button
      type="button"
      className={cn(
        "inline-flex h-8 items-center rounded-[11px] px-[13px] text-label-md text-ink ring-1 ring-inset ring-[var(--c-stroke)] transition-transform duration-150 active:scale-[0.97] hover:brightness-[0.97] focus-ring disabled:pointer-events-none disabled:opacity-50",
        tones[tone],
        className,
      )}
      {...rest}
    />
  );
}
