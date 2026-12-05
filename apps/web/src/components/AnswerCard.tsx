import { AlertTriangle, ArrowRight, Check, CircleHelp, Copy, Loader2, ShieldAlert, Workflow } from "lucide-react";
import { useState } from "react";
import type { Turn } from "../sfs/SfsAssistant";
import { STAGE_LABEL, STATUS, TONE_CLASSES, type Tone } from "../status";
import { AnswerText } from "./AnswerText";
import { PipelineView } from "./PipelineView";

const TONE_ICON: Record<Tone, typeof Check> = { ok: Check, missing: AlertTriangle, ask: CircleHelp, review: ShieldAlert };

interface Props {
  turn: Turn;
  selected: boolean;
  activeSource?: number;
  onSelect: () => void;
  onCite: (id: number) => void;
  onAsk: (q: string) => void;
}

export function AnswerCard({ turn, selected, activeSource, onSelect, onCite, onAsk }: Props) {
  const [copied, setCopied] = useState(false);
  const [showPipeline, setShowPipeline] = useState(true);
  const { final } = turn;
  const meta = final ? STATUS[final.status] : undefined;
  const tone = meta ? TONE_CLASSES[meta.tone] : undefined;
  const Icon = meta ? TONE_ICON[meta.tone] : Loader2;
  const text = final?.answer ?? turn.text;
  const knownIds = new Set(turn.sources.map((s) => s.id));

  const copy = async () => {
    const refs = turn.sources
      .filter((s) => final?.citations.includes(s.id))
      .map((s) => `[${s.id}] ${s.doc}${s.version ? ` ${s.version}` : ""}, ${s.locator}`)
      .join("\n");
    await navigator.clipboard.writeText(`${text}\n\n${refs}`);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <article
      onClick={onSelect}
      className={
        "relative overflow-hidden rounded-xl border bg-white shadow-sm transition " +
        (selected ? "border-slate-300 ring-2 ring-teal-600/20" : "cursor-pointer border-slate-200 opacity-80 hover:opacity-100")
      }
    >
      {tone && <div className={`absolute inset-y-0 left-0 w-1 ${tone.bar}`} />}
      <div className="px-6 py-5">
        <p className="mb-3 text-sm font-medium text-slate-500">{turn.question}</p>

        {/* status line */}
        <div className="mb-3 flex flex-wrap items-center gap-2">
          {meta && tone ? (
            <span className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-semibold ring-1 ${tone.badge}`} title={meta.hint}>
              <Icon className="h-3.5 w-3.5" /> {meta.label}
            </span>
          ) : turn.error ? (
            <span className="inline-flex items-center gap-1.5 rounded-full bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 ring-1 ring-rose-200">
              <AlertTriangle className="h-3.5 w-3.5" /> Error
            </span>
          ) : (
            <span className="inline-flex items-center gap-1.5 text-xs font-medium text-slate-500">
              <Loader2 className="h-3.5 w-3.5 animate-spin" /> {turn.stage ? STAGE_LABEL[turn.stage] : "Starting"}…
            </span>
          )}
          {final && (
            <span className="text-xs tabular-nums text-slate-400">
              {(final.timings.total_ms / 1000).toFixed(1)} s{final.cache_hit ? " · cached" : ""}
            </span>
          )}
        </div>

        {turn.error ? (
          <p className="text-sm text-rose-700">{turn.error}</p>
        ) : text ? (
          <AnswerText text={text} activeId={selected ? activeSource : undefined} knownIds={knownIds} onCite={onCite} />
        ) : (
          <div className="space-y-2">
            <div className="h-4 w-11/12 animate-pulse rounded bg-slate-100" />
            <div className="h-4 w-8/12 animate-pulse rounded bg-slate-100" />
          </div>
        )}

        {final?.unverified && final.unverified.length > 0 && (
          <p className="mt-3 rounded-md bg-rose-50 px-3 py-2 text-sm text-rose-800">
            Not found in the cited sources: {final.unverified.join(", ")} — verify before use.
          </p>
        )}

        {final?.route_to && (
          <p className="mt-3 inline-flex items-center gap-1.5 text-sm text-slate-600">
            <ArrowRight className="h-4 w-4 text-amber-600" /> Next step: <span className="font-medium text-slate-800">{final.route_to}</span>
          </p>
        )}

        {final?.clarify_options && final.clarify_options.length > 0 && (
          <div className="mt-4 flex flex-wrap gap-2">
            {final.clarify_options.map((opt) => (
              <button
                key={opt}
                onClick={(e) => { e.stopPropagation(); onAsk(opt); }}
                className="rounded-full border border-sky-200 bg-sky-50 px-3 py-1.5 text-sm text-sky-900 hover:bg-sky-100"
              >
                {opt}
              </button>
            ))}
          </div>
        )}

        {final && (
          <div className="mt-4 flex items-center justify-between border-t border-slate-100 pt-3 text-xs text-slate-400">
            <span>
              {final.model}
              {final.verified && " · verified by second Apertus pass"}
              {final.timings.retrieval_ms != null && ` · retrieval ${final.timings.retrieval_ms} ms`}
              {final.timings.ttft_ms != null && ` · first token ${(final.timings.ttft_ms / 1000).toFixed(1)} s`}
              {final.timings.verify_ms != null && ` · verify ${final.timings.verify_ms} ms`}
            </span>
            <span className="flex items-center gap-3">
              <button onClick={(e) => { e.stopPropagation(); setShowPipeline((v) => !v); }} className="inline-flex items-center gap-1 hover:text-slate-700">
                <Workflow className="h-3.5 w-3.5" /> {showPipeline ? "Hide pipeline" : "Show pipeline"}
              </button>
              <button onClick={(e) => { e.stopPropagation(); copy(); }} className="inline-flex items-center gap-1 hover:text-slate-700">
                {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />} {copied ? "Copied" : "Copy with sources"}
              </button>
            </span>
          </div>
        )}

        {showPipeline && !turn.error && (
          <PipelineView
            trace={final?.trace}
            running={!final}
            totalMs={final?.timings.total_ms}
            model={final?.model}
            corpus={final?.corpus_version}
          />
        )}
      </div>
    </article>
  );
}
