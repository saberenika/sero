"""Text extraction from uploaded files: .txt, .md, .pdf (pypdf), .docx (python-docx).

Returns {"text", "format", "pages" or "paragraphs": [{index, start, end}], "chars", "words", "warnings"}.
Offsets index into the returned text.
"""
import io
import re
from collections import Counter

from . import segment


class ExtractError(Exception):
    def __init__(self, code, message, status=422):
        super().__init__(message)
        self.code, self.message, self.status = code, message, status


TEXT_EXT = {"txt", "md", "markdown", "text"}
SUPPORTED = sorted(TEXT_EXT | {"pdf", "docx"})


def _decode(data):
    for enc in ("utf-8-sig", "utf-16") if data[:2] in (b"\xff\xfe", b"\xfe\xff") else ("utf-8-sig",):
        try:
            return data.decode(enc)
        except UnicodeDecodeError:
            pass
    return data.decode("latin-1")


def _clean(t):
    t = t.replace("\r\n", "\n").replace("\r", "\n").replace("\x00", "")
    t = re.sub(r"[ \t]+\n", "\n", t)
    return re.sub(r"\n{3,}", "\n\n", t).strip()


_PAGE_NUM = re.compile(r"^\s*(?:page\s+)?\d{1,3}(?:\s*(?:of|/)\s*\d{1,3})?\s*$", re.I)
_TOC_LINE = re.compile(r"^.{1,90}\s+\d{1,3}$")
_HEADINGISH = re.compile(
    r"^(?:\d+(?:\.\d+)*\s+\S|(?:table|figure|fig\.|appendix|references?|contents)\b)", re.I)
_TERMINAL = re.compile(r"[.!?…:][\"'”’)\]]*\s*$")


def _letter_spaced(line):
    """True for a titled line whose letters were kerned apart in the PDF ('U N I V E R S I T Y  O F ...')."""
    toks = line.split()
    alpha = [t for t in toks if any(c.isalpha() for c in t)]
    return len(alpha) >= 6 and sum(1 for t in alpha if len(t) == 1) / len(alpha) >= 0.5


def reflow_text(text):
    """Undo PDF line wrapping before the detector reads it.

    PDF text arrives one visual line per line, so a paragraph of five sentences is five newlines and the segmenter
    treats every wrapped line as a sentence and every line as a paragraph: a 1,500-word report became 181
    fragments of 8 to 15 words and the detector's document score fell from about 72% AI to 30%. This joins wrapped
    lines back into paragraphs, drops page numbers, running headers and letter-spaced titles, and leaves real
    paragraph breaks (blank lines), headings, table rows and hyphenated words intact.
    """
    lines = [re.sub(r"[ \t]+", " ", l.replace("\u00a0", " ")).strip() for l in text.replace("\r\n", "\n").split("\n")]
    counts = Counter(l for l in lines if l and len(l) <= 90)
    blocks, cur, prev = [], "", ""

    def flush():
        nonlocal cur, prev
        if cur.strip():
            blocks.append(cur.strip())
        cur, prev = "", ""

    for line in lines:
        if not line:
            flush()
            continue
        if _PAGE_NUM.match(line) or _letter_spaced(line):
            flush()
            continue
        # a short line repeated across the document is a running header/footer
        if (counts[line] >= 2 and len(line) <= 90 and not _TERMINAL.search(line)
                and not _HEADINGISH.match(line) and not _TOC_LINE.match(line)):
            flush()
            continue
        heading = bool(_HEADINGISH.match(line)) or (
            len(line) <= 70 and not _TERMINAL.search(line) and line == line.upper() and any(c.isalpha() for c in line))
        if heading:
            flush()
            blocks.append(line)
            continue
        if not cur:
            cur, prev = line, line
        elif prev.endswith("-") and len(prev) > 1 and prev[-2].isalpha() and line[:1].islower():
            cur = cur[:-1] + line  # a word broken across lines: "commer-\ncial"
            prev = line
        else:
            cur, prev = cur + " " + line, line
    flush()
    return "\n\n".join(b for b in blocks if b.strip())


def _remap_pages(old_text, new_text, pages):
    """Page offsets into the reflowed text, found from each old page's first real line."""
    starts = []
    pos = 0
    for page in pages:
        chunk = old_text[page["start"]:page["end"]]
        first = next((re.sub(r"[ \t]+", " ", l).strip() for l in chunk.split("\n") if l.strip()), "")
        idx = new_text.find(first, pos) if first else -1
        if idx < 0:
            idx = pos
        starts.append(idx)
        pos = idx
    out = []
    for i, page in enumerate(pages):
        a = starts[i]
        b = starts[i + 1] if i + 1 < len(pages) else len(new_text)
        while b > a and new_text[b - 1].isspace():
            b -= 1
        out.append({"index": page["index"], "start": a, "end": b})
    return out


def _kind(filename, content_type):
    ext = (filename or "").rsplit(".", 1)[-1].lower() if "." in (filename or "") else ""
    if ext in TEXT_EXT or ext in ("pdf", "docx"):
        return ext
    ct = (content_type or "").lower()
    if "pdf" in ct:
        return "pdf"
    if "wordprocessingml" in ct:
        return "docx"
    if ct.startswith("text/"):
        return "txt"
    return ext or "unknown"


def _blocks(text, kind, extra=None):
    out = {"text": text, "format": kind, "chars": len(text), "words": len(segment.words(text))}
    out.update(extra or {})
    return out


def extract(data: bytes, filename: str = "", content_type: str = ""):
    kind = _kind(filename, content_type)
    if kind not in SUPPORTED:
        raise ExtractError("unsupported_file_type", f"Supported file types: {', '.join(SUPPORTED)}.", 415)
    warnings = []
    if kind in TEXT_EXT:
        text = _clean(_decode(data))
        paras = [{"index": p.paragraph, "start": p.start, "end": p.end} for p in segment.paragraphs(text)]
        res = _blocks(text, "md" if kind in ("md", "markdown") else "txt", {"paragraphs": paras})
    elif kind == "pdf":
        try:
            from pypdf import PdfReader
            reader = PdfReader(io.BytesIO(data))
            if reader.is_encrypted:
                try:
                    reader.decrypt("")
                except Exception:
                    raise ExtractError("extraction_failed", "The PDF is encrypted.")
            parts, pages, pos = [], [], 0
            for i, page in enumerate(reader.pages):
                t = _clean(page.extract_text() or "")
                if parts:
                    pos += 2  # the "\n\n" between pages
                pages.append({"index": i, "start": pos, "end": pos + len(t)})
                parts.append(t)
                pos += len(t)
            text = "\n\n".join(parts)
            reflowed = reflow_text(text)
            pages = _remap_pages(text, reflowed, pages)
            text = reflowed
        except ExtractError:
            raise
        except Exception as e:
            raise ExtractError("extraction_failed", f"Could not read the PDF ({type(e).__name__}).")
        if not text.strip():
            warnings.append("no_text_layer")  # scanned PDF: no OCR in this version
        res = _blocks(text, "pdf", {"pages": pages})
    else:  # docx
        try:
            import docx
            d = docx.Document(io.BytesIO(data))
            items = [p.text for p in d.paragraphs]
            for table in d.tables:
                for row in table.rows:
                    items.append(" | ".join(c.text for c in row.cells))
        except Exception as e:
            raise ExtractError("extraction_failed", f"Could not read the DOCX file ({type(e).__name__}).")
        paras, parts, pos = [], [], 0
        for t in items:
            t = t.strip()
            if not t:
                continue
            if parts:
                pos += 2
            paras.append({"index": len(paras), "start": pos, "end": pos + len(t)})
            parts.append(t)
            pos += len(t)
        text = "\n\n".join(parts)
        res = _blocks(text, "docx", {"paragraphs": paras})
    if not res["text"].strip():
        msg = "No text found in the file."
        if kind == "pdf":
            msg += " Scanned PDFs need OCR, which this version does not do."
        raise ExtractError("empty_document", msg)
    res["warnings"] = warnings
    return res
