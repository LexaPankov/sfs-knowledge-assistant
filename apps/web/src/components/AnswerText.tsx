import { Fragment } from "react";

interface Props {
  text: string;
  activeId?: number;
  knownIds: Set<number>;
  onCite: (id: number) => void;
}

/** Renders answer text and turns "[n]" markers into clickable source chips. */
export function AnswerText({ text, activeId, knownIds, onCite }: Props) {
  const parts = text.split(/(\[\d+\])/g);
  return (
    <p className="text-[17px] leading-relaxed text-slate-800">
      {parts.map((part, i) => {
        const m = /^\[(\d+)\]$/.exec(part);
        if (!m) return <Fragment key={i}>{part}</Fragment>;
        const id = Number(m[1]);
        const known = knownIds.has(id);
        return (
          <button
            key={i}
            type="button"
            disabled={!known}
            onClick={() => onCite(id)}
            title={known ? `Open source ${id}` : "Unknown source"}
            className={
              "mx-0.5 inline-flex h-5 min-w-5 -translate-y-0.5 items-center justify-center rounded px-1 align-middle text-[11px] font-semibold tabular-nums transition " +
              (!known
                ? "bg-rose-100 text-rose-700"
                : id === activeId
                  ? "bg-teal-700 text-white"
                  : "bg-teal-50 text-teal-800 ring-1 ring-teal-200 hover:bg-teal-100")
            }
          >
            {id}
          </button>
        );
      })}
    </p>
  );
}
