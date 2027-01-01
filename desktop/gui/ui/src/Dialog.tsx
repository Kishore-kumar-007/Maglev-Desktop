import { useState, useRef, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ClipboardPaste, FolderOpen, X } from "lucide-react";
import { View, Send, themes, pick, Limits, PackageOptions } from "./model";

export type Box = {
  mode: "replacement" | "add" | "preferences" | "package" | "move" | "priority" | "confirm";
  id?: string;
  op?: string;
  ids?: string[];
};
export function Dialog({
  box,
  v,
  send,
  close,
  preview,
  visible,
  toggle,
}: {
  box: Box;
  v: View;
  send: Send;
  close: () => void;
  preview: (s: string) => void;
  visible: boolean[];
  toggle: (i: number) => void;
}) {
  const { mode, id, op, ids = [] } = box;
  const {
    prefs,
    packages: { groups },
  } = v.settings;
  const [policy, configure] = useState<PackageOptions>(groups[id || ""]?.options ?? {
    automatic: null, destination: "inherit", directory: "", wait_all: false, comment: "", priority: 0,
  });
  const [p, set] = useState(prefs),
    [folder, dir] = useState(mode === "replacement" ? "" : groups[id || ""]?.folder || prefs.folder),
    [name, rename] = useState(groups[id || ""]?.name || ""),
    [group, choose] = useState(id || ""),
    [urls, edit] = useState(""),
    [priority, rank] = useState(mode === "add" ? policy.priority : 0),
    [hash, check] = useState(""),
    [connections, count] = useState(prefs.limits.default_connections),
    [start, when] = useState(prefs.automatic ? "start" : "paused"),
    [err, error] = useState(""),
    [busy, lock] = useState(false),
    [skip, duplicates] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const primaryBtn = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
    if (mode === "confirm") {
      primaryBtn.current?.focus();
    } else {
      dialog.current
        ?.querySelector<HTMLElement>("textarea, input[type='url'], input:not([type='checkbox'])")
        ?.focus();
    }
  }, [mode]);
  const options = Object.entries(groups).map(([k, g]) => (
    <option key={k} value={k}>
      {g.name}
    </option>
  ));
  const lines = urls
    .split(/\r?\n/)
    .map((x) => x.trim())
    .filter(Boolean);
  const settings = mode === "preferences";
  async function submit() {
    lock(true);
    error("");
    try {
      if (mode === "replacement") {
        if (lines.length !== 1 || !/^https?:\/\//i.test(lines[0]))
          throw Error("Enter one HTTP or HTTPS link.");
        const u = new URL(lines[0]);
        if (u.username || u.password) throw Error("Remove embedded credentials.");
        await send({type:"restart_from_link", id, url:lines[0], folder});
      }
      if (settings)
        await send({ type: "preferences", prefs: { ...p, folder } });
      if (mode === "package") await send({ type: "package", id, name, folder, options: policy });
      if (mode === "move")
        await send({ type: "move", ids, package: group || null });
      if (mode === "priority" || mode === "confirm") {
        if (op === "remove") await send({type:"clean_history",ids});
        else if (op === "dissolve") await send({ type: "dissolve", id });
        else
          for (const id of ids)
            await send({
              type: "job",
              id,
              op: mode === "priority" ? { priority } : op,
            });
      }
      if (mode === "add") {
        if (
          !lines.length ||
          lines.some((x) => {
            try {
              const u = new URL(x);
              return !/^https?:\/\//i.test(x) || !!(u.username || u.password);
            } catch {
              return true;
            }
          })
        )
          throw Error(
            "Enter direct HTTP or HTTPS links without embedded credentials.",
          );
        if (lines.length !== new Set(lines).size && !skip) {
          duplicates(true);
          throw Error("Repeated URLs found. Submit again to add each once.");
        }
        if (hash && lines.length !== 1)
          throw Error("SHA-256 applies to one link only.");
        let pkg = group;
        if (name.trim() && !pkg) {
          pkg = (await send({ type: "package", name, folder })).created!;
          choose(pkg);
        }
        const pending = [...new Set(lines)];
        while (pending.length) {
          try {
            await send({
              type: "add",
              url: pending[0],
              folder,
              connections,
              priority: start === "queue" ? -100 : priority,
              paused: start === "paused",
              sha256: hash || null,
              package: pkg || null,
            });
          } catch (e) {
            if (!String(e).includes("Duplicate") || !skip) {
              if (String(e).includes("Duplicate")) {
                duplicates(true);
                throw Error(
                  "Already in history. Submit again to skip duplicates or edit the links.",
                );
              }
              throw e;
            }
          }
          pending.shift();
          edit(pending.join("\n"));
        }
      }
      close();
    } catch (e) {
      error(String(e));
    } finally {
      lock(false);
    }
  }
  const path = (
    <label>
      Destination
      <span className="inline">
        <input required value={folder} onChange={(e) => dir(e.target.value)} />
        <button
          type="button"
          title="Browse folders"
          onClick={() =>
            pick()
              .then((x) => x && dir(x))
              .catch((e) => error(String(e)))
          }
        >
          <FolderOpen />
        </button>
      </span>
    </label>
  );
  const title = {
    replacement: "Restart with new URL",
    add: "Add links",
    preferences: "Preferences",
    move: "Move to package",
    priority: "Set priority",
    package: id ? "Edit package" : "New package",
    confirm:
      op === "dissolve"
        ? "Dissolve package"
        : op === "remove"
          ? "Remove from history"
          : "Cancel downloads",
  }[mode];
  return (
    <dialog
      ref={dialog}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) close();
      }}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <header>
          <strong>{title}</strong>
          <button type="button" disabled={busy} onClick={close} title="Close">
            <X />
          </button>
        </header>
        <section>
          {mode === "replacement" && <>
            <small>Start a separate download from byte zero. The original record and partial files stay in place. Any expected SHA-256 still applies. Choose a different empty folder.</small>
            <label>New URL<input required autoFocus type="url" autoComplete="off" spellCheck={false} value={urls} onChange={e => edit(e.target.value)} /></label>
            {path}
          </>}
          {mode === "add" && (
            <>
              <div className="inline">
                <b>Direct links · one per line</b>
                <button
                  type="button"
                  onClick={() =>
                    invoke<string>("paste")
                      .then((x) => edit(urls ? urls + "\n" + x : x))
                      .catch((e) => error(String(e)))
                  }
                >
                  <ClipboardPaste />
                  Paste
                </button>
              </div>
              <textarea
                autoFocus
                required
                spellCheck={false}
                value={urls}
                onChange={(e) => {
                  edit(e.target.value);
                  duplicates(false);
                }}
                placeholder="https://…"
              />
              <small>
                HTTP and HTTPS files only. Webpages and video extraction are
                unsupported.
              </small>
            </>
          )}
          {(mode === "move" || mode === "add") && (
            <label>
              Package
              <select
                value={group}
                onChange={(e) => {
                  const k = e.target.value;
                  choose(k);
                  rank(groups[k]?.options?.priority ?? 0);
                  dir(groups[k]?.folder || prefs.folder);
                }}
              >
                <option value="">Standalone</option>
                {options}
              </select>
            </label>
          )}
          {(mode === "package" || (mode === "add" && !group)) && (
            <label>
              {mode === "add" ? "New package" : "Name"}
              <input
                required={mode === "package"}
                placeholder={mode === "add" ? "Optional" : ""}
                value={name}
                onChange={(e) => rename(e.target.value)}
              />
            </label>
          )}
          {(mode === "add" || mode === "package") && path}
          {mode === "package" && (
            <>
              <label>Comment
                <input maxLength={256} value={policy.comment}
                  onChange={(e) => configure({ ...policy, comment: e.target.value })} />
              </label>
              <label>Priority for new links
                <input type="number" required min={-100} max={100} value={policy.priority}
                  onChange={(e) => configure({ ...policy, priority: +e.target.value })} />
              </label>
              <label>Automatic extraction
                <select value={String(policy.automatic)} onChange={(e) => configure({
                  ...policy, automatic: e.target.value === "null" ? null : e.target.value === "true",
                })}>
                  <option value="null">Use global setting</option>
                  <option value="true">Always on</option>
                  <option value="false">Always off</option>
                </select>
              </label>
              <label>Extract to
                <select value={policy.destination} onChange={(e) => configure({
                  ...policy, destination: e.target.value as PackageOptions["destination"],
                })}>
                  <option value="inherit">Use global destination</option>
                  <option value="subfolder">Archive-named folder</option>
                  <option value="beside">Beside archive</option>
                  <option value="package">Package destination</option>
                  <option value="custom">Custom folder</option>
                </select>
              </label>
              {policy.destination === "custom" && (
                <label>Extraction folder
                  <span className="inline">
                    <input required value={policy.directory}
                      onChange={(e) => configure({ ...policy, directory: e.target.value })} />
                    <button type="button" title="Choose extraction folder"
                      onClick={() => pick().then((directory) => {
                        if (directory) configure({ ...policy, directory });
                      }).catch((e) => error(String(e)))}>
                      <FolderOpen />
                    </button>
                  </span>
                </label>
              )}
              <label>Wait for all package downloads
                <input type="checkbox" checked={policy.wait_all}
                  onChange={(e) => configure({ ...policy, wait_all: e.target.checked })} />
              </label>
              <small>Originals are kept. Conflicts stop extraction. Split archives require an external tool.</small>
            </>
          )}
          {(mode === "priority" || mode === "add") && (
            <label>
              Priority
              <input
                type="number"
                disabled={start === "queue"}
                min="-100"
                max="100"
                required
                value={start === "queue" ? -100 : priority}
                onChange={(e) => rank(+e.target.value)}
              />
            </label>
          )}
          {mode === "add" && (
            <>
              <label>
                Connections
                <input
                  type="number"
                  required
                  min="1"
                  max="32"
                  value={connections}
                  onChange={(e) => count(+e.target.value)}
                />
              </label>
              <label>
                SHA-256
                <input
                  placeholder="Optional · 64 hexadecimal digits"
                  pattern="[0-9a-fA-F]{64}"
                  value={hash}
                  onChange={(e) => check(e.target.value.trim())}
                />
              </label>
              <label>
                Start
                <select value={start} onChange={(e) => when(e.target.value)}>
                  <option value="start">Start when a slot is free</option>
                  <option value="paused">Add paused</option>
                  <option value="queue">Queue at lowest priority</option>
                </select>
              </label>
            </>
          )}
          {mode === "confirm" && (
            <p>
              {op === "dissolve"
                ? "Ungroup all members without moving files?"
                : title + " (" + ids.length + ")?"}{" "}
              Files on disk will be kept.
            </p>
          )}
          {mode === "move" && (
            <small>Changes grouping only. Existing files stay in place.</small>
          )}
          {settings && (
            <>
              <b>General & downloads</b>
              {path}
              <label>
                Start automatically
                <input
                  type="checkbox"
                  checked={p.automatic}
                  onChange={() => set({ ...p, automatic: !p.automatic })}
                />
              </label>
              <b>Connections</b>
              {(Object.keys(p.limits) as (keyof Limits)[]).map((k) => (
                <label key={k}>
                  {
                    {
                      max_active: "Active downloads",
                      default_connections: "Per download",
                      max_global_connections: "Global budget",
                      max_per_host_connections: "Per host",
                    }[k]
                  }
                  <input
                    required
                    type="number"
                    min={k === "default_connections" ? 1 : 0}
                    max={
                      k === "default_connections"
                        ? 32
                        : k === "max_global_connections"
                          ? 256
                          : 64
                    }
                    value={p.limits[k]}
                    onChange={(e) =>
                      set({
                        ...p,
                        limits: { ...p.limits, [k]: +e.target.value },
                      })
                    }
                  />
                </label>
              ))}
              <small>
                Zero means unlimited for active downloads and budgets.
              </small>
              <b>Appearance</b>
              <label>
                Theme
                <select
                  value={p.theme}
                  onChange={(e) => {
                    preview(e.target.value);
                    set({ ...p, theme: e.target.value });
                  }}
                >
                  {themes.map((t) => (
                    <option key={t}>{t}</option>
                  ))}
                </select>
              </label>
              {["Sidebar", "Inspector"].map((t, i) => (
                <label key={t}>
                  {t}
                  <input
                    type="checkbox"
                    checked={visible[i]}
                    onChange={() => toggle(i)}
                  />
                </label>
              ))}
              <b>Advanced</b>
              <label>
                Confirm cancellation
                <input
                  type="checkbox"
                  checked={p.confirm}
                  onChange={() => set({ ...p, confirm: !p.confirm })}
                />
              </label>
              <b>About</b>
              <small>
                Maglev Desktop 0.4.0-dev.1 · GPL-3.0
                <br />
                Unofficial desktop fork of Kaos599/Maglev on GitHub.
              </small>
            </>
          )}
          {err && <p role="alert">{err}</p>}
        </section>
        <footer>
          <button type="button" disabled={busy} onClick={close}>
            Back
          </button>
          <button ref={primaryBtn} disabled={busy} className="primary">
            {busy
              ? "Working…"
              : mode === "replacement" ? "Queue fresh download"
              : mode === "add"
                ? skip
                  ? "Skip duplicates and add"
                  : "Add links"
                : mode === "confirm"
                  ? title
                  : "Save"}
          </button>
        </footer>
      </form>
    </dialog>
  );
}
