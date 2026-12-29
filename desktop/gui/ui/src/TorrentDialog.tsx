import { useEffect, useState, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FolderOpen, File, Folder, X } from "lucide-react";
import { bytes, pick } from "./model";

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
type Tree = { folders: Map<string, Tree>; files: Entry[]; ids: number[] };
const branch = (): Tree => ({ folders: new Map(), files: [], ids: [] });
function tree(files: Entry[]) {
  const root = branch();
  for (const f of files) {
    let node = root;
    node.ids.push(f.index);
    for (const part of f.path.split(/[\\/]/).slice(0, -1)) {
      if (!node.folders.has(part)) node.folders.set(part, branch());
      node = node.folders.get(part)!;
      node.ids.push(f.index);
    }
    node.files.push(f);
  }
  return root;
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
  const selected = new Set(chosen);
  function row(label: string, ids: number[], file?: Entry) {
    const count = ids.filter((i) => selected.has(i)).length;
    return (
      <label key={label} className="bt-file">
        <input
          type="checkbox"
          disabled={!update}
          checked={count === ids.length}
          ref={(e) => {
            if (e) e.indeterminate = count > 0 && count < ids.length;
          }}
          onChange={(e) => {
            for (const id of ids)
              e.target.checked ? selected.add(id) : selected.delete(id);
            update?.([...selected]);
          }}
        />
        {file ? <File /> : <Folder />}
        <span title={label}>{label}</span>
        <small>
          {file
            ? (progress ? bytes(progress[file.index] ?? 0) + " / " : "") +
              bytes(file.length)
            : count + " / " + ids.length}
        </small>
      </label>
    );
  }
  function render(node: Tree): React.ReactNode {
    return (
      <div>
        {[...node.folders].map(([k, n]) => (
          <div key={k}>
            {row(k, n.ids)}
            <div style={{ paddingLeft: 18 }}>{render(n)}</div>
          </div>
        ))}
        {node.files.map((f) => row(f.path.split(/[\\/]/).pop()!, [f.index], f))}
      </div>
    );
  }
  return <div className="bt-tree">{render(tree(files))}</div>;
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
  added: (id: number) => void;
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
  const selected = files
    .filter((f) => ids.includes(f.index))
    .reduce((a, f) => a + f.length, 0);
  useEffect(() => {
    ref.current?.showModal();
    if (initial === null) void inspect();
  }, []);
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
      added(id);
      close();
      if (start)
        await call("start", { id }).catch((e) =>
          window.alert("Added paused. " + String(e)),
        );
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
                <button
                  type="button"
                  onClick={() => select(files.map((f) => f.index))}
                >
                  All
                </button>
                <button type="button" onClick={() => select([])}>
                  None
                </button>
              </div>
              <TreeView files={files} chosen={ids} update={select} />
              <b>
                {ids.length} selected · {bytes(selected)}
              </b>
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
