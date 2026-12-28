# Verification record

Run from the repository root. Inspect manifests first. If no appropriate lockfile exists, document the issue before changing dependency resolution.

```sh
rustc -Vv
cargo -V
cargo check --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features
cargo test --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features
```

| Check | Result | Evidence required |
|---|---|---|
| Linux core | Running | Commit, toolchain, exit status and test counts |
| Native Windows core | Blocked | Windows version, target, build and test results |
| Backup recovery | Passed | Restored commit, integrity checks and destination type |
| AG takeover | Unrun | Independent command, result and updated handoff |

Cross-compilation alone cannot verify Windows runtime behavior. Record fixture results separately from real external-drive results.

For Phase 1 use a deterministic local HTTP fixture with known bytes. Test range support, ignored Range, changed ETag, disconnect, restart, duplicate names and insufficient space. Assert exact size and SHA-256. Verify partial bytes were actually reused for a valid resume and never appended to a full response.
Confirmed main = origin/main at 7148be44ba77cec3b0fb4d9a60d6e3652b7a110d, 53 GiB free. Only prepared AGENTS.md and ignored desktop docs in scope.
MD-002 passed remote identity and source inspection. See UPSTREAM and ARCHITECTURE. Windows unavailable.
MD-003 host retry runs scripts/desktop/check.sh from 884103130 plus the uncommitted wrapper. Engine tree unchanged.

MD-003 both sandbox actions exited 101 on DNS before compilation. Bash syntax passed. MD-004 PowerShell initially could not initialize its sandbox cache. Host pwsh parsed scripts/desktop/check.ps1 and correctly refused Linux (exit 1). From native Windows with Rust MSVC and C++ build tools run `powershell -NoProfile -File scripts/desktop/check.ps1` and record OS, host, both exits and totals. No Windows runner here.

MD-005 scripts/desktop/test-backup.py passed with fixture HEAD 37dc1f457abdec5567fc2ea448eecd755437fde7 including retained bare restore, fsck, archive regeneration, annotated fixture tag and build inclusion. Rejected missing mount, symlink, low space, unsafe ID, duplicate, forbidden path, corruption and recomputed checksums over wrong source. Host mount UUID confirmed locally. External checkpoint-f393b70d6 (81 MiB) restored f393b70d61d49bb21a142dc7ef506f35a873b900 in isolation. Bundle verification, fsck, source and document comparison and sha256sum -c passed. No approved builds.

MD-006 four SKILL.md files passed quick_validate.py. scripts/desktop/workspace.sh passed. Direct fallback commands in START.md. Antigravity discovery and independent use pending MD-007.

Upstream sample at f393b70d6 with Node 26.15.1, `npm run check -- --area engine --no-models --jobs 1 --quiet` exited 1. 26 passed, 0 skipped, 3 failed. Direct reproduction confirmed missing node_modules TypeScript, React (test-lists) and Google font files (test-engine-context). No Android dependency install, full app suite, models or remote CI run. Scope diff against 7148be44b leaves native, modules, app and workflows unchanged.
