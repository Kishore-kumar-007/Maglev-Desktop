#!/usr/bin/env bash
# Run from the checkout root in Git Bash or Bash. Test the bytes being packaged.
set -euo pipefail
sha=$(git rev-parse HEAD)
host=$(rustc -Vv | tr -d '\r' | awk '/^host: / {print $2}')
test "$sha" = "${GITHUB_SHA:-$sha}"
test "$host" = "${HOST_TRIPLE:-$host}"
case "$host" in
  x86_64-unknown-linux-gnu) suffix=; name=maglev-linux-x86_64 ;;
  x86_64-pc-windows-msvc) suffix=.exe; name=maglev-windows-x86_64.exe ;;
  *) echo "Unsupported host $host" >&2; exit 1 ;;
esac
cargo build --locked --release -j 2 --manifest-path native/maglev-core/Cargo.toml \
    --no-default-features --features desktop-cli --bin maglev
mkdir desktop-package
cp "native/maglev-core/target/release/maglev$suffix" "desktop-package/$name"
python scripts/desktop/test-cli.py "desktop-package/$name"
cd desktop-package
{
  echo "commit=$sha"
  echo "host=$host"
  "./$name" --version
  rustc -Vv
  cargo -V
} > build.txt
sha256sum "$name" build.txt > SHA256SUMS
sha256sum -c SHA256SUMS
