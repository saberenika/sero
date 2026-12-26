"use client";

import { useMemo, useState } from "react";
import { ArrowRight, ChevronDown, ChevronUp, Wand2 } from "lucide-react";
import { cn } from "@/lib/cn";
import { HUMANIZER_MAX_WORDS, humanizerParts, humanizerWords } from "@/lib/scan/humanizer-parts";
import { engineStep, mockEnabled, mockStep, startRun, useHumanizerRun } from "@/lib/scan/humanizer-run";
import type { DocClass } from "@/lib/scan/types";
import { HumanizePanel } from "./humanize-panel";

export interface HumanizeTarget {
  text: string;
  scanId?: string;
  originalScan?: { ai_probability: number; class: DocClass };
}

/**
 * Start the live humanizer run of a scanned text. The button below the AI rating and the dock over the document
 * both call it, so both control the same run (one run at a time, lib/scan/humanizer-run.ts).
 */
export function startHumanize({ text, scanId, originalScan }: HumanizeTarget) {
  startRun({ original: text, scanId, originalScan, stepFn: mockEnabled() ? mockStep : engineStep });
}

/** Said before a run of a long text starts. */
function partsLine(parts: number): string {
  return `this long text runs in ${parts} parts, so it uses more publik credit.`;
}

/**
 * Quiet blue ring pulse (cobalt: blue only signals focus, progress or a ready action; no gold glows).
 * Three 2 s pulses, then the static ring of hz-glow. The pulse stops after the first hover.
 */
function usePulse() {
  const [calm, setCalm] = useState(false);
  return {
    className: cn("hz-glow", !calm && "animate-hz-pulse motion-reduce:animate-none"),
    onMouseEnter: () => setCalm(true),
  };
}

/**
 * "humanize this text": shown right below the AI rating when the result is AI or mixed.
 * The button starts a live humanizer run (lib/scan/humanizer-run.ts, docs/humanizer-steps.md): one engine step
 * per request (POST humanizer/step), each new version shows in the document pane. While the run exists, the live
 * panel replaces the button. At the end, "Scan this version" gives the selected version a normal scan at /scan.
 * `scanId` links that new scan to the one it came from.
 */
export function HumanizeButton(props: HumanizeTarget) {
  const run = useHumanizerRun();
  const pulse = usePulse();
  const parts = useMemo(() => humanizerParts(props.text), [props.text]);
  if (run && run.original === props.text) return <HumanizePanel run={run} />;

  if (parts === null) {
    const words = humanizerWords(props.text);
    return (
      <p className="rounded-[11px] bg-sand px-4 py-3 text-body-md text-ink ring-1 ring-inset ring-[var(--c-stroke)]" data-testid="humanize-too-long">
        <span className="font-medium">this text is too long to humanize.</span> the humanizer takes up to{" "}
        {HUMANIZER_MAX_WORDS.toLocaleString("en-US")} words at a time, and this text has {words.toLocaleString("en-US")} with no place
        to cut it. scan one part of it, then humanize that part.
      </p>
    );
  }

  return (
    <div>
      <button
        type="button"
        data-testid="humanize-button"
        onClick={() => startHumanize(props)}
        onMouseEnter={pulse.onMouseEnter}
        className={cn(
          "inline-flex h-10 items-center justify-center gap-[6px] whitespace-nowrap rounded-[11px] bg-ink px-[15px] text-button text-white transition-[transform,opacity] duration-150 hover:opacity-85 active:scale-[0.98] focus-ring",
          pulse.className,
        )}
      >
        <Wand2 className="size-[18px]" strokeWidth={1.5} aria-hidden />
        humanize this text
      </button>
      {parts > 1 ? (
        <p className="mt-2 text-body-sm text-muted" data-testid="humanize-parts-note">
          {partsLine(parts)}
        </p>
      ) : null}
    </div>
  );
}

const DOCK_LINE: Record<"ai" | "mixed", string> = {
  ai: "we found AI writing in this text. rewrite it to read like you.",
  mixed: "parts of this text read as AI. rewrite them to read like you.",
};

/**
 * The humanize dock at the top of the document pane (result-view.tsx). It slides down and takes its own space
 * (the text moves down). The chevron collapses it to a slim tab. Pressing it starts the same run as the button.
 */
export function HumanizeDock({ cls, onStart, ...target }: HumanizeTarget & { cls: "ai" | "mixed"; onStart?: () => void }) {
  const [collapsed, setCollapsed] = useState(false);
  // The wrapper clips while it slides open; after that the glow may spill over the padding.
  const [opened, setOpened] = useState(false);
  const pulse = usePulse();
  const parts = useMemo(() => humanizerParts(target.text), [target.text]);
  const start = () => {
    startHumanize(target);
    onStart?.();
  };
  // Too long for the humanizer: the panel says so below the AI rating (HumanizeButton).
  if (parts === null) return null;

  return (
    <div
      className="no-print grid shrink-0 animate-dock-open"
      data-testid="humanize-dock"
      data-collapsed={collapsed || undefined}
      onAnimationEnd={(e) => {
        if (e.target === e.currentTarget) setOpened(true);
      }}
    >
      <div className={cn("min-h-0", !opened && "overflow-hidden")}>
        <div className="mx-auto w-full max-w-[720px] px-6 pb-1 pt-4 sm:px-8 sm:pt-5">
          {collapsed ? (
            <div className="inline-flex animate-dock-in items-center gap-1 rounded-[11px] bg-sand p-1 ring-1 ring-inset ring-[var(--c-stroke)] hz-glow">
              <button
                type="button"
                data-testid="humanize-dock-start"
                onClick={start}
                className="inline-flex h-8 items-center gap-[6px] rounded-[9px] px-[10px] text-label-md text-ink hover:bg-sand-dark focus-ring"
              >
                <Wand2 className="size-4" strokeWidth={1.5} aria-hidden />
                humanize this text
              </button>
              <button
                type="button"
                aria-label="Show the humanize dock"
                aria-expanded={false}
                onClick={() => setCollapsed(false)}
                className="flex size-8 items-center justify-center rounded-[9px] text-muted hover:bg-sand-dark hover:text-ink focus-ring"
              >
                <ChevronDown className="size-4" aria-hidden />
              </button>
            </div>
          ) : (
            <div className="animate-dock-in pb-2">
              <div
                onMouseEnter={pulse.onMouseEnter}
                style={{ ["--hz-scale" as string]: "1.012" }}
                className={cn("flex items-center gap-2 rounded-[18px] bg-sand p-2 ring-1 ring-inset ring-[var(--c-stroke)] sm:gap-3 sm:p-3", pulse.className)}
              >
                <button
                  type="button"
                  data-testid="humanize-dock-start"
                  onClick={start}
                  className="group flex min-w-0 flex-1 items-center gap-3 rounded-[11px] p-1 text-left focus-ring sm:gap-4"
                >
                  <span className="flex size-11 shrink-0 items-center justify-center rounded-[11px] bg-ink text-white sm:size-12">
                    <Wand2 className="size-5" strokeWidth={1.5} aria-hidden />
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block text-title-lg text-ink">humanize this text</span>
                    <span className="mt-0.5 block text-body-sm text-muted">{DOCK_LINE[cls]}</span>
                    {parts > 1 ? <span className="block text-body-sm text-muted">{partsLine(parts)}</span> : null}
                  </span>
                  <span className="hidden h-9 shrink-0 items-center gap-[6px] rounded-[11px] bg-ink px-[13px] text-button text-white group-hover:opacity-85 md:inline-flex">
                    start <ArrowRight className="size-4" strokeWidth={1.5} aria-hidden />
                  </span>
                </button>
                <button
                  type="button"
                  aria-label="Hide the humanize dock"
                  aria-expanded
                  onClick={() => setCollapsed(true)}
                  className="flex size-9 shrink-0 items-center justify-center self-start rounded-[11px] text-muted hover:bg-sand-dark hover:text-ink focus-ring"
                >
                  <ChevronUp className="size-5" strokeWidth={1.5} aria-hidden />
                </button>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
