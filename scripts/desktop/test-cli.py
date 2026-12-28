#!/usr/bin/env python3
"""Exercise real processes and a disposable range server. No public downloads."""
import json
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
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
data = bytes(range(256)) * 40960
digest = hashlib.sha256(data).hexdigest()
requests = []
partial = threading.Event()
retry_ready = threading.Event()


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path.startswith("/retry") and not retry_ready.is_set():
            self.send_error(404)
            return
        request = self.headers.get("Range")
        ranged = request and not self.path.startswith(("/ignore", "/unknown"))
        a, b = 0, len(data)-1
        if ranged:
            left, right = request[6:].split("-")
            a, b = int(left), min(b, int(right or b))
        requests.append((self.path, a, b))
        self.send_response(206 if ranged else 200)
        if ranged:
            self.send_header("Content-Range", f"bytes {a}-{b}/{len(data)}")
        if not self.path.startswith("/unknown"):
            self.send_header("Content-Length", str(b-a+1))
        self.send_header("ETag", '"stable"')
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Type", "application/octet-stream")
        self.end_headers()
        try:
            for pos in range(a, b+1, 65536):
                self.wfile.write(data[pos:min(b+1, pos+65536)])
                if self.path.startswith(("/pause", "/crash")):
                    if pos >= 1048576:
                        partial.set()
                    time.sleep(.025)
                if self.path.startswith("/drop") and a == 0 and pos >= 1048576:
                    return
        except OSError:
            pass


def command(*args, code=0):
    r = sp.run([binary, *args], capture_output=True, text=True, timeout=90, stdin=sp.DEVNULL)
    assert r.returncode == code, (r.returncode, r.stdout, r.stderr[-1200:])
    return r.stdout + r.stderr


def exact(path):
    assert path.stat().st_size == len(data)
    assert hashlib.sha256(path.read_bytes()).hexdigest() == digest


with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    os.environ["MAGLEV_STATE_DIR"] = str(Path(tmp)/"state")
    out = Path(tmp)/"out with spaces"
    base = f"http://127.0.0.1:{server.server_port}/"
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
    command("download", base.replace("http://", "HTTP://") + "scheme.bin", "--output", out, "--sha256", digest)
    exact(out/"scheme.bin")
    print("syntax, URL validation, duplicate flags and uppercase scheme passed", flush=True)
    for name in ["direct", "split", "ignore", "unknown", "drop"]:
        url = base + name + ".bin"
        args = ["--connections", "4" if name == "split" else "1"]
        if name != "direct":
            args.extend(["--sha256", digest])
        result = command("download", url, "--output", out, *args)
        exact(out/(name+".bin"))
        starts = {a for path, a, b in requests if path.startswith("/"+name) and a > 0}
        if name == "split":
            assert len(starts) >= 3, requests
        if name == "drop":
            assert starts, requests
        print(name, "passed", flush=True)
    target = out/"collision.bin"
    target.write_bytes(b"keep")
    command("download", base+"collision.bin", "--output", out)
    assert target.read_bytes() == b"keep"
    exact(next(p for p in out.glob("collision*") if p != target))
    result = command("download", base+"bad.bin", "--output", out, "--sha256", "0"*64, code=1)
    assert "CHECKSUM" in result and not (out/"bad.bin").exists(), result
    exact(out/"bad.bin.part")
    print("collision and mismatch passed", flush=True)
    proc = sp.Popen([binary, "download", base+"pause.bin", "--output", out, "--connections", "1",
                     "--sha256", digest], stdin=sp.PIPE, stderr=sp.PIPE, text=True)
    try:
        assert partial.wait(15)
        assert "lock" in command("list", code=1)
        if os.name == "nt":
            proc.stdin.write("p\n")
            proc.stdin.flush()
        else:
            proc.send_signal(signal.SIGINT)
        _, log = proc.communicate(timeout=12)
        assert proc.returncode == 130, log
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
    row = next(line for line in command("list").splitlines() if "pause.bin" in line)
    job = row.split()[0]
    assert "paused" in command("info", job), row
    saved = int(re.search(r'"pause.bin" (\d+)', row)[1])
    assert 0 < saved < len(data), row
    requests.clear()
    command("resume", job)
    assert any(a == saved for _, a, b in requests), (saved, requests)
    assert not any(a == 0 and b == len(data)-1 for _, a, b in requests)
    exact(out/"pause.bin")
    assert "SHA-256 verified" in command("info", job)
    print("lock, pause, history, restart and verified reuse passed", saved)
    failure = command("download", base+"retry.bin", "--output", out, code=1)
    retry_id = re.search(r"dl_[a-f0-9]+", failure)[0]
    retry_ready.set()
    command("retry", retry_id)
    exact(out/"retry.bin")
    print("retry after failed probe passed", flush=True)

    # Hard termination can only promise reuse through the last committed sidecar.
    partial.clear()
    proc = sp.Popen([binary, "download", base+"crash.bin", "--output", out,
                     "--connections", "1", "--sha256", digest],
                    stdin=sp.DEVNULL, stderr=sp.PIPE)
    try:
        assert partial.wait(15)
        side = out/"crash.bin.maglev-dl.json"
        deadline = time.monotonic()+12
        while time.monotonic() < deadline:
            if side.exists() and json.loads(side.read_bytes())["segments"][0]["pos"] > 0:
                break
            time.sleep(.05)
        else:
            raise AssertionError("missing persisted progress")
    finally:
        if proc.poll() is None:
            proc.kill()
        proc.wait()
    row = next(line for line in command("list").splitlines() if "crash.bin" in line)
    requests.clear()
    command("resume", row.split()[0])
    assert any(a > 0 for _, a, b in requests), requests
    exact(out/"crash.bin")
    print("abrupt exit and sidecar recovery passed")
    server.shutdown()
