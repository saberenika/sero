"use client";

import { useEffect, useRef, useState } from "react";
import { cn } from "@/lib/cn";

/**
 * Progress bar at the top of the document while a scan runs.
 *
 * A self-hosted engine reports real progress from its scan job (fraction done, seconds left), so the bar follows
 * the model itself and the label shows the estimate. The hosted version answers in one request and sends no
 * progress, so there the bar is an ESTIMATE from the word count, fitted to measured scan times (about 4-5 s for
 * 160 words, 11 s for 500 words, at most about 20 s): it moves quickly at first, reaches about 85% at the expected
 * time, then creeps toward 95% if the scan takes longer. When the answer arrives it fills to 100% and fades out.
 */
export function expectedSeconds(words: number): number {
  return Math.min(20, 3 + 0.016 * Math.max(0, words));
}

/** Estimated share done (0-0.95) after `t` seconds of a scan expected to take `expected` seconds. */
export function estimatedProgress(t: number, expected: number): number {
  if (t <= 0) return 0;
  const k = 1.9 / expected; // 1 - e^-1.9 = 0.85 at t = expected
  const main = 0.9 * (1 - Math.exp(-k * t));
  const late = t > expected ? 0.05 * (1 - Math.exp(-(t - expected) / (2 * expected))) : 0;
  return Math.min(0.95, main + late);
}

/** Real progress of a running scan, as the engine reports it. */
export type ScanProgressSignal = { fraction: number; etaSeconds: number | null };

/** Seconds left in words a person can read: "about 4 min left", "about 40 s left", "almost done". */
export function etaLabel(seconds: number | null | undefined): string {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds)) return "";
  const s = Math.max(0, seconds);
  if (s <= 15) return "almost done";
  if (s < 60) return `about ${Math.max(5, Math.round(s / 5) * 5)} s left`;
  return `about ${Math.max(1, Math.round(s / 60))} min left`;
}

interface View {
  share: number;
  done: boolean;
  fading: boolean;
}

export function ScanProgress({
  running,
  words,
  progress,
  className,
}: {
  running: boolean;
  words: number;
  /** real progress from the scan job; absent in the hosted version */
  progress?: ScanProgressSignal | null;
  className?: string;
}) {
  const [view, setView] = useState<View | null>(null);
  const run = useRef<{ start: number; end: number | null } | null>(null);
  const live = useRef<ScanProgressSignal | null | undefined>(progress);
  useEffect(() => {
    live.current = progress;
  }, [progress]);

  useEffect(() => {
    if (running) {
      if (!run.current || run.current.end !== null) run.current = { start: Date.now(), end: null };
    } else if (run.current && run.current.end === null) {
      run.current = { ...run.current, end: Date.now() };
    } else {
      return;
    }
    const expected = expectedSeconds(words);
    let raf = 0;
    const tick = () => {
      const r = run.current;
      if (!r) return;
      const t = Date.now();
      const end = r.end;
      if (end !== null && t - end >= FADE_MS) {
        setView(null);
        return;
      }
      const done = end !== null;
      const real = live.current;
      const share = done
        ? 1
        : real && real.fraction > 0
          ? Math.min(0.99, real.fraction)
          : estimatedProgress((t - r.start) / 1000, expected);
      setView({ share, done, fading: end !== null && t - end > 250 });
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [running, words]);

  if (!view) return null;
  const pct = Math.round(view.share * 100);
  const real = progress && progress.fraction > 0 ? progress : null;
  const eta = !view.done && real ? etaLabel(real.etaSeconds) : "";
  return (
    <div
      className={cn("no-print sticky top-0 z-10 bg-white/95 backdrop-blur-sm transition-opacity duration-500", view.fading && "opacity-0", className)}
      data-testid="scan-progress"
    >
      <div className="mx-auto w-full max-w-[720px] px-6 pb-3 pt-4 sm:px-8">
        <div className="mb-2 flex items-center justify-between text-[13px]">
          <span className="text-muted">{view.done ? "Detection done" : `Detecting AI in ${words.toLocaleString("en-US")} words`}</span>
          <span className="font-medium tabular-nums text-ink">
            {pct}%{eta ? ` · ${eta}` : ""}
          </span>
        </div>
        <div
          className="h-1.5 w-full overflow-hidden rounded-full bg-gray-75"
          role="progressbar"
          aria-label={real ? "AI detection progress" : "AI detection progress (estimate)"}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={pct}
        >
          <div className="h-full rounded-full bg-ai-500 transition-[width] duration-700 ease-out" style={{ width: `${view.share * 100}%` }} />
        </div>
      </div>
    </div>
  );
}

const FADE_MS = 800;
