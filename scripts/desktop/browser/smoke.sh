#!/usr/bin/env bash
# Run from repository root. Only send input to a fresh isolated X server.
set -eu
exec xvfb-run -a -s "-screen 0 1366x768x24 -nolisten tcp" dbus-run-session -- bash -seu -- "$(dirname "$0")" "${1:-http}" <<'ISOLATED'
D=$(mktemp -d)
echo "Fixture captures and diagnostics in $D"
tools=$1
cc "$tools/close.c" -o "$D/close" -lX11
export HOME=$D/profile GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
export MAGLEV_STATE_DIR=$HOME/state XDG_CONFIG_HOME=$HOME/config XDG_DATA_HOME=$HOME/data XDG_CACHE_HOME=$HOME/cache XDG_STATE_HOME=$HOME/local
mkdir -p "$HOME/Downloads"
python3 "$tools/fixture.py" >"$D/port" 2>"$D/requests" &
server=$!
desktop/gui/src-tauri/target/debug/maglev-desktop >"$D/log" 2>&1 &
pid=$!
trap 'kill "$pid" "$server" 2>/dev/null || true' EXIT
shot(){ sleep .5; ffmpeg -nostdin -loglevel error -y -f x11grab -video_size 1366x768 -i "$DISPLAY" -frames:v 1 "$D/$1.png"; }
click(){ xdotool mousemove "$1" "$2" click 1; sleep .3; }
sleep 3
main=$(xdotool search --onlyvisible --name 'Maglev Desktop'|head -1)
xdotool windowmove "$main" 0 0 windowsize "$main" 1366 768 windowfocus "$main"
measure(){ python3 "$tools/measure.py" "$pid" "$1" >>"$D/metrics"; }
: >"$D/metrics"
shot main
if [[ $2 == --torrent ]]; then
python3 scripts/desktop/torrent-fixture.py >"$D/torrent" 2>"$D/torrentlog" &
peer=$!
trap 'kill "$pid" "$server" "$peer" 2>/dev/null || true' EXIT
click 313 49
click 550 18
shot preferences
click 806 529
click 121 18
click 681 360
xdotool type --delay 9 "$(sed -n '2p' "$D/torrent")"
click 918 440
sleep 2
shot preview
click 547 586
click 933 628
sleep 2
shot active
click 424 48
sleep 1
browser=$(xdotool search --onlyvisible --name 'Maglev Desktop .* Browser'|head -1)
xdotool windowfocus "$browser"
xdotool type --delay 12 "http://127.0.0.1:$(cat "$D/port")/"
xdotool key Return
xdotool windowsize "$browser" 960 600 windowmove "$browser" 0 0
sleep 1
grep -q 'GET /probe/absent ' "$D/requests"
shot together
measure alongside
"$D/close" "$browser"
sleep 1
shot after
for attempt in {1..70}; do
    if python3 - "$HOME/Downloads/Field survey" <<'CHECK'
import sys
from pathlib import Path
root = Path(sys.argv[1])
for path, size in [('Maps/Elevation.dat', 12), ('Index.bin', 4)]:
    file = root / path
    if not file.is_file() or file.read_bytes() != bytes(range(256)) * (4096 * size):
        sys.exit(1)
CHECK
    then
        shot complete
        cat "$D/metrics"
        "$D/close" "$main"
        wait "$pid"
        trap - EXIT
        kill "$server" "$peer"
        exit 0
    fi
    sleep 1
done
echo "Loopback torrent did not complete with the expected bytes" >&2
exit 1
fi
measure main
click 433 48
sleep 1
shot first
measure first
tail -6 "$D/log"
browser=$(xdotool search --onlyvisible --name 'Maglev Desktop .* Browser' |head -1)
xdotool windowfocus "$browser"
visit(){ click 490 90; xdotool key ctrl+a; xdotool type --delay 12 "http://127.0.0.1:$(cat "$D/port")/$1"; xdotool key Return; sleep 1; }
visit ''
shot page
click 108 225
sleep .5
click 272 225
sleep 1
shot unsupported
grep -q 'POST /post ' "$D/requests"
grep -q 'GET /probe/permission-denied ' "$D/requests"
test -z "$(find "$HOME/Downloads" -type f -print -quit)"
xdotool key ctrl+comma
sleep 1
settings=$(xdotool search --onlyvisible --name "Browser preferences and sites" |head -1)
xdotool windowmove "$settings" 320 140 windowfocus "$settings"
shot sites
click 360 273
click 345 308
click 637 420
shot saved
xdotool key Escape
sleep .5
click 224 150
shot next
xdotool key alt+Left
shot back
xdotool key alt+Right
shot forward
xdotool key ctrl+r
sleep 1
measure forward
click 208 15
visit next
shot tabs
measure tabs
click 301 15
click 90 146
sleep 2
shot prompt
cat "$D/requests"
tail -8 "$D/log"
click 1170 126
shot handoff
measure handoff
test "$(grep -c 'GET /sample ' "$D/requests")" = 1
test -z "$(find "$HOME/Downloads" -type f -print -quit)"
click 1280 144
sleep 1
shot inspected
click 170 250
shot selected
click 74 197
sleep .6
click 61 47
shot transfer
click 420 48
sleep 1
browser=$(xdotool search --onlyvisible --name 'Maglev Desktop .* Browser' |head -1)
xdotool windowfocus "$browser"
visit ''
xdotool windowsize "$browser" 960 600 windowmove "$browser" 0 0
shot small
measure simultaneous
click 383 149
sleep 1
shot magnet
click 807 127
shot routed
measure repeat
test "$(grep -c 'GET /next ' "$D/requests")" -ge 2
grep -q "GET /probe/absent " "$D/requests"
if grep -Eq "GET /(probe/present|unexpected-popup)" "$D/requests"; then exit 1; fi
for attempt in {1..25}; do
    [[ -f $HOME/Downloads/sample.bin ]] && break
    sleep 1
done
python3 - "$HOME/Downloads/sample.bin" <<'PYTEST'
from pathlib import Path
import sys
if Path(sys.argv[1]).read_bytes() != bytes(range(256)) * 16384:
    raise SystemExit("Download content differs")
PYTEST
python3 - "$XDG_CONFIG_HOME" "$D/port" <<'PYSITES'
from pathlib import Path
import json, sys
site = "http://127.0.0.1:" + Path(sys.argv[2]).read_text().strip()
prefs = json.loads(next(Path(sys.argv[1]).rglob("sites.json")).read_text())
if prefs != {"remember": True, "recent": [site], "bookmarks": [site + "/"]}:
    raise SystemExit("Unexpected browser library")
PYSITES
if xdotool search --onlyvisible --name 'Maglev Desktop .* Browser'; then exit 1; fi
cat "$D/metrics"
echo 'Inspect back, forward, tabs, handoff and routed captures before reporting GUI results.'

click 797 444
click 420 48
sleep 1
browser=$(xdotool search --onlyvisible --name 'Maglev Desktop .* Browser' |head -1)
xdotool windowfocus "$browser"
visit ''
# GTK modal children receive the first close request.
"$D/close" "$browser"
for attempt in {1..50}; do
    xdotool search --onlyvisible --name "Maglev Desktop .* Browser" > /dev/null || break
    sleep .1
done
if xdotool search --onlyvisible --name "Maglev Desktop .* Browser"; then exit 1; fi
"$D/close" "$main"
for attempt in {1..50}; do
    kill -0 "$pid" 2>/dev/null || break
    sleep .2
done
if kill -0 "$pid" 2>/dev/null; then exit 1; fi
wait "$pid"
trap - EXIT
kill "$server"
ISOLATED
