import Link from "next/link";
import { ArrowRight } from "lucide-react";
import { HostedText } from "@/components/publik/publik-provider";

/**
 * Announcement bar under the header. Cobalt: quiet surface, hairline rule, one blue signal.
 * Show it on the home page and the main product pages.
 */
export function AnnouncementBar({
  message = (
    <>
      meet <span className="font-medium">sero 0.1</span>, <HostedText local="the open AI detector that runs locally" hosted="the open AI detector" />
    </>
  ),
  linkLabel = "see the results",
  href = "/research",
}: {
  message?: React.ReactNode;
  linkLabel?: string;
  href?: string;
}) {
  return (
    <div className="border-b border-[var(--c-line)] bg-sand px-4 py-2.5">
      <div className="mx-auto flex max-w-[1280px] flex-wrap items-center justify-center gap-x-3 gap-y-1 text-center">
        <span className="hidden rounded-[5px] bg-ink px-1.5 py-px text-label-xs uppercase tracking-[0.06em] text-white sm:inline-flex">new</span>
        <p className="text-body-sm text-ink">{message}</p>
        <Link
          href={href}
          className="group inline-flex items-center gap-1 rounded-[5px] text-label-md text-blue-500 underline underline-offset-[3px] hover:opacity-80 focus-ring"
        >
          {linkLabel}
          <ArrowRight className="size-4 transition-transform group-hover:translate-x-0.5" strokeWidth={1.5} aria-hidden />
        </Link>
      </div>
    </div>
  );
}
