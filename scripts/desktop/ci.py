#!/usr/bin/env python3
"""Inspect desktop-dev on the public fork. No GitHub mutation commands."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

REPO = "Kishore-kumar-007/Maglev-Desktop"
WORKFLOW = ".github/workflows/desktop-ci.yml"


def gh(*args):
    result = subprocess.run(["gh", *args], capture_output=True, text=True,
                            env=dict(os.environ, GH_HOST="github.com", GH_PROMPT_DISABLED="1"))
    if result.returncode:
        if args[0] == "auth":
            sys.exit("Authenticate with gh auth login --hostname github.com first.")
        sys.exit("GitHub read failed. Check the run ID, network, access and log retention.")
    return result.stdout


def api(path):
    return json.loads(gh("api", f"repos/{REPO}/actions/runs{path}"))


def desktop(run):
    return (run["path"] == WORKFLOW and run["head_branch"] == "desktop-dev"
            and run["event"] in ("push", "workflow_dispatch"))


def show(run):
    print(run["id"], run["head_sha"], run["conclusion"] or run["status"],
          run["html_url"], flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["list", "watch", "failed", "sha", "download"])
    parser.add_argument("id", nargs="?", type=int)
    parser.add_argument("--commit", default="HEAD", help="expected local revision (default HEAD)")
    parser.add_argument("--kind", choices=["report", "cli"], default="report")
    args = parser.parse_args()
    if not shutil.which("gh"):
        sys.exit("Install GitHub CLI (Arch package github-cli).")
    if args.command != "list" and not args.id:
        parser.error("Supply a numeric run ID from ci.py list.")
    gh("auth", "status", "--hostname", "github.com")
    if args.command == "list":
        runs = [r for r in api("?branch=desktop-dev&per_page=100")["workflow_runs"] if desktop(r)]
        if not runs:
            sys.exit("No desktop runs found. Check whether desktop-dev has been pushed and Actions is available.")
        for run in runs[:15]:
            show(run)
        return
    if not shutil.which("git"):
        sys.exit("Git is required to confirm the local revision.")
    rev = subprocess.run(["git", "rev-parse", "--verify", "--end-of-options", args.commit + "^{commit}"],
                         capture_output=True, text=True)
    if rev.returncode:
        sys.exit("Unknown local commit. Run from the checkout and check --commit.")
    sha = rev.stdout.strip()
    path = f"/{args.id}"
    while True:
        run = api(path)
        if not desktop(run):
            sys.exit("This is not a desktop-dev verification run.")
        show(run)
        if sha != run["head_sha"]:
            sys.exit(f"Expected {sha}. Review the difference before selecting another --commit.")
        if args.command != "watch" or run["status"] == "completed":
            break
        time.sleep(15)
    if args.command == "watch":
        if run["conclusion"] != "success":
            sys.exit(1)
        return
    if args.command == "failed":
        if run["status"] != "completed" or run["conclusion"] == "success":
            sys.exit("No completed failed run to inspect.")
        print(gh("run", "view", str(args.id), "-R", REPO, "--log-failed") or "No failed steps retained.")
    if args.command == "download":
        pattern = rf"desktop-{args.kind}-x86_64-(unknown-linux-gnu|pc-windows-msvc)-{sha}-{run['run_attempt']}"
        names = [a["name"] for a in api(path + "/artifacts?per_page=100")["artifacts"]
                 if not a["expired"] and re.fullmatch(pattern, a["name"])]
        if not names:
            sys.exit("No matching artifacts for this attempt. Check expiry and kind. CLI packages require MD-008.")
        folder = Path(tempfile.mkdtemp(prefix=f"maglev-{args.id}-"))
        for name in names:
            gh("run", "download", str(args.id), "-R", REPO, "-n", name, "-D", str(folder / name))
            print(folder / name)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        sys.exit(130)
    except (KeyError, ValueError, OSError) as error:
        sys.exit(f"Unable to read desktop results ({type(error).__name__}). Check gh and local storage.")
