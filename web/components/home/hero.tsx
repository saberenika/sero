import { ScannerCard } from "@/components/scan/scanner-card";
import { BENCH } from "@/lib/site-pages/benchmark";
import { isHosted } from "@/lib/publik/hosted";

const STATS = [
  { value: BENCH.auroc, label: "benchmark AUROC" },
  { value: "11K+", label: "texts tested" },
  { value: "<1%", label: "false alarms at high confidence" },
];

/** Home hero: headline, subtitle, stats; scanner card on the right. */
export function HomeHero() {
  return (
    <section className="container-page">
      <div className="flex flex-col gap-8 pb-14 pt-10 sm:pt-14 lg:min-h-[620px] lg:flex-row lg:items-center lg:justify-between lg:gap-12 lg:pb-16 lg:pt-20">
        <div className="max-w-[600px] lg:self-center">
          <p className="mb-5 text-label-xs uppercase tracking-[0.08em] text-muted">open ai text detector + humanizer</p>
          <h1 className="text-hero text-ink">
            <span className="block">the open ai detector</span>
            <span className="mt-1 block text-muted">that shows its work.</span>
          </h1>
          <p className="mt-6 max-w-[560px] text-body-md text-muted">
            sero finds text written by ChatGPT, Claude, Gemini and other models, explains each sentence, and checks sources and{" "}
            {isHosted() ? "writing quality." : "writing quality on your own computer."}
          </p>
          <dl className="mt-8 hidden items-stretch border-t border-[var(--c-line)] pt-5 sm:flex">
            {STATS.map((s, i) => (
              <div key={s.label} className={i ? "border-l border-[var(--c-line)] pl-5 pr-8" : "pr-8"}>
                <dt className="sr-only">{s.label}</dt>
                <dd className="text-title-xl text-ink">{s.value}</dd>
                <dd className="mt-0.5 text-body-sm text-muted">{s.label}</dd>
              </div>
            ))}
          </dl>
          <p className="mt-3 hidden text-[11px] leading-4 text-muted sm:block">
            &lt;1%: on our benchmark, not held out. the thresholds were set on the same texts.
          </p>
        </div>
        <ScannerCard className="lg:w-[540px] xl:w-[560px] 3xl:w-[600px] lg:shrink-0" />
      </div>
    </section>
  );
}
