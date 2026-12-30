#!/usr/bin/env bash
# User-local, rootless uninstaller for Maglev Desktop.
# Removes only files installed by install-linux-user.sh and preserves all
# application data, settings, and download history.
set -euo pipefail

if [[ "$(id -u)" -eq 0 ]]; then
  echo "Refusing to run as root; uninstall-linux-user.sh is user-local only." >&2
  exit 1
fi

PREFIX="${PREFIX:-$HOME/.local}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$DATA_HOME/applications"
ICON_ROOT="$DATA_HOME/icons/hicolor"
MANIFEST_DIR="$DATA_HOME/maglev-desktop"
MANIFEST="$MANIFEST_DIR/install-manifest.txt"

if [[ -f "$MANIFEST" && ! -L "$MANIFEST" ]]; then
  while IFS= read -r target; do
    [[ -z "$target" ]] && continue
    # Only delete paths inside PREFIX/bin, APP_DIR, or ICON_ROOT.
    case "$target" in
      "$PREFIX/bin/maglev-desktop"|\
      "$APP_DIR/org.maglev.desktop.desktop"|\
      "$ICON_ROOT/"*/apps/org.maglev.desktop.png|\
      "$ICON_ROOT/"*/apps/org.maglev.desktop.svg)
        rm -f "$target"
        ;;
      *)
        echo "Skipping unexpected manifest entry: $target" >&2
        ;;
    esac
  done <"$MANIFEST"
  rm -f "$MANIFEST"
else
  # Fallback to exact known owned paths only.
  rm -f "$PREFIX/bin/maglev-desktop" "$APP_DIR/org.maglev.desktop.desktop"
  find "$ICON_ROOT" -type f \( -name 'org.maglev.desktop.png' -o -name 'org.maglev.desktop.svg' \) -delete 2>/dev/null || true
fi

rmdir "$MANIFEST_DIR" 2>/dev/null || true
if [[ -d "$ICON_ROOT" ]]; then
  find "$ICON_ROOT" -mindepth 1 -type d -empty -delete 2>/dev/null || true
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1 && [[ -d "$ICON_ROOT" ]]; then
  gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1 && [[ -d "$APP_DIR" ]]; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "Removed Maglev Desktop user-local integration files. App data and download history preserved."
