import { useCallback, useEffect, useRef, useState } from "react";
import { Document, Page, pdfjs } from "react-pdf";
import "react-pdf/dist/Page/TextLayer.css";
import "react-pdf/dist/Page/AnnotationLayer.css";

// Must be set in the same module that renders <Document> (react-pdf docs).
pdfjs.GlobalWorkerOptions.workerSrc = new URL("pdfjs-dist/build/pdf.worker.min.mjs", import.meta.url).toString();

interface Props {
  url: string;
  page: number;
  highlight: string[]; // values to mark on the page (material numbers, lengths…)
}

const escapeHtml = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

export function PdfViewer({ url, page, highlight }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(480);
  const [pages, setPages] = useState<number>();
  const [current, setCurrent] = useState(page);

  useEffect(() => setCurrent(page), [page, url]);
  useEffect(() => {
    if (!box.current) return;
    const ro = new ResizeObserver(([e]) => setWidth(Math.floor(e.contentRect.width)));
    ro.observe(box.current);
    return () => ro.disconnect();
  }, []);

  const re = highlight.length ? new RegExp(`(${highlight.map(escapeRe).join("|")})`, "g") : null;
  const textRenderer = useCallback(
    ({ str }: { str: string }) => {
      const safe = escapeHtml(str);
      return re ? safe.replace(re, '<mark class="pdf-hl">$1</mark>') : safe;
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [highlight.join("|")],
  );

  return (
    <div ref={box} className="w-full">
      <div className="mb-2 flex items-center justify-between text-xs text-slate-500">
        <button disabled={current <= 1} onClick={() => setCurrent((p) => p - 1)} className="rounded px-2 py-1 hover:bg-slate-100 disabled:opacity-30">← Prev</button>
        <span className="tabular-nums">Page {current}{pages ? ` of ${pages}` : ""}{current !== page && <> · <button className="text-teal-700 underline" onClick={() => setCurrent(page)}>back to cited page</button></>}</span>
        <button disabled={!!pages && current >= pages} onClick={() => setCurrent((p) => p + 1)} className="rounded px-2 py-1 hover:bg-slate-100 disabled:opacity-30">Next →</button>
      </div>
      <Document
        file={url}
        onLoadSuccess={({ numPages }) => setPages(numPages)}
        loading={<div className="h-96 animate-pulse rounded bg-slate-100" />}
        error={<p className="rounded bg-slate-50 p-4 text-sm text-slate-500">Original file not available here — the excerpt above is what the answer is based on.</p>}
      >
        <Page pageNumber={current} width={width} customTextRenderer={textRenderer} className="overflow-hidden rounded shadow ring-1 ring-slate-200" />
      </Document>
    </div>
  );
}
