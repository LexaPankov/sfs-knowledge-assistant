// Mirrors docs/api-contract.md — change the contract first, then this file.

export type Stage = "retrieving" | "generating" | "verifying";

export type Status =
  | "answer"
  | "not_in_documents"
  | "out_of_scope"
  | "false_premise"
  | "clarify"
  | "conflict"
  | "needs_review";

export interface Source {
  id: number;
  doc_id: string;
  doc: string;
  version?: string;
  format: "pdf" | "xlsx" | "docx" | "pptx" | "txt";
  locator: string;
  page?: number;
  snippet: string;
  score?: number;
}

export interface Timings {
  retrieval_ms?: number;
  ttft_ms?: number;
  llm_ms?: number;
  verify_ms?: number;
  total_ms: number;
}

export interface TraceStep {
  id: string;
  label: string;
  service: string;
  detail: string;
  ms: number;
  state: "ok" | "skip" | "hit" | "flag" | "pending";
}

export interface TraceSource {
  id: string;
  kind: "knowledge" | "document" | "chunk";
  title: string;
  location: string;
  tier: number;
  score: number;
  cited: boolean;
}

export interface PipelineTrace {
  path: string;
  language: string;
  collection: string;
  steps: TraceStep[];
  sources: TraceSource[];
  hashes: [string, string][];
}

export interface Final {
  request_id: string;
  status: Status;
  answer: string;
  citations: number[];
  clarify_options?: string[];
  route_to?: string;
  unverified?: string[];
  timings: Timings;
  cache_hit: boolean;
  verified?: boolean;
  model: string;
  corpus_version: string;
  trace?: PipelineTrace;
}

export interface Health {
  status: string;
  model: string;
  corpus_version: string;
  documents?: number;
}

export interface AskHandlers {
  onStage: (stage: Stage) => void;
  onSources: (sources: Source[]) => void;
  onToken: (delta: string) => void;
  onFinal: (final: Final) => void;
  onError: (message: string) => void;
}
