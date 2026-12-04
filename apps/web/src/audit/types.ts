// Mirrors src/research.rs (Rust). The report object comes from Apertus and is checked by code.

export type Assessment = "well_supported" | "mixed" | "weakly_supported" | "insufficient_information";
export type Support = "strong" | "moderate" | "weak" | "unsupported" | "unverified";

export interface Claim {
  claim: string;
  support: Support;
  evidence_quote: string;
  quote_found: boolean;      // set by code: quote occurs verbatim in the document
  support_model?: string;    // the model's original rating when code downgraded it
  comment?: string;
}

export interface TechnicalDatum {
  parameter: string;
  value: string;
  unit?: string;
  quote: string;
  quote_found: boolean;
}

export interface Report {
  title: string;
  document_type?: string;
  summary: string;
  overall: { assessment: Assessment; rationale: string };
  claims: Claim[];
  methodology: { design?: string; sample?: string; reproducibility?: string; issues?: string[] };
  sources: { assessment?: string; issues?: string[] };
  funding: { funders?: string[]; disclosure?: string; conflicts?: string[]; concerns?: string[] };
  technical_data: TechnicalDatum[];
  contradictions?: string[];
  limitations?: string[];
  questions_for_reviewers?: string[];
  signals: {
    funding_statement_present: boolean;
    conflict_of_interest_statement_present: boolean;
    data_availability_statement_present: boolean;
    ethics_statement_present: boolean;
    doi_mentions: number;
    numbered_reference_lines: number;
    characters: number;
  };
  quote_check: { checked: number; found_verbatim: number };
  model: string;
  prompt_version: string;
  mock_notice?: boolean;
}

export interface Anchor {
  status: "pending" | "failed" | "disabled" | "confirmed";
  chain: string;
  method: string;
  calendar?: string | null;
  submitted_at?: string | null;
  detail?: string | null;
}

export interface LedgerEntry {
  index: number;
  backer: string;
  amount_chf: number;
  at: string;
  prev_hash: string;
  hash: string;
}

export interface Campaign {
  goal_chf: number;
  raised_chf: number;
  milestones: { title: string; amount_chf: number }[];
  ledger: LedgerEntry[];
  opened_at: string;
  demo: boolean;
}

export interface Project {
  id: string;
  title: string;
  created_at: string;
  document: { filename: string; sha256: string; bytes: number; characters: number; truncated_for_model: boolean };
  report: Report;
  report_sha256: string;
  record_sha256: string;
  anchor: Anchor;
  campaign: Campaign | null;
}

export interface ProjectSummary {
  id: string;
  title: string;
  created_at: string;
  assessment: { assessment: Assessment; rationale: string } | null;
  filename: string;
  document_sha256: string;
  anchor_status: string;
  campaign: { goal_chf: number; raised_chf: number; backers: number } | null;
}

export interface VerifyResult {
  match: boolean;
  kind?: "document" | "record";
  sha256: string;
  filename: string;
  project?: { id: string; title: string; created_at: string; report_sha256: string; record_sha256: string; anchor: Anchor };
}
