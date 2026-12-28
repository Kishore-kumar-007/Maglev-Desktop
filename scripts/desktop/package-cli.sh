#!/usr/bin/env bash
# Run from the checkout root in Git Bash or Bash. Test the bytes being packaged.
set -euo pipefail
sha=$(git rev-parse HEAD)
host=$(rustc -Vv | tr -d '\r' | awk '/^host: / {print $2}')
test "$sha" = "${GITHUB_SHA:-$sha}"
test "$host" = "${HOST_TRIPLE:-$host}"
if ! git diff --quiet || ! git diff --cached --quiet; then
  echo "Refusing to package a dirty tracked working tree (HEAD=$sha)" >&2
  exit 1
fi
case "$host" in
  x86_64-unknown-linux-gnu) suffix=; name=maglev-linux-x86_64 ;;
  x86_64-pc-windows-msvc) suffix=.exe; name=maglev-windows-x86_64.exe ;;
  *) echo "Unsupported host $host" >&2; exit 1 ;;
esac
python_bin="${PYTHON:-}"
if [ -z "$python_bin" ]; then
  for candidate in python python3; do
    if command -v "$candidate" >/dev/null 2>&1 &&
       "$candidate" -c 'import sys; raise SystemExit(0 if sys.version_info >= (3, 11) else 1)' >/dev/null 2>&1; then
      python_bin="$candidate"
      break
    fi
  done
fi
test -n "$python_bin" || { echo "Python 3.11+ is required" >&2; exit 1; }
cargo build --locked --release -j 2 --manifest-path native/maglev-core/Cargo.toml \
    --no-default-features --features desktop-cli --bin maglev
cargo test --locked --release -j 2 --manifest-path native/maglev-core/Cargo.toml \
    --no-default-features --features desktop-cli --bin maglev
dest="desktop-package"
test ! -L "$dest" || { echo "Refusing symlinked $dest" >&2; exit 1; }
mkdir -p "$dest"
for owned in "$name" build.txt SHA256SUMS; do
  test ! -L "$dest/$owned" || { echo "Refusing symlinked $dest/$owned" >&2; exit 1; }
done
stage=$(mktemp -d "$dest/.stage.XXXXXX")
trap 'rm -rf "$stage"' EXIT
cp "native/maglev-core/target/release/maglev$suffix" "$stage/$name"
"$python_bin" scripts/desktop/test-cli.py "$stage/$name"
(
  cd "$stage"
  {
    echo "commit=$sha"
    echo "host=$host"
    echo "python=$("$python_bin" --version 2>&1)"
    "./$name" --version
    rustc -Vv
    cargo -V
  } > build.txt
  sha256sum "$name" build.txt > SHA256SUMS
  sha256sum -c SHA256SUMS
)
for owned in "$name" build.txt SHA256SUMS; do
  mv -f "$stage/$owned" "$dest/$owned"
done
(cd "$dest" && sha256sum -c SHA256SUMS)
