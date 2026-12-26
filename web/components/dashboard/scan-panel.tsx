"use client";

import { Check, Loader2 } from "lucide-react";
import { DetectorRingIcon, FeedbackPenIcon, PlagiarismDocIcon } from "@/components/scan/icons";
import { cn } from "@/lib/cn";
import { fmtNum } from "@/lib/dashboard/format";
import type { RunProgress } from "@/lib/dashboard/scans";
import { FEATURE_LABELS, type FeatureKey } from "@/lib/dashboard/types";
import { useDashboard } from "./context";
import { HostedText } from "@/components/publik/publik-provider";
import { etaLabel } from "@/components/scan/scan-progress";

const CARDS: { key: FeatureKey; sub: React.ReactNode; icon: React.ReactNode; title?: string }[] = [
  { key: "ai", sub: "in-depth ai analysis", icon: <DetectorRingIcon className="size-7" /> },
  { key: "plagiarism", sub: "check for copied content", icon: <PlagiarismDocIcon className="size-7" /> },
  // The dashboard runs one reviewer (DEFAULT_REVIEWER in lib/dashboard/scans.ts): the card names it.
  { key: "feedback", title: "expert feedback (college essay)", sub: <HostedText local="scores from a local AI reviewer" hosted="scores from an AI reviewer" />, icon: <FeedbackPenIcon className="size-7" /> },
];

export interface PanelProps {
  selected: FeatureKey[];
  onToggle: (k: FeatureKey) => void;
  available: Record<FeatureKey, boolean> | null;
  words: number;
  scanning: boolean;
  progress: Partial<Record<FeatureKey, RunProgress>>;
  error: string | null;
  onScan: () => void;
  batchLabel?: string | null;
}

export function ScanPanel({ selected, onToggle, available, words, scanning, progress, error, onScan, batchLabel }: PanelProps) {
  const { summary, profile } = useDash();
  const n = selected.length;
  const ai = progress.ai;
  const aiPct = scanning && ai?.state === "running" && ai.fraction !== undefined ? Math.round(ai.fraction * 100) : null;
  const aiEta = scanning && ai?.state === "running" ? etaLabel(ai.etaSeconds) : "";
  const greeting = profile.firstName ? `welcome back, ${profile.firstName}.` : "welcome back.";
  return (
    <div className="relative flex h-full min-h-0 w-full flex-col bg-paper">
      <div className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden">
        <div className="flex flex-col items-center px-6 pb-6 pt-7 text-center">
          <h1 className="text-headline text-ink">{greeting}</h1>
          <p className="mt-1 max-w-[30ch] text-body-sm text-muted">add your text, tick the checks you want and press scan.</p>
        </div>
        <div className="grid grid-cols-1 gap-3 px-5 pb-4" role="group" aria-label="Scan types">
          {CARDS.map((c) => {
            const on = selected.includes(c.key);
            const off = available ? !available[c.key] : false;
            const st = progress[c.key];
            return (
              <button
                key={c.key}
                type="button"
                role="checkbox"
                aria-checked={on}
                data-testid={`scan-option-${c.key}`}
                disabled={scanning}
                onClick={() => onToggle(c.key)}
                className={cn(
                  "relative flex w-full items-center justify-between gap-3 rounded-[18px] bg-paper px-4 py-3 text-left ring-1 ring-inset transition-[transform,background-color] duration-150 active:scale-[0.99] hover:bg-sand focus-ring",
                  on ? "ring-[var(--c-ink)]" : "ring-[var(--c-stroke)]",
                )}
              >
                <span className="flex min-w-0 items-center gap-3">
                  <span className="flex size-10 shrink-0 items-center justify-center rounded-[11px] bg-sand ring-1 ring-inset ring-[var(--c-stroke)]">{c.icon}</span>
                  <span className="min-w-0">
                    <span className="block text-title-md text-ink">{c.title ?? FEATURE_LABELS[c.key]}</span>
                    <span className="block truncate text-body-sm text-muted">
                      {st?.state === "running"
                        ? `scanning…${st.fraction !== undefined ? ` ${Math.round(st.fraction * 100)}%` : ""}${etaLabel(st.etaSeconds) ? ` · ${etaLabel(st.etaSeconds)}` : ""}`
                        : st?.state === "done" ? "done" : st?.state === "unavailable" ? "engine package not loaded" : st?.state === "error" ? "failed" : off ? "engine package not loaded" : c.sub}
                    </span>
                    {st?.state === "running" && st.fraction !== undefined && (
                      <span
                        className="mt-2 block h-[3px] w-full max-w-[170px] overflow-hidden rounded-full bg-sand"
                        role="progressbar"
                        aria-label={`${c.title ?? FEATURE_LABELS[c.key]} progress`}
                        aria-valuemin={0}
                        aria-valuemax={100}
                        aria-valuenow={Math.round(st.fraction * 100)}
                      >
                        <span
                          className="block h-full rounded-full bg-ink transition-[width] duration-700 ease-out"
                          style={{ width: `${Math.max(2, Math.round(st.fraction * 100))}%` }}
                        />
                      </span>
                    )}
                  </span>
                </span>
                <span
                  className={cn(
                    "flex size-[18px] shrink-0 items-center justify-center rounded-[5px] transition-colors",
                    on ? "bg-ink text-white" : "ring-1 ring-inset ring-[var(--c-input)]",
                  )}
                >
                  {st?.state === "running" ? <Loader2 className="size-3.5 animate-spin" /> : on && <Check className="size-3" strokeWidth={2.5} />}
                </span>
              </button>
            );
          })}
        </div>
      </div>
      <div className="sticky bottom-0 w-full shrink-0 border-t border-[var(--c-line)] bg-paper/90 px-5 py-4 backdrop-blur-[8px]">
        <div className="flex w-full flex-col items-center gap-2">
          {error && (
            <p role="alert" data-testid="scan-error" className="w-full rounded-[11px] bg-red-50 px-3 py-2 text-body-sm text-red-500 ring-1 ring-inset ring-red-100">
              {error}
            </p>
          )}
          {scanning && aiPct !== null && (
            <div className="w-full" data-testid="scan-footer-progress">
              <div
                className="h-[3px] w-full overflow-hidden rounded-full bg-sand"
                role="progressbar"
                aria-label="AI scan progress"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={aiPct}
              >
                <div className="h-full rounded-full bg-ink transition-[width] duration-700 ease-out" style={{ width: `${Math.max(2, aiPct)}%` }} />
              </div>
              <p className="mt-1 text-center text-body-sm tabular-nums text-muted">
                {aiPct}%{aiEta ? ` · ${aiEta}` : ""}
              </p>
            </div>
          )}
          <button
            type="button"
            data-testid="scan-button"
            onClick={onScan}
            disabled={scanning}
            className="flex h-11 w-full items-center justify-between rounded-[11px] bg-ink px-4 text-button text-white transition-[transform,opacity] duration-150 hover:opacity-85 active:scale-[0.99] focus-ring disabled:cursor-wait disabled:opacity-70"
          >
            {scanning ? (batchLabel ?? (aiPct !== null ? `scanning… ${aiPct}%` : "scanning…")) : "scan"}
            {scanning ? <Loader2 className="size-[18px] animate-spin" /> : <ArrowRight />}
          </button>
          <div className="flex items-center gap-1 text-body-sm text-muted" data-testid="scan-count-line">
            <span className="text-ink">
              {n} {n === 1 ? "scan" : "scans"}
            </span>
            ·<span>{fmtNum(words)} words</span>
          </div>
          <p className="text-body-sm text-muted" data-testid="words-scanned-month">
            {fmtNum(summary.wordsUsed)} words scanned this month
          </p>
        </div>
      </div>
    </div>
  );
}

function ArrowRight() {
  return (
    <svg viewBox="0 0 24 24" className="size-[18px]" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden>
      <path d="M4 12h16m-6-6 6 6-6 6" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

function useDash() {
  const d = useDashboard();
  return { summary: d.summary, profile: d.summary.profile };
}
