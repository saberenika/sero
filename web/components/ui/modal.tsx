"use client";

import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import { cn } from "@/lib/cn";

/**
 * Modal, cobalt dialog: 29px corner on the dialog surface, inset 2px stroke + 40px glow,
 * over a 7px blurred veil. Enters with the 0.35s spring (0.8 -> 1, 0.06s delay).
 * Esc and overlay click close it. Under 535px it docks as a bottom sheet.
 */
export function Modal({
  open,
  onClose,
  children,
  className,
  labelledBy,
  showClose = false,
  width = 474,
}: {
  open: boolean;
  onClose: () => void;
  children: ReactNode;
  className?: string;
  labelledBy?: string;
  showClose?: boolean;
  width?: number;
}) {
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const prev = document.activeElement as HTMLElement | null;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      if (e.key === "Tab" && panel.current) {
        const f = panel.current.querySelectorAll<HTMLElement>(
          'a[href],button:not([disabled]),input,textarea,select,[tabindex]:not([tabindex="-1"])',
        );
        if (!f.length) return;
        const first = f[0];
        const last = f[f.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    document.addEventListener("keydown", onKey);
    const overflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    setTimeout(() => panel.current?.querySelector<HTMLElement>("button,a[href]")?.focus(), 0);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.body.style.overflow = overflow;
      prev?.focus?.();
    };
  }, [open, onClose]);

  if (!open || typeof document === "undefined") return null;
  return createPortal(
    <div className="fixed inset-0 z-[200] flex items-end justify-center sm:items-center sm:p-4">
      <div
        className="absolute inset-0 animate-overlay-in backdrop-blur-[7px]"
        style={{ background: "var(--c-backdrop)" }}
        onClick={onClose}
        aria-hidden
      />
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-labelledby={labelledBy}
        style={{ maxWidth: width }}
        className={cn(
          "relative max-h-[92vh] w-full animate-modal-in overflow-y-auto rounded-t-[29px] bg-sand p-[18px] text-ink shadow-modal ring-1 ring-inset ring-[var(--c-popup-stroke)] sm:rounded-[29px] sm:px-[22px] sm:py-[22px]",
          className,
        )}
      >
        {showClose ? (
          <button
            type="button"
            onClick={onClose}
            aria-label="Close"
            className="absolute right-[14px] top-[14px] flex size-8 items-center justify-center rounded-[11px] text-muted hover:bg-sand-dark hover:text-ink focus-ring"
          >
            <X className="size-[18px]" strokeWidth={1.5} />
          </button>
        ) : null}
        {children}
      </div>
    </div>,
    document.body,
  );
}
