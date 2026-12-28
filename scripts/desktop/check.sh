#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/../.."
rustc -Vv
cargo -V
result=0
for action in check test; do
    status=0
    cargo "$action" --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features || status=$?
    echo "cargo $action exit $status"
    if (( status )); then result=$status; fi
done
status=0
cargo test --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --lib || status=$?
echo "cargo test desktop-cli lib exit $status"
if (( status )); then result=$status; fi
exit "$result"
