# Normalized chunk input

The indexer accepts UTF-8 JSON Lines: one JSON object per line. `ingest` uses Docling.rs for PDF, DOCX, and PPTX; PDF layout/TableFormer is enabled only for PDF. XLSX uses Calamine directly so every worksheet, cell coordinate, and merged range remains available. The indexer embeds signed table rows and writes dense and sparse vectors plus the complete structured table evidence to Qdrant.

Required fields:

```json
{"id":"catalog-2026:p12:chunk-01","source":"catalog-2026.pdf","title":"Product catalogue","location":"Page 12","language":"en","document_version":"2026-01","text":"The extracted text for this chunk."}
```

`id`, `source`, and `text` must be non-empty. `table_blocks` is optional and defaults to an empty array for older JSONL files. Each `TableBlock` keeps its caption, location, cells with row/column offsets, spans, and header flags, plus format-specific provenance:

- PDF: page numbers and page-coordinate bounding boxes.
- DOCX: table index and source row/cell indices; physical page numbers are omitted because DOCX does not define stable pagination.
- PPTX: slide number and table index.
- XLSX: sheet name, used-cell range, and each cell's A1 coordinate.

```json
{"id":"catalog-2026:p12:table-01","caption":"Product range","location":"Page 12","cells":[{"row":0,"column":0,"row_span":1,"column_span":1,"text":"Product","column_header":true},{"row":0,"column":1,"row_span":1,"column_span":1,"text":"Length","column_header":true},{"row":1,"column":0,"row_span":1,"column_span":1,"text":"BS-6.1","row_header":true},{"row":1,"column":1,"row_span":1,"column_span":1,"text":"300 mm"}]}
```

At indexing time, bounded signed-row chunks are generated for search (for example, `Product = BS-6.1; Length = 300 mm`). Each point also retains the complete structured `TableBlock`, which Apertus receives as evidence. `location` is copied into citations so users can find the source page, document table, slide, or sheet/range. The indexer skips blank lines and blank text but rejects malformed JSON with the line number.

Run the table fixtures with:

```sh
python3 scripts/generate_table_fixtures.py
cargo run --release --bin ingest -- tests/fixtures /tmp/sfs-table-fixtures.jsonl
python3 tests/verify_table_ingest.py /tmp/sfs-table-fixtures.jsonl
cargo test --test table_models
```

The app filters retrieval by `SFS_CORPUS_VERSION`. Set that value to a new identifier when the indexed corpus changes so stale chunks cannot appear in answers. The prototype uses one Qdrant collection; versioned payload filtering lets old points remain while a new corpus is indexed.
