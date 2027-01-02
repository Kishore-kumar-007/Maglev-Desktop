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

## MD-008c · Phase 1 qualification at 4d5c843b8 (desktop-v0.1.0-alpha)

Committed local review receipt separately as `1cb3fda9e`. Pre-push fixes landed in `00561dc01` (shared `Desktop::validate_url` using `reqwest::Url::parse`, rejecting non-HTTP(S), missing host, `:///` empty authority, missing `://`, leading whitespace and embedded credentials; rejecting duplicate `--output`, `--connections` and `--sha256` flags; 3 CLI unit tests; extended `test-cli.py`) and `4d5c843b8` (pinned `actions/setup-python@6d4fd22b20465ccc0f7354476588e8df7c9ca0e0 # v7` with Python 3.12, passing `python-path` via `PYTHON`; `package-cli.sh` dirty-tree refusal, symlink guards, staging directory with atomic per-file move preserving unrelated files, `cargo test --release --bin maglev` and Python version in `build.txt`).

Local validation before push: `bash -n`, Python AST syntax, YAML parse, `rustfmt --edition 2021 --check`, `git diff --check`, privacy grep (zero matches), dirty-tree refusal (`exit 1`), debug unit tests (`3/3`), debug `test-cli.py` (all 10 scenarios), and local repeatable `package-cli.sh` (`LTO=false, codegen-units=16`, sentinel `keep.txt` preserved untouched, `build.txt` matched `HEAD=4d5c843b8ecff557abf03923d5a1d6d03a54b02c`, `SHA256SUMS` OK). Note: prior local package metadata `588585b4d` differed from `5e78bec4d` only in `docs/desktop/{CHANGELOG,CLI,HANDOFF,QA,TASKS}.md`. Confirmed live remote `origin/desktop-dev` matched `3ae4169d22f67af675adad56f4c78e5cf90adfe9`, then performed normal fast-forward push `3ae4169d2..4d5c843b8` (no force push, no tags pushed).

### Hosted CI run 52335739921 (attempt 1, exact commit 4d5c843b8ecff557abf03923d5a1d6d03a54b02c)

Run URL: https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52335739921 (conclusion: `success`).

- **Linux (`ubuntu-24.04`, `x86_64-unknown-linux-gnu`, job `161865965878`):** `rustc 1.100.0`, `Python 3.12.16`, `cargo check exit 0`, core tests `1272 passed; 0 failed; 0 ignored` (65.49s, 0 doctests), `cargo test exit 0`, release CLI unit tests `3/3`, all 10 `test-cli.py` scenarios passed (resume at offset `720896`, retry after 404, abrupt kill/sidecar recovery), `SHA256SUMS` OK twice.
  - Artifact: `maglev-linux-x86_64` (`4,851,544` bytes, ELF 64-bit x86-64 pie stripped, SHA-256 `5ca0e488640c535d7b8c35da0ae34c3496c520738d963c3b5245d1dc0b2e66be`). Local `build.txt` SHA-256 `79bbbc23824c10ab26db8fede5ebb4085a44aac5d1a8925acecfb2bdfd6d82fd`.
- **Windows (`windows-2025`, `x86_64-pc-windows-msvc`, job `161865965481`):** `rustc 1.100.0`, `Python 3.12.10`, `cargo check exit 0`, core tests `1257 passed; 0 failed; 0 ignored` (103.50s, 0 doctests), `cargo test exit 0`, release CLI unit tests `3/3`, all 10 `test-cli.py` scenarios passed (including `p\n` pause and resume at offset `720896`, retry after 404, abrupt kill/sidecar recovery), `SHA256SUMS` OK twice.
  - Artifact: `maglev-windows-x86_64.exe` (`5,016,576` bytes, PE32+ x86-64 console, SHA-256 `d10c7a627a1c6436f6691774bf0b02db31b301374778f59baf1d6544b2ca42db`). Local `build.txt` SHA-256 `c22e0a8d1f7b7cfe0bb45128867af5562eee8667b2f5155c6ee30f1dc7e6c622`.
  - Distinction: hosted Windows Server 2025 passed; local Windows execution was not run; physical Windows 10, multi-drive, power loss, and disk exhaustion remain pending.

Artifacts downloaded to gitignored `desktop-package/hosted-4d5c843b8/{linux,windows,reports}`. Verified `SHA256SUMS`, `file` headers, `build.txt` commit match (`4d5c843b8ecff557abf03923d5a1d6d03a54b02c`), and locally executed hosted `maglev-linux-x86_64 --version`, `--help`, and `python3 scripts/desktop/test-cli.py` (exit 0, all 10 scenarios passed, resume at `720896`).

### Live HTTPS smoke tests (hosted Linux binary, isolated temp dir, ~39.5 MB total)

1. `ripgrep-16.0.0-x86_64-unknown-linux-musl.tar.gz.sha256` (114 B): redirect, TLS, and filename resolution passed.
2. `ripgrep-16.0.0-x86_64-unknown-linux-musl.tar.gz` (`2,230,229` B, expected `54268ab4643c00a290a29b0086066d64b3f56236dd805ec64629a86f9bd29fd0`): `maglev` 1-conn (`25.13s`, `SHA-256 verified`, speed/ETA reported), `maglev` 4-conn (`14.32s`, `SHA-256 verified`, stayed at `1 active` early on this small file), `curl -fsSL` (`8.21s`, `http=200`, `redirects=1`, `272,200 B/s`). All three outputs byte-for-byte identical; no performance superiority claimed from a single sample (`curl` was faster here).
3. `jq-linux-amd64` (`2,267,912` B, `jq-1.8.2`, expected `b1c22172dd303f3be49e935aa56aa48a8b7a46e0bc838b4997d3bb451495870f`): `maglev` 4-conn (`17.09s`, extensionless filename preserved, `SHA-256 verified`).
4. `gh_2.108.0_linux_amd64.tar.gz` (`15,257,291` B, expected `09e70fd99387e52be0194131aafbac111d3404970ccc0a936f77654bba5f691e`, `HTTP/2 302` → `206`, `etag: "0x8DF5BBDE833D48E"`, `accept-ranges: bytes`): first pause test hit `SIGINT` before committed progress (`0` bytes saved, `rc=130`, resumed cleanly with `4 active`, `SHA-256 verified`); targeted second test paused after committed progress at `2,103,754/15,257,291` (`13.8%`, `rc=130`, `591,621 B/s`, `4 active`, `ETA 22s`), resumed from a fresh process starting at `2,103,754` (`13.8%`, `4 active`, `326,501` → `474,215 B/s`, `ETA 40s` → `27s`), and finished `SHA-256 verified`.

### Milestone tag and external backup receipt (desktop-v0.1.0-alpha)

Created local annotated tag `desktop-v0.1.0-alpha` at exact verified source commit `4d5c843b8ecff557abf03923d5a1d6d03a54b02c` (not pushed; no GitHub Release). Created and independently verified external HDD backup `desktop-v0.1.0-alpha` (88 MiB, `missing: []`, existing backups untouched) containing `history.bundle`, `source.tar`, `QA.md`, `CHANGELOG.md`, `manifest.json`, `SHA256SUMS`, `build-maglev-windows-x86_64.exe`, `build-maglev-linux-x86_64-desktop-v0.1.0-alpha.tar.gz` (preserving `+x`, Linux `build.txt`, `SHA256SUMS`), `build-maglev-windows-x86_64-desktop-v0.1.0-alpha-meta.zip`, and `build-desktop-v0.1.0-alpha-ci-evidence.zip`. `backup.py verify` passed (`history.bundle is okay`, `git fsck --full` over `52,751` objects, `source.tar` and doc comparisons, restored `4d5c843b8ecff557abf03923d5a1d6d03a54b02c`). All 9 `SHA256SUMS` entries passed; extracted `maglev-linux-x86_64` passed checksums and `--version`; `build-maglev-windows-x86_64.exe` matched hosted SHA-256.

Open limitations retained: `D-004` (`MD-025`) exFAT/FAT32 checked downloads, physical Windows 10 testing, physical multi-drive transfers, real power-loss testing, and physical disk exhaustion testing. This post-backup receipt and Phase 2 GUI assessment (`docs/desktop/GUI.md`) sit after the `desktop-v0.1.0-alpha` tag.

## Phase 2A evidence · 2026-12-28 (MD-026, MD-027, MD-028; local, unpushed, untagged)

Baseline before refactor: branch `desktop-dev`, `HEAD` `8deec6eab` (ahead 1 of `origin/desktop-dev` / local tag `desktop-v0.1.0-alpha` at `4d5c843b8`). Pre-refactor external HDD backup `checkpoint-8deec6eab` created and verified (`scripts/desktop/backup.py verify` exit 0, `fsck` `52,759` objects, restored `8deec6eabf0b8c2f1a982e43cf94592ee16cb47e`). All prior backups untouched.

### User-reported CLI fixes (MD-026)

- **Duplicate completion line:** `desktop/cli/main.rs` previously emitted `msg` to stderr with a newline on TTY and again to stdout. Fixed via `clear_tty_line` (`\r\x1b[2K`, no newline) before printing once to stdout. Verified on a real Unix `pty.openpty()` session and redirected output in `scripts/desktop/test-cli.py`.
- **Empty failure reason (`reason -`):** `terminal_error_message` and `run_foreground` no longer print `paused_by` on `error`/`needs_link` terminal states. Verified on `NOT_A_FILE` and `CHECKSUM` errors.
- **Pause byte mismatch (`243683` vs `707795`):** `driver.rs` `write_record_sidecar` saved `live.parts.snapshot()` to `.maglev-dl.json` without updating `rec.held`. Updated `write_record_sidecar(rec: &mut DlRecord, live: &Live)` to sync `rec.held = sc.held()` on successful split flushes, and `Desktop::pause`/`pause_all`/`shutdown` sync sidecars after draining each job's `turn.lock()`. Verified with 4-connection split `pause.bin` (`6,553,600` bytes exact match across pause stdout JSON, `list --json`, and `info --json`).
- **Human-readable SI formatting:** Added `desktop/engine/format.rs` (`B`, `KB`, `MB`, `GB`, `TB`, decimal SI `1 KB = 1,000 B`, speed, ETA, elapsed, %) with 2 unit tests; `--json` retains exact raw integer counts.
- **Unsupported media links:** `driver/transfer.rs` maps both `ProbeFail::Html` and `ProbeFail::Playlist` to `NOT_A_FILE`; CLI now explains direct HTTP(S) downloads only for webpages and streaming playlists (mentioning `yt-dlp` is not included).

### Multi-download engine, queue, events, and CLI (MD-027, MD-028)

- Minimal core additions (`native/maglev-core/src/http_dl/driver*`): `DlRecord.priority` (`#[serde(default)]`, default `0`), `DownloadOptions.priority`, `Downloads` optional `ConnBudget` (`None` on Android; `set_conn_budget` gated under `#[cfg(feature = "desktop-cli")]` to avoid non-desktop dead-code warnings), `Live.reserved_conns`, and `(-priority, added_at, id)` sorting in `dispatch.rs`/`govern.rs` with per-host `continue` so other hosts proceed.
- `desktop/engine/{mod,events,format,tests}.rs`: multi-download `Desktop` adapter with defaults `3` active, `4` conns/job, `12` global, `12` per host; independent per-job `pause`, `resume`, `retry`, `cancel(id, delete_files)`, `remove_completed`, `set_priority`, `pause_all`, `resume_all`, graceful idempotent `shutdown()`, and bounded `EventSubscription` (`mpsc` with `missed` counter + `watch` snapshot, 200 ms default progress throttle).
- `desktop/cli/main.rs` (`maglev 0.1.1-alpha`): added `batch`, `queue`, `pause`, `pause-all`, `resume-all`, `cancel [--delete-files]`, `remove`, `--paused`, `--priority`, `--max-active`, `--max-global-conns`, `--max-per-host`, and `--json`. No daemon, no fake cross-process control, no Tauri/React/Vite/frontend dependencies.

### Test results (Arch Linux, rustc 1.100.1, Python 3.14, CI=true, 203 pinned filter resources)

- `scripts/desktop/check.sh` (`--no-default-features`, offline, locked, `-j 2`): `cargo check exit 0`, `1272 passed; 0 failed; 0 ignored` (48.32s, 0 doctests), `cargo test exit 0`.
- `cargo test --offline --locked -j 2 --no-default-features --features desktop-cli --lib`: `1281 passed; 0 failed; 0 ignored` (48.55s; 1272 core + 9 `desktop::` tests: 2 format + 7 multi-download integration covering real 3-job overlap, 4th queued, advancement, pause isolation, manual pause persistence, `pause_all`/`resume_all`, priority order, same-name collisions, failure retry, cancel keeping `.part`, `v0.1.0-alpha` JSON compat, bounded lag `missed > 0`, per-host cap `max_overlap == 1`, 3 open/pump/shutdown cycles, non-zero aggregate speed `643,909 B/s`, and graceful shutdown preserving active/queued/failed jobs).
- `cargo test --offline --locked -j 2 --no-default-features --features desktop-cli --bin maglev`: `5 passed; 0 failed; 0 ignored`.
- `cargo check --offline --locked -j 2` (default Android/JNI features): exit `0` (**5 warnings**, identical to pre-Phase-2A baseline after `#[cfg(feature = "desktop-cli")]` on `set_conn_budget`).
- `cargo check --offline --locked -j 2 --no-default-features --features desktop-cli`: exit `0` (**5 warnings**, zero new warnings).
- `CARGO_NET_OFFLINE=true CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 bash scripts/desktop/package-cli.sh` (at commit `8aba6841bbdf8a64914e9115ba512697945d7b10`, `Python 3.14.10`): exit `0`, release CLI unit tests `5/5`, release `scripts/desktop/test-cli.py` passed all scenarios (`6,553,600` B split-pause exact sync, `max_overlap = 4`), `desktop-package/SHA256SUMS` OK (`maglev-linux-x86_64`, `build.txt`).
- `python3 scripts/desktop/test-cli.py native/maglev-core/target/debug/maglev`: exit `0` (syntax/URL/duplicate flags, uppercase scheme, real PTY single-completion, `page` and `playlist.m3u8` `NOT_A_FILE`, direct/split/ignore/unknown/drop, collision/mismatch/`cancel` keeping `.part`, lock rejection, split 4-conn pause exact `6,553,600` B match + resume + SHA-256, retry after 404, abrupt kill + sidecar recovery, concurrent 4-URL `batch` with `--max-active 3` (`max_overlap = 4`), manual pause isolation, `pause-all`/`resume-all`, abrupt kill during concurrent `batch` + `queue` recovery, `remove` keeping file, `cancel --delete-files`).
- Real hosted `v0.1.0-alpha` (`desktop-package/hosted-4d5c843b8/linux/maglev-linux-x86_64`) → Phase 2A debug `maglev` resume test: `v0.1.0-alpha` wrote store without `priority`, interrupted via `SIGINT`, Phase 2A loaded `priority = 0`, `state = paused`, reused `4,194,304` B (`Range: bytes=4194304-...`), and finished SHA-256 verified.
- `rustfmt --edition 2021 --check` on all 5 `desktop/` `.rs` files, `bash -n scripts/desktop/package-cli.sh`, `py_compile scripts/desktop/test-cli.py`, `git diff --check`, and privacy scans: all clean.

### Local runtime measurements (Ryzen 3 7320U, 8 GB RAM, Arch KDE, 256 GB SSD, loopback HTTP)

- **Debug binary (`native/maglev-core/target/debug/maglev`):** initial single run `list --json` `5.8 ms`; unthrottled 3 × 32 MiB (`4` conns each): `0.257 s` wall, `392.3 MB/s` aggregate, `12` peak server conns, `32,648 KB` peak `VmHWM`, `10` max threads, `0.37 s` sampled CPU; throttled 3-job (`8 ms`/64 KiB): `12` peak server conns, `26,840 KB` peak `VmHWM`, `11` max threads, `7.5 ms` `SIGINT` drain + exit (`rc=130`).
- **Release binary (`desktop-package/maglev-linux-x86_64`, no-LTO, `7,514,168` B; CI full-LTO expected smaller):** initial single run `list --json` `3.4 ms` (`1.228 s` wall / `82.0 MB/s`, `10` conns); throttled 3-job (`8 ms`/64 KiB): `12` peak server conns, `17,784 KB` peak `VmHWM`, `13` max threads, `0.25 s` sampled CPU, `3.4 ms` `SIGINT` drain + exit (`rc=130`).
- **5-iteration benchmark investigation (`82.0 MB/s` outlier root cause):** Request-timestamp tracing proved Python's `ThreadingHTTPServer` default `request_queue_size = 5` overflowed when the release binary opened 12 TCP sockets within ~1 ms, dropping 3–4 SYNs and hitting Linux's `1.0 s` TCP SYN retransmission timeout (`0.0156 s → 1.0265 s`). With `request_queue_size = 64`, warm-up discarded, and 5 alternating runs (3 × 32 MiB = `100.66 MB`):
  - **Debug:** median `wall_s = 0.216 s` (`465.1 MB/s`), `init_s = 0.013 s`, **`xfer_s = 0.080 s` (`1,260.9 MB/s`, range `1,087.3–1,340.6 MB/s`)**, `12/12/12/12/12` conns, `VmHWM = 32,532 KB`, CPU `0.30 s`.
  - **Release (no-LTO):** median `wall_s = 0.219 s` (`458.8 MB/s`), `init_s = 0.005 s` (2.6× faster startup), **`xfer_s = 0.077 s` (`1,313.3 MB/s`, range `1,099.2–1,371.2 MB/s`)**, `12/12/12/12/12` conns, `VmHWM = 25,560 KB` (21% lower), CPU `0.25 s` (17% lower). Wall time is dominated by the `200 ms` CLI poll loop after `xfer_s` completes. Zero engine regression.

### Event/concurrency hardening & CI coverage pre-push

- `desktop/engine/mod.rs`: `EventHub::send_event` now reserves `(buffer / 4).clamp(1, 8)` tail slots when `buffer > 1` so flooded `Progress` events drop (incrementing `missed`) before losing terminal/state transitions, while remaining strictly non-blocking for engine/shutdown.
- `desktop/engine/tests.rs`: added `slow_consumer_receives_terminal_events_and_never_blocks_shutdown` and `concurrent_cancel_preserves_siblings_and_global_budget_holds` (**11/11** `desktop::` tests passed in 3.91s; `pwsh` parsed `check.ps1` cleanly).
- `scripts/desktop/check.sh`, `scripts/desktop/check.ps1`, `.github/workflows/desktop-ci.yml`: added explicit `cargo test --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --lib` on both Linux and Windows hosted jobs and added `http_dl::driver::desktop::` to the `desktop-report.txt` summary filter.
- `scripts/desktop/test-cli.py`: increased `/batch_k` chunk delay from `0.015 s` to `0.03 s` so both sidecars stay alive past `SIDECAR_FLUSH = 2 s` on slower Windows runners.

### Hosted qualification & milestone backup (desktop-v0.1.1-alpha)

Pushed fast-forward `4d5c843b8..ea9722acb` (privacy-clean, no tags pushed), then three narrowly scoped corrective pushes for hosted Windows CI findings:

- Run [52347751720](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52347751720) (`ea9722acb`): Linux passed (`1272/1272` core, `1283/1283` desktop-cli incl. 11/11 `desktop::`, release CLI + `test-cli.py`). Windows passed core (`1257/1257`) and failed 2 new test scheduling races in `desktop/engine/tests.rs` (`concurrent_cancel` and `aggregate_speed`).
- Corrective push 1 (`a4ef08288`): fixed both test scheduling races. Run [52349897769](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52349897769): Linux passed (`1272/1272`, `1283/1283`, release CLI). Windows attempt 1 passed all 11/11 `desktop::` tests and hit a pre-existing upstream parallel flake in `engine::tests::rules_apply_promptly_to_other_torrents_while_a_move_runs` (`torrent is already live`, `1267/1268`). Windows attempt 2 passed `1257/1257`, `1268/1268`, and `5/5` release CLI unit tests, then failed `test-cli.py` line 177 (`exact(out / "tty.bin")` ran on Windows after POSIX PTY early return).
- Corrective push 2 (`641c700e4`): moved `exact(out_dir / "tty.bin")` inside `check_tty_single_completion`, raised loopback listen backlog to `64`, and caught transient `OSError` on sidecar polling. Run [52354650028](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52354650028): Linux passed; Windows again hit `engine::tests::rules_apply_promptly_to_other_torrents_while_a_move_runs` (`1267/1268`), traced to `STARTUP_HOLD` being released before `add("a.torrent")`/`add("b.torrent")`.
- Corrective push 3 (`ec439dbc7`): moved `engine.set_transfers_allowed(true, STARTUP_HOLD)` immediately after both fixture adds (no production change). Verified locally (`1 passed` in 1.01s).

**Final passing run [52356741951](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52356741951) (attempt 1, exact commit `ec439dbc7c8c583e190e79dfb5097325fd54113c`, conclusion: `success`):**

- **Linux (`ubuntu-24.04`, `x86_64-unknown-linux-gnu`):** `rustc 1.100.0`, `Python 3.12.16`, `cargo check exit 0`, core `1272 passed; 0 failed; 0 ignored` (65.49s, 0 doctests), `desktop-cli` lib **`1283 passed; 0 failed; 0 ignored`** (69.21s, all 11/11 `desktop::` tests listed explicitly), release CLI unit **`5/5`**, `test-cli.py` all scenarios passed (`6,553,600` B split-pause sync, `max_overlap = 4`), `SHA256SUMS` OK twice.
  - Artifact: `maglev-linux-x86_64` (`4,934,616` B, ELF 64-bit x86-64 pie stripped, SHA-256 `d2b5f694ee73ef0e1ce171454ebec409d2a035a4aebd1586e4f0105bbe37b2ab`); `build.txt` SHA-256 `91f1cfc9ed53f7b6bd3e6250ab7ca934aea2b5d2e53a9c11c47f82a01498e1bc`.
- **Windows (`windows-2025`, `x86_64-pc-windows-msvc`):** `rustc 1.100.0`, `Python 3.12.10`, `cargo check exit 0`, core `1257 passed; 0 failed; 0 ignored` (91.93s, 0 doctests), `desktop-cli` lib **`1268 passed; 0 failed; 0 ignored`** (97.12s, all 11/11 `desktop::` tests listed explicitly), release CLI unit **`5/5`**, `test-cli.py` all portable scenarios passed (`p\n` split-pause exact sync at `6,546,944` B, `max_overlap = 3`, non-TTY single completion; POSIX PTY test skipped intentionally on `os.name == "nt"`), `SHA256SUMS` OK twice.
  - Artifact: `maglev-windows-x86_64.exe` (`5,125,120` B, PE32+ x86-64 console, SHA-256 `99e4d8a936bceaeed64e1aff881974394c5c4f154675b4366a0d56435025214d`); `build.txt` SHA-256 `4f902a31561db51b242ffefdfbe7210643e3a4455b7918bc99f20fca602455d3`.
- **Local verification of hosted artifacts:** Downloaded to gitignored `desktop-package/hosted-ec439dbc7/{linux,windows,reports}` (previous `hosted-4d5c843b8` `SHA256SUMS` confirmed intact). Hosted `maglev-linux-x86_64 --version` (`maglev 0.1.1-alpha`), `test-cli.py` (`6,553,600` B, `max_overlap = 4`), and real hosted `v0.1.0-alpha` → hosted `v0.1.1-alpha` resume compatibility (`4,194,304` B reused, `starts = [4194304]`, `priority = 0`, SHA-256 verified) all passed. Local Windows execution was not run.
- **Local tag & external backup:** Created local annotated tag `desktop-v0.1.1-alpha` at `ec439dbc7c8c583e190e79dfb5097325fd54113c` (not pushed; no GitHub Release). Created and independently verified external HDD backup `desktop-v0.1.1-alpha` (89 MiB; all 10 prior backups untouched): `backup.py verify` passed (`history.bundle is okay`, `git fsck --full` over `52,848` objects, restored `ec439dbc7c8c583e190e79dfb5097325fd54113c`), all 9 `SHA256SUMS` entries passed, extracted Linux binary passed checksums and `--version`, and Windows binary matched `99e4d8a936bceaeed64e1aff881974394c5c4f154675b4366a0d56435025214d`.

### Pending

- GUI implementation (Phase 2B contract in `docs/desktop/GUI.md`; Arch Linux audit found `libayatana-appindicator`, `patchelf`, and `xdotool` missing — not installed), `D-004` (`MD-025`) exFAT/FAT32 checked downloads, physical Windows 10, multi-drive transfers, real power loss, and physical disk exhaustion.

## Phase 2B local development · MD-029–031

- Started at d1842b300 with origin/desktop-dev ec439dbc7. Verified checkpoint-d1842b300 before changes.
- Linux desktop-cli feature suite passed 1284 library tests (one new catalog roundtrip/move test), 5 CLI tests and scripts/desktop/test-cli.py against the debug executable. The standalone no-feature and Windows suites were not rerun.
- Built the embedded React UI and debug Rust host. Native GTK/WebKit on isolated Xvfb at 1366×768 with temporary state and loopback HTTP fixtures at 76b43446c. Empty state, seven-link package, three simultaneous transfers, queue, pause/resume, second 404 after retry, search, inspector, directory/budget settings, Graphite, Paper, Slate and Maglev exercised. CLI lock refused while GUI active. Closed during a checked transfer at 3.54 MB, restarted, observed HTTP 206, CLI reported verified and sha256sum matched dbfaca2662cb70b69dfefd5ac95d1f54a73663092d46cefdc9609dc695a12c98 for 67108864 A bytes.
- Debug idle sample with dialog open over 10 seconds, about 0.1% of one CPU, 224.1 MiB aggregate PSS and 407.2 MiB summed RSS (double counts shared mappings). D-005 open. No controlled startup measurement.
- Follow-up 5a99b0ad8 built with npm run build and Cargo locked debug. Two Node model tests passed. Workflow 021b47705 parsed with PyYAML only. No hosted run. Pending native KDE Wayland, Windows, System theme switching, large-history profiling, package edit/reassignment and destructive action dialogs in native UI.
- External checkpoint-2825c579e verified, fixture restored. Compact follow-up rebuilt with npm and locked Cargo. Native 960×600 Xvfb with clean WebView storage showed ETA, sorted progress header and Ctrl+, Preferences with Save and Back visible. Previously saved wider columns still allow horizontal scrolling.
- Final source checkpoint-257354fad verified at 257354fade65535e6273ddebfe28ca5c81b955c3 including Git bundle verification. No binaries packaged.

### MD-031 continuation · native KDE Wayland, sorting fix, D-005 release profile & workflow readiness

- **Build (`-j 2`, clean tree at `cf7ff342e`):** `desktop/gui/ui` `npm ci`, `node --test model.test.mjs` (`2/2` before fix, **`3/3`** after sorting fix), `npm run build` (`1.75 s`). Cargo offline locked debug (`63,136,080` B) and release (`29,546,272` B) built with zero new warnings (5 pre-existing core warnings).
- **Sorting bug fixed (`desktop/gui/ui/src/model.ts`, `main.tsx`, `model.test.mjs`):** prior `value(a) ?? ""` mixed numbers with `""` and used case-sensitive code-point order. Added `compareJobs` (nulls last in both directions, numeric compare, natural case-insensitive `localeCompare`, `id` tie-break) with unit tests covering `size`, `progress`, `priority`, and `name`.
- **Native KDE Wayland (`wayland-1`, no `GDK_BACKEND` override, disposable `MAGLEV_STATE_DIR` + separate temp download dir, release binary):**
  - Launch & lock: started to WebKit children in `1.0 s`, `owner.lock` refused CLI (`rc=1`), CLI reopened state cleanly after `SIGTERM`.
  - **System theme switching:** `theme: "System"` rendered dark (`prefer-dark`, XDG portal `u 1`) and switched live without restart to light Paper tokens when KDE changed scheme (`plasma-apply-colorscheme BreezeLight`, portal `u 2`); note `gsettings set org.gnome.desktop.interface color-scheme` alone did not flip KDE's portal. Restored original `BreezeDark` / `'prefer-dark'`.
  - **Active transfers:** 3 queued `8 MiB` jobs (`file10.bin`, `file2.bin`, `B.bin`) finished concurrently (`8,388,608` B each) inside the GUI while `hold.bin` stayed `paused`.
  - **D-005 release PSS profile (`smaps_rollup`, main + `WebKitNetworkProcess` + `WebKitWebProcess`):**
    - Idle empty history (2.5 s post-start / 10 s later): `256.5 → 248.5 MiB` aggregate PSS (`maglev-desktop` `91.0 → 88.2`, `WebKitNetworkProcess` `31.7 → 31.7`, `WebKitWebProcess` `133.8 → 128.6`), `497.0 → 489.5 MiB` summed RSS, `144.9 → 136.7 MiB` Private_Dirty, `0.0%` CPU over 10 s.
    - Active 3 concurrent transfers: `239.0 → 233.5 MiB` PSS (`maglev-desktop` `89.6 → 87.6`, `WebKitNetworkProcess` `21.3 → 21.2`, `WebKitWebProcess` `128.1 → 124.7`), `482.5 → 476.6 MiB` summed RSS, `120.3 → 116.9 MiB` Private_Dirty, `1.88%` of 1 CPU core. `D-005` stays open (above 150 MiB target).
- **Isolated Xvfb interactive UI checks (`1200×690`, `GDK_BACKEND=x11`, `xdotool`, rebuilt release binary, disposable state + separate temp output):**
  - Sorting (`Filename` asc/desc, `Size ▴` placing `B.bin` `500.0 kB` ahead of `file10.bin` `—`).
  - Package rename (`Alpha Docs` → `Renamed Docs` persisted in `desktop.json`).
  - Package move (`B.bin` moved from `pkg-1` to `pkg-2`; `Media Pack` meter updated to `50.0%`).
  - Cancellation (`file10.bin` cancelled via confirm dialog; `.part` kept byte-identical on disk; removed from `maglev-downloads.json` and `desktop.json` `membership`).
  - Package dissolve (`Media Pack` removed from `groups`; `B.bin` and `file2.bin` ungrouped and retained in `maglev-downloads.json`).
  - Preferences (`Ctrl+,` Save persisted `folder`, `limits.max_active = 2`, `theme = "Paper"`, `confirm = false`).
  - Minor UX note: `dialog.showModal()` initially focuses header `Close (X)` on confirm dialogs, so pressing `Return` dismisses instead of confirming (safe default; explicit button click confirmed).
- **CI workflow & Windows readiness (`.github/workflows/desktop-gui.yml`):** `actionlint` is not installed locally (not recorded as a pass). PyYAML + 40-hex pin audit passed. Hardened workflow with `rustc -Vv` host check, `cargo -V`, `cargo fetch --locked --target "$HOST_TRIPLE"`, `CARGO_NET_OFFLINE=true`, binary byte count, UI test summary, and `desktop-report.txt` upload (`actions/upload-artifact@cf430e03...`). Verified `desktop/gui/src-tauri/Cargo.lock` includes Windows Tauri crates (`webview2-com`, `tauri-runtime-wry`, `wry`, `windows-sys`: 7 entries), `windows_subsystem = "windows"`, and `icons/icon.ico`. No remote run, push, tag, or release; Windows hosted build remains pending explicit push approval. `MD-032` extraction deferred.

### Hosted qualification & milestone backup (desktop-v0.2.0-alpha)

Pre-push external checkpoint `checkpoint-ddbc928f1` verified. Fast-forward push `ec439dbc7..ddbc928f1` to `desktop-dev` triggered both workflows on attempt 1 (exact commit `ddbc928f11e48964a16b1b8f3b1b7092e3fe2984`):

- **`Desktop Rust` [52538224806](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52538224806) (`success`):**
  - Linux: core `1272/1272` (65.54s), `desktop-cli` `1284/1284` (68.89s, incl. `catalog::` + 11 `desktop::`), `maglev-linux-x86_64` `4,934,616` B (SHA-256 `d2b5f694ee73ef0e1ce171454ebec409d2a035a4aebd1586e4f0105bbe37b2ab`).
  - Windows: core `1257/1257` (92.89s), `desktop-cli` `1269/1269` (110.12s, incl. `catalog::` + 11 `desktop::`), `maglev-windows-x86_64.exe` `5,125,120` B (SHA-256 `ab85e57dcc7096e73f0437325cdc089113ab3430ce3c2725beb13bb47cbaa05e`).
- **`Desktop GUI` [52538224994](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52538224994) (`success`, compile + UI unit tests only; Windows GUI runtime not exercised on CI):**
  - Linux: `model.test.mjs` `3/3`, `maglev-desktop-linux-x86_64` debug `62,999,440` B (SHA-256 `b366295ecdf0039634f6ebefe6b2e6956839c793f50383d05038a63c3cacdc2d`).
  - Windows: `model.test.mjs` `3/3`, `maglev-desktop-windows-x86_64.exe` debug `26,410,496` B (SHA-256 `48e7fd8e31db6770c0a2531e98f1c535074a8692bbec52a4d81124d3657f22f4`).
- Artifacts downloaded to gitignored `desktop-package/hosted-ddbc928f1/{cli,gui}`; all 4 `SHA256SUMS` sets and `file` headers verified; prior `hosted-4d5c843b8` and `hosted-ec439dbc7` preserved.
- Local annotated tag `desktop-v0.2.0-alpha` created at `ddbc928f11e48964a16b1b8f3b1b7092e3fe2984` (unpushed). External HDD backup `desktop-v0.2.0-alpha` (`128M`, all prior checkpoints/tags preserved) passed `backup.py verify` (`history.bundle is okay`, `git fsck --full` over `52,975` objects) and all 10 `SHA256SUMS` entries.

## Phase 2C local development · MD-033, MD-034, MD-037 (unpushed)

No remote pushes, tags, releases, or remote CI runs performed after `desktop-v0.2.0-alpha`.

- **Backend (`desktop/engine/mod.rs`, `linkgrabber.rs`, `tests.rs`, `desktop/gui/src-tauri/src/main.rs`):**
  - Added `QueueMove` (`Top`/`Up`/`Down`/`Bottom`) and `Desktop::move_queue` re-ranking unfinished jobs by descending `priority` (persisted in `maglev-downloads.json`; `govern.rs` scheduling order verified across restart).
  - Added `desktop/engine/linkgrabber.rs` with separate atomic `linkgrabber.json` store, lazy `OnceLock<reqwest::Client>`, bounded `Semaphore(4)` cancellable `HEAD` → 1-byte `Range: bytes=0-0` inspection (dropping body immediately when Range is ignored), manual redirect validation (`redirect_host_allowed`, refuses `https`→`http` and embedded credentials), `share_link::{recognise, resolve}` reuse, expiring/secret query hints (`has_secret_query`), host-only `StagedLinkView` (never exposes raw query strings/cookies/tokens), and selective transfer to `Downloads`.
  - Wired `comments` (`BTreeMap<String, String>`, `#[serde(default)]`) in `Settings`, `Action::QueueMove`, `Action::Comment`, `grab-update` events, and `grab_{list,add,recheck,cancel,update,remove,transfer}` commands. Cleaned up `comments` on Cancel/Remove and aborted probes on `ExitRequested`.
  - **`cargo test --offline --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --lib desktop::`:** **`15/15` passed** in `7.63s` (incl. `move_queue_persists_and_changes_scheduling_order`, `inspect_statuses_dedupe_persistence_and_transfer`, `cancel_check_stops_slow_probe`). Zero new compiler warnings (5 pre-existing core warnings).
- **Frontend (`desktop/gui/ui/`):**
  - Added horizontal workspace tabs (`Downloads`, `LinkGrabber`, `Settings`; no fake `Torrents`/`Browser` tabs) preserving per-workspace scroll/filter/selection; 3 persisted density presets (`Compact` `21px`, `Standard` `27px`, `Comfortable` `34px`); compact toolbar with real persistent queue movement + status filter + instant multi-field search + clear filter; 15 columns with choose/reorder/resize persisted in `localStorage` and local file-type icons only; compact collapsible bottom Download Overview (omits upload speed until torrents exist, handles unknown sizes honestly); editable `Comment` in Inspector `Details`; `Dialog.tsx` confirms now auto-focus primary button; `<select>` vertical clipping fixed in `style.css` (`height: 27px; padding: 0 6px; line-height: 25px;`).
  - Added Downloads table viewport windowing (`overscan = 12`, flat `O(viewport)` DOM size) and replaced `JSON.stringify` row memo check with shallow `jobEquals`.
  - **`node --test model.test.mjs`:** **`5/5` passed**; `npm run build` (`tsc --noEmit && vite build`): `dist/assets/index-*.js` `280.26 kB` (`87.63 kB` gzip), `index-*.css` `10.68 kB` (`3.19 kB` gzip).
  - Release `maglev-desktop` rebuilt cleanly (`-j 2`, `1m 03s`, `29M`, zero new warnings).
- **Interactive & visual verification:**
  - **Isolated Xvfb `1366×768` (`verify_phase2c.py`, disposable state + loopback server):** `Downloads` Compact showed **`29` visible rows** (26 download rows + 3 package headers, incl. `Failed` row `project-asset-13.mp4` and unknown-size `project-asset-14.exe`) with single-line Download Overview (`3 pkg  35 links  Total 3.0 GB (+1 unk)  Loaded 1.9 GB  Remaining 1.1 GB+`). `Alt+Home` queue move persisted updated `priority` ranks in `maglev-downloads.json` (`queue_move_changed_priorities: True`). `LinkGrabber` live `Recheck all` returned `{'lg-1': 'available', 'lg-2': 'available', 'lg-3': 'unavailable', 'lg-4': 'auth_required', 'lg-5': 'unsupported_webpage', 'lg-6': 'unsupported_webpage'}` with host-only URL display and `May expire` warning on signed query link. `Settings` tab rendered cleanly with zero clipping across all `<select>` dropdowns. Minor polish note: top toolbar status filter slightly truncates closing `)` on `All downloads (100` at `max-width: 145px`.
  - **Native KDE Wayland (`wayland-1`, `100` synthetic jobs):** `wayland-100jobs.png` confirmed crisp layout, sidebar counts (`100` total, `50` completed, `34` paused, `16` failed), and `Overview` totals (`12 pkg`, `100 links`, `Total 19.1 GB (+9 unk)`, `Loaded 11.4 GB`, `Remaining 7.7 GB+`).
- **D-005 scaling benchmark (`smaps_rollup`, native KDE Wayland, disposable synthetic fixtures):**
  - Bare empty **WebKitGTK 4.1 (`about:blank`)** baseline: **`224.9 MiB` PSS** (`438.3 MiB` RSS, `133.4 MiB` Private_Dirty; host `94.5`, `WebKitNetworkProcess` `32.4`, `WebKitWebProcess` `97.9`).
  - Phase 2C unvirtualized (`Error::NotFound` skipped in synthetic seed): `0` = `274.8 MiB`, `100` = `307.1 MiB`, `500` = `353.3 MiB`, `1000` = `405.5 MiB` (`WebKitWebProcess` `145.0 → 172.1 → 214.1 → 261.1 MiB`).
  - Phase 2C virtualized + lazy `LinkGrabber` client (all `Error::HttpStatus` records loaded): `0` = `277.5 MiB` (`maglev-desktop` `97.4 → 95.8 MiB`), `100` = `300.1 MiB` (`WebKitWebProcess` `164.4`, `wk_ready = 0.35 s`), `500` = `301.2 MiB` (`WebKitWebProcess` `166.6`, `wk_ready = 0.41 s`), `1000` = **`314.6 MiB`** (`WebKitWebProcess` `166.1`, `wk_ready = 0.37 s`) — **`-90.9 MiB` saved at `1000` jobs**. `D-005` stays open.
- **Pending / unverified:** remote CI build of Phase 2C commits (local only), Windows GUI runtime & WebView2 profiling, `actionlint` (not installed locally), `D-004` (`MD-025`) exFAT/FAT32 checked publication, `MD-032` extraction, physical Windows 10, multi-drive transfers, real power loss, and physical disk exhaustion.

## Hosted qualification & milestone backup (desktop-v0.2.2-alpha)

Focused refinements applied at `86374e6ce` (design finalized; no redesign, no new icon, native decorations kept): higher enabled toolbar icon contrast (`stroke-width: 2`, disabled `opacity: 0.32`), stronger progress bar track/fill contrast, responsive `.status-filter` (`width: auto; flex: 0 0 auto;` — zero truncation on `All downloads (100)`), `aria-label` on icon-only toolbar buttons, simplified `LinkGrabber` placeholder, explicit `Ctrl+V` clipboard paste on `LinkGrabber` when no editable control has focus, deduplicated status bar when `Overview` is open, `0.2.2-alpha` version metadata (`Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `SettingsPane.tsx`, `Dialog.tsx`), and `.github/workflows/desktop-gui.yml` switched to **release GUI artifacts** (`profile=release`, `runtime-deps.txt`).

- **Additional `LinkGrabber` regression test (`desktop/engine/linkgrabber.rs`):** `redirects_unknown_length_updates_and_failed_candidates` verified safe `302` redirect (`renamed.bin`), blocked `file:///etc/passwd` redirect, unknown `Content-Length` (`200 OK` → `size = None`, `status = Available`), `update` clearing package to `Standalone` + destination folder, and selective transfer leaving failed/unavailable items staged.
- **Visual & layout checks (`verify_v022.py`, Xvfb):** `1366×768` (`29` visible rows, unclipped `All downloads (100)`, crisp progress bars & deduplicated status bar) and `960×600` (all toolbar controls fit with zero clipping, `21` rows visible). `1000`-job 10-cycle tab/dialog leak probe (2.0 s post-close): `maglev-desktop` `124.9 → 121.2 MiB`, `WebKitNetworkProcess` `33.1 → 33.0 MiB`, `WebKitWebProcess` `170.0 → 195.2 MiB` (`+21.4 MiB` total; `D-005` stays open).
- **Workflow audit (`.github/workflows/desktop-gui.yml`):** PyYAML + 40-hex SHA pins + `bash -n` passed (`actionlint` not installed locally).
- **CI runs:**
  - First push `ddbc928f1..10263b50c`: `Desktop GUI` [52552440657](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52552440657) passed on attempt 1 (Linux `7m33s`, Windows `13m38s`). `Desktop Rust` [52552440640](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52552440640) passed Linux (`8m59s`); Windows passed core (`1257/1257`) and all `16/16` `desktop::` tests, hitting a pre-existing timing race in `http_dl::driver::spread_tests::a_change_after_the_last_resume_is_caught_when_the_download_finishes` (`spread_tests.rs:248`, `left: 1000000, right: 0` because loopback retry completed before `assert_eq!(rec(&d).held, 0)`).
  - Corrective push 1 (`a3143eec2`): added `d.set_blocked(&["offline".to_string()])` before `d.retry("dl_a")` in `spread_tests.rs:248` (no production change, no weakened assertions).
- **Final passing runs (exact commit `a3143eec2756845418d4a82ae5b6d57a0de3a50f`, attempt 1):**
  - **`Desktop Rust` [52555172455](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52555172455) (`success`):**
    - Linux (`ubuntu-24.04`, `rustc 1.100.0`, `8m44s`): core `1272/1272` (`67.86s`), `desktop-cli` `1288/1288` (`71.10s`, all `16/16` `desktop::` tests explicit); `maglev-linux-x86_64` (`4,934,616` B, ELF pie stripped, SHA-256 `43383c9a9e8a151bae886feaeb987bf9e716ad862d3dda55d0a6b5d7e9096521`).
    - Windows (`windows-2025`, `rustc 1.100.0`, `15m17s`): core `1257/1257` (`92.40s`), `desktop-cli` `1273/1273` (`96.32s`, all `16/16` `desktop::` tests explicit); `maglev-windows-x86_64.exe` (`5,125,120` B, PE32+ console, SHA-256 `45483bf8d18b6132ab706ae902bdb73fcb37ce6239390fc92a0e1873b3df9428`).
  - **`Desktop GUI` [52555172400](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52555172400) (`success`, compile + UI unit tests only; Windows GUI runtime NOT executed on CI):**
    - Linux (`ubuntu-24.04`, `6m56s`): `model.test.mjs` `5/5`, release `maglev-desktop-linux-x86_64` (`30,055,920` B, ELF pie not stripped, SHA-256 `ef0f4d4ac874239256bcdfa89edd2dd50338cd4872a88006ff870b8673e9fe2f`). Runtime libs listed in `runtime-deps.txt` (WebKitGTK 4.1, GTK 3, `libayatana-appindicator3`, OpenSSL 3, librsvg2, glibc; not standalone).
    - Windows (`windows-2025`, `11m16s`): `model.test.mjs` `5/5`, release `maglev-desktop-windows-x86_64.exe` (`17,908,224` B, PE32+ GUI, SHA-256 `36e831967e72959f97aa3b7c8e06fa9a2cde077fbc31fa155b0debe85cef52d3`). Requires WebView2 Runtime Evergreen (not bundled).
- **Local verification of hosted artifacts (`desktop-package/hosted-a3143eec2/{cli,gui}`):** All 4 `SHA256SUMS` sets and `file` headers OK; hosted `maglev-linux-x86_64 --version` (`maglev 0.1.1-alpha`) and full `scripts/desktop/test-cli.py` passed (`6,553,600` B split pause, `max_overlap = 4`). Local Windows execution was not run.
- **Local tag:** `desktop-v0.2.2-alpha` created at `a3143eec2756845418d4a82ae5b6d57a0de3a50f` (unpushed; no GitHub Release). External HDD backup `desktop-v0.2.2-alpha` created & verified (see `HANDOFF.md`).

## MD-038 · Apex and torrent T1

Clean desktop-dev b957ad8e9 above origin/desktop-dev a3143eec2. Supplied package SHA256SUMS, git apply check and reverse check passed. Node model tests 5/5, Vite/TypeScript, Linux locked debug build and desktop-file-validate passed. Initial KWin virtual surface used maglev-desktop despite enableGTKAppId. After GLib program name fix, WAYLAND_DEBUG recorded org.maglev.desktop and Spectacle captured the Apex title icon on virtual KWin with temporary XDG launcher and hicolor assets. About captured separately under Xvfb. Initial X11-backed KWin failed GTK startup. No installed Plasma launcher, task manager pinning or native Windows ICO test. Pre-engine checkpoint-0dbc352ab and restore fixture verified.

Both new tests passed on Linux including the guarded start path. Generated 2 MiB data, TCP-only loopback seeder, trackerless metainfo and directed client, HTTP body active at torrent start. Both output files matched the generated bytes. HTTP history bytes unchanged at lazy initialization. Separate session JSON, paused HTTP and torrent records checked after restart. Lifecycle test covers missing session before opt-in, failed directory setup and retry, shared concurrent session, lock contention, shutdown during initialization and reopen. HTTP-only isolation follows the constructor and session state assertions, without OS-level socket tracing.
- b2c1ba2ef Linux locked results 1290 desktop library (+2), 5 CLI, 1272 standalone no-default, CLI process suite including four concurrent transfers, default cargo check and GUI debug rebuild passed. Checkpoint-b2c1ba2ef verified externally including bundle. No Android target or Windows builds run.
- MD-039 Linux 18/18 desktop adapter tests passed after extending the peer fixture with malformed and valid offline previews, magnet checks, selection errors, duplicate query, and shutdown with both jobs active. Reopen retained HTTP history and restored the live torrent paused. Full regression totals above apply to T1.
MD-039 Linux desktop:: suite 20/20. Includes local metadata cancellation, timeout and retry, concurrent confirmation, nested selective transfer, preserved file after removal, paused restart, cancellation, replacement and link rejection. Windows pending.
MD-040 · T2 checkpoint-eed112986 verified. Linux debug GTK/WebKit Xvfb disposable state 1366×768 and 960×600. scripts/desktop/torrent-fixture.py served generated metadata, TCP peer, loopback tracker and HTTP body. GUI magnet preview, nested selection, paused add, explicit start, pause/resume, connected peer, bitfield, concurrent HTTP and automatic stop exercised. Selected 12 MiB and HTTP 16 MiB matched every byte. File picker opened same metainfo and duplicate confirmation was refused. Three-second process-tree samples late transfer 283.6 MiB PSS / 5.0% CPU, completed 273.5 MiB / 0.0% of one core. Short observations only.
MD-041 · checkpoint-08e0c4901 verified. Three torrent tests passed with limit, priority, offline and recheck assertions. GUI reopened the prior selection as completed via Load saved torrents, displayed preferences and persisted a nonzero global rate. T5 reruns include the subsequent retry and length checks.

## MD-042 · T5 local verification, desktop-dev

- T4 checkpoint-5ffd62864 verified. Native Linux debug WebKitGTK under Xvfb, disposable state. The file picker added the 16 MiB two-file survey paused, the GUI started it, paused, exited and loaded it paused at 18.4% in a new process. Explicit resume reached 100% and stopped. Both files compared byte for byte against generated data. SHA-256 was 8b54debaa89f78212f6afb00c7ebb2780f3604c4caa8c97c395576a50d5d6a6a for Maps/Elevation.dat and 2b07811057df887086f06a67edc6ebf911de8b6741156e7a2eb1416a4b8b1b2e for Index.bin. Separate removal cleared the record and kept the file. Five theme launches used saved preferences. Captures are outside the repository.
- Three-second aggregate process-tree PSS and CPU samples (one core) were 264.1 MiB / 0.67% on Downloads, 259.8 / 0.33% on empty Torrents, 295.7 / 0.33% after staging, 308.3 / 19.33% during transfer. Short debug samples, no claim of release performance or isolated engine overhead.
- Locked default and no-default host checks passed. Linux standalone 1272, desktop-enabled 1293 including 21 desktop tests (+3 over MD-039 starting baseline), CLI units 5. CLI process suite passed including 6553600 bytes reused. The final selective fixture reversed the peers, verified 500001 selected bytes on the receiver, upload accounting, target completion, manual pause, recheck, restore and reset of seeding consent on re-add. No public torrent discovery. No actual Windows or Android target run.
- Interrupted combined commands returned SIGTERM and were repeated separately. One full parallel attempt failed the pending record assertion in the pre-existing foreign-file fixture (D-006). The focused rerun and final parallel suite passed without relaxing assertions.
- Frontend model tests 7/7, TypeScript, Vite and locked debug Tauri build passed. Parsed desktop-ci.yml and ran the additional five-test evidence check against Linux output with CRLF and a negative control. No remote workflow dispatched.
- Final GUI d745cd1ab on Linux debug WebKitGTK under private Xvfb. Rebuilt after tab alignment and inspector sizing changes. Seven Node model tests, TypeScript, Vite and locked Tauri build passed. LinkGrabber submission showed the magnet dialog before any torrent state directory existed. Cancel and trackerless error paths displayed correctly. A local path required the native picker. One rapid scripted input attempt failed resolution and another cancelled before completion. Retest with verified input recorded the local announce, handshake, metadata request, explicit start and real payload at 1366×768 and 960×600. Active close took 1.026 s. A separate ten-cycle empty workspace probe rose from 259.3 to 289.1 MiB PSS, too short to infer a leak.
- Disposable backup fixture passed including isolated restore. The configured external volume was absent on final verification. No T5 backup written. Last externally verified stage was checkpoint-5ffd62864. No release artifacts approved.

### MD-042 recovery and readiness follow-up

Configured external ext4 mount and UUID matched. Disposable fixture passed. Created checkpoint-bffebb4b5 from the clean tree and ran backup.py verify separately. Bundle, checksums, isolated bare restore, fsck, archive and document comparisons passed. Expected and recovered SHA bffebb4b5f29e258e899b895032ac1340d07eb5b. No approved binaries included.

Linux cargo test -j2 --offline --locked --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --lib passed with foreign_file filter (4/4) and twice in full parallel runs (1293/1293 in 51.96 s and 51.24 s). D-006 did not reproduce. The workflow torrent evidence step passed against the first log. See WINDOWS-CI-REVIEW.md for scope. No remote runs.

MD-043 · 27205b5cf published. Desktop Rust 52692336888 Linux succeeded. Windows core 1257 passed, desktop 1277 passed and reverse selective upload timed out waiting for completion at tests.rs:1430. Windows sparse marking required an open handle even for lazy boundary files. After matching Unix lazy creation on writes, Linux desktop:: passed 21/21. Hosted confirmation pending.

653d0934f · Desktop GUI 52694014403 succeeded. Rust 52694014423 Linux succeeded, Windows desktop 1278 passed including selective reverse upload. Windows standalone 1256 passed and retry admission observed Network instead of Resolving. Replace the racy worker sleep only in that fixture, assert task registration and preserve all state assertions. Linux locked desktop-cli filtered test passed.

9a62d6e68 · GUI 52695753022 passed. Linux core 1272 passed, desktop 1292 passed and share_tests.rs:424 recorded six reads instead of at most four. Cap consecutive renewals for the same refused byte regardless of sibling progress. All 12 share tests passed locally plus three paired repeats of permanent refusal and progressing expiry.

a8c92bc9d · GUI 52697635972 succeeded. Rust 52697635993 Windows standalone 1257 passed and desktop 1277 passed. The split quiet-speed test reported 1368664 B/s at 3342336 disk bytes after 3.05 s without a disk update. Observe actual received bytes for split silence instead of buffered disk offsets. Both modes and original deadline and payload checks passed locally.

MD-043 · published 3085f95e2c8a174fba2ced6951bcbaa8c85432ef after four corrections. [Desktop Rust](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52699473836) and [Desktop GUI](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52699473838) attempt 1 passed with Rust 1.100.0. Ubuntu 24.04 core 1272 and desktop 1293. Windows Server 2025 x86_64-pc-windows-msvc 1257 and 1278. No ignored library tests. Both ran all five torrent checks, five CLI units, CLI process acceptance, seven UI models and release builds. D-006 remains open. GUI hardware and public swarms unverified.
Local annotated desktop-v0.3.0-alpha and same-name verified external backup. Four SHA256SUMS sets, host, commit, PE/ELF identity checked. All packages, reports and run receipt included in torrent-hosted.zip. Fixture passed and independent backup.py verify restored the exact published SHA and checked fsck. No tag push.
MD-044 Linux desktop:: 21 passed (including loopback, persisted PEX block), 7 frontend models and production build passed. No public swarm or Windows verification of this change.

MD-045 Linux debug build and browser origin unit test passed. Real Xvfb 1366×768 and 960×600 localhost checks found no Tauri bridge in fixture JS. Back, forward, reload, two tabs, attachment review into LinkGrabber, reopen and magnet review worked. No public resolution. Run scripts/desktop/browser/smoke.sh from root after a debug build, then inspect screenshots. Coordinates depend on theme and scaling. Aggregate readable process-tree PSS MiB / process count was 253.8/3 before opening, 252.8/3 blank, 295.1/9 loaded, 334.6/15 two pages, 256.5/3 after handoff and 270.3/3 after magnet review. Two-second idle CPU samples rounded to zero, insufficient for sustained claims. D-005 remains open. No Wayland, Windows browser, active transfer profiling or external site claims.

MD-046 Linux local regressions include locked no-default check and 1,272 core tests, 1,293 desktop tests, five CLI units and executable acceptance, seven frontend models, TypeScript and Vite, three GTK browser crate tests and debug build, and backup fixture recovery. The D-006 test passed in both library runs. Root cause remains unknown.

MD-046 scripts/desktop/browser/smoke.sh passed under Xvfb. The page reported no native bridge and the denied popup did not reach the fixture. The attachment generated one browser request and no saved file before confirmation. LinkGrabber inspected it and Start fetched sample.bin while browsing continued. Exact comparison passed for 4,194,304 bytes, SHA-256 2b07811057df887086f06a67edc6ebf911de8b6741156e7a2eb1416a4b8b1b2e. Origin-only history, bookmark persistence and normal browser-then-main shutdown passed. Earlier harness failures included missing the row and requesting parent close while modal. Parent-only close remained blocked. The final test sends WM_DELETE to the modal first. The isolated X server also logged desktop portal and accessibility warnings.

PSS MiB / readable processes / sampled CPU percent (two seconds, surviving tasks only) were 248.2/3/0.5 startup, 248.2/3/0 blank, 306.7/15/0.49 one page, 341.8/21/0 two pages, 268.7/9/0 after handoff, 318.0/9/24.18 simultaneous HTTP, 277.3/3/6.43 after second close with HTTP active. Includes sandbox and image helpers. Short samples cannot establish steady state or leak freedom.

MD-047 · KWin 6.8.4 virtual output started using an isolated Wayland socket, wayland-info succeeded and the GUI launched with GDK_BACKEND=wayland, alive after five seconds. The nested X11-backed compositor exited early, so no interactive Wayland or physical KDE claims. Xvfb fixture requested notification permission from a user gesture and reported denied. An attachment from POST showed the unsupported message with no file written. The two CI helper tests passed. Windows enablement gates are in BROWSER.md.

MD-048 · Linux Xvfb scripts/desktop/browser/smoke.sh --torrent passed. The loopback magnet fixture progressed from 2.6 MB with WebKit open to 4.0 MB after browser close. Both generated outputs matched exactly (12 MiB Maps/Elevation.dat and 4 MiB Index.bin). Simultaneous two-second sample measured 326.2 MiB PSS over nine readable processes, 7.89% CPU. MD-047 HTTP run measured 237.7 MiB before browser, 238.5 blank, 291.1 loaded, 321.2 two tabs, 261.1 after review and 304.4 during simultaneous HTTP at 17.34% CPU. These are disposable localhost debug runs, not hardware qualification.

### MD-048 continuation · checkpoint, Xvfb reruns and physical KDE Wayland (at 5153cee22)

- **Backup verification:** `scripts/desktop/backup.py verify` on external `checkpoint-5153cee22` exited `0` (`history.bundle is okay`, `53,478/53,478` objects, restored `5153cee222a578790646b3e88a8ec13808faf532`). No source changes required; existing `browser.rs`/`browser_linux.rs`/`sites.rs` preserved (`supported()` remains `cfg!(target_os = "linux")`; Windows WebView2 stays disabled per `BROWSER.md` `MD-047` gates).
- **`scripts/desktop/browser/smoke.sh` (HTTP, Xvfb, debug binary):** Passed. Logged `GET /`, `GET /probe/absent` (zero Tauri bridge), `GET /probe/permission-denied`, `POST /post` refused, `GET /next` (×3), single `GET /sample` attachment review, LinkGrabber `HEAD /sample` + `GET /sample` (exact `4,194,304` B `sample.bin`), `sites.json` persistence, and modal-first exit. Two-second `measure.py` samples (count / PSS MiB / CPU%): `main` `3 / 145.9 / 0.0`, `first` `3 / 147.0 / 0.0`, `forward` `15 / 200.7 / 0.0`, `tabs` `21 / 227.4 / 0.0`, `handoff` `9 / 164.9 / 0.0`, `simultaneous` `9 / 221.6 / 19.76`, `repeat` `3 / 173.7 / 4.95`.
- **`scripts/desktop/browser/smoke.sh --torrent` (standalone Xvfb rerun, debug binary):** Passed (`GET /` + `GET /probe/absent`, `together.png` / `after.png` / `complete.png` verified after byte-exact checks for `12 MiB` `Maps/Elevation.dat` and `4 MiB` `Index.bin`). Sample `alongside`: `9 / 189.6 / 9.38` (`maglev-desktop` 1, `WebKitNetworkProcess` 1, `bwrap` 4, `WebKitWebProcess` 2, `xdg-dbus-proxy` 1). Caveat: piping `smoke.sh --torrent` through `grep` kept a background portal/D-Bus helper holding stdout open after `complete.png`; terminated cleanly with no stray processes.
- **Physical KDE Wayland (`wayland-1`, KWin `6.8.4`, AMD Radeon 610M `OpenGL ES 3.2 Mesa 26.3.2-arch1.2`, `eDP-1` `1366×768`, `GDK_BACKEND=wayland`, NO `WEBKIT_DISABLE_DMABUF_RENDERER=1`, private `dbus-run-session` + disposable `HOME`/`MAGLEV_STATE_DIR`):**
  - Default GPU rendering worked cleanly without `WEBKIT_DISABLE_DMABUF_RENDERER=1` at both `1.0×` and `1.25×` fractional scaling.
  - **Windowing & focus:** `Maglev Desktop · Browser` mapped `active: True, transient: True, parent_caption: 'Maglev Desktop'` (`modal: False` in KWin metadata on GTK Wayland transient windows, yet focus stayed on child and exact-caption parent close remained blocked while open). `Ctrl+,` opened `Browser preferences and sites` (`active: True, transient: True, parent_caption: 'Maglev Desktop · Browser'`), `Esc` closed it and restored focus to `Browser`.
  - **Interaction & shortcuts:** Click on `Browser` tab opened auto-focused blank tab; `Ctrl+L` navigated to `/`, `GET /probe/absent` confirmed; `Ctrl+T` + `/next`, `Ctrl+Tab`, `Ctrl+W`, `Ctrl+R` all verified.
  - **Live fractional scaling (`1.0 → 1.25 → 1.0`):** `Maglev Desktop` resized `1280×690 → 1093×628`, `Browser` resized `1280×690 → 1093×572` keeping focus on `Browser` with crisp unclipped rendering; restored cleanly to `Scale: 1` (`1280×690`).
  - **Handoff & restart follow-up:** Clicking `Sample download` logged a single `GET /sample`, left `Downloads/` empty, and showed the review banner (`Awaiting review`); clicking `Review in Maglev` closed `Browser`, returned `active: True` focus to `Maglev Desktop`, and staged `http://127.0.0.1:<port>/sample` as text in `LinkGrabber` with `Downloads/` still empty. Modal-first close exited `rc=0, alive=False`. Restart run 2 against the same disposable profile reopened `Browser` as a fresh blank ephemeral `New tab` (`Back`/`Forward` disabled, zero fixture requests) and exited `rc=0, alive=False` with zero stray processes.
  - **Physical Wayland PSS (`measure.py`, 2 s samples, real GPU, debug binary):** `wl_main` `3 / 256.0 / 0.0`, `wl_blank` `3 / 254.3 / 0.99`, `wl_page` `9 / 299.8 / 0.49`, `wl_2tabs` `15 / 344.1 / 0.0`, `wl_after_browser_close` `6 / 278.6 / 0.0` (brief `bwrap`×2/`glycin-svg` teardown). `D-005` remains open (above `150 MiB` target). Disposable `/tmp` capture dirs deleted after inspection.
  - **Remaining limits:** Real Windows WebView2 runtime and all `BROWSER.md` `MD-047` isolation gates remain unimplemented/unverified; Windows browsing stays disabled. `D-004`, `D-005`, and `D-006` remain open. No public sites, public swarms, remote pushes, tags, or releases.

## MD-049 · v0.4.0-alpha fixes, Wayland icon check, content blocking & soak (local, unpushed)

- **Torrent restoration fix (`desktop/engine/torrents/history.rs`, `torrents.rs`, `policy.rs`, `torrent.rs`, `Torrents.tsx`):**
  - Root cause confirmed: `Desktop::torrent_rows()` returned `vec![]` while the lazy `OnceCell<Arc<Session>>` was uninitialized, hiding saved torrents until `resolve_magnet`/`has_torrent` initialized `librqbit` (re-pasting the magnet triggered duplicate detection and exposed the hidden torrent).
  - Fix: read-only companion `<state_dir>/torrents/history.json` (saved on mutations, periodic active changes ≥2 s, and pre-`stop()` shutdown) with fallback to `session.json` + `<hash>.torrent` + MSB-first `<hash>.bitv` for legacy `v0.3.0-alpha` upgrades. Active torrents follow safe restart policy (`Paused`, `was_active: true`, `paused_reason: "Stopped on exit"`); manually paused, completed, and failed torrents retain state; HTTP-only sessions stay zero-socket lazy (`torrents/` not created). `recheck_torrent` now initializes the session before `recheck_paused()`; `torrent_details`/`torrent_folder` serve saved metadata & tracker hosts before init.
  - Regression test `torrent_saved_history_visible_before_session_init` passed (`desktop::` **`22/22`** in `9.20s`), covering empty HTTP-only session, active/paused/completed/failed restarts, pre-init details/selected-file state, deterministic 4-piece MSB `.bitv` fallback (noting `librqbit` flushes `.bitv` every `16 MiB` or `10 s`), and duplicate refusal keeping payload intact.
- **Browser upgrades (`browser_input.rs`, `browser_filters.rs`, `browser_linux.rs`, `sites.rs`, `main.rs`):**
  - Unified address/search bar (`DuckDuckGo` default, `Google`, `Bing`, `Brave Search`, validated custom HTTPS template; suggestions off; refuses local paths, unsupported schemes, credentials, and secret query strings/tokens; `magnet:` routes to trusted review banner).
  - Tab controls: visible `×` close button + middle-click close per tab, `Ctrl+T`/`Ctrl+W`/`Ctrl+Tab`/`Ctrl+Shift+Tab` (`ISO_Left_Tab`)/`Ctrl+Shift+T` (bounded 10-entry in-memory reopen stack skipping sensitive queries), `gtk::Spinner`, sandboxed `view.favicon()`, tooltips, neighbor focus, explicit `stop_loading()` + signal/weak-ref cleanup, 3-tab cap preserved.
  - Non-modal lifecycle: removed `set_modal(true)` and `set_transient_for`; `Return to Maglev` and `Review in Maglev` keep tabs alive while focusing `main`; `on_window_event(CloseRequested)` + `ExitRequested` close `Browser` cleanly. Fixed GLib destroy signal warning (`parent_destroyed` flag).
  - Content blocking: `maglev-fixes.txt` (GPL-3.0) + optional custom rules (≤500) + per-site exceptions (≤200) persisted in `sites.json`, syntax-checked via `maglev-core`'s `adblock-rust` parser and loaded into WebKitGTK `WebKitUserContentFilterStore` (`maglev-rules`). Honest `compiled`/`skipped` counts only (zero fabricated block counters).
  - Unit tests (`maglev-desktop` bin): **`9/9` passed**, zero compiler warnings in `maglev-desktop`. Frontend `model.test.mjs`: **`7/7` passed**, `tsc --noEmit` + `vite build` (`2.07s`). CLI unit tests: **`5/5` passed**, `scripts/desktop/test-cli.py`: all scenarios passed (`6553600` B split-pause sync, concurrent batch `3`).
- **Smoke suites (bounded condition-based waits in `scripts/desktop/browser/smoke.sh`):**
  - `smoke.sh --blocking`: **`BLOCKING_SMOKE_OK`** — `/blocked-ad.js` and `.smartbanner` blocked when enabled (`Blocking: 10 rules (2 skipped)`), both loaded/visible with `block_exceptions: ["127.0.0.1"]`; zero GLib criticals.
  - `smoke.sh` (HTTP): **`HTTP_SMOKE_OK`** — `/etc/passwd` refused, permission denial, POST refused, tab shortcuts & reopen, non-modal `Review in Maglev` kept `Browser` open while focusing `LinkGrabber`, parent close cleaned up `Browser`. Samples: `main 3 / 240.3 / 0.0`, `first 3 / 236.5 / 0.0`, `tabs 18 / 310.7 / 0.0`, `forward 18 / 310.9 / 0.0`, `handoff 18 / 314.3 / 0.0`.
  - `smoke.sh --torrent`: **`TORRENT_SMOKE_OK`** — byte-exact `12 MiB` + `4 MiB` outputs while browsing (`alongside 12 / 310.6 / 13.83`), restarted `Torrents` tab showed `Field survey` (`16.8 MB`, `100.0%`, `Completed`) immediately with `Saved history (offline) · Load session paused`.
- **KDE Wayland icon & user-local scripts (`scripts/desktop/{install,uninstall}-linux-user.sh`):**
  - Rootless disposable install/repeat-install/uninstall passed (`13` Apex icons, `desktop-file-validate` pass, unrelated sentinel files preserved, user's real `~/.local/` untouched).
  - Live KWin `6.8.4` (`wayland-1`, Radeon 610M, no `WEBKIT_DISABLE_DMABUF_RENDERER=1`) reported `cls: 'org.maglev.desktop', desktop: 'org.maglev.desktop', modal: False, transient: False` on **both** `Maglev Desktop` and `Maglev Desktop · Browser`. Non-modal raising worked in both directions. Visual check confirmed live titlebar still shows the Wayland `W` icon strictly because `~/.local/share/{applications,icons/hicolor}` has not been installed yet (running `kwin_wayland` resolves icons from its own `XDG_DATA_HOME`, not the test process's).
- **5-cycle sustained memory soak (physical Wayland, real GPU, debug binary, open → `/content-test` → close):**
  - Baseline `3 / 297.4 MiB`; `close_0` `6 / 310.8`; `open_1..5` **`351.0 / 351.4 / 351.4 / 349.3 / 348.8 MiB`**; `close_1..5` **`310.6 / 311.0 / 308.5 / 308.2 / 308.2 MiB`** (`3` procs from cycle 2 onward). Flat memory, zero runaway leak; `D-005` stays open (above `150 MiB` target). Parent close exited `rc=0, alive=False`.
- **Windows WebView2:** Blueprint added to `docs/desktop/BROWSER.md`; `browser_input.rs` and `browser_filters.rs` are cross-platform. `browser::supported()` remains Linux-only pending real Windows WebView2 runtime verification. `D-004`, `D-005`, `D-006` stay open.

## MD-050 · Full core checks, Windows cfg fix, release GUI & 5-cycle release soak (local, unpushed)

- **Windows CI bug caught & fixed (`browser.rs`):** Removed `#[cfg(any(target_os = "linux", test))]` from `browser::web` (called unconditionally by `browser_input.rs`, would have failed Windows release build with `E0425`). Extracted shared cross-platform `classify_response`, `sanitize_title`, and `review_banner_text` into `browser.rs` with unit tests (`response_policy_gates_post_and_subframes`). Added `sites.rs::is_excepted` so excepted hosts show `"Blocking off for this site"`. Added `torrent_saved_history_visible_before_session_init` to `desktop-ci.yml` required checks, `MAGLEV_GUI_BIN` override to `smoke.sh`, and `scripts/desktop/browser/verify-windows-webview2.py` (syntax checked).
- **Full Rust checks (`-j 2`, `--offline --locked`, `203` pinned filter resources):**
  - `scripts/desktop/check.sh` standalone core (`--no-default-features`): **`1272 passed; 0 failed; 0 ignored`** (`46.63s`, 0 doctests).
  - `scripts/desktop/check.sh` `desktop-cli` (`--no-default-features --features desktop-cli`): **`1294 passed; 0 failed; 0 ignored`** (`51.24s`, incl. `torrent_saved_history_visible_before_session_init`; `D-006` passed).
  - Default Android/JNI `cargo check --offline --locked -j 2`: exit `0` (5 pre-existing warnings, zero new warnings).
- **Release GUI (`desktop/gui/src-tauri/target/release/maglev-desktop`, `42,252,112` B, ELF pie not stripped):**
  - `cargo test --release --offline --locked -j 2 browser::`: **`10/10` passed** (`0` warnings in `maglev-desktop`).
  - `smoke.sh --blocking`: **`BLOCKING_SMOKE_OK`** (`blocking_exception.png` confirmed `"Blocking off for this site"`).
  - `smoke.sh` (HTTP): **`HTTP_SMOKE_OK`** (`main 3 / 253.4 / 0.0`, `first 3 / 248.8 / 0.5`, `tabs 18 / 344.3 / 0.0`, `forward 18 / 343.9 / 0.0`, `handoff 18 / 347.1 / 0.0`).
  - `smoke.sh --torrent`: **`TORRENT_SMOKE_OK`** (`alongside 12 / 337.1 / 15.79`).
- **Release 5-cycle physical KDE Wayland soak (`wayland-1`, KWin `6.8.4`, Radeon 610M, no `WEBKIT_DISABLE_DMABUF_RENDERER=1`):**
  - `soak_base`: `3 / 296.2 MiB` (`0.49%`); `close_0`: `6 / 308.7 MiB`; `open_1..5`: `358.0 / 348.7 / 360.3 / 361.4 / 361.9 MiB`; `close_1..5`: **`308.9 / 310.0 / 307.9 / 307.6 / 306.9 MiB`** (`3` procs from cycle 2 onward). Flat memory, zero runaway leak; `PARENT_CLOSE_EXIT rc=0 alive=False`. `D-005` stays open (above `150 MiB` target).
- **Workflow & privacy audit:** Both `desktop-ci.yml` and `desktop-gui.yml` parsed via PyYAML (`contents: read`) and passed `bash -n` on every `run:` block (`actionlint` not installed). All unpublished commits use noreply identity; zero personal paths/emails in `docs/desktop/`. Temporary filter/capture files removed; `D-004`/`D-005`/`D-006` stay open.

## MD-051 · public development build 0.4.0-dev.1

Initial source and presentation 32fa04971 passed both workflows. Follow-up 209c976ca97a8abc5cbf4cdf8807caba1aeae745 isolated Pages triggers and included embedded filter updates in GUI CI. [Desktop Rust](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52809590900) and [Desktop GUI](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52809590913) both passed for this exact final SHA.

| Native host | Core | Desktop library | CLI | UI models | Browser tests |
| --- | ---: | ---: | ---: | ---: | ---: |
| Linux x64 | 1272 | 1294 | 5 | 7 | 10 |
| Windows MSVC x64 | 1257 | 1279 | 5 | 7 | 8 |

Library counts overlap. Both passed CLI process acceptance and saved torrent history before session initialization. Windows tested shared policy only. Verified SHA256SUMS, target, executable format and source metadata for all four packages. The final Linux GUI matched the initial hosted build byte for byte. Its disposable browser smoke returned HTTP_SMOKE_OK. User-local installation matched the release artifact, desktop-file-validate passed, 13 Apex icons matched and KDE KService resolved org.maglev.desktop. Post-install Plasma appearance remains unobserved.

Confirmed public default ref, rendered README, 141 relative targets, images, passing badges, six forms, PR template, Issues and private vulnerability reporting. Backup fixture and independent checkpoint-209c976ca restore passed, including Git fsck, source archive comparison and approved package inventory. No new milestone qualification.

## MD-052 · Linux local reliability pass

- Locked offline, two Cargo jobs. Sandbox denied three loopback binds. Repeated with local sockets available, nine checksum tests passed. Injected unsupported, denied, full, too-large and interrupted link errors. Exercised raced identical and different foreign files, missing part, and existing post-link restart rehash. No physical exFAT, FAT32, Windows or power-loss test.
- D-006 passed ten focused non-root runs and both feature configurations in parallel suites. No reproduced pending timeout. No production lifecycle change.
- scripts/desktop/check.sh passed core check but initial no-default suite failed 1 of 1,273 (D-007). Five targeted repeats passed. Full parallel cargo test --locked --no-default-features -j 2 in native/maglev-core passed 1,273. Desktop-enabled library passed 1,296 including saved torrent history, loopback HTTP coexistence and selected magnet staging. New tests add one core publication case and one desktop guidance case.
- Default JNI cargo check passed on Linux. Five CLI units and debug executable acceptance via scripts/desktop/test-cli.py passed. No Android device, GUI, frontend or hosted run. Rustfmt checked CLI, failures, torrents and checksum files. Limited formatting in inherited files to changed sections. Existing whole-file formatting differences remain. Diff and privacy checks passed.
- Backup fixture passed. Mounted external checkpoint-a6ab26fb9 independently restored and verified against a6ab26fb9912da27fa072eb6401c6427b833404c including bundle, fsck and source comparison. Source checkpoint only, no approved binaries.

## MD-053 · D-007 root cause, instrumentation and local fix

- Resumed cleanly at `17d9e14d839ffa9df58c8095a04046c1c038d1ed` (ahead 6 of `origin/desktop-dev` `209c976ca`). Offline, locked, `-j 2`, Arch Linux.
- Added silent-by-default `#[cfg(test)]` `MAGLEV_TRACE_EXPIRY` instrumentation in `segments.rs` and `transfer.rs` logging `held_before`, `held`/`held_after`, `moved`, `done`, `read_again`, `part_reads`, `may_refresh`, `status`, `last_refusal`, and `lead_*`.
- **Pre-fix repro (`many_expiries_on_a_working_address_never_drop_the_split`):** baseline passed once (`4.18s`), instrumented repeat failed on run 2 (`4.03s`, `share_tests.rs:441`, `the split was dropped`). Trace (`dl_be8bd090af8a`): `held` advanced `0 -> 1,048,576 -> ... -> 7,340,032` with `moved=true`, `part_reads=0`, `read_again=false` every expiry; `idx=4` (`pos=4,194,304`) reported `SegEnd::Expired` first on runs 4–7 (`reads=0, 1, 2, 3 >= MAX_PART_READS`), dropping to `Fallback` and discarding `3 MiB` (`held_now=4,194,304`).
- **Pre-fix deterministic regression tests (`share_tests.rs`):** `a_refused_part_beside_a_working_sibling_still_falls_back_within_the_cap` passed (`1.33s`, 3 reads, `moved=true` then `moved=false` -> `Fallback`). `a_segment_losing_concurrent_expiry_races_keeps_the_split` failed deterministically (`1.70s`, `4 reads`, `idx=4` hit `reads=3` while `done=[1,2,6,7]`, dropping `held_now` from `4,194,304` to `0`).
- **Fix (`segments.rs`):** on `run_parts` with `refresh_direct`, lead with the previously refused offset alone (holding sibling Wi-Fi and mobile spawns) until its response headers arrive (`oneshot<bool>`, checking `try_recv()` on join so `Ok(true)` cannot be dropped). `206` clears `last_refusal`; `404` fails alone with `moved=false` so `part_reads` bounds permanently refused parts. Kept `MAX_PART_READS`, `last_refusal` cap, `part_reads`, `read_again`, `D-004` safeguards, `D-006` diagnostics, and all existing assertions unchanged.
- **Post-fix verification:**
  - Traced `a_refused_part_beside_a_working_sibling_still_falls_back_within_the_cap` passed (`1.35s`, `lead_armed` on `idx=1` -> `404` alone -> `moved=false` -> `part_reads=1` -> `Fallback` on read 3 `<= 4`).
  - Traced `a_segment_losing_concurrent_expiry_races_keeps_the_split` passed (`4.64s`, `lead_armed` on `idx=4` -> `lead_accepted` cleared `last_refusal` -> finished with `split_off=false`).
  - Stress repeats: `many_expiries_on_a_working_address_never_drop_the_split` **`10/10`**, `a_segment_losing_concurrent_expiry_races_keeps_the_split` **`5/5`**.
  - Full parallel suites (pre-warning-cleanup, identical logic except moving `let held = held_of(&snap);` inside `#[cfg(test)]`): `--no-default-features --lib` **`1,275 passed; 0 failed; 0 ignored`** (`47.90s`), `--no-default-features --features desktop-cli --lib` **`1,298 passed; 0 failed; 0 ignored`** (`52.29s`).
  - After moving `let held` inside `#[cfg(test)]`: non-test `--no-default-features` `cargo check` exit `0` (**5** baseline warnings), default Android/JNI `cargo check` exit `0` (**5** baseline warnings), `share_tests::` **`14/14` passed** (`6.62s`), `git diff --check` exit `0`.
- Remaining open: `D-004` (exFAT/FAT32), `D-005` (GUI memory), `D-006` (foreign-file pending timeout), Windows CI rerun of MD-052/MD-053. No push, tag, or WebView2 changes.

## MD-054 / MD-055 / MD-056 · Hosted CI qualification & experimental WebView2 host (`44c67511a`)

- **Published range on `origin/desktop-dev`:** `209c976ca..44c67511a86cfc0d3f79b0d8b283f1846610fa68` (normal fast-forward pushes; all noreply identity; privacy checks clean; `3` of `5` corrective CI pushes used):
  - `a22daa140`: `D-007` lead probe (`segments.rs`). `checkpoint-a22daa140` independently verified (`a22daa14058fe00f0e62a281fe10fc6a50dddfac`).
  - `98249297a` *(corrective 1/5)*: widened `Kind::PartsExpireLosesRaces` yield (`30→150 ms`, losers `300→400 ms`) after Phase A Linux `Desktop Rust` `52819661654` (`163501863756`) failed solely in the new test (`1,274/1,275`, `share_tests.rs:501`; `desktop-cli` `1,298/1,298`; Phase A `Desktop GUI` `52819661548` passed both hosts).
  - `b0d8eba7a`: shared `browser_sites.rs`, `browser_provenance.rs`, `maglev_core::filters::NetworkEngine`, `browser_filters.rs` `NetworkRuleSet`/`compile_network_rules`, `browser.rs` `UNSAFE_WEBVIEW2_ENV_VARS`, experimental `browser_windows.rs` (`2,186` lines, `windows-browser-exp` non-default, `Cargo.lock` `+3` edges only, zero new crates), `run-webview2-tests.ps1`, `WINDOWS-CHECKLIST.md`, upgraded `verify-windows-webview2.py` (`--self-test`), `fixture.py` bridge check, and `desktop-gui.yml` bundle job. `checkpoint-b0d8eba7a` independently verified (`b0d8eba7a3df36eb5a80458643085f0f2871c5a5`, `53,739/53,739` objects).
  - `7eb000f56` *(corrective 2/5)*: restored `use std::result::Result;` and wrapped `DefWindowProcW` in `tab_host_wndproc`, clearing `80` of `81` MSVC errors from `52821858550` (`Desktop Rust` `52821858660` and `52824157801` both passed).
  - `44c67511a` *(corrective 3/5)*: added `.to_string()` for the remaining `E0308` error in `52824157618`.
- **Final hosted CI on exact SHA `44c67511a86cfc0d3f79b0d8b283f1846610fa68`:**
  - `Desktop Rust` [52826033139](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52826033139) — **success** (Ubuntu `163523528287` `10m26s`, Windows `163523528766` `17m19s`):
    - Linux `x86_64-unknown-linux-gnu`: `cargo check exit 0`, core `1,275/1,275` (`70.94s`), `desktop-cli` `1,298/1,298` (`79.94s`), CLI units `5/5`, all 6 required torrent tests + all 3 `D-007` `share_tests`, `test-cli.py` (incl. `6,553,600` B split pause, batch `4`). Hosted Linux CLI binary also passed local `test-cli.py` (`4`).
    - Windows `x86_64-pc-windows-msvc`: `cargo check exit 0`, core `1,260/1,260` (`96.31s`), `desktop-cli` `1,283/1,283` (`121.80s`), CLI units `5/5`, all 6 required torrent tests + all 3 `D-007` `share_tests`, `test-cli.py` (incl. `6,553,600` B split pause, batch `3`).
  - `Desktop GUI` [52826033207](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52826033207) — **success** (Ubuntu `163523528458` `8m19s`, Windows `163523527958` `11m4s`):
    - Linux: `model.test.mjs` `7/7`, `browser::` `15/15` (`0.01s`).
    - Windows: `model.test.mjs` `7/7`, `browser::` `15/15` normal (`0.04s`) and `15/15` `windows-browser-exp` (`0.04s`), `SELF_TEST_OK`, `hosted_webview2_runtime=158.0.4370.61`, `pe_icon_present=True`, `windows_interactive_runtime=NOT_RUN_ON_HOSTED_CI`, `default_windows_browser=disabled`.
- **Verified downloaded artifacts (gitignored `desktop-package/hosted-44c67511a/`, all `SHA256SUMS` OK):**
  - `cli/.../maglev-linux-x86_64`: `5,187,624` B (ELF64 stripped), `11594a2c090b68094eb1f227c7cff913bdcf8fd76997ab5551e073e68cf84780`.
  - `cli/.../maglev-windows-x86_64.exe`: `5,399,040` B (PE32+ console), `958e7c7c617d25de3a5cfbabd4465d050c3a5e18c8be9da2b6214602d6edc6e8`.
  - `gui/.../maglev-desktop-linux-x86_64`: `42,150,328` B (ELF64 not stripped), `2277265def454a5ed180246325574f6974705375affbd7da644d8076c7dbb204`.
  - `gui/.../maglev-desktop-windows-x86_64.exe`: `25,361,408` B (PE32+ GUI), `c253ef481271f561368c30e1f942c6550bc6ff0441ab860e54f943ab886db940`.
  - `gui/.../maglev-desktop-windows-x86_64-webview2-exp.exe`: `27,039,744` B (PE32+ GUI, `custom-protocol,windows-browser-exp`), `10c04fa9c7a87ebd06a2254fc0705c541519d686f93f609e2a34901f8bb2bad3`.
  - `gui/desktop-windows-webview2-test-44c67511a86cfc0d3f79b0d8b283f1846610fa68-1/`: 8 files (`SHA256SUMS` OK).
- **Local Linux Phase J regressions (at `b0d8eba7a`; `7eb000f56`/`44c67511a` changed Windows-only `windows-browser-exp` code):**
  - `test-backup.py` OK (`0.647s`); `test-cli.py` debug OK (`6,553,600` B, batch `4`); `check.sh` `1,275/1,275` (`49.42s`) & `1,298/1,298` (`55.72s`); default JNI `cargo check` exit `0` (5 baseline warnings); `filters::` `47/47`, `share_tests::` `14/14`, `desktop::` `23/23` (`9.17s`); `model.test.mjs` `7/7`, `tsc && vite build` (`2.07s`); release `maglev-desktop` `browser::` `15/15` (0 warnings).
  - Release `smoke.sh`: `BLOCKING_SMOKE_OK`, `HTTP_SMOKE_OK` (`main 3 / 239.5 MiB`, `first 3 / 239.5`, `tabs 18 / 306.8`, `forward 18 / 308.1`, `handoff 18 / 309.3`), `TORRENT_SMOKE_OK` (`alongside 12 / 292.8 MiB / 19.21%`).
  - Release 3-tab + 10-cycle Xvfb soak (`startup_ms=766`): `baseline 3 / 240.3`, `empty_browser 3 / 238.1`, `tab1 12 / 271.8`, `tab3 24 / 315.0`, `after_tab3_close 6 / 251.9`, `open_6..10` `274.1 / 273.9 / 274.1 / 274.1 / 274.2 MiB`, `close_6..10` `249.2 / 248.9 / 249.1 / 249.1 / 249.4 MiB` (`3` procs from cycle 4 onward), `main_exit_ok`.
  - Static checks: `py_compile`, `SELF_TEST_OK`, `pwsh` parse OK, `desktop-gui.yml` PyYAML + `bash -n`, `git diff --check`, privacy greps clean.
- **Unverified / open:** Physical Windows 10/11 interactive WebView2 runtime testing (`MD-047`/`MD-055`/`MD-056`) remains unrun; `browser::supported()` stays disabled by default on Windows. `D-004`, `D-005`, `D-006` stay open. `desktop-v0.4.0-alpha` NOT yet qualified.

## MD-057 · Windows live test preparation

Local harness 292c0ec7f for unchanged hosted 44c67511a binaries. Scripts differ from original Actions bundle. Normal and experimental GUI and CLI matched original hashes. Kit ZIP 32658073 bytes, SHA-256 d71178c9f74c5e03b5394373ce508d1936151f9b744a892fe90c4dbd431b7ff0. Embedded CPython 3.14.4 amd64 matched python.org digest and includes LICENSE.txt.

Linux pwsh parse, missing interpreter, mocked launcher and direct interpreter argument patterns, version checks, fixture self-test, full and ranged HTTP, POST, mocked four-launch transitions, existing preferences refusal, archive extraction with spaces, wrong OS guard, checksum tamper rejection and NTFS transfer comparison passed. Mock processes simulate requests and profiles. They do not test WebView2. Windows PowerShell 5.1, embedded runtime startup, GUI, actual profile lifetime, interception, permission policy and visual checks remain pending. Only the controlled transfer's final bytes are checked automatically. Confirm pause reuse, tab restoration, no native saves and child-process exit manually.

## MD-058 · Windows baseline and local reliability pass

Physical Windows 10 x64 19045, WebView2 159.0.4402.78. Five runs against the 44c67511a kit recorded successful checksum preflight. Rechecked transferred binaries against hosted manifests. Standard GUI startup, Apex, saved theme and paused offline torrent restoration observed. Three matching generated files, one intentional skip and one unexplained missing or incorrect file. HTTP restart observed in two manually documented runs. Active torrent recovery needs controlled reproduction.

Experimental launch failed to display a usable window. Both browser phases recorded zero requests in every run. This blocks dependent checks. One profile cleanup failure was recorded. No reliable Windows aggregate memory figure or DPI comparison. No CLI runtime claim for these sessions.

Local 35d78fbd2 on Linux only. Offline locked two-job core 1,275, desktop library 1,299, CLI 5 and executable acceptance passed. Focused inspection tests 4. Browser 16, node models 7, TypeScript/Vite build and debug GUI build passed. Xvfb HTTP including explicit new tab, blocking and torrent smoke passed. D-005 remains open. Backup fixture and diff checks passed. Windows-specific changes are uncompiled here. No new hosted or physical qualification.

MD-058 recovery. Source-only checkpoint-a8770bfb4 independently verified at expected and recovered a8770bfb40792f155b2a4c74dbfb81b5d1831a49. No new Windows binaries.

MD-059 · 622534f9c · [GUI 52973095172](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52973095172) attempt 1. Linux passed. Windows MSVC normal and experimental compiled, 17 browser tests passed on each. Windows Server 2025 Evergreen 158.0.4370.61 probe recorded STA S_FALSE, successful environment and InPrivate controller callbacks, visibility, fixture request and navigation completion at 2416 ms. Controller closed at 2604 ms. Profile still present after retries at 3076 ms and process exit. Probe correctly failed. Original Windows 10 failure remains unconfirmed.

MD-059 local qualification on 622534f9c. Two-job locked Linux core check and tests 1,275, desktop-enabled library 1,299 including four torrent adapter scenarios. GUI 17 tests, frontend 7, TypeScript/Vite build, Linux native debug build, HTTP/torrent/blocking Xvfb smokes, CLI loopback acceptance and backup fixtures passed. Three extra isolated 1366×768 GUI trials interrupted the 16 MiB Field survey transfer by graceful close, forced child termination or explicit pause and close. Observed saved partial bytes 1179648 / 786432 / 1310720 with both file IDs. Loaded saved session paused and selected Start once per trial. Verified 12 MiB and 4 MiB files byte for byte after completion. These Linux observations do not resolve intermittent physical Windows reports. A fresh crash before a persisted snapshot may lose recent progress.

MD-059 correction `95c940aaa` passed 17 local GUI tests.

MD-059 hosted verification on exact source `95c940aaa120e8d2568ef85f0f1fdfdf1ca5b16c`:
- Earlier `Desktop Rust` [52973095261](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52973095261) (`622534f9c`): **success** — Linux `164013623206` (`cargo check exit 0`, core `1,275/1,275`, `desktop-cli` `1,299/1,299`, CLI `5/5`); Windows MSVC `164013623645` (`cargo check exit 0`, core `1,260/1,260`, `desktop-cli` `1,284/1,284`, CLI `5/5`).
- `Desktop Rust` [52975425419](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52975425419) (`95c940aaa`): **success** — Linux `164021366640` (`cargo check exit 0`, core `1,275/1,275` in `67.07s`, `desktop-cli` `1,299/1,299` in `76.47s`, CLI `5/5`, `6,553,600` B split pause, batch `4`, all 6 required torrent checks); Windows MSVC `164021366916` (`cargo check exit 0`, core `1,260/1,260` in `99.99s`, `desktop-cli` `1,284/1,284` in `109.66s`, CLI `5/5`, `6,553,600` B split pause, batch `3`, all 6 required torrent checks).
- `Desktop GUI` [52975425484](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52975425484) (`95c940aaa`): **success** — Linux `164021367235` (`model.test.mjs` `7/7`, `browser::` `17/17`, ELF `42,275,656` B, `f451b7ac07ffdfa67715230f04e31c92986a90d64e594d7940da7bf70489a886`); Windows MSVC `164021366977` (`model.test.mjs` `7/7`, `browser::` `17/17` normal & `17/17` `windows-browser-exp`, `SELF_TEST_OK`, `hosted_webview2_runtime=158.0.4370.61`, `pe_icon_present=True`, normal PE32+ `25,421,312` B, exp PE32+ `27,246,080` B).
- Windows Server 2025 startup probe (`startup-report-95c940aaa120e8d2568ef85f0f1fdfdf1ca5b16c-1`): **`status: passed`**, `fixture: true`, `exit: 0`, `profile_remaining: false`, `2,737 ms` total (`com_sta S_FALSE`, `environment_callback`, `controller_callback`, `handlers_ready`, `visible`, `navigation_ok` `799 ms`, `controller_closed` `1,009 ms`, `waiting_for_browser_exit` `1,010 ms`, `browser_exited` `2,669 ms`, `profile_removed` `2,737 ms`). Does NOT prove physical Windows 10 runtime behavior.
- All 5 hosted `SHA256SUMS` manifests verified (`startup.py`/`fixture.py` identical after CRLF normalization from Windows checkout); duplicate normal Windows EXEs matched byte-for-byte (`55184c26d8460b23dd7e904d94086cff57a219650a80499f6f0d03ba78607dec`); experimental EXE `50d31abdec9b2bb3dc4e126b0a7f1fd2be1ac015a79209dd15977bd35de50b5a`; Windows CLI `d92c5273239efd21477daba758c0069235c6db8714f390649ea1fddf8f1f4ef3`; Linux CLI `11594a2c090b68094eb1f227c7cff913bdcf8fd76997ab5551e073e68cf84780`.
- R2 package `Maglev-Windows-Live-Test-R2-95c940aaa.zip`: `32,732,448` B, SHA-256 `24c84011cdd5099ae42f68613054d30c63eaabb3cc04c0785f1045bce898abb2` (`63` entries). Note: helper `r2-verify.py` resolved `kit` one directory too high and compared raw CRLF vs LF bytes; corrected in a disposable copy without altering `kit/` or relaxing any hash check. `pwsh` parse, `phase59.py` (`MOCK_PHASES_OK`), `startmock59.py`, extraction under spaces, `SELF_TEST_OK`, Windows-only guard, and tamper rejection passed. Mocks are not Windows evidence. Physical Windows 10 standard-account retest remains pending; Windows browsing stays disabled by default.
- MD-059 external checkpoint `checkpoint-f4fd87b82` (receipt commit `f4fd87b827446a9caa66045c48e2943f5b1a56bd`, distinct from hosted source `95c940aaa`) created with `--approved-build` R2 ZIP and independently verified (`53,886/53,886` objects).

## MD-061 / MD-062 / MD-032 · Local Phases 1–8 (`a7749567b..eccf61219`, unpushed)

- **Commits (all local, zero pushes/tags):**
  - `a7749567b`: torrent scalability (`512 → 16,384` files, compact v2 ownership receipt + v1 compat, `DirCache`, `16 TiB` cap, virtualized searchable `TreeView`).
  - `ee2f9e1fe`: opt-in DHT/listen/port (default off, zero UPnP), `seed_minutes`, rate-limited `reannounce_torrent`, `update_torrent_trackers` (refused on private torrents).
  - `992581cc1`: standalone aggregate `http_limiter`, decimal SI `Settings → Bandwidth`, footer alt-speed toggle, per-job `set_job_http_limit`.
  - `a4cd3a1ff`: `docs/desktop/ARCHIVES.md`.
  - `2e501ae49`: `desktop/engine/archives.rs` (pure-Rust ZIP via already-locked `flate2`/`crc32fast` under `desktop-cli` only; Android unchanged).
  - `ef32d6050`: GUI wiring (`Settings → Extraction`, `Torrents & Browser` section, `Inspector → Extraction`, context menu `Extract archive`, `Cargo.lock` `+2` lines only).
  - `eccf61219`: `desktop/cli/main.rs` test struct initializer (`down_limit_bps: 0`) & updated `scripts/desktop/browser/smoke.sh` torrent coordinates.
- **Linux verification results (offline, locked, `-j 2`):**
  - `storage::` **`2/2`** (`0.40s`, incl. `1/512/513/1,000/5,000/10,000` validation, `16,385`/depth-33 rejection, `1,000`-file v2 open/restore + v1 legacy compat).
  - `policy::` **`2/2`** (`0.00s`); `torrent_*` **`4/4`** (`8.47s`, incl. live tracker add/remove & reannounce rate limit).
  - `global_http_limit_throttles_aggregate_and_updates_live` **`1/1`** (`3.01s` for `1,228,800` B at `400,000` B/s aggregate, live limit change & removal).
  - `archives::` **`1/1`** (`0.04s`, valid stored/deflate/nested/unicode/empty, collision refusal, traversal/abs/symlink/device/dup rejection, encrypted `PasswordRequired`, CRC-32 corruption, zip-bomb ratio guard, cancel cleanup, multipart `.rar`/`.7z` detection, shutdown `Interrupted` recovery).
  - `scripts/desktop/check.sh`: `cargo check exit 0`, standalone core **`1,275/1,275`** (`51.06s`), `desktop-cli` **`1,303/1,303`** (`55.70s`).
  - Default Android/JNI `cargo check`: exit `0` (**5** baseline warnings, zero new deps).
  - CLI: unit tests **`5/5`** (`0.00s`), `test-cli.py` debug acceptance **passed** (`6,553,600` B split pause, batch `4`).
  - `test-backup.py`: **`OK`** (`0.463s`).
  - Frontend: `model.test.mjs` **`9/9`** (incl. `10,000`-file filter/ext/invert & SI rate formatting), `tsc --noEmit && vite build` (`2.13s`).
  - `maglev-desktop` debug build: `0` warnings in `maglev-desktop`; `browser::` **`17/17`** (`0.01s`).
  - Xvfb `smoke.sh`: `--blocking` **`BLOCKING_SMOKE_OK`**, HTTP **`HTTP_SMOKE_OK`** (`main 3 / 174.1 MiB`, `tabs 18 / 254.5 MiB`), `--torrent` **`TORRENT_SMOKE_OK`** (`alongside 12 / 242.6 MiB / 13.36% CPU`, verified `Field survey` downloading while isolated browser reported `Native bridge: absent`).
  - Xvfb `Settings` visual checks: captured and reviewed `1366×768` (top + scrolled) and `960×600` minimum window; zero clipping or overlap across all categories and `Cap: Unlimited` footer toggle.
- Implemented vs unsupported matrix: Implemented = scalable ZIP Stored/Deflate/Zip64/CRC-32, `16,384`-file torrent validation/virtualized tree, opt-in DHT/listen/port (restart required), `seed_minutes`, rate-limited reannounce, non-private tracker edits, aggregate global HTTP limiter + alt-speed toggle. Unsupported / deferred = post-add torrent file selection (handle remap needed), encrypted ZIP decryption (`PasswordRequired`), multipart volume extraction (`WaitingForParts`/honest message), 7z, TAR/GZ/XZ, RAR (GPL-incompatible). Open defects unchanged: `D-004`, `D-005`, `D-006`, `D-008`, `D-009` (physical Windows 10 R2 retest pending). Linux-only local verification; Windows CI unrun for `a7749567b..eccf61219`.

## MD-063 · Fresh Maintainer Audit, Hosted CI & Consolidated R2B (`74611ebb0`)

- **Audit findings fixed in `7656f0872`:**
  - *High (`A-01`):* Added `ArchiveManager::subscribe()` (`watch` channel emitting state changes immediately and ~4 Hz throttled progress) + `archive_sub` listener in `desktop/gui/src-tauri/src/main.rs` so Extraction updates live even when HTTP downloads are idle.
  - *High (`A-02`):* Hardened `promote_no_replace` to delete partial fallback copies on I/O/sync failure and added promoted-file/created-directory rollback in `extract_zip_sync` on promotion error or cancellation.
  - *High (`A-03`):* Bounded Zip64 EOCD/extra-field/local-header offsets, compared `total_entries > MAX_ENTRIES as u64`, capped `max_entry_allowed` at declared `uncompressed_size` (blocking forged small-header bombs), rejected `..` and nested non-existent `<state_dir>` paths in `resolve_dest`, transitioned queued `Ready` records to `Interrupted` on restart, cancelled queued jobs before switching to `Extracting`, added `write_private_atomic` (`0o600` on Unix), and split `archives::tests` into 13 independently named tests.
  - *Medium (`T-01`, `T-03`):* Cleared `trackerUrl` on torrent selection change + clarified host-level removal tooltip in `Torrents.tsx`; mapped Unix `EMFILE` in `storage.rs` (`Anchor::descend`, `open`, `write_atomic`) to an actionable open-file-limit message and called `try_increase_nofile_limit()` inside `scalable_validation_and_receipts`. Verified under `ulimit -Hn 1024 -Sn 1024` (returns clean custom `Open-file limit reached...` error; `storage::open` still holds all descriptors open by design).
  - *Low (`G-01`, `G-02`, `G-03`, `G-05`):* Expanded `.github/workflows/desktop-ci.yml` to assert all 22 required torrent, bandwidth, and archive tests on both Linux and Windows MSVC; guarded `ToggleAltSpeed` when temporary cap is `0`; added `"No matching files."` empty-filter row in `TreeView`; updated stale `initialize_torrents()` doc comment.
  - *Verified safe (`T-05`):* `librqbit` uses `librqbit_dualstack_sockets::TcpListener::bind_tcp` with `request_dualstack: !self.ipv4_only`.
- **Maintained Windows QA packager (`74611ebb0`):**
  - Added repository-relative `scripts/desktop/package-windows-qa.py`, `scripts/desktop/test-package-windows-qa.py` (`2/2` pass), and `scripts/desktop/windows-qa/` (`START-TEST.cmd` 0–10 menu, `run-qa.ps1`, `qa-runner.py`, `verify-windows-qa.py`, `READ-ME-FIRST.txt`, `WINDOWS-CHECKLIST.md`). Fixes `r2-verify.py` relative path resolution and CRLF/LF script comparison; zero private paths; preserves R1/R2 untouched.
- **Local verification & release profiling (Linux, locked, `-j 2`):**
  - `check.sh`: `cargo check exit 0`, core **`1,275/1,275`** (`51.48s`), `desktop-cli` **`1,315/1,315`** (`55.82s`). Android/JNI default `cargo check`: exit `0` (`5` baseline warnings).
  - CLI unit tests: **`5/5`** (`0.00s`). GUI `browser::`: **`17/17`** (`0.01s`). `model.test.mjs`: **`9/9`**. `tsc --noEmit && vite build`: exit `0` (`1.97s`). `test-backup.py` `1/1`, `test-ci.py` `2/2`, `test-package-windows-qa.py` `2/2`.
  - UI tree scaling benchmark (Node.js): `n=1` (`0.19/0.05/0.04 ms`), `512` (`1.69/1.08/0.07 ms`), `1,000` (`0.99/0.59/0.03 ms`), `5,000` (`5.20/1.63/0.03 ms`), `10,000` (`8.65/3.70/0.04 ms`), `16,384` (`15.19/8.88/0.05 ms` for extensions/filter/invert).
  - Release Linux `maglev-desktop` (`41 MiB`) Xvfb smoke tests: HTTP `HTTP_SMOKE_OK` (`main 3 / 237.2 MiB PSS`, `first 3 / 241.9 MiB`, `tabs 18 / 312.3 MiB`, `forward 18 / 310.1 MiB`, `handoff 18 / 311.0 MiB`), `--blocking` `BLOCKING_SMOKE_OK`, `--torrent` `TORRENT_SMOKE_OK` (`alongside 12 / 310.1 MiB PSS / 15.28s CPU`).
  - Real release GUI ZIP extraction probe (`1366×768` & `960×600` Settings screenshots reviewed, zero clipping): downloaded `valid-stored-deflate.zip`, `corrupt-crc.zip`, and `encrypted.zip` over loopback; extracted via right-click menu; live `Inspector → Extraction` states verified (`completed` `3/3` files `3,047` B byte-for-byte vs Python `zipfile` manifest, `password_required`, `failed` CRC-32 mismatch); all 3 downloads stayed `Completed 100.0%` and source archives preserved. Release PSS/RSS/Private_Dirty: idle **`243.7 / 430.7 / 119.0 MiB`**, post-3-downloads **`256.2 / 448.3 / 123.0 MiB`**, post-extract **`256.5 / 449.0 / 122.9 MiB`**, shutdown **`31.5 ms`**. `D-005` stays open.
- **Hosted CI verification on exact published SHA `74611ebb010dca1e8199727ffc19e0958a012e71`:**
  - `Desktop Rust` [52985775788](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52985775788) (attempt 1): **success** — Ubuntu 24.04 (`164055803497`, `8m50s`, `rustc 1.100.0`: `cargo check exit 0`, core `1,275/1,275` in `66.77s`, `desktop-cli` `1,315/1,315` in `76.99s`, all 22 required assertions); Windows Server 2025 MSVC (`164055802979`, `18m17s`, `rustc 1.100.0`: `cargo check exit 0`, core `1,260/1,260` in `102.04s`, `desktop-cli` `1,300/1,300` in `120.86s`, all 22 required assertions).
  - `Desktop GUI` [52985775789](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/52985775789) (attempt 1): **success** — Linux (`164055803433`: `model.test.mjs` `9/9`, ELF `42,744,976` B, `890bb2ef7a5f6916ee83476909a926455e03693785bcbd73898157297fbb73fd`); Windows MSVC (`164055803668`: `model.test.mjs` `9/9`, `SELF_TEST_OK`, `hosted_webview2_runtime=158.0.4370.61`, `pe_icon_present=True`, normal PE32+ `25,921,536` B `3d945721612389097896ad0710f3918c9030cbdfd20bad49fe01168578f63167`, exp PE32+ `27,600,384` B `1c7be9e68779ebd1c36a6ab9fadf62411b73f2774dd1386e8dc2b54350a72985`; Windows CLI `5,408,256` B `9dfb2d83b1f074c236cea46543341b2a58c85a6ad69e15fe24b66974a18181d7`; Linux CLI `5,196,296` B `66d79d6b14f0b1894600c8c7b0a0544973efafd435ee4a41842b94fb4440a290`).
  - Windows Server 2025 startup probe (`startup-report-74611ebb010dca1e8199727ffc19e0958a012e71-1`): **`status: passed`**, `fixture: true`, `exit: 0`, `profile_remaining: false` (`navigation_ok` `2,669 ms`, `controller_closed` `2,941 ms`, `waiting_for_browser_exit` `2,947 ms`, `browser_exited` `3,539 ms`, `profile_removed`). Does NOT prove physical Windows 10 runtime behavior.
- **Consolidated R2B package:** `Maglev-Windows-Live-Test-R2B-74611ebb0.zip` (`33,043,974` B, `69` entries, SHA-256 `53ca159c973532dba8e085efd4f370a7c83cc08994b5a915695f54b3790af286`) built via `scripts/desktop/package-windows-qa.py`, verified for spaces extraction, `SHA256SUMS`, `LOCAL-SCRIPTS.sha256`, `pwsh` syntax, Windows-only guard, tamper rejection, `SELF_TEST_OK`, and `qa-runner self-test OK`, then copied and `sha256sum -c`/`cmp` verified on the Windows testing volume with R1 & R2 untouched. Physical Windows 10 testing remains pending; Windows browsing stays disabled by default; `D-004`, `D-005`, `D-006`, `D-008`, `D-009` remain open.

MD-064 Linux archive checkpoint. Locked desktop-cli archives:: passed 16/16, including TAR/TGZ bytes, gzip CRC, cancellation, links, partial headers, duplicate names and collision rollback. TypeScript/Vite passed after removing a duplicate file icon mapping. Backup fixture passed. Windows and interactive GUI pending.

MD-065 · Two catalog tests passed including old JSON, rename, inheritance, overrides, group completion, invalid destination and dissolution. Frontend 9/9 via node model.test.mjs. TypeScript/Vite and locked Linux release build passed, browser policy 17/17. In disposable Xvfb on Linux, preconfigured one package with automatic extraction on, wait-all enabled and global off. Added two loopback links sequentially to the package in the GUI. Initial keyboard script left a menu open and missed the second submission. Explicit control clicks passed. Checked field.tgz with expected SHA-256 independently matched to the saved request, plus lab.zip. All 202 outputs matched, both archives remained, and both completion receipts were byte-identical after restart. Reviewed 1366×768 history and 960×600 package dialog. Does not prove a simultaneous wait-all batch or physical DPI behavior.

One two-second release idle sample reported 207.9 MiB PSS and 0.99% CPU for three readable processes. Close-to-exit observation 107 ms including polling. Other compilation was active. The debug ZIP scale test (4 MiB plus 500 small files including generation and comparison) measured 1.11 s wall, 1.06 CPU seconds, 27,632 KiB peak RSS. No standalone service overhead or cancellation benchmark. D-005 remains open.

MD-065 final Linux regression · implementation 53d0c1c57. Two-job locked scripts/desktop/check.sh passed 1,275 core and 1,319 desktop-enabled library tests including archive, package, HTTP limiting and torrent fixtures. Default-feature host cargo check passed (JNI compilation only). CLI 5/5 and test-cli.py acceptance passed. GUI release compile, 17 browser tests, 9 model tests, Vite/TypeScript, release HTTP and blocking smoke passed. Torrent smoke received SIGTERM before assertions in the first combined invocation and passed standalone. Packaging fixtures 2/2 and independent disposable backup fixture passed. Targeted rustfmt checks passed for catalog and reader/publisher modules, plus git diff and added-line privacy checks.

Run scripts/desktop/archive-smoke.sh from the checkout after building the release GUI. Second Xvfb trial held back field.tgz until lab.zip had downloaded. No extraction record or ZIP output before release. Verified package policy, expected SHA-256, 202 exact files and unchanged receipts after restart. Separately stopped only a disposable GUI process during staging of 4,096 × 8 KiB ZIP entries. Restart showed Interrupted. Source matched and no final lab folder existed. A private staging remnant remained. No password, real split decoding, simultaneous three-engine load, scheduler, hostile concurrent mutation, physical media or Windows test claimed.

External source-only checkpoints dad32d3d3 and ffe24fb5b each passed creation and a separate archive/bundle restore verification. No milestone qualification.

## MD-066 / MD-067 foundation / MD-068 spec (local Linux, no push)

- **Hardening (`desktop/engine/archives.rs`, `publish.rs`, `tar_stream.rs`, `main.rs`, `model.ts`, `Inspector.tsx`):**
  - Fail-closed `archives.json` loader (`symlink_metadata`, rejects symlinks/dirs/non-regular paths, bounded `take(MAX_STATE_BYTES + 1)` read, `MAX_HISTORY_RECORDS = 10_000`, non-empty matching `job_id` & `message <= 1,024` B checks). While `history_issue()` is set, `persist_map` and `start_extract` refuse to overwrite the existing file; GUI `Inspector → Extraction` surfaces `extraction_error`.
  - `persist_map` checks serialized size `<= 4 MiB` and propagates write errors; `start_extract` rolls back in-memory record/cancel state if initial persist fails.
  - `ExtractRecord.staging_dir` (`#[serde(default)]`) stores the private staging basename while active and clears on move/cleanup; `Interrupted` recovery names it for manual review without auto-deleting stale staging directories by filename alone; `remove_staging` refuses symlinks.
  - Non-Linux `promote_no_replace` fallback removes newly linked `dst` (after matching identity check) if unlinking `src` fails. `tar_stream.rs` uses checked padding/offset math.
  - Added bounded `validate_multipart_set()` (`MAX_DIR_SCAN = 20_000`, non-symlink regular files, non-zero sizes, unique sequential numbering, `16 GiB` cap, `spanned-zip` final `.zip` check, canonical dedup key) and expanded `.github/workflows/desktop-ci.yml` locally with the 5 new test names.
  - Documented password-protected ZIP evaluation in [ARCHIVES.md](ARCHIVES.md) (deferred offline; no crypto crate fetched) and persistent scheduler contract in [SCHEDULER.md](SCHEDULER.md) (planned; zero daemon/power ops).
- **Local verification (Linux, offline, locked, `-j 2`):**
  - `archives::` + `catalog::`: **`23/23`** (`0.99s`, incl. corrupt/oversized/key-mismatch/dir/symlink fail-closed history, read-only `state_dir` persist error, interrupted promotion into existing folder rollback preserving unrelated files, stale staging ownership + symlink safety, bounded multipart manifest validation).
  - `model.test.mjs`: **`9/9`** (`176.7 ms`); `tsc --noEmit && vite build`: exit `0` (`1.94s`).
  - Release GUI `maglev-desktop` build: exit `0` (`2m32s`, `5` baseline core warnings).
  - `scripts/desktop/archive-smoke.sh` (release GUI on Xvfb): **passed** (`202 exact files and two stable receipts`, `shutdown ms: 109`).
  - `scripts/desktop/check.sh`: `cargo check exit 0`, core **`1,275/1,275`** (`48.53s`), `desktop-cli` **`1,324/1,324`** (`52.95s`).
  - Android/JNI default `cargo check`: exit `0` (`5` baseline warnings).
  - CLI unit tests (`--bin maglev`): **`5/5`** (`0.00s`); GUI `browser::`: **`17/17`** (`0.01s`).
  - Workflow YAML valid (`YAML_OK`); `git diff --check` clean; privacy grep clean.
- **Unverified / deferred:** Windows CI unrun for MD-064..MD-066; physical Windows 10 R2B testing intentionally deferred; encrypted ZIP decryption, multipart/7z/XZ/RAR decoding, and MD-068 runtime scheduler not implemented; `D-004`, `D-005`, `D-006`, `D-008`, `D-009` remain open.

## MD-069 / MD-070 · Linux development
Desktop adapter filter passed 50 tests. desktop_queue_gate uses ten checked loopback files with three slots, held additions, manual holds, pause, stop, restart, retained offsets, one selected start and eight exact output comparisons. LinkGrabber mixed batch retained five review rows on repeated promotion. Frontend model 9 passed and TypeScript/Vite built. Disposable backup fixture passed. Windows QA packaging 2 passed with loopback allowed after sandbox socket denial. No physical Windows tests.

### Queue development evidence

- Source checkpoint-93fcf1be8 created and independently verified on the configured ext4 HDD. Exact restore 93fcf1be86ec6a667964db2dc9921e0ec592d2e0. No binary attachments.
- scripts/desktop/check.sh passed the first queue iteration (1,275 standalone, 1,325 desktop). Default JNI host cargo check passed. Linux CLI 5 tests and executable acceptance passed. Disposable policy check rejected resume-all during Stop and released with queue. GUI policy tests passed 17. Intermediate release archive smoke verified 202 files and two receipts after restart.
- New link test passed independently. A 404 record retained its digest and original directory. A new equal-size, same-name file with different bytes failed integrity. Correct bytes succeeded in a different folder.
- One full rerun interrupted (exit 143). Next run 1,325 passed, 1 new expectation failed. The adapter fixture had a live completed seed in addition to one unfinished live download. Updated assertions require pause of both and resume of just one. Original recovery assertions retained.
- Node selection helper (200 iterations, synthetic IDs, no React or IPC) median / p95 milliseconds at 100 rows 0.007 / 0.028, 1,000 rows 0.036 / 0.157, 5,000 rows 0.207 / 0.414. Local development machine under build load. These are not end-to-end latency measurements.

## MD-068 & MD-075 · Stopmark, Dialog Focus, Shortcuts, and Persistent Scheduler (local Linux, no push)

- **Baseline check on `3c0e5c08f`:** `MAGLEV_QUEUE_SMOKE=1 bash scripts/desktop/archive-smoke.sh` passed; `bash scripts/desktop/archive-smoke.sh` passed (`202 exact files and two stable receipts`, `shutdown ms: 108`). Pending Codex doc edits committed cleanly as `a747b13a9`.
- **Implementation:**
  - `desktop/engine/queue.rs` & `desktop/engine/mod.rs`: persistent `http-stopmark.json` (`load_stopmark`, `save_stopmark`, `Desktop::stopmark`, `Desktop::set_stopmark`, `clear_stopmark_if`, `check_stopmark` in `tick()`). Triggers persistent `QueueMode::Stopped` when target completes, clears on cancel/remove, fails closed on corrupt policy.
  - `desktop/engine/scheduler.rs`: pure in-process scheduler (`SchedulerConfig`, `ScheduleRule`, `ScheduleAction`, `LocalClock` via `libc::localtime_r` on Unix / `GetLocalTime`+`GetSystemTime` on Windows, `evaluate`, `step`, `next_transition`, zero new dependencies). Enforces `pause_all > lowest speed_cap > resume_queued`, midnight-spanning windows, DST spring-forward/fall-back guards, max 32 rules.
  - `desktop/gui/src-tauri/src/main.rs`: `Action::Stopmark`, `stopmark` & `next_schedule` in `Session::view()`, `prefs.scheduler` (`#[serde(default)]`), in-process 15s Tokio loop with atomic `scheduler-state.json` ownership & `baseline_torrent_rate` (never overrides manual pauses, disabled/skipped, user Stop All, or stopmarks; never initializes torrent peers).
  - `desktop/gui/ui/src/{Dialog,Rows,SettingsPane,main,model,style}.*`: `Dialog.tsx` focuses first text/URL input instead of Close (`×`) and aligns About to `0.4.0-dev.1`; row `■` stopmark badge + status bar pill + context menu toggle; context menu `max-height: min(540px, calc(100vh - 16px))`; compact `Settings → Schedule` & `Keyboard shortcuts` fieldsets.
- **Verification (Linux, offline, locked, `-j 2`):**
  - `scripts/desktop/check.sh`: core **`1,275/1,275`** (`47.93s`), `desktop-cli` **`1,333/1,333`** (`53.74s`, incl. `stopmark_persists_triggers_stopped_and_clears_safely` + 5 `scheduler::tests::*`).
  - Android/JNI default `cargo check`: exit `0` (`5` baseline warnings).
  - CLI unit tests (`--bin maglev`): **`5/5`** (`0.00s`); `scripts/desktop/test-cli.py`: **passed** (all 12 acceptance stages).
  - GUI `browser::` tests: **`17/17`** (`0.01s`).
  - UI `model.test.mjs`: **`12/12`** (`191.2 ms`); `tsc --noEmit && vite build`: exit `0` (`2.56s`).
  - Release `maglev-desktop` build (`43,355,112` B): exit `0` (`2m31s`, zero new warnings).
  - `MAGLEV_QUEUE_SMOKE=1 bash scripts/desktop/archive-smoke.sh`: **passed**.
  - `bash scripts/desktop/archive-smoke.sh`: **passed** (`202 exact files and two stable receipts`, `shutdown ms: 108`).
  - `scripts/desktop/browser/smoke.sh` (release GUI): `HTTP_SMOKE_OK`, `BLOCKING_SMOKE_OK`, `TORRENT_SMOKE_OK` (`alongside 12 315.1 14.79`).
  - Targeted Xvfb E2E: `http-stopmark.json` written + row `■` badge + status bar pill; `Restart with new URL…` received immediate keyboard input in `New URL` field; `Settings → Schedule` and `Keyboard shortcuts` verified visually at `1366×768` and `960×600`.
  - `scripts/desktop/test-backup.py`: **`1/1`** (`0.476s`); `scripts/desktop/test-package-windows-qa.py`: **`2/2`** (`2.369s`); `git diff --check` & privacy check clean.
- **Unverified / deferred:** Windows MSVC compilation/runtime for MD-068/MD-075 pending authorized CI run; live multi-rule torrent cap reversion inside GUI session not yet exercised end-to-end; `D-004`, `D-005`, `D-006`, `D-008`, `D-009` remain open.

## Hosted CI follow-up (`69d68967f` → `b46c9e303`) & handoff to Codex

- `69d68967f`: `Desktop GUI` [`53117238006`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53117238006) **success** (Linux & Windows Server 2025 MSVC); `Desktop Rust` [`53117238057`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53117238057) Linux **success**, Windows **1,317/1,318** (`slow_consumer_receives_terminal_events_and_never_blocks_shutdown` dropped `Shutdown`).
- `bbb1bcb22` (`EventHub::send_event` reserves 2 tail slots for `Completed | Failed | Shutdown` when `buffer >= 8`): `Desktop GUI` [`53119150354`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53119150354) **success** (Linux & Windows); `Desktop Rust` [`53119150391`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53119150391) Linux **success**, Windows **1,317/1,318** (`slow_consumer` **passed**, `stopmark_persists_triggers_stopped_and_clears_safely` failed `assertion failed: !out.join("second.bin").exists()`).
- `f44ce5a5c` (`stopmark_id` checked for `Finished` in `govern.rs`): `Desktop GUI` [`53121187459`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53121187459) **success** (Linux & Windows); `Desktop Rust` [`53121187428`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53121187428) Linux **success**, Windows **1,317/1,318** (same `stopmark` assertion).
- `b46c9e303` (`40 ms`/chunk + wait for `first` to hold slot 1): `Desktop Rust` [`53122396462`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53122396462) Linux **success**, Windows core **`1,260/1,260`**, `desktop-cli` **1,317/1,318** (same `stopmark` line 2236 assertion). `Desktop GUI` [`53122396437`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53122396437) Linux **success**, Windows `in_progress` at handoff.
- **Note:** two parallel default-interval `gh run watch` loops triggered a brief GitHub API secondary rate limit; always use `--interval 30` or single checks.
- **Local unpushed fix:** `Downloads::stopmark_holds(&self, id)` checks `t != id && matches!(self.state_of(&t), Some(State::Verifying | State::Finished))` under `start_lock` in both `govern.rs` and `transfer.rs` (`Event::ProbeOk`). Root cause: `active_count()` (`dispatch.rs:190`) counts `Downloading` only, not `Verifying`, letting `second.bin` slip in while `first.bin` hashed. Stopped pushing/rerunning CI per user instruction; handed off to Codex.

### MD-076 · Linux reliability
Read-only GitHub checks for commits 69d68967f, bbb1bcb22, f44ce5a5c, b46c9e303 respectively: Rust 53117238057 / 53119150391 / 53121187428 / 53122396462 failed. GUI 53117238006 / 53119150354 / 53121187459 / 53122396437 succeeded. Last Rust failure confirmed in Windows MSVC logs at tests.rs:2236. No new hosted runs.

Two stopmark tests passed in 21 successive runs (Cargo plus 20 direct binary runs). Synthetic interposition exercises stale ProbeOk and SlotFree for Verifying and Finished and checks mismatch release. Loopback fixture separates cancelled and queued names, checks target requests, contents, zero held bytes, manual pause and restart. It does not prove the historical failing interleaving. Event saturation and late subscription test passed. scripts/desktop/check.sh passed locked check, 1275 core and 1336 desktop tests in parallel. Locked GUI Rust tests passed 18 including cap restoration. Node model.test.mjs passed. Backup fixture passed. Windows QA tooling passed 2 on Linux with loopback access after restricted self-test failed. No physical Windows, GUI interaction, release build, JNI or CLI acceptance evidence for this revision.

## MD-077..079 · Scheduler GUI, Browser Files Discovery & Torrent Space Comparison (local Linux, no push)

- **MD-077 (scheduler GUI overrides + restart, `dade9d411` release binary on Xvfb):**
  - Seeded active `speed_cap` (`300_000` B/s) + `pause_all` window -> initial `http-queue.json = "paused"`, `applied_pause: true`, `applied_http_cap: true`, status bar `HTTP paused` + `Cap: 300.0 kB/s`.
  - Manual `Resume All` -> `http-queue.json = "running"`, `applied_pause: false`, `applied_http_cap: true`.
  - Close & restart inside same window -> stayed `"running"` (not re-paused) and restored `Cap: 300.0 kB/s`.
  - Manual `Stop All` + restart -> persisted `"stopped"`.
- **MD-078 (Browser `Files` discovery & LinkGrabber handoff):**
  - Added pure Rust `desktop/gui/src-tauri/src/browser_discovery.rs` (`500` items / `1 MiB` byte budget, generation invalidation on navigation/destroy, exact observed HTTP method tracking, tainted redirect & unsafe scheme rejection, `.m4s`/chrome suppression, distinct signed queries, `None` for unknown lengths, opaque UI IDs only).
  - Wired `WebResource` observers before navigation and a floating trusted GTK `Files (N)` popover in `browser_linux.rs` (type/ext/sort/`Hide <100 kB`, `Refresh`, `Clear`, per-row `Review` resolving opaque ID only on click into existing review banner -> LinkGrabber without cookies or probing).
  - Loopback Xvfb fixture: `7` page requests (`GET /`, `GET /file.zip?sig=alpha` 150 kB, `GET /file.zip?sig=beta` chunked/unknown, `POST /export.zip` attachment, `GET /master.m3u8`, `GET /seg01.m4s`, `GET /linux.torrent`) yielded **exact `Files (4)`**; popover rendered both `file.zip` rows (one `Unknown`, one `150 kB`), `master.m3u8` (`Stream`), `linux.torrent` (`Torrent`) with zero raw `sig=` queries in UI or logs; `Hide <100 kB` & `Clear` verified visually; server log stayed `7 == 7` (zero hidden probes).
- **MD-079 (torrent selection):** `torrentSpaceStatus()` in `model.ts`, `aria-checked="mixed"` on `TreeView` folder checkboxes, inline `Selected vs Available` status in `TorrentDialog.tsx`.
- **Verification (Linux, offline, locked, `-j 2`):**
  - `model.test.mjs`: **`13/13`** (`330.8 ms`); `tsc --noEmit && vite build`: exit `0` (`2.76s`).
  - `maglev-desktop` `browser::` + `restart_restores_only`: **`21/21`** (`0.02s`, incl. 3 new `browser::discovery::tests::*`, zero new warnings).
  - Release `maglev-desktop` build: exit `0` (`1m46s`, zero new warnings).
  - `browser/smoke.sh` (release GUI): `HTTP_SMOKE_OK`, `BLOCKING_SMOKE_OK`, `TORRENT_SMOKE_OK`.
  - `MAGLEV_QUEUE_SMOKE=1` & `archive-smoke.sh`: passed (`202 exact files and two stable receipts`, `shutdown ms: 110`).
  - `test-backup.py`: **`1/1`** (`0.476s`); `git diff --check` & privacy check clean.
- **Open / unverified:** `D-004`, `D-005`, `D-006`, `D-008`, `D-009`, `D-010` remain open; Windows browsing stays disabled by default; no pushes or hosted CI runs performed.

### MD-080/081
Published 03457bc2f after 70 focused Rust and 22 GUI tests on Linux. Windows evidence pending review. Later local Linux debug browser aborted on the null initial sent-request redirect. Native optional signal decoding fixed the crash. Local LinkGrabber tests 5 passed, GUI Rust 23 passed. Disposable Xvfb discovery smoke verified explicit HEAD, three staged records, distinct queries, omitted POST and fragment, and shutdown. Compact 960x600 screenshot showed 43008 B and three staged. This is not a Windows UI test.

## MD-080..083 · Antigravity takeover, hosted `533691b52` qualification, tray & notifications

- **Hosted CI on `533691b5267266e47cc3e7f0bde984b864dc73d0` (attempt 1, `rustc 1.100.0`, no extra pushes):**
  - `Desktop Rust` [`53172575562`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53172575562): **success** on Ubuntu 24.04 (`cargo check exit 0`, core `1,275/1,275` in `69.99s`, `desktop-cli` `1,336/1,336` in `81.36s`) and Windows Server 2025 MSVC (`cargo check exit 0`, core `1,260/1,260` in `94.63s`, `desktop-cli` `1,320/1,320` in `129.55s`). Both `D-010` tests (`stopmark_persists_triggers_stopped_and_clears_safely`, `stopmark_rechecks_stale_admission_at_commit`), `slow_consumer_receives_terminal_events_and_never_blocks_shutdown`, `concurrent_queue_advancement_collisions_and_events`, all 5 `scheduler::tests::*`, all `archives::tests::*`, `linkgrabber::tests::*`, `global_http_limit_throttles_aggregate_and_updates_live`, and `torrent_saved_history_visible_before_session_init` passed on both OSes. (`03457bc2f` run `53170857309` had already passed both D-010 tests on Windows; only the fixture race fixed in `533691b52` failed there.)
  - `Desktop GUI` [`53172575415`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53172575415): **success** on Linux (`binary_bytes=43386184`, `model.test.mjs` `13/13`) and Windows Server 2025 MSVC (`binary_bytes=26370048`, `webview2_exp_bytes=28077568`, `SELF_TEST_OK`, `hosted_webview2_runtime=158.0.4370.61`, `pe_icon_present=True`, `model.test.mjs` `13/13`). Hosted WebView2 probe: `"status": "passed"`, `navigation_ok -> controller_closed -> waiting_for_browser_exit -> browser_exited -> profile_removed`, `exit: 0`, `profile_remaining: false`. All 5 `SHA256SUMS` manifests verified `OK` (`desktop-gui-linux`, `desktop-gui-windows`, `desktop-windows-webview2-test`, `desktop-cli-linux`, `desktop-cli-windows`). Physical Windows 10 runtime remains `NOT_RUN_ON_HOSTED_CI`.
- **MD-082 (`e8ddf478d`, opt-in system tray):** Reviewed Codex's `tray.rs`, fixed `md.quit` flag reset when `w.close().is_err()`, improved decimal SI speed label (`HTTP · idle` / `kB/s` / `MB/s`), added `trap` cleanup to `tray-smoke.sh`, and ran `rustfmt --edition 2021`.
- **MD-083 (`01c998312`, opt-in Linux DBus notifications):** Zero new crates (uses existing `gtk::gio` with `NO_AUTO_START` + `500 ms` timeout on a worker thread), defaults OFF, quiet mode, batch grouping, `2 s` dedup cooldown, startup seed with zero history replay, and filename-only sanitization. Windows/non-Linux stays a clean no-op pending future toast integration.
- **Local verification at `01c998312` (Linux, offline, locked, `-j 2`):**
  - `maglev-desktop` `notify::` + `browser::`: **`26/26`** (`0.01s`, zero new warnings).
  - `model.test.mjs`: **`13/13`** (`206.3 ms`); `tsc --noEmit && vite build`: exit `0` (`2.04s`).
  - Release `maglev-desktop` (`44,193,920` B, `3m01s`): **all 8 smoke modes passed**: `TRAY_SMOKE_OK`, `NOTIFY_SMOKE_OK`, `HTTP_SMOKE_OK`, `BLOCKING_SMOKE_OK`, `TORRENT_SMOKE_OK` (`alongside 12 300.3 13.32`), `DISCOVERY_SMOKE_OK` (visual screenshots verified at `1366×768` & `960×600`), `MAGLEV_QUEUE_SMOKE=1`, `archive-smoke.sh` (`202 exact files and two stable receipts`, `shutdown ms: 108`).
  - Release memory (`D-005`): idle `main` `250.5 MiB` PSS (`3` procs, `0.5%` CPU), `first` `255.5 MiB`, 3 `tabs` `334.0 MiB` (`18` procs), `forward` `337.4 MiB`, `handoff` `337.2 MiB`, `alongside` browser+torrent `300.3 MiB` (`12` procs, `13.32%` CPU).
  - `scripts/desktop/check.sh`: `cargo check exit 0`, core **`1,275/1,275`** (`48.37s`), `desktop-cli` **`1,337/1,337`** (`54.75s`).
  - Android/JNI default `cargo check`: exit `0` (`5` baseline warnings). CLI unit tests (`--bin maglev`): **`5/5`** (`0.00s`).
  - `test-backup.py`: **`1/1`** (`0.501s`); `test-package-windows-qa.py`: **`2/2`** (`3.146s`); `WINDOWS-DEVELOPMENT.md` privacy check clean.
- **Open / unverified:** `D-004`, `D-005`, `D-006`, `D-008`, `D-009` remain open; `D-010` is hosted verified; Windows compilation/runtime of `e8ddf478d` (`tray-icon`) & `01c998312` (`notify.rs`) pending next authorized push; physical Windows 10 testing remains deferred.

## MD-084..086 · Linux developer integration

Source a67901ecf, expanded fixture 60db83d18. Two build jobs, locked offline Rust. scripts/desktop/check.sh passed check and 1,275 core tests then stopped with exit 143 during desktop compilation. The same desktop-cli library command separately passed 1,337 tests. GUI debug build and 28 Rust tests passed, including five notification tests. Native host 3, extension Node 3, frontend model 13 passed. TypeScript and Vite production build passed. Windows package fixtures 2 passed on Linux with loopback access after restricted run failed. Backup fixture passed. Host formatting and bridge rustfmt clean.

Disposable Xvfb 1366×768 Firefox popup, actual debug host and GUI passed IPC_OK, FIREFOX_STAGE_OK and DISCONNECT_OK. Verified manifest install/check/remove in test HOME for five browsers, both caller formats, ID conflict/replay, unsafe file rejection, two initial staged records plus two unique browser selections, unknown status, zero ZIP/PDF requests and empty download directory. Inspected Firefox context entry and LinkGrabber screenshot. Context activation and magnet UI still need separate tests. Portal FUSE initialization warnings appeared in Xvfb. No dependency on the portal was tested.

One debug run including host process startup measured median 1.88 ms over 20 status calls, single stage 2.88 ms and 100 links 13.59 ms. Both repeated batches reported only duplicates. These are local observations. No release resource baseline, large-page timing, full eight-mode smoke rerun, Chromium runtime, Windows or hosted evidence for these commits. Checkpoint a67901ecf independently verified on the external drive.

Default JNI check, CLI unit tests (5/5) and scripts/desktop/test-cli.py against the freshly built debug binary passed, including partial reuse, restart, collision, cancellation and concurrent recovery.
