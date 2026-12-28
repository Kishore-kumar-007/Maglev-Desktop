#!/usr/bin/env python3
"""Exercise only disposable repositories and storage."""
import contextlib
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
import backup as b


class Recovery(unittest.TestCase):
    def test_roundtrip(self):
        with tempfile.TemporaryDirectory(prefix="maglev test ") as tmp, contextlib.chdir(tmp):
            repo = Path.cwd()
            git = lambda *args: b.output("git", *args)
            git("init", "-q")
            git("config", "user.name", "Fixture")
            git("config", "user.email", "fixture@example.invalid")
            docs = Path("docs/desktop")
            docs.mkdir(parents=True)
            for name in ("QA.md", "CHANGELOG.md"):
                (docs / name).write_text(name)
            git("add", "docs")
            git("commit", "-qm", "baseline")
            git("commit", "--allow-empty", "-qm", "second")
            commit = git("rev-parse", "HEAD")
            git("tag", "-a", "desktop-v0.0.0", "-m", "fixture")
            b.audit(commit)
            disk = repo / "unmounted" / "Backup space"
            disk.mkdir(parents=True)
            git("config", "maglev.backupDir", str(disk))
            git("config", "maglev.backupUUID", "fixture")
            with self.assertRaisesRegex(ValueError, "missing external"):
                b.destination()
            self.assertFalse(list(disk.iterdir()))
            Path("link").symlink_to(disk)
            git("config", "maglev.backupDir", str(repo / "link"))
            with self.assertRaisesRegex(ValueError, "unsafe backup"):
                b.destination()
            build = repo / "example build.zip"
            build.write_text("fixture")
            label = "checkpoint-test"
            with contextlib.chdir(disk):
                with self.assertRaises(ValueError):
                    b.create(repo, "../escape", [], commit)
                with patch("backup.shutil.disk_usage") as usage:
                    usage.return_value.free = 1
                    with self.assertRaisesRegex(ValueError, "low space"):
                        b.create(repo, label, [], commit)
                b.create(repo, label, [], commit)
                folder = Path(label)
                print("Expected fixture HEAD", commit, flush=True)
                self.assertEqual(b.verify(folder), commit)
                with self.assertRaisesRegex(ValueError, "already exists"):
                    b.create(repo, label, [], commit)
                with patch("tempfile.tempdir", str(repo)):
                    self.assertEqual(b.verify(folder, keep=True), commit)
                    recovered, = repo.glob("maglev-recovery-*")
                    self.assertEqual(git("-C", str(recovered), "rev-parse", "HEAD"), commit)
                (folder / "source.tar").write_bytes(b"corrupt")
                with self.assertRaisesRegex(ValueError, "checksum"):
                    b.verify(folder)
                (folder / "SHA256SUMS").write_text(b.checksums(folder))
                with self.assertRaisesRegex(ValueError, "source mismatch"):
                    b.verify(folder)
                build = build.rename(repo / "fixture.zip")
                b.create(repo, "desktop-v0.0.0", [build], commit)
                self.assertEqual(Path("desktop-v0.0.0/build-fixture.zip").read_text(), "fixture")
            self.assertEqual(git("rev-parse", "HEAD"), commit)
            Path(".env").write_text("dummy")
            git("add", ".env")
            git("commit", "-qm", "forbidden history")
            with self.assertRaisesRegex(ValueError, "sensitive"):
                b.audit("HEAD")


if __name__ == "__main__":
    unittest.main()
