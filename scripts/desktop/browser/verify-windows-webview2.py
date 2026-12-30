#!/usr/bin/env python3
"""Cross-platform MD-047 WebView2 runtime isolation verifier (loopback fixture only).

Usage (on Windows 10/11 once a WebView2 host is implemented and built):
  python scripts/desktop/browser/verify-windows-webview2.py --downloads <disposable_dir>

This harness does NOT enable Windows browsing or claim a pass on its own.
It serves scripts/desktop/browser/fixture.py on 127.0.0.1, records every HTTP
request, waits for Enter after you perform the listed interactive steps in the
WebView2 window, and asserts every MD-047 isolation gate strictly.
"""
import argparse, subprocess, sys, threading
from pathlib import Path

FIXTURE = Path(__file__).resolve().parent / "fixture.py"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--downloads", required=True, help="Disposable empty downloads folder")
    ap.add_argument("--expect-blocking", action="store_true", help="Assert /blocked-ad.js stayed blocked")
    args = ap.parse_args()
    dl = Path(args.downloads)
    if not dl.is_dir() or any(dl.iterdir()):
        print(f"ERROR: --downloads must be an existing empty directory: {dl}", file=sys.stderr)
        return 2

    lines: list[str] = []
    srv = subprocess.Popen(
        [sys.executable, str(FIXTURE)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        port = srv.stdout.readline().strip()
        def drain():
            for line in srv.stderr:
                lines.append(line.rstrip())
        t = threading.Thread(target=drain, daemon=True)
        t.start()
        base = f"http://127.0.0.1:{port}"
        print(f"Loopback fixture running at {base}/")
        print("Perform these steps in the Windows WebView2 browser (disposable state only):")
        print(f"  1. Open {base}/ and verify page prints 'Native bridge: absent'.")
        print("  2. Click 'Test permission' (must deny notifications).")
        print("  3. Click 'POST attachment' (must refuse transfer; no file saved).")
        print("  4. Click 'Sample download' (must offer URL-only review; no file saved).")
        if args.expect_blocking:
            print(f"  5. Open {base}/content-test (must block /blocked-ad.js, allow /allowed.js).")
        print("  6. Close Browser, reopen, and verify blank ephemeral session (no cookies/history).")
        input("Press Enter once finished to evaluate captured requests... ")
    finally:
        srv.terminate()
        srv.wait(timeout=5)

    reqs = "\n".join(lines)
    failures: list[str] = []
    def require(pat: str, msg: str):
        if pat not in reqs:
            failures.append(msg)
    def forbid(pat: str, msg: str):
        if pat in reqs:
            failures.append(msg)

    require("GET /probe/absent ", "Missing GET /probe/absent (WebView2 bridge check not run)")
    forbid("GET /probe/present ", "SECURITY FAIL: privileged bridge exposed inside WebView2")
    forbid("GET /unexpected-popup", "SECURITY FAIL: popup escaped")
    require("GET /probe/permission-denied ", "Missing GET /probe/permission-denied")
    require("POST /post ", "Missing POST /post refusal test")
    require("GET /sample ", "Missing GET /sample attachment review test")
    if args.expect_blocking:
        require("GET /probe/content-page ", "Missing /content-test visit")
        require("GET /probe/allowed-ran ", "Expected /allowed.js to run")
        forbid("GET /blocked-ad.js ", "Content blocker failed to block /blocked-ad.js")
        forbid("GET /probe/blocked-ran ", "Content blocker failed to stop /blocked-ad.js execution")
    leftovers = list(dl.iterdir())
    if leftovers:
        failures.append(f"Unexpected file(s) written before confirmation: {leftovers}")

    if failures:
        print("WEBVIEW2_GATE_FAIL:", file=sys.stderr)
        for f in failures:
            print(f"  - {f}", file=sys.stderr)
        return 1
    print("WEBVIEW2_GATE_PASS (loopback fixture checks satisfied)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
