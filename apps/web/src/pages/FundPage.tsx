import { useEffect, useState } from "react";
import { research } from "../audit/api";
import type { ProjectSummary } from "../audit/types";
import { ASSESSMENT, Badge, chf, Fingerprint } from "../audit/ui";

export function FundPage() {
  const [projects, setProjects] = useState<ProjectSummary[]>();
  useEffect(() => { research.projects().then(setProjects).catch(() => setProjects([])); }, []);

  const open = projects?.filter((p) => p.campaign) ?? [];
  const candidates = projects?.filter((p) => !p.campaign) ?? [];

  return (
    <div className="mx-auto max-w-[1180px] px-8 pt-12 pb-20">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <h1 className="display text-[52px]">Fund research</h1>
        <span className="bg-wash px-2 py-1 text-[13px] font-semibold">Demo, no real payments</span>
      </div>
      <p className="mt-5 max-w-[64ch] text-[18px] leading-relaxed">
        Every campaign belongs to an audited document. Backers see the evidence, who funded the work so far and the open questions before they contribute.
      </p>

      <section className="mt-12">
        <h2 className="display-m mb-4 text-[26px]">Open campaigns</h2>
        {open.length === 0 ? <p className="rule pt-4 text-[15px] text-mute">No campaigns yet. Open one from an audit report.</p> : (
          <div className="grid border-t-[3px] border-ink md:grid-cols-2">
            {open.map((p, i) => {
              const c = p.campaign!;
              const pct = Math.min(100, (c.raised_chf / c.goal_chf) * 100);
              const a = p.assessment ? ASSESSMENT[p.assessment.assessment] : undefined;
              return (
                <a key={p.id} href={`#/project/${p.id}`} className={`group border-b border-line py-6 ${open.length > 1 && i % 2 === 0 ? "md:border-r-[1.5px] md:border-r-ink md:pr-8" : i % 2 === 1 ? "md:pl-8" : ""}`}>
                  <div className="flex items-center gap-3">
                    <Fingerprint hash={p.document_sha256} size={32} />
                    {a && <Badge cls={a.cls}>{a.label}</Badge>}
                  </div>
                  <p className="mt-3 line-clamp-2 text-[19px] font-semibold leading-snug group-hover:text-signal">{p.title}</p>
                  <p className="display mt-4 text-[36px] tabular-nums">{chf(c.raised_chf)}</p>
                  <p className="text-[14px] text-mute">of {chf(c.goal_chf)} from {c.backers} backer{c.backers === 1 ? "" : "s"}</p>
                  <div className="mt-3 h-3 bg-wash"><div className="h-full bg-ink" style={{ width: `${pct}%` }} /></div>
                </a>
              );
            })}
          </div>
        )}
      </section>

      {candidates.length > 0 && (
        <section className="mt-14">
          <h2 className="display-m mb-4 text-[26px]">Audited, without a campaign</h2>
          <ul className="border-t-[3px] border-ink">
            {candidates.map((p) => (
              <li key={p.id} className="border-b border-line">
                <a href={`#/project/${p.id}`} className="group flex items-center gap-4 py-3.5">
                  <Fingerprint hash={p.document_sha256} size={32} />
                  <span className="min-w-0 flex-1 truncate text-[16px] group-hover:text-signal">{p.title}</span>
                  <span className="shrink-0 text-[14px] font-semibold underline decoration-[1.5px] underline-offset-4">Open a campaign</span>
                </a>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
