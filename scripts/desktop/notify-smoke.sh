#!/usr/bin/env bash
# Run only against an isolated X server and session bus.
set -eu
cd "$(dirname "$0")/../.."
exec xvfb-run -a -s "-screen 0 1366x768x24 -nolisten tcp" dbus-run-session -- bash -seu <<'FIXTURE'
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
echo "Disposable notify fixture: $D"
export HOME="$D" GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
export MAGLEV_STATE_DIR=$D/state XDG_CONFIG_HOME=$D/config XDG_DATA_HOME=$D/data XDG_CACHE_HOME=$D/cache XDG_STATE_HOME=$D/local
mkdir -p "$D/state" "$D/Downloads"
cc scripts/desktop/browser/close.c -o "$D/close" -lX11
python3 scripts/desktop/notify-fixture.py
FIXTURE
