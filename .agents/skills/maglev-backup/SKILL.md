---
name: maglev-backup
description: Create or independently verify a local Maglev Desktop checkpoint on Linux.
---

Read docs/desktop/RELEASE.md. Before creation require a clean reviewed commit, verified external mount configuration and passing `scripts/desktop/test-backup.py`. From the root run `scripts/desktop/backup.py create "$id"` with approved builds per RELEASE.md, then `scripts/desktop/backup.py verify "$folder"`. Use `restore "$folder"` on the same script for retained isolated recovery. Record ID, expected and recovered SHA, integrity result and missing builds in QA and HANDOFF. On failure record pending status. Never substitute local storage or overwrite a checkpoint.
