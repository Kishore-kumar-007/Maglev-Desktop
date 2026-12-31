import { useEffect, useState } from "react";
import { FolderOpen } from "lucide-react";
import {
  Bandwidth,
  Density,
  ExtractPolicy,
  Limits,
  Prefs,
  Send,
  densities,
  formatRateBps,
  pick,
  themes,
} from "./model";

const emptyBw: Bandwidth = {
  http_down_bps: 0,
  alt_http_down_bps: 0,
  alt_enabled: false,
};

const emptyExtract: ExtractPolicy = {
  auto_extract: false,
  mode: "subfolder",
  custom_dir: null,
};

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
          <legend>Bandwidth (HTTP global · decimal SI)</legend>
          {(() => {
            const bw = p.bandwidth ?? emptyBw;
            const effective =
              bw.alt_enabled && bw.alt_http_down_bps > 0
                ? bw.alt_http_down_bps
                : bw.http_down_bps;
            return (
              <>
                <label>
                  Global HTTP download limit (kB/s)
                  <input
                    type="number"
                    min={0}
                    max={1000000}
                    value={Math.round(bw.http_down_bps / 1000)}
                    onChange={(e) => {
                      const k = Math.max(0, Math.round(Number(e.target.value) || 0));
                      e.target.setCustomValidity(
                        k > 0 && k < 16 ? "Minimum limit is 16 kB/s (0 = unlimited)" : "",
                      );
                      setP({ ...p, bandwidth: { ...bw, http_down_bps: k * 1000 } });
                    }}
                  />
                </label>
                <label>
                  Temporary speed limit (kB/s)
                  <input
                    type="number"
                    min={0}
                    max={1000000}
                    value={Math.round(bw.alt_http_down_bps / 1000)}
                    onChange={(e) => {
                      const k = Math.max(0, Math.round(Number(e.target.value) || 0));
                      e.target.setCustomValidity(
                        k > 0 && k < 16 ? "Minimum limit is 16 kB/s (0 = unlimited)" : "",
                      );
                      setP({ ...p, bandwidth: { ...bw, alt_http_down_bps: k * 1000 } });
                    }}
                  />
                </label>
                <label>
                  Use temporary speed limit
                  <input
                    type="checkbox"
                    checked={bw.alt_enabled}
                    onChange={() =>
                      setP({ ...p, bandwidth: { ...bw, alt_enabled: !bw.alt_enabled } })
                    }
                  />
                </label>
                <small>
                  Active HTTP cap: <b>{formatRateBps(effective)}</b> (aggregate across all HTTP jobs and segments; 1 MB/s = 1000 kB/s). Torrent download/upload caps are configured separately in Torrent preferences (not a combined HTTP+torrent cap).
                </small>
              </>
            );
          })()}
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
          <legend>Extraction (MD-032 · ZIP Slice 1)</legend>
          {(() => {
            const ex = p.extraction ?? emptyExtract;
            return (
              <>
                <label>
                  Automatically extract completed archives
                  <input
                    type="checkbox"
                    checked={ex.auto_extract}
                    onChange={() =>
                      setP({ ...p, extraction: { ...ex, auto_extract: !ex.auto_extract } })
                    }
                  />
                </label>
                <label>
                  Destination mode
                  <select
                    value={ex.mode}
                    onChange={(e) =>
                      setP({
                        ...p,
                        extraction: {
                          ...ex,
                          mode: e.target.value as ExtractPolicy["mode"],
                        },
                      })
                    }
                  >
                    <option value="subfolder">Subfolder named after archive</option>
                    <option value="beside">Beside archive</option>
                    <option value="custom">Custom folder</option>
                  </select>
                </label>
                {ex.mode === "custom" && (
                  <label>
                    Custom extraction folder
                    <span className="inline">
                      <input
                        required
                        value={ex.custom_dir ?? ""}
                        onChange={(e) =>
                          setP({
                            ...p,
                            extraction: { ...ex, custom_dir: e.target.value || null },
                          })
                        }
                      />
                      <button
                        type="button"
                        title="Browse folders"
                        onClick={() =>
                          pick()
                            .then(
                              (x) =>
                                x &&
                                setP((prev) => ({
                                  ...prev,
                                  extraction: { ...(prev.extraction ?? emptyExtract), custom_dir: x },
                                })),
                            )
                            .catch((e) => setErr(String(e)))
                        }
                      >
                        <FolderOpen />
                      </button>
                    </span>
                  </label>
                )}
                <small>
                  Off by default. Supports unencrypted ZIP (Stored/Deflate/Zip64, CRC-32 verified). Source archives are never deleted or executed. Existing files are never overwritten. Encrypted ZIP, multipart sets, 7z, and RAR report status honestly without corrupting downloads.
                </small>
              </>
            );
          })()}
        </fieldset>

        <fieldset>
          <legend>Torrents &amp; Browser</legend>
          <small>
            Torrent discovery (PEX, opt-in DHT/incoming port, rate limits, seeding ratio/duration) lives in <b>Torrents → Preferences</b> so networking stays lazy.
            <br />
            Isolated browser settings (search engine, bookmarks, content blocking, exceptions) live in <b>Browser → Sites (Ctrl+,)</b>.
          </small>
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
            Maglev Desktop 0.4.0-dev.1 · GPL-3.0
            <br />
            Unofficial desktop fork of Kaos599/Maglev. Native BitTorrent powered by librqbit.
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
