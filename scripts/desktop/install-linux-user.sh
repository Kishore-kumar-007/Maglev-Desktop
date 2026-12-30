#!/usr/bin/env bash
# User-local, rootless desktop integration installer for Maglev Desktop.
# Usage: scripts/desktop/install-linux-user.sh [path-to-maglev-desktop-binary]
# Override targets for disposable testing via PREFIX (default ~/.local) and
# XDG_DATA_HOME (default ~/.local/share).
set -euo pipefail

if [[ "$(id -u)" -eq 0 ]]; then
  echo "Refusing to run as root; install-linux-user.sh is user-local only." >&2
  exit 1
fi

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN_SRC="${1:-$REPO_ROOT/desktop/gui/src-tauri/target/release/maglev-desktop}"
PREFIX="${PREFIX:-$HOME/.local}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_DIR="$PREFIX/bin"
APP_DIR="$DATA_HOME/applications"
ICON_ROOT="$DATA_HOME/icons/hicolor"
MANIFEST_DIR="$DATA_HOME/maglev-desktop"
MANIFEST="$MANIFEST_DIR/install-manifest.txt"
DESKTOP_SRC="$REPO_ROOT/desktop/linux/org.maglev.desktop.desktop"
HICOLOR_SRC="$REPO_ROOT/desktop/linux/hicolor"

if [[ ! -f "$BIN_SRC" || -L "$BIN_SRC" || ! -x "$BIN_SRC" ]]; then
  echo "Binary missing, symlinked, or not executable: $BIN_SRC" >&2
  exit 1
fi
if [[ ! -f "$DESKTOP_SRC" || ! -d "$HICOLOR_SRC" ]]; then
  echo "Missing desktop entry or hicolor icons under $REPO_ROOT/desktop/linux" >&2
  exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_ROOT" "$MANIFEST_DIR"
TMP_MANIFEST="$(mktemp "$MANIFEST_DIR/.manifest.XXXXXX")"
trap 'rm -f "$TMP_MANIFEST"' EXIT

# Copy binary atomically.
BIN_DST="$BIN_DIR/maglev-desktop"
if [[ -L "$BIN_DST" ]]; then
  echo "Refusing to overwrite symlink: $BIN_DST" >&2
  exit 1
fi
cp -f "$BIN_SRC" "$BIN_DST.tmp"
chmod 0755 "$BIN_DST.tmp"
mv -f "$BIN_DST.tmp" "$BIN_DST"
printf '%s\n' "$BIN_DST" >>"$TMP_MANIFEST"

# Copy Apex icon variants without touching unrelated icons.
while IFS= read -r -d '' src_icon; do
  rel="${src_icon#"$HICOLOR_SRC/"}"
  dst_icon="$ICON_ROOT/$rel"
  if [[ -L "$dst_icon" ]]; then
    echo "Refusing to overwrite symlink: $dst_icon" >&2
    exit 1
  fi
  mkdir -p "$(dirname "$dst_icon")"
  install -m 0644 "$src_icon" "$dst_icon"
  printf '%s\n' "$dst_icon" >>"$TMP_MANIFEST"
done < <(find "$HICOLOR_SRC" -type f \( -name 'org.maglev.desktop.png' -o -name 'org.maglev.desktop.svg' \) -print0 | sort -z)

# Copy desktop entry with explicit Exec pointing to the installed binary.
DESKTOP_DST="$APP_DIR/org.maglev.desktop.desktop"
if [[ -L "$DESKTOP_DST" ]]; then
  echo "Refusing to overwrite symlink: $DESKTOP_DST" >&2
  exit 1
fi
TMP_DESKTOP_DIR="$(mktemp -d "$APP_DIR/.maglev-desktop.XXXXXX")"
TMP_DESKTOP="$TMP_DESKTOP_DIR/org.maglev.desktop.desktop"
trap 'rm -f "$TMP_MANIFEST"; rm -rf "$TMP_DESKTOP_DIR"' EXIT
python3 - "$DESKTOP_SRC" "$TMP_DESKTOP" "$BIN_DST" <<'PY'
from pathlib import Path
import sys
src, dst, bin_path = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
# Quote Exec safely per Desktop Entry spec.
escaped = bin_path.replace("\\", "\\\\").replace('"', '\\"').replace("$", "\\$").replace("`", "\\`")
exec_line = f'Exec="{escaped}"' if any(c in bin_path for c in ' \t"\'\\$`') else f'Exec={bin_path}'
lines = []
for line in src.read_text().splitlines():
    if line.startswith("Exec="):
        lines.append(exec_line)
    else:
        lines.append(line)
dst.write_text("\n".join(lines) + "\n")
PY
chmod 0644 "$TMP_DESKTOP"
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$TMP_DESKTOP"
fi
mv -f "$TMP_DESKTOP" "$DESKTOP_DST"
rmdir "$TMP_DESKTOP_DIR"
printf '%s\n' "$DESKTOP_DST" >>"$TMP_MANIFEST"

mv -f "$TMP_MANIFEST" "$MANIFEST"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "Installed Maglev Desktop user-locally:"
echo "  Binary:  $BIN_DST"
echo "  Desktop: $DESKTOP_DST"
echo "  Icons:   $ICON_ROOT"
