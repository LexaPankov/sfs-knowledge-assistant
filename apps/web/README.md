# Web UI — Product Knowledge Assistant

React + TypeScript (Vite), Tailwind CSS, react-pdf. Talks to the Rust API described in [`docs/api-contract.md`](../../docs/api-contract.md).

## Run

```bash
cd apps/web
npm install
cp .env.example .env.local     # VITE_USE_MOCK=1 → works without the backend
npm run dev                    # http://localhost:5173
```

Switch to the real backend: set `VITE_USE_MOCK=0` in `.env.local` and start the Rust API on `localhost:8080`; the dev server proxies `/api` there (`VITE_API_PROXY` to change).

Production / demo: `npm run build` → static files in `apps/web/dist`, which Axum can serve on the same origin as `/api`.

## Structure

```
src/api/types.ts          contract types (mirror of docs/api-contract.md)
src/api/client.ts         adapter for the Rust API (POST /api/v1/ask, /health, files); mock switch
src/api/mock.ts           mock scenarios from the SFS practice set (one per answer state)
src/status.ts             7 backend statuses → 4 visual tones, labels, stage texts
src/components/AnswerCard.tsx    status badge, streamed answer, timings, next step, clarify chips
src/components/AnswerText.tsx    clickable [n] citation chips
src/components/SourcesPanel.tsx  cited sources, exact excerpt, PDF preview
src/components/PdfViewer.tsx     opens the cited page and highlights values from the answer
public/mock/sample.pdf    placeholder PDF for the mock (not an SFS document)
```

SFS documents are never committed: the UI loads originals from `GET /api/files/{doc_id}` at runtime.
