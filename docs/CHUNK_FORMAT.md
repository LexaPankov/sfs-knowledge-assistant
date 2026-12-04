# Normalized chunk input

The current indexer accepts UTF-8 JSON Lines: one JSON object per line. It reads already-extracted and chunked text, embeds it with BGE-M3, then writes dense and sparse vectors plus metadata to Qdrant. It does not yet extract PDF, Office, or spreadsheet files.

Required fields:

```json
{"id":"catalog-2026:p12:chunk-01","source":"catalog-2026.pdf","title":"Product catalogue","location":"Page 12","language":"en","document_version":"2026-01","text":"The extracted text for this chunk."}
```

`id`, `source`, and `text` must be non-empty. Keep each chunk focused on one topic and preserve tables as readable text with their headings and units. Include a stable page, section, or sheet/cell reference in `location`. The indexer skips blank lines and blank text but rejects malformed JSON with the line number.

The app filters retrieval by `SFS_CORPUS_VERSION`. Set that value to a new identifier when the indexed corpus changes so stale chunks cannot appear in answers. The prototype uses one Qdrant collection; versioned payload filtering lets old points remain while a new corpus is indexed.
