# API contract: web UI ↔ Rust backend

Version 0.2. The UI in `apps/web` uses the API as it is implemented in `src/api.rs` and `src/models.rs`. Change this file when either side changes.

## Implemented (src/api.rs)

| Method | Path | Used by the UI |
| --- | --- | --- |
| GET | `/health` | header: model, collection, corpus version |
| POST | `/api/v1/ask` | main question flow |
| POST | `/api/v1/compare` | compare mode |
| GET | `/api/v1/files/{path}` | opens the cited PDF page; `path` is the citation's `source`; serves from `SFS_DOCS_DIR`, supports HTTP range requests |

The API serves `apps/web/dist` when it has been built (`npm run build`), otherwise the plain UI in `web/`; `WEB_DIR` overrides.

Request: `{"question": "...", "language": "auto", "mode": "ask"}`

Response (`AskResponse`):

```json
{
  "status": "answered | needs_clarification | not_in_documents | out_of_scope | needs_human_review",
  "answer": "Text with [S1] or [S1, S2] markers",
  "citations": [{"id": "S1", "source": "Product Sheet BS-6,1.pdf", "title": "...", "location": "Page 2", "excerpt": "..."}],
  "latency_ms": 1234, "cached": false, "verifier_used": true,
  "corpus_version": "sfs-2026-12-04", "request_id": "uuid", "model": "apertus-v1-5-70b"
}
```

How the UI reads it:

- `[S1]` markers become clickable source chips 1, 2, …
- The PDF page comes from `location`: `Page 12`, `p. 2`, `S. 5` and `Seite 3` are all recognized. Keep the page number in `location` for PDF chunks.
- The file type comes from the extension in `source`.
- If `verifier_used` is true, the footer shows "verified by second Apertus pass".

## Development

`cd apps/web && npm run dev` proxies `/api` and `/health` to `http://localhost:8080` (`VITE_API_PROXY` to change). With `VITE_USE_MOCK=1` the UI runs without the backend.
