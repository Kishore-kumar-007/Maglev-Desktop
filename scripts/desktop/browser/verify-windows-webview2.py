#!/usr/bin/env python3
"""MD-047 Windows WebView2 runtime isolation verifier (loopback only).

Two-phase deterministic verification with structured JSON report output:
  Phase A: content blocking ON (custom rule /blocked-ad.js) + isolation/tab/handoff checks.
  Phase B: content blocking ON with 127.0.0.1 exception (confirms /blocked-ad.js loads).

Never enables Windows browsing or claims a pass without captured loopback requests.
"""
import argparse
import json
import os
import subprocess
import sys
import threading
from pathlib import Path

FIXTURE = Path(__file__).resolve().parent / "fixture.py"


class FixtureSession:
    def __init__(self) -> None:
        self.lines: list[str] = []
        self.proc = subprocess.Popen(
            [sys.executable, str(FIXTURE)],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        self.port = self.proc.stdout.readline().strip()
        self.thread = threading.Thread(target=self._drain, daemon=True)
        self.thread.start()

    def _drain(self) -> None:
        assert self.proc.stderr is not None
        for line in self.proc.stderr:
            self.lines.append(line.rstrip())

    def stop(self) -> str:
        self.proc.terminate()
        try:
            self.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.proc.kill()
        self.thread.join(timeout=2)
        return "\n".join(self.lines)


def write_sites(config_root: Path, exceptions: list[str]) -> None:
    target_dir = config_root / "org.maglev.desktop"
    target_dir.mkdir(parents=True, exist_ok=True)
    (target_dir / "sites.json").write_text(
        json.dumps(
            {
                "bookmarks": [],
                "remember": False,
                "recent": [],
                "block_enabled": True,
                "block_exceptions": exceptions,
                "custom_rules": ["/blocked-ad.js"],
            }
        )
    )


def check_phase_a(reqs: str, dl: Path, check_blocking: bool) -> list[str]:
    fails: list[str] = []

    def req(pat: str, msg: str):
        if pat not in reqs:
            fails.append(msg)

    def forbid(pat: str, msg: str):
        if pat in reqs:
            fails.append(msg)

    req("GET /probe/absent ", "Missing GET /probe/absent (WebView2 bridge isolation check)")
    forbid("GET /probe/present ", "SECURITY FAIL: privileged bridge or window.chrome.webview exposed")
    forbid("GET /unexpected-popup", "SECURITY FAIL: popup escaped")
    req("GET /probe/permission-denied ", "Missing GET /probe/permission-denied")
    req("POST /post ", "Missing POST /post refusal test")
    req("GET /sample ", "Missing GET /sample attachment review test")
    if reqs.count("GET /next ") < 2:
        fails.append("Expected at least 2 GET /next requests (tab open + reopen via Ctrl+Shift+T)")
    if check_blocking:
        req("GET /probe/content-page ", "Missing /content-test visit (Phase A)")
        req("GET /probe/allowed-ran ", "Expected /allowed.js to execute (Phase A)")
        forbid("GET /blocked-ad.js ", "Content blocker failed to block /blocked-ad.js (Phase A)")
        forbid("GET /probe/blocked-ran ", "Content blocker failed to stop /blocked-ad.js execution (Phase A)")
    leftovers = list(dl.iterdir())
    if leftovers:
        fails.append(f"Unexpected file(s) written before confirmation: {leftovers}")
    return fails


def check_phase_b(reqs: str) -> list[str]:
    fails: list[str] = []
    for pat, msg in [
        ("GET /probe/content-page ", "Missing /content-test visit (Phase B)"),
        ("GET /probe/allowed-ran ", "Expected /allowed.js to execute (Phase B)"),
        ("GET /blocked-ad.js ", "Expected /blocked-ad.js to load when 127.0.0.1 excepted (Phase B)"),
        ("GET /probe/blocked-ran ", "Expected /probe/blocked-ran when 127.0.0.1 excepted (Phase B)"),
    ]:
        if pat not in reqs:
            fails.append(msg)
    return fails


def check_temp_udf_cleanup() -> list[str]:
    temp = Path(os.environ.get("TEMP", os.environ.get("TMPDIR", "/tmp")))
    leftovers = [p.name for p in temp.glob("maglev-wv2-*")]
    return [f"Leftover temporary browser UDF directory: {n}" for n in leftovers]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--downloads", required=True, help="Disposable empty downloads folder")
    ap.add_argument("--config-dir", help="Disposable AppData/config root for seeding sites.json")
    ap.add_argument("--expect-blocking", action="store_true", help="Run Phase A + Phase B blocking checks")
    ap.add_argument("--check-udf-cleanup", action="store_true", help="Assert zero leftover maglev-wv2-* temp dirs")
    ap.add_argument("--report", default="webview2-report.json", help="Output JSON report path")
    ap.add_argument("--self-test", action="store_true", help="Validate fixture check logic without user interaction")
    args = ap.parse_args()

    if args.self_test:
        import tempfile
        with tempfile.TemporaryDirectory() as td:
            dl = Path(td)
            ok_a = (
                "GET /probe/absent \nGET /probe/permission-denied \nPOST /post \nGET /sample \n"
                "GET /next \nGET /next \nGET /probe/content-page \nGET /probe/allowed-ran \n"
            )
            assert check_phase_a(ok_a, dl, True) == [], "expected ok_a pass"
            assert check_phase_a(ok_a + "GET /probe/present \n", dl, True), "expected bridge fail"
            assert check_phase_a(ok_a + "GET /blocked-ad.js \n", dl, True), "expected blocker fail"
            ok_b = "GET /probe/content-page \nGET /probe/allowed-ran \nGET /blocked-ad.js \nGET /probe/blocked-ran \n"
            assert check_phase_b(ok_b) == [], "expected ok_b pass"
            assert check_phase_b("GET /probe/content-page \n"), "expected ok_b fail"
        print("SELF_TEST_OK")
        return 0

    dl = Path(args.downloads)
    if not dl.is_dir() or any(dl.iterdir()):
        print(f"ERROR: --downloads must be an existing empty directory: {dl}", file=sys.stderr)
        return 2

    cfg = Path(args.config_dir) if args.config_dir else None
    if cfg and args.expect_blocking:
        write_sites(cfg, [])

    sess_a = FixtureSession()
    try:
        base = f"http://127.0.0.1:{sess_a.port}"
        print(f"\n=== PHASE A: Loopback fixture at {base}/ ===")
        print("Perform these steps in the experimental Windows WebView2 browser (disposable state, unelevated):")
        print(f"  1. Open {base}/ -> confirm page prints 'Native bridge: absent'.")
        print("  2. Try '/etc/passwd' and 'file:///etc/hosts' in address bar -> must refuse (no request).")
        print("  3. Click 'Test permission' -> must deny notifications.")
        print("  4. Click 'POST attachment' -> must refuse transfer (no file saved).")
        print("  5. Click 'Sample download' -> click 'Review in Maglev' (Browser stays open, no file saved).")
        print(f"  6. Open second tab (Ctrl+T) to {base}/next, close (Ctrl+W), reopen (Ctrl+Shift+T).")
        if args.expect_blocking:
            print(f"  7. Open {base}/content-test -> confirm /blocked-ad.js stays blocked.")
        print("  8. Switch focus to Maglev Desktop & back, close Browser, reopen (confirm blank state), then close app.")
        input("Press Enter when Phase A steps are complete... ")
    finally:
        reqs_a = sess_a.stop()

    fails_a = check_phase_a(reqs_a, dl, args.expect_blocking)
    fails_b: list[str] = []
    reqs_b = ""

    if args.expect_blocking and cfg:
        write_sites(cfg, ["127.0.0.1"])
        sess_b = FixtureSession()
        try:
            base_b = f"http://127.0.0.1:{sess_b.port}"
            print(f"\n=== PHASE B (127.0.0.1 excepted): {base_b}/content-test ===")
            print(f"  1. Relaunch app, open Browser, visit {base_b}/content-test.")
            print("  2. Confirm status reads 'Blocking off for this site' and /blocked-ad.js loads.")
            print("  3. Close Browser and close Maglev Desktop.")
            input("Press Enter when Phase B is complete... ")
        finally:
            reqs_b = sess_b.stop()
        fails_b = check_phase_b(reqs_b)

    fails_udf = check_temp_udf_cleanup() if args.check_udf_cleanup else []
    all_fails = fails_a + fails_b + fails_udf

    report = {
        "verification_level": "physical_windows_runtime",
        "phase_a_ok": not fails_a,
        "phase_b_ok": (not fails_b) if (args.expect_blocking and cfg) else None,
        "udf_cleanup_ok": (not fails_udf) if args.check_udf_cleanup else None,
        "failures": all_fails,
        "counts": {
            "phase_a_requests": len([l for l in reqs_a.splitlines() if "HTTP" in l]),
            "phase_b_requests": len([l for l in reqs_b.splitlines() if "HTTP" in l]),
        },
        "note": "No cookies, queries, or browsing history are stored in this report.",
    }
    Path(args.report).write_text(json.dumps(report, indent=2) + "\n")

    if all_fails:
        print("WEBVIEW2_GATE_FAIL:", file=sys.stderr)
        for f in all_fails:
            print(f"  - {f}", file=sys.stderr)
        print(f"Report written to {args.report}", file=sys.stderr)
        return 1
    print(f"WEBVIEW2_GATE_PASS (report written to {args.report})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
