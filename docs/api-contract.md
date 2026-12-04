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

## Document audit by upload (src/audit.rs)

Nested under `/api/v1/audit`. It complements Paper Check (`/api/v1/research/*`, DOI-based): here the user uploads the document itself, and every quote Apertus gives is checked against the uploaded text. The light server `cargo run --release --bin audit_server` serves only these routes plus the UI (no Qdrant or embedding server needed); the main binary serves them too.

| Method | Path | Body | Returns |
| --- | --- | --- | --- |
| POST | `/audit` | multipart `file` (PDF with text layer, TXT, MD; ≤ 25 MB) | `Project` |
| GET | `/projects` | | `ProjectSummary[]`, newest first |
| GET | `/projects/{id}` | | `Project` |
| GET | `/projects/{id}/record.json` | | the registered record (download) |
| GET | `/projects/{id}/record.json.ots` | | OpenTimestamps proof for `record.json` |
| POST | `/verify` | multipart `file` | `{match, kind: "document" \| "record", sha256, project?}` |
| POST | `/projects/{id}/campaign` | `{goal_chf, milestones: [{title, amount_chf}]}` | `Project` (demo, no payments) |
| POST | `/projects/{id}/pledge` | `{backer, amount_chf}` | `Project`; ledger entry hash-chained to the previous one and to the record |

Pipeline of `/audit`: SHA-256 of the upload → text extraction (`pdf-extract`) → Apertus with the research-audit prompt (JSON) → **code check**: every `evidence_quote` and technical-data `quote` is searched verbatim (normalised) in the document; a claim rated strong/moderate whose quote is not found becomes `unverified` → code signals (funding / conflict / data / ethics statements, DOI and reference counts) → canonical SHA-256 of the report → `record.json` {document hash, report hash, model, prompt version, time} → SHA-256 of the record submitted to OpenTimestamps (Bitcoin). Only the hash leaves the server.

Types: `apps/web/src/audit/types.ts`. Files are stored in `AUDIT_STORE` (default `storage/audit`, git-ignored).

## Development

`cd apps/web && npm run dev` proxies `/api` and `/health` to `http://localhost:8080` (`VITE_API_PROXY` to change). With `VITE_USE_MOCK=1` the UI runs without the backend.
