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
  error?: { code?: string; message: string; http_status?: number | null };
  notice?: string;
  paused_by?: string;
  queue_position?: number;
  down_limit_bps?: number;
};

export type Bandwidth = {
  http_down_bps: number;
  alt_http_down_bps: number;
  alt_enabled: boolean;
};

export type ExtractState =
  | "waiting_for_download"
  | "waiting_for_parts"
  | "ready"
  | "extracting"
  | "password_required"
  | "completed"
  | "failed"
  | "cancelled"
  | "interrupted";

export type ExtractPolicy = {
  auto_extract: boolean;
  mode: "subfolder" | "beside" | "custom";
  custom_dir: string | null;
};

export type ExtractRecord = {
  job_id: string;
  archive_path: string;
  dest_dir: string;
  state: ExtractState;
  extracted_bytes: number;
  total_bytes: number;
  files_done: number;
  files_total: number;
  message: string | null;
  updated_at: number;
};

export const extractLabels: Record<ExtractState, string> = {
  waiting_for_download: "Waiting for download",
  waiting_for_parts: "Waiting for parts",
  ready: "Ready to extract",
  extracting: "Extracting",
  password_required: "Password required",
  completed: "Extraction complete",
  failed: "Extraction failed",
  cancelled: "Extraction cancelled",
  interrupted: "Extraction interrupted",
};

export type Limits = {
  max_active: number;
  default_connections: number;
  max_global_connections: number;
  max_per_host_connections: number;
};

export type ScheduleAction = "pause_all" | "resume_queued" | "speed_cap";

export type ScheduleRule = {
  id: string;
  enabled: boolean;
  days: number[];
  start_minute: number;
  end_minute: number;
  action: ScheduleAction;
  http_down_bps: number;
  torrent_down_kib: number;
  torrent_up_kib: number;
};

export type SchedulerConfig = {
  enabled: boolean;
  rules: ScheduleRule[];
};

export type Prefs = {
  theme: string;
  folder: string;
  confirm: boolean;
  integration: boolean;
  automatic: boolean;
  tray: { enabled: boolean; minimize: boolean; close: boolean; start_hidden: boolean };
  notifications?: {
    enabled: boolean;
    quiet: boolean;
    completed: boolean;
    failed: boolean;
    extraction: boolean;
    queue: boolean;
  };
  limits: Limits;
  bandwidth?: Bandwidth;
  extraction?: ExtractPolicy;
  scheduler?: SchedulerConfig;
};

export type PackageOptions = {
  automatic: boolean | null;
  destination: "inherit" | "beside" | "subfolder" | "package" | "custom";
  directory: string;
  wait_all: boolean;
  comment: string;
  priority: number;
};
export type Groups = Record<string, { name: string; folder: string; options?: PackageOptions }>;

export type View = {
  queue: "running" | "paused" | "stopped";
  stopmark?: string | null;
  next_schedule?: string | null;
  outcome?: [number, number];
  seq: number;
  jobs: Job[];
  created?: string;
  grab_count?: number;
  extractions?: Record<string, ExtractRecord>;
  extraction_error?: string | null;
  stats: Record<string, number>;
  settings: {
    prefs: Prefs;
    packages: { groups: Groups; membership: Record<string, string> };
    comments?: Record<string, string>;
  };
};

export type GrabStatus =
  | "checking"
  | "available"
  | "unavailable"
  | "unknown"
  | "auth_required"
  | "unsupported_webpage"
  | "failed";

export type StagedLink = {
  id: string;
  url_display: string;
  host: string;
  filename: string;
  size: number | null;
  content_type: string | null;
  resumable: boolean | null;
  status: GrabStatus;
  detail: string | null;
  is_share_link: boolean;
  expiring_hint: boolean;
  duplicate_in_history: boolean;
  source_kind: string;
  package_id: string | null;
  folder: string;
  added_at: number;
  checked_at: number | null;
};

export type GrabSnapshot = {
  items: StagedLink[];
  checking: number;
  seq: number;
};

export type GrabAddResult = {
  added_ids: string[];
  duplicate_staging: number;
  duplicate_history: number;
  rejected: { line: number; host: string; reason: string }[];
};

export type Send = (action: object) => Promise<View>;
export type Workspace = "downloads" | "linkgrabber" | "torrents" | "settings";
export type Density = "compact" | "standard" | "comfortable";
export const densities: { id: Density; label: string; rowPx: number }[] = [
  { id: "compact", label: "Compact", rowPx: 21 },
  { id: "standard", label: "Standard", rowPx: 27 },
  { id: "comfortable", label: "Comfortable", rowPx: 34 },
];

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
export const grabLabels: Record<GrabStatus, string> = {
  checking: "Checking",
  available: "Available",
  unavailable: "Unavailable",
  unknown: "Unknown",
  auth_required: "Auth required",
  unsupported_webpage: "Unsupported",
  failed: "Failed",
};

export const fields = {
  name: "Filename",
  members: "Parts",
  size: "Total size",
  url_display: "Source host",
  segments_active: "Connections",
  state: "Status",
  down_bps: "Speed",
  eta: "ETA",
  downloaded: "Loaded",
  progress: "Progress",
  availability: "Availability",
  folder: "Destination",
  priority: "Priority",
  comment: "Comment",
  added_at: "Added",
};
export type Column = keyof typeof fields;
export const defaultCols: Column[] = [
  "name",
  "size",
  "progress",
  "state",
  "down_bps",
  "eta",
  "segments_active",
  "url_display",
];

export function availability(j: Job): string {
  if (j.state === "finished" || j.state === "downloading" || j.state === "verifying") {
    return "Online";
  }
  if (j.state === "needs_link") return "Needs link";
  if (j.state === "error") {
    const code = j.error?.code || "";
    const status = j.error?.http_status;
    if (status === 404 || status === 410 || code === "SHARE_GONE") return "Unavailable";
    if (status === 401 || status === 403 || code === "SHARE_PRIVATE") return "Auth required";
    if (code === "SHARE_NOT_A_FILE" || code === "SHARE_FOLDER" || code === "NOT_A_FILE") {
      return "Unsupported";
    }
    return "Offline / Error";
  }
  return "Unknown";
}

export function bytes(n: number | null) {
  if (n == null) return "—";
  let i = 0;
  while (n >= 1000 && i < 4) {
    n /= 1000;
    i++;
  }
  return n.toFixed(i ? 1 : 0) + " " + ["B", "kB", "MB", "GB", "TB"][i];
}

export function formatRateBps(bps: number | null | undefined): string {
  if (!bps || bps <= 0) return "Unlimited";
  return bytes(bps) + "/s";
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

export function jobValue(
  j: Job,
  key: Column,
  comment = "",
  memberCount = 1,
): string | number | null {
  switch (key) {
    case "progress":
      return progress(j);
    case "availability":
      return availability(j);
    case "comment":
      return comment || null;
    case "members":
      return memberCount;
    default:
      return j[key];
  }
}

export function compareJobs(
  a: Job,
  b: Job,
  key: Column,
  dir: number,
  comments: Record<string, string> = {},
  memberCounts: Record<string, number> = {},
) {
  const x = jobValue(a, key, comments[a.id], memberCounts[a.id] ?? 1);
  const y = jobValue(b, key, comments[b.id], memberCounts[b.id] ?? 1);
  const xm = x == null || x === "";
  const ym = y == null || y === "";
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

export function reorderCols(cols: Column[], key: Column, delta: number): Column[] {
  const i = cols.indexOf(key);
  const j = i + delta;
  if (i < 0 || j < 0 || j >= cols.length) return cols;
  const next = [...cols];
  [next[i], next[j]] = [next[j], next[i]];
  return next;
}

export function computeOverview(
  jobs: Job[],
  groups: Groups,
  membership: Record<string, string>,
) {
  let knownTotal = 0;
  let unknownCount = 0;
  let downloaded = 0;
  let knownRemaining = 0;
  let active = 0;
  let queued = 0;
  let paused = 0;
  let failed = 0;
  let finished = 0;
  let speed = 0;
  let connections = 0;
  let activeRemaining = 0;
  let activeHasKnown = false;
  const usedGroups = new Set<string>();
  for (const j of jobs) {
    const g = membership[j.id];
    if (g && groups[g]) usedGroups.add(g);
    downloaded += j.downloaded;
    if (j.size == null) {
      unknownCount++;
    } else {
      knownTotal += j.size;
      knownRemaining += Math.max(0, j.size - j.downloaded);
    }
    if (j.state === "downloading" || j.state === "resolving" || j.state === "verifying") {
      active++;
      speed += j.down_bps;
      connections += j.segments_active;
      if (j.size != null) {
        activeRemaining += Math.max(0, j.size - j.downloaded);
        activeHasKnown = true;
      }
    } else if (j.state === "queued") {
      queued++;
    } else if (j.state === "paused") {
      paused++;
    } else if (j.state === "error" || j.state === "needs_link") {
      failed++;
    } else if (j.state === "finished") {
      finished++;
    }
  }
  return {
    packages: Object.keys(groups).length,
    populatedPackages: usedGroups.size,
    links: jobs.length,
    knownTotal: jobs.length === unknownCount && jobs.length > 0 ? null : knownTotal,
    unknownCount,
    downloaded,
    knownRemaining: jobs.length === unknownCount && jobs.length > 0 ? null : knownRemaining,
    speed,
    active,
    queued,
    paused,
    failed,
    finished,
    connections,
    eta: activeHasKnown && speed > 0 ? Math.floor(activeRemaining / speed) : null,
  };
}

export const active = (j: Job) =>
  ["resolving", "downloading", "verifying", "queued"].includes(j.state);

export function can(op: string, j: Job): boolean {
  switch (op) {
    case "resume":
      return ["paused", "queued"].includes(j.state) && j.paused_by !== "disabled";
    case "force":
      return j.state === "queued" || (j.state === "paused" && ["user","stopped","skipped"].includes(j.paused_by || ""));
    case "disable":
      return can("pause",j) || ["user","stopped"].includes(j.paused_by || "");
    case "enable":
      return j.paused_by === "disabled";
    case "skip":
      return j.state === "queued";
    case "stop":
    case "pause":
      return (active(j) && j.state !== "verifying") || ["desktop_queue","skipped"].includes(j.paused_by || "");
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

export function jobEquals(a: Job, b: Job): boolean {
  return (
    a === b ||
    (a.id === b.id &&
      a.name === b.name &&
      a.state === b.state &&
      a.size === b.size &&
      a.downloaded === b.downloaded &&
      a.down_bps === b.down_bps &&
      a.eta === b.eta &&
      a.segments_active === b.segments_active &&
      a.segments_requested === b.segments_requested &&
      a.priority === b.priority &&
      a.folder === b.folder &&
      a.url_display === b.url_display &&
      a.verified === b.verified &&
      a.verification_state === b.verification_state &&
      a.notice === b.notice &&
      a.paused_by === b.paused_by &&
      a.error?.message === b.error?.message &&
      a.error?.code === b.error?.code &&
      a.error?.http_status === b.error?.http_status &&
      a.queue_position === b.queue_position)
  );
}

// Classify on explicit submission only. Ordinary links still go through
// LinkGrabber's Rust share-link and HTTP handling.
export function torrentSource(line: string) {
  const value = line.trim();
  if (/^magnet:/i.test(value)) return "magnet";
  if (/^https?:/i.test(value)) {
    try {
      if (/\.torrent$/i.test(new URL(value).pathname)) return "metadata-url";
    } catch {
      // Keep the normal HTTP validation error.
    }
  } else if (/\.torrent$/i.test(value)) return "local";
  return null;
}

export function torrentSelection(
  files: { index: number; length: number }[],
  ids: number[],
) {
  const selected = new Set(ids);
  return files.reduce((n, f) => n + (selected.has(f.index) ? f.length : 0), 0);
}

/** Compares selected torrent payload size against destination free space without treating unknown as zero. */
export function torrentSpaceStatus(
  selectedBytes: number,
  availableBytes: number | null,
): { level: "unknown" | "empty" | "ok" | "tight" | "insufficient"; text: string } {
  if (selectedBytes <= 0) {
    return { level: "empty", text: "No files selected" };
  }
  if (availableBytes == null) {
    return { level: "unknown", text: "Free space unknown" };
  }
  if (selectedBytes > availableBytes) {
    return {
      level: "insufficient",
      text: `Exceeds available space by ${bytes(selectedBytes - availableBytes)}`,
    };
  }
  const left = availableBytes - selectedBytes;
  if (left < 200_000_000) {
    return { level: "tight", text: `Low headroom: ${bytes(left)} left` };
  }
  return { level: "ok", text: `${bytes(left)} free after selection` };
}

export function fileExt(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? "";
  const dot = name.lastIndexOf(".");
  if (dot <= 0 || dot === name.length - 1) return "";
  return name.slice(dot).toLowerCase();
}

export function torrentExtensions(files: { path: string }[], limit = 24): string[] {
  const counts = new Map<string, number>();
  for (const f of files) {
    const ext = fileExt(f.path);
    if (ext && ext.length <= 12) counts.set(ext, (counts.get(ext) ?? 0) + 1);
  }
  return [...counts.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, limit)
    .map(([ext]) => ext);
}

export function filterTorrentFiles<T extends { path: string }>(
  files: T[],
  query: string,
  ext: string,
): T[] {
  const q = query.trim().toLowerCase();
  const wantExt = ext.trim().toLowerCase();
  if (!q && !wantExt) return files;
  return files.filter((f) => {
    if (wantExt && fileExt(f.path) !== wantExt) return false;
    if (q && !f.path.toLowerCase().includes(q)) return false;
    return true;
  });
}

export function invertTorrentSelection(
  chosen: number[],
  targets: { index: number }[],
): number[] {
  const set = new Set(chosen);
  for (const f of targets) {
    if (set.has(f.index)) set.delete(f.index);
    else set.add(f.index);
  }
  return [...set];
}

// A collapsed package still represents every member, independent of search filters.
export function toggleMembers(selected: string[], members: string[]) {
  const set = new Set(selected);
  const clear = members.every(id => set.has(id));
  for (const id of members) {
    if (clear) set.delete(id);
    else set.add(id);
  }
  return Array.from(set);
}

export function removable(j: Job, v: View, before?: number) {
  return j.state === "finished" && !v.extraction_error &&
    (!v.extractions?.[j.id] || v.extractions[j.id].state === "completed") &&
    (before === undefined || (!!j.finished_at && j.finished_at < before));
}
