#!/bin/bash
set -eu
# Run from the repo root. Send test input exclusively to a private X server.
exec xvfb-run -a -s "-screen 0 1366x768x24 -nolisten tcp" dbus-run-session -- bash -seu <<'ISOLATED'
export MAGLEV_GUI_BIN=${MAGLEV_GUI_BIN:-desktop/gui/src-tauri/target/release/maglev-desktop}
D=$(mktemp -d)
echo "Fixture captures in $D"
export HOME=$D/profile GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
export MAGLEV_STATE_DIR=$HOME/state XDG_CONFIG_HOME=$HOME/config XDG_DATA_HOME=$HOME/data XDG_CACHE_HOME=$HOME/cache XDG_STATE_HOME=$HOME/local
mkdir -p "$MAGLEV_STATE_DIR" "$HOME/Downloads" "$D/server"
tools=scripts/desktop/browser
cc "$tools/close.c" -o "$D/close" -lX11
python3 - "$D/server" <<'PY' >"$D/port" 2>"$D/requests" &
import http.server,os,json,io,tarfile,zipfile,sys,time
from pathlib import Path
os.chdir(sys.argv[1])
state=Path(os.environ['MAGLEV_STATE_DIR'])
(state/'desktop.json').write_text(json.dumps(dict(prefs=dict(extraction=dict(auto_extract=False)),packages=dict(next=1,groups={'pkg-1':dict(name='Samples',folder=str(Path.home()/'Downloads'),options=dict(automatic=True,destination='subfolder',priority=12,wait_all=True))},membership={}))))
with tarfile.open('field.tgz','w:gz') as t:
 for n in ('field/π.txt','field/notes.txt'):
  a=tarfile.TarInfo(n);a.size=1000
  t.addfile(a,io.BytesIO(b't'*1000))
with zipfile.ZipFile('lab.zip','w',compression=8) as z:
 for i in range(200):z.writestr(f'lab/{i}.txt',b'sample')
class Origin(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/field.tgz":
            for _ in range(600):
                if (state/"release").exists():
                    break
                time.sleep(.05)
            else:
                self.send_error(408)
                return
        super().do_GET()

with http.server.ThreadingHTTPServer(('127.0.0.1',0),Origin) as srv:
 print(srv.server_port,flush=True);srv.serve_forever()
PY
server=$!
trap 'kill "$server" "${pid:-}" 2>/dev/null || true' EXIT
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

  main=$(wait_win '^Maglev Desktop$')
  xdotool windowmove "$main" 0 0 windowsize "$main" 1366 768 windowfocus "$main"
  sleep 0.5
}

: >"$D/metrics"
start_app
measure idle
port=$(cat "$D/port")
shot idle
add() {
 click 65 18
 sleep .5
 xdotool type --delay 6 "http://127.0.0.1:$port/$1"
 xdotool key Tab Down
 sleep .4
 shot "select-$1"
}
if [[ ${MAGLEV_QUEUE_SMOKE:-0} == 1 ]]; then
  gate(){
    for _ in {1..50};do
      if grep -qs "\"$1\"" "$MAGLEV_STATE_DIR/http-queue.json"; then return;fi
      sleep .1
    done
    echo "Expected HTTP gate $1" >&2
    exit 1
  }
  click 246 17
  xdotool mousemove 800 300
  shot scopes
  xdotool key Escape
  click 190 17
  gate paused
  add lab.zip
  click 886 580
  shot held
  click 119 94
  shot selected
  test ! -s "$D/requests"
  grep -q desktop_queue "$MAGLEV_STATE_DIR/maglev-downloads.json"
  xdotool mousemove 85 94 click 3
  xdotool mousemove 800 300
  shot package-actions
  xdotool key Escape
  xdotool mousemove 84 120 click 3
  xdotool mousemove 800 300
  shot job-actions
  xdotool key Escape
  xdotool windowsize "$main" 960 600
  shot narrow
  xdotool windowsize "$main" 1366 768
  sleep .4
  click 192 17
  gate running
  for _ in {1..60};do test -f "$HOME/Downloads/lab.zip" && break;sleep .2;done
  cmp "$D/server/lab.zip" "$HOME/Downloads/lab.zip"
  click 217 17
  gate stopped
  "$D/close" "$main"; wait_exit "$pid"; wait "$pid"; unset pid
  start_app
  gate stopped
  shot stopped
  click 145 17
  gate running
  click 195 48
  click 105 99
  xdotool type --delay 5 "http://127.0.0.1:$port/lab.zip"
  shot grab
  xdotool key Tab Tab Tab Tab Tab Return
  sleep 1
  shot staged
  xdotool mousemove 94 249 click 3
  shot grab-actions
  xdotool key Escape
  click 171 198
  shot duplicate
  python3 - <<'PY'
import json,os,pathlib
state=pathlib.Path(os.environ["MAGLEV_STATE_DIR"])
assert len(json.loads((state/"maglev-downloads.json").read_text())["downloads"])==1
assert len(json.loads((state/"linkgrabber.json").read_text())["items"])==1
PY
  "$D/close" "$main"; wait_exit "$pid"; wait "$pid"; unset pid
  echo "GUI HTTP hold, release, exact transfer and stopped restart passed"
  exit 0
fi
add field.tgz
click 690 500
xdotool type --delay 3 "$(sha256sum "$D/server/field.tgz"|cut -d' ' -f1)"
shot filled
click 886 580
sleep 2
shot after
add lab.zip
click 886 580
sleep 2
shot two
test -f "$HOME/Downloads/lab.zip"
test ! -e "$HOME/Downloads/field.tgz"
test ! -e "$HOME/Downloads/lab"
test ! -s "$MAGLEV_STATE_DIR/archives.json"
touch "$MAGLEV_STATE_DIR/release"
for _ in {1..30}; do test -f "$HOME/Downloads/lab/lab/199.txt" && break;sleep .25; done
click 106 16
shot package
xdotool windowsize "$main" 960 600
shot small
xdotool key Escape
t=$(date +%s%3N)
"$D/close" "$main";wait_exit "$pid";wait "$pid"; unset pid; echo "shutdown ms: $(($(date +%s%3N)-t))"
cp "$MAGLEV_STATE_DIR/archives.json" "$D/before"
start_app
shot restart
"$D/close" "$main";wait_exit "$pid";wait "$pid";unset pid
cmp "$D/before" "$MAGLEV_STATE_DIR/archives.json"
python3 - <<'PY'
from pathlib import Path
import os,json,hashlib
state=Path(os.environ['MAGLEV_STATE_DIR'])
items=json.loads((state/'maglev-downloads.json').read_text())['downloads']
if isinstance(items,dict):
    items=list(items.values())
assert len(items)==2 and all(j['state']=='Finished' for j in items)
checked=next(j for j in items if j['name']=='field.tgz')
d=Path.home()/'Downloads'
assert bytes(checked['expected_sha256'])==hashlib.sha256((d/'field.tgz').read_bytes()).digest()
r=json.loads((state/'archives.json').read_text())
assert len(r)==2 and all(v['state']=='completed' for v in r.values())
assert (d/'field/field/π.txt').read_bytes()==(d/'field/field/notes.txt').read_bytes()==b't'*1000
assert all((d/f'lab/lab/{i}.txt').read_bytes()==b'sample' for i in range(200))
print('202 exact files and two stable receipts')
PY
ISOLATED
