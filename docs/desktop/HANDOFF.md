# Current handoff

Shared desktop-dev tracks origin/desktop-dev. MD-018 passed on 3ae4169d2, run 52325358978. One corrective push used. Local documentation follows the tested code. Earlier receipts identify private history. Do not merge or publish legacy branches or tags. Local hooks and the private ID map live under .git.

MD-024 complete. External checkpoint-49ffb3d79 restored 49ffb3d79a463adaac3094f1d46e5878c9c19251. Only this documentation receipt follows it. No approved builds. Codex released the checkout.

Next run scripts/desktop/workspace.sh then scripts/desktop/ci.py sha 52325358978 --commit 3ae4169d2 from Arch. Review D-004 before targeting exFAT/FAT32. Physical multi-drive, Windows 10 hardware and power loss remain pending. No more pushes, CLI or GUI work without new authorization.

Codex MD-008 active on desktop-dev from e8b118949. Build foreground Rust CLI via core Cargo manifest, verify HTTP restart with local process tests. No pushes.

MD-008a files desktop/engine/mod.rs, desktop/cli/main.rs, native/maglev-core manifest and HTTP driver. Build with cargo build --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --bin maglev. First build E0382 in rendering corrected. MD-008b next implement and run python3 scripts/desktop/test-cli.py native/maglev-core/target/debug/maglev against loopback.

f65a1c221 compiled. scripts/desktop/test-cli.py passed on Linux, resumed at byte 720896. Next add CI binary checks and review state ownership. MD-008b active.
CLI retry and abrupt termination tests passed. Next validate workflow packaging, finish Linux regression and checkpoint. Native executable CI requires separate push approval.

Packaging step scripts/desktop/package-cli.sh builds the locked release binary and runs the same process suite. Output desktop-package is ignored. Verify SHA256SUMS before use. No CLI tag until both hosted jobs pass.
