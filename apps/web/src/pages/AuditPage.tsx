import { motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";
import { research, sha256Hex } from "../audit/api";
import { takePendingFile } from "../audit/pending";
import type { Project } from "../audit/types";
import { Button, DropZone, Fingerprint, Hash } from "../audit/ui";
import { go } from "../router";

const STAGES = [
  "Reading the document",
  "Apertus 70B assesses claims, methods, sources and funding",
  "Checking every quote against the document",
  "Timestamping the fingerprint on Bitcoin",
];

interface Quote { text: string; found: boolean; label: string }

function quotesOf(p: Project): Quote[] {
  const r = p.report;
  return [
    ...r.claims.filter((c) => c.evidence_quote).map((c) => ({ text: c.evidence_quote, found: c.quote_found, label: c.claim })),
    ...r.technical_data.filter((t) => t.quote).map((t) => ({ text: t.quote, found: t.quote_found, label: `${t.parameter}: ${t.value} ${t.unit ?? ""}` })),
  ];
}

/** The one orchestrated moment: quotes are checked against the document one by one. */
function QuoteCheck({ project }: { project: Project }) {
  const still = useReducedMotion();
  const quotes = quotesOf(project);
  const [shown, setShown] = useState(still ? quotes.length : 0);
  useEffect(() => {
    if (still || shown >= quotes.length) return;
    const t = setTimeout(() => setShown((n) => n + 1), 520);
    return () => clearTimeout(t);
  }, [shown, quotes.length, still]);
  const done = shown >= quotes.length;
  const found = quotes.slice(0, shown).filter((q) => q.found).length;
  const missing = quotes.slice(0, shown).length - found;

  return (
    <section className="mt-10">
      <div className="rule flex items-end justify-between gap-6 pt-3">
        <div>
          <h2 className="display-m text-[26px]">Every quote, checked against the text</h2>
          <p className="mt-1 text-[15px] text-mute">Apertus cited these passages as evidence. Code looks for each one in the document.</p>
        </div>
        <p className="display shrink-0 text-[56px] tabular-nums" aria-live="polite">
          {found}<span className="text-mute">/{quotes.length}</span>
        </p>
      </div>
      <ul className="mt-2">
        {quotes.slice(0, shown).map((q, i) => (
          <motion.li
            key={i}
            initial={still ? false : { opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.25 }}
            className="grid grid-cols-[110px_1fr] gap-4 border-b border-line py-3"
          >
            <span className={`h-fit px-2 py-0.5 text-center text-[13px] font-semibold ${q.found ? "bg-ink text-paper" : "bg-signal text-paper"}`}>
              {q.found ? "Found" : "Not in text"}
            </span>
            <div className="min-w-0">
              <p className={`text-[15px] leading-snug ${q.found ? "" : "text-signal line-through decoration-[1.5px]"}`}>"{q.text}"</p>
              <p className="mt-0.5 text-[13px] text-mute">{q.label}</p>
            </div>
          </motion.li>
        ))}
      </ul>
      {done && (
        <motion.div initial={still ? false : { opacity: 0 }} animate={{ opacity: 1 }} className="mt-6 flex flex-wrap items-center justify-between gap-4 bg-wash p-5">
          <div className="flex items-center gap-4">
            <Fingerprint hash={project.record_sha256} size={48} mark />
            <p className="text-[15px] leading-snug">
              {missing > 0 ? <><b className="text-signal">{missing} quote{missing > 1 ? "s" : ""} not found</b>; the claims they were meant to support are marked unverified. </> : "All quotes were found in the document. "}
              The audit record is {project.anchor.status === "pending" ? "submitted for a Bitcoin timestamp" : project.anchor.status === "confirmed" ? "timestamped on Bitcoin" : "saved; Bitcoin timestamping is not available right now"}.
            </p>
          </div>
          <Button onClick={() => go(`/project/${project.id}`)}>Open the full report</Button>
        </motion.div>
      )}
    </section>
  );
}

export function AuditPage() {
  const [file, setFile] = useState<File>();
  const [sha, setSha] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [stage, setStage] = useState(0);
  const [error, setError] = useState<string>();
  const [result, setResult] = useState<Project>();

  useEffect(() => {
    if (!busy) return;
    setStage(0);
    // the backend does all steps in one request; move the labels on while we wait
    const timers = [1500, 9000, 30000].map((ms, i) => setTimeout(() => setStage(i + 1), ms));
    return () => timers.forEach(clearTimeout);
  }, [busy]);

  async function choose(f: File) {
    setFile(f); setError(undefined); setResult(undefined);
    setSha(await sha256Hex(f));
  }

  async function run(target = file) {
    if (!target) return;
    setBusy(true); setError(undefined);
    try { setResult(await research.audit(target)); }
    catch (e) { setError((e as Error).message); }
    finally { setBusy(false); }
  }

  // A file dropped on the home page starts its audit immediately
  useEffect(() => {
    const f = takePendingFile();
    if (f) { choose(f); run(f); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="mx-auto max-w-[920px] px-8 pt-12 pb-20">
      <h1 className="display text-[52px]">Audit a research document</h1>
      <p className="mt-5 max-w-[64ch] text-[18px] leading-relaxed">
        Apertus does not decide whether research is true. It shows how well the document supports its own claims, where the gaps are, who paid for the work and what a reviewer should ask.
      </p>

      {!busy && !result && <div className="mt-8"><DropZone onFile={choose} accept=".pdf,.txt,.md,application/pdf,text/plain" hint="PDF with a text layer, TXT or Markdown, up to 25 MB" /></div>}

      {file && (
        <div className="rule mt-8 flex items-start gap-5 pt-4">
          {sha ? <Fingerprint hash={sha} size={56} /> : <div className="h-14 w-14 bg-wash" />}
          <div className="min-w-0 flex-1">
            <p className="truncate text-[18px] font-semibold">{file.name}</p>
            <p className="text-[13px] text-mute">{(file.size / 1024).toFixed(0)} KB</p>
            {sha && <div className="mt-2"><Hash label="SHA-256, computed in your browser" value={sha} /></div>}
          </div>
          {!busy && !result && <Button onClick={() => run()}>Run audit</Button>}
        </div>
      )}

      {busy && (
        <ol className="mt-8 grid gap-6 sm:grid-cols-4" aria-live="polite">
          {STAGES.map((s, i) => (
            <li key={s} className={`border-t-[3px] pt-3 transition-colors duration-500 ${i < stage ? "border-ink" : i === stage ? "border-signal" : "border-line"}`}>
              <p className={`display text-[34px] ${i === stage ? "text-signal" : i < stage ? "" : "text-line"}`}>{i + 1}</p>
              <p className={`mt-2 text-[14px] leading-snug ${i <= stage ? "text-ink" : "text-mute"}`}>{s}</p>
              {i === stage && <motion.div className="mt-3 h-[3px] bg-signal" initial={{ width: "0%" }} animate={{ width: "100%" }} transition={{ duration: 8, ease: "linear", repeat: Infinity }} />}
            </li>
          ))}
        </ol>
      )}
      {busy && <p className="mt-6 text-[14px] text-mute">A long paper takes one to two minutes with the 70B model.</p>}

      {error && <p className="mt-6 border-l-[3px] border-signal bg-wash px-4 py-3 text-[15px]">{error}</p>}

      {result && <QuoteCheck project={result} />}

      <p className="mt-12 max-w-[70ch] text-[13px] leading-relaxed text-mute">
        The document stays on the server that runs this platform. Only the SHA-256 fingerprint of the audit record goes to the OpenTimestamps calendar; the document itself is never put on a blockchain.
      </p>
    </div>
  );
}
