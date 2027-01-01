# MD-073 · Codex writing desktop-dev · scoped pause, resume and stop. Verify manual and seeding isolation, loopback and Xvfb.

# MD-072 · Codex writing desktop-dev · fresh replacement, separate destination, integrity checks and GUI verification.

# MD-071 · Codex writing desktop-dev · mixed selection and guarded cleanup, model and Xvfb tests

External checkpoint-93fcf1be8 independently verified at 93fcf1be86ec6a667964db2dc9921e0ec592d2e0 (source only).

# MD-069 / MD-070 · Codex writing desktop-dev · through fa9b8663e

Queue, toolbar and LinkGrabber implemented. See QUEUE.md and QA.md. Next verify release layout in Xvfb and full regressions, then review remaining queue operations before MD-068. No remote writes.

# MD-069 · Codex writing desktop-dev · queue gates, batch controls, verify loopback, GUI, recovery.
Ten-job HTTP queue test passed. MD-070 next, validate mixed LinkGrabber promotion and release GUI.

# desktop-dev · MD-066 local Linux verified · writer released

Resumed from `77fb35bb3` (verified `checkpoint-77fb35bb3`). Published `origin/desktop-dev` remains `74611ebb0` (no pushes, releases, or milestone tags). Run `scripts/desktop/workspace.sh` to see the exact local MD-066 commit SHA and verify the matching external checkpoint on the backup volume.

Completed locally:
- **MD-066:** Fail-closed `archives.json` recovery (corrupt/oversized/symlink/dir/key-mismatch/message bounds), persist error propagation & rollback, `staging_dir` ownership retention without auto-delete, `promote_no_replace` link-cleanup fix, `tar_stream` checked offset/padding math, GUI `extraction_error` alert in `Inspector → Extraction`, 5 new deterministic recovery tests, local `desktop-ci.yml` check expansion, encrypted-ZIP evaluation in [ARCHIVES.md](ARCHIVES.md) (deferred offline).
- **MD-067 foundation:** bounded `validate_multipart_set()` + unit test (decoding pending).
- **MD-068 spec:** [SCHEDULER.md](SCHEDULER.md) contract (in-process only, no daemon/power ops).
- **Verified (Linux, `-j 2`):** `archives::`+`catalog::` `23/23`, `check.sh` (`1,275/1,275` core, `1,324/1,324` `desktop-cli`), Android check exit `0`, CLI `5/5`, `browser::` `17/17`, `model.test.mjs` `9/9`, Vite/TS build, release GUI + `scripts/desktop/archive-smoke.sh` (`202` exact files, `2` stable receipts, `shutdown 109 ms`), `test-backup.py`.

Open: `D-004`, `D-005`, `D-006`, `D-008`, `D-009` (physical Windows 10 testing deferred; R1/R2/R2B untouched; Windows browsing disabled by default).

Next: implement MD-068 pure-Rust scheduler evaluator + unit tests (or fetch/audit `zip` or `sevenz-rust2` once network/dependency approval is given for encrypted ZIP / MD-067 decoding), then verify via `check.sh`, `archive-smoke.sh`, and external checkpoint.
