# Current handoff

Codex MD-008 on desktop-dev at 588585b4d, published 3ae4169d2. No pushes or tags. Preserve legacy history isolation and local hooks. Files desktop/{cli,engine}, core Cargo manifest/lock and HTTP driver, scripts/desktop/{test-cli.py,package-cli.sh} and desktop-ci.yml. See CLI.md and QA.md.

Build with cargo build --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --bin maglev. Test with python3 scripts/desktop/test-cli.py native/maglev-core/target/debug/maglev. Arch debug process tests including pause and kill recovery passed, desktop-enabled core passed 1272. D-004 remains. Native CLI CI pending.

Linux release package at 588585b4d passed acceptance and checksums. Next verify external checkpoint per RELEASE.md. No GUI or remote writes.
