import { FileSpreadsheet, FileText, Presentation, ScrollText } from "lucide-react";
import { fileUrl } from "../api/client";
import type { Source } from "../api/types";
import { PdfViewer } from "./PdfViewer";

const ICON = { pdf: FileText, docx: FileText, xlsx: FileSpreadsheet, pptx: Presentation, txt: ScrollText } as const;

interface Props {
  sources: Source[];
  cited: number[];
  activeId?: number;
  answer: string;
  onSelect: (id: number) => void;
}

/** Values worth highlighting on the PDF page: numbers and product codes from the answer. */
function keyValues(answer: string): string[] {
  const found = answer.replace(/\[\d+\]/g, "").match(/[A-Za-z]{1,4}-?\d+(?:[,.]\d+)?(?:×\d+)?|\d{4,}|\d+(?:[,.]\d+)?\s?(?:mm|U\/min|rpm)/g) ?? [];
  return [...new Set(found.map((v) => v.replace("×", "x").trim()))].filter((v) => v.length >= 3);
}

export function SourcesPanel({ sources, cited, activeId, answer, onSelect }: Props) {
  const active = sources.find((s) => s.id === activeId);

  if (!sources.length) {
    return (
      <div className="flex h-full flex-col items-center justify-center px-8 text-center text-sm text-slate-400">
        <ScrollText className="mb-3 h-8 w-8" />
        Sources appear here. Click a number in the answer to open the exact page.
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <h2 className="px-5 pt-5 pb-3 text-xs font-semibold tracking-wider text-slate-500 uppercase">Sources</h2>
      <ul className="space-y-1.5 px-3">
        {sources.map((s) => {
          const Icon = ICON[s.format] ?? FileText;
          const isCited = cited.includes(s.id);
          const isActive = s.id === activeId;
          return (
            <li key={s.id}>
              <button
                onClick={() => onSelect(s.id)}
                className={
                  "flex w-full items-start gap-3 rounded-lg px-3 py-2.5 text-left transition " +
                  (isActive ? "bg-teal-50 ring-1 ring-teal-200" : "hover:bg-slate-50")
                }
              >
                <span className={"mt-0.5 flex h-5 min-w-5 items-center justify-center rounded text-[11px] font-semibold " + (isCited ? "bg-teal-700 text-white" : "bg-slate-200 text-slate-600")}>
                  {s.id}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="flex items-center gap-1.5 text-sm font-medium text-slate-800">
                    <Icon className="h-4 w-4 shrink-0 text-slate-400" />
                    <span className="truncate">{s.doc}</span>
                  </span>
                  <span className="text-xs text-slate-500">
                    {s.version && `${s.version} · `}{s.locator}{!isCited && " · retrieved, not cited"}
                  </span>
                </span>
              </button>
            </li>
          );
        })}
      </ul>

      {active && (
        <div className="mt-4 flex-1 overflow-y-auto border-t border-slate-200 px-5 py-4">
          <p className="mb-1 text-xs font-semibold tracking-wider text-slate-500 uppercase">Excerpt used for the answer</p>
          <blockquote className="mb-4 rounded-md border-l-2 border-teal-600 bg-slate-50 px-3 py-2 font-mono text-[13px] leading-relaxed whitespace-pre-wrap text-slate-700">
            {active.snippet}
          </blockquote>
          {active.format === "pdf" && active.page ? (
            <PdfViewer url={fileUrl(active.doc_id)} page={active.page} highlight={keyValues(answer)} />
          ) : (
            <p className="text-xs text-slate-400">Preview available for PDF sources; for {active.format.toUpperCase()} the cell range is shown above.</p>
          )}
        </div>
      )}
    </div>
  );
}
