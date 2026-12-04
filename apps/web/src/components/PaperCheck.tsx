import { AlertTriangle, ArrowUp, Check, CircleHelp, ExternalLink, FileCheck2, Landmark, Link2, Loader2, ShieldCheck, Sparkles, X } from "lucide-react";
import { useState } from "react";
import { addPledge, checkPaper, getPledges, proofHref, stampedHref, type PaperReport, type PledgeBoard, type ProofInfo, type Verdict } from "../api/research";

const EXAMPLES = [
  { label: "Attention Is All You Need (arXiv 1706.03762)", value: "arXiv:1706.03762" },
  { label: "AlphaFold 2 (Nature 2021)", value: "10.1038/s41586-021-03819-2" },
  { label: "Paste any DOI or arXiv link", value: "" },
];

const VERDICT: Record<Verdict, { label: string; cls: string; Icon: typeof Check }> = {
  supported: { label: "Supported by cited work", cls: "bg-emerald-50 text-emerald-800 ring-emerald-200", Icon: Check },
  partially_supported: { label: "Partly supported", cls: "bg-teal-50 text-teal-800 ring-teal-200", Icon: Check },
  contradicted: { label: "Contradicted by cited work", cls: "bg-rose-50 text-rose-800 ring-rose-200", Icon: X },
  insufficient_evidence: { label: "Not confirmed by abstracts", cls: "bg-amber-50 text-amber-800 ring-amber-200", Icon: CircleHelp },
  own_result: { label: "Paper's own result", cls: "bg-sky-50 text-sky-800 ring-sky-200", Icon: Sparkles },
};

export function PaperCheck() {
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [report, setReport] = useState<PaperReport>();
  const [board, setBoard] = useState<PledgeBoard>();

  async function run(paper: string) {
    const p = paper.trim();
    if (!p || busy) return;
    setInput(p);
    setBusy(true);
    setError(undefined);
    setReport(undefined);
    setBoard(undefined);
    try {
      const r = await checkPaper(p);
      setReport(r);
      setBoard(await getPledges(r.doi).catch(() => undefined));
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex-1 overflow-y-auto px-8 py-6">
        <div className="mx-auto max-w-4xl space-y-5">
          <div className={report || busy ? "" : "pt-10"}>
            <h2 className="mb-2 text-2xl font-semibold tracking-tight">Paper Check</h2>
            <p className="mb-4 text-slate-500">
              The same rule as for SFS documents, applied to research: every claim should trace to a source. Checks claims against the cited works,
              compares declared funding with registry data, and timestamps the report in Bitcoin, all with free, open services.
            </p>
            <form onSubmit={(e) => { e.preventDefault(); run(input); }} className="flex items-center gap-2 rounded-xl border border-slate-300 bg-white px-3 py-2 shadow-sm focus-within:border-teal-600 focus-within:ring-2 focus-within:ring-teal-600/15">
              <input value={input} onChange={(e) => setInput(e.target.value)} placeholder="DOI or arXiv ID, e.g. 10.1038/s41586-021-03819-2 or arXiv:1706.03762" className="flex-1 bg-transparent py-1.5 text-[15px] outline-none placeholder:text-slate-400" />
              <button type="submit" disabled={!input.trim() || busy} className="rounded-lg bg-teal-700 p-2 text-white hover:bg-teal-800 disabled:opacity-30" title="Check paper">
                {busy ? <Loader2 className="h-4 w-4 animate-spin" /> : <ArrowUp className="h-4 w-4" />}
              </button>
            </form>
            {!report && !busy && (
              <div className="mt-3 flex flex-wrap gap-2 text-sm">
                {EXAMPLES.filter((e) => e.value).map((ex) => (
                  <button key={ex.value} onClick={() => run(ex.value)} className="rounded-full border border-slate-200 bg-white px-3 py-1.5 text-slate-700 hover:border-teal-300 hover:bg-teal-50/40">{ex.label}</button>
                ))}
              </div>
            )}
          </div>

          {busy && (
            <div className="rounded-xl border border-slate-200 bg-white p-6 text-sm text-slate-600 shadow-sm">
              <p className="mb-3 inline-flex items-center gap-2 font-medium"><Loader2 className="h-4 w-4 animate-spin" /> Checking the paper… usually 1–3 minutes</p>
              <ol className="list-decimal space-y-1 pl-5 text-slate-500">
                <li>Metadata, references and funders from OpenAlex and Crossref</li>
                <li>Open-access full text, read with Docling</li>
                <li>Key claims and funding statement extracted by Apertus</li>
                <li>Each claim compared with the abstracts of the closest cited works</li>
                <li>Report timestamped in Bitcoin (OpenTimestamps)</li>
              </ol>
            </div>
          )}

          {error && <p className="rounded-lg bg-rose-50 px-4 py-3 text-sm text-rose-800">{error}</p>}

          {report && <Report report={report} />}
          {report && <Pledges doi={report.doi} board={board} onChange={setBoard} />}
        </div>
      </div>
      <p className="border-t border-slate-200 bg-white px-8 py-2 text-center text-[11px] text-slate-400">
        Automated screening, not peer review. Claims are checked against abstracts of cited works; funding data comes from public registries and may be incomplete.
      </p>
    </div>
  );
}

function Report({ report }: { report: PaperReport }) {
  const background = report.claims.filter((c) => c.kind !== "finding");
  const supported = background.filter((c) => c.verdict === "supported" || c.verdict === "partially_supported").length;
  const f = report.funding;
  return (
    <>
      <section className="rounded-xl border border-slate-200 bg-white p-6 shadow-sm">
        <div className="mb-2 flex flex-wrap items-center gap-2 text-xs">
          {report.is_retracted ? (
            <span className="inline-flex items-center gap-1 rounded-full bg-rose-50 px-2.5 py-1 font-semibold text-rose-700 ring-1 ring-rose-200"><AlertTriangle className="h-3.5 w-3.5" /> Retracted</span>
          ) : (
            <span className="inline-flex items-center gap-1 rounded-full bg-emerald-50 px-2.5 py-1 font-semibold text-emerald-700 ring-1 ring-emerald-200"><Check className="h-3.5 w-3.5" /> Not retracted</span>
          )}
          <span className="rounded-full bg-slate-100 px-2.5 py-1 text-slate-600">{report.full_text_used ? "Full text read" : "Abstract only"}</span>
          <a href={`https://doi.org/${report.doi}`} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 text-teal-700 hover:underline">doi:{report.doi} <ExternalLink className="h-3 w-3" /></a>
        </div>
        <h3 className="text-xl font-semibold tracking-tight">{report.title}</h3>
        <p className="mt-1 text-sm text-slate-500">{report.authors.slice(0, 6).join(", ")}{report.authors.length > 6 ? ` +${report.authors.length - 6}` : ""} · {report.venue || "venue unknown"} · {report.year ?? ""}</p>
        <div className="mt-4 grid grid-cols-2 gap-3 text-sm sm:grid-cols-4">
          <Stat label="background claims supported" value={`${supported} / ${background.length}`} />
          <Stat label="references (with abstract)" value={`${report.references.total} (${report.references.with_abstract})`} />
          <Stat label="retracted references" value={String(report.references.retracted.length)} warn={report.references.retracted.length > 0} />
          <Stat label="self-citations" value={String(report.references.self_citations)} />
        </div>
      </section>

      <section className="rounded-xl border border-slate-200 bg-white p-6 shadow-sm">
        <h4 className="mb-3 flex items-center gap-2 font-semibold"><FileCheck2 className="h-4 w-4 text-teal-700" /> Claims vs. cited works</h4>
        <div className="space-y-4">
          {report.claims.map((c, i) => {
            const v = VERDICT[c.verdict] ?? VERDICT.insufficient_evidence;
            return (
              <div key={i} className="border-l-2 border-slate-200 pl-4">
                <div className="mb-1 flex flex-wrap items-center gap-2">
                  <span className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-semibold ring-1 ${v.cls}`}><v.Icon className="h-3 w-3" /> {v.label}</span>
                  <span className="text-xs text-slate-400">{c.kind === "finding" ? "finding" : "background claim"}</span>
                </div>
                <p className="text-[15px] text-slate-800">{c.claim}</p>
                {c.explanation && <p className="mt-1 text-sm text-slate-500">{c.explanation}</p>}
                <ul className="mt-2 space-y-1 text-sm">
                  {c.evidence.map((r, j) => (
                    <li key={j} className="flex items-start gap-2">
                      <span className={`mt-1 h-2 w-2 shrink-0 rounded-full ${r.supports ? "bg-emerald-500" : "bg-slate-300"}`} title={r.supports ? "supports the claim" : "compared, does not support"} />
                      <span className="text-slate-600">
                        {r.doi ? <a href={`https://doi.org/${r.doi}`} target="_blank" rel="noreferrer" className="hover:text-teal-700 hover:underline">{r.title}</a> : r.title}
                        {r.year ? ` (${r.year})` : ""}{r.supports ? " — supports" : ""}
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            );
          })}
        </div>
      </section>

      <section className="rounded-xl border border-slate-200 bg-white p-6 shadow-sm">
        <h4 className="mb-3 flex items-center gap-2 font-semibold"><Landmark className="h-4 w-4 text-teal-700" /> Funding and interests</h4>
        <div className="grid gap-4 text-sm sm:grid-cols-2">
          <div>
            <p className="mb-1 font-medium text-slate-700">Stated in the paper</p>
            {f.statement ? <blockquote className="rounded bg-slate-50 p-3 text-slate-600">{f.statement}</blockquote> : <p className="text-slate-500">No funding statement found.</p>}
            {f.conflicts_statement && <p className="mt-2 text-slate-600"><span className="font-medium">Competing interests:</span> {f.conflicts_statement}</p>}
          </div>
          <div>
            <p className="mb-1 font-medium text-slate-700">Listed in registry metadata (OpenAlex, Crossref)</p>
            {f.in_metadata.length ? <p className="text-slate-600">{f.in_metadata.join(" · ")}</p> : <p className="text-slate-500">None listed.</p>}
          </div>
        </div>
        {(f.only_in_metadata.length > 0 || f.only_in_paper.length > 0) && (
          <div className="mt-4 rounded-lg bg-amber-50 p-3 text-sm text-amber-900">
            <p className="mb-1 inline-flex items-center gap-1.5 font-semibold"><AlertTriangle className="h-4 w-4" /> Disclosure mismatch, worth a closer look</p>
            {f.only_in_metadata.length > 0 && <p>In registry metadata but not named in the paper: {f.only_in_metadata.join(", ")}.</p>}
            {f.only_in_paper.length > 0 && <p>Named in the paper but missing from registry metadata: {f.only_in_paper.join(", ")}.</p>}
            <p className="mt-1 text-xs text-amber-800">Registries can be wrong too; this flags a difference, not misconduct.</p>
          </div>
        )}
      </section>

      {report.proof && <ProofCard proof={report.proof} what="This report" />}
      <p className="text-xs text-slate-400">{report.method} Model: {report.model}.</p>
    </>
  );
}

function Pledges({ doi, board, onChange }: { doi: string; board?: PledgeBoard; onChange: (b: PledgeBoard) => void }) {
  const [pledger, setPledger] = useState("");
  const [amount, setAmount] = useState("");
  const [purpose, setPurpose] = useState("Independent replication study");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  async function submit() {
    const value = Number(amount);
    if (!(value > 0)) { setError("Enter an amount in CHF."); return; }
    setBusy(true);
    setError(undefined);
    try {
      await addPledge({ doi, pledger, amount_chf: value, purpose });
      onChange(await getPledges(doi));
      setAmount("");
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="rounded-xl border border-slate-200 bg-white p-6 shadow-sm">
      <h4 className="mb-1 flex items-center gap-2 font-semibold"><Link2 className="h-4 w-4 text-teal-700" /> Fund follow-up research</h4>
      <p className="mb-4 text-sm text-slate-500">Pledges are public commitments, each timestamped in Bitcoin so nobody can quietly change them later. No money moves in this prototype; payouts by milestone are the next step.</p>
      <div className="mb-4 flex items-baseline gap-3">
        <span className="text-3xl font-semibold tabular-nums">CHF {(board?.total_chf ?? 0).toLocaleString("de-CH", { minimumFractionDigits: 0 })}</span>
        <span className="text-sm text-slate-500">pledged by {board?.pledges.length ?? 0}</span>
      </div>
      <form onSubmit={(e) => { e.preventDefault(); submit(); }} className="grid gap-2 sm:grid-cols-[1fr_120px_1.4fr_auto]">
        <input value={pledger} onChange={(e) => setPledger(e.target.value)} placeholder="Name or lab (optional)" className="rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-600" />
        <input value={amount} onChange={(e) => setAmount(e.target.value)} inputMode="decimal" placeholder="CHF" className="rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-600" />
        <input value={purpose} onChange={(e) => setPurpose(e.target.value)} placeholder="Purpose" className="rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-600" />
        <button disabled={busy} className="rounded-lg bg-teal-700 px-4 py-2 text-sm font-medium text-white hover:bg-teal-800 disabled:opacity-40">{busy ? "Stamping…" : "Pledge"}</button>
      </form>
      {error && <p className="mt-2 text-sm text-rose-700">{error}</p>}
      {board && board.pledges.length > 0 && (
        <ul className="mt-4 divide-y divide-slate-100 text-sm">
          {board.pledges.slice().reverse().map((p, i) => (
            <li key={i} className="flex flex-wrap items-center justify-between gap-2 py-2">
              <span><span className="font-medium">{p.pledger}</span> · CHF {p.amount_chf.toLocaleString("de-CH")} · <span className="text-slate-500">{p.purpose}</span></span>
              <span className="text-xs text-slate-400">
                {new Date(p.created_at * 1000).toLocaleString()}
                {p.proof && <> · <a href={proofHref(p.proof)} className="text-teal-700 hover:underline">proof</a></>}
              </span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function ProofCard({ proof, what }: { proof: ProofInfo; what: string }) {
  return (
    <section className="rounded-xl border border-teal-200 bg-teal-50/50 p-6">
      <h4 className="mb-2 flex items-center gap-2 font-semibold text-teal-900"><ShieldCheck className="h-4 w-4" /> Timestamped in Bitcoin</h4>
      <p className="text-sm text-teal-900/80">{what} was hashed and submitted to {proof.calendars.length} OpenTimestamps calendars. Within a few hours the hash is anchored in a Bitcoin block; from then on anyone can prove the report existed unchanged at this time, with no wallet or fees. To verify, drop both files below on opentimestamps.org.</p>
      <p className="mt-3 break-all rounded bg-white/70 px-3 py-2 font-mono text-xs text-slate-700">sha256 {proof.sha256}</p>
      <div className="mt-3 flex flex-wrap gap-3 text-sm">
        <a href={proofHref(proof)} className="inline-flex items-center gap-1 rounded-lg bg-teal-700 px-3 py-1.5 font-medium text-white hover:bg-teal-800">Download proof (.ots)</a>
        <a href={stampedHref(proof)} className="inline-flex items-center gap-1 rounded-lg border border-teal-300 px-3 py-1.5 text-teal-800 hover:bg-white">Stamped report (.json)</a>
        <a href={proof.verify_at} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 rounded-lg border border-teal-300 px-3 py-1.5 text-teal-800 hover:bg-white">Verify at opentimestamps.org <ExternalLink className="h-3.5 w-3.5" /></a>
      </div>
    </section>
  );
}

function Stat({ label, value, warn }: { label: string; value: string; warn?: boolean }) {
  return (
    <div className={`rounded-lg px-3 py-2 ${warn ? "bg-rose-50" : "bg-slate-50"}`}>
      <p className={`text-lg font-semibold tabular-nums ${warn ? "text-rose-700" : "text-slate-800"}`}>{value}</p>
      <p className="text-xs text-slate-500">{label}</p>
    </div>
  );
}
