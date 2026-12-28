---
name: maglev-test
description: Reproduce the Maglev Rust host baseline or test desktop recovery scripts.
---

With one active build and the tracked core lockfile, run `scripts/desktop/check.sh` on Linux or `powershell -NoProfile -File scripts/desktop/check.ps1` on native Windows from the root. For backup-only changes run `scripts/desktop/test-backup.py` on Linux. Record OS, commit, toolchain, separate exits, counts, first error and untested platforms in docs/desktop/QA.md. Preserve caches and Android defaults.
