# Normalized chunk input

The indexer accepts UTF-8 JSON Lines: one JSON object per line. `ingest` creates this file from supported source documents with Docling.rs. The indexer embeds the chunk text and any structured table rows locally, then writes dense and sparse vectors plus provenance to Qdrant.

Required fields:

```json
{"id":"catalog-2026:p12:chunk-01","source":"catalog-2026.pdf","title":"Product catalogue","location":"Page 12","language":"en","document_version":"2026-01","text":"The extracted text for this chunk."}
```

`id`, `source`, and `text` must be non-empty. `table_blocks` is optional and defaults to an empty array for older JSONL files. Each `TableBlock` keeps its caption, location, and cells with row/column offsets, spans, and header flags:

```json
{"id":"catalog-2026:p12:table-01","caption":"Product range","location":"Page 12","cells":[{"row":0,"column":0,"row_span":1,"column_span":1,"text":"Product","column_header":true},{"row":0,"column":1,"row_span":1,"column_span":1,"text":"Length","column_header":true},{"row":1,"column":0,"row_span":1,"column_span":1,"text":"BS-6.1","row_header":true},{"row":1,"column":1,"row_span":1,"column_span":1,"text":"300 mm"}]}
```

At indexing time, cells are serialized as labeled row facts for embedding and model context (for example, `Product: BS-6.1; Length: 300 mm`). This preserves the relationship between a value and its column heading. Include a stable page, section, or sheet/cell reference in `location`. The indexer skips blank lines and blank text but rejects malformed JSON with the line number.

The app filters retrieval by `SFS_CORPUS_VERSION`. Set that value to a new identifier when the indexed corpus changes so stale chunks cannot appear in answers. The prototype uses one Qdrant collection; versioned payload filtering lets old points remain while a new corpus is indexed.
