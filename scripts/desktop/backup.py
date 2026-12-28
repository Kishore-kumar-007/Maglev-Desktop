#!/usr/bin/env python3
"""Linux checkpoint creation, verification and isolated bare recovery."""
import argparse
import ctypes
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import tempfile
import uuid


def require(condition, message):
    if not condition:
        raise ValueError(message)


def output(*args, cwd=None):
    return sp.check_output(args, cwd=cwd).decode().strip()


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def destination():
    path = Path(output("git", "config", "--local", "--get", "maglev.backupDir"))
    expected = output("git", "config", "--local", "--get", "maglev.backupUUID")
    require(path.is_absolute() and path.resolve(strict=True) == path, "unsafe backup path")
    mount = path.parent
    require(mount != Path("/") and os.path.ismount(mount), "missing external mount")
    actual = output("findmnt", "-nro", "UUID", "-M", mount)
    require(expected and actual == expected, "wrong backup volume")
    device = mount.stat().st_dev
    require(device not in {Path("/").stat().st_dev, Path.cwd().stat().st_dev}
            and device == path.stat().st_dev, "unsafe backup device")
    # Keep writes relative to this open directory even if the mount disappears.
    os.chdir(path)
    require(Path.cwd() == path and Path(".").stat().st_dev == device, "mount changed")


def audit(commit):
    names = sp.check_output(["git", "log", "--format=", "--name-only", "-z", commit])
    forbidden = rb"(?i)(^|/)(\.env(?:\..*)?|\.aws|\.ssh|\.netrc|\.npmrc|id_rsa|credentials(?:\..*)?|node_modules|\.cache|target|downloads|tmp|temp|\.gradle|__pycache__)(/|$)|\.(jks|keystore|key|pem|p12|pfx|part|tmp|swp|pyc|crdownload)$"
    for name in set(names.split(b"\0")):
        if name != b"android-test-key/maglev-test.jks":
            require(not re.search(forbidden, name), "sensitive or generated history path")
    objects = sp.check_output(["git", "rev-list", "--objects", "--no-object-names", commit])
    pattern = re.compile(rb"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY-----\s+[A-Za-z0-9+/]{16}|gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{60}|AKIA[A-Z0-9]{16}|(?i:(?:password|api_key|access_token)\s*[:=]\s*[\"'][^\s\"'$]{12,}[\"'])")
    with tempfile.TemporaryFile() as ids:
        ids.write(objects)
        ids.seek(0)
        with sp.Popen(["git", "cat-file", "--batch"], stdin=ids, stdout=sp.PIPE) as proc:
            for oid in objects.splitlines():
                obj, kind, size = proc.stdout.readline().split()
                require(obj == oid and int(size) < 128 << 20, "unexpected or oversized object")
                data = proc.stdout.read(int(size) + 1)
                require(len(data) == int(size) + 1, "short object")
                # Upstream JS tests use this literal as dummy input.
                data = data.replace(b"secure_password_token", b"fixture")
                lower = data.lower()
                if any(marker in lower for marker in (b"private key", b"ghp_", b"gho_", b"ghu_", b"ghs_", b"ghr_", b"github_pat_", b"akia", b"password", b"api_key", b"access_token")):
                    require(not pattern.search(data), f"review possible secret in {oid.decode()}")
            require(proc.wait() == 0, "history scan failed")


def validate_id(label):
    require(re.fullmatch(r"(checkpoint-|desktop-v)[a-zA-Z0-9][a-zA-Z0-9._-]{0,95}", label),
            "invalid checkpoint or tag")


def checksums(folder):
    files = sorted(p for p in folder.iterdir() if p.name != "SHA256SUMS")
    require(all(p.is_file() and not p.is_symlink() for p in files), "unexpected entry")
    return "".join(f"{digest(p)}  {p.name}\n" for p in files)


def export(repo, args, path):
    with path.open("xb") as stream:
        sp.run(["git", "-C", repo, *args], stdout=stream, check=True)


def verify(folder, keep=False):
    sums = folder / "SHA256SUMS"
    require(not folder.is_symlink() and not sums.is_symlink()
            and sums.read_text() == checksums(folder), "checksum mismatch")
    info = json.loads((folder / "manifest.json").read_text())
    validate_id(info["id"])
    commit, ref = info["commit"], info["ref"]
    require(re.fullmatch("[0-9a-f]{40}", commit) and
            ref == ("HEAD" if info["id"].startswith("checkpoint-") else "refs/tags/" + info["id"]),
            "invalid manifest")
    expected = {"SHA256SUMS", "manifest.json", "history.bundle", "source.tar", "QA.md", "CHANGELOG.md"}
    require({p.name for p in folder.iterdir()} == expected.union(info["artifacts"]), "inventory mismatch")
    bundle = (folder / "history.bundle").absolute()
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tempfile.mkdtemp(prefix="maglev-recovery-")) if keep else Path(tmp) / "restore"
        sp.run(["git", "init", "-q", "--bare", repo], check=True)
        output("git", "bundle", "verify", bundle, cwd=repo)
        output("git", "fetch", "-q", bundle, ref, cwd=repo)
        require(output("git", "rev-parse", "FETCH_HEAD^{commit}", cwd=repo) == commit, "wrong commit")
        output("git", "update-ref", "HEAD", commit, cwd=repo)
        output("git", "fsck", "--full", cwd=repo)
        archive = Path(tmp) / "source.tar"
        export(repo, ["archive", "--format=tar", commit], archive)
        require(digest(archive) == digest(folder / "source.tar"), "source mismatch")
        for name in ("CHANGELOG.md", "QA.md"):
            require((folder / name).read_bytes() == sp.check_output(
                ["git", "show", commit + ":docs/desktop/" + name], cwd=repo), "document mismatch")
        if keep:
            print("Restored bare repository", repo)
        print("Verified", info["id"], commit)
        return commit


def create(repo, label, artifacts, audited_commit):
    validate_id(label)
    target = Path(label)
    require(not os.path.lexists(target), "backup already exists")
    require(shutil.disk_usage(".").free > (512 << 20) + sum(p.stat().st_size for p in artifacts),
            "low space")
    ref = "HEAD" if label.startswith("checkpoint-") else "refs/tags/" + label
    commit = output("git", "rev-parse", ref + "^{commit}", cwd=repo)
    require(commit == audited_commit, "ref must match audited HEAD")
    stage = Path(".partial-" + uuid.uuid4().hex)
    stage.mkdir(mode=0o700)
    try:
        export(repo, ["bundle", "create", "-", ref], stage / "history.bundle")
        export(repo, ["archive", "--format=tar", commit], stage / "source.tar")
        for name in ("QA.md", "CHANGELOG.md"):
            export(repo, ["show", commit + ":docs/desktop/" + name], stage / name)
        approved = []
        for path in artifacts:
            require(path.is_file() and path.resolve() == path and
                    re.fullmatch(r"[\w.-]+\.(exe|msi|AppImage|deb|rpm|zip|tar.gz)", path.name),
                    "invalid approved build")
            name = "build-" + path.name
            require(name not in approved, "duplicate artifact")
            shutil.copyfile(path, stage / name)
            approved.append(name)
        info = dict(id=label, commit=commit, ref=ref, date=datetime.datetime.now(datetime.UTC).isoformat(),
                    rust=output("rustc", "-Vv"), cargo=output("cargo", "-V"), git=output("git", "--version"),
                    artifacts=approved, missing=[] if approved else ["No approved builds supplied"])
        (stage / "manifest.json").write_text(json.dumps(info, indent=2) + "\n")
        (stage / "SHA256SUMS").write_text(checksums(stage))
        verify(stage)
        # Linux RENAME_NOREPLACE also protects against concurrent publication.
        rename = ctypes.CDLL(None, use_errno=True).renameat2
        if rename(-100, bytes(stage), -100, bytes(target), 1):
            raise OSError(ctypes.get_errno(), "cannot finalize backup")
        output("sync", "-f", target)
    finally:
        if stage.exists():
            shutil.rmtree(stage)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    save = sub.add_parser("create")
    save.add_argument("label")
    save.add_argument("--approved-build", type=Path, action="append", default=[])
    for action in ("verify", "restore"):
        sub.add_parser(action).add_argument("folder", type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    if args.action != "create":
        verify(args.folder, args.action == "restore")
        return
    validate_id(args.label)
    repo = Path(output("git", "rev-parse", "--show-toplevel"))
    require(not output("git", "status", "--porcelain", "--untracked-files=all"), "dirty checkout")
    print("Committed history only. Ignored files excluded. Only explicit approved builds included.")
    builds = [p.absolute() for p in args.approved_build]
    commit = output("git", "rev-parse", "HEAD")
    audit(commit)
    destination()
    require(output("git", "rev-parse", "HEAD", cwd=repo) == commit, "checkout changed")
    create(repo, args.label, builds, commit)


if __name__ == "__main__":
    main()
