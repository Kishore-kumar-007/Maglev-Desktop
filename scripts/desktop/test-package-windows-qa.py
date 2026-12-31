#!/usr/bin/env python3
"""Automated unit tests for scripts/desktop/package-windows-qa.py (disposable fixtures only)."""
from __future__ import annotations

import hashlib
import importlib.util
from pathlib import Path
import struct
import sys
import tempfile
import unittest
import zipfile

SCRIPT = Path(__file__).resolve().parent / "package-windows-qa.py"
SPEC = importlib.util.spec_from_file_location("pkg_win_qa", SCRIPT)
assert SPEC and SPEC.loader
MOD = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MOD)


def fake_pe64(marker: bytes = b"normal") -> bytes:
    buf = bytearray(256)
    buf[0:2] = b"MZ"
    struct.pack_into("<I", buf, 0x3C, 0x80)
    buf[0x80:0x84] = b"PE\x00\x00"
    struct.pack_into("<H", buf, 0x84, 0x8664)
    struct.pack_into("<H", buf, 0x98, 0x20B)
    buf[0xC0 : 0xC0 + len(marker)] = marker
    return bytes(buf)


def fake_elf64() -> bytes:
    buf = bytearray(128)
    buf[0:4] = b"\x7fELF"
    buf[4] = 2
    struct.pack_into("<H", buf, 18, 0x3E)
    return bytes(buf)


def write_manifest(directory: Path, names: list[str]) -> None:
    lines = []
    for n in sorted(names):
        d = hashlib.sha256((directory / n).read_bytes()).hexdigest()
        lines.append(f"{d} *{n}")
    (directory / "SHA256SUMS").write_text("\n".join(lines) + "\n", encoding="ascii")


def make_hosted_tree(root: Path, sha: str, repo_root: Path, mismatch_normal: bool = False, crlf: bool = False) -> Path:
    hosted = root / "hosted"
    specs = [
        ("desktop-cli-x86_64-unknown-linux-gnu", "x86_64-unknown-linux-gnu", False, False, fake_elf64()),
        ("desktop-cli-x86_64-pc-windows-msvc", "x86_64-pc-windows-msvc", False, False, fake_pe64(b"cli")),
        ("desktop-gui-x86_64-unknown-linux-gnu", "x86_64-unknown-linux-gnu", True, False, fake_elf64()),
        ("desktop-gui-x86_64-pc-windows-msvc", "x86_64-pc-windows-msvc", True, False, fake_pe64(b"norm")),
        ("desktop-windows-webview2-test", "x86_64-pc-windows-msvc", True, True, fake_pe64(b"norm-alt" if mismatch_normal else b"norm")),
    ]
    for prefix, host, gui, exp, norm_bin in specs:
        d = hosted / prefix / f"{prefix}-{sha}-1"
        d.mkdir(parents=True)
        meta = [f"commit={sha}", f"host={host}"]
        names = ["build.txt"]
        if gui:
            (d / "runtime-deps.txt").write_text("deps\n", encoding="utf-8")
            names.append("runtime-deps.txt")
        if exp:
            meta.append("default_windows_browser=disabled")
            (d / "maglev-desktop-windows-x86_64.exe").write_bytes(norm_bin)
            (d / "maglev-desktop-windows-x86_64-webview2-exp.exe").write_bytes(fake_pe64(b"exp"))
            names += ["maglev-desktop-windows-x86_64.exe", "maglev-desktop-windows-x86_64-webview2-exp.exe"]
            for s in ("startup.py", "fixture.py"):
                raw = (repo_root / "scripts" / "desktop" / "browser" / s).read_bytes().replace(b"\r\n", b"\n")
                if crlf:
                    raw = raw.replace(b"\n", b"\r\n")
                (d / s).write_bytes(raw)
                names.append(s)
            for s in ("verify-windows-webview2.py", "run-webview2-tests.ps1", "WINDOWS-CHECKLIST.md"):
                (d / s).write_text("placeholder\n", encoding="utf-8")
                names.append(s)
        else:
            exe = "maglev-" + ("desktop-" if gui else "") + ("windows-x86_64.exe" if "windows" in host else "linux-x86_64")
            (d / exe).write_bytes(norm_bin)
            names.append(exe)
        (d / "build.txt").write_text("\n".join(meta) + "\n", encoding="utf-8")
        write_manifest(d, names)
    return hosted


class PackageWindowsQaTests(unittest.TestCase):
    def setUp(self) -> None:
        self.repo_root = Path(__file__).resolve().parents[2]
        self.sha = "a" * 40

    def test_verify_hosted_accepts_crlf_and_rejects_mismatched_exe_or_commit(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            hosted = make_hosted_tree(root, self.sha, self.repo_root, crlf=True)
            out = root / "out"
            hashes = MOD.verify_hosted_artifacts(hosted, self.sha, out, self.repo_root)
            self.assertEqual(len(hashes), 5)
            self.assertTrue((out / "metadata" / "webview2" / "build.txt").is_file())

            with self.assertRaises(ValueError):
                MOD.verify_hosted_artifacts(hosted, "b" * 40, root / "out2", self.repo_root)

            bad = make_hosted_tree(root / "bad", self.sha, self.repo_root, mismatch_normal=True)
            with self.assertRaises(ValueError):
                MOD.verify_hosted_artifacts(bad, self.sha, root / "out3", self.repo_root)

    def test_build_package_fixtures_checksums_and_spaces_extraction(self) -> None:
        with tempfile.TemporaryDirectory(prefix="R2B pkg test ") as tmp:
            root = Path(tmp)
            hosted = make_hosted_tree(root, self.sha, self.repo_root, crlf=True)
            out_zip = root / "Maglev-Windows-Live-Test-R2B-aaaaaaaaa.zip"
            ns = type("Args", (), {
                "repo_root": str(self.repo_root),
                "hosted_dir": str(hosted),
                "sha": self.sha,
                "out_zip": str(out_zip),
                "staging_dir": None,
                "python_zip": None,
                "overwrite": False,
            })()
            rc = MOD.build_package(ns)
            self.assertEqual(rc, 0)
            self.assertTrue(out_zip.is_file())
            self.assertTrue(Path(str(out_zip) + ".sha256").is_file())
            with zipfile.ZipFile(out_zip) as z:
                names = set(z.namelist())
                prefix = out_zip.stem + "/"
                self.assertIn(prefix + "START-TEST.cmd", names)
                self.assertIn(prefix + "fixtures/valid-stored-deflate.zip", names)
                self.assertIn(prefix + "fixtures/large-513.torrent", names)
                self.assertIn(prefix + "fixtures/corrupt-crc.zip", names)
                self.assertIn(prefix + "fixtures/encrypted.zip", names)
                self.assertIn(prefix + "fixtures/traversal.zip", names)


if __name__ == "__main__":
    unittest.main()
