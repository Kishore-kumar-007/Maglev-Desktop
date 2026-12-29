import { invoke } from "@tauri-apps/api/core";
export type Job = {
  id: string;
  name: string;
  state: string;
  size: number | null;
  downloaded: number;
  down_bps: number;
  eta: number | null;
  segments_active: number;
  segments_requested: number;
  priority: number;
  added_at: number;
  finished_at: number | null;
  folder: string;
  url_display: string;
  verified: boolean;
  checked: boolean;
  verification_state: string;
  error?: { message: string };
  notice?: string;
  paused_by?: string;
  queue_position?: number;
};
export type Limits = {
  max_active: number;
  default_connections: number;
  max_global_connections: number;
  max_per_host_connections: number;
};
export type Prefs = {
  theme: string;
  folder: string;
  confirm: boolean;
  automatic: boolean;
  limits: Limits;
};
export type Groups = Record<string, { name: string; folder: string }>;
export type View = {
  seq: number;
  jobs: Job[];
  created?: string;
  stats: Record<string, number>;
  settings: {
    prefs: Prefs;
    packages: { groups: Groups; membership: Record<string, string> };
  };
};
export type Send = (action: object) => Promise<View>;
export const themes = ["System", "Graphite", "Paper", "Slate", "Maglev"];
export const labels: Record<string, string> = {
  all: "All downloads",
  downloading: "Downloading",
  queued: "Queued",
  paused: "Paused",
  verifying: "Verifying",
  finished: "Completed",
  error: "Failed",
  resolving: "Resolving",
  needs_link: "Needs link",
};
export const fields = {
  name: "Filename",
  size: "Size",
  progress: "Progress",
  state: "Status",
  down_bps: "Speed",
  eta: "ETA",
  downloaded: "Downloaded",
  segments_active: "Connections",
  url_display: "Source host",
  priority: "Priority",
  added_at: "Added",
  folder: "Destination",
};
export type Column = keyof typeof fields;
export function bytes(n: number | null) {
  if (n == null) return "—";
  let i = 0;
  while (n >= 1000 && i < 4) {
    n /= 1000;
    i++;
  }
  return n.toFixed(i ? 1 : 0) + " " + ["B", "kB", "MB", "GB", "TB"][i];
}
export const duration = (s: number | null) =>
  s == null
    ? "—"
    : s >= 3600
      ? Math.floor(s / 3600) + "h " + Math.floor((s % 3600) / 60) + "m"
      : s >= 60
        ? Math.floor(s / 60) + "m " + (s % 60) + "s"
        : s + "s";
export const date = (s: number | null) =>
  s ? new Date(s * 1000).toLocaleString() : "—";
export const progress = (j: Job) =>
  j.state === "finished"
    ? 100
    : j.size
      ? Math.min(100, (j.downloaded / j.size) * 100)
      : null;
export function compareJobs(a: Job, b: Job, key: Column, dir: number) {
  const raw = (j: Job) => (key === "progress" ? progress(j) : j[key]);
  const x = raw(a),
    y = raw(b);
  const xm = x == null || x === "",
    ym = y == null || y === "";
  if (xm || ym) return xm === ym ? a.id.localeCompare(b.id) : xm ? 1 : -1;
  const cmp =
    typeof x === "number" && typeof y === "number"
      ? x - y
      : String(x).localeCompare(String(y), undefined, {
          numeric: true,
          sensitivity: "base",
        });
  return cmp ? cmp * dir : a.id.localeCompare(b.id);
}
export const active = (j: Job) =>
  ["resolving", "downloading", "verifying", "queued"].includes(j.state);
export function can(op: string, j: Job) {
  switch (op) {
    case "resume":
      return ["paused", "queued"].includes(j.state);
    case "pause":
      return active(j);
    case "retry":
      return j.state === "error";
    case "remove":
      return j.state === "finished";
    case "cancel":
      return j.state !== "finished";
    default:
      return true;
  }
}
export const pick = () => invoke<string | null>("pick");
export function load<T>(k: string, d: T): T {
  try {
    return JSON.parse(localStorage.getItem(k) ?? "null") ?? d;
  } catch {
    return d;
  }
}
