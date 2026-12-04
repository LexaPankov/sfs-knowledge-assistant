// In-browser mock of /api/v1/research so the platform UI works without the Rust backend.
// The sample report is about a SYNTHETIC test paper, not a real study.
import { sha256Hex } from "./hash";
import type { Project, ProjectSummary, Report, VerifyResult } from "./types";

const SAMPLE_REPORT: Report = {
  title: "Effect of Daily Green Tea Extract on Resting Blood Pressure: A Randomised Pilot Trial (synthetic sample)",
  document_type: "research paper",
  summary: "Pilot randomised trial of 120 adults with mild hypertension comparing green tea extract (500 mg/day) with placebo for 12 weeks. Systolic blood pressure fell by 6.2 mmHg more in the extract group.",
  overall: {
    assessment: "mixed",
    rationale: "The primary result is reported with a confidence interval, but the conclusion is generalised to all adults, allocation was not concealed, and the study was funded by a company that sells the product.",
  },
  claims: [
    { claim: "Systolic blood pressure fell by 6.2 mmHg versus placebo", support: "moderate", evidence_quote: "Systolic blood pressure fell by 6.2 mmHg (95% CI 2.1 to 10.3) in the extract group compared with placebo", quote_found: true, comment: "One small, unblinded trial." },
    { claim: "Green tea extract is effective for hypertension in all adults", support: "weak", evidence_quote: "Green tea extract is therefore an effective treatment for hypertension in all adults.", quote_found: true, comment: "Overgeneralised from 120 adults with mild hypertension." },
    { claim: "Diastolic blood pressure improved substantially", support: "unverified", support_model: "strong", evidence_quote: "Diastolic blood pressure fell by 5.0 mmHg (p < 0.001)", quote_found: false, comment: "The quoted passage does not exist in the document; the paper reports 2.0 mmHg (p = 0.21)." },
  ],
  methodology: {
    design: "Randomised, placebo-controlled pilot trial",
    sample: "120 adults with mild hypertension from two clinics in Basel; 112 completed",
    reproducibility: "Dose and measurement device are stated; the randomisation method is not described.",
    issues: ["Allocation was not concealed", "Outcome assessors were not blinded"],
  },
  sources: { assessment: "Only two references, neither of them a prior controlled trial.", issues: ["Thin literature base for the main claim"] },
  funding: {
    funders: ["TeaCorp AG"],
    disclosure: "This work was funded by TeaCorp AG, a manufacturer of green tea supplements.",
    conflicts: ["Two authors received consulting fees from TeaCorp AG."],
    concerns: ["Did the funder have a role in the analysis or the wording of the conclusion?"],
  },
  technical_data: [
    { parameter: "Sample size", value: "120", unit: "participants", quote: "We randomised 120 adults with mild hypertension", quote_found: true },
    { parameter: "Dose", value: "500", unit: "mg/day", quote: "green tea extract (500 mg/day)", quote_found: true },
    { parameter: "Completion", value: "112 / 120", unit: "participants", quote: "112 of 120 participants completed the trial", quote_found: true },
    { parameter: "Systolic change", value: "-6.2 (95% CI 2.1–10.3)", unit: "mmHg", quote: "fell by 6.2 mmHg (95% CI 2.1 to 10.3)", quote_found: true },
  ],
  contradictions: ["The abstract reports a 6.2 mmHg fall, the discussion 8.5 mmHg."],
  limitations: ["Small sample", "12-week follow-up"],
  questions_for_reviewers: ["Why was allocation not concealed?", "Which result is correct: 6.2 or 8.5 mmHg?"],
  signals: {
    funding_statement_present: true, conflict_of_interest_statement_present: true, data_availability_statement_present: true,
    ethics_statement_present: false, doi_mentions: 2, numbered_reference_lines: 2, characters: 1296,
  },
  quote_check: { checked: 7, found_verbatim: 6 },
  model: "apertus-v1-5-70b (mock)",
  prompt_version: "research-audit-v1",
};

const projects = new Map<string, Project>();

function makeProject(id: string, filename: string, sha: string, created: string): Project {
  return {
    id, title: SAMPLE_REPORT.title, created_at: created,
    document: { filename, sha256: sha, bytes: 2357, characters: 1296, truncated_for_model: false },
    report: structuredClone(SAMPLE_REPORT),
    report_sha256: "7b1e5d2c9a4f8e3b6d0a1c5e9f2b7d4a8c3e6f1b0d5a9c2e7f4b8d1a6c3e0f5b",
    record_sha256: "c4a9e2f7b1d8a3c6e0f5b9d2a7c4e1f8b3d6a0c5e9f2b7d4a1c8e3f6b0d5a9c2",
    anchor: {
      status: "pending", chain: "Bitcoin", method: "OpenTimestamps", calendar: "https://a.pool.opentimestamps.org",
      submitted_at: created, detail: "Mock: in the real backend the record is submitted to an OpenTimestamps calendar.",
    },
    campaign: null,
  };
}

// one seeded example with a running campaign
const seed = makeProject("00000000-0000-4000-8000-000000000001", "green-tea-trial.pdf",
  "e8576362783153342a0235db2ba951b0f25ec7b8502090939bf3581d3671a6b2", "2026-12-04T15:07:26Z");
seed.campaign = {
  goal_chf: 20000, raised_chf: 3750, opened_at: "2026-12-04T15:10:00Z", demo: true,
  milestones: [{ title: "Blinded replication with 300 participants", amount_chf: 15000 }, { title: "Open data and code release", amount_chf: 5000 }],
  ledger: [
    { index: 0, backer: "Basel Open Science Club", amount_chf: 2500, at: "2026-12-04T15:12:00Z", prev_hash: seed.record_sha256, hash: "ab4f540e2f9c1d7e3a5b8c0f2e4d6a8b1c3e5f7a9b0d2c4e6f8a1b3d5c7e9f0a" },
    { index: 1, backer: "Anonymous", amount_chf: 1250, at: "2026-12-04T15:20:00Z", prev_hash: "ab4f540e2f9c1d7e3a5b8c0f2e4d6a8b1c3e5f7a9b0d2c4e6f8a1b3d5c7e9f0a", hash: "3728927981e0c2b4d6f8a0c2e4b6d8f0a2c4e6b8d0f2a4c6e8b0d2f4a6c8e0b2" },
  ],
};
projects.set(seed.id, seed);

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const summary = (p: Project): ProjectSummary => ({
  id: p.id, title: p.title, created_at: p.created_at, assessment: p.report.overall, filename: p.document.filename,
  document_sha256: p.document.sha256, anchor_status: p.anchor.status,
  campaign: p.campaign ? { goal_chf: p.campaign.goal_chf, raised_chf: p.campaign.raised_chf, backers: p.campaign.ledger.length } : null,
});

export const mockApi = {
  async audit(file: File): Promise<Project> {
    const sha = await sha256Hex(file);
    await wait(2500);
    const p = makeProject(crypto.randomUUID(), file.name, sha, new Date().toISOString().slice(0, 19) + "Z");
    // Mock mode never reads the file: make that obvious
    p.title = `${file.name} — mock audit (sample report, file not analysed)`;
    p.report.mock_notice = true;
    projects.set(p.id, p);
    return structuredClone(p);
  },
  async verify(file: File): Promise<VerifyResult> {
    const sha = await sha256Hex(file);
    await wait(400);
    const hit = [...projects.values()].find((p) => p.document.sha256 === sha || p.record_sha256 === sha);
    return hit
      ? { match: true, kind: hit.document.sha256 === sha ? "document" : "record", sha256: sha, filename: file.name,
          project: { id: hit.id, title: hit.title, created_at: hit.created_at, report_sha256: hit.report_sha256, record_sha256: hit.record_sha256, anchor: hit.anchor } }
      : { match: false, sha256: sha, filename: file.name };
  },
  async projects(): Promise<ProjectSummary[]> {
    await wait(150);
    return [...projects.values()].sort((a, b) => b.created_at.localeCompare(a.created_at)).map(summary);
  },
  async project(id: string): Promise<Project> {
    await wait(150);
    const p = projects.get(id);
    if (!p) throw new Error("project not found");
    return structuredClone(p);
  },
  async openCampaign(id: string, goal_chf: number, milestones: { title: string; amount_chf: number }[]): Promise<Project> {
    const p = projects.get(id);
    if (!p) throw new Error("project not found");
    p.campaign = { goal_chf, raised_chf: 0, milestones, ledger: [], opened_at: new Date().toISOString(), demo: true };
    return structuredClone(p);
  },
  async pledge(id: string, backer: string, amount_chf: number): Promise<Project> {
    const p = projects.get(id);
    if (!p?.campaign) throw new Error("open a campaign first");
    const c = p.campaign;
    const prev = c.ledger.at(-1)?.hash ?? p.record_sha256;
    const at = new Date().toISOString();
    const data = new TextEncoder().encode(`${prev}|${c.ledger.length}|${backer || "Anonymous"}|${amount_chf.toFixed(2)}|${at}`);
    const hash = [...new Uint8Array(await crypto.subtle.digest("SHA-256", data))].map((b) => b.toString(16).padStart(2, "0")).join("");
    c.ledger.push({ index: c.ledger.length, backer: backer || "Anonymous", amount_chf, at, prev_hash: prev, hash });
    c.raised_chf += amount_chf;
    return structuredClone(p);
  },
  recordUrl: (id: string) => {
    const p = projects.get(id);
    const record = { schema: "research-audit-record/1", project_id: id, document: p?.document, audit_report_sha256: p?.report_sha256 };
    return URL.createObjectURL(new Blob([JSON.stringify(record, null, 2)], { type: "application/json" }));
  },
  otsUrl: (_id: string) => "",
};
