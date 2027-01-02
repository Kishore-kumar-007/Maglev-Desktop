import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { FolderOpen } from "lucide-react";
import {
  Bandwidth,
  Density,
  ExtractPolicy,
  Limits,
  Prefs,
  ScheduleAction,
  ScheduleRule,
  SchedulerConfig,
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

const emptySched: SchedulerConfig = {
  enabled: false,
  rules: [],
};

const dayLetters = [
  [1, "M"],
  [2, "T"],
  [3, "W"],
  [4, "T"],
  [5, "F"],
  [6, "S"],
  [7, "S"],
] as const;

const fmtMin = (m: number) =>
  `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;

const parseMin = (hhmm: string) => {
  const [h, m] = hhmm.split(":").map(Number);
  if (!Number.isFinite(h) || !Number.isFinite(m)) return 0;
  return Math.max(0, Math.min(23, h)) * 60 + Math.max(0, Math.min(59, m));
};

export function SettingsPane({
  prefs,
  nextSchedule,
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
  nextSchedule?: string | null;
  density: Density;
  setDensity: (d: Density) => void;
  visible: boolean[];
  toggle: (i: number) => void;
  overviewOpen: boolean;
  setOverviewOpen: (open: boolean) => void;
  preview: (t: string) => void;
  send: Send;
}) {
  const [bridge, setBridge] = useState("");
  const diagnose = () => invoke<string>("integration_status").then(setBridge).catch(() => setBridge("Unavailable"));
  useEffect(() => { void diagnose(); }, [prefs.integration]);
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
          {([
            ["enabled", "Enable system tray"],
            ["minimize", "Minimize to tray"],
            ["close", "Close to tray (use Quit to exit)"],
            ["start_hidden", "Start in tray when available"],
          ] as const).map(([key, label]) => (
            <label key={key}>
              {label}
              <input
                type="checkbox"
                disabled={key !== "enabled" && !p.tray.enabled}
                checked={p.tray[key]}
                onChange={() => setP({ ...p, tray: { ...p.tray, [key]: !p.tray[key] } })}
              />
            </label>
          ))}
          {(() => {
            const nt = p.notifications ?? {
              enabled: false,
              quiet: false,
              completed: true,
              failed: true,
              extraction: true,
              queue: false,
            };
            return (
              <>
                {([
                  ["enabled", "Enable desktop notifications (Linux)"],
                  ["quiet", "Quiet mode (suppress popups)"],
                  ["completed", "Notify when downloads finish"],
                  ["failed", "Notify when downloads fail"],
                  ["extraction", "Notify on extraction status"],
                  ["queue", "Notify on queue/schedule state"],
                ] as const).map(([key, label]) => (
                  <label key={`notify-${key}`}>
                    {label}
                    <input
                      type="checkbox"
                      disabled={key !== "enabled" && !nt.enabled}
                      checked={nt[key]}
                      onChange={() => setP({ ...p, notifications: { ...nt, [key]: !nt[key] } })}
                    />
                  </label>
                ))}
              </>
            );
          })()}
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
          <legend>Browser integration · v1</legend>
          <label>Allow external browser review
            <input type="checkbox" disabled={!bridge || bridge === "Unsupported platform"}
              checked={p.integration} onChange={() => setP({...p, integration: !p.integration})} />
          </label>
          <p>Linux and experimental Windows · Firefox and Chromium-family developer builds. Sent URLs, including queries, are saved in LinkGrabber. No cookies or automatic downloads.</p>
          <p>Save, register the native host for your browser and load the extension as described in docs/desktop/EXTENSION.md. If disconnected, check registration and restart the extension.</p>
          <button type="button" onClick={diagnose}>Check listener</button> <output>{bridge}</output>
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
          <legend>Extraction</legend>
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
                  Off by default. ZIP (Stored or Deflate), TAR, TAR.GZ and TGZ. One extraction at a time.
                  Originals are kept. Existing files are never overwritten. Encrypted and split archives, 7z, RAR and XZ require another tool.
                </small>
              </>
            );
          })()}
        </fieldset>

        <fieldset>
          <legend>Schedule</legend>
          {(() => {
            const sc = p.scheduler ?? emptySched;
            const updateRule = (idx: number, patch: Partial<ScheduleRule>) =>
              setP({
                ...p,
                scheduler: {
                  ...sc,
                  rules: sc.rules.map((r, i) => (i === idx ? { ...r, ...patch } : r)),
                },
              });
            return (
              <>
                <label>
                  Enable schedule
                  <input
                    type="checkbox"
                    checked={sc.enabled}
                    onChange={() =>
                      setP({ ...p, scheduler: { ...sc, enabled: !sc.enabled } })
                    }
                  />
                </label>
                <small>
                  Active only while Maglev Desktop is open. Manual pauses, disabled/skipped jobs, user Stop All, and stopmarks always take precedence.
                  {nextSchedule ? ` Next: ${nextSchedule}.` : " No upcoming transition."}
                </small>
                {sc.rules.map((r, idx) => (
                  <div key={r.id} className="sched-rule">
                    <div className="inline">
                      <input
                        type="checkbox"
                        aria-label={`Enable rule ${r.id}`}
                        checked={r.enabled}
                        onChange={() => updateRule(idx, { enabled: !r.enabled })}
                      />
                      <span className="sched-days">
                        {dayLetters.map(([d, ch]) => {
                          const on = r.days.includes(d);
                          return (
                            <button
                              key={d}
                              type="button"
                              aria-pressed={on}
                              title={`Day ${d}`}
                              onClick={() => {
                                const days = on
                                  ? r.days.filter((x) => x !== d)
                                  : [...r.days, d].sort((a, b) => a - b);
                                if (days.length) updateRule(idx, { days });
                              }}
                            >
                              {ch}
                            </button>
                          );
                        })}
                      </span>
                      <input
                        type="time"
                        aria-label="Start time"
                        value={fmtMin(r.start_minute)}
                        onChange={(e) =>
                          updateRule(idx, { start_minute: parseMin(e.target.value) })
                        }
                      />
                      <span>→</span>
                      <input
                        type="time"
                        aria-label="End time"
                        value={fmtMin(r.end_minute)}
                        onChange={(e) =>
                          updateRule(idx, { end_minute: parseMin(e.target.value) })
                        }
                      />
                      <select
                        aria-label="Schedule action"
                        value={r.action}
                        onChange={(e) =>
                          updateRule(idx, { action: e.target.value as ScheduleAction })
                        }
                      >
                        <option value="speed_cap">Speed cap</option>
                        <option value="pause_all">Pause HTTP</option>
                        <option value="resume_queued">Resume scheduled pause</option>
                      </select>
                      <button
                        type="button"
                        title="Remove rule"
                        onClick={() =>
                          setP({
                            ...p,
                            scheduler: {
                              ...sc,
                              rules: sc.rules.filter((_, i) => i !== idx),
                            },
                          })
                        }
                      >
                        ×
                      </button>
                    </div>
                    {r.action === "speed_cap" && (
                      <div className="inline sched-caps">
                        <small>HTTP kB/s</small>
                        <input
                          type="number"
                          min={0}
                          max={1000000}
                          value={Math.round(r.http_down_bps / 1000)}
                          onChange={(e) =>
                            updateRule(idx, {
                              http_down_bps:
                                Math.max(0, Math.round(Number(e.target.value) || 0)) * 1000,
                            })
                          }
                        />
                        <small>Torrent ↓ KiB/s</small>
                        <input
                          type="number"
                          min={0}
                          max={976562}
                          value={r.torrent_down_kib}
                          onChange={(e) =>
                            updateRule(idx, {
                              torrent_down_kib: Math.max(0, Math.round(Number(e.target.value) || 0)),
                            })
                          }
                        />
                        <small>↑</small>
                        <input
                          type="number"
                          min={0}
                          max={976562}
                          value={r.torrent_up_kib}
                          onChange={(e) =>
                            updateRule(idx, {
                              torrent_up_kib: Math.max(0, Math.round(Number(e.target.value) || 0)),
                            })
                          }
                        />
                      </div>
                    )}
                  </div>
                ))}
                <div>
                  <button
                    type="button"
                    disabled={sc.rules.length >= 32}
                    onClick={() =>
                      setP({
                        ...p,
                        scheduler: {
                          ...sc,
                          rules: [
                            ...sc.rules,
                            {
                              id: `rule-${Date.now().toString(36)}`,
                              enabled: true,
                              days: [1, 2, 3, 4, 5],
                              start_minute: 23 * 60,
                              end_minute: 7 * 60,
                              action: "speed_cap",
                              http_down_bps: 500_000,
                              torrent_down_kib: 0,
                              torrent_up_kib: 0,
                            },
                          ],
                        },
                      })
                    }
                  >
                    + Add rule
                  </button>
                </div>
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
          <legend>Keyboard shortcuts</legend>
          <div className="shortcuts-grid">
            <small><b>Ctrl+1 / 2 / 3 / 4</b> Downloads / LinkGrabber / Torrents / Settings</small>
            <small><b>Ctrl+N / Ctrl+L</b> Add links (or pick torrent in Torrents)</small>
            <small><b>Ctrl+F</b> Focus Downloads search</small>
            <small><b>Space</b> Pause or resume selected Downloads</small>
            <small><b>Shift+F10</b> Open context menu for selection</small>
            <small><b>Alt+Up / Down / Home / End</b> Reorder queue</small>
            <small><b>Delete</b> Remove completed from history (files kept)</small>
            <small><b>Ctrl+V</b> Paste into LinkGrabber when outside inputs</small>
            <small><b>F5</b> Refresh state · <b>Esc</b> Close menu or clear filter</small>
          </div>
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
