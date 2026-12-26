import type { ReactNode } from "react";
import { Accordion, type FaqItem } from "@/components/ui/accordion";

/** FAQBlock (shared): title and lead on the left, accordion on the right. */
export function FaqBlock({
  title = "FAQ",
  lead = "Answers about sero, the detector behind it, and its limits.",
  items,
  big = true,
}: {
  title?: ReactNode;
  lead?: ReactNode;
  items: FaqItem[];
  big?: boolean;
}) {
  return (
    <section className="container-page py-16 md:py-20">
      <div className="grid grid-cols-1 gap-8 lg:grid-cols-12">
        <div className="lg:col-span-5">
          <h2
            className={
              big
                ? "text-[36px] font-[510] leading-[36px] tracking-[-1.5px] text-strong md:text-[48px] md:leading-[48px]"
                : "text-headline text-ink md:text-display"
            }
          >
            {title}
          </h2>
          <p className="mt-6 max-w-[440px] text-body-md text-muted">{lead}</p>
        </div>
        <div className="lg:col-span-7">
          <Accordion items={items} />
        </div>
      </div>
    </section>
  );
}
