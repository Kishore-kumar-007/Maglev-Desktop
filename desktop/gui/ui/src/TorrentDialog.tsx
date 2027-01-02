import { useEffect, useMemo, useState, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, ChevronRight, FolderOpen, File, Folder, X } from "lucide-react";
import {
  bytes,
  filterTorrentFiles,
  invertTorrentSelection,
  pick,
  torrentExtensions,
  torrentSelection,
  torrentSpaceStatus,
} from "./model";

export const call = <T = void,>(type: string, args: object = {}) =>
  invoke<T>("torrent", { request: { type, ...args } });
type Entry = { index: number; path: string; length: number };
type Preview = {
  token: number;
  meta: {
    name: string;
    info_hash: string;
    total_bytes: number;
    files: Entry[];
  };
};
type Tree = { key: string; name: string; folders: Map<string, Tree>; files: Entry[]; ids: number[] };
const TREE_ROW_PX = 22;
const branch = (key: string, name: string): Tree => ({ key, name, folders: new Map(), files: [], ids: [] });
function buildTree(files: Entry[]) {
  const root = branch("", "");
  for (const f of files) {
    let node = root;
    node.ids.push(f.index);
    const parts = f.path.split(/[\\/]/);
    let prefix = "";
    for (const part of parts.slice(0, -1)) {
      prefix = prefix ? prefix + "/" + part : part;
      let next = node.folders.get(part);
      if (!next) {
        next = branch(prefix, part);
        node.folders.set(part, next);
      }
      node = next;
      node.ids.push(f.index);
    }
    node.files.push(f);
  }
  return root;
}
type FlatRow = {
  key: string;
  label: string;
  depth: number;
  ids: number[];
  file?: Entry;
  collapsed?: boolean;
};
function flattenTree(node: Tree, depth: number, collapsed: Set<string>, out: FlatRow[]) {
  for (const child of node.folders.values()) {
    const isClosed = collapsed.has(child.key);
    out.push({ key: "d:" + child.key, label: child.name, depth, ids: child.ids, collapsed: isClosed });
    if (!isClosed) flattenTree(child, depth + 1, collapsed, out);
  }
  for (const f of node.files) {
    out.push({
      key: "f:" + f.index,
      label: f.path.split(/[\\/]/).pop() ?? f.path,
      depth,
      ids: [f.index],
      file: f,
    });
  }
}
export function TreeView({
  files,
  chosen,
  update,
  progress,
}: {
  files: Entry[];
  chosen: number[];
  update?: (v: number[]) => void;
  progress?: number[];
}) {
  const [query, setQuery] = useState("");
  const [ext, setExt] = useState("");
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportH, setViewportH] = useState(240);
  const boxRef = useRef<HTMLDivElement>(null);

  const extensions = useMemo(() => torrentExtensions(files), [files]);
  const filtered = useMemo(() => filterTorrentFiles(files, query, ext), [files, query, ext]);
  const root = useMemo(() => buildTree(filtered), [filtered]);
  const flat = useMemo(() => {
    const out: FlatRow[] = [];
    flattenTree(root, 0, collapsed, out);
    return out;
  }, [root, collapsed]);
  const selected = useMemo(() => new Set(chosen), [chosen]);

  useEffect(() => {
    const el = boxRef.current;
    if (!el) return;
    setViewportH(el.clientHeight || 240);
    const obs = new ResizeObserver(() => setViewportH(el.clientHeight || 240));
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  const showControls = Boolean(update) || files.length > 20;
  const start = Math.max(0, Math.floor(scrollTop / TREE_ROW_PX) - 6);
  const end = Math.min(flat.length, start + Math.ceil(viewportH / TREE_ROW_PX) + 12);
  const slice = flat.slice(start, end);

  function toggleDir(dirKey: string) {
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(dirKey)) next.delete(dirKey);
      else next.add(dirKey);
      return next;
    });
  }

  return (
    <div className="bt-tree-wrap">
      {showControls && (
        <div className="bt-tree-tools">
          <input
            type="search"
            placeholder="Filter files…"
            aria-label="Filter torrent files"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setScrollTop(0);
              if (boxRef.current) boxRef.current.scrollTop = 0;
            }}
          />
          {extensions.length > 0 && (
            <select
              aria-label="Filter by extension"
              value={ext}
              onChange={(e) => {
                setExt(e.target.value);
                setScrollTop(0);
                if (boxRef.current) boxRef.current.scrollTop = 0;
              }}
            >
              <option value="">All types</option>
              {extensions.map((x) => (
                <option key={x} value={x}>
                  {x}
                </option>
              ))}
            </select>
          )}
          {update && (
            <>
              <button
                type="button"
                onClick={() => {
                  const next = new Set(chosen);
                  for (const f of filtered) next.add(f.index);
                  update([...next]);
                }}
              >
                All
              </button>
              <button
                type="button"
                onClick={() => {
                  const drop = new Set(filtered.map((f) => f.index));
                  update(chosen.filter((id) => !drop.has(id)));
                }}
              >
                None
              </button>
              <button
                type="button"
                onClick={() => update(invertTorrentSelection(chosen, filtered))}
              >
                Invert
              </button>
            </>
          )}
        </div>
      )}
      <div
        className="bt-tree"
        ref={boxRef}
        onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
      >
        <div style={{ height: start * TREE_ROW_PX }} />
        {slice.map((item) => {
          let count = 0;
          for (const id of item.ids) if (selected.has(id)) count++;
          const dirKey = item.file ? "" : item.key.slice(2);
          return (
            <label
              key={item.key}
              className="bt-file"
              style={{ paddingLeft: 5 + item.depth * 16 }}
            >
              {!item.file && (
                <button
                  type="button"
                  className="bt-fold"
                  aria-label={item.collapsed ? "Expand folder" : "Collapse folder"}
                  onClick={(e) => {
                    e.preventDefault();
                    toggleDir(dirKey);
                  }}
                >
                  {item.collapsed ? <ChevronRight /> : <ChevronDown />}
                </button>
              )}
              <input
                type="checkbox"
                disabled={!update}
                checked={item.ids.length > 0 && count === item.ids.length}
                aria-checked={
                  count > 0 && count < item.ids.length
                    ? "mixed"
                    : item.ids.length > 0 && count === item.ids.length
                }
                ref={(e) => {
                  if (e) e.indeterminate = count > 0 && count < item.ids.length;
                }}
                onChange={(e) => {
                  const next = new Set(chosen);
                  for (const id of item.ids) {
                    if (e.target.checked) next.add(id);
                    else next.delete(id);
                  }
                  update?.([...next]);
                }}
              />
              {item.file ? <File /> : <Folder />}
              <span title={item.file?.path ?? dirKey}>{item.label}</span>
              <small>
                {item.file
                  ? (progress ? bytes(progress[item.file.index] ?? 0) + " / " : "") +
                    bytes(item.file.length)
                  : count + " / " + item.ids.length}
              </small>
            </label>
          );
        })}
        <div style={{ height: Math.max(0, (flat.length - end) * TREE_ROW_PX) }} />
        {flat.length === 0 && (
          <div style={{ padding: "8px 6px", color: "var(--muted)" }}>
            No matching files.
          </div>
        )}
      </div>
    </div>
  );
}

export function TorrentDialog({
  folder,
  initial,
  close,
  added,
}: {
  folder: string;
  initial: string | null;
  close: () => void;
  added: (id: number, failure: string) => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [preview, set] = useState<Preview>(),
    [uri, link] = useState(initial || ""),
    [ids, select] = useState<number[]>([]),
    [parent, dir] = useState(folder),
    [name, rename] = useState(""),
    [start, auto] = useState(false),
    [busy, work] = useState(false),
    [hash, resolving] = useState(""),
    [msg, error] = useState(""),
    [available, space] = useState<number | null>(null);
  const files = preview?.meta.files || [];
  const selected = torrentSelection(files, ids);
  const mounted = useRef(false);
  useEffect(() => {
    ref.current?.showModal();
    if (initial === null) void inspect();
  }, []);
  useEffect(() => {
    if (!mounted.current) {
      mounted.current = true;
      return;
    }
    if (initial === null || busy) return;
    if (preview) void call("discard");
    link(initial);
    set(undefined);
    select([]);
    rename("");
    auto(false);
    error("");
  }, [initial]);
  useEffect(() => {
    let live = true;
    call<number | null>("free", { parent }).then((x) => {
      if (live) space(x);
    });
    return () => {
      live = false;
    };
  }, [parent]);
  function dismiss() {
    if (hash) {
      void call("cancel", { hash });
      return;
    }
    if (!busy) {
      void call("discard");
      close();
    }
  }
  async function inspect() {
    error("");
    work(true);
    try {
      if (initial !== null) resolving(await call<string>("magnet", { uri }));
      const p = await call<Preview | null>(
        initial === null ? "file" : "resolve",
        { uri },
      );
      if (!p) {
        close();
        return;
      }
      set(p);
      select(p.meta.files.map((f) => f.index));
      rename(p.meta.name);
    } catch (e) {
      error(String(e));
    } finally {
      work(false);
      resolving("");
    }
  }
  async function confirm() {
    work(true);
    error("");
    try {
      const id = await call<number>("stage", {
        token: preview!.token,
        parent,
        folder: name,
        indices: ids,
      });
      const failure = start
        ? await call("start", { id }).then(() => "", (e) => "Added paused. " + String(e))
        : "";
      added(id, failure);
      close();
    } catch (e) {
      error(String(e));
    } finally {
      work(false);
    }
  }
  return (
    <dialog
      className="bt-dialog"
      ref={ref}
      onCancel={(e) => {
        e.preventDefault();
        dismiss();
      }}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void (preview ? confirm() : inspect());
        }}
      >
        <header>
          <strong>
            {initial === null ? "Add torrent file" : "Add magnet link"}
          </strong>
          <button type="button" title="Close" onClick={dismiss}>
            <X />
          </button>
        </header>
        <section>
          {!preview ? (
            initial !== null ? (
              <>
                <label>
                  Magnet URI
                  <input
                    autoFocus
                    value={uri}
                    disabled={busy}
                    onChange={(e) => link(e.target.value)}
                  />
                </label>
                <small>
                  Resolving contacts trackers and peers and exposes your IP
                  address. No payload transfer until Start. Tracker required.
                </small>
                {hash && <strong>Resolving metadata… {hash}</strong>}
              </>
            ) : (
              <span>Choose a local .torrent file.</span>
            )
          ) : (
            <>
              <strong>{preview.meta.name}</strong>
              <small>Info hash · {preview.meta.info_hash}</small>
              <label>
                Destination
                <div className="inline">
                  <input
                    required
                    value={parent}
                    onChange={(e) => dir(e.target.value)}
                  />
                  <button
                    title="Choose folder"
                    type="button"
                    onClick={async () => dir((await pick()) || parent)}
                  >
                    <FolderOpen />
                  </button>
                </div>
              </label>
              <label>
                New subfolder
                <input
                  required
                  value={name}
                  onChange={(e) => rename(e.target.value)}
                />
              </label>
              <div className="inline">
                <span>
                  {files.length} files · {bytes(preview.meta.total_bytes)}
                </span>
                <span>{bytes(available)} available</span>
              </div>
              <TreeView files={files} chosen={ids} update={select} />
              {(() => {
                const sp = torrentSpaceStatus(selected, available);
                return (
                  <div className="inline">
                    <b>
                      {ids.length} selected · {bytes(selected)}
                    </b>
                    <small className={`bt-space-${sp.level}`}>{sp.text}</small>
                  </div>
                );
              })()}
              <small>
                Shared pieces may transfer additional bytes into .maglev-parts.
                Starting contacts trackers and peers and can upload pieces.
                Stops on completion by default.
              </small>
              <label>
                Start immediately
                <input
                  type="checkbox"
                  checked={start}
                  onChange={(e) => auto(e.target.checked)}
                />
              </label>
            </>
          )}
          {msg && <div role="alert">{msg}</div>}
        </section>
        <footer>
          <button type="button" onClick={dismiss}>
            {hash ? "Cancel resolution" : "Cancel"}
          </button>
          <button
            className="primary"
            disabled={busy || (!!preview && !ids.length)}
          >
            {preview
              ? start
                ? "Add and start"
                : "Add paused"
              : initial === null
                ? "Choose file"
                : "Resolve metadata"}
          </button>
        </footer>
      </form>
    </dialog>
  );
}
