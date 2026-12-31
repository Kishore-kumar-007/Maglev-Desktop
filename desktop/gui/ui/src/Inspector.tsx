import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ExtractRecord,
  Job,
  Send,
  availability,
  bytes,
  date,
  duration,
  extractLabels,
  labels,
} from "./model";

export function Inspector({
  j,
  total,
  log,
  comment,
  extraction,
  extractionError,
  send,
}: {
  j?: Job;
  total: number;
  log: string[];
  comment: string;
  extraction?: ExtractRecord;
  extractionError?: string | null;
  send: Send;
}) {
  const [tab, set] = useState("Details"),
    [expected, hash] = useState<string | null>(null),
    [points, record] = useState<number[]>([]),
    [draft, setDraft] = useState(comment),
    [saving, setSaving] = useState(false);
  const speed = j ? j.down_bps : total;
  useEffect(() => {
    setDraft(comment);
  }, [j?.id, comment]);
  useEffect(() => {
    hash(null);
    let live = true;
    if (j?.checked)
      invoke<string>("digest", { id: j.id }).then((x) => live && hash(x));
    return () => {
      live = false;
    };
  }, [j?.id]);
  const [latest] = useState(() => ({ speed }));
  latest.speed = speed;
  useEffect(() => {
    record([]);
    const t = setInterval(
      () => record((p) => [...p.slice(-59), latest.speed]),
      1000,
    );
    return () => clearInterval(t);
  }, [j?.id]);
  const max = Math.max(...points, 1);
  return (
    <aside>
      <nav>
        {["Details", "Speed", "Connections", "Integrity", "Extraction", "Activity"].map(
          (t) => (
            <button key={t} aria-pressed={tab === t} onClick={() => set(t)}>
              {t}
            </button>
          ),
        )}
      </nav>
      {tab === "Activity" ? (
        <section>
          {log.length ? log.map((x, i) => <div key={i}>{x}</div>) : "No recent state changes."}
        </section>
      ) : tab === "Speed" ? (
        <section>
          {j?.name || "All downloads"} · {bytes(speed)}/s · Last minute
          <svg
            width="100%"
            height="72"
            viewBox="0 0 600 80"
            preserveAspectRatio="none"
          >
            <polyline
              fill="none"
              stroke="var(--accent)"
              strokeWidth="2"
              points={points
                .map((v, i) => [i * 10, 79 - (77 * v) / max].join(","))
                .join(" ")}
            />
          </svg>
        </section>
      ) : !j ? (
        <section>Select a download to inspect it.</section>
      ) : tab === "Integrity" ? (
        <section>
          {j.checked
            ? "SHA-256 · " + j.verification_state
            : "No checksum requested"}
          <p>
            Expected &nbsp; <code>{expected || "—"}</code>
          </p>
          Actual &nbsp; <code>{j.verified ? expected : "Not recorded"}</code>{" "}
          {j.error?.message}
        </section>
      ) : tab === "Extraction" ? (
        <section>
          {extractionError && (
            <div className="note-line" role="alert">
              <b>History protected:</b> {extractionError}
            </div>
          )}
          {extraction ? (
            <>
              <div>
                <b>{extractLabels[extraction.state] || extraction.state}</b>
                {" · "}{extraction.archive_path.match(/\.(tar\.gz|tar|tgz|zip|rar|7z)$/i)?.[1].toUpperCase() ?? "Archive"}
                {extraction.files_total === 0 && extraction.state === "extracting" &&
                  ` · ${extraction.files_done} files · ${bytes(extraction.extracted_bytes)} · streaming`}
                {extraction.files_total > 0 &&
                  ` · ${extraction.files_done}/${extraction.files_total} files · ${bytes(extraction.extracted_bytes)} / ${bytes(extraction.total_bytes)}`}
              </div>
              {extraction.dest_dir && (
                <div>
                  <small>Destination </small>
                  {extraction.dest_dir}
                </div>
              )}
              {extraction.message && <div className="note-line">{extraction.message}</div>}
            </>
          ) : (
            <div>No extraction recorded for this download.</div>
          )}
          <div className="inline" style={{ marginTop: 6 }}>
            {extraction?.state === "extracting" || extraction?.state === "ready" ? (
              <button
                type="button"
                onClick={() => void send({ type: "job", id: j.id, op: "cancel_extract" })}
              >
                Cancel extraction
              </button>
            ) : (
              <button
                type="button"
                disabled={j.state !== "finished" || (j.checked && !j.verified)}
                onClick={() => void send({ type: "job", id: j.id, op: "extract" })}
              >
                {extraction ? "Retry extraction" : "Extract archive"}
              </button>
            )}
          </div>
          <small>
            Download completion stays independent from extraction status. Source archives are kept.
          </small>
        </section>
      ) : tab === "Connections" ? (
        <section>
          {j.url_display || "—"} · {j.segments_active} active /{" "}
          {j.segments_requested} requested · Queue position{" "}
          {j.queue_position ?? "—"}
        </section>
      ) : (
        <section>
          <div className="details">
            {Object.entries({
              File: j.name,
              State: labels[j.state] || j.state,
              Availability: availability(j),
              Source: j.url_display || "—",
              Destination: j.folder,
              Total: bytes(j.size),
              Downloaded: bytes(j.downloaded),
              Remaining: bytes(
                j.size == null ? null : Math.max(j.size - j.downloaded, 0),
              ),
              Speed: bytes(j.down_bps) + "/s",
              ETA: duration(j.eta),
              Priority: j.priority,
              Queue: j.queue_position ?? "—",
              Added: date(j.added_at),
              Completed: date(j.finished_at),
            }).map(([k, v]) => (
              <div key={k} title={String(v)}>
                <small>{k}</small>
                {v}
              </div>
            ))}
          </div>
          <form
            className="comment-row"
            onSubmit={(e) => {
              e.preventDefault();
              setSaving(true);
              send({ type: "comment", id: j.id, text: draft })
                .finally(() => setSaving(false));
            }}
          >
            <small>Comment</small>
            <input
              value={draft}
              maxLength={1024}
              placeholder="Optional note"
              onChange={(e) => setDraft(e.target.value)}
            />
            <button type="submit" disabled={saving || draft === comment}>
              {saving ? "Saving…" : "Save"}
            </button>
          </form>
          {(j.error?.message || j.notice || j.paused_by) && (
            <div className="note-line">
              {j.error?.message || j.notice || j.paused_by}
            </div>
          )}
        </section>
      )}
    </aside>
  );
}
