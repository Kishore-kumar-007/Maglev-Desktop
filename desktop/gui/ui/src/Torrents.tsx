import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Settings,
  RotateCw,
  ScanLine,
  Plus,
  Magnet,
  Play,
  Pause,
  PauseCircle,
  FolderOpen,
  Copy,
  ListMinus,
  PanelBottom,
  Columns3,
  Network,
} from "lucide-react";
import { call, TreeView, TorrentDialog } from "./TorrentDialog";
import { bytes, load } from "./model";
import { Meter } from "./Rows";
import "./torrent.css";
import { TorrentPreferences } from "./TorrentPreferences";
type Row = {
  id: number;
  hash: string;
  name: string;
  folder: string;
  total: number;
  size: number;
  done: number;
  state: string;
  uploaded: number | null;
  seed: number;
  seed_minutes?: number;
  private?: boolean;
  down: number | null;
  up: number | null;
  eta: string | null;
  seeds: number | null;
  peers: number | null;
  known: number | null;
  live: boolean;
  saved?: boolean;
  was_active?: boolean;
  paused_reason?: string | null;
  error?: string | null;
};
type View = { seq: number; rows: Row[]; loaded: boolean; saved: boolean };
type Detail = {
  files: React.ComponentProps<typeof TreeView>["files"];
  progress: number[];
  selected: number[] | null;
  peers: { down: number; up: number }[];
  trackers: string[];
  pieces?: { count: number; bins: number[] };
};
const columns = {
  name: "Name",
  size: "Selected",
  progress: "Progress",
  state: "Status",
  seeds: "Seeds",
  peers: "Peers",
  down: "Down/s",
  up: "Up/s",
  eta: "ETA",
  ratio: "Ratio",
  done: "Downloaded",
  uploaded: "Uploaded",
  total: "Total",
  folder: "Destination",
};
type Col = keyof typeof columns;
const keys = Object.keys(columns) as Col[];
function value(r: Row, k: Col) {
  return k === "progress"
    ? r.size
      ? (r.done / r.size) * 100
      : null
    : k === "ratio"
      ? r.size && r.uploaded != null
        ? r.uploaded / r.size
        : null
      : r[k];
}
function display(r: Row, k: Col) {
  const x = value(r, k);
  if (x == null) return "—";
  if (
    typeof x === "number" &&
    ["size", "total", "done", "uploaded", "down", "up"].includes(k)
  )
    return bytes(x);
  return typeof x === "number" && ["ratio", "progress"].includes(k)
    ? x.toFixed(2)
    : String(x);
}
function persist<T>(key: string, init: T) {
  const [v, set] = useState<T>(() => load("bt." + key, init));
  useEffect(() => localStorage.setItem("bt." + key, JSON.stringify(v)), [v]);
  return [v, set] as const;
}
function drag(e: React.PointerEvent, move: (x: number, y: number) => void) {
  e.preventDefault();
  e.stopPropagation();
  const update = (m: PointerEvent) =>
    move(m.clientX - e.clientX, m.clientY - e.clientY);
  window.addEventListener("pointermove", update);
  window.addEventListener(
    "pointerup",
    () => window.removeEventListener("pointermove", update),
    { once: true },
  );
}
export function Torrents({
  active,
  folder,
  summary,
  incoming,
  clear,
}: {
  active: boolean;
  folder: string;
  summary: (s: {
    count: number;
    active: number;
    down: number;
    up: number;
  }) => void;
  incoming: string | null | undefined;
  clear: () => void;
}) {
  const [view, set] = useState<View>({
      seq: 0,
      rows: [],
      loaded: false,
      saved: false,
    }),
    latest = useRef(view);
  const [prefs, settings] = useState(false),
    [removal, remove] = useState<Row[]>([]);
  const [dialog, open] = useState<string | null | undefined>(),
    [err, error] = useState(""),
    [sel, select] = useState<number[]>([]),
    [tab, inspect] = useState("General"),
    [details, detail] = useState<Detail>(),
    [query, search] = useState(""),
    [sort, order] = useState<Col>("name"),
    [asc, direction] = useState(true),
    [menu, pop] = useState<{ x: number; y: number; cols: boolean }>(),
    [trackerUrl, setTrackerUrl] = useState(""),
    [log, record] = useState<string[]>([]);
  const [cols, show] = persist("columns", keys.slice(0, 9)),
    [widths, width] = persist<Record<string, number>>("width", {
      name: 205,
      progress: 158,
      state: 109,
      seeds: 62,
      peers: 62,
    }),
    [height, resize] = persist("height", 184),
    [visible, toggle] = persist("visible", true);
  function accept(v: View) {
    if (v.seq <= latest.current.seq) return;
    const old = new Map(latest.current.rows.map((r) => [r.hash, r.state]));
    const changes = v.rows
      .filter((r) => old.get(r.hash) !== r.state)
      .map(
        (r) =>
          new Date().toLocaleTimeString() + " · " + r.name + " · " + r.state,
      );
    if (changes.length) record((l) => [...changes, ...l].slice(0, 100));
    latest.current = v;
    set(v);
    summary({
      count: v.rows.length,
      active: v.rows.filter((r) => r.live).length,
      down: v.rows.reduce((a, r) => a + (r.down || 0), 0),
      up: v.rows.reduce((a, r) => a + (r.up || 0), 0),
    });
  }
  const refresh = () =>
    call<View>("view")
      .then(accept)
      .catch((e) => error(String(e)));
  useEffect(() => {
    const l = listen<View>("torrent-update", (e) => accept(e.payload));
    l.then(refresh);
    window.addEventListener("focus", refresh);
    return () => {
      l.then((off) => off());
      window.removeEventListener("focus", refresh);
    };
  }, []);
  useEffect(() => {
    if (active && incoming !== undefined) {
      open(incoming);
      clear();
    }
    if (!active) pop(undefined);
  }, [active, incoming]);
  const rows = view.rows
    .filter((r) => (r.name || r.hash).toLowerCase().includes(query.toLowerCase()))
    .sort((a, b) => {
      const x = value(a, sort),
        y = value(b, sort);
      return x == null
        ? y == null
          ? 0
          : 1
        : y == null
          ? -1
          : (x < y ? -1 : x > y ? 1 : 0) * (asc ? 1 : -1);
    });
  const chosen = rows.filter((r) => sel.includes(r.id)),
    r = chosen[0];
  useEffect(() => {
    setTrackerUrl("");
  }, [r?.id]);
  useEffect(() => {
    detail(undefined);
    if (!active || !visible || !r) return;
    let live = true;
    const update = () =>
      call<Detail>("details", { id: r.id })
        .then((x) => {
          if (live) detail(x);
        })
        .catch(() => {});
    void update();
    const t =
      r.live && ["Peers", "Files", "Pieces"].includes(tab)
        ? setInterval(update, 1000)
        : undefined;
    return () => {
      live = false;
      clearInterval(t);
    };
  }, [active, visible, r?.hash, r?.state, tab]);
  const size = (k: Col) => widths[k] || 89;
  const eligible = (op: string, t: Row) =>
    op === "retry"
      ? t.state === "Error"
      : op === "recheck"
        ? ["Paused", "Completed"].includes(t.state) && !t.live
        : op === "reannounce"
          ? t.live
          : op === "start"
            ? t.state === "Paused" ||
              (t.state === "Completed" && t.seed > 0 && !t.live)
            : op === "pause"
              ? t.live
              : true;
  async function act(op: string, list = chosen) {
    pop(undefined);
    error("");
    if (op === "remove") {
      remove(list);
      return;
    }
    if (op === "confirmed") op = "remove";
    try {
      for (const t of list.filter((t) => eligible(op, t)))
        await call(op === "retry" ? "recheck" : op, { id: t.id });
      if (op === "remove") select([]);
    } catch (e) {
      error(String(e));
    } finally {
      void refresh();
    }
  }
  function pick(id: number, ctrl = false, shift = false) {
    const a = rows.findIndex((t) => t.id === sel[0]),
      n = rows.findIndex((t) => t.id === id);
    select(
      shift && a >= 0
        ? rows.slice(Math.min(a, n), Math.max(a, n) + 1).map((t) => t.id)
        : ctrl
          ? sel.includes(id)
            ? sel.filter((i) => i !== id)
            : [...sel, id]
          : [id],
    );
  }
  useEffect(() => {
    if (!active || prefs || removal.length) return;
    function key(e: KeyboardEvent) {
      if (
        dialog !== undefined ||
        (e.target as Element).closest("input,textarea,select,dialog")
      )
        return;
      if (e.ctrlKey && e.key === "a") select(rows.map((t) => t.id));
      else if (e.ctrlKey && e.key === "n") open(null);
      else if (e.key === "Escape") {
        pop(undefined);
        select([]);
      } else if (e.key === "F5") void refresh();
      else if (e.key === "Delete" && r) void act("remove");
      else if (e.key === " " && r && !(e.target as Element).closest("button"))
        void act(r.live ? "pause" : "start");
      else if (["ArrowUp", "ArrowDown"].includes(e.key)) {
        const i = Math.max(0, rows.indexOf(r) + (e.key === "ArrowUp" ? -1 : 1));
        if (rows[i]) {
          pick(rows[i].id, false, e.shiftKey);
          document
            .getElementById("bt-" + rows[i].id)
            ?.scrollIntoView({ block: "nearest" });
        }
      } else return;
      e.preventDefault();
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  function actions(full = false) {
    return (
      <>
        {(
          [
            ["start", "Start", Play],
            ["pause", "Pause", Pause],
            ["retry", "Retry check (stays paused)", RotateCw],
            ["recheck", "Recheck while paused", ScanLine],
            ["reannounce", "Reannounce trackers", RotateCw],
            ["folder", "Open destination", FolderOpen],
            ["copy", "Copy hash magnet", Copy],
            ["remove", "Remove", ListMinus],
          ] as const
        ).map(([op, label, Icon]) => (
          <button
            key={op}
            title={label}
            disabled={
              !chosen.some((t) => eligible(op, t)) ||
              (["folder", "copy"].includes(op) && chosen.length !== 1)
            }
            onClick={() => act(op)}
          >
            <Icon />
            {(full || op === "start" || op === "pause") && label}
          </button>
        ))}
      </>
    );
  }
  return (
    <article hidden={!active} className="bt" onClick={() => pop(undefined)}>
      <header className="toolbar">
        <button className="add" onClick={() => open(null)}>
          <Plus />
          Add file
        </button>
        <button onClick={() => open("")}>
          <Magnet />
          Magnet
        </button>
        <em />
        {actions()}
        <button
          disabled={!view.rows.some((x) => x.live)}
          onClick={() => act("pause", view.rows)}
        >
          <PauseCircle />
          Pause all
        </button>
        <button title="Torrent preferences" onClick={() => settings(true)}>
          <Settings />
        </button>
        <input
          placeholder="Search torrents"
          value={query}
          onChange={(e) => {
            search(e.target.value);
            select([]);
          }}
        />
        <button
          title="Columns"
          onClick={(e) => {
            e.stopPropagation();
            pop({ x: innerWidth - 235, y: e.clientY, cols: true });
          }}
        >
          <Columns3 />
        </button>
        <button
          title="Inspector"
          aria-pressed={visible}
          onClick={() => toggle(!visible)}
        >
          <PanelBottom />
        </button>
      </header>
      {err && (
        <div role="alert" onClick={() => error("")}>
          {err} ×
        </div>
      )}
      <div className="grid" tabIndex={0}>
        <table style={{ width: cols.reduce((a, k) => a + size(k), 0) }}>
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
                  onClick={() => {
                    direction(sort === k ? !asc : true);
                    order(k);
                  }}
                >
                  {columns[k]}
                  {sort === k ? (asc ? " ▴" : " ▾") : ""}
                  <i
                    onClick={(e) => e.stopPropagation()}
                    onPointerDown={(e) =>
                      drag(e, (x) =>
                        width({ ...widths, [k]: Math.max(58, size(k) + x) }),
                      )
                    }
                  />
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((t) => (
              <tr
                key={t.hash}
                id={"bt-" + t.id}
                aria-selected={sel.includes(t.id)}
                className={t.state.toLowerCase()}
                onClick={(e) => pick(t.id, e.ctrlKey, e.shiftKey)}
                onDoubleClick={() => toggle(true)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  if (!sel.includes(t.id)) pick(t.id);
                  pop({
                    x: Math.min(e.clientX, innerWidth - 232),
                    y: Math.min(e.clientY, innerHeight - 200),
                    cols: false,
                  });
                }}
              >
                {cols.map((k) => (
                  <td key={k} title={display(t, k)}>
                    {k === "progress" ? (
                      <Meter pct={value(t, k) as number | null} />
                    ) : k === "name" ? (
                      <div className="cell">
                        <Network />
                        <span>{t.name || t.hash}</span>
                      </div>
                    ) : (
                      display(t, k)
                    )}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
        {!view.loaded && view.saved && (
          <button
            className="bt-load"
            onClick={() => call("restore").catch((e) => error(String(e)))}
          >
            {rows.length
              ? "Saved history (offline) · Load session paused"
              : "Load saved torrents paused"}
          </button>
        )}
        {!(!view.loaded && view.saved) && !rows.length && (
          <div className="empty">
            {query ? "No matching torrents" : "No torrents"}
          </div>
        )}
      </div>
      {visible && (
        <div className="inspector" style={{ height }}>
          <div
            className="grip"
            onPointerDown={(e) =>
              drag(e, (_, y) =>
                resize(Math.max(126, Math.min(innerHeight * 0.48, height - y))),
              )
            }
          />
          <aside>
            <nav>
              {[
                "General",
                "Files",
                "Peers",
                "Trackers",
                "Pieces",
                "Activity",
              ].map((k) => (
                <button
                  key={k}
                  aria-pressed={tab === k}
                  onClick={() => inspect(k)}
                >
                  {k}
                </button>
              ))}
            </nav>
            <section>
              {tab === "Activity" ? (
                log.map((l, i) => <div key={i}>{l}</div>)
              ) : !r ? (
                "Select a torrent to inspect it."
              ) : tab === "General" ? (
                <>
                  <div className="details">
                    {Object.entries({
                      Name: r.name,
                      Status: r.state,
                      Destination: r.folder,
                      Selected: bytes(r.size),
                      Downloaded: bytes(r.done),
                      "Uploaded this run": bytes(r.uploaded),
                      Seeding: r.seed
                        ? "Stop at " + r.seed / 100 + "×" + (r.seed_minutes ? ` or ${r.seed_minutes}m` : "")
                        : "Stop on completion",
                      Privacy: r.private ? "Private (DHT/PEX disabled)" : "Standard",
                      "Connected peers": r.peers ?? "—",
                      "Peers seen": r.known ?? "—",
                      "Connected seeds": r.seeds ?? "—",
                      Ratio: display(r, "ratio"),
                      ETA: r.eta || "—",
                      Total: bytes(r.total),
                      "Download/s": bytes(r.down),
                      "Upload/s": bytes(r.up),
                      ...(r.paused_reason ? { "Pause note": r.paused_reason } : {}),
                      ...(r.error ? { Error: r.error } : {}),
                    }).map(([k, v]) => (
                      <div title={String(v)} key={k}>
                        <small>{k}</small>
                        {v}
                      </div>
                    ))}
                  </div>
                  <small>Info hash · {r.hash}</small>
                  {r.state === "Error" && (
                    <p>
                      Check disk space, file identity and directory permissions.
                      Removed or replaced files cannot resume.
                    </p>
                  )}
                </>
              ) : !details ? (
                "Details unavailable"
              ) : tab === "Files" ? (
                <TreeView
                  files={details.files}
                  chosen={details.selected ?? details.files.map((f) => f.index)}
                  progress={details.progress}
                />
              ) : tab === "Peers" ? (
                <>
                  {details.peers.length
                    ? details.peers.map((p, i) => (
                        <div key={i}>
                          Peer {i + 1} · Received {bytes(p.down)} · Sent{" "}
                          {bytes(p.up)}
                        </div>
                      ))
                    : "No connected peers"}
                </>
              ) : tab === "Trackers" ? (
                <>
                  {r.private && (
                    <small>Private torrent: tracker edits are disabled and only the original tracker is used.</small>
                  )}
                  {!r.private && (
                    <div className="inline" style={{ marginBottom: 6 }}>
                      <input
                        placeholder="http://, https://, or udp:// tracker URL"
                        value={trackerUrl}
                        onChange={(e) => setTrackerUrl(e.target.value)}
                      />
                      <button
                        type="button"
                        disabled={!trackerUrl.trim()}
                        onClick={() => {
                          error("");
                          call<string[]>("tracker_add", { id: r.id, url: trackerUrl })
                            .then((trackers) => {
                              setTrackerUrl("");
                              detail({ ...details, trackers });
                            })
                            .catch((e) => error(String(e)));
                        }}
                      >
                        Add tracker
                      </button>
                    </div>
                  )}
                  {details.trackers.length
                    ? details.trackers.map((t, i) => (
                        <div className="inline" key={i}>
                          <span>{t}</span>
                          {!r.private && (
                            <button
                              type="button"
                              title="Remove all trackers on this host"
                              onClick={() => {
                                error("");
                                call<string[]>("tracker_remove", { id: r.id, host: t })
                                  .then((trackers) => detail({ ...details, trackers }))
                                  .catch((e) => error(String(e)));
                              }}
                            >
                              Remove
                            </button>
                          )}
                        </div>
                      ))
                    : "No trackers"}
                </>
              ) : details.pieces ? (
                <>
                  {details.pieces.count} pieces · completed fraction by range
                  <div className="bt-pieces">
                    {details.pieces.bins.map((v, i) => (
                      <i
                        key={i}
                        style={{ opacity: 0.12 + 0.88 * v }}
                        title={Math.round(v * 100) + "%"}
                      />
                    ))}
                  </div>
                </>
              ) : (
                "Piece map unavailable"
              )}
            </section>
          </aside>
        </div>
      )}
      {menu && (
        <nav
          className="menu"
          style={{ left: menu.x, top: menu.y }}
          onClick={(e) => e.stopPropagation()}
        >
          {menu.cols
            ? keys.map((k) => (
                <label key={k}>
                  <input
                    type="checkbox"
                    checked={cols.includes(k)}
                    disabled={k === "name"}
                    onChange={() =>
                      show(
                        keys.filter((x) =>
                          x === k ? !cols.includes(k) : cols.includes(x),
                        ),
                      )
                    }
                  />
                  {columns[k]}
                </label>
              ))
            : actions(true)}
        </nav>
      )}
      {prefs && (
        <TorrentPreferences
          row={chosen.length === 1 ? r : undefined}
          files={
            details?.files.filter(
              (f) => !details.selected || details.selected.includes(f.index),
            ) || []
          }
          close={() => settings(false)}
        />
      )}
      {!!removal.length && (
        <dialog
          ref={(d) => {
            if (d && !d.open) d.showModal();
          }}
          onCancel={() => remove([])}
        >
          <header>Remove {removal.length} torrent(s)?</header>
          <section>
            Downloaded files and partial data will be kept. Physical deletion is
            disabled because ownership of every path cannot be guaranteed.
          </section>
          <footer>
            <button onClick={() => remove([])}>Cancel</button>
            <button
              onClick={() => {
                void act("confirmed", removal);
                remove([]);
              }}
            >
              Remove from history
            </button>
          </footer>
        </dialog>
      )}
      {dialog !== undefined && (
        <TorrentDialog
          folder={folder}
          initial={dialog}
          close={() => open(undefined)}
          added={(id, failure) => {
            search("");
            select([id]);
            error(failure);
          }}
        />
      )}
    </article>
  );
}
