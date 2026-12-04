#!/usr/bin/env python3
"""Assertions for normalized table output generated from tests/fixtures."""
import json
import sys
from pathlib import Path

chunks = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines() if line.strip()]
by_ext = {}
for chunk in chunks:
    if chunk.get("table_blocks"):
        by_ext.setdefault(Path(chunk["source"]).suffix.lower(), []).append(chunk)

expected = {".pdf", ".docx", ".pptx", ".xlsx"}
assert set(by_ext) == expected, f"table outputs missing: {expected - set(by_ext)}"

def all_cells(ext):
    return [cell for chunk in by_ext[ext] for block in chunk["table_blocks"] for cell in block["cells"]]

def assert_cell(ext, text):
    assert any(cell["text"] == text for cell in all_cells(ext)), f"{ext}: missing {text!r}"

def cell_at(ext, text):
    return next(cell for cell in all_cells(ext) if cell["text"] == text)

for ext in expected:
    for chunk in by_ext[ext]:
        for block in chunk["table_blocks"]:
            assert block["cells"], f"{ext}: empty TableBlock"
            json.dumps(block)  # serialization must remain JSON-compatible
            assert chunk["source"].endswith(ext)
            assert chunk["location"], f"{ext}: citation location missing"

assert_cell(".pdf", "12.5")
assert (cell_at(".pdf", "Panel A")["row"], cell_at(".pdf", "Panel A")["column"]) == (1, 0)
assert (cell_at(".pdf", "12.5")["row"], cell_at(".pdf", "12.5")["column"]) == (1, 1)
pdf_prov = by_ext[".pdf"][0]["table_blocks"][0]["provenance"]
assert pdf_prov["kind"] == "pdf" and pdf_prov["pages"] == [1] and pdf_prov["regions"]
assert pdf_prov["regions"][0]["bbox"]["right"] > pdf_prov["regions"][0]["bbox"]["left"]

assert_cell(".docx", "A2-s1,d0")
docx_block = by_ext[".docx"][0]["table_blocks"][0]
assert docx_block["provenance"]["kind"] == "docx"
assert docx_block["provenance"]["table_index"] == 0
assert any(c["column_header"] and c["text"] == "Thickness (mm)" for c in docx_block["cells"])
assert any(c["column_span"] == 3 and c["text"] == "Technical specification" for c in docx_block["cells"])
assert (cell_at(".docx", "Panel A")["row"], cell_at(".docx", "Panel A")["column"]) == (2, 0)
assert (cell_at(".docx", "12.5")["row"], cell_at(".docx", "12.5")["column"]) == (2, 1)

assert_cell(".pptx", "10.2")
pptx_block = by_ext[".pptx"][0]["table_blocks"][0]
assert pptx_block["provenance"]["kind"] == "pptx"
assert pptx_block["provenance"]["slide_number"] == 1
assert any(c["column_header"] and c["text"] == "Weight (kg/m²)" for c in pptx_block["cells"])
assert (cell_at(".pptx", "Board B")["row"], cell_at(".pptx", "Board B")["column"]) == (2, 0)
assert (cell_at(".pptx", "12.4")["row"], cell_at(".pptx", "12.4")["column"]) == (2, 2)

assert_cell(".xlsx", "1250")
xlsx_blocks = [chunk["table_blocks"][0] for chunk in by_ext[".xlsx"]]
assert {block["provenance"]["sheet_name"] for block in xlsx_blocks} == {"Specs", "Merged Header"}
assert any(c.get("source_coordinate") == "B2" for c in xlsx_blocks[0]["cells"])
assert (cell_at(".xlsx", "Panel A")["row"], cell_at(".xlsx", "Panel A")["column"]) == (1, 0)
assert (cell_at(".xlsx", "12.5")["row"], cell_at(".xlsx", "12.5")["column"]) == (1, 1)
assert any(c["column_header"] and c["text"] == "Thickness (mm)" for b in xlsx_blocks for c in b["cells"])
assert any(c["column_span"] == 3 and c["text"] == "Comparison" for c in xlsx_blocks[1]["cells"])
assert any("Thickness (mm) = 12.5" in chunk["text"] for chunk in by_ext[".docx"])
assert any("Weight (kg/m²) = 10.2" in chunk["text"] for chunk in by_ext[".pptx"])
assert any("Width (mm) = 1250" in chunk["text"] for chunk in by_ext[".xlsx"])
print("All four table formats passed provenance, headers, spans, values, units, and serialization checks.")
