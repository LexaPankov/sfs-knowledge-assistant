#!/usr/bin/env python3
"""Build the structured product knowledge base from extracted product-sheet tables.

Reads the chunk JSONL written by `ingest` (tables as cell grids with
provenance) and writes `storage/knowledge.json` with:

  products   code -> descriptions as written in product sheets, with the
             substrates and membranes each description names (controlled
             vocabulary, exact phrases) and where it is documented
  variants   product code -> length, packaging unit, material number
  clamping   fastener + sleeve -> clamping-length range (min..max)

Every record keeps source document and page so answers stay citable.
Only SFS product sheets are used: they share one template (V3.01), which
keeps the extraction predictable. The output contains SFS data and stays in
the git-ignored storage/ folder.

Usage: python3 scripts/build_knowledge.py [storage/sfs_chunks_v2.jsonl] [storage/knowledge.json]
"""

import json
import re
import sys
from collections import defaultdict

SUBSTRATES = {
    # controlled vocabulary: phrase in English product sheets -> concept
    "structural concrete": "structural_concrete",
    "aerated concrete": "aerated_concrete",
    "lightweight concrete": "lightweight_concrete",
    "pumice concrete": "pumice_concrete",
    "thick steel": "steel",
    "steel": "steel",
    "timber": "timber",
    "wood": "timber",
    "non-rigid sur": "non_rigid_surface",
    "rigid sur": "rigid_surface",
    "hard surface": "rigid_surface",
    "hard substrate": "rigid_surface",
}
MEMBRANES = {
    "tpo/fpo": "tpo",
    "tpo": "tpo",
    "fpo": "tpo",
    "pvc": "pvc",
    "epdm": "epdm",
    "bitumen": "bitumen",
}
CODE = re.compile(r"[A-Za-z][A-Za-z0-9/¼\"\-]*\d[0-9A-Za-z,.×x/\-]*")
MATERIAL_NO = re.compile(r"\b\d{7}\b")


def cells_by_row(table):
    rows = defaultdict(list)
    for cell in table["cells"]:
        rows[cell["row"]].append(cell)
    for row in rows.values():
        row.sort(key=lambda c: c["column"])
    return dict(sorted(rows.items()))


def page_of(table):
    match = re.search(r"Page (\d+)", table.get("location", ""))
    return int(match.group(1)) if match else None


def concepts(text, vocabulary):
    lower = text.lower()
    found = []
    for phrase, concept in vocabulary.items():
        for match in re.finditer(re.escape(phrase), lower):
            before = lower[max(0, match.start() - 12) : match.start()]
            # "steel" inside "stainless steel" is a material, not a substrate,
            # and "concrete" alone never counts: only the qualified phrases do.
            if phrase == "steel" and ("stainless" in before or "carbon" in before):
                continue
            if phrase == "rigid sur" and before.endswith("non-"):
                continue
            if concept not in found:
                found.append(concept)
    if "structural_concrete" in found and "aerated_concrete" in found:
        pass  # both genuinely named
    return found


def normalize_code(code):
    return code.strip().replace("x", "×") if re.search(r"\dx\d", code) else code.strip()


def parse_clamping_by_fastener(table, source, page):
    """TIA style: header row with '<fastener> Clamping length CL' spanning a
    min/max column pair; data rows: sleeve type (carried down), sleeve length,
    then min/max per fastener."""
    rows = cells_by_row(table)
    header = rows.get(0, [])
    fasteners = []
    for cell in header:
        text = cell["text"]
        if "clamping length" in text.lower():
            code = text.split("Clamping")[0].strip()
            if code:
                fasteners.append((code, cell["column"], cell["column"] + 1))
    if not fasteners:
        return []
    out = []
    sleeve_types = ""
    for index, row in rows.items():
        if index <= 1:
            continue
        by_col = {c["column"]: c["text"].strip() for c in row}
        if by_col.get(0):
            sleeve_types = by_col[0]
        try:
            sleeve_length = int(by_col.get(1, ""))
        except ValueError:
            continue
        for code, min_col, max_col in fasteners:
            try:
                low, high = int(by_col[min_col]), int(by_col[max_col])
            except (KeyError, ValueError):
                continue
            out.append({
                "fastener": code,
                "sleeves": [s.strip() for s in sleeve_types.split(",") if s.strip()],
                "sleeve_length_mm": sleeve_length,
                "min_mm": low,
                "max_mm": high,
                "source": source,
                "page": page,
            })
    return out


def parse_clamping_by_product(table, source, page):
    """ASTL style: one row per combined product with min/max, sleeve length,
    fastener length, packaging unit and material number."""
    rows = cells_by_row(table)
    header_row = None
    for index, row in rows.items():
        texts = [c["text"].lower() for c in row]
        if any("min" in t for t in texts) and any("sleeve length" in t for t in texts):
            header_row = index
            columns = {c["column"]: c["text"].lower() for c in row}
            break
    if header_row is None:
        return []
    def col(name):
        for column, text in columns.items():
            if name in text:
                return column
        return None
    c_code, c_min, c_max = col("product"), col("min"), col("max")
    c_sleeve, c_fastener, c_mat = col("sleeve length"), col("fastener length"), col("material")
    out = []
    for index, row in rows.items():
        if index <= header_row:
            continue
        by_col = {c["column"]: c["text"].strip() for c in row}
        code = by_col.get(c_code) or (row[0]["text"].strip() if row else "")
        try:
            record = {
                "fastener": code,
                "sleeves": [code],
                "sleeve_length_mm": int(by_col.get(c_sleeve, "")),
                "min_mm": int(by_col.get(c_min, "")),
                "max_mm": int(by_col.get(c_max, "")),
                "fastener_length_mm": int(by_col.get(c_fastener, "")) if by_col.get(c_fastener) else None,
                "material_no": by_col.get(c_mat) or None,
                "source": source,
                "page": page,
            }
        except ValueError:
            continue
        out.append(record)
    return out


def parse_variants(table, source, page):
    rows = cells_by_row(table)
    header_text = " ".join(c["text"].lower() for row in list(rows.values())[:2] for c in row)
    if "material" not in header_text and "mat." not in header_text:
        return []
    out = []
    for index, row in rows.items():
        text = " | ".join(c["text"] for c in row)
        material = MATERIAL_NO.search(text)
        if not material or any(c.get("column_header") for c in row):
            continue
        code_match = CODE.search(row[0]["text"]) or CODE.search(text)
        if not code_match:
            continue
        code = normalize_code(code_match.group(0))
        length = re.search(r"×(\d+)", code)
        out.append({
            "code": code,
            "length_mm": int(length.group(1)) if length else None,
            "material_no": material.group(0),
            "source": source,
            "page": page,
        })
    return out


def parse_descriptions(table, source, page):
    """'Product code | Description' tables (column order varies): the short
    code-like cell is the product, the long sentence its description."""
    rows = cells_by_row(table)
    header = " ".join(c["text"].lower() for c in rows.get(0, []))
    if "description" not in header:
        return []
    out = []
    for index, row in rows.items():
        if index == 0:
            continue
        texts = [c["text"].strip() for c in row if c["text"].strip()]
        if len(texts) < 2:
            continue
        description = max(texts, key=len)
        codes = [t for t in texts if t is not description and len(t) <= 60]
        if len(description) < 30 or not codes:
            continue
        for code in re.split(r"\s+(?=[A-Z][A-Za-z]*[-¼])", codes[0]):
            out.append({
                "code": normalize_code(code),
                "description": description,
                "substrates": concepts(description, SUBSTRATES),
                "membranes": concepts(description, MEMBRANES),
                "source": source,
                "page": page,
            })
    return out


def sheet_product(source):
    name = source.rsplit("/", 1)[-1]
    return name.split("_Product Sheet")[0]


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else "storage/sfs_chunks_v2.jsonl"
    dst = sys.argv[2] if len(sys.argv) > 2 else "storage/knowledge.json"
    seen = set()
    clamping, variants, descriptions = [], [], []
    for line in open(src, encoding="utf-8"):
        chunk = json.loads(line)
        source = chunk["source"]
        if not source.startswith("Product Sheets/") or not chunk.get("table_blocks"):
            continue
        for table in chunk["table_blocks"]:
            key = (source, table["id"])
            if key in seen:
                continue
            seen.add(key)
            page = page_of(table)
            flat = json.dumps(table).lower()
            if "clamping length" in flat:
                rows = parse_clamping_by_fastener(table, source, page)
                clamping += rows or parse_clamping_by_product(table, source, page)
            variants += parse_variants(table, source, page)
            for record in parse_descriptions(table, source, page):
                record["listed_in"] = sheet_product(source)
                descriptions.append(record)

    products = defaultdict(list)
    for record in descriptions:
        entry = {k: record[k] for k in ("description", "substrates", "membranes", "source", "page", "listed_in")}
        if entry not in products[record["code"]]:
            products[record["code"]].append(entry)

    unique_variants = {}
    for record in variants:
        unique_variants.setdefault((record["code"], record["material_no"]), record)

    clamping = [row for row in clamping if re.search(r"[A-Za-z]", row["fastener"])]
    knowledge = {
        "clamping": clamping,
        "variants": list(unique_variants.values()),
        "products": products,
    }
    with open(dst, "w", encoding="utf-8") as handle:
        json.dump(knowledge, handle, ensure_ascii=False, indent=1)
    print(
        f"{len(clamping)} clamping rows, {len(unique_variants)} variants, "
        f"{len(products)} described products -> {dst}"
    )


if __name__ == "__main__":
    main()
