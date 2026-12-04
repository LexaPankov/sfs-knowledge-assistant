import { ArrowUp, RotateCcw, Square } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { ask, getHealth, USE_MOCK } from "./api/client";
import type { Final, Health, Source, Stage } from "./api/types";
import { AnswerCard } from "./components/AnswerCard";
import { PaperCheck } from "./components/PaperCheck";
import { SourcesPanel } from "./components/SourcesPanel";

export interface Turn {
  id: number;
  question: string;
  stage?: Stage;
  sources: Source[];
  text: string;
  final?: Final;
  error?: string;
}

const EXAMPLES = [
  "Bis zu welcher Länge gibt es die BS-6,1 und welche Materialnummer hat die 300 mm?",
  "What is the difference between isofast, isotak and isoweld?",
  "Bitte die Materialnummer für die BS-6,1×320.",
  "Quelle est la valeur d'arrachement d'une membrane PVC de 2,0 mm avec isoweld ?",
  "Passt die Tülle auf unsere Schraube?",
];

export default function App() {
  const [turns, setTurns] = useState<Turn[]>([]);
  const [selected, setSelected] = useState<number>();
  const [activeSource, setActiveSource] = useState<number>();
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [health, setHealth] = useState<Health>();
  const [view, setView] = useState<"docs" | "papers">("docs");
  const abortRef = useRef<AbortController | null>(null);
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => { getHealth().then(setHealth).catch(() => setHealth(undefined)); }, []);
  useEffect(() => { endRef.current?.scrollIntoView({ behavior: "smooth" }); }, [turns.length]);

  const update = (id: number, patch: (t: Turn) => Partial<Turn>) =>
    setTurns((ts) => ts.map((t) => (t.id === id ? { ...t, ...patch(t) } : t)));

  async function submit(question: string) {
    const q = question.trim();
    if (!q || busy) return;
    const id = Date.now();
    setTurns((ts) => [...ts, { id, question: q, sources: [], text: "" }]);
    setSelected(id);
    setActiveSource(undefined);
    setInput("");
    setBusy(true);
    const ctrl = new AbortController();
    abortRef.current = ctrl;
    try {
      await ask(q, {
        onStage: (stage) => update(id, () => ({ stage })),
        onSources: (sources) => update(id, () => ({ sources })),
        onToken: (delta) => update(id, (t) => ({ text: t.text + delta })),
        onFinal: (final) => {
          update(id, () => ({ final }));
          if (final.citations.length) setActiveSource(final.citations[0]);
        },
        onError: (message) => update(id, () => ({ error: message })),
      }, ctrl.signal);
    } catch (e) {
      if ((e as Error).name === "AbortError") update(id, () => ({ error: "Stopped." }));
    } finally {
      setBusy(false);
    }
  }

  function reset() {
    abortRef.current?.abort();
    setTurns([]);
    setSelected(undefined);
    setActiveSource(undefined);
    setInput("");
  }

  const current = turns.find((t) => t.id === selected);

  return (
    <div className="flex h-screen flex-col bg-slate-100 text-slate-900">
      <header className="flex items-center justify-between border-b border-slate-200 bg-white px-6 py-3">
        <button type="button" onClick={reset} title="Start over" className="flex items-center gap-3 text-left">
          <div className="flex h-8 w-8 items-center justify-center rounded-md bg-teal-700 text-sm font-bold text-white">PK</div>
          <div>
            <h1 className="text-[15px] leading-tight font-semibold">Product Knowledge Assistant</h1>
            <p className="text-xs text-slate-500">Answers from SFS technical documentation · DE · EN · FR · IT</p>
          </div>
        </button>
        <nav className="flex rounded-lg bg-slate-100 p-1 text-sm" aria-label="Mode">
          {([["docs", "SFS product docs"], ["papers", "Paper Check"]] as const).map(([key, label]) => (
            <button key={key} type="button" onClick={() => setView(key)} aria-pressed={view === key}
              className={`rounded-md px-3 py-1 font-medium ${view === key ? "bg-white text-teal-800 shadow-sm" : "text-slate-500 hover:text-slate-700"}`}>
              {label}
            </button>
          ))}
        </nav>
        <div className="flex items-center gap-2 text-xs text-slate-500">
          {view === "docs" && turns.length > 0 && (
            <button type="button" onClick={reset} className="mr-2 inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50">
              <RotateCcw className="h-3.5 w-3.5" /> New session
            </button>
          )}
          {USE_MOCK && <span className="rounded bg-amber-100 px-2 py-0.5 font-medium text-amber-800">MOCK DATA</span>}
          <span className={`h-2 w-2 rounded-full ${health ? "bg-emerald-500" : "bg-slate-300"}`} />
          {health ? <>Apertus · {health.model}{health.corpus_version ? ` · corpus ${health.corpus_version}` : ""}{health.documents ? ` · ${health.documents} docs` : ""}</> : "backend offline"}
          <span className="ml-2 rounded bg-slate-100 px-2 py-0.5">Sovereign: runs on Apertus, no external AI</span>
        </div>
      </header>

      {view === "papers" ? <PaperCheck /> : (
      <div className="flex min-h-0 flex-1">
        {/* left: conversation */}
        <main className="flex min-w-0 flex-1 flex-col">
          <div className="flex-1 overflow-y-auto px-8 py-6">
            <div className="mx-auto max-w-3xl space-y-4">
              {turns.length === 0 && (
                <div className="pt-16">
                  <h2 className="mb-2 text-2xl font-semibold tracking-tight">Ask about SFS fastening products</h2>
                  <p className="mb-6 text-slate-500">Every answer links to the page it comes from. If the documents don't say it, the assistant says so.</p>
                  <div className="grid gap-2">
                    {EXAMPLES.map((ex) => (
                      <button key={ex} onClick={() => submit(ex)} className="rounded-lg border border-slate-200 bg-white px-4 py-3 text-left text-sm text-slate-700 shadow-sm hover:border-teal-300 hover:bg-teal-50/40">
                        {ex}
                      </button>
                    ))}
                  </div>
                </div>
              )}
              {turns.map((t) => (
                <AnswerCard
                  key={t.id}
                  turn={t}
                  selected={t.id === selected}
                  activeSource={activeSource}
                  onSelect={() => { setSelected(t.id); setActiveSource(t.final?.citations[0]); }}
                  onCite={(sid) => { setSelected(t.id); setActiveSource(sid); }}
                  onAsk={submit}
                />
              ))}
              <div ref={endRef} />
            </div>
          </div>

          <form onSubmit={(e) => { e.preventDefault(); submit(input); }} className="border-t border-slate-200 bg-white px-8 py-4">
            {turns.length > 0 && (
              <div className="mx-auto mb-2 flex max-w-3xl gap-2 overflow-x-auto pb-1 text-xs">
                <span className="shrink-0 py-1 text-slate-400">Try:</span>
                {EXAMPLES.map((ex) => (
                  <button key={ex} type="button" disabled={busy} onClick={() => submit(ex)} className="shrink-0 rounded-full border border-slate-200 bg-slate-50 px-2.5 py-1 text-slate-600 hover:border-teal-300 hover:text-teal-800 disabled:opacity-40">
                    {ex.length > 48 ? ex.slice(0, 46) + "…" : ex}
                  </button>
                ))}
              </div>
            )}
            <div className="mx-auto flex max-w-3xl items-end gap-2 rounded-xl border border-slate-300 bg-white px-3 py-2 shadow-sm focus-within:border-teal-600 focus-within:ring-2 focus-within:ring-teal-600/15">
              <textarea
                value={input}
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); submit(input); } }}
                rows={1}
                placeholder="Product, article number, standard or application…"
                className="max-h-40 flex-1 resize-none bg-transparent py-1.5 text-[15px] outline-none placeholder:text-slate-400"
              />
              {busy ? (
                <button type="button" onClick={() => abortRef.current?.abort()} className="rounded-lg bg-slate-200 p-2 text-slate-700 hover:bg-slate-300" title="Stop">
                  <Square className="h-4 w-4" />
                </button>
              ) : (
                <button type="submit" disabled={!input.trim()} className="rounded-lg bg-teal-700 p-2 text-white hover:bg-teal-800 disabled:opacity-30" title="Ask">
                  <ArrowUp className="h-4 w-4" />
                </button>
              )}
            </div>
            <p className="mx-auto mt-2 max-w-3xl text-center text-[11px] text-slate-400">
              Prototype for Hack Apertus Basel. Verify before engineering or safety-relevant use. No prices or design calculations.
            </p>
          </form>
        </main>

        {/* right: evidence */}
        <aside className="hidden w-[460px] shrink-0 border-l border-slate-200 bg-white lg:block">
          <SourcesPanel
            sources={current?.sources ?? []}
            cited={current?.final?.citations ?? []}
            activeId={activeSource}
            answer={current?.final?.answer ?? current?.text ?? ""}
            onSelect={setActiveSource}
          />
        </aside>
      </div>
      )}
    </div>
  );
}
