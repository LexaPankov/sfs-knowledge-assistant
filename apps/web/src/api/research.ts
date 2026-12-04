// Paper Check API (src/research.rs). Free, keyless sources; proofs via OpenTimestamps.

const BASE = import.meta.env.VITE_API_BASE ?? "";

export type Verdict = "supported" | "partially_supported" | "contradicted" | "insufficient_evidence" | "own_result";

export interface ReferenceRef { title: string; doi?: string | null; year?: number | null; supports: boolean }
export interface ClaimCheck { claim: string; kind: string; verdict: Verdict; explanation: string; evidence: ReferenceRef[] }
export interface ProofInfo { sha256: string; calendars: string[]; proof_url: string; stamped_url?: string; verify_at: string }

export interface PaperReport {
  doi: string;
  title: string;
  year?: number | null;
  authors: string[];
  venue: string;
  openalex_id: string;
  is_retracted: boolean;
  full_text_used: boolean;
  full_text_url?: string | null;
  claims: ClaimCheck[];
  funding: {
    statement?: string | null;
    conflicts_statement?: string | null;
    named_in_paper: string[];
    in_metadata: string[];
    only_in_paper: string[];
    only_in_metadata: string[];
  };
  references: { total: number; with_abstract: number; retracted: string[]; self_citations: number };
  model: string;
  checked_at: number;
  method: string;
  proof?: ProofInfo | null;
}

export interface Pledge { doi: string; pledger: string; amount_chf: number; purpose: string; created_at: number; proof?: ProofInfo | null }
export interface PledgeBoard { doi: string; total_chf: number; pledges: Pledge[] }

async function json<T>(res: Response): Promise<T> {
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error((body as { error?: string }).error ?? `API error ${res.status}`);
  return body as T;
}

export async function checkPaper(paper: string, refresh = false): Promise<PaperReport> {
  return json(await fetch(`${BASE}/api/v1/research/check`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ paper, refresh }),
  }));
}

export async function getPledges(paper: string): Promise<PledgeBoard> {
  return json(await fetch(`${BASE}/api/v1/research/pledges?paper=${encodeURIComponent(paper)}`));
}

export async function addPledge(p: { doi: string; pledger: string; amount_chf: number; purpose: string }): Promise<Pledge> {
  return json(await fetch(`${BASE}/api/v1/research/pledges`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(p),
  }));
}

export const proofHref = (proof: ProofInfo) => `${BASE}${proof.proof_url}`;
export const stampedHref = (proof: ProofInfo) => `${BASE}${proof.stamped_url || `/api/v1/research/proofs/${proof.sha256}.json`}`;
