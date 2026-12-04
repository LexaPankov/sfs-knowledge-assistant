import { motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";
import { research } from "../audit/api";
import type { Project, Report, Support } from "../audit/types";
import { ASSESSMENT, Badge, Button, chf, Fingerprint, Hash, List, Section, SUPPORT, when } from "../audit/ui";

export function ProjectPage({ id }: { id: string }) {
  const [project, setProject] = useState<Project>();
  const [error, setError] = useState<string>();
  const [checked, setChecked] = useState(true);

  useEffect(() => {
    setProject(undefined);
    research.project(id).then(setProject).catch((e) => setError((e as Error).message));
  }, [id]);

  if (error) return <p className="mx-auto max-w-3xl px-8 py-12 text-[16px] text-signal">{error}</p>;
  if (!project) return <div className="mx-auto max-w-[1180px] px-8 py-12"><div className="h-10 w-2/3 animate-pulse bg-wash" /></div>;

  const r = project.report;
  const overall = ASSESSMENT[r.overall?.assessment] ?? ASSESSMENT.insufficient_information;

  return (
    <div className="mx-auto max-w-[1180px] px-8 pt-10 pb-20">
      {r.mock_notice && (
        <p className="mb-6 border-l-[3px] border-signal bg-wash px-4 py-3 text-[15px]">
          Mock mode: your file was fingerprinted in the browser but not analysed. The report below is a fixed sample. Start the backend to audit the real document.
        </p>
      )}
      {r.document_type && /^other/i.test(r.document_type) && !r.mock_notice && (
        <p className="mb-6 border-l-[3px] border-signal bg-wash px-4 py-3 text-[15px]">
          This does not look like a research paper or proposal ({r.document_type}). The audit below may not be meaningful.
        </p>
      )}

      <header>
        <p className="text-[14px] text-mute">Audited {when(project.created_at)}, {project.document.filename}</p>
        <h1 className="display-m mt-2 max-w-[28ch] text-[38px]">{project.title}</h1>
      </header>

      <CheckToggle checked={checked} onChange={setChecked} downgraded={r.claims.filter((c) => c.support_model).length} />
      <EvidenceStrip report={r} overall={overall} checked={checked} />

      <div className="mt-12 grid gap-x-14 gap-y-12 lg:grid-cols-[1fr_340px]">
        <div className="space-y-12">
          <Section title="Summary">
            <p className="max-w-[68ch] text-[17px] leading-relaxed">{r.summary}</p>
            <p className="mt-3 max-w-[68ch] text-[15px] leading-relaxed text-mute">{r.overall?.rationale}</p>
            {project.document.truncated_for_model && <p className="mt-3 text-[13px] text-mute">Long document: Apertus saw the beginning plus the funding, conflict and data sections.</p>}
          </Section>

          <Section title="Claims and their evidence">
            <ol className="divide-y divide-line">
              {r.claims.map((c, i) => {
                const level = checked ? c.support : ((c.support_model as Support | undefined) ?? c.support);
                const s = SUPPORT[level] ?? SUPPORT.unsupported;
                const failed = checked && c.evidence_quote && !c.quote_found;
                return (
                  <li key={i} className="grid grid-cols-[28px_1fr] gap-3 py-4">
                    <span className="display text-[22px] text-mute">{i + 1}</span>
                    <div>
                      <div className="flex flex-wrap items-center gap-2">
                        <Badge cls={`transition-colors duration-500 ${s.cls}`}>{s.label}</Badge>
                        {checked && c.support_model && <span className="text-[13px] text-signal">Apertus rated it {c.support_model}; downgraded because the quote is not in the document</span>}
                      </div>
                      <p className="mt-2 text-[17px] font-semibold leading-snug">{c.claim}</p>
                      {c.evidence_quote && (
                        <blockquote className={`mt-2 border-l-[3px] pl-3 text-[15px] leading-snug transition-colors duration-500 ${failed ? "border-signal text-signal line-through decoration-[1.5px]" : "border-ink"}`}>
                          "{c.evidence_quote}"
                        </blockquote>
                      )}
                      <p className="mt-1 text-[13px] text-mute">
                        {!checked ? "Taken as given by the model." : c.evidence_quote ? (c.quote_found ? "Quote found in the document." : "Quote not found in the document.") : "No supporting passage given."} {c.comment}
                      </p>
                    </div>
                  </li>
                );
              })}
            </ol>
          </Section>

          <Section title="Funding and conflicts of interest">
            <div className="grid gap-6 sm:grid-cols-2">
              <div><p className="mb-1.5 text-[14px] text-mute">Funders named in the text</p><List items={r.funding.funders} empty="Not stated" /></div>
              <div><p className="mb-1.5 text-[14px] text-mute">Declared conflicts</p><List items={r.funding.conflicts} empty="Not stated" /></div>
            </div>
            {r.funding.disclosure && <blockquote className="mt-4 border-l-[3px] border-ink pl-3 text-[15px] leading-snug">"{r.funding.disclosure}"</blockquote>}
            {r.funding.concerns && r.funding.concerns.length > 0 && (
              <div className="mt-5"><p className="mb-1.5 text-[14px] font-semibold">Questions about the funder's influence</p><List items={r.funding.concerns} /></div>
            )}
            <div className="mt-5 flex flex-wrap gap-x-5 gap-y-1 border-t border-line pt-3 text-[13px]">
              {([
                ["Funding statement", r.signals.funding_statement_present],
                ["Conflict-of-interest statement", r.signals.conflict_of_interest_statement_present],
                ["Data availability", r.signals.data_availability_statement_present],
                ["Ethics approval", r.signals.ethics_statement_present],
              ] as const).map(([label, ok]) => (
                <span key={label} className={ok ? "" : "text-mute"}>{ok ? "Has" : "No"} {label.toLowerCase()}</span>
              ))}
              <span className="text-mute">(found by code, not by the model)</span>
            </div>
          </Section>

          <Section title="Technical data">
            {r.technical_data.length === 0 ? <p className="text-[15px] text-mute">No quantitative data extracted.</p> : (
              <table className="w-full text-left text-[15px]">
                <thead><tr className="border-b-[1.5px] border-ink text-[13px] text-mute"><th className="py-1.5 pr-4 font-medium">Parameter</th><th className="py-1.5 pr-4 font-medium">Value</th><th className="py-1.5 font-medium">From the text</th></tr></thead>
                <tbody>
                  {r.technical_data.map((t, i) => (
                    <tr key={i} className="border-b border-line align-top">
                      <td className="py-2.5 pr-4 font-semibold">{t.parameter}</td>
                      <td className="py-2.5 pr-4 whitespace-nowrap tabular-nums">{t.value} {t.unit}</td>
                      <td className={`py-2.5 text-[14px] ${t.quote_found ? "text-mute" : "text-signal line-through"}`}>"{t.quote}"</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </Section>

          <div className="grid gap-x-10 gap-y-12 md:grid-cols-2">
            <Section title="Methodology">
              <dl className="space-y-2.5 text-[15px] leading-snug">
                {r.methodology.design && <div><dt className="text-[13px] text-mute">Design</dt><dd>{r.methodology.design}</dd></div>}
                {r.methodology.sample && <div><dt className="text-[13px] text-mute">Sample</dt><dd>{r.methodology.sample}</dd></div>}
                {r.methodology.reproducibility && <div><dt className="text-[13px] text-mute">Reproducibility</dt><dd>{r.methodology.reproducibility}</dd></div>}
              </dl>
              <div className="mt-4"><List items={r.methodology.issues} empty="No issues noted" /></div>
            </Section>
            <Section title="Sources and citations">
              <p className="text-[15px] leading-snug">{r.sources.assessment}</p>
              <div className="mt-4"><List items={r.sources.issues} empty="No issues noted" /></div>
              <p className="mt-4 text-[13px] text-mute">Code found {r.signals.numbered_reference_lines} numbered references and {r.signals.doi_mentions} DOIs.</p>
            </Section>
            <Section title="Contradictions"><List items={r.contradictions} empty="None found" /></Section>
            <Section title="Limitations"><List items={r.limitations} /></Section>
          </div>

          <Section title="Questions for human reviewers"><List items={r.questions_for_reviewers} /></Section>
          <p className="max-w-[70ch] text-[13px] leading-relaxed text-mute">
            This audit assesses the evidence presented in the document. It is not peer review and does not establish whether the findings are true. A missing conflict-of-interest statement does not prove there is no conflict.
          </p>
        </div>

        <aside className="space-y-12">
          <IntegrityChain project={project} />
          <Funding project={project} onChange={setProject} />
        </aside>
      </div>
    </div>
  );
}

/** Switch between what the model said and what survives the code check. */
function CheckToggle({ checked, onChange, downgraded }: { checked: boolean; onChange: (v: boolean) => void; downgraded: number }) {
  const opt = (v: boolean, label: string) => (
    <button
      type="button"
      onClick={() => onChange(v)}
      aria-pressed={checked === v}
      className={`px-4 py-2 text-[14px] font-semibold transition-colors ${checked === v ? "bg-ink text-paper" : "text-ink hover:bg-wash"}`}
    >
      {label}
    </button>
  );
  return (
    <div className="mt-8 flex flex-wrap items-center gap-4">
      <div className="inline-flex ring-[1.5px] ring-ink" role="group" aria-label="Report view">
        {opt(false, "Apertus alone")}
        {opt(true, "After the code check")}
      </div>
      <p className="text-[14px] text-mute">
        {checked
          ? downgraded > 0 ? `The check overruled the model on ${downgraded} claim${downgraded > 1 ? "s" : ""}.` : "The check confirmed every quote the model gave."
          : "This is what a chatbot would show you: every rating taken at face value."}
      </p>
    </div>
  );
}

/** Quote score plus one segment per claim, by support level. */
function EvidenceStrip({ report: r, overall, checked }: { report: Report; overall: { label: string; cls: string }; checked: boolean }) {
  const still = useReducedMotion();
  const levelOf = (c: Report["claims"][number]) => (checked ? c.support : ((c.support_model as Support | undefined) ?? c.support));
  const counts = (["strong", "moderate", "weak", "unsupported", "unverified"] as Support[])
    .map((k) => ({ k, n: r.claims.filter((c) => levelOf(c) === k).length }))
    .filter((x) => x.n > 0);
  return (
    <div className="mt-4 grid gap-8 border-y-[3px] border-ink py-6 md:grid-cols-[minmax(240px,auto)_1fr]">
      <div className="md:border-r-[1.5px] md:border-ink md:pr-10">
        <motion.p key={String(checked)} initial={still ? false : { opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} className="display text-[72px] tabular-nums">
          {checked ? <>{r.quote_check.found_verbatim}<span className="text-mute">/{r.quote_check.checked}</span></> : <span className="text-line">?</span>}
        </motion.p>
        <p className="mt-1 text-[14px]">{checked ? "quotes found verbatim in the document" : "quotes not checked against the document"}</p>
      </div>
      <div className="flex flex-col justify-between gap-4">
        <div className="flex flex-wrap items-center gap-3">
          <Badge cls={overall.cls}>{overall.label}</Badge>
          <span className="text-[14px] text-mute">{r.claims.length} claims assessed by {r.model}</span>
        </div>
        <div>
          <div className="flex h-7 gap-[3px]" role="img" aria-label={counts.map((c) => `${c.n} ${SUPPORT[c.k].label.toLowerCase()}`).join(", ")}>
            {r.claims.map((c, i) => (
              <motion.div
                key={i}
                className={`h-full flex-1 transition-colors duration-700 ${SUPPORT[levelOf(c)]?.bar ?? "bg-line"}`}
                initial={still ? false : { scaleY: 0 }}
                animate={{ scaleY: 1 }}
                transition={{ delay: 0.15 + i * 0.12, duration: 0.3 }}
                style={{ originY: 1, transitionDelay: `${i * 120}ms` }}
                title={`${SUPPORT[levelOf(c)]?.label}: ${c.claim}`}
              />
            ))}
          </div>
          <div className="mt-2 flex flex-wrap gap-x-5 gap-y-1 text-[13px]">
            {counts.map((c) => (
              <span key={c.k} className="flex items-center gap-1.5"><span className={`h-2.5 w-2.5 ${SUPPORT[c.k].bar}`} />{c.n} {SUPPORT[c.k].label.toLowerCase()}</span>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

function IntegrityChain({ project }: { project: Project }) {
  const a = project.anchor;
  const ots = research.otsUrl(project.id);
  const anchorText = a.status === "pending" ? "Submitted, waiting for a Bitcoin block (a few hours)"
    : a.status === "confirmed" ? "Confirmed in a Bitcoin block"
    : a.status === "disabled" ? "Timestamping is switched off" : "Timestamping failed; the record is saved locally";
  const links = [
    { name: "Document", hash: project.document.sha256 },
    { name: "Audit report", hash: project.report_sha256 },
    { name: "Record", hash: project.record_sha256, note: "document hash + report hash + model + time" },
  ];
  return (
    <Section title="Integrity chain">
      <ol className="relative">
        {links.map((l) => (
          <li key={l.name} className="relative grid grid-cols-[40px_1fr] gap-3 pb-5">
            <span className="absolute top-10 bottom-0 left-[19px] w-[1.5px] bg-ink" aria-hidden />
            <Fingerprint hash={l.hash} size={40} />
            <div className="min-w-0">
              <p className="text-[15px] font-semibold">{l.name}</p>
              <Hash value={l.hash} />
              {l.note && <p className="text-[12px] text-mute">{l.note}</p>}
            </div>
          </li>
        ))}
        <li className="grid grid-cols-[40px_1fr] gap-3">
          <span className={`flex h-10 w-10 items-center justify-center text-[18px] font-bold text-paper ${a.status === "failed" || a.status === "disabled" ? "bg-mute" : "bg-signal"}`}>₿</span>
          <div>
            <p className="text-[15px] font-semibold">Bitcoin, via {a.method}</p>
            <p className="text-[13px] leading-snug text-mute">{anchorText}</p>
          </div>
        </li>
      </ol>
      <div className="mt-5 flex flex-wrap gap-x-4 gap-y-2 text-[14px] font-semibold">
        <a href={research.recordUrl(project.id)} download="record.json" className="underline decoration-[1.5px] underline-offset-4 hover:text-signal">record.json</a>
        {ots && <a href={ots} download="record.json.ots" className="underline decoration-[1.5px] underline-offset-4 hover:text-signal">record.json.ots</a>}
        <a href="https://opentimestamps.org" target="_blank" rel="noreferrer" className="underline decoration-[1.5px] underline-offset-4 hover:text-signal">Verify at opentimestamps.org</a>
      </div>
      <a href="#/verify" className="mt-3 block text-[14px] text-mute underline underline-offset-4 hover:text-ink">Check whether a copy of this document was changed</a>
    </Section>
  );
}

function Funding({ project, onChange }: { project: Project; onChange: (p: Project) => void }) {
  const [goal, setGoal] = useState("20000");
  const [milestones, setMilestones] = useState("Replication study: 15000\nOpen data release: 5000");
  const [backer, setBacker] = useState("");
  const [amount, setAmount] = useState("100");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const c = project.campaign;
  const demo = <span className="bg-wash px-1.5 py-0.5 text-[12px] font-semibold">Demo, no real payments</span>;

  const act = async (fn: () => Promise<Project>) => {
    setBusy(true); setError(undefined);
    try { onChange(await fn()); } catch (e) { setError((e as Error).message); } finally { setBusy(false); }
  };
  const field = "mt-1 w-full border-[1.5px] border-ink bg-paper px-2.5 py-2 text-[15px] outline-none focus:border-signal";

  if (!c) {
    const parsed = milestones.split("\n").map((l) => l.split(":")).filter((p) => p[0]?.trim())
      .map(([t, a]) => ({ title: t.trim(), amount_chf: Number((a ?? "0").replace(/[^\d.]/g, "")) || 0 }));
    return (
      <Section title="Fund the next step" aside={demo}>
        <p className="mb-4 text-[15px] leading-snug">Open a campaign so backers can fund follow-up work, with milestones and a public ledger.</p>
        <label className="mb-3 block text-[13px] text-mute">Goal in CHF<input value={goal} onChange={(e) => setGoal(e.target.value)} inputMode="numeric" className={field} /></label>
        <label className="mb-4 block text-[13px] text-mute">Milestones, one per line as "title: CHF"<textarea value={milestones} onChange={(e) => setMilestones(e.target.value)} rows={3} className={field} /></label>
        <Button disabled={busy} onClick={() => act(() => research.openCampaign(project.id, Number(goal), parsed))}>Open campaign</Button>
        {error && <p className="mt-2 text-[13px] text-signal">{error}</p>}
      </Section>
    );
  }

  const pct = Math.min(100, (c.raised_chf / c.goal_chf) * 100);
  let cumulative = 0;
  return (
    <Section title="Funding" aside={demo}>
      <p className="display text-[40px] tabular-nums">{chf(c.raised_chf)}</p>
      <p className="text-[14px] text-mute">of {chf(c.goal_chf)} from {c.ledger.length} backer{c.ledger.length === 1 ? "" : "s"}</p>
      <div className="relative mt-4 h-3 bg-wash">
        <div className="h-full bg-ink transition-[width] duration-500" style={{ width: `${pct}%` }} />
        {c.milestones.slice(0, -1).map((m, i) => {
          cumulative += m.amount_chf;
          return <span key={i} className="absolute top-[-4px] h-5 w-[2px] bg-signal" style={{ left: `${Math.min(100, (cumulative / c.goal_chf) * 100)}%` }} aria-hidden />;
        })}
      </div>
      {c.milestones.length > 0 && (
        <ol className="mt-4 space-y-1.5 text-[14px]">
          {c.milestones.map((m, i) => (
            <li key={i} className="flex justify-between gap-3"><span>{i + 1}. {m.title}</span><span className="tabular-nums text-mute">{chf(m.amount_chf)}</span></li>
          ))}
        </ol>
      )}
      <form className="mt-5 flex gap-2" onSubmit={(e) => { e.preventDefault(); act(() => research.pledge(project.id, backer, Number(amount))); }}>
        <input value={backer} onChange={(e) => setBacker(e.target.value)} placeholder="Your name" aria-label="Your name" className="min-w-0 flex-1 border-[1.5px] border-ink px-2.5 py-2 text-[15px] outline-none focus:border-signal" />
        <input value={amount} onChange={(e) => setAmount(e.target.value)} inputMode="numeric" aria-label="Amount in CHF" className="w-20 border-[1.5px] border-ink px-2.5 py-2 text-[15px] tabular-nums outline-none focus:border-signal" />
        <Button type="submit" disabled={busy}>Back</Button>
      </form>
      {error && <p className="mt-2 text-[13px] text-signal">{error}</p>}
      {c.ledger.length > 0 && (
        <div className="mt-6">
          <p className="mb-2 text-[13px] text-mute">Ledger: each entry includes the hash of the one before; the first includes the audit record.</p>
          <ol>
            {[...c.ledger].reverse().map((e) => (
              <li key={e.index} className="grid grid-cols-[28px_1fr] gap-3 border-t border-line py-2.5">
                <Fingerprint hash={e.hash} size={28} />
                <div className="min-w-0">
                  <div className="flex justify-between text-[14px]"><span className="font-semibold">{e.backer}</span><span className="tabular-nums">{chf(e.amount_chf)}</span></div>
                  <p className="truncate font-mono text-[11px] text-mute">{e.hash}</p>
                </div>
              </li>
            ))}
          </ol>
        </div>
      )}
    </Section>
  );
}
