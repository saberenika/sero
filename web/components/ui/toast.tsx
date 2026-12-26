"use client";

import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { cn } from "@/lib/cn";

export interface ToastOptions {
  kind?: "error" | "success" | "info";
  message: ReactNode;
  action?: { label: string; onClick: () => void };
  /** ms; 0 keeps it open */
  duration?: number;
}

interface ToastItem extends ToastOptions {
  id: number;
}

const Ctx = createContext<{ toast: (t: ToastOptions) => void }>({ toast: () => {} });

/** Toasts at the top right (340px): cobalt popover, 18px corner, hairline ring, 0.3s spring in, auto-close 5 s. */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);
  const seq = useRef(0);
  const toast = useCallback((t: ToastOptions) => {
    const id = ++seq.current;
    setItems((s) => [...s.slice(-3), { duration: 5000, kind: "info", ...t, id }]);
  }, []);
  const close = useCallback((id: number) => setItems((s) => s.filter((x) => x.id !== id)), []);
  return (
    <Ctx.Provider value={{ toast }}>
      {children}
      <div className="pointer-events-none fixed right-4 top-[64px] z-[300] flex w-[340px] max-w-[calc(100vw-32px)] flex-col gap-2" aria-live="polite">
        {items.map((t) => (
          <ToastCard key={t.id} item={t} onClose={() => close(t.id)} />
        ))}
      </div>
    </Ctx.Provider>
  );
}

function ToastCard({ item, onClose }: { item: ToastItem; onClose: () => void }) {
  useEffect(() => {
    if (!item.duration) return;
    const t = setTimeout(onClose, item.duration);
    return () => clearTimeout(t);
  }, [item.duration, onClose]);
  const Icon = item.kind === "error" ? AlertCircle : item.kind === "success" ? CheckCircle2 : Info;
  return (
    <div
      role={item.kind === "error" ? "alert" : "status"}
      className="pointer-events-auto relative flex min-h-14 items-start gap-3 overflow-hidden rounded-[18px] bg-sand px-4 py-3 text-ink shadow-popover ring-1 ring-inset ring-[var(--c-popup-stroke)] animate-toast-in"
    >
      <Icon
        className={cn(
          "mt-0.5 size-[18px] shrink-0",
          item.kind === "error" ? "text-red-500" : item.kind === "success" ? "text-human-500" : "text-blue-500",
        )}
        strokeWidth={1.5}
      />
      <div className="min-w-0 flex-1 text-body-md leading-[1.5] text-ink">
        {item.message}
        {item.action ? (
          <button
            type="button"
            onClick={() => {
              item.action!.onClick();
              onClose();
            }}
            className="mt-1 block font-medium text-ink underline underline-offset-[3px] hover:opacity-80 focus-ring"
          >
            {item.action.label}
          </button>
        ) : null}
      </div>
      <button type="button" onClick={onClose} aria-label="Close" className="text-muted hover:text-ink focus-ring">
        <X className="size-4" strokeWidth={1.5} />
      </button>
      {item.duration ? (
        <span
          className="absolute bottom-0 left-0 h-[2px] w-full origin-left bg-[var(--c-line)]"
          style={{ animation: `toast-progress ${item.duration}ms linear forwards` }}
        />
      ) : null}
      <style>{`@keyframes toast-progress{from{transform:scaleX(1)}to{transform:scaleX(0)}}`}</style>
    </div>
  );
}

export function useToast() {
  return useContext(Ctx);
}
