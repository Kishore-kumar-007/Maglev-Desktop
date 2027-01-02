import React, { useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Plus,
  Play,
  Pause,
  PauseCircle, PlayCircle, StopCircle, Square,
  RotateCw,
  X,
  ListMinus,
  FolderOpen,
  Settings,
  PanelLeft,
  PanelBottom,
  Search,
  Columns3,
  FolderPlus,
  ChevronDown,
  ChevronRight,
  ChevronUp,
  ChevronLeft,
  ChevronsUp,
  ChevronsDown,
  Folder,
  MoreHorizontal,
  ArrowDown,
  Layers,
  Clock,
  CheckCircle,
  AlertCircle,
  ShieldCheck,
  Link2,
  Download,
  BarChart3,
} from "lucide-react";
import {
  View,
  Column,
  Density,
  Job,
  Workspace,
  labels,
  compareJobs,
  computeOverview,
  defaultCols,
  densities,
  duration,
  bytes,
  formatRateBps,
  fields,
  load,
  active,
  can, toggleMembers, removable,
  reorderCols,
} from "./model";
import { Row, Meter } from "./Rows";
import { Dialog, Box } from "./Dialog";
import { Inspector } from "./Inspector";
import { Torrents } from "./Torrents";
import { Globe, Network } from "lucide-react";
import { LinkGrabber } from "./LinkGrabber";
import { SettingsPane } from "./SettingsPane";
import "./style.css";

function pref<T>(key: string, d: T) {
  const [value, set] = useState<T>(() => load(key, d));
  useEffect(() => {
    localStorage.setItem(key, JSON.stringify(value));
  }, [value]);
  return [value, set] as const;
}

const allCols = Object.keys(fields) as Column[];

const defaultWidths: Record<string, number> = {
  name: 220,
  members: 56,
  size: 86,
  url_display: 145,
  segments_active: 88,
  state: 118,
  down_bps: 96,
  eta: 72,
  downloaded: 86,
  progress: 126,
  availability: 102,
  folder: 170,
  priority: 68,
  comment: 160,
  added_at: 145,
};

function drag(e: React.PointerEvent, move: (x: number, y: number) => void) {
  e.preventDefault();
  e.stopPropagation();
  const on = (v: PointerEvent) =>
    move(v.clientX - e.clientX, v.clientY - e.clientY);
  window.addEventListener("pointermove", on);
  window.addEventListener(
    "pointerup",
    () => window.removeEventListener("pointermove", on),
    { once: true },
  );
}

function App() {
  const [v, set] = useState<View>(),
    [error, warn] = useState(""),
    [workspace, setWorkspace] = pref<Workspace>("workspace", "downloads"),
    [density, setDensity] = pref<Density>("density", "compact"),
    [overviewOpen, setOverviewOpen] = pref("overview", true),
    [torrentSummary,summary]=useState({count:0,active:0,down:0,up:0}),
    [torrentInput, route] = useState<string | null>(),
    [grabCount, setGrabCount] = useState(0),
    [query, search] = useState(""),
    [filter, show] = useState("all"),
    [sel, select] = useState<string[]>([]),
    [box, dialog] = useState<Box>(),
    [theme, preview] = useState(""),
    [log, record] = useState<string[]>([]);
  const [menu, popup] = useState<{
    x: number;
    y: number;
    type: string;
    id?: string;
  }>();
  const [cols, columns] = pref<Column[]>("cols_v2", defaultCols);
  const [widths, width] = pref<Record<string, number>>("widths_v2", defaultWidths);
  const [collapsed, fold] = pref<string[]>("fold", []);
  const [visible, panels] = pref("panels", [false, false]);
  const [height, resize] = pref("height", 185);
  const [sort, order] = useState<{ key: Column; dir: number }>();
  const [viewport, setViewport] = useState({ top: 0, height: 640 });
  const latest = useRef<View | undefined>(undefined),
    anchor = useRef(""),
    focus = useRef(""),
    input = useRef<HTMLInputElement>(null),
    grid = useRef<HTMLDivElement>(null),
    scrollPos = useRef<Record<string, number>>({});

  const safeCols = useMemo(() => {
    const valid = cols.filter((c) => allCols.includes(c));
    return valid.length ? valid : defaultCols;
  }, [cols]);

  function accept(x: View) {
    const old = latest.current;
    if (old && old.seq >= x.seq) return;
    if (old) {
      const states = new Map(old.jobs.map((j) => [j.id, j.state]));
      const changes = x.jobs
        .filter((j) => states.get(j.id) !== j.state)
        .map(
          (j) =>
            new Date().toLocaleTimeString() +
            "  " +
            j.name +
            " · " +
            (labels[j.state] || j.state) +
            " " +
            (j.error?.message || ""),
        );
      if (changes.length) record((p) => [...changes, ...p].slice(0, 100));
    }
    latest.current = x;
    if (typeof x.grab_count === "number") setGrabCount(x.grab_count);
    set(x);
  }

  const refresh = () =>
    invoke<View>("snapshot")
      .then((x) => {
        accept(x);
      })
      .catch((e) => warn(String(e)));

  const send = async (action: object) => {
    const x = await invoke<View>("apply", { action });
    accept(x);
    return x;
  };

  useEffect(() => {
    const listener = listen<View>("desktop-update", (e) => accept(e.payload));
    listener.then(refresh).catch((e) => warn(String(e)));
    window.addEventListener("focus", refresh);
    return () => {
      listener.then((off) => off());
      window.removeEventListener("focus", refresh);
    };
  }, []);

  // Track viewport size for Downloads table windowing (keeps DOM size constant at 100-10,000+ rows).
  useEffect(() => {
    const el = grid.current;
    if (!el) return;
    const sync = () =>
      setViewport((prev) =>
        prev.top === el.scrollTop && prev.height === el.clientHeight
          ? prev
          : { top: el.scrollTop, height: el.clientHeight || 640 },
      );
    sync();
    const ro = new ResizeObserver(sync);
    ro.observe(el);
    return () => ro.disconnect();
  }, [v != null, workspace]);

  const [opening, setOpening] = useState(false);
  const [launchError, setLaunchError] = useState("");
  const [canBrowse, enableBrowser] = useState(false);
  const [candidate, receive] = useState<{url:string}>();
  useEffect(() => {
    const listener = listen<string>("browser-candidate", ({payload}) => {
      if (payload.startsWith("magnet:?")) {
        route(payload);
        setWorkspace("torrents");
      } else {
        receive({url: payload});
        setWorkspace("linkgrabber");
      }
    });
    listener.then(() => invoke<boolean>("supported")).then(enableBrowser).catch(() => enableBrowser(false));
    return () => { void listener.then(stop => stop()); };
  }, []);

  useEffect(() => {
    const action = listen<string>("tray-action", ({ payload }) => {
      if (payload === "md.add") {
        setWorkspace("downloads");
        dialog({ mode: "add" });
      } else if (payload === "md.grab") setWorkspace("linkgrabber");
      else if (payload === "md.settings") setWorkspace("settings");
    });
    const fail = listen<string>("tray-error", ({ payload }) => warn(payload));
    return () => {
      void action.then(off => off());
      void fail.then(off => off());
    };
  }, []);

  // Preserve per-tab scroll position on workspace switch.
  const switchTab = (next: Workspace) => {
    if (workspace === "downloads" && grid.current) {
      scrollPos.current.downloads = grid.current.scrollTop;
    }
    setWorkspace(next);
    popup(undefined);
    if (next === "downloads") {
      requestAnimationFrame(() => {
        if (grid.current) {
          grid.current.scrollTop = scrollPos.current.downloads || 0;
          setViewport({
            top: grid.current.scrollTop,
            height: grid.current.clientHeight || 640,
          });
        }
      });
    }
  };

  const jobs = v?.jobs || [];
  const prefs = v?.settings.prefs;
  const comments = v?.settings.comments || {};
  const { groups, membership } = v?.settings.packages || {
    groups: {},
    membership: {},
  };

  const overview = useMemo(
    () => computeOverview(jobs, groups, membership),
    [jobs, groups, membership],
  );

  const memberCounts = useMemo(() => {
    const byPkg: Record<string, number> = {};
    for (const j of jobs) {
      const k = membership[j.id];
      if (k) byPkg[k] = (byPkg[k] || 0) + 1;
    }
    const perJob: Record<string, number> = {};
    for (const j of jobs) {
      const k = membership[j.id];
      perJob[j.id] = k ? byPkg[k] || 1 : 1;
    }
    return perJob;
  }, [jobs, membership]);

  const { counts, blocks, shown } = useMemo(() => {
    const counts: Record<string, number> = { all: jobs.length };
    const lists = new Map<string, Job[]>([
      ["", []],
      ...Object.keys(groups).map((k) => [k, []] as [string, Job[]]),
    ]);
    const q = query.trim().toLowerCase();
    for (const j of jobs) {
      const st =
        j.state === "needs_link"
          ? "error"
          : j.state === "resolving"
            ? "downloading"
            : j.state;
      counts[st] = (counts[st] || 0) + 1;
      const k = membership[j.id] || "";
      if (
        (filter === "all" || filter === st) &&
        (!q ||
          [j.name, j.url_display, j.folder, groups[k]?.name, comments[j.id]]
            .join(" ")
            .toLowerCase()
            .includes(q))
      ) {
        (lists.get(k) || lists.get("")!).push(j);
      }
    }
    if (sort) {
      for (const list of lists.values()) {
        list.sort((a, b) =>
          compareJobs(a, b, sort.key, sort.dir, comments, memberCounts),
        );
      }
    }
    const blocks = [...lists].filter(
      ([k, list]) => list.length || (k && filter === "all" && !q),
    );
    const shown = blocks.flatMap(([k, l]) => (collapsed.includes(k) ? [] : l));
    return { counts, blocks, shown };
  }, [jobs, groups, membership, comments, memberCounts, filter, query, sort, collapsed]);

  const chosen = useMemo(() => new Set(sel), [sel]);
  const selected = useMemo(() => jobs.filter((j) => chosen.has(j.id)), [jobs, chosen]);
  const movableIds = useMemo(
    () => selected.filter((j) => j.state !== "finished").map((j) => j.id),
    [selected],
  );
  const toggle = (i: number) =>
    panels(visible.map((x, n) => (n === i ? !x : x)));
  const handle = (p: Promise<unknown>) => p.catch((e) => warn(String(e)));

  const [receipt, setReceipt] = useState("");
  function queue(op: string, ids?: string[], scope = "http") {
    handle(send({ type: "queue", op, ids, scope }).then(({ outcome }) => {
      if (outcome) setReceipt(((scope === "http" ? "HTTP " : scope === "all" ? "Transfers " : "Torrents ") + op + (ids ? " selection" : " all")) +
        " · " + outcome[0] + " eligible · " + outcome[1] + " skipped");
    }).catch(e => { refresh(); throw e; }));
  }

  function action(op: string, items = selected) {
    if (["pause", "resume", "stop", "retry", "force", "disable", "enable", "skip"].includes(op))
      return queue(op === "resume" ? "start" : op, items.map(j => j.id));
    const ids = items.filter((j) => op === "remove" ? v && removable(j, v) : can(op, j)).map((j) => j.id);
    if (!ids.length) return;
    if (op === "remove" || (op === "cancel" && prefs?.confirm))
      return dialog({ mode: "confirm", op, ids });
    handle(
      (async () => {
        for (const id of ids) await send({ type: "job", id, op });
      })(),
    );
  }

  function queueMove(op: "top" | "up" | "down" | "bottom", items = selected) {
    const ids = items.filter((j) => j.state !== "finished").map((j) => j.id);
    if (!ids.length) return;
    // Clear visual column sorting so real persisted queue order is immediately visible.
    order(undefined);
    handle(send({ type: "queue_move", ids, op }));
  }

  function pick(id: string, ctrl = false, shift = false) {
    const i = shown.findIndex((j) => j.id === anchor.current),
      n = shown.findIndex((j) => j.id === id);
    if (shift && i >= 0)
      select(shown.slice(Math.min(i, n), Math.max(i, n) + 1).map((j) => j.id));
    else {
      anchor.current = id;
      select(
        ctrl
          ? chosen.has(id)
            ? sel.filter((k) => k !== id)
            : [...sel, id]
          : [id],
      );
    }
    focus.current = id;
  }

  const rowPx = densities.find((d) => d.id === density)?.rowPx || 21;
  const groupRowPx = Math.max(22, rowPx);

  // Flatten visible package headers + member rows for O(viewport) DOM windowing.
  const members = useMemo(() => {
    const groups = new Map<string, string[]>();
    for (const j of jobs) {
      const k = membership[j.id];
      if (!k) continue;
      if (!groups.has(k)) groups.set(k, []);
      groups.get(k)!.push(j.id);
    }
    return groups;
  }, [jobs, membership]);

  const pkgStats = useMemo(() => {
    const m = new Map<
      string,
      { count: number; finished: number; total: number; done: number; unknown: boolean; speed: number; eta: number | null }
    >();
    for (const k of Object.keys(groups)) {
      m.set(k, { count: 0, finished: 0, total: 0, done: 0, unknown: false, speed: 0, eta: null });
    }
    for (const j of jobs) {
      const k = membership[j.id];
      const s = k ? m.get(k) : undefined;
      if (!s) continue;
      s.count++;
      if (j.state === "finished") s.finished++;
      if (j.size == null) s.unknown = true;
      else s.total += j.size;
      s.done += j.downloaded;
      s.speed += j.down_bps;
    }
    for (const s of m.values()) {
      s.eta = !s.unknown && s.speed > 0 ? Math.floor(Math.max(0, s.total - s.done) / s.speed) : null;
    }
    return m;
  }, [jobs, groups, membership]);

  const flatRows = useMemo(() => {
    const out: (
      | { kind: "group"; k: string; y: number; h: number }
      | { kind: "job"; j: Job; k: string; y: number; h: number }
    )[] = [];
    let y = 0;
    for (const [k, list] of blocks) {
      if (k) {
        out.push({ kind: "group", k, y, h: groupRowPx });
        y += groupRowPx;
      }
      if (!collapsed.includes(k)) {
        for (const j of list) {
          out.push({ kind: "job", j, k, y, h: rowPx });
          y += rowPx;
        }
      }
    }
    return { items: out, totalH: y };
  }, [blocks, collapsed, rowPx, groupRowPx]);

  const { winStart, winEnd, topPad, botPad } = useMemo(() => {
    const items = flatRows.items;
    if (items.length <= 80) {
      return { winStart: 0, winEnd: items.length, topPad: 0, botPad: 0 };
    }
    const overscan = 12;
    const minY = Math.max(0, viewport.top);
    const maxY = minY + viewport.height;
    let lo = 0,
      hi = items.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (items[mid].y + items[mid].h < minY) lo = mid + 1;
      else hi = mid;
    }
    const start = Math.max(0, lo - overscan);
    let end = lo;
    while (end < items.length && items[end].y <= maxY) end++;
    end = Math.min(items.length, end + overscan);
    const topPad = items[start]?.y || 0;
    const endBottom = end < items.length ? items[end].y : flatRows.totalH;
    return {
      winStart: start,
      winEnd: end,
      topPad,
      botPad: Math.max(0, flatRows.totalH - endBottom),
    };
  }, [flatRows, viewport]);

  function keys(e: KeyboardEvent) {
    if (box || document.querySelector("dialog[open]")) return;
    if (menu && menu.type !== "cols") {
      if (e.key === "Escape") popup(undefined);
      if (["ArrowDown","ArrowUp"].includes(e.key)) {
        e.preventDefault();
        const actions = Array.from(document.querySelectorAll<HTMLButtonElement>(".menu button:enabled"));
        const i = actions.findIndex(x => x === document.activeElement);
        actions[(i + (e.key === "ArrowDown" ? 1 : -1) + actions.length) % actions.length]?.focus();
      }
      return;
    }
    if (e.ctrlKey && e.key === "1") {
      e.preventDefault();
      switchTab("downloads");
      return;
    }
    if (e.ctrlKey && e.key === "2") {
      e.preventDefault();
      switchTab("linkgrabber");
      return;
    }
    if (e.ctrlKey && e.key==="3"){e.preventDefault();switchTab("torrents");return;}
    if (e.ctrlKey && (e.key === "4" || e.key === ",")) {
      e.preventDefault();
      switchTab("settings");
      return;
    }
    if (e.key === "Escape") {
      popup(undefined);
      if (workspace === "downloads") {
        select([]);
        search("");
        show("all");
      }
      return;
    }
    if (workspace !== "downloads") return;
    if (e.ctrlKey && e.key === "f") {
      e.preventDefault();
      input.current?.focus();
      return;
    }
    if (
      (e.target as HTMLElement).closest(
        "input,textarea,select,[contenteditable]",
      )
    )
      return;
    if (e.shiftKey && e.key === "F10" && selected.length) {
      popup({type:"job",x:Math.round(innerWidth/2-126),y:80});
      requestAnimationFrame(() => document.querySelector<HTMLButtonElement>(".menu button:enabled")?.focus());
    }
    else if (e.ctrlKey && ["n","l"].includes(e.key)) dialog({ mode: "add" });
    else if (e.ctrlKey && e.key === "a") select(shown.map((j) => j.id));
    else if (e.altKey && e.key === "Home") queueMove("top");
    else if (e.altKey && e.key === "End") queueMove("bottom");
    else if (e.altKey && e.key === "ArrowUp") queueMove("up");
    else if (e.altKey && e.key === "ArrowDown") queueMove("down");
    else if (e.key === "F5") void refresh();
    else if (e.key === "Delete") action("remove");
    else if (e.key === " " && !(e.target as HTMLElement).closest("button"))
      action(selected.some(active) ? "pause" : "resume");
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const i = shown.findIndex((j) => j.id === focus.current);
      const j =
        shown[
          Math.max(
            0,
            Math.min(shown.length - 1, i + (e.key === "ArrowUp" ? -1 : 1)),
          )
        ];
      if (j) {
        pick(j.id, false, e.shiftKey);
        const row = flatRows.items.find((r) => r.kind === "job" && r.j.id === j.id);
        const el = grid.current;
        if (row && el) {
          if (row.y < el.scrollTop) el.scrollTop = row.y;
          else if (row.y + row.h > el.scrollTop + el.clientHeight) {
            el.scrollTop = row.y + row.h - el.clientHeight;
          }
        }
      }
    } else return;
    e.preventDefault();
  }

  useEffect(() => {
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  });

  function pop(e: React.MouseEvent, type: string, id?: string) {
    e.stopPropagation();
    e.preventDefault();
    popup({
      x: Math.max(8, Math.min(e.clientX, innerWidth - 260)),
      y: Math.max(8, Math.min(e.clientY, innerHeight - 540)),
      type,
      id,
    });
  }

  if (!v || !prefs)
    return (
      <main className="loading">
        {error || "Opening download history…"}
        {error && <button onClick={refresh}>Retry</button>}
      </main>
    );

  const stats = v.stats;
  const context = menu?.id
    ? jobs.filter((j) => membership[j.id] === menu.id)
    : selected;
  const size = (k: string) => widths[k] || defaultWidths[k] || 120;
  const hasFilters = Boolean(query.trim() || filter !== "all");

  return (
    <main
      data-theme={theme || prefs.theme}
      data-density={density}
      style={{ ["--row-h" as string]: rowPx + "px" }}
      onClick={() => popup(undefined)}
    >
      <header className="toolbar" hidden={workspace==="torrents"}>
        <button
          title="Toggle sidebar"
          aria-label="Toggle sidebar"
          aria-pressed={visible[0]}
          disabled={workspace !== "downloads"}
          onClick={() => toggle(0)}
        >
          <PanelLeft />
        </button>
        <button
          className="add"
          onClick={() => dialog({ mode: "add" })}
          title="Add links (Ctrl+N)"
          aria-label="Add links"
        >
          <Plus />
          <span>Add</span>
        </button>
        <button title="New package" aria-label="New package" onClick={() => dialog({ mode: "package" })}>
          <FolderPlus />
        </button>
        <em />
        <div className="http-controls" role="group" aria-label="All HTTP downloads including hidden rows">
          <button title="Start all eligible HTTP downloads, keeping manual pauses"
            aria-label="Start all HTTP downloads" onClick={() => queue("start")}><PlayCircle /> All</button>
          <button title={v.queue === "paused" ? "Resume all globally paused HTTP downloads" :
              v.queue === "stopped" ? "HTTP stopped. Use Start All to continue" : "Pause all HTTP downloads including future additions"}
            aria-label={v.queue === "paused" ? "Resume all HTTP downloads" : "Pause all HTTP downloads"}
            disabled={v.queue === "stopped"} aria-pressed={v.queue === "paused"}
            onClick={() => queue(v.queue === "paused" ? "resume" : "pause")}>
            {v.queue === "paused" ? <><Play /><span>Resume</span></> : <PauseCircle />}</button>
          <button title="Stop all HTTP downloads and hold the queue until Start All"
            aria-label="Stop all HTTP downloads" aria-pressed={v.queue === "stopped"}
            onClick={() => queue("stop")}><StopCircle /></button>
          <button title="More scopes · live torrents or all transfers" aria-label="Choose transfer scope"
            onClick={e => pop(e,"scope")}><ChevronDown /></button>
        </div>
        <em />
        <button
          title="Start / Resume selection (Space)"
          aria-label="Start or resume selection"
          disabled={v.queue === "paused" || !selected.some((j) => can("resume", j) && j.state === "paused")}
          onClick={() => action("resume")}
        >
          <Play />
        </button>
        <button
          title="Pause selection (Space)"
          aria-label="Pause selection"
          disabled={!selected.some((j) => can("pause", j))}
          onClick={() => action("pause")}
        >
          <Pause />
        </button>
        <button title="Stop selection and retain partial files until individually restarted"
          aria-label="Stop selection" disabled={!selected.some(j => can("stop", j))}
          onClick={() => action("stop")}><Square /></button>
        <button
          title="Retry failed selection"
          aria-label="Retry failed selection"
          disabled={v.queue !== "running" || !selected.some((j) => can("retry", j))}
          onClick={() => action("retry")}
        >
          <RotateCw />
        </button>
        <button
          className="cancel"
          title="Cancel unfinished selection"
          aria-label="Cancel unfinished selection"
          disabled={!selected.some((j) => can("cancel", j))}
          onClick={() => action("cancel")}
        >
          <X />
        </button>
        <em />
        <button
          title="Move to top of queue (Alt+Home)"
          aria-label="Move to top of queue"
          disabled={!movableIds.length}
          onClick={() => queueMove("top")}
        >
          <ChevronsUp />
        </button>
        <button
          title="Move up in queue (Alt+Up)"
          aria-label="Move up in queue"
          disabled={!movableIds.length}
          onClick={() => queueMove("up")}
        >
          <ChevronUp />
        </button>
        <button
          title="Move down in queue (Alt+Down)"
          aria-label="Move down in queue"
          disabled={!movableIds.length}
          onClick={() => queueMove("down")}
        >
          <ChevronDown />
        </button>
        <button
          title="Move to bottom of queue (Alt+End)"
          aria-label="Move to bottom of queue"
          disabled={!movableIds.length}
          onClick={() => queueMove("bottom")}
        >
          <ChevronsDown />
        </button>
        <em />
        <button
          className="remove"
          title="Remove completed from history (Delete)"
          aria-label="Remove completed from history"
          disabled={!selected.some(j => removable(j,v))}
          onClick={() => action("remove")}
        >
          <ListMinus />
        </button>
        <button
          title="Open destination folder"
          aria-label="Open destination folder"
          disabled={selected.length !== 1}
          onClick={() => action("reveal")}
        >
          <FolderOpen />
        </button>
        <button title="More actions" aria-label="More actions" onClick={(e) => pop(e, "job")}>
          <MoreHorizontal />
        </button>

        <div className="toolbar-right">
          <select
            className="status-filter"
            aria-label="Filter by status"
            value={filter}
            onChange={(e) => {
              show(e.target.value);
              select([]);
            }}
          >
            {Object.keys(labels)
              .slice(0, 7)
              .map((key) => (
                <option key={key} value={key}>
                  {labels[key]} ({counts[key] || 0})
                </option>
              ))}
          </select>
          <div className="search">
            <Search />
            <input
              type="search"
              ref={input}
              placeholder="Search name, host, pkg, folder…"
              value={query}
              onChange={(e) => {
                search(e.target.value);
                select([]);
              }}
            />
            {hasFilters && (
              <button
                type="button"
                className="clear-btn"
                title="Clear search and filters"
                onClick={() => {
                  search("");
                  show("all");
                  select([]);
                }}
              >
                <X />
              </button>
            )}
          </div>
          <select
            className="density-pick"
            aria-label="Row density"
            title="Row density"
            value={density}
            onChange={(e) => setDensity(e.target.value as Density)}
          >
            {densities.map((d) => (
              <option key={d.id} value={d.id}>
                {d.label}
              </option>
            ))}
          </select>
          <button
            title="Choose and reorder columns"
            aria-label="Choose and reorder columns"
            disabled={workspace !== "downloads"}
            onClick={(e) => pop(e, "cols")}
          >
            <Columns3 />
          </button>
          <button
            title="Toggle Download Overview"
            aria-label="Toggle Download Overview"
            aria-pressed={overviewOpen}
            disabled={workspace !== "downloads"}
            onClick={() => setOverviewOpen(!overviewOpen)}
          >
            <BarChart3 />
          </button>
          <button
            title="Toggle Inspector"
            aria-label="Toggle Inspector"
            aria-pressed={visible[1]}
            disabled={workspace !== "downloads"}
            onClick={() => toggle(1)}
          >
            <PanelBottom />
          </button>
          <button
            title="Settings (Ctrl+,)"
            aria-label="Settings"
            aria-pressed={workspace === "settings"}
            onClick={() => switchTab("settings")}
          >
            <Settings />
          </button>
        </div>
      </header>

      <nav className="workspace-tabs" aria-label="Workspaces">
        <button
          aria-pressed={workspace === "downloads"}
          onClick={() => switchTab("downloads")}
        >
          <Download />
          Downloads
          <small>{jobs.length}</small>
        </button>
        <button
          aria-pressed={workspace === "linkgrabber"}
          onClick={() => switchTab("linkgrabber")}
        >
          <Link2 />
          LinkGrabber
          <small>{grabCount}</small>
        </button>
        <button
          aria-pressed={workspace === "torrents"}
          onClick={() => switchTab("torrents")}
        >
          <Network />
          Torrents<small>{torrentSummary.count}</small>
        </button>
        {canBrowse && <button disabled={opening} onClick={() => {
          setOpening(true);
          setLaunchError("");
          invoke("browse")
            .catch(e => setLaunchError("Browser startup failed: " + String(e)))
            .finally(() => setOpening(false));
        }}>
          <Globe /> {opening ? "Opening…" : "Browser"}
        </button>}
        <button
          aria-pressed={workspace === "settings"}
          onClick={() => switchTab("settings")}
        >
          <Settings />
          Settings
        </button>
      </nav>

      {(launchError || error) && (
        <div role="alert" onClick={() => launchError ? setLaunchError("") : warn("")}>
          {launchError || error} ×
        </div>
      )}

      <div className="body" hidden={workspace !== "downloads"}>
        {visible[0] && (
          <nav className="side">
            {Object.keys(labels)
              .slice(0, 7)
              .map((key, i) => {
                const I = [
                  Layers,
                  ArrowDown,
                  Clock,
                  Pause,
                  ShieldCheck,
                  CheckCircle,
                  AlertCircle,
                ][i];
                return (
                  <button
                    key={key}
                    aria-pressed={filter === key}
                    onClick={() => {
                      show(key);
                      select([]);
                    }}
                  >
                    <I />
                    {labels[key]}
                    <small>{counts[key] || 0}</small>
                  </button>
                );
              })}
          </nav>
        )}
        <article>
          <div
            className="grid"
            ref={grid}
            tabIndex={0}
            aria-label="Downloads"
            onScroll={(e) => {
              const el = e.currentTarget;
              setViewport({ top: el.scrollTop, height: el.clientHeight || 640 });
            }}
          >
            <table style={{ width: safeCols.reduce((n, k) => n + size(k), 0) }}>
              <colgroup>
                {safeCols.map((k) => (
                  <col key={k} style={{ width: size(k) }} />
                ))}
              </colgroup>
              <thead>
                <tr>
                  {safeCols.map((k) => (
                    <th
                      className={k}
                      key={k}
                      onContextMenu={(e) => pop(e, "cols")}
                      onClick={() =>
                        order(
                          sort?.key === k
                            ? sort.dir === 1
                              ? { key: k, dir: -1 }
                              : undefined
                            : { key: k, dir: 1 },
                        )
                      }
                    >
                      {fields[k]}{" "}
                      {sort?.key === k ? (sort.dir === 1 ? "▴" : "▾") : ""}
                      <i
                        onClick={(e) => e.stopPropagation()}
                        onPointerDown={(e) =>
                          drag(e, (x) =>
                            width({
                              ...widths,
                              [k]: Math.max(48, Math.min(750, size(k) + x)),
                            }),
                          )
                        }
                      />
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody
                onClick={(e) => {
                  const id = (e.target as HTMLElement).closest("tr")?.dataset
                    .id;
                  if (id) {
                    pick(id, e.ctrlKey, e.shiftKey);
                    grid.current?.focus();
                  }
                }}
                onDoubleClick={() => panels([visible[0], true])}
                onContextMenu={(e) => {
                  const id = (e.target as HTMLElement).closest("tr")?.dataset
                    .id;
                  if (id) {
                    if (!chosen.has(id)) pick(id);
                    pop(e, "job");
                  }
                }}
              >
                {topPad > 0 && (
                  <tr className="spacer" aria-hidden="true">
                    <td colSpan={safeCols.length} style={{ height: topPad, padding: 0, border: 0 }} />
                  </tr>
                )}
                {flatRows.items.slice(winStart, winEnd).map((entry) => {
                  if (entry.kind === "group") {
                    const k = entry.k;
                    const groupIds = members.get(k) ?? [];
                    const picked = groupIds.filter(id => chosen.has(id)).length;
                    const closed = collapsed.includes(k);
                    const C = closed ? ChevronRight : ChevronDown;
                    const st = pkgStats.get(k) || {
                      count: 0,
                      finished: 0,
                      total: 0,
                      done: 0,
                      unknown: false,
                      speed: 0,
                      eta: null,
                    };
                    return (
                      <tr
                        key={`g:${k}`}
                        className="group"
                        onContextMenu={(e) => pop(e, "pkg", k)}
                      >
                        <td colSpan={safeCols.length}>
                          <div className="cell">
                            <button
                              onClick={() => {
                                fold(
                                  closed
                                    ? collapsed.filter((x) => x !== k)
                                    : [...collapsed, k],
                                );
                              }}
                            >
                              <C />
                              <Folder />
                              {groups[k].name}
                            </button>
                            <input type="checkbox" title="Select all package members including hidden rows"
                              aria-label={"Select " + groups[k].name}
                              disabled={!groupIds.length}
                              checked={picked > 0 && picked === groupIds.length}
                              ref={el => { if (el) el.indeterminate = picked > 0 && picked < groupIds.length; }}
                              onChange={() => select(toggleMembers(sel, groupIds))} />
                            <small>
                              {st.finished}/{st.count}
                            </small>
                            <small>
                              {st.unknown && st.total === 0
                                ? "Unknown"
                                : bytes(st.total) + (st.unknown ? "+" : "")}
                            </small>
                            <Meter
                              pct={
                                st.unknown || !st.total
                                  ? null
                                  : (100 * st.done) / st.total
                              }
                            />
                            <small>{st.speed > 0 ? bytes(st.speed) + "/s" : "—"}</small>
                            <small>ETA {duration(st.eta)}</small>
                            <button
                              title="Package actions"
                              onClick={(e) => pop(e, "pkg", k)}
                            >
                              <MoreHorizontal />
                            </button>
                          </div>
                        </td>
                      </tr>
                    );
                  }
                  const j = entry.j;
                  return (
                    <Row
                      key={j.id}
                      j={j}
                      cols={safeCols}
                      nested={!!entry.k}
                      selected={chosen.has(j.id)}
                      stopmark={v.stopmark === j.id}
                      comment={comments[j.id] || ""}
                    />
                  );
                })}
                {botPad > 0 && (
                  <tr className="spacer" aria-hidden="true">
                    <td colSpan={safeCols.length} style={{ height: botPad, padding: 0, border: 0 }} />
                  </tr>
                )}
              </tbody>
            </table>
            {!blocks.length && (
              <div className="empty">
                {jobs.length ? "No matching downloads" : "No downloads yet"}
                {hasFilters ? (
                  <button
                    onClick={() => {
                      search("");
                      show("all");
                    }}
                  >
                    Clear filter
                  </button>
                ) : (
                  <button onClick={() => dialog({ mode: "add" })}>
                    <Plus />
                    Add links
                  </button>
                )}
              </div>
            )}
          </div>
          {visible[1] && (
            <div className="inspector" style={{ height }}>
              <div
                className="grip"
                onPointerDown={(e) =>
                  drag(e, (_, y) =>
                    resize(Math.max(125, Math.min(400, height - y))),
                  )
                }
              />
              <Inspector
                j={selected[0]}
                total={stats.total_down_bps}
                log={log}
                comment={selected[0] ? comments[selected[0].id] || "" : ""}
                extraction={selected[0] ? v?.extractions?.[selected[0].id] : undefined}
                extractionError={v?.extraction_error}
                send={send}
              />
            </div>
          )}
          {overviewOpen && (
            <section className="overview" aria-label="Download overview">
              <span>
                <b>{overview.packages}</b> pkg
              </span>
              <span>
                <b>{overview.links}</b> links
              </span>
              <span>
                Total{" "}
                <b>
                  {overview.knownTotal == null ? "—" : bytes(overview.knownTotal)}
                </b>
                {overview.unknownCount > 0 && ` (+${overview.unknownCount} unk)`}
              </span>
              <span>
                Loaded <b>{bytes(overview.downloaded)}</b>
              </span>
              <span>
                Remaining{" "}
                <b>
                  {overview.knownRemaining == null
                    ? "—"
                    : bytes(overview.knownRemaining)}
                </b>
                {overview.unknownCount > 0 && overview.knownRemaining != null && "+"}
              </span>
              <span>
                Speed <b>{bytes(overview.speed)}/s</b>
              </span>
              <span>
                Active <b>{overview.active}</b>
              </span>
              <span>
                Queued <b>{overview.queued}</b>
              </span>
              <span>
                Conn <b>{overview.connections}</b>
              </span>
              <span>
                ETA <b>{duration(overview.eta)}</b>
              </span>
            </section>
          )}
        </article>
      </div>

      <div className="body" hidden={workspace !== "linkgrabber"}>
        <LinkGrabber candidate={candidate} onTorrent={(uri) => { route(uri); switchTab("torrents"); }}
          prefs={prefs}
          groups={groups}
          connections={prefs.limits.default_connections}
          onCount={setGrabCount}
          onTransferred={accept}
          onError={warn}
        />
      </div>

      <Torrents
        active={workspace === "torrents"}
        folder={prefs.folder}
        summary={summary}
        incoming={torrentInput}
        clear={() => route(undefined)}
      />
      <div className="body" hidden={workspace !== "settings"}>
        <SettingsPane
          prefs={prefs}
          nextSchedule={v.next_schedule}
          density={density}
          setDensity={setDensity}
          visible={visible}
          toggle={toggle}
          overviewOpen={overviewOpen}
          setOverviewOpen={setOverviewOpen}
          preview={preview}
          send={send}
        />
      </div>

      <footer className="status">
        {v.queue !== "running" && <b className="queue-state">HTTP {v.queue}</b>}
        {v.stopmark && (
          <button
            className="queue-result stopmark-pill"
            title="Clear stopmark (HTTP queue stops after this download finishes)"
            onClick={() => handle(send({ type: "stopmark", id: null }))}
          >
            ■ Stopmark: {jobs.find((j) => j.id === v.stopmark)?.name ?? v.stopmark} ×
          </button>
        )}
        <span>{jobs.length} downloads</span>
        {receipt && <button className="queue-result" role="status" title={receipt} onClick={() => setReceipt("")}>{receipt} ×</button>}
        {torrentSummary.count > 0 && (
          <span>
            {torrentSummary.active} active torrents · ↓{" "}
            {bytes(stats.total_down_bps + torrentSummary.down)}/s · ↑{" "}
            {bytes(torrentSummary.up)}/s
          </span>
        )}
        {workspace === "downloads" && <span>{selected.length} selected</span>}
        {workspace === "downloads" && sort && (
          <span className="sort-badge">
            Sorted by {fields[sort.key]} {sort.dir === 1 ? "▴" : "▾"}
          </span>
        )}
        <em />
        <button
          type="button"
          className="status-limit"
          title="Toggle temporary HTTP speed limit (configure in Settings → Bandwidth)"
          onClick={() => void send({ type: "toggle_alt_speed" }).catch((e) => warn(String(e)))}
        >
          {prefs?.bandwidth?.alt_enabled && (prefs.bandwidth.alt_http_down_bps || 0) > 0
            ? `Alt cap: ${formatRateBps(stats.global_http_down_bps)}`
            : `Cap: ${formatRateBps(stats.global_http_down_bps)}`}
        </button>
        {overviewOpen ? (
          <span>
            {stats.paused_jobs} paused · {stats.finished_jobs} completed ·{" "}
            {stats.failed_jobs} failed
          </span>
        ) : (
          <>
            <span>
              {stats.active_jobs} active · {stats.queued_jobs} queued ·{" "}
              {stats.paused_jobs} paused
            </span>
            <strong>
              <ArrowDown />
              {bytes(stats.total_down_bps)}/s
            </strong>
            <em />
            <span>{stats.active_connections} conn</span>
          </>
        )}
      </footer>

      {menu && (
        <nav
          className="menu"
          style={{ left: menu.x, top: menu.y }}
          onClick={(e) => {
            if (menu.type === "cols") e.stopPropagation();
          }}
        >
          {menu.type === "scope" ? (
            <>
              {["all","torrents"].map(scope => <React.Fragment key={scope}>
                <div className="menu-title">{scope === "all" ? "HTTP + live torrents" : "Live torrent session only"}</div>
                {["start","pause","resume","stop"].map(op =>
                  <button key={op} disabled={scope === "all" &&
                      ((op === "resume" && v.queue !== "paused") || (op === "pause" && v.queue === "stopped"))}
                    onClick={() => queue(op, undefined, scope)}>
                    {op === "start" ? "Start group-held downloads" :
                      op === "resume" ? "Resume group pauses" :
                      op === "pause" ? "Pause transfers and seeding" : "Stop transfers and seeding"}
                  </button>)}
              </React.Fragment>)}
              <div className="menu-title">Seeding and restored torrents require individual starts.</div>
            </>
          ) : menu.type === "cols" ? (
            <>
              <div className="menu-title">Visible columns &amp; order</div>
              {[...safeCols, ...allCols.filter((k) => !safeCols.includes(k))].map(
                (k) => {
                  const idx = safeCols.indexOf(k);
                  const checked = idx >= 0;
                  return (
                    <div key={k} className="col-item">
                      <label>
                        <input
                          type="checkbox"
                          disabled={k === "name"}
                          checked={checked}
                          onChange={() =>
                            columns(
                              checked
                                ? safeCols.filter((c) => c !== k)
                                : [...safeCols, k],
                            )
                          }
                        />
                        {fields[k]}
                      </label>
                      {checked && (
                        <span className="col-move">
                          <button
                            type="button"
                            title={`Move ${fields[k]} left`}
                            disabled={idx <= 0}
                            onClick={() => columns(reorderCols(safeCols, k, -1))}
                          >
                            <ChevronLeft />
                          </button>
                          <button
                            type="button"
                            title={`Move ${fields[k]} right`}
                            disabled={idx >= safeCols.length - 1}
                            onClick={() => columns(reorderCols(safeCols, k, 1))}
                          >
                            <ChevronRight />
                          </button>
                        </span>
                      )}
                    </div>
                  );
                },
              )}
              <button
                type="button"
                onClick={() => {
                  columns(defaultCols);
                  width(defaultWidths);
                }}
              >
                Reset columns
              </button>
            </>
          ) : (
            <>
              <div className="menu-title">{menu.id ? "Entire package" : "Selection"} · {context.length} HTTP jobs</div>
              <button
                disabled={v.queue === "paused" || !context.some(j => j.state === "paused" && can("resume",j))}
                onClick={() => action("resume", context)}
              >
                <Play />
                Start / Resume
              </button>
              {context.length === 1 && !menu.id &&
                (["needs_link", "error"].includes(context[0].state) || context[0].paused_by === "user") &&
                <button onClick={() => dialog({mode:"replacement",id:context[0].id})}>
                  <Link2 /> Restart with new URL…
                </button>}
              <button
                disabled={!context.some((j) => can("pause", j))}
                onClick={() => action("pause", context)}
              >
                <Pause />
                Pause
              </button>
              <button disabled={!context.some(j => can("stop", j))} onClick={() => action("stop", context)}>
                <Square /> Stop and keep partial files
              </button>
              <button
                disabled={v.queue !== "running" || !context.some((j) => can("retry", j))}
                onClick={() => action("retry", context)}
              >
                <RotateCw />
                Retry
              </button>
              {([
                ["force","Force start · next eligible slot"],
                ["disable","Disable"],
                ["enable","Enable · keep paused"],
                ["skip","Skip until Start All"],
              ] as const).map(([op,title]) => context.some(j => can(op,j)) &&
                <button key={op} disabled={op === "force" && v.queue !== "running"}
                  onClick={() => { if (op === "force") order(undefined); action(op,context); }}>
                  {title}
                </button>)}
              {context.length === 1 && !menu.id && context[0].state !== "finished" && (
                <button
                  onClick={() =>
                    handle(
                      send({
                        type: "stopmark",
                        id: v.stopmark === context[0].id ? null : context[0].id,
                      }),
                    )
                  }
                >
                  <Square />
                  {v.stopmark === context[0].id
                    ? "Clear stopmark"
                    : "Stop queue after this download"}
                </button>
              )}
              <button
                disabled={!context.some((j) => can("cancel", j))}
                onClick={() => action("cancel", context)}
              >
                <X />
                Cancel download
              </button>
              <button
                disabled={!context.some(j => removable(j,v))}
                onClick={() => action("remove", context)}
              >
                <ListMinus />
                Remove from history
              </button>
              <button
                disabled={context.length !== 1 || context[0].state !== "finished" || (context[0].checked && !context[0].verified)}
                onClick={() => void send({ type: "job", id: context[0].id, op: "extract" }).catch((e) => warn(String(e)))}
              >
                <FolderOpen />
                Extract archive
              </button>
              <button
                disabled={context.length !== 1}
                onClick={() => action("reveal", context)}
              >
                <FolderOpen />
                Open containing folder
              </button>
              <button
                disabled={!context.some((j) => j.state !== "finished")}
                onClick={() => queueMove("top", context)}
              >
                <ChevronsUp />
                Move to top
              </button>
              <button
                disabled={!context.some((j) => j.state !== "finished")}
                onClick={() => queueMove("up", context)}
              >
                <ChevronUp />
                Move up
              </button>
              <button
                disabled={!context.some((j) => j.state !== "finished")}
                onClick={() => queueMove("down", context)}
              >
                <ChevronDown />
                Move down
              </button>
              <button
                disabled={!context.some((j) => j.state !== "finished")}
                onClick={() => queueMove("bottom", context)}
              >
                <ChevronsDown />
                Move to bottom
              </button>
              {menu.id ? (
                <>
                  <button onClick={() => dialog({ mode: "add", id: menu.id })}>
                    Add links here
                  </button>
                  <button
                    onClick={() => dialog({ mode: "package", id: menu.id })}
                  >
                    Edit package
                  </button>
                  <button
                    onClick={() =>
                      dialog({ mode: "confirm", op: "dissolve", id: menu.id })
                    }
                  >
                    Dissolve package
                  </button>
                </>
              ) : (
                <button
                  disabled={!context.length}
                  onClick={() => dialog({ mode: "move", ids: sel })}
                >
                  Move to package…
                </button>
              )}
              <button
                disabled={!context.length}
                onClick={() =>
                  dialog({ mode: "priority", ids: context.map((j) => j.id) })
                }
              >
                Set priority…
              </button>
              <button
                onClick={() => {
                  panels([visible[0], true]);
                  grid.current?.focus();
                }}
              >
                Show inspector
              </button>
              <div className="menu-title">All packages</div>
              <button onClick={() => fold([])}>Expand all</button>
              <button onClick={() => fold(Object.keys(groups))}>Collapse all</button>
              {!menu.id && <>
                <div className="menu-title">Clean up · all HTTP history</div>
                <button disabled={!jobs.some(j => removable(j,v))}
                  onClick={() => action("remove",jobs)}>Remove completed history…</button>
                <button disabled={!jobs.some(j => removable(j,v,Date.now()/1000-30*86400))}
                  onClick={() => action("remove",jobs.filter(j => removable(j,v,Date.now()/1000-30*86400)))}>
                  Remove completed over 30 days ago…
                </button>
              </>}
            </>
          )}
        </nav>
      )}

      {box && (
        <Dialog
          box={box}
          v={v}
          send={send}
          preview={preview}
          visible={visible}
          toggle={toggle}
          close={() => {
            dialog(undefined);
            preview("");
          }}
        />
      )}
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
