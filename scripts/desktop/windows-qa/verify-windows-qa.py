#!/usr/bin/env python3
"""MD-047 Windows WebView2 runtime isolation verifier (loopback only).

Two-phase deterministic verification with structured JSON report output:
  Phase A: content blocking ON (custom rule /blocked-ad.js) + isolation/tab/handoff checks.
  Phase B: content blocking ON with 127.0.0.1 exception (confirms /blocked-ad.js loads).

Never enables Windows browsing or claims a pass without captured loopback requests.
"""
import argparse
import hashlib
import tempfile
import time
import shutil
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
            [sys.executable, "-I", str(FIXTURE)],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        self.port = self.proc.stdout.readline().strip()
        if not self.port.isdigit():
            self.proc.kill()
            self.proc.wait()
            raise RuntimeError("Fixture failed to start")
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
            self.proc.wait()
        self.thread.join(timeout=2)
        return "\n".join(self.lines)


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
    if "GET /next " not in reqs:
        fails.append("Missing /next navigation. Confirm tab reopening manually.")
    if check_blocking:
        req("GET /probe/content-page ", "Missing /content-test visit (Phase A)")
        req("GET /probe/allowed-ran ", "Expected /allowed.js to execute (Phase A)")
        forbid("GET /blocked-ad.js ", "Content blocker failed to block /blocked-ad.js (Phase A)")
        forbid("GET /probe/blocked-ran ", "Content blocker failed to stop /blocked-ad.js execution (Phase A)")
    leftovers = list(dl.iterdir())
    if leftovers:
        fails.append("Unexpected files in the isolated download folder")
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


BASE = FIXTURE.parent
NORMAL = BASE / "maglev-desktop-windows-x86_64.exe"
EXP = BASE / "maglev-desktop-windows-x86_64-webview2-exp.exe"


def run(results, config, mode):
    report = {"status": "incomplete", "manual": "see manual-checklist.md", "checks": {}}
    path = results / "webview2-report.json"

    def save():
        tmp = path.with_suffix(".tmp")
        tmp.write_text(json.dumps(report, indent=2), encoding="utf-8")
        tmp.replace(path)

    def note(text):
        print(text, flush=True)
        with (results / "test-log.txt").open("a", encoding="utf-8") as log:
            print(text, file=log)

    def check(key, failures):
        report["checks"][key] = failures
        note(key + (" FAIL - " + " / ".join(failures) if failures else " OK"))
        save()

    root = Path(tempfile.mkdtemp(prefix="maglev-win-qa-"))
    tmp = root / "temp"
    tmp.mkdir()
    state = root / "normal"
    dl = root / "downloads"
    env = dict(os.environ, TMP=str(tmp), TEMP=str(tmp), MAGLEV_STATE_DIR=str(state))
    env.pop("MAGLEV_WV2_SELFTEST_PORT", None)
    env["MAGLEV_WV2_DIAGNOSTICS"] = "1"
    proc = None
    fixture = None
    owned = None
    site = config / "org.maglev.desktop" / "sites.json"

    def prepare():
        state.mkdir()
        dl.mkdir()
        (state / "desktop.json").write_text(json.dumps({"prefs": {"folder": str(dl)}}))

    def release_site():
        nonlocal owned
        if owned:
            ident, content = owned
            if not os.path.samestat(ident, site.lstat()) or site.read_bytes() != content:
                raise RuntimeError("Changed QA configuration retained")
            site.unlink()
            owned = None

    def launch(name, exe, instructions):
        nonlocal proc
        report["stage"] = name
        save()
        note(name + " - launching")
        print(instructions)
        proc = subprocess.Popen([str(exe)], env=env, cwd=BASE,
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        seen = False
        pattern = f"maglev-wv2-{proc.pid}-*"
        while proc.poll() is None:
            if exe == EXP and any(tmp.glob(pattern)):
                seen = True
            diag = state / f"wv2-{proc.pid}.jsonl"
            if diag.is_file():
                (results / diag.name).write_bytes(diag.read_bytes())
            time.sleep(.2)
        diag = state / f"wv2-{proc.pid}.jsonl"
        if diag.is_file():
            shutil.copyfile(diag, results / diag.name)
        report[name + "_exit"] = proc.returncode
        save()
        if proc.returncode:
            raise RuntimeError("Application exited with an error")
        if exe == EXP:
            issues = [] if seen else ["No owned WebView2 profile observed"]
            if any(tmp.glob(pattern)):
                issues.append("Owned profile remains after application exit")
            check(name + "_profile", issues)
        note(name + " closed")

    try:
        report["stage"] = "configuration"
        save()
        site.parent.mkdir(parents=True, exist_ok=True)
        if os.path.lexists(site) or site.parent.resolve() != site.parent:
            note("Existing browser settings or redirected directory. Use a clean Windows test account.")
            raise FileExistsError()
        prepare()
        # Offline single-file metadata, one piece, no public tracker.
        torrent = root / "local.torrent"
        torrent.write_bytes(b"d4:infod6:lengthi3e4:name8:demo.bin12:piece lengthi16384e6:pieces20:"
                            + hashlib.sha1(b"abc").digest() + b"ee")
        if mode == 6:
            import runpy
            runpy.run_path(str(BASE / "torrent.py"))["test"](root, dl, state, NORMAL, launch, check, report, save)
        elif mode == 4:
            launch("normal", NORMAL, "Check startup, LinkGrabber, settings, alignment and maximize. Close.")
            launch("restore", NORMAL, "Check restored maximize state. Restore to normal and close.")
        elif mode == 5:
            fixture = FixtureSession()
            base = "http://127.0.0.1:" + fixture.port
            print("Download folder (check in Settings):", dl, "\nOffline torrent:", torrent)
            launch("normal", NORMAL, f"""Add {base}/transfer.bin in Downloads. Use one connection.
    Pause after progress. Change theme. Inspect local.torrent offline only.
    Close Maglev when ready. It will restart automatically.""")
            launch("restart", NORMAL, "Check history and theme. Resume transfer.bin. Wait for completion, then close Maglev.")
            fixture.stop()
            fixture = None
            dest = dl / "transfer.bin"
            ok = (dest.is_file() and dest.stat().st_size == 16 << 20
                  and hashlib.sha256(dest.read_bytes()).digest() == hashlib.sha256(b'M' * (16 << 20)).digest())
            check("normal_file", [] if ok else ["Missing or incorrect 16 MiB transfer.bin"])
        elif mode == 3:
            state = root / "experimental"
            dl = root / "review"
            env["MAGLEV_STATE_DIR"] = str(state)
            prepare()
            for phase in ("A", "B"):
                report["stage"] = phase + " preparation"
                save()
                fixture = FixtureSession()
                base = "http://127.0.0.1:" + fixture.port
                content = json.dumps(dict(bookmarks=[], remember=False, recent=[],
                                          block_enabled=True, custom_rules=["/blocked-ad.js"],
                                          block_exceptions=[] if phase == "A" else ["127.0.0.1"])).encode()
                with site.open("xb") as f:
                    f.write(content)
                    f.flush()
                    owned = os.fstat(f.fileno()), content
                if json.loads((state / "desktop.json").read_text())["prefs"]["folder"] != str(dl):
                    raise RuntimeError("Destination changed")
                print("Review folder (verify in Settings):", dl)
                steps = (f"""Open Browser at {base}/ and check Native bridge: absent.
    Click Test permission, POST attachment, Magnet (dismiss, no resolution),
    then Sample download > Review in Maglev. Do NOT start or save.
    New tab: {base}/next - close tab and reopen.
    Visit {base}/content-test with blocking ON.
    Close Browser, reopen blank, then close Maglev for automatic Phase B."""
                         if phase == "A" else
                         f"""Open Browser at {base}/content-test
    Check blocking is off for this site. Close the parent Maglev window.""")
                launch(phase, EXP, steps)
                requests = fixture.stop()
                fixture = None
                release_site()
                failures = check_phase_a(requests, dl, True) if phase == "A" else check_phase_b(requests)
                if phase == "B" and any(dl.iterdir()):
                    failures.append("Unexpected files in review folder")
                for marker in ("permission-granted", "permission-default", "permission-unsupported", "present"):
                    if "GET /probe/" + marker + " " in requests:
                        failures.append("Unexpected probe: " + marker)
                report[phase + "_requests"] = sum("HTTP/" in line for line in requests.splitlines())
                check(phase, failures)
        report["status"] = "failed" if any(report["checks"].values()) else "automated checks passed"
    except (Exception, KeyboardInterrupt) as e:
        report["exception"] = type(e).__name__
        note("Interrupted at " + report.get("stage", "setup") + " (" + type(e).__name__ + ")")
    finally:
        save()
        if fixture:
            fixture.stop()
        if proc and proc.poll() is None:
            note("Close the test Maglev window. Waiting for its exit before cleanup.")
            proc.wait()
        try:
            release_site()
            if report["status"] == "automated checks passed" and not any(tmp.glob("maglev-wv2-*")):
                shutil.rmtree(root)
            else:
                note("Disposable QA data retained under TEMP for diagnosis. Do not share it.")
        except OSError:
            note("Cleanup incomplete. Do not delete unrelated profiles.")
            report["status"] = "cleanup incomplete"
        except RuntimeError:
            note("Settings changed. Refusing to delete them.")
            report["status"] = "cleanup incomplete"
        save()
        note(report["status"] + " - complete manual-checklist.md separately")
    return int(report["status"] != "automated checks passed")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--downloads", help="Legacy CI self-test argument only")
    ap.add_argument("--config-dir", type=Path)
    ap.add_argument("--results", type=Path)
    ap.add_argument("--mode", type=int, choices=[3,4,5,6])
    args = ap.parse_args()
    if args.self_test:
        with tempfile.TemporaryDirectory() as td:
            a = "GET /probe/absent \nGET /probe/permission-denied \nPOST /post \nGET /sample \nGET /next \nGET /probe/content-page \nGET /probe/allowed-ran "
            b = a + "\nGET /blocked-ad.js \nGET /probe/blocked-ran "
            assert not check_phase_a(a, Path(td), True)
            assert check_phase_a(b, Path(td), True)
            assert check_phase_a(a + "\nGET /probe/present ", Path(td), True)
            assert check_phase_b(a) and not check_phase_b(b)
        print("SELF_TEST_OK")
    elif args.results and args.config_dir and args.mode:
        sys.exit(run(args.results, args.config_dir, args.mode))
    else:
        ap.error("Use run-qa.ps1")
