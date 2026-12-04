# API contract: web UI ↔ Rust backend

Version 0.2. The UI in `apps/web` uses the API as it is implemented in `src/api.rs` and `src/models.rs`. Change this file when either side changes.

## Implemented (src/api.rs)

| Method | Path | Used by the UI |
| --- | --- | --- |
| GET | `/health` | status dot in the header |
| POST | `/api/v1/ask` | main question flow |
| POST | `/api/v1/compare` | not yet (Compare mode later) |

Request: `{"question": "...", "language": "auto", "mode": "ask"}`

Response (`AskResponse`):

```json
{
  "status": "answered | needs_clarification | not_in_documents | out_of_scope | needs_human_review",
  "answer": "Text with [S1] or [S1, S2] markers",
  "citations": [{"id": "S1", "source": "Product Sheet BS-6,1.pdf", "title": "...", "location": "Page 2", "excerpt": "..."}],
  "latency_ms": 1234, "cached": false, "verifier_used": true,
  "corpus_version": "local-dev", "request_id": "uuid"
}
```

How the UI reads it:

- `[S1]` markers become clickable source chips 1, 2, …
- The PDF page comes from `location`: `Page 12`, `p. 2`, `S. 5` and `Seite 3` are all recognized. Keep the page number in `location` for PDF chunks.
- The file type comes from the extension in `source`.
- If `verifier_used` is true, the footer shows "verified by second Apertus pass".

## Requested from the backend

1. **Serve the source file.** Add `GET /api/v1/files/{source}`, which returns the original document so the UI can open the cited PDF page. Resolve the path only inside the documents folder: reject `..` and absolute paths. Without this endpoint the UI shows the excerpt only.
2. **Serve the new UI.** In `src/main.rs`, change `ServeDir::new("web")` to `ServeDir::new("apps/web/dist")` after `npm run build` (or keep `web/` and build into it). Both then run on one origin.
3. Optional: add `model`, `corpus_version` and `documents` (count) to `/health` for the header.

## Development

`cd apps/web && npm run dev` proxies `/api` and `/health` to `http://localhost:8080` (`VITE_API_PROXY` to change). With `VITE_USE_MOCK=1` the UI runs without the backend.
