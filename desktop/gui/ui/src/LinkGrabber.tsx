import React, { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  ClipboardPaste,
  FolderOpen,
  Search,
  RotateCw,
  XCircle,
  Trash2,
  Download,
  Pause,
  Plus,
  X,
  AlertTriangle,
  Link2,
} from "lucide-react";
import {
  GrabAddResult,
  GrabSnapshot,
  GrabStatus,
  Groups,
  Prefs,
  StagedLink,
  View,
  bytes,
  grabLabels,
  pick,
  torrentSource,
} from "./model";

export function LinkGrabber({
  candidate,
  onTorrent,
  prefs,
  groups,
  connections,
  onCount,
  onTransferred,
  onError,
}: {
  candidate?: {url:string};
  onTorrent: (uri: string | null) => void;
  prefs: Prefs;
  groups: Groups;
  connections: number;
  onCount: (n: number) => void;
  onTransferred: (v: View) => void;
  onError: (msg: string) => void;
}) {
  const [snap, setSnap] = useState<GrabSnapshot>({
    items: [],
    checking: 0,
    seq: 0,
  });
  const [text, setText] = useState("");
  const [pkg, setPkg] = useState("");
  const [folder, setFolder] = useState(prefs.folder);
  const [filter, setFilter] = useState<"all" | GrabStatus>("all");
  const [query, setQuery] = useState("");
  const [sel, setSel] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [menu, popup] = useState<{ x: number; y: number }>();
  useEffect(() => {
    if (!menu) return;
    const close = () => popup(undefined);
    const keys = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
      if (!["ArrowDown", "ArrowUp"].includes(e.key)) return;
      e.preventDefault();
      const entries = Array.from(document.querySelectorAll<HTMLButtonElement>(".grabber .menu button:enabled"));
      const i = entries.findIndex(x => document.activeElement === x);
      entries[(i + entries.length + (e.key === "ArrowDown" ? 1 : -1)) % entries.length]?.focus();
    };
    window.addEventListener("click", close);
    window.addEventListener("keydown", keys);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("keydown", keys);
    };
  }, [menu]);
  const [notice, setNotice] = useState("");
  const anchor = useRef("");

  useEffect(() => {
    setFolder((prev) => prev || prefs.folder);
  }, [prefs.folder]);

  useEffect(() => {
    if (candidate) {
      setText(prev => [prev, candidate.url].filter(Boolean).join("\n"));
      setNotice("Review this address before checking it. Browser cookies are not included.");
    }
  }, [candidate]);

  // Explicit Ctrl+V pastes into LinkGrabber when no editable control holds focus.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey && (e.key === "v" || e.key === "V"))) return;
      const root = document.querySelector(".grabber")?.parentElement;
      if (!root || root.hasAttribute("hidden")) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest("input,textarea,select,[contenteditable]")) return;
      e.preventDefault();
      invoke<string>("paste")
        .then((x) => {
          if (x?.trim()) {
            setText((prev) => (prev ? prev + "\n" + x : x));
            setNotice("Pasted clipboard text. Click Add & inspect to check links.");
          }
        })
        .catch((err) => onError(String(err)));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onError]);

  const applySnap = (next: GrabSnapshot) => {
    setSnap((prev) => (prev.seq > next.seq && next.seq !== 0 ? prev : next));
    onCount(next.items.length);
  };

  useEffect(() => {
    let off: (() => void) | undefined;
    invoke<GrabSnapshot>("grab_list")
      .then(applySnap)
      .catch((e) => onError(String(e)));
    listen<GrabSnapshot>("grab-update", (e) => applySnap(e.payload))
      .then((fn) => {
        off = fn;
      })
      .catch((e) => onError(String(e)));
    return () => {
      if (off) off();
    };
  }, []);

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    return snap.items.filter((it) => {
      if (filter !== "all" && it.status !== filter) return false;
      if (!q) return true;
      return [
        it.filename,
        it.host,
        it.url_display,
        it.folder,
        it.detail || "",
        it.package_id ? groups[it.package_id]?.name || "" : "",
      ]
        .join(" ")
        .toLowerCase()
        .includes(q);
    });
  }, [snap.items, filter, query, groups]);

  const chosen = useMemo(() => new Set(sel), [sel]);
  const selectedItems = useMemo(
    () => snap.items.filter((i) => chosen.has(i.id)),
    [snap.items, chosen],
  );

  const summary = useMemo(() => {
    let avail = 0;
    let known = 0;
    let unknown = 0;
    for (const it of snap.items) {
      if (it.status === "available") avail++;
      if (it.size == null) unknown++;
      else known += it.size;
    }
    return { avail, known, unknown };
  }, [snap.items]);

  async function addLinks(e?: React.FormEvent) {
    if (e) e.preventDefault();
    if (!text.trim()) return;
    const lines = text.split(/\r?\n/);
    const candidate = lines.findIndex((line) => {
      const kind = torrentSource(line);
      return kind === "magnet" || kind === "local";
    });
    if (candidate >= 0) {
      const [line] = lines.splice(candidate, 1);
      setText(lines.join("\n"));
      // A pasted path never grants access. Require the native picker.
      onTorrent(torrentSource(line) === "magnet" ? line.trim() : null);
      return;
    }
    const metadata = lines.some((line) => torrentSource(line) === "metadata-url");
    setBusy(true);
    setNotice("");
    try {
      const res = await invoke<{ result: GrabAddResult; snapshot: GrabSnapshot }>(
        "grab_add",
        {
          text,
          package: pkg || null,
          folder,
        },
      );
      applySnap(res.snapshot);
      const r = res.result;
      const parts = [`Added ${r.added_ids.length} link(s)`];
      if (r.duplicate_staging) parts.push(`${r.duplicate_staging} already staged`);
      if (r.duplicate_history) parts.push(`${r.duplicate_history} already in Downloads`);
      if (r.rejected.length) {
        parts.push(
          `${r.rejected.length} rejected (line ${r.rejected[0].line}: ${r.rejected[0].reason})`,
        );
      }
      if (metadata) parts.push("Save .torrent metadata over HTTP, then choose Torrents → Add file.");
      setNotice(parts.join(" · "));
      if (r.added_ids.length) setText("");
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function recheck(ids: string[]) {
    try {
      const res = await invoke<{ snapshot: GrabSnapshot }>("grab_recheck", { ids });
      applySnap(res.snapshot);
    } catch (err) {
      onError(String(err));
    }
  }

  async function cancelChecks(ids: string[]) {
    try {
      const res = await invoke<{ snapshot: GrabSnapshot }>("grab_cancel", { ids });
      applySnap(res.snapshot);
    } catch (err) {
      onError(String(err));
    }
  }

  async function remove(ids: string[]) {
    if (!ids.length) return;
    try {
      const res = await invoke<{ snapshot: GrabSnapshot }>("grab_remove", { ids });
      applySnap(res.snapshot);
      setSel((prev) => prev.filter((id) => !ids.includes(id)));
    } catch (err) {
      onError(String(err));
    }
  }

  async function updateTarget(ids: string[], nextPkg: string, nextFolder?: string) {
    if (!ids.length) return;
    try {
      const next = await invoke<GrabSnapshot>("grab_update", {
        ids,
        package: nextPkg,
        folder: nextFolder || null,
      });
      applySnap(next);
    } catch (err) {
      onError(String(err));
    }
  }

  async function transfer(ids: string[], startPaused: boolean) {
    if (!ids.length) return;
    setBusy(true);
    try {
      const res = await invoke<{
        result: {
          duplicates: number;
          review: number;
          transferred_ids: string[];
          download_ids: string[];
          errors: [string, string][];
        };
        snapshot: GrabSnapshot;
        view: View;
      }>("grab_transfer", {
        ids,
        startPaused,
        connections,
      });
      applySnap(res.snapshot);
      onTransferred(res.view);
      setSel((prev) => prev.filter((id) => !res.result.transferred_ids.includes(id)));
      const parts = [
        `Sent ${res.result.transferred_ids.length} link(s) to Downloads${startPaused ? " (paused)" : ""}`,
      ];
      if (res.result.duplicates) parts.push(res.result.duplicates + " duplicates");
      if (res.result.review) parts.push(res.result.review + " require review");
      if (res.result.errors.length) {
        parts.push(`${res.result.errors.length} failed (${res.result.errors[0][1]})`);
      }
      setNotice(parts.join(" · "));
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy(false);
    }
  }

  function pickRow(id: string, ctrl: boolean, shift: boolean) {
    const i = visible.findIndex((it) => it.id === anchor.current);
    const n = visible.findIndex((it) => it.id === id);
    if (shift && i >= 0 && n >= 0) {
      setSel(visible.slice(Math.min(i, n), Math.max(i, n) + 1).map((x) => x.id));
    } else {
      anchor.current = id;
      setSel(
        ctrl
          ? chosen.has(id)
            ? sel.filter((x) => x !== id)
            : [...sel, id]
          : [id],
      );
    }
  }

  const ids = selectedItems.map(x => x.id);
  const all = snap.items.map(x => x.id);
  const duplicates = snap.items.filter(x => x.duplicate_in_history).map(x => x.id);
  const unavailableIds = snap.items
    .filter((i) => i.status === "unavailable")
    .map((i) => i.id);

  return (
    <div className="grabber">
      <form className="grab-input" onSubmit={addLinks}>
        <textarea
          value={text}
          spellCheck={false}
          onChange={(e) => setText(e.target.value)}
          placeholder="Paste direct links, share links, magnets or local .torrent paths, one per line. Magnets require explicit resolution."
        />
        <div className="grab-controls">
          <div className="grab-row">
            <button
              type="button"
              title="Paste from clipboard (explicit action)"
              onClick={() =>
                invoke<string>("paste")
                  .then((x) => setText((prev) => (prev ? prev + "\n" + x : x)))
                  .catch((err) => onError(String(err)))
              }
            >
              <ClipboardPaste />
              <span>Paste</span>
            </button>
            <select
              aria-label="Target package"
              value={pkg}
              onChange={(e) => {
                const k = e.target.value;
                setPkg(k);
                if (k && groups[k]) setFolder(groups[k].folder);
              }}
            >
              <option value="">Standalone</option>
              {Object.entries(groups).map(([k, g]) => (
                <option key={k} value={k}>
                  {g.name}
                </option>
              ))}
            </select>
            <input
              aria-label="Destination folder"
              className="grab-folder"
              value={folder}
              onChange={(e) => setFolder(e.target.value)}
            />
            <button
              type="button"
              title="Browse destination folder"
              onClick={() =>
                pick()
                  .then((x) => {
                    if (x) setFolder(x);
                  })
                  .catch((err) => onError(String(err)))
              }
            >
              <FolderOpen />
            </button>
            <button type="submit" className="primary" disabled={busy || !text.trim()}>
              <Plus />
              <span>Add &amp; inspect</span>
            </button>
          </div>
          {notice && <div className="grab-notice">{notice}</div>}
        </div>
      </form>

      <div className="grab-bar">
        <button disabled={busy || !ids.length} onClick={() => void transfer(ids, false)}>
          <Download /> Start selected ({ids.length})
        </button>
        <button disabled={busy || !all.length} title="Send all available HTTP files, including filtered rows. Keep duplicates and review items here."
          onClick={() => void transfer(all, false)}>Start all</button>
        <button disabled={busy || !ids.length} onClick={() => void transfer(ids, true)}><Pause /> Add paused</button>
        <button disabled={busy || !all.length} onClick={() => void transfer(all, true)}>Add all paused</button>
        <em />
        <button
          disabled={!snap.items.length}
          title="Recheck selected links (or all when none selected)"
          onClick={() =>
            void recheck(selectedItems.length ? selectedItems.map((i) => i.id) : [])
          }
        >
          <RotateCw />
          <span>{selectedItems.length ? "Recheck" : "Recheck all"}</span>
        </button>
        <button
          disabled={snap.checking === 0}
          title="Cancel running link inspections"
          onClick={() =>
            void cancelChecks(selectedItems.length ? selectedItems.map((i) => i.id) : [])
          }
        >
          <XCircle />
          <span>Cancel checks</span>
        </button>
        <button
          disabled={!selectedItems.length}
          title="Assign selected staged links to target package"
          onClick={() => void updateTarget(selectedItems.map((i) => i.id), pkg, folder)}
        >
          <Link2 />
          <span>Apply target</span>
        </button>
        <button
          disabled={!selectedItems.length}
          title="Remove selected staged links"
          onClick={() => void remove(selectedItems.map((i) => i.id))}
        >
          <Trash2 />
          <span>Remove</span>
        </button>
        <button
          disabled={!unavailableIds.length}
          title="Remove unavailable staged links"
          onClick={() => { if (confirm("Remove " + unavailableIds.length + " unavailable staged links?")) void remove(unavailableIds); }}
        >
          <span>Clear unavailable ({unavailableIds.length})</span>
        </button>
        <select
          aria-label="Filter staged links by status"
          value={filter}
          onChange={(e) => setFilter(e.target.value as "all" | GrabStatus)}
        >
          <option value="all">All statuses</option>
          {(Object.keys(grabLabels) as GrabStatus[]).map((s) => (
            <option key={s} value={s}>
              {grabLabels[s]}
            </option>
          ))}
        </select>
        <div className="search compact-search">
          <Search />
          <input
            type="search"
            placeholder="Filter staged links"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {(query || filter !== "all") && (
            <button
              type="button"
              className="clear-btn"
              title="Clear staged filter"
              onClick={() => {
                setQuery("");
                setFilter("all");
              }}
            >
              <X />
            </button>
          )}
        </div>
      </div>

      {menu && <nav className="menu" aria-label="Staged link actions" style={{left:menu.x, top:menu.y}}>
        <button autoFocus disabled={busy} onClick={() => void transfer(ids,false)}>Start selection</button>
        <button disabled={busy} onClick={() => void transfer(all,false)}>Start all eligible links</button>
        <button disabled={busy} onClick={() => void transfer(ids,true)}>Add selection paused</button>
        <button onClick={() => void recheck(ids)}>Recheck selection</button>
        <button onClick={() => void recheck([])}>Recheck all</button>
        <button onClick={() => void updateTarget(ids,pkg,folder)}>Apply package and destination</button>
        <button onClick={() => void remove(ids)}>Remove selection from staging</button>
        <button disabled={!duplicates.length} onClick={() => {
          if (confirm("Remove " + duplicates.length + " staged links already in Downloads?")) void remove(duplicates);
        }}>Remove all history duplicates</button>
      </nav>}
      <div className="grid" tabIndex={0} aria-label="LinkGrabber staged links"
        onKeyDown={e => {
          if (e.shiftKey && e.key === "F10" && ids.length) {
            e.preventDefault();
            popup({x:innerWidth/2-126,y:90});
          }
          if (e.ctrlKey && e.key === "a") {
            e.preventDefault();
            setSel(visible.map(x => x.id));
          }
        }}>
        <table className="grab-table">
          <thead>
            <tr>
              <th style={{ width: 220 }}>Filename</th>
              <th style={{ width: 108 }}>Status</th>
              <th style={{ width: 88 }}>Size</th>
              <th style={{ width: 145 }}>Source host</th>
              <th style={{ width: 70 }}>Resume</th>
              <th style={{ width: 135 }}>Flags</th>
              <th style={{ width: 115 }}>Package</th>
              <th style={{ width: 160 }}>Destination</th>
              <th>Detail</th>
            </tr>
          </thead>
          <tbody
            onContextMenu={e => {
              const id = (e.target as HTMLElement).closest("tr")?.dataset.id;
              if (!id) return;
              e.preventDefault();
              if (!chosen.has(id)) pickRow(id,false,false);
              popup({x:Math.min(innerWidth-260,e.clientX),y:Math.min(innerHeight-410,e.clientY)});
            }}
            onClick={(e) => {
              const id = (e.target as HTMLElement).closest("tr")?.dataset.id;
              if (id) pickRow(id, e.ctrlKey, e.shiftKey);
            }}
          >
            {visible.map((it: StagedLink) => {
              const flags: string[] = [];
              if (it.is_share_link) flags.push("Share");
              if (it.expiring_hint) flags.push("May expire");
              if (it.duplicate_in_history) flags.push("In Downloads");
              return (
                <tr
                  key={it.id}
                  data-id={it.id}
                  className={`grab-${it.status}`}
                  aria-selected={chosen.has(it.id)}
                >
                  <td title={it.filename}>{it.filename}</td>
                  <td className="grab-status">{grabLabels[it.status]}</td>
                  <td className="num">{bytes(it.size)}</td>
                  <td title={it.url_display}>{it.host || "—"}</td>
                  <td>
                    {it.resumable === true
                      ? "Yes"
                      : it.resumable === false
                        ? "No"
                        : "—"}
                  </td>
                  <td title={flags.join(", ")}>
                    {flags.length ? (
                      <span className="flag-text">
                        {it.expiring_hint && <AlertTriangle />}
                        {flags.join(" · ")}
                      </span>
                    ) : (
                      "—"
                    )}
                  </td>
                  <td>{it.package_id ? groups[it.package_id]?.name || "—" : "Standalone"}</td>
                  <td title={it.folder}>{it.folder}</td>
                  <td title={it.detail || ""}>{it.detail || "—"}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {!visible.length && (
          <div className="empty">
            {snap.items.length
              ? "No matching staged links"
              : "LinkGrabber is empty. Paste links above to inspect availability before downloading."}
          </div>
        )}
      </div>

      <footer className="overview">
        <span>{snap.items.length} staged</span>
        <span>{summary.avail} available</span>
        <span>{snap.checking} checking</span>
        <span>
          Known total: {snap.items.length && summary.unknown === snap.items.length ? "—" : bytes(summary.known)}
          {summary.unknown > 0 ? ` (+${summary.unknown} unknown)` : ""}
        </span>
      </footer>
    </div>
  );
}
