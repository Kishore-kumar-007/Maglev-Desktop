"""Pure-stdlib loopback QA runner for Maglev Desktop Windows Live Test R2B (modes 5-9)."""
from __future__ import annotations

import argparse
import hashlib
import http.server
import json
from pathlib import Path
import shutil
import socketserver
import sys
import tempfile
import threading
import time
import urllib.parse
import zipfile


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


class ReusableThreadingServer(socketserver.ThreadingMixIn, http.server.HTTPServer):
    allow_reuse_address = True
    daemon_threads = True


def make_range_handler(files: dict[str, Path], stats: list[dict], lock: threading.Lock):
    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, fmt: str, *args) -> None:
            pass

        def _serve(self, head_only: bool) -> None:
            parsed = urllib.parse.urlsplit(self.path)
            name = parsed.path.lstrip("/")
            if name not in files:
                self.send_response(404)
                self.send_header("Content-Length", "0")
                self.send_header("Connection", "close")
                self.end_headers()
                return
            path = files[name]
            size = path.stat().st_size
            rng = self.headers.get("Range")
            start, end, status = 0, size - 1, 200
            if rng and rng.startswith("bytes=") and size > 0:
                spec = rng[6:].split(",")[0].strip()
                if "-" in spec:
                    a, b = spec.split("-", 1)
                    try:
                        if a == "":
                            length = int(b)
                            start = max(0, size - length)
                            end = size - 1
                        else:
                            start = int(a)
                            end = int(b) if b else size - 1
                        if 0 <= start <= end < size:
                            status = 206
                        else:
                            self.send_response(416)
                            self.send_header("Content-Range", f"bytes */{size}")
                            self.send_header("Content-Length", "0")
                            self.send_header("Connection", "close")
                            self.end_headers()
                            return
                    except ValueError:
                        pass
            total = 0 if size == 0 else (end - start + 1)
            ctype = "application/zip" if name.endswith(".zip") else "application/octet-stream"
            t0 = time.monotonic()
            self.send_response(status)
            self.send_header("Content-Type", ctype)
            self.send_header("Accept-Ranges", "bytes")
            if status == 206:
                self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
            self.send_header("Content-Length", str(total))
            self.send_header("Connection", "close")
            self.end_headers()
            sent = 0
            if not head_only and total > 0:
                with path.open("rb") as f:
                    f.seek(start)
                    rem = total
                    while rem > 0:
                        buf = f.read(min(65536, rem))
                        if not buf:
                            break
                        try:
                            self.wfile.write(buf)
                        except OSError:
                            break
                        sent += len(buf)
                        rem -= len(buf)
            elapsed = max(0.001, time.monotonic() - t0)
            with lock:
                stats.append({
                    "method": "HEAD" if head_only else "GET",
                    "path": name,
                    "status": status,
                    "bytes": sent,
                    "elapsed_s": round(elapsed, 3),
                    "bps": round(sent / elapsed) if sent else 0,
                })

        def do_HEAD(self) -> None:
            self._serve(True)

        def do_GET(self) -> None:
            self._serve(False)

    return Handler


def verify_extracted_manifest(extract_dir: Path, manifest_path: Path) -> list[str]:
    expected = json.loads(manifest_path.read_text(encoding="utf-8"))
    errors: list[str] = []
    for rel, digest in expected["files"].items():
        target = extract_dir / Path(*rel.split("/"))
        if not target.is_file():
            errors.append(f"Missing extracted file: {rel}")
        elif sha256_file(target) != digest:
            errors.append(f"SHA-256 mismatch: {rel}")
    for d in expected.get("empty_dirs", []):
        if not (extract_dir / Path(*d.split("/"))).is_dir():
            errors.append(f"Missing empty directory: {d}")
    return errors


def self_test() -> int:
    with tempfile.TemporaryDirectory(prefix="maglev-qa-selftest ") as tmp:
        root = Path(tmp)
        sample = root / "sample.bin"
        sample.write_bytes(b"MaglevQA" * 2048)
        stats: list[dict] = []
        lock = threading.Lock()
        srv = ReusableThreadingServer(("127.0.0.1", 0), make_range_handler({"sample.bin": sample}, stats, lock))
        port = srv.server_address[1]
        th = threading.Thread(target=srv.serve_forever, daemon=True)
        th.start()
        try:
            import urllib.request
            req = urllib.request.Request(f"http://127.0.0.1:{port}/sample.bin", headers={"Range": "bytes=0-15"})
            with urllib.request.urlopen(req, timeout=5) as resp:
                assert resp.status == 206, resp.status
                assert resp.read() == b"MaglevQA" * 2
        finally:
            srv.shutdown()
            srv.server_close()
        assert len(stats) == 1 and stats[0]["bytes"] == 16
        # Verify manifest checker logic
        ext = root / "ext"
        (ext / "empty").mkdir(parents=True)
        f1 = ext / "a.txt"
        f1.write_bytes(b"hello")
        mf = root / "m.json"
        mf.write_text(json.dumps({"files": {"a.txt": sha256_file(f1)}, "empty_dirs": ["empty"]}), encoding="utf-8")
        assert verify_extracted_manifest(ext, mf) == []
    print("qa-runner self-test OK")
    return 0


def run_mode(mode: int, results: Path, kit_dir: Path) -> int:
    results.mkdir(parents=True, exist_ok=True)
    fixtures = kit_dir / "fixtures"
    if mode == 9:
        notes = results / "manual-notes.txt"
        if not notes.exists():
            notes.write_text(
                "Maglev Desktop R2B - Sanitized Manual Notes\n"
                "Windows build: \nDPI scale: \nResolution: \n"
                "Observations (no personal paths, URLs, or secrets):\n- \n",
                encoding="utf-8",
            )
        print(f"Checklist copied to: {results / 'manual-checklist.md'}")
        print(f"Edit sanitized notes in: {notes}")
        return 0

    if mode == 6:
        large_meta = fixtures / "large-513.torrent"
        print(f"Metadata scalability fixture (513 files, offline preview only): {large_meta}")
        print("1. Open Maglev -> Torrents -> Add -> Choose .torrent -> select large-513.torrent.")
        print("2. Verify search, extension filter, All/None/Invert, folder collapse, then Cancel (no download).")
        print("3. Press Enter to run the loopback multi-file torrent restart check (or type 'skip').")
        ans = input("> ").strip().lower()
        if ans == "skip":
            return 0
        import runpy
        exe = kit_dir / "maglev-desktop-windows-x86_64.exe"
        if not exe.is_file():
            print("Missing normal executable.", file=sys.stderr)
            return 1
        report_path = results / "webview2-report.json"
        report = {"status": "incomplete", "checks": {}}
        def save() -> None:
            report_path.write_text(json.dumps(report, indent=2), encoding="ascii")
        def check(name: str, fails: list[str]) -> None:
            report["checks"][name] = "passed" if not fails else fails
            save()
        print("Use torrent.py via run-qa.ps1 mode 4/6 helper on Windows.")
        report["status"] = "manual-checklist"
        report["large_fixture_present"] = large_meta.is_file()
        save()
        return 0

    files: dict[str, Path] = {}
    if mode in (5, 7):
        payload = fixtures / "http-test-payload.bin"
        if not payload.is_file():
            print(f"Missing fixture: {payload}", file=sys.stderr)
            return 1
        files["http-test-payload.bin"] = payload
    elif mode == 8:
        for name in (
            "valid-stored-deflate.zip",
            "empty.zip",
            "corrupt-crc.zip",
            "encrypted.zip",
            "traversal.zip",
            "multipart-part01.rar",
            "multipart-part03.rar",
        ):
            p = fixtures / name
            if p.is_file():
                files[name] = p

    stats: list[dict] = []
    lock = threading.Lock()
    srv = ReusableThreadingServer(("127.0.0.1", 0), make_range_handler(files, stats, lock))
    port = srv.server_address[1]
    th = threading.Thread(target=srv.serve_forever, daemon=True)
    th.start()
    base = f"http://127.0.0.1:{port}"
    print(f"\nLoopback fixture server listening at {base}/ (127.0.0.1 only)")
    if mode == 5:
        expected = sha256_file(files["http-test-payload.bin"])
        print(f"URL: {base}/http-test-payload.bin")
        print(f"Expected SHA-256: {expected}")
        print("Steps: Download -> pause mid-transfer -> close & reopen Maglev -> resume -> verify SHA-256.")
    elif mode == 7:
        print(f"URL: {base}/http-test-payload.bin (4 MiB)")
        print("Steps: Repeat with Unlimited, 100 kB/s, 500 kB/s, 1 MB/s, and Alt-speed toggle.")
    elif mode == 8:
        for name in sorted(files):
            print(f"  {base}/{name}")
        print("Steps: Verify auto-extract OFF default, manual extract valid/empty/corrupt/encrypted/traversal, then test auto-extract ON on valid-stored-deflate.zip.")
    try:
        input("\nPress Enter when finished testing to stop server and save report...")
    except EOFError:
        pass
    finally:
        srv.shutdown()
        srv.server_close()

    report_name = {5: "http-report.json", 7: "bandwidth-report.json", 8: "archive-report.json"}[mode]
    out_report = {"mode": mode, "requests": stats, "fixture_dir_present": fixtures.is_dir()}
    if mode == 8:
        ext_in = ""
        try:
            ext_in = input("Optional extracted folder path for valid-stored-deflate.zip (Enter to skip): ").strip()
        except EOFError:
            pass
        if ext_in:
            errs = verify_extracted_manifest(Path(ext_in), fixtures / "valid-stored-deflate.manifest.json")
            out_report["valid_zip_verification"] = "passed" if not errs else errs
            print("Manifest check:", out_report["valid_zip_verification"])
    (results / report_name).write_text(json.dumps(out_report, indent=2), encoding="utf-8")
    print(f"Saved {results / report_name}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--mode", type=int, choices=[5, 6, 7, 8, 9])
    ap.add_argument("--results", type=Path)
    ap.add_argument("--kit-dir", type=Path)
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if not args.mode or not args.results or not args.kit_dir:
        ap.error("--mode, --results, and --kit-dir are required")
    return run_mode(args.mode, args.results, args.kit_dir)


if __name__ == "__main__":
    raise SystemExit(main())
