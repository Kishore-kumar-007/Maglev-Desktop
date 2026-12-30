# Maglev Desktop engineering context

For contributors and assistants including Codex, Antigravity, Claude and OpenCode. This is the independent desktop fork of [Maglev](https://github.com/Kaos599/Maglev). The desktop base is `desktop-dev`. Read [AGENTS.md](../../AGENTS.md) and any applicable nested instructions. Never take over a checkout with another active writer.

| Start here | Responsibility |
| --- | --- |
| [Desktop adapter](../../desktop/engine/mod.rs) and [events](../../desktop/engine/events.rs) | Ownership, scheduling, snapshots, shutdown |
| [Core HTTP driver](../../native/maglev-core/src/http_dl/driver.rs) | Persistent transfers, ranges, recovery and integrity |
| [LinkGrabber](../../desktop/engine/linkgrabber.rs) and [catalog](../../desktop/engine/catalog.rs) | Staging, packages and targets |
| [Torrent adapter](../../desktop/engine/torrents.rs) | Lazy session, metadata, storage and policy |
| [CLI](../../desktop/cli/main.rs) | Foreground commands and interruption |
| [Native GUI](../../desktop/gui/src-tauri/src/main.rs) and [UI](../../desktop/gui/ui/src/main.tsx) | Tauri commands, React workspaces and subscriptions |

Start from [public evidence](DEVELOPMENT_STATUS.md). The CLI, queue, GUI, LinkGrabber and native torrent milestones lead up to 0.3. The Linux browser is experimental on desktop-dev. See [browser isolation](BROWSER.md) and the native host’s browser_linux.rs. Keep Windows browsing disabled pending native isolation tests. Check for actual source before assuming a roadmap feature exists.

- Inspect the branch, HEAD, staged and unstaged diffs and untracked files first. Respect existing work. Record the task, scope and intended check in the agreed workspace. No automatic publication.
- Keep the root Expo application, Android modules, signing, JNI defaults and upstream licenses intact. Do not use root npm installation for the desktop UI. Preserve JNI-disabled builds and explain shared engine changes.
- Reuse the adapter. Never create an independent writer, duplicate database or second HTTP engine. Preserve manual pause, collision guards and file ownership rules.
- Use disposable fixtures. No live secrets, public swarms, private machine instructions or real user files. Treat metadata and browser content as untrusted.
- Start with [setup](GETTING_STARTED.md) and [focused tests](TESTING.md). Record what compiled, what ran and what remains unverified. Keep host-specific notes outside public contributions.

[Architecture](ARCHITECTURE.md) · [Open issues](KNOWN_ISSUES.md) · [Contribution workflow](../../CONTRIBUTING.md)
