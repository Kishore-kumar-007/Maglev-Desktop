# Fork baseline

- Expected origin is https://github.com/Kishore-kumar-007/Maglev-Desktop.git
- Expected upstream is https://github.com/Kaos599/Maglev.git

Compare repository identities across SSH and HTTPS forms. Record the original fork point if verifiable separately from the local starting commit. Review CI triggers, Android release keys, update metadata and vendor patches before changing dependency versions. Preserve license notices. Review upstream changes in focused diffs and rerun affected tests before integrating anything.

## MD-002 · 2026-12-28

GitHub repository metadata confirms fork=true and parent/source Kaos599/Maglev. Origin HTTPS omits .git. Added upstream locally without fetching. Checkout base main = origin/main = 7148be44ba77cec3b0fb4d9a60d6e3652b7a110d, distinct from origin/dev (a0d4dcff4). Historical fork point unknown. No prior project skills or nested AGENTS found.

Arch rustc and Cargo 1.100.1, LLVM 23.1.7, only x86_64-unknown-linux-gnu in sysroot, no rustup. Native core pins 1.100.0 with three Android targets. Run from repository root and record the actual host compiler. One v4 Cargo.lock in native/maglev-core covers the 2021 cdylib/rlib and three path patches.

ci.yml pushes target main/dev with path exclusions, plus PRs, manual and scheduled runs. Host tests disable defaults and separately exercise the verifier. _rust-android.yml is reusable. release-apk.yml takes v* pushes or manual dispatch. Keep desktop-v* separate and recheck before tagging. Preserve Android signing environment, update manifest and latest rules. Pages follows selected main paths, schedule and release workflows. Audit watches lockfile PRs, schedule and manual runs. PR evidence and cleanup are PR-driven. E2E, key checks and pull-release are manual. No desktop CI or tag created.
