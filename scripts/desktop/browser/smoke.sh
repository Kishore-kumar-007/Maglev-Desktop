#!/usr/bin/env bash
# Run from repository root. Only send input to a fresh isolated X server.
set -eu
if [[ ${1:-} != --isolated ]]; then
    exec xvfb-run -a -s "-screen 0 1366x768x24 -nolisten tcp" dbus-run-session -- "$0" --isolated
fi
D=$(mktemp -d)
echo "Fixture captures and diagnostics in $D"
tools=$(dirname "$0")
export HOME=$D/profile GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
export MAGLEV_STATE_DIR=$HOME/state XDG_CONFIG_HOME=$HOME/config XDG_DATA_HOME=$HOME/data XDG_CACHE_HOME=$HOME/cache XDG_STATE_HOME=$HOME/local
mkdir -p "$HOME/Downloads"
python3 "$tools/fixture.py" >"$D/port" 2>"$D/requests" &
server=$!
desktop/gui/src-tauri/target/debug/maglev-desktop >"$D/log" 2>&1 &
pid=$!
trap 'kill "$pid" "$server" 2>/dev/null || true' EXIT
shot(){ sleep .5; ffmpeg -loglevel error -y -f x11grab -video_size 1366x768 -i "$DISPLAY" -frames:v 1 "$D/$1.png"; }
click(){ xdotool mousemove "$1" "$2" click 1; sleep .3; }
sleep 3
main=$(xdotool search --onlyvisible --name 'Maglev Desktop'|head -1)
xdotool windowmove "$main" 0 0 windowsize "$main" 1366 768 windowfocus "$main"
measure(){ python3 "$tools/measure.py" "$pid" "$1" >>"$D/metrics"; }
: >"$D/metrics"
shot main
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
click 420 48
sleep 1
browser=$(xdotool search --onlyvisible --name 'Maglev Desktop .* Browser' |head -1)
xdotool windowfocus "$browser"
visit ''
xdotool windowsize "$browser" 960 600 windowmove "$browser" 0 0
shot small
click 383 149
sleep 1
shot magnet
click 807 127
shot routed
measure repeat
# A single attachment request from WebKit. Review alone must never start another GET.
test "$(grep -c 'GET /sample ' "$D/requests")" = 1
test "$(grep -c 'GET /next ' "$D/requests")" -ge 2
test -z "$(find "$HOME/Downloads" -type f -print -quit)"
if xdotool search --onlyvisible --name 'Maglev Desktop .* Browser'; then exit 1; fi
cat "$D/metrics"
echo 'Inspect back, forward, tabs, handoff and routed captures before reporting GUI results.'
