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

const PAGE_NUM = /^\s*(?:page\s+)?\d{1,3}(?:\s*(?:of|\/)\s*\d{1,3})?\s*$/i;
const TOC_LINE = /^.{1,90}\s+\d{1,3}$/;
const HEADINGISH = /^(?:\d+(?:\.\d+)*\s+\S|(?:table|figure|fig\.|appendix|references?|contents)\b)/i;
const TERMINAL = /[.!?…:]["'”’)\]]*\s*$/;

/** A title whose letters were kerned apart in the PDF ("U N I V E R S I T Y  O F ..."). */
function letterSpaced(line: string): boolean {
  const alpha = line.split(/\s+/).filter((t) => /[a-z]/i.test(t));
  return alpha.length >= 6 && alpha.filter((t) => t.length === 1).length / alpha.length >= 0.5;
}

/**
 * Undo PDF line wrapping before the detector reads the text. pdf.js ends every visual line with a newline, so a
 * paragraph of five sentences arrives as five "sentences" and the document score falls sharply (a 1,500-word report
 * became 181 fragments of 8 to 15 words). Joins wrapped lines back into paragraphs and drops page numbers, running
 * headers and letter-spaced titles; blank lines, headings, table rows and hyphenated words stay intact.
 * The engine has the same rule in litmus_engine/extract.py.
 */
export function reflowExtracted(input: string): string {
  const lines = input.replace(/\r\n/g, "\n").split("\n").map((l) => l.replace(/\u00a0/g, " ").replace(/[ \t]+/g, " ").trim());
  const counts = new Map<string, number>();
  for (const l of lines) if (l && l.length <= 90) counts.set(l, (counts.get(l) ?? 0) + 1);
  const blocks: string[] = [];
  let cur = "";
  let prev = "";
  const flush = () => {
    if (cur.trim()) blocks.push(cur.trim());
    cur = "";
    prev = "";
  };
  for (const line of lines) {
    if (!line) {
      flush();
      continue;
    }
    if (PAGE_NUM.test(line) || letterSpaced(line)) {
      flush();
      continue;
    }
    // a short line repeated across the document is a running header or footer
    if ((counts.get(line) ?? 0) >= 2 && line.length <= 90 && !TERMINAL.test(line) && !HEADINGISH.test(line) && !TOC_LINE.test(line)) {
      flush();
      continue;
    }
    const heading = HEADINGISH.test(line) || (line.length <= 70 && !TERMINAL.test(line) && line === line.toUpperCase() && /[a-z]/i.test(line));
    if (heading) {
      flush();
      blocks.push(line);
      continue;
    }
    if (!cur) {
      cur = line;
    } else if (prev.endsWith("-") && prev.length > 1 && /[a-z]/i.test(prev[prev.length - 2]) && /^[a-z]/.test(line)) {
      cur = cur.slice(0, -1) + line; // a word broken across lines: "commer-\ncial"
    } else {
      cur = cur + " " + line;
    }
    prev = line;
  }
  flush();
  return blocks.join("\n\n");
}

/** Page offsets into the reflowed text, found from each old page's first real line. */
function remapPages(oldText: string, newText: string, pages: { index: number; start: number; end: number }[]) {
  const starts: number[] = [];
  let pos = 0;
  for (const page of pages) {
    const first = (oldText.slice(page.start, page.end).split("\n").map((l) => l.replace(/[ \t]+/g, " ").trim()).find(Boolean)) ?? "";
    let idx = first ? newText.indexOf(first, pos) : -1;
    if (idx < 0) idx = pos;
    starts.push(idx);
    pos = idx;
  }
  return pages.map((page, i) => {
    const a = starts[i];
    let b = i + 1 < pages.length ? starts[i + 1] : newText.length;
    while (b > a && /\s/.test(newText[b - 1])) b -= 1;
    return { index: page.index, start: a, end: b };
  });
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
  const reflowed = reflowExtracted(out);
  return build(reflowed, "pdf", file, remapPages(out, reflowed, pages));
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
