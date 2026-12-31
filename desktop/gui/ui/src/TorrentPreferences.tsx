import { useEffect, useRef, useState } from "react";
import { call } from "./TorrentDialog";
type Rate = { up: number; down: number };
type Rule = { rate: Rate; first: number | null; seed_percent: number; seed_minutes?: number };
type Policy = {
  offline: boolean;
  block_pex: boolean;
  dht?: boolean;
  listen?: boolean;
  listen_port?: number;
  global: Rate;
  jobs: Record<string, Rule>;
};
const fresh: Rule = { rate: { up: 0, down: 0 }, seed_percent: 0, seed_minutes: 0, first: null };

function Rates({ rate, update }: { rate: Rate; update: (r: Rate) => void }) {
  return (
    <>
      {(["down", "up"] as const).map((k) => (
        <label key={k}>
          {k === "down" ? "Download" : "Upload"} KiB/s
          <input
            type="number"
            min={0}
            max={976562}
            required
            value={rate[k]}
            onChange={(e) => {
              const n = Number(e.target.value);
              e.target.setCustomValidity(n > 0 && n < 16 ? "Minimum limit is 16 KiB/s" : "");
              update({ ...rate, [k]: n });
            }}
          />
        </label>
      ))}
    </>
  );
}
export function TorrentPreferences({
  row,
  files,
  close,
}: {
  row?: { hash: string; name: string };
  files: { index: number; path: string }[];
  close: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [policy, set] = useState<Policy>(),
    [error, warn] = useState(""),
    [busy, lock] = useState(false);
  useEffect(() => {
    ref.current?.showModal();
    call<Policy>("policy")
      .then(set)
      .catch((e) => warn(String(e)));
  }, []);
  const rule = (row && policy?.jobs[row.hash]) || fresh;
  function edit(changes: Partial<Rule>) {
    if (row && policy)
      set({
        ...policy,
        jobs: { ...policy.jobs, [row.hash]: { ...rule, ...changes } },
      });
  }
  return (
    <dialog ref={ref} onCancel={close}>
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          lock(true);
          try {
            await call("configure", { policy });
            close();
          } catch (e) {
            warn(String(e));
            lock(false);
          }
        }}
      >
        <header>
          <strong>Torrent preferences</strong>
        </header>
        <section>
          {policy && (
            <>
              <b>All torrents</b>
              <label>
                Offline mode
                <input
                  type="checkbox"
                  checked={policy.offline}
                  onChange={(e) =>
                    set({ ...policy, offline: e.target.checked })
                  }
                />
              </label>
              <small>
                Going offline pauses all torrents and cancels metadata requests.
                Resume manually. Active transfers may upload pieces to peers.
              </small>
              <label>
                Exchange peer addresses (PEX)
                <input type="checkbox" checked={!policy.block_pex}
                  onChange={(e) => set({ ...policy, block_pex: !e.target.checked })} />
              </label>
              <small>Private torrents never exchange peers. Disabling PEX keeps existing connections. Trackers remain enabled.</small>
              <label>
                DHT peer discovery (restart required)
                <input
                  type="checkbox"
                  checked={!!policy.dht}
                  onChange={(e) => set({ ...policy, dht: e.target.checked })}
                />
              </label>
              <label>
                Accept incoming TCP peers (restart required)
                <input
                  type="checkbox"
                  checked={!!policy.listen}
                  onChange={(e) => set({ ...policy, listen: e.target.checked })}
                />
              </label>
              <label>
                Incoming TCP port (0 = random, 1024–65535)
                <input
                  type="number"
                  min={0}
                  max={65535}
                  disabled={!policy.listen}
                  value={policy.listen_port ?? 0}
                  onChange={(e) => {
                    const port = Number(e.target.value);
                    e.target.setCustomValidity(port !== 0 && port < 1024 ? "Use 0 or 1024–65535" : "");
                    set({ ...policy, listen_port: port });
                  }}
                />
              </label>
              <small>
                Off by default. DHT and incoming ports expose your IP address to peers. Private torrents ignore DHT and PEX. No router port forwarding or firewall rules are modified. Takes effect on next torrent session start.
              </small>
              <Rates
                rate={policy.global}
                update={(global) => set({ ...policy, global })}
              />
              <small>
                0 means unlimited. Minimum 16 KiB/s. Both caps apply.
              </small>
              {row && (
                <>
                  <b>{row.name}</b>
                  <Rates rate={rule.rate} update={(rate) => edit({ rate })} />
                  <label>
                    Download first
                    <select
                      value={rule.first ?? -1}
                      onChange={(e) =>
                        edit({
                          first: +e.target.value < 0 ? null : +e.target.value,
                        })
                      }
                    >
                      <option value={-1}>Engine order</option>
                      {files.map((f) => (
                        <option value={f.index} key={f.index}>
                          {f.path}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Seed after finish
                    <select
                      value={rule.seed_percent}
                      onChange={(e) => edit({ seed_percent: +e.target.value })}
                    >
                      <option value={0}>Stop on completion</option>
                      {[50, 100, 150, 200].map((n) => (
                        <option key={n} value={n}>
                          Until ratio {(n / 100).toFixed(1)} this run
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Max seed time
                    <select
                      disabled={rule.seed_percent === 0}
                      value={rule.seed_minutes ?? 0}
                      onChange={(e) => edit({ seed_minutes: +e.target.value })}
                    >
                      <option value={0}>No time limit</option>
                      {[15, 30, 60, 180, 720, 1440].map((m) => (
                        <option key={m} value={m}>
                          {m >= 60 ? `${m / 60} h` : `${m} min`}
                        </option>
                      ))}
                    </select>
                  </label>
                  <small>
                    Ratio uses uploads since Start divided by selected bytes.
                    Pausing resets this counter. Seeding may continue until you
                    pause or close if no peer requests data.
                  </small>
                </>
              )}
            </>
          )}
          {error && <span role="alert">{error}</span>}
        </section>
        <footer>
          <button type="button" onClick={close}>
            Cancel
          </button>
          <button className="primary" disabled={busy || !policy}>
            Save
          </button>
        </footer>
      </form>
    </dialog>
  );
}
