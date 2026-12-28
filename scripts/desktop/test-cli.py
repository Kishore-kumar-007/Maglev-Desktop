#!/usr/bin/env python3
"""Exercise real CLI processes against a disposable loopback range server. No public downloads."""
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import signal
import subprocess as sp
import sys
import tempfile
import threading
import time

binary = Path(sys.argv[1]).resolve()
data = bytes(range(256)) * 40960  # 10 MiB (above 8 MiB split threshold)
digest = hashlib.sha256(data).hexdigest()
requests = []
req_lock = threading.Lock()
active_lock = threading.Lock()
active_transfers = 0
max_overlap = 0
partial = threading.Event()
retry_ready = threading.Event()


class FixtureServer(ThreadingHTTPServer):
    request_queue_size = 64


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        global active_transfers, max_overlap
        if self.path.startswith("/retry") and not retry_ready.is_set():
            self.send_error(404)
            return
        if self.path.startswith("/page"):
            body = b"<html><body>Video page</body></html>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path.startswith("/playlist.m3u8"):
            body = b"#EXTM3U\n#EXT-X-VERSION:3\n"
            self.send_response(200)
            self.send_header("Content-Type", "application/vnd.apple.mpegurl")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        request = self.headers.get("Range")
        ranged = request and not self.path.startswith(("/ignore", "/unknown"))
        a, b = 0, len(data) - 1
        if ranged:
            left, right = request[6:].split("-")
            a, b = int(left), min(b, int(right or b))
        with req_lock:
            requests.append((self.path, a, b))
        self.send_response(206 if ranged else 200)
        if ranged:
            self.send_header("Content-Range", f"bytes {a}-{b}/{len(data)}")
        if not self.path.startswith("/unknown"):
            self.send_header("Content-Length", str(b - a + 1))
        self.send_header("ETag", '"stable"')
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Type", "application/octet-stream")
        self.end_headers()
        track = (b - a + 1) > 1 and self.path.startswith("/batch")
        if track:
            with active_lock:
                active_transfers += 1
                max_overlap = max(max_overlap, active_transfers)
        try:
            for pos in range(a, b + 1, 65536):
                self.wfile.write(data[pos:min(b + 1, pos + 65536)])
                if self.path.startswith("/pause"):
                    if pos >= 1048576:
                        partial.set()
                    time.sleep(0.08)
                elif self.path.startswith("/crash"):
                    if pos >= 1048576:
                        partial.set()
                    time.sleep(0.03)
                elif self.path.startswith("/batch_k"):
                    time.sleep(0.03)
                elif self.path.startswith("/batch"):
                    time.sleep(0.015)
                elif self.path.startswith("/drop") and a == 0 and pos >= 1048576:
                    return
        except OSError:
            pass
        finally:
            if track:
                with active_lock:
                    active_transfers -= 1


def command(*args, code=0):
    r = sp.run([binary, *args], capture_output=True, text=True, timeout=120, stdin=sp.DEVNULL)
    assert r.returncode == code, (r.returncode, r.stdout, r.stderr[-1600:])
    return r.stdout, r.stderr


def command_json(*args, code=0):
    out, err = command(*args, code=code)
    return json.loads(out), err


def exact(path):
    assert path.stat().st_size == len(data), (path, path.stat().st_size, len(data))
    assert hashlib.sha256(path.read_bytes()).hexdigest() == digest, path


def check_tty_single_completion(url, out_dir):
    if os.name == "nt":
        return
    import pty
    import select
    master, slave = pty.openpty()
    proc = sp.Popen(
        [binary, "download", url, "--output", out_dir, "--connections", "1", "--sha256", digest],
        stdin=sp.DEVNULL, stdout=sp.PIPE, stderr=slave, close_fds=True,
    )
    os.close(slave)
    chunks = []
    try:
        while True:
            ready, _, _ = select.select([master], [], [], 0.2)
            if ready:
                try:
                    buf = os.read(master, 4096)
                except OSError:
                    break
                if not buf:
                    break
                chunks.append(buf)
            elif proc.poll() is not None:
                break
        stdout, _ = proc.communicate(timeout=30)
    finally:
        os.close(master)
    assert proc.returncode == 0, (proc.returncode, stdout)
    stderr_text = b"".join(chunks).decode("utf-8", errors="replace")
    stdout_text = stdout.decode("utf-8", errors="replace")
    assert stdout_text.count(" finished ") == 1, stdout_text
    assert " finished " not in stderr_text.split("\x1b[2K")[-1], stderr_text
    assert stdout_text.count("SHA-256 verified") == 1, stdout_text
    exact(out_dir / "tty.bin")


with tempfile.TemporaryDirectory() as tmp, FixtureServer(("127.0.0.1", 0), Fixture) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    os.environ["MAGLEV_STATE_DIR"] = str(Path(tmp) / "state")
    out = Path(tmp) / "out with spaces"
    base = f"http://127.0.0.1:{server.server_port}/"

    # Syntax, URL parsing, duplicate flags, uppercase scheme
    command("download", base, "--connections", "0", code=2)
    command("download", base, "--sha256", "bad", code=2)
    command("download", "ftp://example.invalid/file.bin", code=2)
    command("download", "file:///etc/passwd", code=2)
    command("download", "http://", code=2)
    command("download", "https:///", code=2)
    command("download", "https:///missing-host", code=2)
    command("download", "https:example.com/a", code=2)
    command("download", "http://user:pass@127.0.0.1:1/file.bin", code=2)
    command("download", base, "--output", out, "--output", out, code=2)
    command("download", base, "--connections", "2", "--connections", "4", code=2)
    command("download", base, "--sha256", digest, "--sha256", digest, code=2)
    command("download", base + "a", base + "b", "--sha256", digest, code=2)
    command("batch", base + "a", "--sha256", digest, code=2)
    out_s, err_s = command("download", base.replace("http://", "HTTP://") + "scheme.bin", "--output", out, "--sha256", digest)
    exact(out / "scheme.bin")
    assert out_s.count(" finished ") == 1 and "MB" in out_s and " finished " not in err_s, (out_s, err_s)
    check_tty_single_completion(base + "tty.bin", out)
    print("syntax, URL validation, duplicate flags, uppercase scheme and single completion passed", flush=True)

    # Unsupported media/webpage links and empty reason elimination
    out_p, err_p = command("download", base + "page", "--output", out, code=1)
    assert "NOT_A_FILE" in (out_p + err_p) and "reason -" not in (out_p + err_p), err_p
    assert "yt-dlp" in (out_p + err_p) or "direct HTTP(S)" in (out_p + err_p), err_p
    out_m, err_m = command("download", base + "playlist.m3u8", "--output", out, code=1)
    assert "NOT_A_FILE" in (out_m + err_m) and "reason -" not in (out_m + err_m), err_m
    assert "streaming playlist" in (out_m + err_m), err_m
    assert err_m.count("yt-dlp") == 1, err_m
    print("media-link errors and empty-reason fix passed", flush=True)

    # Core direct/split/ignore/unknown/drop
    for name in ["direct", "split", "ignore", "unknown", "drop"]:
        url = base + name + ".bin"
        args = ["--connections", "4" if name == "split" else "1"]
        if name != "direct":
            args.extend(["--sha256", digest])
        out_r, err_r = command("download", url, "--output", out, *args)
        assert out_r.count(" finished ") == 1 and " finished " not in err_r, (out_r, err_r)
        exact(out / (name + ".bin"))
        with req_lock:
            starts = {a for path, a, _ in requests if path.startswith("/" + name) and a > 0}
        if name == "split":
            assert len(starts) >= 3, requests
        if name == "drop":
            assert starts, requests
        print(name, "passed", flush=True)

    # Collision & checksum mismatch
    target = out / "collision.bin"
    target.write_bytes(b"keep")
    command("download", base + "collision.bin", "--output", out)
    assert target.read_bytes() == b"keep"
    exact(next(p for p in out.glob("collision*") if p != target))
    out_b, err_b = command("download", base + "bad.bin", "--output", out, "--sha256", "0" * 64, code=1)
    assert "CHECKSUM" in (out_b + err_b) and "reason -" not in (out_b + err_b) and not (out / "bad.bin").exists(), err_b
    exact(out / "bad.bin.part")
    bad_id = re.search(r"dl_[a-f0-9]+", out_b + err_b)[0]
    command("cancel", bad_id)
    exact(out / "bad.bin.part")
    print("collision, mismatch and cancel keeping partial passed", flush=True)

    # Lock, pause (split 4 conns!) exact saved byte consistency, restart & verified reuse
    partial.clear()
    proc = sp.Popen(
        [binary, "download", base + "pause.bin", "--output", out, "--connections", "4", "--sha256", digest, "--json"],
        stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE, text=True,
    )
    try:
        assert partial.wait(15)
        pause_side = out / "pause.bin.maglev-dl.json"
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                p_out, p_err = proc.communicate(timeout=5)
                raise AssertionError(f"pause.bin exited early ({proc.returncode}): {p_out} {p_err}")
            if pause_side.exists():
                try:
                    segs = json.loads(pause_side.read_bytes())["segments"]
                    if sum(max(0, s["pos"] - s["start"]) for s in segs) >= 524288:
                        break
                except (ValueError, KeyError, OSError):
                    pass
            time.sleep(0.03)
        else:
            raise AssertionError(
                f"pause.bin never committed split progress (sidecar_exists={pause_side.exists()}, rc={proc.poll()})"
            )
        _, lock_err = command("list", code=1)
        assert "lock" in lock_err.lower(), lock_err
        if os.name == "nt":
            proc.stdin.write("p\n")
            proc.stdin.flush()
        else:
            proc.send_signal(signal.SIGINT)
        p_out, p_err = proc.communicate(timeout=20)
        assert proc.returncode == 130, (proc.returncode, p_out, p_err)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
    paused_job = json.loads(p_out)
    job = paused_job["id"]
    saved = paused_job["downloaded"]
    assert paused_job["state"] == "paused" and 0 < saved < len(data), paused_job
    listed, _ = command_json("list", "--json")
    listed_job = next(j for j in listed["jobs"] if j["id"] == job)
    assert listed_job["downloaded"] == saved, (saved, listed_job["downloaded"])
    info_job, _ = command_json("info", job, "--json")
    assert info_job["state"] == "paused" and info_job["downloaded"] == saved, info_job
    with req_lock:
        requests.clear()
    command("resume", job)
    with req_lock:
        resumed_reqs = list(requests)
    assert any(a > 0 for _, a, _ in resumed_reqs), resumed_reqs
    assert not any(a == 0 and b == len(data) - 1 for _, a, b in resumed_reqs)
    exact(out / "pause.bin")
    info_done, _ = command_json("info", job, "--json")
    assert info_done["verified"] is True and info_done["verification_state"] == "verified", info_done
    print("lock, split pause exact byte consistency, history, restart and verified reuse passed", saved, flush=True)

    # Retry after failed probe
    out_rt, err_rt = command("download", base + "retry.bin", "--output", out, code=1)
    retry_id = re.search(r"dl_[a-f0-9]+", out_rt + err_rt)[0]
    retry_ready.set()
    command("retry", retry_id)
    exact(out / "retry.bin")
    print("retry after failed probe passed", flush=True)

    # Abrupt exit and sidecar recovery
    partial.clear()
    proc = sp.Popen(
        [binary, "download", base + "crash.bin", "--output", out, "--connections", "1", "--sha256", digest],
        stdin=sp.DEVNULL, stderr=sp.PIPE,
    )
    try:
        assert partial.wait(15)
        side = out / "crash.bin.maglev-dl.json"
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline:
            if side.exists():
                try:
                    if json.loads(side.read_bytes())["segments"][0]["pos"] > 0:
                        break
                except (ValueError, KeyError, IndexError, OSError):
                    pass
            time.sleep(0.05)
        else:
            raise AssertionError("missing persisted progress")
    finally:
        if proc.poll() is None:
            proc.kill()
        proc.wait()
    listed, _ = command_json("list", "--json")
    crash_id = next(j["id"] for j in listed["jobs"] if j["name"] == "crash.bin")
    with req_lock:
        requests.clear()
    command("resume", crash_id)
    with req_lock:
        assert any(a > 0 for _, a, _ in requests), requests
    exact(out / "crash.bin")
    print("abrupt exit and sidecar recovery passed", flush=True)

    # Concurrent batch (4 URLs, max-active 3) + manual pause isolation + remove history keeps file
    paused_add, _ = command_json("download", base + "manual_hold.bin", "--output", out, "--paused", "--json")
    hold_id = paused_add["id"]
    assert paused_add["state"] == "paused"
    max_overlap = 0
    batch_urls = [base + f"batch{i}.bin" for i in range(1, 5)]
    batch_out, _ = command("batch", *batch_urls, "--output", out, "--connections", "1", "--max-active", "3")
    assert batch_out.count(" finished ") == 4, batch_out
    assert max_overlap >= 3, f"expected >=3 concurrent batch transfers, got {max_overlap}"
    for i in range(1, 5):
        exact(out / f"batch{i}.bin")
    hold_after, _ = command_json("info", hold_id, "--json")
    assert hold_after["state"] == "paused", hold_after
    command("pause", hold_id, "--json")
    paused_all, _ = command_json("pause-all", "--json")
    assert paused_all["stats"]["active_jobs"] == 0, paused_all
    command("remove", info_done["id"])
    assert (out / "pause.bin").exists()
    command("cancel", hold_id, "--delete-files")

    # Abrupt termination during concurrent batch + queue recovery
    proc = sp.Popen(
        [
            binary,
            "batch",
            base + "batch_k1.bin",
            base + "batch_k2.bin",
            "--output",
            out,
            "--connections",
            "1",
            "--max-active",
            "2",
        ],
        stdin=sp.DEVNULL,
        stdout=sp.PIPE,
        stderr=sp.PIPE,
    )
    try:
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                raise AssertionError(f"batch_k exited early: {proc.returncode}")
            s1 = out / "batch_k1.bin.maglev-dl.json"
            s2 = out / "batch_k2.bin.maglev-dl.json"
            if s1.exists() and s2.exists():
                try:
                    p1 = json.loads(s1.read_bytes())["segments"][0]["pos"]
                    p2 = json.loads(s2.read_bytes())["segments"][0]["pos"]
                    if p1 > 0 and p2 > 0:
                        break
                except (ValueError, KeyError, IndexError, OSError):
                    pass
            time.sleep(0.05)
        else:
            raise AssertionError("concurrent batch_k never persisted progress on both jobs")
    finally:
        if proc.poll() is None:
            proc.kill()
        proc.wait()
    snap_after_kill, _ = command_json("list", "--json")
    killed = [
        j for j in snap_after_kill["jobs"] if j["name"] in ("batch_k1.bin", "batch_k2.bin")
    ]
    assert len(killed) == 2, snap_after_kill
    assert all(j["state"] == "queued" and j["downloaded"] > 0 for j in killed), killed
    command("queue", "--max-active", "2")
    for name in ("batch_k1.bin", "batch_k2.bin"):
        exact(out / name)
    command_json("download", base + "resumed_all.bin", "--output", out, "--paused", "--json")
    command("resume-all", "--max-active", "2")
    exact(out / "resumed_all.bin")
    print("concurrent batch, manual pause isolation, pause-all/resume-all, abrupt concurrent kill, remove and cancel passed", max_overlap, flush=True)

    server.shutdown()
