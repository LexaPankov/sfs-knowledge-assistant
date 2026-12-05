import { mockAsk, mockHealth } from "./mock";
import type { AskHandlers, Final, Health, PipelineTrace, Source, Status } from "./types";

// VITE_USE_MOCK=1 → built-in mock, no backend needed. Otherwise the Rust API
// (src/api.rs), so a plain `npm run build` served by Axum talks to the backend.
export const USE_MOCK = import.meta.env.VITE_USE_MOCK === "1";
const BASE = import.meta.env.VITE_API_BASE ?? "";

// ---- shapes returned by the Rust backend (src/models.rs) ----
type RustStatus = "answered" | "needs_clarification" | "not_in_documents" | "out_of_scope" | "needs_human_review";
interface RustCitation { id: string; source: string; title: string; location: string; excerpt: string }
interface RustAskResponse {
  status: RustStatus;
  answer: string;
  citations: RustCitation[];
  latency_ms: number;
  cached: boolean;
  verifier_used: boolean;
  corpus_version: string;
  request_id: string;
  model?: string;
  trace?: PipelineTrace;
}

const STATUS_MAP: Record<RustStatus, Status> = {
  answered: "answer",
  needs_clarification: "clarify",
  not_in_documents: "not_in_documents",
  out_of_scope: "out_of_scope",
  needs_human_review: "needs_review",
};

const num = (id: string) => Number(id.replace(/\D/g, "")) || 0;

function formatOf(source: string): Source["format"] {
  const ext = source.split(".").pop()?.toLowerCase();
  if (ext === "pdf" || ext === "docx" || ext === "pptx") return ext;
  if (ext === "xlsx" || ext === "xlsm" || ext === "xls") return "xlsx";
  return "txt";
}

/** "Page 12", "p. 2", "S. 5", "Seite 3" → 12 / 2 / 5 / 3 */
function pageOf(location: string): number | undefined {
  const m = /(?:page|seite|p\.|s\.)\s*(\d+)/i.exec(location);
  return m ? Number(m[1]) : undefined;
}

/** "[S1]" → "[1]", "[S1, S3]" → "[1][3]" so the UI can render citation chips. */
function normalizeMarkers(text: string): string {
  return text.replace(/\[((?:S\d+\s*,?\s*)+)\]/g, (_, ids: string) =>
    ids.split(/[,\s]+/).filter(Boolean).map((id) => `[${num(id)}]`).join(""),
  );
}

export function fileUrl(docId: string): string {
  return USE_MOCK ? "/mock/sample.pdf" : `${BASE}/api/v1/files/${encodeURIComponent(docId)}`;
}

export async function getHealth(): Promise<Health> {
  if (USE_MOCK) return mockHealth();
  const res = await fetch(`${BASE}/health`);
  if (!res.ok) throw new Error(`health ${res.status}`);
  const h = await res.json();
  return { status: h.status, model: h.model ?? "apertus-v1-5-70b", corpus_version: h.corpus_version ?? "", documents: h.documents };
}

/** One request/response round. Stage events are shown client-side while waiting. */
export async function ask(question: string, h: AskHandlers, signal: AbortSignal): Promise<void> {
  if (USE_MOCK) return mockAsk(question, h, signal);

  h.onStage("retrieving");
  const toGenerating = setTimeout(() => h.onStage("generating"), 700);
  try {
    const res = await fetch(`${BASE}/api/v1/ask`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ question, language: "auto", mode: "ask" }),
      signal,
    });
    const body = await res.json().catch(() => ({}));
    if (!res.ok) {
      h.onError((body as { error?: string }).error ?? `API error ${res.status}`);
      return;
    }
    const r = body as RustAskResponse;
    const sources: Source[] = r.citations.map((c) => ({
      id: num(c.id),
      doc_id: c.source,
      doc: c.title || c.source,
      format: formatOf(c.source),
      locator: c.location,
      page: pageOf(c.location),
      snippet: c.excerpt,
    }));
    h.onSources(sources);
    const final: Final = {
      request_id: r.request_id,
      status: STATUS_MAP[r.status] ?? "needs_review",
      answer: normalizeMarkers(r.answer),
      citations: sources.map((s) => s.id),
      timings: { total_ms: r.latency_ms },
      cache_hit: r.cached,
      verified: r.verifier_used,
      model: r.model || "apertus-v1-5-70b",
      corpus_version: r.corpus_version,
      trace: r.trace,
    };
    h.onFinal(final);
  } finally {
    clearTimeout(toGenerating);
  }
}
