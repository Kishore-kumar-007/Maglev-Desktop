"""Exercise the production experimental GUI. Only the child PID may be closed."""
import ctypes
from ctypes import wintypes as w
import http.server
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time


def close(pid):
    api = ctypes.WinDLL("user32")
    api.GetWindowThreadProcessId.argtypes = [w.HWND, ctypes.POINTER(w.DWORD)]
    api.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]

    @ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def visit(hwnd, _):
        owner = w.DWORD()
        api.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and api.IsWindowVisible(w.HWND(hwnd)):
            api.PostMessageW(hwnd, 16, 0, 0)
        return True

    api.EnumWindows(visit, 0)


def run(out):
    out.mkdir(parents=True, exist_ok=True)
    report = {"status": "incomplete", "fixture": False, "stages": []}
    path = out / "webview2-report.json"

    def save():
        temp = path.with_suffix(".tmp")
        temp.write_text(json.dumps(report, indent=2), encoding="ascii")
        temp.replace(path)

    save()
    hit = threading.Event()

    class Probe(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            self.wfile.write(b"<title>Maglev local startup check</title>")
            if self.path == "/":
                hit.set()

    exe = Path(__file__).resolve().with_name("maglev-desktop-windows-x86_64-webview2-exp.exe")
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Probe) as server, \
            tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        root = Path(tmp)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        env = dict(os.environ, TEMP=tmp, TMP=tmp, MAGLEV_STATE_DIR=tmp,
                   MAGLEV_WV2_DIAGNOSTICS="1", MAGLEV_WV2_SELFTEST_PORT=str(server.server_port))
        proc = subprocess.Popen([str(exe)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        trace = root / f"wv2-{proc.pid}.jsonl"

        def collect():
            if trace.is_file():
                raw = trace.read_bytes()
                rows = [json.loads(line) for line in raw.splitlines(keepends=True) if line.endswith(b"\n")]
                (out / "startup.jsonl").write_bytes(raw)
                report["stages"] = [r["stage"] for r in rows]
            report["fixture"] = hit.is_set()
            save()

        try:
            until = time.monotonic() + 80
            while proc.poll() is None:
                collect()
                if "open_failed" in report["stages"] or (hit.is_set() and "navigation_ok" in report["stages"]):
                    break
                if time.monotonic() >= until:
                    report["timeout"] = (report["stages"] or ["before_dispatch"])[-1]
                    break
                time.sleep(.25)
        finally:
            if proc.poll() is None:
                close(proc.pid)
                try:
                    proc.wait(15)
                except subprocess.TimeoutExpired:
                    report["forced_exit"] = True
                    proc.kill()
                    proc.wait()
            server.shutdown()
            report["exit"] = proc.returncode
            collect()
            report["profile_remaining"] = any(root.glob(f"maglev-wv2-{proc.pid}-*"))
        required = {"environment_callback", "controller_callback", "handlers_ready",
                    "visible", "navigation_ok", "controller_closed", "browser_exited", "profile_removed"}
        ok = (not proc.returncode and report["fixture"] and not report["profile_remaining"]
              and not report.get("timeout") and required.issubset(report["stages"]))
        report["status"] = "passed" if ok else "failed"
        save()
        print(json.dumps(report))
        return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(run(Path(sys.argv[1])))
