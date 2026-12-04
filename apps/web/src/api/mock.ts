// Development mock of the Rust API. Scenarios follow the SFS practice set (expected answers),
// so every UI state can be built and demoed before the backend exists.
// Snippets are MOCK placeholders, not quotes from SFS documents.
import type { AskHandlers, Final, Health, Source, Status } from "./types";

interface Scenario {
  match: RegExp;
  status: Status;
  answer: string;
  sources: Source[];
  citations: number[];
  clarify_options?: string[];
  route_to?: string;
}

const BS61: Source = {
  id: 1, doc_id: "bs61-product-sheet", doc: "Product Sheet BS-6,1 | EN", version: "V3.01",
  format: "pdf", locator: "p. 2 · Product Range", page: 2,
  snippet: "[MOCK] Product Range — BS-6,1 lengths 35 mm … 300 mm. BS-6,1×300: Mat. no. 2156413. BS-6,1×100: Mat. no. 2155075. Packaging unit 1000 pcs up to 70 mm, 500 pcs from 80 mm.",
  score: 0.92,
};
const BS61_INSTALL: Source = {
  id: 2, doc_id: "bs61-product-sheet", doc: "Product Sheet BS-6,1 | EN", version: "V3.01",
  format: "pdf", locator: "p. 5 · Recommendations for Installation", page: 5,
  snippet: "[MOCK] Wood: 300–700 rpm. Steel: 1000–3000 rpm. Corded screwdriver min. 500 W or cordless min. 18 V / 2.5 Ah. Do not use an impact driver.",
  score: 0.71,
};
const OVERVIEW: Source = {
  id: 1, doc_id: "fr-system-overview", doc: "System and Product Overview FR fastening systems | EN", version: "V4.01",
  format: "pdf", locator: "p. 1 · system header row", page: 1,
  snippet: "[MOCK] isofast® — seam fastening, full metallic (fastener + stress plate). isotak® — seam fastening with sleeves. isoweld® — field fastening by induction welding, full metallic or sleeve system.",
  score: 0.88,
};
const ISOWELD_XLSX: Source = {
  id: 1, doc_id: "isoweld-pull-through", doc: "isoweld Pull-through Values.xlsx",
  format: "xlsx", locator: "sheet 'Values' · 50 PVC membranes",
  snippet: "[MOCK] | Membrane | Type | Thickness mm | Pull-through |  … PVC thicknesses listed: 1.2 / 1.5 / 1.6 / 1.8 mm — no 2.0 mm entry.",
  score: 0.83,
};

const SCENARIOS: Scenario[] = [
  {
    match: /320/,
    status: "false_premise",
    answer: "Eine BS-6,1×320 gibt es nicht. Die längste Ausführung ist die BS-6,1×300 mit der Materialnummer 2156413 [1].",
    sources: [BS61], citations: [1],
  },
  {
    match: /kostet|price|prix|prezzo|preis/i,
    status: "not_in_documents",
    answer: "Preise sind in den technischen Unterlagen nicht enthalten. Bitte im SFS Webshop, in SAP oder beim Innendienst nachsehen. Die Materialnummer der BS-6,1×100 ist 2155075 [1].",
    sources: [BS61], citations: [1], route_to: "SFS Webshop / SAP / Innendienst",
  },
  {
    match: /wind|windsog/i,
    status: "out_of_scope",
    answer: "Eine Windsogbemessung kann ich nicht durchführen – sie ist nicht Teil der technischen Dokumentation. Bitte den SFS Roof Calculator bzw. den Windlastberechnungsservice nutzen.",
    sources: [], citations: [], route_to: "SFS Roof Calculator",
  },
  {
    match: /tülle.*schraube|sleeve.*screw/i,
    status: "clarify",
    answer: "Dafür brauche ich die Produktcodes: Welche Tülle und welchen Befestiger verwenden Sie? Dann prüfe ich die Kombinationstabelle.",
    sources: [], citations: [],
    clarify_options: ["Passt die isotak Tülle auf die BS-6,1?", "Welche Befestiger passen zur isotak Tülle?"],
  },
  {
    match: /membrane|arrachement|2,0 mm/i,
    status: "not_in_documents",
    answer: "Aucune membrane PVC de 2,0 mm ne figure dans la liste des valeurs d'arrachement isoweld. Les épaisseurs PVC testées sont 1,2 / 1,5 / 1,6 et 1,8 mm [1]. Sans essai, aucune valeur ne peut être donnée.",
    sources: [ISOWELD_XLSX], citations: [1], route_to: "SFS application engineering",
  },
  {
    match: /(what|which|difference).*(isofast|isotak|isoweld)/i,
    status: "answer",
    answer: "isofast® is a seam fastening system, full metallic (fastener + stress plate) [1]. isotak® is a seam fastening system with sleeves [1]. isoweld® is a field fastening system using induction welding, available as a full metallic or a sleeve system [1].",
    sources: [OVERVIEW], citations: [1],
  },
  {
    match: /isofast|isotak|isoweld/i,
    status: "answer",
    answer: "isofast® ist ein Nahtbefestigungssystem, vollmetallisch (Befestiger + Lastverteilteller) [1]. isotak® ist ein Nahtbefestigungssystem mit Tüllen [1]. isoweld® ist ein Flächenbefestigungssystem mit Induktionsschweissen, als vollmetallisches oder als Tüllensystem [1].",
    sources: [OVERVIEW], citations: [1],
  },
  {
    match: /drehzahl|rpm|holz/i,
    status: "answer",
    answer: "In Holz empfiehlt SFS 300–700 U/min, in Stahl 1000–3000 U/min [2]. Geeignet sind Kabelschrauber ab 500 W oder Akkuschrauber ab 18 V mit Akku ab 2,5 Ah; kein Schlagschrauber [2].",
    sources: [BS61, BS61_INSTALL], citations: [2],
  },
];

const DEFAULT: Scenario = {
  match: /.*/,
  status: "answer",
  answer: "Die BS-6,1 gibt es von 35 mm bis 300 mm [1]. Die BS-6,1×300 hat die Materialnummer 2156413 [1]. Verpackungseinheit: 1000 Stück bis 70 mm, ab 80 mm 500 Stück [1].",
  sources: [BS61, BS61_INSTALL], citations: [1],
};

const sleep = (ms: number, signal: AbortSignal) =>
  new Promise<void>((resolve, reject) => {
    const t = setTimeout(resolve, ms);
    signal.addEventListener("abort", () => { clearTimeout(t); reject(new DOMException("aborted", "AbortError")); });
  });

export async function mockHealth(): Promise<Health> {
  return { status: "ok", model: "apertus-v1-5-70b (mock)", corpus_version: "mock", documents: 819 };
}

export async function mockAsk(question: string, h: AskHandlers, signal: AbortSignal): Promise<void> {
  const s = SCENARIOS.find((x) => x.match.test(question)) ?? DEFAULT;
  const t0 = performance.now();
  h.onStage("retrieving");
  await sleep(350, signal);
  h.onSources(s.sources);
  h.onStage("generating");
  await sleep(500, signal);
  const ttft = performance.now() - t0;
  for (const word of s.answer.split(/(?<= )/)) {
    h.onToken(word);
    await sleep(35, signal);
  }
  if (s.status !== "clarify") {
    h.onStage("verifying");
    await sleep(300, signal);
  }
  const total = performance.now() - t0;
  const final: Final = {
    request_id: `mock-${Date.now()}`,
    status: s.status,
    answer: s.answer,
    citations: s.citations,
    clarify_options: s.clarify_options,
    route_to: s.route_to,
    timings: { retrieval_ms: 350, ttft_ms: Math.round(ttft), llm_ms: Math.round(total - 350), total_ms: Math.round(total) },
    cache_hit: false,
    model: "apertus-v1-5-70b (mock)",
    corpus_version: "mock",
  };
  h.onFinal(final);
}
