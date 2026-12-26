"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { BarChart3, BookOpen, Code2, FolderOpen, HelpCircle, MessageSquare, MoreHorizontal, Plus, Settings, Sparkles, Mail } from "lucide-react";
import { SeroMark } from "@/components/site/wordmark";
import { cn } from "@/lib/cn";
import { useDashboard } from "./context";
import { BUG_REPORT_URL } from "@/components/site/nav";

function RailItem({ href, label, icon, active, onClick, tid, hint }: { href?: string; label: string; icon: ReactNode; active?: boolean; onClick?: () => void; tid?: string; hint?: string }) {
  const inner = (
    <>
      <span
        className={cn(
          "relative flex size-10 items-center justify-center rounded-[11px] transition-colors",
          active ? "bg-ink text-white" : "text-muted group-hover:bg-sand group-hover:text-ink",
        )}
      >
        {icon}
      </span>
      <span className={cn("text-label-xs leading-4", active ? "font-medium text-ink" : "text-muted group-hover:text-ink")}>{label}</span>
    </>
  );
  const cls = "group flex w-[72px] flex-col items-center gap-1 pb-2 pt-1 text-center rounded-[11px] focus-ring";
  return href ? (
    <Link href={href} className={cls} data-testid={tid} aria-current={active ? "page" : undefined} onClick={onClick} title={hint}>
      {inner}
    </Link>
  ) : (
    <button type="button" className={cls} data-testid={tid} onClick={onClick} aria-expanded={undefined}>
      {inner}
    </button>
  );
}

const MORE: { href: string; label: string; text: string; icon: ReactNode }[] = [
  { href: "/dashboard/settings/usage", label: "usage", text: "words and scans this month", icon: <BarChart3 className="size-4" /> },
  { href: "/developers", label: "api", text: "call the detector from code", icon: <Code2 className="size-4" /> },
  { href: "/how-it-works", label: "how it works", text: "see the detector at work", icon: <BookOpen className="size-4" /> },
  { href: "/faq", label: "help center", text: "questions and answers", icon: <HelpCircle className="size-4" /> },
  { href: BUG_REPORT_URL, label: "report a bug", text: "opens the bug report form", icon: <Mail className="size-4" /> },
];

export function Sidebar() {
  const path = usePathname();
  const { railOpen, setRailOpen } = useDashboard();
  const [more, setMore] = useState(false);
  const moreRef = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (!more) return;
    const off = (e: MouseEvent) => !moreRef.current?.contains(e.target as Node) && setMore(false);
    document.addEventListener("mousedown", off);
    return () => document.removeEventListener("mousedown", off);
  }, [more]);

  const isNew = path === "/dashboard";
  const isScans = path.startsWith("/dashboard/scans");
  const isSettings = path.startsWith("/dashboard/settings");
  // On a narrow screen the rail opens over the page and folds again after a choice; on desktop it stays.
  const close = () => typeof window !== "undefined" && window.innerWidth < 640 && setRailOpen(false);

  return (
    <>
      {railOpen && <div className="fixed inset-0 z-30 bg-black/20 sm:hidden" onClick={() => setRailOpen(false)} aria-hidden />}
      <aside
        data-testid="sidebar"
        aria-hidden={!railOpen}
        inert={!railOpen}
        className={cn(
          "z-40 h-svh shrink-0 overflow-hidden bg-paper shadow-[inset_-1px_0_0_0_var(--c-line)] transition-[width] duration-300 ease-in-out",
          "max-sm:fixed max-sm:left-0 max-sm:top-0 max-sm:bg-paper sm:sticky sm:top-0",
          railOpen ? "w-[72px]" : "w-0",
        )}
      >
        <div className="flex h-full w-[72px] flex-col items-center gap-1 overflow-y-auto py-1 scrollbar-none sm:gap-2">
          <Link href="/" aria-label="sero home" className="flex h-14 w-[72px] items-center justify-center">
            <span className="flex rounded-[11px] p-2.5 transition-colors hover:bg-sand">
              <SeroMark className="h-4" />
            </span>
          </Link>
          <div className="flex w-[60px] flex-col items-center gap-1 rounded-[18px] bg-sand px-[2px] py-3 ring-1 ring-inset ring-[var(--c-stroke)] sm:gap-2">
            <Link href="/dashboard" data-testid="sidebar-new-scan-button" onClick={close} className="group flex w-[72px] flex-col items-center gap-2 py-2 text-center rounded-[11px] focus-ring">
              <span className={cn("flex size-9 items-center justify-center rounded-[11px] transition-[transform] active:scale-95", isNew ? "bg-ink text-white" : "bg-ink text-white")}>
                <Plus className="size-4" strokeWidth={1.75} />
              </span>
              <span className={cn("text-label-xs leading-4 text-ink", isNew ? "font-medium" : "")}>new scan</span>
            </Link>
            <Link href="/expert-feedback" data-testid="sidebar-custom-scan-button" className="group flex w-[72px] flex-col items-center gap-2 py-2 text-center rounded-[11px] focus-ring">
              <span className="flex size-9 items-center justify-center rounded-[11px] bg-paper text-ink ring-1 ring-inset ring-[var(--c-line)] transition-colors group-hover:bg-sand-dark">
                <Sparkles className="size-4" strokeWidth={1.5} />
              </span>
              <span className="w-min text-label-xs leading-4 text-ink">custom review</span>
            </Link>
          </div>
          <nav aria-label="Navigation sidebar" className="flex w-full flex-1 flex-col">
            <ul className="flex flex-1 flex-col items-center gap-1 sm:gap-2">
              <li>
                <RailItem href="/dashboard/scans" label="scans" tid="sidebar-scans-button" icon={<FolderOpen className="size-5" strokeWidth={1.5} />} active={isScans} onClick={close} />
              </li>
              <li className="relative" ref={moreRef}>
                <RailItem label="more" tid="sidebar-more-button" icon={<MoreHorizontal className="size-5" strokeWidth={1.5} />} onClick={() => setMore((v) => !v)} />
                {more && (
                  <div role="menu" className="fixed left-[76px] z-50 mt-[-64px] w-[260px] rounded-[18px] bg-sand p-2 shadow-popover ring-1 ring-inset ring-[var(--c-popup-stroke)]">
                    {MORE.map((m) => (
                      <Link key={m.href} href={m.href} role="menuitem" onClick={() => setMore(false)} className="flex items-start gap-3 rounded-[11px] px-3 py-2 hover:bg-sand-dark focus-ring">
                        <span className="mt-0.5 text-muted">{m.icon}</span>
                        <span>
                          <span className="block text-label-md text-ink">{m.label}</span>
                          <span className="block text-body-sm text-muted">{m.text}</span>
                        </span>
                      </Link>
                    ))}
                  </div>
                )}
              </li>
              <li className="sm:mt-auto">
                <RailItem href={BUG_REPORT_URL} label="report a bug" hint="opens the bug report form" tid="sidebar-feedback-button" icon={<MessageSquare className="size-5" strokeWidth={1.5} />} />
              </li>
              <li className="sm:mb-4">
                <RailItem href="/dashboard/settings/account" label="settings" tid="sidebar-settings-button" icon={<Settings className="size-5" strokeWidth={1.5} />} active={isSettings} onClick={close} />
              </li>
            </ul>
          </nav>
        </div>
      </aside>
    </>
  );
}
