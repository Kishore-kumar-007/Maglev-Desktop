# desktop-dev · MD-065 local Linux checkpoint · writer released

Local application 53d0c1c57, plus docs and reusable scripts/desktop/archive-smoke.sh. Run scripts/desktop/workspace.sh to obtain the final receipt HEAD. Published 74611ebb0 unchanged. External source checkpoints checkpoint-dad32d3d3 and checkpoint-ffe24fb5b independently verified. Check for the final checkpoint named after HEAD before starting. No remote authorization.

Linux release checks in QA.md passed, including real delayed package activation, crash recovery and byte comparisons. ZIP, TAR, TGZ and TAR.GZ. One worker. No password entry, multipart assembly, 7z, XZ or scheduler. Forced termination leaves private staging for review. D-004, D-005, D-006, D-008 and D-009 remain open. Windows physical testing deferred. Keep R1/R2/R2B unchanged and Windows browsing disabled by default.

Next MD-066. Read ARCHIVES.md. Start in desktop/engine/archives.rs with deterministic recovery tests for corrupt and oversized archives.json, inaccessible storage and interrupted promotion into an existing folder. Fail closed on uncertain history and preserve all source and unrelated files. Use two Cargo jobs. Verify the GUI workflow in Xvfb and checkpoint externally.
