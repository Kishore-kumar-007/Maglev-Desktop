#!/usr/bin/env python3
"""Exercise run selection without credentials or a remote workflow."""
import sys
import subprocess
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
import ci


class ReadOnly(unittest.TestCase):
    def setUp(self):
        sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
        self.run_data = dict(id=2, head_sha=sha, path=ci.WORKFLOW, event="push", head_branch="desktop-dev",
                             run_attempt=2, status="completed", conclusion="failure", html_url="fixture")
        self.name = f"desktop-report-x86_64-pc-windows-msvc-{sha}-2"

    def invoke(self, action, *answers):
        with patch.object(sys, "argv", ["ci.py", action, "2"]), patch.object(ci, "api", side_effect=answers), \
                patch.object(ci, "gh") as gh, patch("shutil.which", return_value=True), patch("time.sleep"):
            ci.main()
            return gh

    def test_run(self):
        r = self.run_data
        self.invoke("list", {"workflow_runs": [r]})
        self.invoke("sha", r)
        self.invoke("watch", dict(r, status="queued", conclusion=None), dict(r, conclusion="success"))
        self.assertIn("--log-failed", self.invoke("failed", r).call_args.args)
        for invalid in (dict(r, head_sha="other"), dict(r, path="android")):
            with self.assertRaises(SystemExit):
                self.invoke("sha", invalid)

    def test_only_current_artifact(self):
        with self.assertRaises(SystemExit):
            self.invoke("download", self.run_data, {"artifacts": []})
        with ci.tempfile.TemporaryDirectory() as d, patch("tempfile.mkdtemp", return_value=d):
            artifacts = [dict(name=n, expired=False) for n in (self.name, self.name[:-1]+"1", "../outside")]
            gh = self.invoke("download", self.run_data, {"artifacts": artifacts})
            self.assertEqual(gh.call_count, 2)
            self.assertIn(self.name, gh.call_args.args)


if __name__ == "__main__":
    unittest.main()
