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
import {
  Job,
  Column,
  progress,
  duration,
  date,
  bytes,
  labels,
  availability,
  jobEquals,
} from "./model";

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
    stopmark,
    comment,
  }: {
    j: Job;
    cols: Column[];
    selected: boolean;
    nested: boolean;
    stopmark?: boolean;
    comment: string;
  }) {
    const ext = j.name.split(".").pop()?.toLowerCase();
    const Icon =
      (
        {
          zip: FileArchive,
          tgz: FileArchive,
          rar: FileArchive,
          "7z": FileArchive,
          gz: FileArchive,
          tar: FileArchive,
          xz: FileArchive,
          mp3: FileAudio,
          flac: FileAudio,
          ogg: FileAudio,
          mp4: FileVideo,
          mkv: FileVideo,
          webm: FileVideo,
          pdf: FileText,
          txt: FileText,
          md: FileText,
          iso: FileArchive,
          exe: FileCode,
          msi: FileCode,
          appimage: FileCode,
          png: Image,
          jpg: Image,
          jpeg: Image,
          webp: Image,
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
    const pct = progress(j);
    const values: Record<Column, string | number | null> = {
      name: j.name,
      members: "1",
      size: bytes(j.size),
      url_display: j.url_display || "—",
      segments_active:
        j.state === "downloading"
          ? `${j.segments_active}/${j.segments_requested}`
          : "0",
      state: j.paused_by === "disabled" ? "Disabled" :
        j.paused_by === "skipped" ? "Skipped" :
        j.paused_by === "stopped" ? "Stopped" :
        j.paused_by === "desktop_queue" ? "Queue held" : labels[j.state] || j.state,
      down_bps: j.state === "downloading" ? bytes(j.down_bps) + "/s" : "—",
      eta: duration(j.eta),
      downloaded: bytes(j.downloaded),
      progress: pct,
      availability: availability(j),
      folder: j.folder,
      priority: j.priority,
      comment: comment || "—",
      added_at: date(j.added_at),
    };
    return (
      <tr data-id={j.id} className={j.state} aria-selected={selected}>
        {cols.map((k) => (
          <td
            key={k}
            title={
              k === "state"
                ? j.error?.message || j.notice || String(values.state)
                : String(values[k] ?? "")
            }
            className={k}
          >
            {k === "progress" ? (
              <Meter pct={pct} />
            ) : (
              <div
                className="cell"
                style={{ paddingLeft: k === "name" && nested ? 20 : 0 }}
              >
                {k === "name" ? <Icon /> : k === "state" ? <State /> : null}
                <span>{values[k]}</span>
                {k === "name" && stopmark && (
                  <b className="stopmark-badge" title="Stop queue after this download finishes">■</b>
                )}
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
    a.stopmark === b.stopmark &&
    a.cols === b.cols &&
    a.comment === b.comment &&
    jobEquals(a.j, b.j),
);
