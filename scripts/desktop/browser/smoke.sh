#!/usr/bin/env bash
# Run from repository root. Only send input to a fresh isolated X server.
# Modes: http (default), --torrent, --blocking, --discovery
set -eu
MODE="${1:-http}"
exec xvfb-run -a -s "-screen 0 1366x768x24 -nolisten tcp" dbus-run-session -- bash -seu -- "$(dirname "$0")" "$MODE" <<'ISOLATED'
D=$(mktemp -d)
echo "Fixture captures and diagnostics in $D"
tools=$1
mode=$2
cc "$tools/close.c" -o "$D/close" -lX11
export HOME=$D/profile GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
export MAGLEV_STATE_DIR=$HOME/state XDG_CONFIG_HOME=$HOME/config XDG_DATA_HOME=$HOME/data XDG_CACHE_HOME=$HOME/cache XDG_STATE_HOME=$HOME/local
mkdir -p "$HOME/Downloads" "$XDG_CONFIG_HOME/org.maglev.desktop"
python3 "$tools/fixture.py" >"$D/port" 2>"$D/requests" &
server=$!
# Wait for fixture server port to be printed.
for _ in {1..50}; do [[ -s "$D/port" ]] && break; sleep 0.1; done
PORT="$(cat "$D/port")"

# Condition-based bounded waits (avoids brittle timing races).
wait_win(){
  local pat=$1 id=""
  for _ in {1..100}; do
    id=$(xdotool search --onlyvisible --name "$pat" 2>/dev/null | head -1 || true)
    [[ -n "$id" ]] && { echo "$id"; return 0; }
    sleep 0.1
  done
  echo "Timed out waiting for window: $pat" >&2
  return 1
}
wait_gone(){
  local pat=$1
  for _ in {1..80}; do
    xdotool search --onlyvisible --name "$pat" >/dev/null 2>&1 || return 0
    sleep 0.1
  done
  echo "Window did not close: $pat" >&2
  return 1
}
wait_req(){
  local pat=$1
  for _ in {1..80}; do
    grep -Eq "$pat" "$D/requests" 2>/dev/null && return 0
    sleep 0.1
  done
  echo "Timed out waiting for HTTP request: $pat" >&2
  return 1
}
wait_exit(){
  local p=$1
  for _ in {1..80}; do
    kill -0 "$p" 2>/dev/null || return 0
    sleep 0.1
  done
  echo "Process $p did not exit" >&2
  return 1
}
shot(){ sleep 0.4; ffmpeg -nostdin -loglevel error -y -f x11grab -video_size 1366x768 -i "$DISPLAY" -frames:v 1 "$D/$1.png"; }
click(){ xdotool mousemove "$1" "$2" click 1; sleep 0.25; }
measure(){ python3 "$tools/measure.py" "$pid" "$1" >>"$D/metrics"; }

start_app(){
  "${MAGLEV_GUI_BIN:-desktop/gui/src-tauri/target/debug/maglev-desktop}" >"$D/log" 2>&1 &
  pid=$!
  trap 'kill "$pid" "$server" "${peer:-}" 2>/dev/null || true' EXIT
  main=$(wait_win '^Maglev Desktop$')
  xdotool windowmove "$main" 0 0 windowsize "$main" 1366 768 windowfocus "$main"
  sleep 0.5
}

: >"$D/metrics"

if [[ $mode == --discovery ]]; then
  start_app
  click 433 48
  browser=$(wait_win 'Maglev Desktop .* Browser')
  xdotool windowmove "$browser" 0 0 windowsize "$browser" 1280 690 windowfocus "$browser"
  xdotool key ctrl+l
  xdotool type --delay 10 "http://127.0.0.1:$PORT/discover"
  xdotool key Return
  wait_req 'GET /discovery/b.pdf '
  wait_req 'POST /discovery/private.zip '
  click 1231 89
  shot discovered
  if grep -q "HEAD /discovery/" "$D/requests"; then exit 1; fi
  xdotool type --delay 30 "pdf"
  shot filtered
  click 688 183
  click 866 185
  wait_req 'HEAD /discovery/'
  shot info
  click 750 145
  xdotool key ctrl+a BackSpace
  shot unfiltered
  click 688 183
  shot selected
  click 1005 183
  wait_req 'HEAD /discovery/a.zip'
  wait_req 'HEAD /discovery/b.pdf'
  xdotool mousemove 100 550
  shot staged
  python3 - "$MAGLEV_STATE_DIR/linkgrabber.json" <<'PYTEST'
import json,sys,urllib.parse
items=json.load(open(sys.argv[1]))['items']
assert len(items)==3
assert {urllib.parse.urlsplit(i['url']).query for i in items}=={'','q=one','q=two'}
assert all(i['url'].split('?')[0].endswith(('.zip','.pdf')) for i in items)
PYTEST
  xdotool key Escape
  xdotool windowsize "$browser" 960 600
  shot resized
  click 912 90
  xdotool mousemove 100 550
  shot compact
  "$D/close" "$browser"
  wait_gone "Maglev Desktop .* Browser"
  "$D/close" "$main"
  wait_exit "$pid"
  echo DISCOVERY_SMOKE_OK
  exit 0
fi

if [[ $mode == --blocking ]]; then
  # Phase A: content blocking ON with custom rule /blocked-ad.js.
  python3 - "$XDG_CONFIG_HOME/org.maglev.desktop/sites.json" <<'PY'
import json, sys
from pathlib import Path
Path(sys.argv[1]).write_text(json.dumps({
  "bookmarks": [], "remember": False, "recent": [],
  "block_enabled": True, "block_exceptions": [], "custom_rules": ["/blocked-ad.js"]
}))
PY
  start_app
  click 433 48
  browser=$(wait_win 'Maglev Desktop .* Browser')
  xdotool windowmove "$browser" 0 0 windowsize "$browser" 1280 690 windowfocus "$browser"
  sleep 0.8
  xdotool key ctrl+l
  xdotool type --delay 10 "http://127.0.0.1:$PORT/content-test"
  xdotool key Return
  wait_req 'GET /probe/content-page '
  wait_req 'GET /probe/allowed-ran '
  sleep 0.8
  if grep -Eq 'GET /(blocked-ad\.js|probe/blocked-ran) ' "$D/requests"; then
    echo "FAIL: /blocked-ad.js was NOT blocked when blocking enabled!" >&2
    cat "$D/requests" >&2
    exit 1
  fi
  shot blocking_on
  "$D/close" "$main"
  wait_exit "$pid"
  wait "$pid" || true

  # Phase B: same rule, but 127.0.0.1 added to per-site exceptions.
  : >"$D/requests"
  python3 - "$XDG_CONFIG_HOME/org.maglev.desktop/sites.json" <<'PY'
import json, sys
from pathlib import Path
Path(sys.argv[1]).write_text(json.dumps({
  "bookmarks": [], "remember": False, "recent": [],
  "block_enabled": True, "block_exceptions": ["127.0.0.1"], "custom_rules": ["/blocked-ad.js"]
}))
PY
  start_app
  click 433 48
  browser=$(wait_win 'Maglev Desktop .* Browser')
  xdotool windowmove "$browser" 0 0 windowsize "$browser" 1280 690 windowfocus "$browser"
  sleep 0.8
  xdotool key ctrl+l
  xdotool type --delay 10 "http://127.0.0.1:$PORT/content-test"
  xdotool key Return
  wait_req 'GET /probe/content-page '
  wait_req 'GET /probe/allowed-ran '
  wait_req 'GET /blocked-ad\.js '
  wait_req 'GET /probe/blocked-ran '
  shot blocking_exception
  "$D/close" "$main"
  wait_exit "$pid"
  wait "$pid" || true
  trap - EXIT
  kill "$server"
  echo "BLOCKING_SMOKE_OK"
  exit 0
fi

start_app
shot main

if [[ $mode == --torrent ]]; then
  python3 scripts/desktop/torrent-fixture.py >"$D/torrent" 2>"$D/torrentlog" &
  peer=$!
  trap 'kill "$pid" "$server" "$peer" 2>/dev/null || true' EXIT
  for _ in {1..50}; do [[ -s "$D/torrent" ]] && break; sleep 0.1; done
  click 313 49
  click 580 18
  sleep 0.5
  shot preferences
  xdotool key Escape
  sleep 0.3
  click 121 18
  click 681 360
  xdotool type --delay 9 "$(sed -n '2p' "$D/torrent")"
  click 918 440
  sleep 2
  shot preview
  click 545 596
  click 934 637
  sleep 2
  shot active
  click 424 48
  browser=$(wait_win 'Maglev Desktop .* Browser')
  xdotool windowfocus "$browser"
  xdotool key ctrl+l
  xdotool type --delay 12 "http://127.0.0.1:$PORT/"
  xdotool key Return
  xdotool windowsize "$browser" 960 600 windowmove "$browser" 0 0
  wait_req 'GET /probe/absent '
  shot together
  measure alongside
  "$D/close" "$browser"
  wait_gone 'Maglev Desktop .* Browser'
  shot after
  for _ in {1..70}; do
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
      wait_exit "$pid"
      wait "$pid" || true
      # Restart check: saved completed torrent must be visible immediately on Torrents tab.
      start_app
      click 313 49
      sleep 0.8
      shot restarted_torrents
      python3 - "$MAGLEV_STATE_DIR/torrents/history.json" <<'PY'
import json, sys
from pathlib import Path
h = json.loads(Path(sys.argv[1]).read_text())
assert len(h) == 1, h
row = next(iter(h.values()))
assert row["state"] == "Completed", row
assert row["name"] == "Field survey", row
PY
      "$D/close" "$main"
      wait_exit "$pid"
      wait "$pid" || true
      trap - EXIT
      kill "$server" "$peer"
      echo "TORRENT_SMOKE_OK"
      exit 0
    fi
    sleep 1
  done
  echo "Loopback torrent did not complete with the expected bytes" >&2
  exit 1
fi

# HTTP + tab lifecycle + non-modal + handoff + parent-close verification.
measure main
click 433 48
browser=$(wait_win 'Maglev Desktop .* Browser')
xdotool windowmove "$browser" 0 0 windowsize "$browser" 1366 768 windowfocus "$browser"
shot first
measure first

visit(){
  xdotool windowfocus "$browser"
  xdotool key ctrl+l
  xdotool type --delay 10 "http://127.0.0.1:$PORT/$1"
  xdotool key Return
  sleep 0.8
}
visit ''
wait_req 'GET /probe/absent '
shot page
# Explicit user link gets a managed tab. Scripted popups remain denied.
click 565 146
wait_req "GET /new-tab "
! grep -q "GET /unexpected-popup " "$D/requests" || exit 1
xdotool key ctrl+w
visit ""
# Local path refusal must not hit server.
xdotool key ctrl+l
xdotool type --delay 8 '/etc/passwd'
xdotool key Return
sleep 0.3
# Permission denial & refused POST attachment.
click 108 225
wait_req 'GET /probe/permission-denied '
click 272 225
wait_req 'POST /post '
shot unsupported
test -z "$(find "$HOME/Downloads" -type f -print -quit)"

# Tab management: Ctrl+T -> /next -> Ctrl+Shift+Tab -> Ctrl+Tab -> Ctrl+W -> Ctrl+Shift+T (reopen).
xdotool key ctrl+t
sleep 0.5
xdotool type --delay 10 "http://127.0.0.1:$PORT/next"
xdotool key Return
wait_req 'GET /next '
shot tabs
measure tabs
xdotool key ctrl+shift+Tab
sleep 0.3
xdotool key ctrl+Tab
sleep 0.3
xdotool key ctrl+w
sleep 0.4
xdotool key ctrl+shift+t
sleep 0.8
shot reopened
measure forward

# Attachment review -> Review in Maglev keeps Browser alive (non-modal!) & focuses main.
click 90 146
wait_req 'GET /sample '
shot prompt
test -z "$(find "$HOME/Downloads" -type f -print -quit)"
click 1200 128
sleep 0.6
# Browser window must STILL exist because it is non-modal and Review keeps tabs open!
xdotool search --onlyvisible --name 'Maglev Desktop .* Browser' >/dev/null
shot handoff_nonmodal
measure handoff

# Verify parent close cleans up open non-modal Browser window and exits cleanly.
"$D/close" "$main"
wait_exit "$pid"
wait "$pid" || true
if xdotool search --onlyvisible --name 'Maglev Desktop .* Browser' >/dev/null 2>&1; then
  echo "FAIL: Browser window leaked after main closed!" >&2
  exit 1
fi
if grep -Eq "GET /(probe/present|unexpected-popup)" "$D/requests"; then
  echo "FAIL: Bridge leak or popup escaped!" >&2
  exit 1
fi
cat "$D/metrics"
trap - EXIT
kill "$server"
echo "HTTP_SMOKE_OK"
ISOLATED
