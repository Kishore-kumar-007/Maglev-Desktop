# Verification record

Run from the repository root. Inspect manifests first. If no appropriate lockfile exists, document the issue before changing dependency resolution.

```sh
rustc -Vv
cargo -V
cargo check --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features
cargo test --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features
```

| Check | Result | Evidence to retain |
|---|---|---|
| Linux core | Foundation parallel failure corrected, see MD-016 | Commit, toolchain, exit status and test counts |
| Native Windows core | Passed on hosted Server 2025, see MD-018 | Windows version, target, build and test results |
| Backup recovery | Passed | Restored commit, integrity checks and destination type |
| AG takeover | Passed | Fixture test-backup.py exit 0; fixture HEAD matches restored SHAs; shared HEAD unchanged (a51581135) |

Cross-compilation alone cannot verify Windows runtime behavior. Record fixture results separately from real external-drive results.

For Phase 1 use a deterministic local HTTP fixture with known bytes. Test range support, ignored Range, changed ETag, disconnect, restart, duplicate names and insufficient space. Assert exact size and SHA-256. Verify partial bytes were actually reused for a valid resume and never appended to a full response.

## Phase 0 evidence · 2026-12-28

MD-001 main and origin/main matched 7148be44ba77cec3b0fb4d9a60d6e3652b7a110d with 53 GiB free. Confirmed prepared AGENTS.md and ignored desktop docs. MD-002 remote identity and source inspection passed. See UPSTREAM and ARCHITECTURE.

### Linux passes

MD-003 on Arch x86_64, rustc and Cargo 1.100.1. The host run started at 884103130 with the wrapper later committed in bd67dfcef. The core matches the original base throughout. Locked two-job check exited 0 with five library warnings (explicit, held, ProbeFail visibility and two unused functions) and unused dependency jni. Bash syntax passed.

At 82a32f027 the isolated test passed (1 passed, 1259 filtered). The serialized suite exited 0 with 1260 passed, 0 failed, 0 ignored in 212.52 seconds and zero doctests. Reproduce from a populated cache.

```sh
cargo test --offline --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --lib boost_torrent::tests::a_mobile_peer_is_never_uploaded_to -- --exact
cargo test --offline --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features -- --test-threads=1
```

### Failures and pending checks

Both initial sandbox Cargo commands failed before compilation (101, crates.io DNS fetching adblock). Host retry resolved dependencies. Default parallel test and offline repeat each exited 101 with 1259 passed, 1 failed and 0 ignored. See [D-001](BUGS.md). No compiler errors on Linux.

MD-004 PowerShell initially could not initialize its sandbox cache. Host pwsh parsed scripts/desktop/check.ps1 and correctly refused Linux (exit 1). From native Windows with Rust MSVC and C++ build tools run `powershell -NoProfile -File scripts/desktop/check.ps1` and record OS, host, both exits and totals. No Windows runner here.

Upstream sample at f393b70d6 with Node 26.15.1, `npm run check -- --area engine --no-models --jobs 1 --quiet` exited 1. 26 passed, 0 skipped, 3 failed. Direct reproduction confirmed missing node_modules TypeScript, React (test-lists) and Google font files (test-engine-context). No Android dependency install, full app suite, models or remote CI run. Scope diff against 7148be44b leaves native, modules, app and workflows unchanged.

### Recovery and workflow passes

MD-005 scripts/desktop/test-backup.py passed with fixture HEAD 37dc1f457abdec5567fc2ea448eecd755437fde7 including retained bare restore, fsck, archive regeneration, annotated fixture tag and build inclusion. Rejected missing mount, symlink, low space, unsafe ID, duplicate, forbidden path, corruption and recomputed checksums over wrong source. Host mount UUID confirmed locally. External checkpoint-f393b70d6 (81 MiB) restored f393b70d61d49bb21a142dc7ef506f35a873b900 in isolation. Bundle verification, fsck, source and document comparison and sha256sum -c passed. No approved builds.

MD-006 four SKILL.md files passed quick_validate.py. scripts/desktop/workspace.sh passed. Direct fallback commands in START.md. See MD-007 and MD-009 for independent use and discovery limitations.

MD-007 Antigravity independently resumed on feature/desktop-foundation at a51581135a2a6789d170c7e9d93c9bcaf6bc4dfa (clean working tree, no staged or unstaged diffs) and ran `python3 scripts/desktop/test-backup.py` (exit 0, `Ran 1 test in 0.458s`, `OK`). Printed `Expected fixture HEAD 96a013ee76b1c87a2c0783cba5244e0f1f018d0c` matched every verified/restored SHA (`checkpoint-test` staging, verify, retained bare restore, and `desktop-v0.0.0`). Shared `HEAD` remained `a51581135a2a6789d170c7e9d93c9bcaf6bc4dfa`. Disposable temp fixture only; no external-drive write, push, release, or Phase 1 work performed.

MD-009 reviewed Antigravity's three changes at a51581135 and repeated the fixture successfully (1eb9a7850a4fecb6d23d9e9c9832e365c9093aab). Four skills readable directly. This parent workspace did not auto-list them. Antigravity confirmed direct commands only. CI and Pages pushes filter branches, Android release pushes require v*. Both desktop-v tags stay local.
MD-009 desktop-v0.0.1-alpha backed up and independently restored 5b04f25bac1af49758ab0b6e27a7bf327d91e6b9 from HDD. No builds.

## Phase 0.5 evidence · 2026-12-28

MD-010 at 6ae247237 isolated test passed, default suite 1259/1260. Temporary diagnostics showed installs 91 then 92 and relay runtime 92, concurrent engine session changes, zero live relay tickets and a second byte-count failure. Removed diagnostics.

After the test-only engine.rs guard, both parallel runs passed D-001. First 1260/1260, second 1259/1260 due to a different startup assertion (D-002).

MD-015 npm 12.2.3 with lockfile v3, npm ci --ignore-scripts --no-audit --no-fund --prefer-offline restored 588 packages after sandbox DNS failure. Original engine check now 28 passed, one partial skip (CI-built Android .so), zero failures. TypeScript, React and fonts resolved without Gradle or Android SDK installation.

MD-017 focused cargo test --lib -- a_foreign_file_holds_the_torrent a_mobile_peer_is_never_uploaded_to passed 2/2.

MD-011 Arch host lacks rustup, MinGW GCC and Windows rust-std. After fetching target crates, `cargo check --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --target x86_64-pc-windows-gnu --tests` exited 101 (windows-link E0463 missing core). No Windows source compilation reached. Linux targeted storage run passed 26/26, including new positional and copy collision regressions. Unix mode-bit and symlink fixtures are Unix-only.

### Windows verification

Superseded by [hosted CI](CI.md). See MD-018 below for MSVC results. No separate Windows development tree. Windows 10 hardware and multiple physical disks remain separate manual coverage.

### Dependency checks

MD-012 cargo tree --locked --offline --manifest-path native/maglev-core/Cargo.toml --no-default-features previously included jni 0.21.1, jni-sys, combine and cesu8. All absent after optional gating. Default tree retains jni 0.21.1. Both locked Linux checks exit 0 with five existing warnings. No Android ABI build.

### HTTP and integrity

MD-013 targeted Linux tests passed 4/4 including real four-part loopback file comparison, paused record restore, HTTP-only configuration and reserved filename coverage. MD-014 source trace and acceptance design only. The expected digest option still returns Unsupported.

### MD-016 · Final regression at 1072aaf25

Linux rustc 1.100.1. scripts/desktop/check.sh with cached crates passed locked check and 1263 parallel tests. Baseline 1260 plus offset reads/writes, copy collision and session-free HTTP setup. No ignored Linux tests. Additional Windows-only volume and lock tests await MD-018. The disposable recovery fixture passed (c41d33dac9757813df7819d08afbf01167e62a4b). git diff --check and rustfmt --edition 2021 --check native/maglev-core/src/platform.rs passed. Whole-core cargo fmt --check failed with differences across 95 files, starting in untouched activity.rs. No bulk reformat.

Second parallel run also 1263/1263. Default locked check passed. GNU Windows retry still E0463. npm run check -- --area engine,downloads --no-models --jobs 1 --quiet passed 53, one partial skip (Android .so absent), zero failed. No remote CI, APK, Android device or native Windows test.

Clippy --tests --no-deps (locked, two jobs, no defaults) exited 0 with 70 warnings. The separate upstream nonblocking library command with -- -D warnings exited 101 with 34 diagnostics starting at engine/add.rs:391 (unused explicit). Compared reported source locations with git diff -U0 desktop-v0.0.1-alpha. None on added lines. These remain open.

Final --test-threads=1 run passed 1263/1263 in 211.39 seconds. Both parallel runs passed in 46.96 and 46.81 seconds respectively. No changes to vendors, workflows, Android modules or npm lockfile. Internal tag is for Linux-tested engine source only.

MD-016 receipt. HDD desktop-v0.0.2-alpha independently recovered 1eec6abfb59ca3034606239b0e35f5e7af8bf2ad matching the annotated tag. The foundation and engine versions each passed bundle verification, isolated bare restore, fsck, archive and docs comparison and sha256sum -c. Both manifests explicitly record no approved builds. This post-backup receipt is outside the tag.

### MD-020 · Independent Antigravity verification of desktop-v0.0.2-alpha

Resumed on feature/desktop-engine-stabilization at 40d5f81ddac49c2777fd3885a145c71d5a07939d (clean working tree, no staged or unstaged diffs). On Linux with the configured external HDD mounted (`maglev.backupDir`), ran `git rev-parse 'desktop-v0.0.2-alpha^{commit}'` (exit 0, `1eec6abfb59ca3034606239b0e35f5e7af8bf2ad`) and `scripts/desktop/backup.py verify "$(git config --local --get maglev.backupDir)/desktop-v0.0.2-alpha"` (exit 0; checksums, manifest inventory, `history.bundle is okay`, `git fsck --full` over 52502 objects, `source.tar` digest, and `QA.md`/`CHANGELOG.md` comparison all passed; printed `Verified desktop-v0.0.2-alpha 1eec6abfb59ca3034606239b0e35f5e7af8bf2ad`). Restored SHA matched both the annotated tag commit and expected SHA `1eec6abfb59ca3034606239b0e35f5e7af8bf2ad` (distinct from post-backup receipt `HEAD` `40d5f81ddac49c2777fd3885a145c71d5a07939d`, which remained unchanged). All existing backups and source files preserved; no MD-008, Rust edits, pushes, or releases.

## MD-021 and MD-022

Workflow passed actionlint 1.7.12. Linux storage, name, four-part HTTP and recovery subset passed 6/6. New timestamp and collision fixture included. Hosted Linux and Windows unrun. Authenticated gh 2.108.0 returned no desktop-dev runs. Two local mock tests passed including wrong SHA, workflow, failed logs and artifact selection. Live logs, watch and downloads await first run. maglev-ci passed quick_validate.py.
MD-019 TLC Checksum.cfg passed 22 states with Java 21. Model covers bounded cancellation, retry, crash and mismatch. Runtime tests pending.

MD-019 first locked Linux check passed. Initial fixture compile failed E0277 (RustCrypto output lacks LowerHex). Replaced dynamic formatting with independent Python hashlib fixture. Targeted checksum filter passed 7/7 including interrupted verification, collision, resumed corruption and complete 416. Further local resume coverage pending.

A pre-write guard initially compiled in the probe instead of transfer (E0599/E0069). Moved it to transfer setup. Final targeted Linux checksum filter passed 8/8 including pause across manager restart without credentials, collision retry, replaced part and independent known SHA-256. Seven new tests plus the original machine mismatch test. rustfmt --edition 2021 --check on platform.rs and driver/checksum.rs passed.

## MD-023 · Local validation of 2f68f2794

Arch Linux rustc 1.100.1, scripts/desktop/check.sh with cached crates, two jobs, no defaults. Locked check and tests exited 0. Parallel suite passed 1271 in 47.06 s with zero failed and zero ignored. Original 1260 plus three MD-016 additions, one timestamp and collision fixture and seven checksum tests. Zero doc tests. Default locked check passed separately. No Actions execution or native Windows results. CI will select the repository pin 1.100.0.

actionlint 1.7.12, bash -n, two ci.py mocks, targeted rustfmt and git diff --check passed. The disposable backup exercise recovered 5394b7ae6a5dde533103fd06427db74a3d74c273. Report retrieval from GitHub still requires an approved push.

Locked no-default Clippy --tests --no-deps exited 0 with 70 warnings (same count as MD-016). The no-default Linux graph includes sha2 0.11.0 and same-file 1.0.6 with no JNI. npm run check -- --area engine,downloads --no-models --jobs 1 --quiet passed 54/54. Sandbox Java detection failed. Host Java 21 rerun of link-downloads/Checksum.cfg passed 22 states. No Android binaries built or device checks performed.

MD-023 HDD receipt. checkpoint-db0e8f511 create and separate verify both exited 0. Restored db0e8f5112b2b63599eb757d376cca8ce42959e4 matched audited HEAD. SHA256SUMS, inventory, Git bundle, isolated bare fsck, regenerated source archive and QA/changelog comparison passed. No approved builds. Only the subsequent documentation receipt is outside the checkpoint.

## MD-024 and MD-018

Published sanitized desktop-dev at 8af70b6763d7b7c01be85c85b6ed6734d107764d. All 24 trees preserved. Reviewed 156 new text blobs and metadata. Authenticated account ID and login used for repository-local noreply identity. Private ancestry push guard rejected the original tip. First run [52323554367](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52323554367) matched the published SHA.

Attempt 1 on both hosts used rustc 1.100.0. Ubuntu 24.04.5 x86_64-unknown-linux-gnu checked successfully and passed 1270 with one failure. Windows Server 2025 Datacenter 10.0.26100 x86_64-pc-windows-msvc checked successfully and passed 1223 with 33 failures. Both had zero ignored. Retrieved both reports and job logs. All four Windows platform tests passed. Both lacked MAGLEV_FILTER_RESOURCES. Windows failures also included rejected drive paths, Unix-only absolute fixtures, unescaped JSON, CRLF parsing and sampling outstanding requests before the driver received all four refusals. Arch built 203 pinned resources and passed the previously failing filter test with CI=true.

Corrective push 1 of 5. 3d3629385 builds pinned resources, 31302b3db recognizes native absolute paths, 1f9a9de3a fixes path/JSON/line-ending fixtures, 3ae4169d2 measures retry concurrency after the fifth range request. Arch CI=true passed 1272/1272 including a new path regression. actionlint passed. [52325358978](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52325358978) matched 3ae4169d22f67af675adad56f4c78e5cf90adfe9.

Corrected run 52325358978 attempt 1. Both logs and downloaded reports matched the remote tip and above SHA. Rust 1.100.0, locked no-default check and test exit 0 on both. Zero failed, ignored or filtered. Zero doctests. Ubuntu 24.04.5 LTS x86_64-unknown-linux-gnu passed 1272. Microsoft Windows Server 2025 Datacenter 10.0.26100 x86_64-pc-windows-msvc passed 1257. Name comparison found 17 Linux-only engine, HTTP and takeover cases and two Windows-only platform cases. Windows offset, timestamp/collision, locked partial retry, volume, SHA-256 recovery and filter tests passed. Compiler warnings remain including unused code and private interface visibility. MD-018 complete for hosted execution only. Windows 10 hardware, physical multi-drive, removable media and power-loss testing remain pending.

Disposable recovery fixture passed at 2612ef7586bb0cb4121c5fd87f5b1db2ee0be901. Local Git settings, private mapping and hooks are outside committed backups. Re-establish privacy protections before working from a restore.

MD-024 receipt. External checkpoint-49ffb3d79 create and independent verify exited 0. Both restored 49ffb3d79a463adaac3094f1d46e5878c9c19251. Bundle, isolated fsck, checksums, archive and QA/changelog comparison passed. No approved binaries. Only this receipt and handoff follow the checkpoint.

MD-008a Linux debug executable f65a1c221 passed compiled process acceptance including Ctrl+C, owner exclusion, 720896 previously saved bytes reused, SHA-256, segmented transfers, dropped connection, unknown size, ignored ranges, duplicate filename and wrong digest. Windows executable pending.

MD-008b expanded process acceptance passed after waiting for active transfer writes before unlocking. Retry after HTTP 404 and restart from a committed sidecar after forced process termination both passed. Original cases still passed, including resume at 720896.

Locked Linux no-default --features desktop-cli --lib suite with CI=true and pinned filter resources passed 1272/1272, zero ignored, 47.09s. Workflow actionlint and packaging shell syntax passed. New Windows and hosted Linux executable tests have not run. MD-018 concerns the pre-CLI engine.

At 588585b4d the Linux package script passed with two jobs, release LTO disabled and 16 codegen units locally for memory. All compiled process scenarios passed again, including resume at offset 720896 and forced shutdown recovery. Binary and build.txt checksums passed. Five compiler warnings remain. Backup fixture recovered be4695077023505f90b9c0005ef92830b0c8c43c. No hosted CLI, live HTTPS, physical disk exhaustion or Windows hardware verification.

checkpoint-c93cd83b9 on the external drive passed create and separate verify, including isolated bare restore, fsck, archive and checksum comparison. Recovered c93cd83b9a7d86a4d3a4a215788118af5a16d331. Source and history only. No approved distribution binary. Only the local handoff receipt follows.

### MD-008c · Independent Antigravity local review at 5e78bec4d

Resumed on desktop-dev at `5e78bec4dbc5cb6fec2aef30be8d95b7034b2999` (clean working tree, no staged or unstaged diffs, ahead 8 of local tracking ref `origin/desktop-dev` at `3ae4169d22f67af675adad56f4c78e5cf90adfe9`). Verified `md008-readiness.md` matches all 8 commits and 18 changed files (`724 insertions(+), 15 deletions(-)`), `git diff --check origin/desktop-dev..HEAD` passed, and only `.github/workflows/desktop-ci.yml` triggers on push to `desktop-dev` (no inherited Android push triggers match). Commit metadata uses the noreply identity, local hooks (`pre-commit`, `pre-merge-commit`, `pre-push`) and `push.followtags=false` / `push.default=nothing` are intact, and diff grep found no sensitive paths or secret patterns.

Local `desktop-package/SHA256SUMS` passed (`maglev-linux-x86_64: OK`, `build.txt: OK`, recorded commit `588585b4df622bb01468fa15fdb6d2eb7fb53847`). Independently reran `python3 scripts/desktop/test-cli.py` against both `desktop-package/maglev-linux-x86_64` and `native/maglev-core/target/debug/maglev`: both exited 0 and passed direct, split, ignore, unknown, drop, collision/mismatch, lock/pause/resume at offset `720896` with SHA-256 verification, retry after HTTP 404, and abrupt exit/sidecar recovery. Verified `checkpoint-c93cd83b9` on the configured external HDD (`maglev.backupDir`) via `scripts/desktop/backup.py verify`: exit 0, `history.bundle is okay`, `git fsck --full` (`52716/52716` objects), checksums/archive/docs matched, and restored SHA `c93cd83b9a7d86a4d3a4a215788118af5a16d331` matched `git rev-parse c93cd83b9` (distinct from `HEAD` `5e78bec4dbc5cb6fec2aef30be8d95b7034b2999`, unchanged).

Non-blocking notes: `scripts/desktop/package-cli.sh` calls `python` without `actions/setup-python` in `desktop-ci.yml` (verify availability on both hosted runners) and uses `mkdir desktop-package` (non-idempotent locally); `desktop/cli/main.rs` allows repeated option flags (last wins) and checks lowercase `http://`/`https://` prefix. Live remote `origin/desktop-dev` ref was not queried. No pushes, tags, source edits, or backup writes. Hosted Linux and Windows CLI artifact verification remains pending.
