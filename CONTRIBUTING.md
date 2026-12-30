# Contributing to Maglev Desktop

Start with [setup](docs/desktop/GETTING_STARTED.md) and [the platform matrix](docs/desktop/DEVELOPMENT_STATUS.md). Check the [known issues](docs/desktop/KNOWN_ISSUES.md) before investigating a failure. For sensitive reports use [the security policy](SECURITY.md).

1. Work from `desktop-dev` in your fork. Use a short topic branch. Check the base repository in GitHub’s comparison screen carefully. Desktop changes belong in `Kishore-kumar-007/Maglev-Desktop`, base `desktop-dev`.
2. Describe a single observable outcome. For a bug, give a reproduction with generated files. If issues are disabled, include that context in the proposed change.
3. Follow existing Rust, TypeScript and CSS conventions. Keep engine code independent of Tauri. Run rustfmt on touched Rust files, preserve local UI conventions and avoid repository-wide formatting. Explain vendored changes in the corresponding patch notes.
4. Run [targeted tests](docs/desktop/TESTING.md) first. Add regression coverage for changed behavior. Include exact commands, results, skipped platforms and any unresolved failures. Give before/after screenshots for visual changes.
5. Review the diff for state files, tokens, usernames, binaries and dependency churn. Use small conventional commits such as `fix(desktop): preserve paused state after restart`. Keep the PR focused.

Never use real download history or public swarms as test fixtures. Recheck cancellation, restart and collisions for storage changes. Preserve Android defaults, JNI and the existing CLI. Identify Android impact explicitly when changing shared Rust code. Never add signing material or publish builds as part of a contribution.

The [project context](docs/desktop/PROJECT_CONTEXT.md) maps entry points for people and coding assistants. Review generated changes yourself. Follow the [code of conduct](CODE_OF_CONDUCT.md). Android-only contributions should follow the [upstream contribution guide](https://github.com/Kaos599/Maglev/blob/main/CONTRIBUTING.md).
