# Current handoff

Writer released. MD-008 on desktop-dev, last implementation 588585b4d, published 3ae4169d2. No pushes or tags. Preserve legacy history isolation and local hooks. Files desktop/{cli,engine}, core Cargo manifest/lock and HTTP driver, scripts/desktop/{test-cli.py,package-cli.sh} and desktop-ci.yml. See CLI.md and QA.md.

Build with cargo build --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --bin maglev. Test with python3 scripts/desktop/test-cli.py native/maglev-core/target/debug/maglev. Arch debug process tests including pause and kill recovery passed, desktop-enabled core passed 1272. D-004 remains. Native CLI CI pending.

Linux release package at 588585b4d passed acceptance and checksums. External checkpoint-c93cd83b9 recovered c93cd83b9a7d86a4d3a4a215788118af5a16d331. HEAD is the subsequent documentation receipt. Next run scripts/desktop/workspace.sh and review git diff origin/desktop-dev..HEAD for MD-008c. No pushes, tags or GUI. Hosted executable checks require separate authorization.
