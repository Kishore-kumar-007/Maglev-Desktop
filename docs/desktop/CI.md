# Native desktop verification from Arch

Work on desktop-dev. An approved push to that branch runs Desktop Rust on ubuntu-24.04 x64 and windows-2025 x64 MSVC. Both select the core toolchain channel without installing Android targets. Failures stay independent. GitHub [manual dispatch](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_dispatch) requires the workflow on the default branch, currently main. The job guard requires desktop-dev even then. No main change is planned.

Each ephemeral [hosted runner](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) uses read-only contents, no persisted checkout credential and no signing environment. Only registry metadata and compressed crates are cached per triple and lock/toolchain hash. Two jobs per compiler, debug info and incremental outputs disabled to limit disk. The full named test log distinguishes platform::, takeover::, relocate::, HTTP and general tests. Compare Windows compiler failures separately from assertions. Native Windows Server does not prove Windows 10 hardware behavior, physical cross-drive moves, power loss or external drive disconnection.

## Commands from the root

Use authenticated gh on Arch. The helper only reads Kishore-kumar-007/Maglev-Desktop. Pick a run ID from list and an independently reviewed local commit. Omit --commit for HEAD only if it is the published SHA. For the first successful run use --commit 3ae4169d2.

```sh
scripts/desktop/ci.py list
scripts/desktop/ci.py sha ID --commit REV
scripts/desktop/ci.py watch ID --commit REV
scripts/desktop/ci.py failed ID --commit REV
scripts/desktop/ci.py download ID --commit REV
scripts/desktop/test-ci.py
scripts/desktop/check.sh
```

Watch polls every 15 seconds and exits nonzero on unsuccessful completion. Failed prints failed-step logs. Download writes current-attempt reports under a new temporary directory. Reports expire after seven days. Logs and reports may be public. Never put secrets in fixtures. After core success the workflow builds the locked release CLI and tests that executable in separate processes. Retrieve desktop-cli-HOST-SHA-ATTEMPT with download --kind cli. Check build.txt and run sha256sum -c SHA256SUMS before use. GitHub artifact downloads may require chmod +x maglev-linux-x86_64 on Linux.

## Inherited workflow audit

- ci.yml pushes main/dev with exclusions, PRs, dispatch and 02:17 UTC daily. PR APKs depend on target and label. Signing on main/dev pushes uses release-signing. Contents read, selected jobs actions read, cache pruning actions write. _rust-android.yml is callable only, contents read.
- release-apk.yml takes v* pushes or dispatch, uses release-signing, reads contents and reused actions, publish writes contents. pull-release.yml dispatch can write contents. check-signing-key.yml and check-update-key.yml are manual with contents read. e2e.yml is manual with actions and contents read.
- pages.yml listens to selected main pushes, Android release/pull completion, dispatch and 03:17 UTC daily. Contents read, Pages and OIDC write. audit.yml reads contents on lockfile PRs, dispatch and Monday 04:17 UTC. pr-evidence.yml reads contents on PRs. cache-cleanup.yml writes actions on closed PRs.
- No inherited push filter selects desktop-dev. A later PR can trigger Android CI and a Cargo.lock change can trigger audit. Schedules depend on default branch and fork settings. Fork workflows may be disabled or require approval, and upstream secrets do not follow a fork. Read-only API inspection found Actions enabled with all actions allowed. No settings changed.
