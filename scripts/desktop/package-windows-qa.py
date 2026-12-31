#!/usr/bin/env python3
"""Maintained, repository-relative packager for Maglev Desktop Windows QA kits (R2B+)."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def read_normalized_text(path: Path) -> bytes:
    """Normalize CRLF/LF line endings for cross-OS script comparison."""
    return path.read_bytes().replace(b"\r\n", b"\n")


def check_exe_arch(path: Path, expect_windows: bool) -> None:
    data = path.read_bytes()
    if expect_windows:
        if len(data) < 64 or data[:2] != b"MZ":
            raise ValueError(f"Expected PE32+ executable, missing MZ header: {path.name}")
        pe_off = struct.unpack_from("<I", data, 0x3C)[0]
        if pe_off + 26 > len(data) or data[pe_off : pe_off + 4] != b"PE\x00\x00":
            raise ValueError(f"Invalid PE header: {path.name}")
        machine = struct.unpack_from("<H", data, pe_off + 4)[0]
        opt_magic = struct.unpack_from("<H", data, pe_off + 24)[0]
        if machine != 0x8664 or opt_magic != 0x20B:
            raise ValueError(f"Expected x86-64 PE32+ (0x8664/0x20B), got {machine:#x}/{opt_magic:#x}: {path.name}")
    else:
        if len(data) < 20 or data[:4] != b"\x7fELF" or data[4] != 2:
            raise ValueError(f"Expected ELF 64-bit binary: {path.name}")
        e_machine = struct.unpack_from("<H", data, 18)[0]
        if e_machine != 0x3E:
            raise ValueError(f"Expected ELF x86-64 (0x3E), got {e_machine:#x}: {path.name}")


def parse_manifest(manifest: Path) -> list[tuple[str, str]]:
    entries: list[tuple[str, str]] = []
    seen: set[str] = set()
    for raw in manifest.read_text(encoding="utf-8").splitlines():
        if not raw.strip():
            continue
        parts = raw.split(None, 1)
        if len(parts) != 2:
            raise ValueError(f"Malformed SHA256SUMS line in {manifest}: {raw!r}")
        digest, name = parts[0].lower(), parts[1].removeprefix("*")
        if len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest):
            raise ValueError(f"Invalid SHA-256 digest in {manifest}: {digest}")
        if name.startswith("/") or ".." in Path(name).parts or "\\" in name or name in seen:
            raise ValueError(f"Unsafe or duplicate manifest entry: {name}")
        seen.add(name)
        entries.append((digest, name))
    return entries


def verify_hosted_artifacts(hosted_dir: Path, commit: str, out_dir: Path, repo_root: Path) -> dict[str, str]:
    if len(commit) != 40 or any(c not in "0123456789abcdef" for c in commit.lower()):
        raise ValueError("Expected exact 40-character lowercase hex commit SHA")
    commit = commit.lower()
    manifests = sorted(hosted_dir.glob("*/*/SHA256SUMS"))
    if not manifests:
        raise ValueError(f"No hosted SHA256SUMS found under {hosted_dir}/*/*/SHA256SUMS")

    seen: set[tuple[bool, bool, bool]] = set()
    exe_hashes: dict[str, str] = {}
    out_dir.mkdir(parents=True, exist_ok=True)
    browser_dir = repo_root / "scripts" / "desktop" / "browser"

    for manifest in manifests:
        d = manifest.parent
        if commit not in d.name:
            raise ValueError(f"Artifact directory does not match commit {commit}: {d.name}")
        meta_lines = (d / "build.txt").read_text(encoding="utf-8").splitlines()
        if f"commit={commit}" not in meta_lines:
            raise ValueError(f"build.txt commit mismatch in {d.name}")
        exp = "desktop-windows-webview2-test-" in d.name
        host = next((line[5:] for line in meta_lines if line.startswith("host=")), "")
        if not host or (host not in d.name and not exp):
            raise ValueError(f"build.txt host mismatch in {d.name}")
        win = host == "x86_64-pc-windows-msvc"
        if not win and host != "x86_64-unknown-linux-gnu":
            raise ValueError(f"Unsupported host in {d.name}: {host}")
        gui = "desktop-gui-" in d.name or exp
        name = "maglev-" + ("desktop-" if gui else "") + ("windows-x86_64.exe" if win else "linux-x86_64")

        expected = {name, "build.txt"}
        if gui:
            expected.add("runtime-deps.txt")
        if exp:
            if not win:
                raise ValueError(f"Experimental WebView2 artifact must be Windows: {d.name}")
            expected.update({
                "startup.py",
                "maglev-desktop-windows-x86_64-webview2-exp.exe",
                "fixture.py",
                "verify-windows-webview2.py",
                "run-webview2-tests.ps1",
                "WINDOWS-CHECKLIST.md",
            })
            if "default_windows_browser=disabled" not in meta_lines:
                raise ValueError(f"Missing default_windows_browser=disabled in {d.name}")
            for script in ("startup.py", "fixture.py"):
                repo_script = browser_dir / script
                if repo_script.is_file():
                    if read_normalized_text(repo_script) != read_normalized_text(d / script):
                        raise ValueError(f"Hosted {script} differs from repository after line-ending normalization")

        entries = parse_manifest(manifest)
        remaining = set(expected)
        for digest, rel in entries:
            if rel not in remaining:
                raise ValueError(f"Unexpected or duplicate entry {rel} in {manifest}")
            remaining.remove(rel)
            if sha256_file(d / rel) != digest:
                raise ValueError(f"SHA-256 mismatch for {d / rel}")
        if remaining:
            raise ValueError(f"Incomplete manifest {manifest}; missing {sorted(remaining)}")

        for rel in sorted(expected):
            if not rel.startswith("maglev-"):
                continue
            check_exe_arch(d / rel, win)
            digest = sha256_file(d / rel)
            if win:
                if rel in exe_hashes and exe_hashes[rel] != digest:
                    raise ValueError(f"Mismatched duplicate Windows executable {rel}")
                exe_hashes[rel] = digest
                target = out_dir / rel
                if target.exists() and sha256_file(target) != digest:
                    raise ValueError(f"Existing target differs from hosted binary: {target}")
                if not target.exists():
                    shutil.copyfile(d / rel, target)
            else:
                exe_hashes[rel] = digest

        if win:
            meta_dest = out_dir / "metadata" / ("webview2" if exp else "normal" if gui else "cli")
            meta_dest.mkdir(parents=True, exist_ok=True)
            for meta_file in ("SHA256SUMS", "build.txt", "runtime-deps.txt"):
                src = d / meta_file
                if src.is_file():
                    shutil.copyfile(src, meta_dest / meta_file)

        seen.add((gui, win, exp))

    if len(seen) != 5:
        raise ValueError(f"Expected 5 distinct hosted artifacts, found {len(seen)}: {sorted(seen)}")
    return exe_hashes


def _bencode(x: object) -> bytes:
    if isinstance(x, int):
        return f"i{x}e".encode("ascii")
    if isinstance(x, bytes):
        return f"{len(x)}:".encode("ascii") + x
    if isinstance(x, str):
        b = x.encode("utf-8")
        return f"{len(b)}:".encode("ascii") + b
    if isinstance(x, list):
        return b"l" + b"".join(_bencode(v) for v in x) + b"e"
    if isinstance(x, dict):
        items = sorted(((k.encode("utf-8") if isinstance(k, str) else k), v) for k, v in x.items())
        return b"d" + b"".join(_bencode(k) + _bencode(v) for k, v in items) + b"e"
    raise TypeError(type(x))


def _build_raw_zip(entries: list[tuple[str, bytes, int, int]]) -> bytes:
    out = bytearray()
    cd = bytearray()
    for name, data, method, flags in entries:
        off = len(out)
        crc = zlib.crc32(data) & 0xFFFFFFFF
        if method == 8:
            co = zlib.compressobj(6, zlib.DEFLATED, -zlib.MAX_WBITS)
            comp = co.compress(data) + co.flush()
        else:
            comp = data
        nb = name.encode("utf-8")
        out += struct.pack("<IHHHHHIIIHH", 0x04034B50, 20, flags, method, 0, 0, crc, len(comp), len(data), len(nb), 0) + nb + comp
        cd += struct.pack("<IHHHHHHIIIHHHHHII", 0x02014B50, (3 << 8) | 20, 20, flags, method, 0, 0, crc, len(comp), len(data), len(nb), 0, 0, 0, 0, 0o100644 << 16, off) + nb
    cd_off = len(out)
    out += cd
    out += struct.pack("<IHHHHIIH", 0x06054B50, 0, 0, len(entries), len(entries), len(cd), cd_off, 0)
    return bytes(out)


def generate_fixtures(fix_dir: Path) -> None:
    fix_dir.mkdir(parents=True, exist_ok=True)
    # 1. Valid stored + deflate + spaces + UTF-8 + empty dir ZIP
    valid_path = fix_dir / "valid-stored-deflate.zip"
    files_map = {
        "docs/readme space.txt": b"Maglev archive fixture text.\n",
        "docs/utf8-\u00e9.txt": "UTF-8 \u2713 content\n".encode("utf-8"),
        "nested/payload.bin": (b"MAGLEV-DEFLATE-" * 200),
    }
    with zipfile.ZipFile(valid_path, "w") as z:
        z.writestr("empty_dir/", b"")
        z.writestr("docs/readme space.txt", files_map["docs/readme space.txt"], compress_type=zipfile.ZIP_STORED)
        z.writestr("docs/utf8-\u00e9.txt", files_map["docs/utf8-\u00e9.txt"], compress_type=zipfile.ZIP_DEFLATED)
        z.writestr("nested/payload.bin", files_map["nested/payload.bin"], compress_type=zipfile.ZIP_DEFLATED)
    manifest = {
        "files": {k: sha256_bytes(v) for k, v in files_map.items()},
        "empty_dirs": ["empty_dir"],
    }
    (fix_dir / "valid-stored-deflate.manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")

    # 2. Empty ZIP
    with zipfile.ZipFile(fix_dir / "empty.zip", "w"):
        pass

    # 3. Corrupt CRC ZIP (stored payload flipped)
    corrupt = bytearray(_build_raw_zip([("hello.txt", b"hello-world-crc", 0, 0)]))
    idx = corrupt.index(b"hello-world-crc")
    corrupt[idx] ^= 0xFF
    (fix_dir / "corrupt-crc.zip").write_bytes(corrupt)

    # 4. Encrypted flag ZIP (header flag bit 0 set)
    (fix_dir / "encrypted.zip").write_bytes(_build_raw_zip([("secret.txt", b"locked-data", 0, 1)]))

    # 5. Traversal ZIP (never extracted automatically; tests refusal)
    (fix_dir / "traversal.zip").write_bytes(_build_raw_zip([("../escape.txt", b"blocked", 0, 0)]))

    # 6. Multipart RAR naming stubs (missing part 02)
    (fix_dir / "multipart-part01.rar").write_bytes(b"stub-part-1")
    (fix_dir / "multipart-part03.rar").write_bytes(b"stub-part-3")

    # 7. Deterministic 4 MiB HTTP payload + manifest
    payload = (bytes(range(256)) * 16384)
    (fix_dir / "http-test-payload.bin").write_bytes(payload)
    (fix_dir / "http-test-payload.sha256").write_text(sha256_bytes(payload) + "  http-test-payload.bin\n", encoding="ascii")

    # 8. Large 513-file metadata-only torrent fixture (offline TreeView QA)
    piece_len = 65536
    file_entries = [{"length": 1024, "path": [f"dir_{i // 100}", f"item_{i:04d}.{'bin' if i % 3 == 0 else 'txt'}"]} for i in range(513)]
    total_len = 513 * 1024
    num_pieces = (total_len + piece_len - 1) // piece_len
    pieces = b"".join(hashlib.sha1(f"p{i}".encode("ascii")).digest() for i in range(num_pieces))
    info = {"name": "Scale-513-Preview", "piece length": piece_len, "pieces": pieces, "files": file_entries}
    (fix_dir / "large-513.torrent").write_bytes(_bencode({"info": info}))


def write_checksums(root: Path) -> None:
    all_lines: list[str] = []
    local_lines: list[str] = []
    for p in sorted(root.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(root).as_posix()
        if rel in ("SHA256SUMS", "LOCAL-SCRIPTS.sha256"):
            continue
        digest = sha256_file(p)
        line = f"{digest} *{rel}"
        all_lines.append(line)
        if not rel.endswith(".exe") and not rel.startswith("metadata/") and not rel.startswith("python/"):
            local_lines.append(line)
    (root / "SHA256SUMS").write_text("\n".join(all_lines) + "\n", encoding="ascii")
    (root / "LOCAL-SCRIPTS.sha256").write_text("\n".join(local_lines) + "\n", encoding="ascii")


def verify_built_zip(zip_path: Path, folder_name: str) -> int:
    with tempfile.TemporaryDirectory(prefix="ZIP Windows paths ") as tmp:
        with zipfile.ZipFile(zip_path, "r") as z:
            bad = z.testzip()
            if bad is not None:
                raise ValueError(f"Corrupt ZIP entry: {bad}")
            entries = len(z.namelist())
            z.extractall(tmp)
        base = Path(tmp) / folder_name
        for mf in ("SHA256SUMS", "LOCAL-SCRIPTS.sha256"):
            for digest, rel in parse_manifest(base / mf):
                if sha256_file(base / rel) != digest:
                    raise ValueError(f"Extracted checksum mismatch: {rel} ({mf})")
        for py_file in base.glob("*.py"):
            compile(py_file.read_bytes(), str(py_file), "exec")
        for exe in base.glob("*.exe"):
            d = sha256_file(exe)
            if not any(f"{d} *{exe.name}" in q.read_text(encoding="utf-8") for q in (base / "metadata").glob("*/SHA256SUMS")):
                raise ValueError(f"EXE {exe.name} missing from metadata/*/SHA256SUMS")
        subprocess.run([sys.executable, "-I", str(base / "verify-windows-webview2.py"), "--self-test"], check=True)
        subprocess.run([sys.executable, "-I", str(base / "qa-runner.py"), "--self-test"], check=True)
        # Optional pwsh parse + Linux refusal + tamper check
        pwsh = shutil.which("pwsh")
        if pwsh:
            parse_cmd = f"$e=$null;[System.Management.Automation.Language.Parser]::ParseFile('{base / 'run-qa.ps1'}',[ref]$null,[ref]$e)|Out-Null;if($e){{exit 1}}"
            subprocess.run([pwsh, "-NoProfile", "-Command", parse_cmd], check=True)
            res = subprocess.run([pwsh, "-NoProfile", "-File", str(base / "run-qa.ps1"), "-Mode", "1"], cwd=base, capture_output=True, text=True)
            if res.returncode == 0 or "Windows x64" not in (res.stdout + res.stderr):
                raise ValueError(f"Expected Windows-only guard failure on non-Windows host: {res.stdout} {res.stderr}")
            with (base / "fixture.py").open("ab") as f:
                f.write(b"#tampered")
            tamper = subprocess.run([pwsh, "-NoProfile", "-File", str(base / "run-qa.ps1"), "-Mode", "1"], cwd=base, capture_output=True, text=True)
            if tamper.returncode == 0 or "Checksum mismatch" not in (tamper.stdout + tamper.stderr):
                raise ValueError(f"Expected tamper rejection: {tamper.stdout} {tamper.stderr}")
        return entries


def build_package(args: argparse.Namespace) -> int:
    repo_root = Path(args.repo_root).resolve()
    hosted_dir = Path(args.hosted_dir).resolve()
    out_zip = Path(args.out_zip).resolve()
    if out_zip.exists() and not args.overwrite:
        raise FileExistsError(f"Refusing to overwrite existing output archive: {out_zip}")
    folder_name = out_zip.stem
    staging_parent = Path(args.staging_dir).resolve() if args.staging_dir else None
    temp_ctx = tempfile.TemporaryDirectory(prefix="maglev-r2b-stage-") if staging_parent is None else None
    try:
        stage_root = (staging_parent / folder_name) if staging_parent else (Path(temp_ctx.name) / folder_name)
        if stage_root.exists():
            if not args.overwrite:
                raise FileExistsError(f"Staging directory already exists: {stage_root}")
            shutil.rmtree(stage_root)
        stage_root.mkdir(parents=True, exist_ok=True)
        (stage_root / "Results").mkdir(exist_ok=True)

        verify_hosted_artifacts(hosted_dir, args.sha, stage_root, repo_root)

        tpl = repo_root / "scripts" / "desktop" / "windows-qa"
        browser_dir = repo_root / "scripts" / "desktop" / "browser"
        for f in ("START-TEST.cmd", "run-qa.ps1", "READ-ME-FIRST.txt", "WINDOWS-CHECKLIST.md", "qa-runner.py"):
            shutil.copyfile(tpl / f, stage_root / f)
        shutil.copyfile(tpl / "verify-windows-qa.py", stage_root / "verify-windows-webview2.py")
        shutil.copyfile(browser_dir / "startup.py", stage_root / "startup.py")
        shutil.copyfile(browser_dir / "fixture.py", stage_root / "fixture.py")
        shutil.copyfile(repo_root / "scripts" / "desktop" / "torrent-fixture.py", stage_root / "torrent.py")

        if args.python_zip:
            py_zip = Path(args.python_zip).resolve()
            if not py_zip.is_file():
                raise FileNotFoundError(f"Embedded Python archive not found: {py_zip}")
            py_dest = stage_root / "python"
            py_dest.mkdir(parents=True, exist_ok=True)
            with zipfile.ZipFile(py_zip, "r") as pz:
                pz.extractall(py_dest)

        generate_fixtures(stage_root / "fixtures")
        write_checksums(stage_root)

        out_zip.parent.mkdir(parents=True, exist_ok=True)
        mode = "w" if args.overwrite else "x"
        with zipfile.ZipFile(out_zip, mode, zipfile.ZIP_DEFLATED) as z:
            for p in sorted(stage_root.rglob("*")):
                if p.is_file():
                    z.write(p, f"{folder_name}/{p.relative_to(stage_root).as_posix()}")

        entries = verify_built_zip(out_zip, folder_name)
        digest = sha256_file(out_zip)
        sha_path = Path(str(out_zip) + ".sha256")
        sha_path.write_text(f"{digest}  {out_zip.name}\n", encoding="ascii")
        print(f"Built {out_zip} ({out_zip.stat().st_size} bytes, {entries} entries, sha256={digest})")
        return 0
    finally:
        if temp_ctx is not None:
            temp_ctx.cleanup()


def main() -> int:
    default_repo = Path(__file__).resolve().parents[2]
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_ver = sub.add_parser("verify-hosted")
    p_ver.add_argument("--hosted-dir", required=True)
    p_ver.add_argument("--sha", required=True)
    p_ver.add_argument("--out-dir", required=True)
    p_ver.add_argument("--repo-root", default=str(default_repo))

    p_bld = sub.add_parser("build")
    p_bld.add_argument("--hosted-dir", required=True)
    p_bld.add_argument("--sha", required=True)
    p_bld.add_argument("--out-zip", required=True)
    p_bld.add_argument("--staging-dir")
    p_bld.add_argument("--python-zip")
    p_bld.add_argument("--repo-root", default=str(default_repo))
    p_bld.add_argument("--overwrite", action="store_true")

    args = ap.parse_args()
    if args.cmd == "verify-hosted":
        hashes = verify_hosted_artifacts(Path(args.hosted_dir).resolve(), args.sha, Path(args.out_dir).resolve(), Path(args.repo_root).resolve())
        for k, v in sorted(hashes.items()):
            print(f"{k} {v}")
        return 0
    return build_package(args)


if __name__ == "__main__":
    raise SystemExit(main())
