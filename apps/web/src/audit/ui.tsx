import { Check, Copy } from "lucide-react";
import { useState, type ReactNode } from "react";
import type { Assessment, Support } from "./types";

// Support is encoded by fill density, red only for what does not hold up.
export const SUPPORT: Record<Support, { label: string; cls: string; bar: string }> = {
  strong:      { label: "Strong",      cls: "bg-ink text-paper",                        bar: "bg-ink" },
  moderate:    { label: "Moderate",    cls: "bg-paper text-ink ring-[1.5px] ring-ink",   bar: "bg-mute" },
  weak:        { label: "Weak",        cls: "bg-wash text-ink",                          bar: "bg-line" },
  unsupported: { label: "Unsupported", cls: "bg-signal text-paper",                      bar: "bg-signal" },
  unverified:  { label: "Quote not found", cls: "bg-signal text-paper",                  bar: "bg-signal" },
};

export const ASSESSMENT: Record<Assessment, { label: string; cls: string }> = {
  well_supported:           { label: "Well supported",           cls: "bg-ink text-paper" },
  mixed:                    { label: "Mixed evidence",           cls: "bg-paper text-ink ring-[1.5px] ring-ink" },
  weakly_supported:         { label: "Weakly supported",         cls: "bg-signal text-paper" },
  insufficient_information: { label: "Insufficient information", cls: "bg-wash text-ink" },
};

export function Badge({ cls, children, title }: { cls: string; children: ReactNode; title?: string }) {
  return <span title={title} className={`inline-flex items-center gap-1 px-2 py-0.5 text-[13px] font-semibold ${cls}`}>{children}</span>;
}

/** A section opened by a heavy rule instead of a card. */
export function Section({ title, aside, children, className = "" }: { title?: string; aside?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={`rule pt-3 ${className}`}>
      {title && (
        <div className="mb-3 flex items-baseline justify-between gap-3">
          <h3 className="text-[17px] font-bold">{title}</h3>
          {aside}
        </div>
      )}
      {children}
    </section>
  );
}

export function Hash({ value, label }: { value: string; label?: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="min-w-0">
      {label && <p className="text-[13px] text-mute">{label}</p>}
      <button
        type="button"
        onClick={async () => { await navigator.clipboard.writeText(value); setCopied(true); setTimeout(() => setCopied(false), 1200); }}
        className="group flex max-w-full items-center gap-1.5 font-mono text-[12px] text-ink hover:text-signal"
        title="Copy the full hash"
      >
        <span className="truncate">{value}</span>
        {copied ? <Check className="h-3.5 w-3.5 shrink-0" /> : <Copy className="h-3.5 w-3.5 shrink-0 opacity-0 group-hover:opacity-100" />}
      </button>
    </div>
  );
}

/** A 7×7 mirrored pattern drawn from a SHA-256: the same file always gives the same mark. */
export function Fingerprint({ hash, size = 44, mark = false }: { hash: string; size?: number; mark?: boolean }) {
  const bits = hash.slice(0, 28).split("").map((c) => parseInt(c, 16));
  const cells: { x: number; y: number }[] = [];
  for (let y = 0; y < 7; y++) for (let x = 0; x < 4; x++) {
    if ((bits.at(y * 4 + x) ?? 0) % 2 === 1) { cells.push({ x, y }); if (x < 3) cells.push({ x: 6 - x, y }); }
  }
  return (
    <svg width={size} height={size} viewBox="0 0 7 7" shapeRendering="crispEdges" aria-label="Fingerprint of the hash" className="shrink-0 bg-wash">
      {cells.map((c, i) => <rect key={i} x={c.x} y={c.y} width="1" height="1" fill={mark && c.x === 3 && c.y === 3 ? "var(--color-signal)" : "var(--color-ink)"} />)}
    </svg>
  );
}

export function List({ items, empty = "None stated" }: { items?: string[]; empty?: string }) {
  if (!items || items.length === 0) return <p className="text-[15px] text-mute">{empty}</p>;
  return (
    <ul className="space-y-1.5 text-[15px] leading-snug">
      {items.map((x, i) => <li key={i} className="flex gap-2"><span className="mt-[9px] h-[5px] w-[5px] shrink-0 bg-ink" />{x}</li>)}
    </ul>
  );
}

export const chf = (n: number) => `CHF ${n.toLocaleString("de-CH", { maximumFractionDigits: 0 })}`;
export const when = (iso: string) => new Date(iso).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });

export function DropZone({ onFile, accept, hint }: { onFile: (f: File) => void; accept: string; hint: string }) {
  const [over, setOver] = useState(false);
  return (
    <label
      onDragOver={(e) => { e.preventDefault(); setOver(true); }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => { e.preventDefault(); setOver(false); const f = e.dataTransfer.files[0]; if (f) onFile(f); }}
      className={`flex cursor-pointer flex-col justify-center border-[1.5px] border-dashed px-8 py-14 transition-colors ${over ? "border-ink bg-wash" : "border-mute hover:border-ink"}`}
    >
      <input type="file" accept={accept} className="sr-only" onChange={(e) => { const f = e.target.files?.[0]; if (f) onFile(f); e.target.value = ""; }} />
      <p className="display-m text-2xl">Drop a file or choose one</p>
      <p className="mt-2 text-[15px] text-mute">{hint}</p>
    </label>
  );
}

export function Button({ children, onClick, disabled, kind = "solid", type = "button" }: { children: ReactNode; onClick?: () => void; disabled?: boolean; kind?: "solid" | "line"; type?: "button" | "submit" }) {
  return (
    <button
      type={type}
      onClick={onClick}
      disabled={disabled}
      className={`px-4 py-2.5 text-[15px] font-semibold transition-colors disabled:opacity-40 ${kind === "solid" ? "bg-ink text-paper hover:bg-signal" : "ring-[1.5px] ring-ink hover:bg-wash"}`}
    >
      {children}
    </button>
  );
}
