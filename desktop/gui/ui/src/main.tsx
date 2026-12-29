import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Plus,
  Play,
  Pause,
  PauseCircle,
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
  Folder,
  MoreHorizontal,
  ArrowDown,
  Layers,
  Clock,
  CheckCircle,
  AlertCircle,
  ShieldCheck,
} from "lucide-react";
import {
  View,
  Column,
  Job,
  labels,
  progress,
  bytes,
  fields,
  load,
  active,
  can,
} from "./model";
import { Row, Meter } from "./Rows";
import { Dialog, Box } from "./Dialog";
import { Inspector } from "./Inspector";
import "./style.css";

function pref<T>(key: string, d: T) {
  const [value, set] = useState<T>(() => load(key, d));
  useEffect(() => {
    localStorage.setItem(key, JSON.stringify(value));
  }, [value]);
  return [value, set] as const;
}
const ops = {
  resume: ["Resume", Play],
  pause: ["Pause", Pause],
  retry: ["Retry", RotateCw],
  cancel: ["Cancel download", X],
  remove: ["Remove from history", ListMinus],
  reveal: ["Open containing folder", FolderOpen],
} as const;
const allCols = Object.keys(fields) as Column[];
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
  const [cols, columns] = pref<Column[]>("cols", allCols.slice(0, 6)),
    [widths, width] = pref<Record<string, number>>("widths", {
      name: 218,
      size: 88,
      progress: 138,
      state: 132,
      down_bps: 108,
      eta: 80,
    });
  const [collapsed, fold] = pref<string[]>("fold", []),
    [visible, panels] = pref("panels", [true, false]),
    [height, resize] = pref("height", 197);
  const [sort, order] = useState<{ key: Column; dir: number }>();
  const latest = useRef<View | undefined>(undefined),
    anchor = useRef(""),
    focus = useRef(""),
    input = useRef<HTMLInputElement>(null),
    grid = useRef<HTMLDivElement>(null);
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
            labels[j.state] +
            " " +
            (j.error?.message || ""),
        );
      if (changes.length) record((p) => [...changes, ...p].slice(0, 100));
    }
    latest.current = x;
    set(x);
  }
  const refresh = () =>
    invoke<View>("snapshot")
      .then((x) => {
        accept(x);
        warn("");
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
  const jobs = v?.jobs || [],
    prefs = v?.settings.prefs;
  const { groups, membership } = v?.settings.packages || {
    groups: {},
    membership: {},
  };
  const counts: Record<string, number> = { all: jobs.length };
  const lists = new Map<string, Job[]>([
    ["", []],
    ...Object.keys(groups).map((k) => [k, []] as [string, Job[]]),
  ]);
  for (const j of jobs) {
    const state =
      j.state === "needs_link"
        ? "error"
        : j.state === "resolving"
          ? "downloading"
          : j.state;
    counts[state] = (counts[state] || 0) + 1;
    const k = membership[j.id] || "";
    if (
      (filter === "all" || filter === state) &&
      [j.name, j.url_display, groups[k]?.name]
        .join(" ")
        .toLowerCase()
        .includes(query.toLowerCase())
    )
      (lists.get(k) || lists.get("")!).push(j);
  }
  if (sort) {
    const value = (j: Job) =>
      sort.key === "progress" ? progress(j) : j[sort.key];
    for (const list of lists.values())
      list.sort((a, b) => {
        const x = value(a) ?? "",
          y = value(b) ?? "";
        return (x < y ? -1 : x > y ? 1 : 0) * sort.dir;
      });
  }
  const blocks = [...lists].filter(
    ([k, list]) => list.length || (k && filter === "all" && !query),
  );
  const shown = blocks.flatMap(([k, l]) => (collapsed.includes(k) ? [] : l));
  const chosen = new Set(sel),
    selected = jobs.filter((j) => chosen.has(j.id));
  const toggle = (i: number) =>
    panels(visible.map((x, n) => (n === i ? !x : x)));
  const handle = (p: Promise<unknown>) => p.catch((e) => warn(String(e)));
  function action(op: string, items = selected) {
    const ids = items.filter((j) => can(op, j)).map((j) => j.id);
    if (!ids.length) return;
    if (op === "remove" || (op === "cancel" && prefs?.confirm))
      return dialog({ mode: "confirm", op, ids });
    handle(
      (async () => {
        for (const id of ids) await send({ type: "job", id, op });
      })(),
    );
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
  function keys(e: KeyboardEvent) {
    if (box) return;
    if (e.key === "Escape") {
      popup(undefined);
      select([]);
      search("");
      return;
    }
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
    if (e.ctrlKey && e.key === "n") dialog({ mode: "add" });
    else if (e.ctrlKey && e.key === ",") dialog({ mode: "preferences" });
    else if (e.ctrlKey && e.key === "a") select(shown.map((j) => j.id));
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
        grid.current
          ?.querySelector('[data-id="' + CSS.escape(j.id) + '"]')
          ?.scrollIntoView({ block: "nearest" });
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
      x: Math.min(e.clientX, innerWidth - 235),
      y: Math.min(e.clientY, innerHeight - 405),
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
  function buttons(items: Job[], full: boolean) {
    return (Object.keys(ops) as (keyof typeof ops)[]).map((k) => {
      const [label, I] = ops[k];
      return (
        <button
          key={k}
          className={k}
          title={label}
          disabled={
            !items.some((j) => can(k, j)) ||
            (k === "reveal" && items.length !== 1)
          }
          onClick={() => action(k, items)}
        >
          <I />
          {full ? (
            label
          ) : (
            <span>
              {k === "cancel"
                ? "Cancel"
                : k === "remove"
                  ? "Remove"
                  : k === "reveal"
                    ? "Folder"
                    : label}
            </span>
          )}
        </button>
      );
    });
  }
  const context = menu?.id
    ? jobs.filter((j) => membership[j.id] === menu.id)
    : selected;
  const size = (k: string) => widths[k] || 144;
  return (
    <main data-theme={theme || prefs.theme} onClick={() => popup(undefined)}>
      <header className="toolbar">
        <button
          title="Toggle sidebar"
          aria-pressed={visible[0]}
          onClick={() => toggle(0)}
        >
          <PanelLeft />
        </button>
        <button
          className="add"
          onClick={() => dialog({ mode: "add" })}
          title="Add links (Ctrl+N)"
        >
          <Plus />
          Add links
        </button>
        <button title="New package" onClick={() => dialog({ mode: "package" })}>
          <FolderPlus />
        </button>
        <em />
        {buttons(selected, false)}
        <button
          disabled={!jobs.some(active)}
          onClick={() => handle(send({ type: "pause_all" }))}
          title="Pause all"
        >
          <PauseCircle />
          <span>Pause all</span>
        </button>
        <button title="More actions" onClick={(e) => pop(e, "job")}>
          <MoreHorizontal />
        </button>
        <div className="search">
          <Search />
          <input
            type="search"
            ref={input}
            placeholder="Search downloads"
            value={query}
            onChange={(e) => {
              search(e.target.value);
              select([]);
            }}
          />
        </div>
        <button title="Columns" onClick={(e) => pop(e, "cols")}>
          <Columns3 />
        </button>
        <button
          title="Inspector"
          aria-pressed={visible[1]}
          onClick={() => toggle(1)}
        >
          <PanelBottom />
        </button>
        <button
          title="Preferences (Ctrl+,)"
          onClick={() => dialog({ mode: "preferences" })}
        >
          <Settings />
        </button>
      </header>
      {error && (
        <div role="alert" onClick={() => warn("")}>
          {error} ×
        </div>
      )}
      <div className="body">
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
          <div className="grid" ref={grid} tabIndex={0} aria-label="Downloads">
            <table style={{ width: cols.reduce((n, k) => n + size(k), 0) }}>
              <colgroup>
                {cols.map((k) => (
                  <col key={k} style={{ width: size(k) }} />
                ))}
              </colgroup>
              <thead>
                <tr>
                  {cols.map((k) => (
                    <th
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
                              [k]: Math.max(78, Math.min(750, size(k) + x)),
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
                {blocks.map(([k, list]) => {
                  const closed = collapsed.includes(k),
                    C = closed ? ChevronRight : ChevronDown;
                  const members = k
                    ? jobs.filter((j) => membership[j.id] === k)
                    : [];
                  const total = members.reduce((n, j) => n + (j.size || 0), 0),
                    done = members.reduce((n, j) => n + j.downloaded, 0),
                    unknown = members.some((j) => j.size == null);
                  return (
                    <React.Fragment key={k}>
                      {k && (
                        <tr
                          className="group"
                          onContextMenu={(e) => pop(e, "pkg", k)}
                        >
                          <td colSpan={cols.length}>
                            <div className="cell">
                              <button
                                onClick={() => {
                                  fold(
                                    closed
                                      ? collapsed.filter((x) => x !== k)
                                      : [...collapsed, k],
                                  );
                                  select([]);
                                }}
                              >
                                <C />
                                <Folder />
                                {groups[k].name}
                              </button>
                              <small>
                                {
                                  members.filter((j) => j.state === "finished")
                                    .length
                                }
                                /{members.length} complete
                              </small>
                              <Meter
                                pct={
                                  unknown || !total
                                    ? null
                                    : (100 * done) / total
                                }
                              />
                              {bytes(
                                members.reduce((n, j) => n + j.down_bps, 0),
                              )}
                              /s
                              <button
                                title="Package actions"
                                onClick={(e) => pop(e, "pkg", k)}
                              >
                                <MoreHorizontal />
                              </button>
                            </div>
                          </td>
                        </tr>
                      )}
                      {!closed &&
                        list.map((j) => (
                          <Row
                            key={j.id}
                            j={j}
                            cols={cols}
                            nested={!!k}
                            selected={chosen.has(j.id)}
                          />
                        ))}
                    </React.Fragment>
                  );
                })}
              </tbody>
            </table>
            {!blocks.length && (
              <div className="empty">
                {jobs.length ? "No matching downloads" : "No downloads yet"}
                <button onClick={() => dialog({ mode: "add" })}>
                  <Plus />
                  Add links
                </button>
              </div>
            )}
          </div>
          {visible[1] && (
            <div className="inspector" style={{ height }}>
              <div
                className="grip"
                onPointerDown={(e) =>
                  drag(e, (_, y) =>
                    resize(Math.max(135, Math.min(400, height - y))),
                  )
                }
              />
              <Inspector
                j={selected[0]}
                total={stats.total_down_bps}
                log={log}
              />
            </div>
          )}
        </article>
      </div>
      <footer className="status">
        <span>{jobs.length} downloads</span>
        <span>{selected.length} selected</span>
        <em />
        {stats.active_jobs} active · {stats.queued_jobs} queued ·{" "}
        {stats.paused_jobs} paused{" "}
        <strong>
          <ArrowDown />
          {bytes(stats.total_down_bps)}/s
        </strong>
        <em />
        {stats.active_connections} connections
      </footer>
      {menu && (
        <nav
          className="menu"
          style={{ left: menu.x, top: menu.y }}
          onClick={(e) => {
            if (menu.type === "cols") e.stopPropagation();
          }}
        >
          {menu.type === "cols" ? (
            allCols.map((k) => (
              <label key={k}>
                <input
                  type="checkbox"
                  disabled={k === "name"}
                  checked={cols.includes(k)}
                  onChange={() =>
                    columns(
                      cols.includes(k)
                        ? cols.filter((c) => c !== k)
                        : [...cols, k],
                    )
                  }
                />
                {fields[k]}
              </label>
            ))
          ) : (
            <>
              {buttons(context, true)}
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
