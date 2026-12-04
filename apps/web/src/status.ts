import type { Stage, Status } from "./api/types";

// Seven backend statuses → four visual tones the user learns at a glance.
export type Tone = "ok" | "missing" | "ask" | "review";

export const STATUS: Record<Status, { label: string; tone: Tone; hint: string }> = {
  answer:           { label: "Confirmed by documentation", tone: "ok",      hint: "Every statement is linked to a source passage." },
  not_in_documents: { label: "Not in the documentation",   tone: "missing", hint: "The assistant does not guess missing values." },
  false_premise:    { label: "Does not exist",             tone: "missing", hint: "The requested variant or value is not documented." },
  out_of_scope:     { label: "Outside the scope",          tone: "missing", hint: "Calculations and non-SFS products are not answered." },
  clarify:          { label: "Clarification needed",       tone: "ask",     hint: "Answer depends on information the question does not give." },
  conflict:         { label: "Sources disagree",           tone: "review",  hint: "Both versions are shown — needs human review." },
  needs_review:     { label: "Specialist review",          tone: "review",  hint: "Safety-relevant or not fully verified." },
};

export const TONE_CLASSES: Record<Tone, { badge: string; bar: string; dot: string }> = {
  ok:      { badge: "bg-emerald-50 text-emerald-800 ring-emerald-200", bar: "bg-emerald-500", dot: "bg-emerald-500" },
  missing: { badge: "bg-amber-50 text-amber-900 ring-amber-200",       bar: "bg-amber-500",   dot: "bg-amber-500" },
  ask:     { badge: "bg-sky-50 text-sky-800 ring-sky-200",             bar: "bg-sky-500",     dot: "bg-sky-500" },
  review:  { badge: "bg-rose-50 text-rose-800 ring-rose-200",          bar: "bg-rose-500",    dot: "bg-rose-500" },
};

export const STAGE_LABEL: Record<Stage, string> = {
  retrieving: "Searching 819 documents",
  generating: "Apertus is writing",
  verifying: "Checking every value against its source",
};
