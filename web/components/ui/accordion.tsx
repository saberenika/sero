"use client";

import { useState, type ReactNode } from "react";
import { Plus, Minus } from "lucide-react";
import { cn } from "@/lib/cn";

export interface FaqItem {
  q: string;
  a: ReactNode;
}

/** FAQ list: mono counter, question, 11px-corner control; several items may be open at once. */
export function Accordion({ items, className }: { items: FaqItem[]; className?: string }) {
  const [open, setOpen] = useState<Set<number>>(new Set());
  const toggle = (i: number) =>
    setOpen((s) => {
      const n = new Set(s);
      if (n.has(i)) n.delete(i);
      else n.add(i);
      return n;
    });
  return (
    <ul className={cn("border-t border-[var(--c-line)]", className)}>
      {items.map((it, i) => {
        const isOpen = open.has(i);
        const id = `faq-${i}`;
        return (
          <li key={i} className="border-b border-[var(--c-line)]">
            <button
              type="button"
              aria-expanded={isOpen}
              aria-controls={id}
              onClick={() => toggle(i)}
              className="group flex min-h-[60px] w-full items-center gap-4 py-4 text-left focus-ring"
            >
              <span className="w-7 shrink-0 font-mono text-body-sm text-muted">{String(i + 1).padStart(2, "0")}</span>
              <span className="flex-1 text-title-md font-medium text-ink">{it.q}</span>
              <span className="flex size-7 shrink-0 items-center justify-center rounded-[11px] bg-sand text-ink ring-1 ring-inset ring-[var(--c-stroke)] group-hover:bg-sand-dark">
                {isOpen ? <Minus className="size-4" strokeWidth={1.5} /> : <Plus className="size-4" strokeWidth={1.5} />}
              </span>
            </button>
            <div
              id={id}
              role="region"
              className={cn(
                "grid transition-[grid-template-rows] duration-200 ease-out",
                isOpen ? "grid-rows-[1fr]" : "grid-rows-[0fr]",
              )}
            >
              <div className="overflow-hidden">
                <div className="max-w-[68ch] pb-6 pl-11 pr-8 text-body-lg text-muted">{it.a}</div>
              </div>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
