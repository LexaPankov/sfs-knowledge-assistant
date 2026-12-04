import { USE_MOCK } from "../api/client";
import { mockApi } from "./mock";
import type { Project, ProjectSummary, VerifyResult } from "./types";

const BASE = (import.meta.env.VITE_API_BASE ?? "") + "/api/v1/audit";

async function json<T>(res: Response): Promise<T> {
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error((body as { error?: string }).error ?? `Request failed (${res.status})`);
  return body as T;
}

function upload(path: string, file: File): Promise<Response> {
  const form = new FormData();
  form.append("file", file);
  return fetch(`${BASE}${path}`, { method: "POST", body: form });
}

const real = {
  audit: async (file: File) => json<Project>(await upload("/audit", file)),
  verify: async (file: File) => json<VerifyResult>(await upload("/verify", file)),
  projects: async () => json<ProjectSummary[]>(await fetch(`${BASE}/projects`)),
  project: async (id: string) => json<Project>(await fetch(`${BASE}/projects/${id}`)),
  openCampaign: async (id: string, goal_chf: number, milestones: { title: string; amount_chf: number }[]) =>
    json<Project>(await fetch(`${BASE}/projects/${id}/campaign`, {
      method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ goal_chf, milestones }),
    })),
  pledge: async (id: string, backer: string, amount_chf: number) =>
    json<Project>(await fetch(`${BASE}/projects/${id}/pledge`, {
      method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ backer, amount_chf }),
    })),
  recordUrl: (id: string) => `${BASE}/projects/${id}/record.json`,
  otsUrl: (id: string) => `${BASE}/projects/${id}/record.json.ots`,
};

export const research = USE_MOCK ? mockApi : real;

export { sha256Hex } from "./hash";
