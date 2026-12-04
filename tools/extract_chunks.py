"""Extract the SFS document collection into chunks for the Rust indexer (docs/CHUNK_FORMAT.md).

Every chunk keeps: file path, page / sheet / slide, and the text. Tables are rendered as
pipe rows so exact values (material numbers, lengths, rpm) survive for BM25 and the LLM.

Usage:  pip install pymupdf python-docx openpyxl python-pptx
        python tools/extract_chunks.py --docs data/sfs_docs --out data/chunks.jsonl
        cargo run --bin indexer -- data/chunks.jsonl   (see the indexer for its arguments)
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Iterator


SUPPORTED = {".pdf", ".docx", ".xlsx", ".xlsm", ".pptx", ".txt", ".srt", ".md"}


@dataclass
class Chunk:
    chunk_id: str
    doc: str          # path relative to the docs root
    locator: str      # "p. 2", "sheet Prices rows 1-40", "slide 3"
    page: int | None
    text: str


def _clean(text: str) -> str:
    text = text.replace("\u00ad", "")              # soft hyphens
    text = re.sub(r"[ \t]+", " ", text)
    text = re.sub(r"\n{3,}", "\n\n", text)
    return text.strip()


def _table_to_rows(rows: list[list]) -> str:
    out = []
    for row in rows:
        cells = ["" if c is None else str(c).replace("\n", " ").strip() for c in row]
        if any(cells):
            out.append("| " + " | ".join(cells) + " |")
    return "\n".join(out)


# ---------------------------------------------------------------- parsers
def parse_pdf(path: Path) -> Iterator[tuple[str, int | None, str]]:
    import pymupdf

    with pymupdf.open(path) as pdf:
        for i, page in enumerate(pdf, start=1):
            parts = [page.get_text("text")]
            try:  # tables keep row/column structure, which plain text loses
                for tab in page.find_tables().tables:
                    rows = tab.extract()
                    if rows:
                        parts.append("[TABLE]\n" + _table_to_rows(rows))
            except Exception:
                pass
            text = _clean("\n".join(parts))
            if text:
                yield f"p. {i}", i, text


def parse_docx(path: Path) -> Iterator[tuple[str, int | None, str]]:
    import docx

    d = docx.Document(str(path))
    parts = [p.text for p in d.paragraphs if p.text.strip()]
    for t in d.tables:
        parts.append("[TABLE]\n" + _table_to_rows([[c.text for c in r.cells] for r in t.rows]))
    text = _clean("\n".join(parts))
    if text:
        yield "document", None, text


def parse_xlsx(path: Path, rows_per_chunk: int = 40) -> Iterator[tuple[str, int | None, str]]:
    import openpyxl

    wb = openpyxl.load_workbook(path, read_only=True, data_only=True)
    for ws in wb.worksheets:
        rows = [list(r) for r in ws.iter_rows(values_only=True)]
        rows = [r for r in rows if any(c not in (None, "") for c in r)]
        if not rows:
            continue
        header = rows[0]
        for start in range(1, max(len(rows), 2), rows_per_chunk):
            block = [header] + rows[start:start + rows_per_chunk]
            end = min(start + rows_per_chunk, len(rows))
            yield f"sheet '{ws.title}' rows {start + 1}-{end}", None, _table_to_rows(block)
    wb.close()


def parse_pptx(path: Path) -> Iterator[tuple[str, int | None, str]]:
    from pptx import Presentation

    for i, slide in enumerate(Presentation(str(path)).slides, start=1):
        parts = []
        for shape in slide.shapes:
            if shape.has_text_frame:
                parts.append(shape.text_frame.text)
            if getattr(shape, "has_table", False) and shape.has_table:
                parts.append(_table_to_rows([[c.text for c in r.cells] for r in shape.table.rows]))
        text = _clean("\n".join(parts))
        if text:
            yield f"slide {i}", i, text


def parse_text(path: Path) -> Iterator[tuple[str, int | None, str]]:
    raw = path.read_text(encoding="utf-8", errors="ignore")
    if path.suffix == ".srt":  # drop cue numbers and timestamps
        raw = re.sub(r"^\d+\s*$|^\d\d:\d\d:\d\d,\d+ --> .*$", "", raw, flags=re.M)
    text = _clean(raw)
    if text:
        yield "transcript", None, text


PARSERS = {
    ".pdf": parse_pdf, ".docx": parse_docx, ".xlsx": parse_xlsx, ".xlsm": parse_xlsx,
    ".pptx": parse_pptx, ".txt": parse_text, ".srt": parse_text, ".md": parse_text,
}


# ---------------------------------------------------------------- chunking
def split_long(text: str, max_chars: int, overlap: int = 200) -> list[str]:
    if len(text) <= max_chars:
        return [text]
    pieces, start = [], 0
    while start < len(text):
        end = min(start + max_chars, len(text))
        cut = text.rfind("\n", start + max_chars // 2, end) if end < len(text) else end
        end = cut if cut > start else end
        pieces.append(text[start:end].strip())
        if end >= len(text):
            break
        start = max(end - overlap, start + 1)
    return [p for p in pieces if p]


def iter_chunks(docs_dir: Path, max_chars: int) -> Iterator[Chunk]:
    files = sorted(p for p in docs_dir.rglob("*") if p.is_file() and p.suffix.lower() in SUPPORTED)
    for n, path in enumerate(files, start=1):
        rel = str(path.relative_to(docs_dir))
        print(f"[{n}/{len(files)}] {rel}", file=sys.stderr)
        try:
            for locator, page, text in PARSERS[path.suffix.lower()](path):
                # Prefix the file name: product names in titles are strong retrieval signals
                for k, piece in enumerate(split_long(text, max_chars)):
                    cid = hashlib.sha1(f"{rel}|{locator}|{k}".encode()).hexdigest()[:12]
                    yield Chunk(cid, rel, locator, page, f"[{path.stem} — {locator}]\n{piece}")
        except Exception as exc:  # one broken file must not stop the run
            print(f"  ! skipped {rel}: {exc}", file=sys.stderr)


def _version(name: str) -> str:
    m = re.search(r"\bV\d+(?:\.\d+)+", name)
    return m.group(0) if m else ""


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--docs", type=Path, default=Path("data/sfs_docs"))
    ap.add_argument("--out", type=Path, default=Path("data/chunks.jsonl"))
    ap.add_argument("--max-chars", type=int, default=1800)
    args = ap.parse_args()

    args.out.parent.mkdir(parents=True, exist_ok=True)
    n = 0
    with args.out.open("w", encoding="utf-8") as f:
        for c in iter_chunks(args.docs, args.max_chars):
            stem = Path(c.doc).stem
            record = {  # fields required by docs/CHUNK_FORMAT.md
                "id": f"{c.doc}:{c.locator}:{c.chunk_id}",
                "source": c.doc,
                "title": stem,
                "location": f"Page {c.page}" if c.page and c.doc.lower().endswith(".pdf") else c.locator,
                "language": "",
                "document_version": _version(stem),
                "text": c.text,
            }
            f.write(json.dumps(record, ensure_ascii=False) + "\n")
            n += 1
    print(f"wrote {n} chunks to {args.out}", file=sys.stderr)


if __name__ == "__main__":
    main()
