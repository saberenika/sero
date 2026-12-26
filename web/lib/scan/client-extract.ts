// Browser-side text extraction for PDF and plain-text files (lib/scan/engine.ts falls back to this first).
//
// Why: the hosted page runs on Vercel, where a function request body may be at most 4.5 MB. A PDF above that never
// reaches the sero proxy (Vercel answers 413 FUNCTION_PAYLOAD_TOO_LARGE). Reading the text in the browser with pdf.js
// keeps the file off the network entirely; the engine only ever sees the extracted text (max 60,000 characters).
// Scanned PDFs have no text layer, so pdf.js returns nothing: the caller falls back to the engine for small files and
// reports "No text found" for large ones.

import type { ExtractResult } from "./types";

const MIN_CHARS = 250;
const MIN_WORDS = 40;
/** Stay under Vercel's 4.5 MB request body limit with room for the multipart envelope. */
export const HOSTED_UPLOAD_LIMIT_BYTES = 4_000_000;

export function canExtractInBrowser(file: File): boolean {
  const name = file.name.toLowerCase();
  return (
    file.type === "application/pdf" ||
    name.endsWith(".pdf") ||
    file.type.startsWith("text/") ||
    /\.(txt|md|markdown)$/.test(name)
  );
}

function build(text: string, format: string, file: File, pages?: { index: number; start: number; end: number }[]): ExtractResult {
  const clean = text.replace(/\r\n/g, "\n").replace(/[ \t]+\n/g, "\n").replace(/\n{3,}/g, "\n\n").trim();
  const words = clean.split(/\s+/).filter(Boolean).length;
  return {
    text: clean,
    format,
    chars: clean.length,
    words,
    ...(pages ? { pages } : {}),
    warnings: [],
    filename: file.name,
    bytes: file.size,
    meets_min_length: clean.length >= MIN_CHARS && words >= MIN_WORDS,
  };
}

async function extractPdf(file: File): Promise<ExtractResult | null> {
  const pdfjs = await import("pdfjs-dist");
  pdfjs.GlobalWorkerOptions.workerSrc = "/pdf.worker.min.mjs";
  const data = new Uint8Array(await file.arrayBuffer());
  const doc = await pdfjs.getDocument({ data, useSystemFonts: true }).promise;
  const pages: { index: number; start: number; end: number }[] = [];
  let out = "";
  try {
    for (let i = 1; i <= doc.numPages; i++) {
      const page = await doc.getPage(i);
      const content = await page.getTextContent();
      let pageText = "";
      let endsWithSpace = true;
      for (const item of content.items as Array<{ str?: string; hasEOL?: boolean }>) {
        if (typeof item.str !== "string") continue;
        const piece = item.str;
        if (piece) {
          // pdf.js can split one line into items with no space between them ("cobalt" + "best way"): put a space back
          // when neither side has one and the previous item does not end like a break ("-", "/").
          const startsPunct = /^[,.;:!?)\]}"'’%]/.test(piece);
          if (!endsWithSpace && !/^\s/.test(piece) && !startsPunct && !/[-–—/]$/.test(pageText)) pageText += " ";
          pageText += piece;
          endsWithSpace = /\s$/.test(piece);
        }
        if (item.hasEOL) {
          pageText += "\n";
          endsWithSpace = true;
        }
      }
      pageText = pageText.replace(/[ \t]+\n/g, "\n").replace(/\n{3,}/g, "\n\n").trim();
      if (!pageText) continue;
      if (out) out += "\n\n";
      const start = out.length;
      out += pageText;
      pages.push({ index: pages.length, start, end: out.length });
    }
  } finally {
    // Release the worker's document (present at runtime; the v6 type omits it).
    const d = doc as unknown as { destroy?: () => Promise<void> };
    await d.destroy?.().catch(() => undefined);
  }
  if (!out.trim()) return null;
  return build(out, "pdf", file, pages);
}

/**
 * Extract text in the browser. Returns null when the file has no text this way (a scanned PDF, an empty text file);
 * throws when the format is readable in the browser but parsing failed (encrypted or broken file).
 */
export async function extractInBrowser(file: File): Promise<ExtractResult | null> {
  const name = file.name.toLowerCase();
  if (file.type === "application/pdf" || name.endsWith(".pdf")) return extractPdf(file);
  if (file.type.startsWith("text/") || /\.(txt|md|markdown)$/.test(name)) {
    const text = await file.text();
    if (!text.trim()) return null;
    const format = /\.(md|markdown)$/.test(name) ? "md" : "txt";
    return build(text, format, file);
  }
  return null;
}
