import { BookOpen, Boxes, Cpu, Database, FileText, Fingerprint, Layers, Quote, Route, Scale, ScanSearch, ShieldCheck, Sparkles, Timer, Zap } from "lucide-react";
import { useEffect, useState } from "react";
import type { PipelineTrace, TraceStep } from "../api/types";

// The pipeline every SFS question runs through (src/api.rs run_query).
// Used as the live skeleton while the answer is being produced; the real
// per-stage timings replace it when the response arrives.
const SKELETON: Pick<TraceStep, "id" | "label" | "service">[] = [
  { id: "input", label: "Input guard", service: "Axum API · Rust" },
  { id: "router", label: "Rule router", service: "src/router.rs" },
  { id: "cache", label: "Answer cache", service: "in-memory" },
  { id: "embed", label: "Embed question", service: "MLX · Qwen3-Embedding" },
  { id: "search", label: "Hybrid search", service: "Qdrant" },
  { id: "knowledge", label: "Product knowledge", service: "knowledge.json" },
  { id: "document", label: "Whole-document read", service: "Qdrant scroll" },
  { id: "context", label: "Context selection", service: "facts first" },
  { id: "generate", label: "Answer generation", service: "Apertus v1.5 70B" },
  { id: "citations", label: "Citation gate", service: "Rust" },
  { id: "verify", label: "Claim verifier", service: "Apertus · 2nd pass" },
  { id: "attribution", label: "Attribution guard", service: "Rust" },
];

const PHASES = [
  { name: "Understand", ids: ["input", "router", "cache"] },
  { name: "Retrieve", ids: ["embed", "search", "document"] },
  { name: "Compute", ids: ["knowledge", "context"] },
  { name: "Answer & verify", ids: ["generate", "citations", "verify", "attribution"] },
];

const ICON: Record<string, typeof Zap> = {
  input: ShieldCheck, router: Route, cache: Zap, embed: Cpu, search: Database, knowledge: BookOpen,
  document: FileText, context: Layers, generate: Sparkles, citations: Quote, verify: ScanSearch, attribution: Scale,
};

const STATE_STYLE: Record<string, { node: string; text: string; bar: string; label: string }> = {
  ok: { node: "border-cyan-400/60 bg-cyan-400/10 shadow-[0_0_18px_-4px] shadow-cyan-400/60", text: "text-cyan-300", bar: "from-cyan-400 to-sky-500", label: "done" },
  hit: { node: "border-emerald-400/70 bg-emerald-400/10 shadow-[0_0_18px_-4px] shadow-emerald-400/70", text: "text-emerald-300", bar: "from-emerald-400 to-teal-500", label: "hit" },
  flag: { node: "border-rose-500/80 bg-rose-500/15 shadow-[0_0_18px_-4px] shadow-rose-500/80", text: "text-rose-300", bar: "from-rose-500 to-red-600", label: "flagged" },
  skip: { node: "border-dashed border-slate-600 bg-slate-800/40", text: "text-slate-500", bar: "from-slate-600 to-slate-600", label: "skipped" },
};

const PATH_LABEL: Record<string, string> = {
  rules: "SFS rule · no model call",
  cache: "answer cache",
  "knowledge + retrieval": "computed facts + retrieval",
  retrieval: "retrieval",
};

const KIND_STYLE: Record<string, string> = {
  knowledge: "bg-emerald-400/15 text-emerald-300 ring-emerald-400/40",
  document: "bg-violet-400/15 text-violet-300 ring-violet-400/40",
  chunk: "bg-sky-400/15 text-sky-300 ring-sky-400/40",
};
const KIND_LABEL: Record<string, string> = { knowledge: "computed", document: "whole doc", chunk: "passage" };
const TIER_LABEL = ["catalogue / sheet", "bulletin", "older bulletin", "paperwork"];

const fmt = (ms: number) => (ms >= 1000 ? `${(ms / 1000).toFixed(2)} s` : ms >= 10 ? `${ms.toFixed(0)} ms` : `${ms.toFixed(1)} ms`);

const CSS = `
@keyframes pv-in { from { opacity: 0; transform: translateY(6px) scale(.96) } to { opacity: 1; transform: none } }
@keyframes pv-grow { from { transform: scaleX(0) } to { transform: scaleX(1) } }
@keyframes pv-flow { from { left: -10% } to { left: 105% } }
@keyframes pv-scan { 0%,100% { opacity: .35 } 50% { opacity: 1 } }
.pv-in { animation: pv-in .45s cubic-bezier(.2,.8,.2,1) both }
.pv-grow { transform-origin: left; animation: pv-grow .9s cubic-bezier(.2,.8,.2,1) both }
.pv-dot { position: absolute; top: 50%; width: 6px; height: 6px; margin-top: -3px; border-radius: 9999px; animation: pv-flow 1.4s linear infinite }
.pv-scan { animation: pv-scan 1.1s ease-in-out infinite }
`;

interface Props {
  trace?: PipelineTrace;
  running: boolean;
  totalMs?: number;
  model?: string;
  corpus?: string;
}

export function PipelineView({ trace, running, totalMs, model, corpus }: Props) {
  const [elapsed, setElapsed] = useState(0);
  useEffect(() => {
    if (!running) return;
    const start = performance.now();
    const t = setInterval(() => setElapsed(performance.now() - start), 80);
    return () => clearInterval(t);
  }, [running]);

  const steps: TraceStep[] = trace?.steps ?? SKELETON.map((s) => ({ ...s, detail: "", ms: 0, state: "pending" }));
  const total = totalMs ?? steps.reduce((a, s) => a + s.ms, 0);
  const measured = steps.reduce((a, s) => a + s.ms, 0);
  const scale = Math.max(total, measured, 1);
  // Live: a highlight walks the chain so the viewer sees data moving.
  const liveIndex = running ? Math.floor(elapsed / 450) % steps.length : -1;
  const slowest = trace ? [...steps].sort((a, b) => b.ms - a.ms)[0] : undefined;
  const services = trace ? summarizeServices(steps) : [];

  let offset = 0;
  return (
    <section onClick={(e) => e.stopPropagation()} className="mt-4 overflow-hidden rounded-xl border border-slate-800 bg-[radial-gradient(ellipse_at_top_left,#0e2a3a_0%,#060b14_55%,#05070d_100%)] text-slate-200">
      <style>{CSS}</style>

      {/* header */}
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 border-b border-white/5 px-4 py-2.5 text-[11px]">
        <span className="flex items-center gap-1.5 font-semibold tracking-wide text-cyan-300 uppercase">
          <Boxes className="h-3.5 w-3.5" /> Pipeline
        </span>
        {running ? (
          <span className="pv-scan flex items-center gap-1.5 text-amber-300"><Timer className="h-3.5 w-3.5" /> running · {(elapsed / 1000).toFixed(1)} s</span>
        ) : (
          <span className="flex items-center gap-1.5 text-slate-300"><Timer className="h-3.5 w-3.5" /> {fmt(total)} total</span>
        )}
        {trace && <Chip k="path" v={PATH_LABEL[trace.path] ?? trace.path} />}
        {trace && <Chip k="reply" v={trace.language.toUpperCase()} />}
        {trace && <Chip k="Qdrant" v={trace.collection} />}
        {corpus && <Chip k="corpus" v={corpus} />}
        {model && <Chip k="model" v={model} />}
      </div>

      {/* flow: four phases, data moves left to right */}
      <div className="grid grid-cols-4 gap-5 px-4 py-4">
        {PHASES.map((phase, p) => {
          const items = steps.map((s, i) => ({ s, i })).filter(({ s }) => phase.ids.includes(s.id));
          const phaseMs = items.reduce((a, { s }) => a + (s.state === "skip" ? 0 : s.ms), 0);
          return (
            <div key={phase.name} className="relative">
              <div className="mb-1.5 flex items-baseline justify-between text-[9.5px] font-semibold tracking-wider text-slate-500 uppercase">
                <span><span className="text-cyan-400/80">{p + 1}</span> {phase.name}</span>
                {trace && <span className="font-mono normal-case text-slate-400">{fmt(phaseMs)}</span>}
              </div>
              <div className="space-y-1.5">
                {items.map(({ s, i }) => {
                  const st = STATE_STYLE[s.state];
                  const Icon = ICON[s.id] ?? Zap;
                  const live = i === liveIndex;
                  const done = running && i < liveIndex;
                  return (
                    <div
                      key={s.id}
                      title={s.detail}
                      style={{ animationDelay: `${i * 70}ms` }}
                      className={
                        "pv-in rounded-lg border px-2 py-1.5 transition-all duration-300 " +
                        (st ? st.node : live ? "border-amber-300/80 bg-amber-300/10 shadow-[0_0_20px_-4px] shadow-amber-300/80" : done ? "border-cyan-400/30 bg-cyan-400/5" : "border-slate-700 bg-slate-900/60")
                      }
                    >
                      <div className="flex items-center justify-between gap-1">
                        <span className={"flex min-w-0 items-center gap-1 text-[10.5px] font-semibold " + (st ? st.text : live ? "text-amber-200" : "text-slate-400")}>
                          <Icon className="h-3 w-3 shrink-0" /> <span className="truncate">{s.label}</span>
                        </span>
                        <span className={"shrink-0 font-mono text-[10px] tabular-nums " + (st ? st.text : "text-slate-600")}>
                          {st ? (s.state === "skip" ? "skip" : fmt(s.ms)) : live ? "…" : ""}
                        </span>
                      </div>
                      <div className="truncate text-[9.5px] text-slate-500">{s.service}</div>
                    </div>
                  );
                })}
              </div>
              {p < PHASES.length - 1 && (
                <div className="absolute top-1/2 -right-5 h-px w-5 overflow-hidden bg-slate-700">
                  <span className={"pv-dot " + (running ? "bg-amber-300" : "bg-cyan-300")} style={{ animationDelay: `${p * 0.3}s` }} />
                  <span className={"pv-dot " + (running ? "bg-amber-300" : "bg-cyan-300")} style={{ animationDelay: `${p * 0.3 + 0.7}s` }} />
                </div>
              )}
            </div>
          );
        })}
      </div>

      {trace && (
        <div className="grid gap-4 border-t border-white/5 px-4 py-3 lg:grid-cols-[1.4fr_1fr]">
          {/* waterfall */}
          <div>
            <h4 className="mb-2 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">Waterfall · where the time goes</h4>
            <div className="space-y-1">
              {steps.map((s, i) => {
                const left = (offset / scale) * 100;
                const width = Math.max((s.ms / scale) * 100, s.state === "skip" ? 0 : 0.6);
                offset += s.ms;
                const st = STATE_STYLE[s.state] ?? STATE_STYLE.ok;
                return (
                  <div key={s.id} className="group grid grid-cols-[104px_1fr_58px] items-center gap-2 text-[10.5px]" title={s.detail}>
                    <span className={"truncate " + (s.state === "skip" ? "text-slate-600" : "text-slate-300")}>{s.label}</span>
                    <div className="relative h-2.5 rounded-sm bg-white/[0.04]">
                      {s.state !== "skip" && (
                        <div
                          className={`pv-grow absolute inset-y-0 rounded-sm bg-gradient-to-r ${st.bar}`}
                          style={{ left: `${left}%`, width: `${width}%`, animationDelay: `${300 + i * 60}ms` }}
                        />
                      )}
                    </div>
                    <span className={"text-right font-mono tabular-nums " + st.text}>{s.state === "skip" ? "skip" : fmt(s.ms)}</span>
                  </div>
                );
              })}
            </div>
            <ul className="mt-3 space-y-0.5 text-[10.5px] text-slate-400">
              {steps.filter((s) => s.state !== "skip" && s.detail).map((s) => (
                <li key={s.id} className="flex gap-1.5">
                  <span className={STATE_STYLE[s.state]?.text ?? "text-slate-400"}>›</span>
                  <span><span className="text-slate-300">{s.label}:</span> {s.detail}</span>
                </li>
              ))}
            </ul>
          </div>

          {/* services + sources */}
          <div className="space-y-3">
            <div>
              <h4 className="mb-2 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">Time by service</h4>
              <div className="space-y-1">
                {services.map((sv, i) => (
                  <div key={sv.name} className="grid grid-cols-[1fr_58px] items-center gap-2 text-[10.5px]">
                    <div>
                      <div className="flex justify-between text-slate-300"><span className="truncate">{sv.name}</span><span className="text-slate-500">{Math.round((sv.ms / scale) * 100)}%</span></div>
                      <div className="mt-0.5 h-1 rounded-full bg-white/[0.05]">
                        <div className="pv-grow h-1 rounded-full bg-gradient-to-r from-violet-400 via-sky-400 to-cyan-300" style={{ width: `${Math.max((sv.ms / scale) * 100, 1)}%`, animationDelay: `${500 + i * 80}ms` }} />
                      </div>
                    </div>
                    <span className="text-right font-mono tabular-nums text-cyan-300">{fmt(sv.ms)}</span>
                  </div>
                ))}
              </div>
              {slowest && slowest.ms > 0 && (
                <p className="mt-2 text-[10.5px] text-slate-500">Slowest stage: <span className="text-slate-300">{slowest.label}</span> ({Math.round((slowest.ms / scale) * 100)}% of the request)</p>
              )}
            </div>

            {trace.sources.length > 0 && (
              <div>
                <h4 className="mb-2 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">Context sent to Apertus · {trace.sources.length} sources</h4>
                <div className="space-y-1">
                  {trace.sources.map((src, i) => (
                    <div key={src.id} style={{ animationDelay: `${600 + i * 60}ms` }} className="pv-in grid grid-cols-[22px_64px_1fr_14px] items-center gap-1.5 text-[10.5px]" title={`${src.title} · ${src.location} · tier ${src.tier} (${TIER_LABEL[src.tier] ?? ""}) · score ${src.score.toFixed(3)}`}>
                      <span className="font-mono text-slate-500">{src.id}</span>
                      <span className={`rounded px-1 py-px text-center text-[9.5px] ring-1 ${KIND_STYLE[src.kind] ?? KIND_STYLE.chunk}`}>{KIND_LABEL[src.kind] ?? src.kind}</span>
                      <span className="truncate text-slate-300">{src.title}<span className="text-slate-500"> · {src.location}</span></span>
                      <span className={src.cited ? "text-emerald-300" : "text-slate-700"}>{src.cited ? "✓" : "·"}</span>
                    </div>
                  ))}
                </div>
                <p className="mt-1 text-[9.5px] text-slate-500">✓ = cited in the answer · hover for source tier and score</p>
              </div>
            )}

            {trace.hashes.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5 text-[10px]">
                <Fingerprint className="h-3.5 w-3.5 text-slate-500" />
                {trace.hashes.map(([k, v]) => (
                  <span key={k} className="rounded bg-white/[0.05] px-1.5 py-0.5 font-mono text-slate-400">{k} <span className="text-slate-200">{v}</span></span>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
      {!trace && !running && (
        <p className="border-t border-white/5 px-4 py-2 text-[10.5px] text-slate-500">No stage timings for this answer.</p>
      )}
    </section>
  );
}

function Chip({ k, v }: { k: string; v: string }) {
  return (
    <span className="rounded-full bg-white/[0.05] px-2 py-0.5 text-slate-400 ring-1 ring-white/10">
      {k} <span className="text-slate-100">{v}</span>
    </span>
  );
}

/** Groups stage timings by the service that ran them. */
function summarizeServices(steps: TraceStep[]) {
  const groups: Record<string, string[]> = {
    "Apertus 70B (Keera)": ["generate", "verify"],
    "MLX embedder (local)": ["embed"],
    "Qdrant vector DB": ["search", "document"],
    "Rust engine (rules, KB, gates)": ["input", "router", "cache", "knowledge", "context", "citations", "attribution"],
  };
  return Object.entries(groups)
    .map(([name, ids]) => ({ name, ms: steps.filter((s) => ids.includes(s.id) && s.state !== "skip").reduce((a, s) => a + s.ms, 0) }))
    .filter((g) => g.ms > 0)
    .sort((a, b) => b.ms - a.ms);
}
