// Browser-side client for the sero engine. Every call goes through the
// Next.js proxy at /api/engine/<path> (never to the engine port directly).

import { handlePublikError, isHostedClient, requireSignIn, SIGN_IN_MESSAGE } from "@/lib/publik/client";
import { HOSTED_UPLOAD_LIMIT_BYTES, canExtractInBrowser, extractInBrowser } from "./client-extract";
import {
  EngineError,
  type DetectResult,
  type EngineHealth,
  type ExampleText,
  type ExtractResult,
} from "./types";

export const ENGINE_BASE = "/api/engine";

/**
 * Hosted version: an action (any method but GET and HEAD) needs a person who signed in with publik. When the
 * person has not signed in, the sign-in frame opens first and the action goes on after it. Local version: no-op.
 */
export async function gateAction(method: string): Promise<void> {
  if (!isHostedClient() || method === "GET" || method === "HEAD") return;
  if (!(await requireSignIn())) throw new EngineError(401, "sign_in_required", SIGN_IN_MESSAGE);
}

/** The one place where an engine error reaches the publik layer (402 "Get a plan", 401 sign-in). */
export function reportEngineError(status: number, err: { code?: string; message?: string } | null | undefined, method: string) {
  handlePublikError(status, err?.code, err?.message, method !== "GET" && method !== "HEAD");
}

async function parse<T>(res: Response, method = "GET"): Promise<T> {
  const ct = res.headers.get("content-type") || "";
  const body = ct.includes("application/json") ? await res.json().catch(() => null) : null;
  if (!res.ok) {
    const err = body?.error;
    reportEngineError(res.status, err, method);
    // Vercel answers 413 with plain text (FUNCTION_PAYLOAD_TOO_LARGE) before the sero proxy runs: a file above the
    // 4.5 MB request limit. Say so in words a person can act on.
    if (res.status === 413 && !err) {
      throw new EngineError(
        413,
        "file_too_large",
        "This file is too large to upload through this page (the limit is about 4.5 MB). Browsers read PDFs and text files directly, so a PDF still fails only if it could not be read here.",
      );
    }
    throw new EngineError(
      res.status,
      err?.code || "http_" + res.status,
      err?.message || `The engine answered with HTTP ${res.status}.`,
      err?.details,
    );
  }
  return body as T;
}

/** Generic JSON call: engineFetch("source-check/plagiarism", { method: "POST", json: {...} }) */
export async function engineFetch<T = unknown>(
  path: string,
  init: { method?: string; json?: unknown; body?: BodyInit; signal?: AbortSignal; headers?: HeadersInit } = {},
): Promise<T> {
  const headers = new Headers(init.headers);
  let body = init.body;
  if (init.json !== undefined) {
    headers.set("content-type", "application/json");
    body = JSON.stringify(init.json);
  }
  const method = init.method || (body ? "POST" : "GET");
  await gateAction(method);
  let res: Response;
  try {
    res = await fetch(`${ENGINE_BASE}/${path.replace(/^\/+/, "")}`, {
      method,
      headers,
      body,
      signal: init.signal,
    });
  } catch (e) {
    if ((e as Error).name === "AbortError") throw e;
    throw new EngineError(0, "network_error", "sero could not reach the server. Check your connection and try again.");
  }
  return parse<T>(res, method);
}

// A self-hosted engine sits behind a tunnel that cuts a request off after 100 s (Cloudflare 524) and the web
// proxy after 300 s. A scan of a long text on a small host takes minutes, so every scan is submitted as a job
// and polled: every request stays short, the scan itself does not. The job also reports how far it is and how
// long it expects to need. The hosted version keeps its single publik request.
const JOB_POLL_MS = 2000;

/** Real progress of a running scan, as the engine reports it. */
export type ScanProgress = { fraction: number; etaSeconds: number | null; elapsedSeconds: number };

type JobProgress = { fraction: number; elapsed_seconds: number; eta_seconds: number | null };

type JobStatus = {
  status: "running" | "done" | "error";
  progress?: JobProgress | null;
  result?: DetectResult;
  error?: { code?: string; message?: string; details?: Record<string, unknown> };
};

function sleep(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) {
      reject(new DOMException("Aborted", "AbortError"));
      return;
    }
    const onAbort = () => {
      clearTimeout(timer);
      reject(new DOMException("Aborted", "AbortError"));
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", onAbort);
      resolve();
    }, ms);
    signal?.addEventListener("abort", onAbort, { once: true });
  });
}

export async function detect(
  text: string,
  signal?: AbortSignal,
  onProgress?: (p: ScanProgress) => void,
): Promise<DetectResult> {
  if (isHostedClient()) {
    return engineFetch<DetectResult>("detect", { method: "POST", json: { text }, signal });
  }
  const { job_id } = await engineFetch<{ job_id: string }>("detect/jobs", { method: "POST", json: { text }, signal });
  onProgress?.({ fraction: 0, etaSeconds: null, elapsedSeconds: 0 });
  for (;;) {
    await sleep(JOB_POLL_MS, signal);
    const s = await engineFetch<JobStatus>(`detect/jobs/${encodeURIComponent(job_id)}`, { signal });
    if (s.progress) {
      onProgress?.({
        fraction: s.progress.fraction,
        etaSeconds: s.progress.eta_seconds,
        elapsedSeconds: s.progress.elapsed_seconds,
      });
    }
    if (s.status === "done" && s.result) {
      onProgress?.({ fraction: 1, etaSeconds: 0, elapsedSeconds: s.progress?.elapsed_seconds ?? 0 });
      return s.result;
    }
    if (s.status === "error") {
      const code = s.error?.code || "scan_failed";
      const status = code === "text_too_short" ? 422 : code === "text_too_long" ? 413 : 502;
      throw new EngineError(status, code, s.error?.message || "The scan failed. Try again in a minute.", s.error?.details);
    }
  }
}

export async function extract(file: File, signal?: AbortSignal): Promise<ExtractResult> {
  // PDFs and plain text are read in the browser first: files above Vercel's 4.5 MB request limit never pass through
  // the hosted proxy, and smaller ones skip the upload. Files the browser cannot read (DOCX) go to the engine.
  if (canExtractInBrowser(file)) {
    let local: ExtractResult | null = null;
    let localError: unknown = null;
    try {
      local = await extractInBrowser(file);
    } catch (e) {
      localError = e;
    }
    if (local && local.text.trim()) return local;
    if (file.size > HOSTED_UPLOAD_LIMIT_BYTES) {
      if (localError) throw new EngineError(413, "extraction_failed", "sero could not read this file in the browser.");
      throw new EngineError(
        413,
        "empty_document",
        "No text found in this file. Scanned PDFs without a text layer are not supported.",
      );
    }
    // Small file the browser got nothing from: let the engine try (it may read a text layer pdf.js misses).
  }
  const fd = new FormData();
  fd.append("file", file, file.name);
  return engineFetch<ExtractResult>("extract", { method: "POST", body: fd, signal });
}

export async function examples(): Promise<ExampleText[]> {
  const r = await engineFetch<{ examples: ExampleText[] } | ExampleText[]>("examples");
  return Array.isArray(r) ? r : r.examples;
}

export function health(): Promise<EngineHealth> {
  return engineFetch<EngineHealth>("health");
}

let featureCache: { at: number; keys: Set<string> } | null = null;

/** Keys of the feature routers that the engine has loaded (cached for 15 s). */
export async function loadedFeatures(force = false): Promise<Set<string>> {
  if (!force && featureCache && Date.now() - featureCache.at < 15_000) return featureCache.keys;
  try {
    const h = await health();
    const keys = new Set((h.features?.loaded || []).map((f) => (typeof f === "string" ? f : f.key)));
    featureCache = { at: Date.now(), keys };
    return keys;
  } catch {
    return new Set();
  }
}

/** Human message for an engine error code. */
export function errorMessage(e: unknown): string {
  if (e instanceof EngineError) {
    switch (e.code) {
      case "text_too_short":
        return "Please enter at least 250 characters and 40 words to scan.";
      case "text_too_long":
        // The humanizer has its own limit in words; the scan limit is in characters.
        return typeof e.details?.max_words === "number"
          ? `This text is too long for the humanizer. The limit is ${e.details.max_words.toLocaleString("en-US")} words.`
          : "This text is too long. The limit is 60,000 characters per scan.";
      case "unsupported_file_type":
        return "This file type is not supported. Use .txt, .md, .pdf or .docx.";
      case "file_too_large":
        return e.message && !/^The engine answered/.test(e.message) ? e.message : "This file is too large to upload.";
      case "empty_document":
        return "No text found in this file. Scanned PDFs without a text layer are not supported.";
      case "extraction_failed":
        return "sero could not read this file.";
      case "engine_unreachable":
        return isHostedClient() ? e.message : "The detection engine is not running. Start it with engine/run.sh.";
      case "model_unavailable":
        return "The detection model could not be loaded.";
      default:
        return e.message;
    }
  }
  return (e as Error)?.message || "Something went wrong.";
}
