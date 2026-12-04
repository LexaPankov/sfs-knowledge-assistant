import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";
import { research } from "../audit/api";
import { setPendingFile } from "../audit/pending";
import type { ProjectSummary } from "../audit/types";
import { go } from "../router";
import { ASSESSMENT, Badge, Fingerprint, when } from "../audit/ui";

const STEPS = [
  { title: "Upload", text: "A paper, preprint or research proposal as PDF or text." },
  { title: "Apertus reads it", text: "Claims and their evidence, methods, sources, funding and conflicts of interest, technical data." },
  { title: "Code checks every quote", text: "A quote that is not in the document is marked red and its claim is downgraded." },
  { title: "Fingerprint on Bitcoin", text: "The SHA-256 of document and report is timestamped with OpenTimestamps." },
  { title: "Funding", text: "Backers fund the next step with milestones and a hash-chained ledger." },
];

/** The hero specimen: what an audit looks like, revealed once on load. */
function Specimen() {
  const still = useReducedMotion();
  const row = (i: number) => ({
    initial: still ? false : { opacity: 0, x: -8 },
    animate: { opacity: 1, x: 0 },
    transition: { delay: 0.35 + i * 0.45, duration: 0.35 },
  });
  return (
    <div className="border-[1.5px] border-ink bg-paper p-5" aria-label="Example of an audit result">
      <p className="text-[13px] text-mute">Example audit, synthetic paper</p>
      <p className="display-m mt-1 text-[19px]">Green tea extract and blood pressure</p>
      <ul className="mt-4 space-y-2.5 text-[14px] leading-snug">
        <motion.li {...row(0)} className="flex gap-2.5">
          <span className="mt-0.5 h-fit w-[78px] shrink-0 bg-ink py-px text-center text-[12px] font-semibold whitespace-nowrap text-paper">found</span>
          <span>"Systolic blood pressure fell by 6.2 mmHg (95% CI 2.1 to 10.3)"</span>
        </motion.li>
        <motion.li {...row(1)} className="flex gap-2.5">
          <span className="mt-0.5 h-fit w-[78px] shrink-0 bg-ink py-px text-center text-[12px] font-semibold whitespace-nowrap text-paper">found</span>
          <span>"This work was funded by TeaCorp AG, a manufacturer of green tea supplements."</span>
        </motion.li>
        <motion.li {...row(2)} className="flex gap-2.5">
          <span className="mt-0.5 h-fit w-[78px] shrink-0 bg-signal py-px text-center text-[12px] font-semibold whitespace-nowrap text-paper">not in text</span>
          <span className="text-signal line-through decoration-[1.5px]">"Diastolic blood pressure fell by 5.0 mmHg (p &lt; 0.001)"</span>
        </motion.li>
      </ul>
      <motion.div {...row(3)} className="mt-5 flex items-center gap-3 border-t border-line pt-4">
        <Fingerprint hash="c4a9e2f7b1d8a3c6e0f5b9d2a7c4e1f8b3d6a0c5e9f2b7d4a1c8e3f6b0d5a9c2" size={40} />
        <div className="text-[13px] leading-tight">
          <p className="font-semibold">Timestamped on Bitcoin</p>
          <p className="font-mono text-[12px] text-mute">c4a9e2f7b1d8a3c6…</p>
        </div>
      </motion.div>
    </div>
  );
}

function startAudit(f: File) {
  setPendingFile(f);
  go("/audit");
}

/** The hero's call to action is the upload itself. */
function HeroDrop() {
  const [over, setOver] = useState(false);
  return (
    <label
      onDragOver={(e) => { e.preventDefault(); setOver(true); }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => { e.preventDefault(); e.stopPropagation(); setOver(false); const f = e.dataTransfer.files[0]; if (f) startAudit(f); }}
      className={`mt-8 flex cursor-pointer items-center justify-between gap-6 border-[1.5px] px-6 py-5 transition-colors ${over ? "border-signal bg-wash" : "border-ink hover:bg-wash"}`}
    >
      <input type="file" accept=".pdf,.txt,.md,application/pdf,text/plain" className="sr-only" onChange={(e) => { const f = e.target.files?.[0]; if (f) startAudit(f); }} />
      <div>
        <p className="display-m text-[24px]">Drop a paper here to audit it</p>
        <p className="mt-1 text-[14px] text-mute">PDF, TXT or Markdown. The audit starts right away.</p>
      </div>
      <span className="shrink-0 bg-ink px-4 py-2.5 text-[15px] font-semibold text-paper">Choose a file</span>
    </label>
  );
}

/** Dragging a file anywhere over the home page turns the whole page into a drop target. */
function PageDrop() {
  const [active, setActive] = useState(false);
  useEffect(() => {
    let depth = 0;
    const hasFile = (e: DragEvent) => Array.from(e.dataTransfer?.types ?? []).includes("Files");
    const enter = (e: DragEvent) => { if (hasFile(e)) { depth++; setActive(true); } };
    const leave = () => { depth = Math.max(0, depth - 1); if (depth === 0) setActive(false); };
    const over = (e: DragEvent) => { if (hasFile(e)) e.preventDefault(); };
    const drop = (e: DragEvent) => {
      depth = 0; setActive(false);
      const f = e.dataTransfer?.files[0];
      if (f) { e.preventDefault(); startAudit(f); }
    };
    window.addEventListener("dragenter", enter);
    window.addEventListener("dragleave", leave);
    window.addEventListener("dragover", over);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragenter", enter);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("dragover", over);
      window.removeEventListener("drop", drop);
    };
  }, []);
  return (
    <AnimatePresence>
      {active && (
        <motion.div
          initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}
          className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-paper p-10"
        >
          <div className="flex h-full w-full flex-col items-center justify-center border-[3px] border-dashed border-signal">
            <p className="display text-[64px] text-center">Drop to audit</p>
            <p className="mt-4 text-[18px] text-mute">Apertus reads it, code checks every quote, Bitcoin keeps the fingerprint.</p>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

export function HomePage() {
  const [recent, setRecent] = useState<ProjectSummary[]>([]);
  useEffect(() => { research.projects().then((p) => setRecent(p.slice(0, 5))).catch(() => setRecent([])); }, []);

  return (
    <div className="mx-auto max-w-[1180px] px-5 pt-12 pb-20 sm:px-8">
      <PageDrop />
      <section>
        <h1 className="display text-[40px] sm:text-[56px] xl:text-[68px]">
          Verify the research.<br />Fund the science.<br />Preserve the evidence.
        </h1>
        <div className="mt-10 grid gap-10 lg:grid-cols-[1fr_420px] lg:items-start">
          <div>
            <p className="max-w-[58ch] text-[19px] leading-relaxed">
              Apertus reads a research document and reports how well its claims are supported, who paid for it and what a reviewer should ask.
              Code checks every quote against the text, and the result gets a fingerprint on Bitcoin so anyone can verify it later.
            </p>
            <HeroDrop />
            <a href="#/sfs" className="mt-4 inline-block text-[15px] font-semibold underline decoration-[1.5px] underline-offset-4 hover:text-signal">Or ask the SFS product assistant</a>
          </div>
          <Specimen />
        </div>
      </section>

      <section className="mt-20 grid border-t-[3px] border-ink md:grid-cols-2">
        <a href="#/audit" className="group py-7 md:border-r-[1.5px] md:border-ink md:pr-10">
          <p className="text-[13px] text-mute">Module for research</p>
          <h2 className="display-m mt-1 text-[30px] group-hover:text-signal">Research audit</h2>
          <p className="mt-3 max-w-[52ch] text-[16px] leading-relaxed">Upload a paper or proposal to check its evidence, funding, conflicts of interest and technical data against its own text. Or enter a DOI to check its claims against the works it cites, retractions and funder registries.</p>
          <p className="mt-4 flex gap-5 text-[15px] font-semibold">
            <span className="underline decoration-[1.5px] underline-offset-4">Audit a PDF</span>
            <span role="link" tabIndex={0} onClick={(e) => { e.preventDefault(); window.location.hash = "/paper"; }} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); window.location.hash = "/paper"; } }} className="underline decoration-[1.5px] underline-offset-4 hover:text-signal">Check a DOI</span>
          </p>
        </a>
        <a href="#/sfs" className="group py-7 md:pl-10">
          <p className="text-[13px] text-mute">Module for industry, ready to use</p>
          <h2 className="display-m mt-1 text-[30px] group-hover:text-signal">SFS product knowledge</h2>
          <p className="mt-3 max-w-[52ch] text-[16px] leading-relaxed">Answers from 819 SFS technical documents in German, English, French and Italian, with the source page for every statement, and a clear "not in the documents" when the answer is not there.</p>
          <p className="mt-4 text-[15px] font-semibold underline decoration-[1.5px] underline-offset-4">Ask a product question</p>
        </a>
      </section>

      <section className="mt-14">
        <h2 className="display-m mb-6 text-[26px]">How an audit works</h2>
        <ol className="grid gap-x-6 gap-y-8 sm:grid-cols-2 lg:grid-cols-5">
          {STEPS.map((s, i) => (
            <li key={s.title} className="rule pt-3">
              <p className={`display text-[44px] ${i === 2 ? "text-signal" : ""}`}>{i + 1}</p>
              <p className="mt-3 text-[16px] font-bold">{s.title}</p>
              <p className="mt-1 text-[14px] leading-relaxed text-mute">{s.text}</p>
            </li>
          ))}
        </ol>
      </section>

      <section className="mt-16">
        <div className="mb-3 flex items-baseline justify-between">
          <h2 className="display-m text-[26px]">Recent audits</h2>
          <div className="flex gap-5 text-[15px] font-semibold">
            <a href="#/verify" className="underline decoration-[1.5px] underline-offset-4 hover:text-signal">Verify a document</a>
            <a href="#/fund" className="underline decoration-[1.5px] underline-offset-4 hover:text-signal">Fund research</a>
          </div>
        </div>
        {recent.length === 0 ? (
          <p className="rule pt-4 text-[15px] text-mute">No audits yet. Upload the first research document.</p>
        ) : (
          <ul className="border-t-[3px] border-ink">
            {recent.map((p) => (
              <li key={p.id} className="border-b border-line">
                <a href={`#/project/${p.id}`} className="group grid grid-cols-[44px_1fr_auto] items-center gap-4 py-3.5">
                  <Fingerprint hash={p.document_sha256} size={36} />
                  <div className="min-w-0">
                    <p className="truncate text-[16px] font-semibold group-hover:text-signal">{p.title}</p>
                    <p className="text-[13px] text-mute">{p.filename}, {when(p.created_at)}</p>
                  </div>
                  <div className="flex items-center gap-4">
                    {p.campaign && <span className="text-[13px] tabular-nums">{Math.round((p.campaign.raised_chf / p.campaign.goal_chf) * 100)}% funded</span>}
                    {p.assessment && <Badge cls={ASSESSMENT[p.assessment.assessment]?.cls ?? ""}>{ASSESSMENT[p.assessment.assessment]?.label ?? p.assessment.assessment}</Badge>}
                  </div>
                </a>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
