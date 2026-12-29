import { memo } from "react";
import {
  File,
  FileArchive,
  FileAudio,
  FileVideo,
  FileText,
  Image,
  FileCode,
  Check,
  Pause,
  AlertCircle,
  ArrowDown,
  Clock,
  ShieldCheck,
} from "lucide-react";
import { Job, Column, progress, duration, date, bytes, labels } from "./model";
export function Meter({ pct }: { pct: number | null }) {
  return (
    <div className="meter">
      <i style={{ width: (pct || 0) + "%" }} />
      <span>{pct == null ? "Unknown" : pct.toFixed(1) + "%"}</span>
    </div>
  );
}
export const Row = memo(
  function Row({
    j,
    cols,
    selected,
    nested,
  }: {
    j: Job;
    cols: Column[];
    selected: boolean;
    nested: boolean;
  }) {
    const ext = j.name.split(".").pop()?.toLowerCase();
    const Icon =
      (
        {
          zip: FileArchive,
          rar: FileArchive,
          "7z": FileArchive,
          gz: FileArchive,
          mp3: FileAudio,
          flac: FileAudio,
          mp4: FileVideo,
          mkv: FileVideo,
          pdf: FileText,
          txt: FileText,
          exe: FileCode,
          png: Image,
          jpg: Image,
        } as Record<string, typeof File>
      )[ext || ""] || File;
    const State =
      (
        {
          finished: Check,
          paused: Pause,
          error: AlertCircle,
          downloading: ArrowDown,
          verifying: ShieldCheck,
        } as Record<string, typeof File>
      )[j.state] || Clock;
    const values = {
      name: j.name,
      state: labels[j.state] || j.state,
      progress: progress(j),
      size: bytes(j.size),
      downloaded: bytes(j.downloaded),
      down_bps: j.state === "downloading" ? bytes(j.down_bps) + "/s" : "—",
      eta: duration(j.eta),
      segments_active: j.segments_active,
      priority: j.priority,
      folder: j.folder,
      added_at: date(j.added_at),
      url_display: j.url_display,
    };
    return (
      <tr data-id={j.id} className={j.state} aria-selected={selected}>
        {cols.map((k) => (
          <td
            key={k}
            title={
              k === "state"
                ? j.error?.message || j.notice || values.state
                : String(values[k] ?? "")
            }
            className={k}
          >
            {k === "progress" ? (
              <Meter pct={values.progress} />
            ) : (
              <div
                className="cell"
                style={{ paddingLeft: k === "name" && nested ? 24 : 0 }}
              >
                {k === "name" ? <Icon /> : k === "state" ? <State /> : null}
                <span>{values[k]}</span>
              </div>
            )}
          </td>
        ))}
      </tr>
    );
  },
  (a, b) =>
    a.selected === b.selected &&
    a.nested === b.nested &&
    a.cols === b.cols &&
    JSON.stringify(a.j) === JSON.stringify(b.j),
);
