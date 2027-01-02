#!/bin/bash
set -eu
cd "$(dirname "$0")/../../.."
python3 desktop/extension/build.py
exec xvfb-run -a -s "-screen 0 1366x768x24 -nolisten tcp" dbus-run-session -- bash -seu <<'ISOLATED'
D=$(mktemp -d)
echo "Fixture: $D"
export HOME="$D" XDG_CONFIG_HOME="$D/config" XDG_CACHE_HOME="$D/cache" XDG_DATA_HOME="$D/data" XDG_STATE_HOME="$D/local" GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
export MAGLEV_STATE_DIR="$D/state" MAGLEV_BRIDGE_TEST_ID="test$$" MOZ_ENABLE_WAYLAND=0
mkdir "$D/Downloads" "$D/state" "$D/profile"
cc scripts/desktop/browser/close.c -o "$D/close" -lX11
python3 -u desktop/extension/tests/smoke.py
ISOLATED
