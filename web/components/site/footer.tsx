"use client";

import Link from "next/link";
import { BookOpen, Bug, Code2 } from "lucide-react";
import { BUG_REPORT_URL, FOOTER_COLUMNS } from "./nav";
import { NavLink } from "./nav-link";
import { Wordmark } from "./wordmark";
import { isHostedClient } from "@/lib/publik/client";

function FooterColumnBlock({ title, links }: (typeof FOOTER_COLUMNS)[number]) {
  return (
    <div>
      <p className="mb-3 text-label-md text-muted">{title}</p>
      <ul className="flex flex-col gap-2">
        {links.map((l) => (
          <li key={l.label}>
            <NavLink href={l.href} className="rounded-[5px] text-body-md text-ink hover:underline underline-offset-[3px] focus-ring">
              {l.label}
            </NavLink>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Site footer: hairline top rule, quiet columns, and the cobalt design system credit. */
export function SiteFooter() {
  const year = 2026;

  const contact = (
    <div>
      <p className="mb-3 text-label-md text-muted">Report a bug</p>
      <NavLink href={BUG_REPORT_URL} className="rounded-[5px] text-body-md text-ink hover:underline underline-offset-[3px] focus-ring">
        Bug report form
      </NavLink>
      <div className="mt-6 flex items-center gap-2 text-ink">
        <NavLink href={BUG_REPORT_URL} aria-label="Report a bug" className="flex size-9 items-center justify-center rounded-[11px] hover:bg-sand focus-ring">
          <Bug className="size-[18px]" strokeWidth={1.5} />
        </NavLink>
        <Link href="/research" aria-label="Research" className="flex size-9 items-center justify-center rounded-[11px] hover:bg-sand focus-ring">
          <BookOpen className="size-[18px]" strokeWidth={1.5} />
        </Link>
        <Link href="/developers" aria-label="Developers" className="flex size-9 items-center justify-center rounded-[11px] hover:bg-sand focus-ring">
          <Code2 className="size-[18px]" strokeWidth={1.5} />
        </Link>
      </div>
    </div>
  );

  const credit = (
    <p className="text-body-sm text-muted">
      design system after{" "}
      <a href="https://cobalt.tools" target="_blank" rel="noopener noreferrer" className="text-ink underline underline-offset-[3px] hover:opacity-70 focus-ring">
        cobalt
      </a>{" "}
      by the cobalt team (imput). unofficial, unaffiliated.
    </p>
  );

  return (
    <footer className="mt-20 border-t border-[var(--c-line)] py-9 md:py-14">
      <div className="container-page">
        {/* Desktop */}
        <div className="hidden xl:flex xl:items-start">
          <div className="w-[240px] shrink-0">
            <Wordmark size="sm" />
            <p className="mt-3 text-body-sm text-muted">© {year} sero</p>
            <p className="mt-1 text-body-sm text-muted">{isHostedClient() ? "open source, sign in with publik" : "open source, runs locally"}</p>
          </div>
          <div className="grid flex-1 grid-cols-[200px_180px_120px_200px_190px] justify-between">
            {FOOTER_COLUMNS.map((c) => (
              <FooterColumnBlock key={c.title} {...c} />
            ))}
            {contact}
          </div>
        </div>
        <div className="mt-8 hidden xl:block">{credit}</div>

        {/* Mobile and tablet */}
        <div className="flex flex-col gap-10 xl:hidden">
          <div>
            <Wordmark size="sm" />
            <p className="mt-3 text-body-sm text-muted">{isHostedClient() ? "open source, sign in with publik" : "open source, runs locally"}</p>
          </div>
          <div className="grid grid-cols-2 gap-x-6 gap-y-10 md:grid-cols-4">
            {FOOTER_COLUMNS.map((c) => (
              <FooterColumnBlock key={c.title} {...c} />
            ))}
          </div>
          {contact}
          <div className="flex flex-col gap-1">
            <p className="text-body-sm text-muted">© {year} sero</p>
            {credit}
          </div>
        </div>
      </div>
    </footer>
  );
}
