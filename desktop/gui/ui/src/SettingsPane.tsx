import { useEffect, useState } from "react";
import { FolderOpen } from "lucide-react";
import {
  Density,
  Limits,
  Prefs,
  Send,
  densities,
  pick,
  themes,
} from "./model";

export function SettingsPane({
  prefs,
  density,
  setDensity,
  visible,
  toggle,
  overviewOpen,
  setOverviewOpen,
  preview,
  send,
}: {
  prefs: Prefs;
  density: Density;
  setDensity: (d: Density) => void;
  visible: boolean[];
  toggle: (i: number) => void;
  overviewOpen: boolean;
  setOverviewOpen: (open: boolean) => void;
  preview: (t: string) => void;
  send: Send;
}) {
  const [p, setP] = useState<Prefs>(prefs);
  const [saving, setSaving] = useState(false);
  const [msg, setMsg] = useState("");
  const [err, setErr] = useState("");

  useEffect(() => {
    setP(prefs);
  }, [prefs]);

  async function save(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    setErr("");
    setMsg("");
    try {
      await send({ type: "preferences", prefs: p });
      preview("");
      setMsg("Settings saved.");
    } catch (error) {
      setErr(String(error));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="settings-pane">
      <form onSubmit={save} className="settings-form">
        <fieldset>
          <legend>General &amp; downloads</legend>
          <label>
            Default destination
            <span className="inline">
              <input
                required
                value={p.folder}
                onChange={(e) => setP({ ...p, folder: e.target.value })}
              />
              <button
                type="button"
                title="Browse folders"
                onClick={() =>
                  pick()
                    .then((x) => x && setP((prev) => ({ ...prev, folder: x })))
                    .catch((e) => setErr(String(e)))
                }
              >
                <FolderOpen />
              </button>
            </span>
          </label>
          <label>
            Start added links automatically
            <input
              type="checkbox"
              checked={p.automatic}
              onChange={() => setP({ ...p, automatic: !p.automatic })}
            />
          </label>
          <label>
            Confirm cancellation
            <input
              type="checkbox"
              checked={p.confirm}
              onChange={() => setP({ ...p, confirm: !p.confirm })}
            />
          </label>
        </fieldset>

        <fieldset>
          <legend>Concurrency &amp; connections</legend>
          {(Object.keys(p.limits) as (keyof Limits)[]).map((k) => (
            <label key={k}>
              {
                {
                  max_active: "Active downloads",
                  default_connections: "Connections per download",
                  max_global_connections: "Global connection budget",
                  max_per_host_connections: "Per-host connection limit",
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
                  setP({
                    ...p,
                    limits: { ...p.limits, [k]: +e.target.value },
                  })
                }
              />
            </label>
          ))}
          <small>Zero means unlimited for active downloads and budgets.</small>
        </fieldset>

        <fieldset>
          <legend>Appearance &amp; workspace</legend>
          <label>
            Theme
            <select
              value={p.theme}
              onChange={(e) => {
                preview(e.target.value);
                setP({ ...p, theme: e.target.value });
              }}
            >
              {themes.map((t) => (
                <option key={t}>{t}</option>
              ))}
            </select>
          </label>
          <label>
            Row density
            <select
              value={density}
              onChange={(e) => setDensity(e.target.value as Density)}
            >
              {densities.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.label} ({d.rowPx} px)
                </option>
              ))}
            </select>
          </label>
          <label>
            Show filter sidebar
            <input
              type="checkbox"
              checked={visible[0]}
              onChange={() => toggle(0)}
            />
          </label>
          <label>
            Show bottom inspector
            <input
              type="checkbox"
              checked={visible[1]}
              onChange={() => toggle(1)}
            />
          </label>
          <label>
            Show download overview
            <input
              type="checkbox"
              checked={overviewOpen}
              onChange={() => setOverviewOpen(!overviewOpen)}
            />
          </label>
        </fieldset>

        <fieldset>
          <legend>About</legend>
          <img src="/apex.svg" width="32" height="32" alt="" style={{ float: "left", marginRight: 10 }} />
          <small>
            Maglev Desktop 0.2.2-alpha · GPL-3.0
            <br />
            Direct HTTP/HTTPS downloads and LinkGrabber staging are active. Native torrent
            management (v0.3.0-alpha) and integrated browsing (v0.4.0-alpha) are planned next.
          </small>
        </fieldset>

        <div className="settings-actions">
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "Saving…" : "Save settings"}
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={() => {
              setP(prefs);
              preview("");
              setErr("");
              setMsg("");
            }}
          >
            Reset
          </button>
          {msg && <span className="settings-ok">{msg}</span>}
          {err && <span role="alert">{err}</span>}
        </div>
      </form>
    </div>
  );
}
