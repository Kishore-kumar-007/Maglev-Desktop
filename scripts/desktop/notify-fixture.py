"""Synthetic org.freedesktop.Notifications server for notify-smoke.sh. Never uses the user's bus."""
from gi.repository import Gio, GLib
import json
import os
import pathlib
import subprocess
import time

root = pathlib.Path.home()
assert str(root).startswith('/tmp/') and os.environ['MAGLEV_STATE_DIR'] == str(root / 'state')
binary = os.environ.get('MAGLEV_GUI_BIN', 'desktop/gui/src-tauri/target/debug/maglev-desktop')
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
name = 'org.freedesktop.Notifications'
received = []
loop = GLib.MainContext.default()


def wait(predicate):
    until = time.monotonic() + 15
    while time.monotonic() < until:
        while loop.pending():
            loop.iteration(False)
        value = predicate()
        if value:
            return value
        time.sleep(.05)
    raise AssertionError(predicate)


def visible():
    return subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', '^Maglev Desktop$'],
                          capture_output=True, text=True).stdout.strip()


def handle(conn, sender, path, iface, method, params, invocation):
    if method == 'GetCapabilities':
        invocation.return_value(GLib.Variant('(as)', (['body'],)))
    elif method == 'Notify':
        app, _replaces, _icon, summary, body, _actions, _hints, _timeout = params.unpack()
        received.append((app, summary, body))
        invocation.return_value(GLib.Variant('(u)', (len(received),)))
    else:
        invocation.return_value(None)


xml = f"""<node><interface name="{name}">
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="Notify">
  <arg type="s" direction="in"/><arg type="u" direction="in"/>
  <arg type="s" direction="in"/><arg type="s" direction="in"/>
  <arg type="s" direction="in"/><arg type="as" direction="in"/>
  <arg type="a{{sv}}" direction="in"/><arg type="i" direction="in"/>
  <arg type="u" direction="out"/>
</method>
</interface></node>"""
node = Gio.DBusNodeInfo.new_for_xml(xml)
bus.register_object('/org/freedesktop/Notifications', node.interfaces[0], handle, None, None)
ready = []
Gio.bus_own_name_on_connection(bus, name, Gio.BusNameOwnerFlags.NONE,
                               lambda *_: ready.append(True), None)
wait(lambda: ready)

(root / 'state/desktop.json').write_text(json.dumps({'prefs': {
    'folder': str(root / 'Downloads'),
    'notifications': {'enabled': True, 'quiet': False, 'completed': True,
                      'failed': True, 'extraction': True, 'queue': True},
}}))
# Pre-seed an existing finished-queue state to verify startup does not replay.
(root / 'state/http-queue.json').write_text('"running"')
log = (root / 'app.log').open('w')
proc = subprocess.Popen([binary], stdout=log, stderr=log)
try:
    window = wait(visible)
    wait(lambda: (root / 'state/owner.lock').exists())
    time.sleep(1.0)
    assert received == [], f'Unexpected startup notification replay: {received}'
    subprocess.run([str(root / 'close'), window], check=True)
    assert proc.wait(timeout=15) == 0
    print('NOTIFY_SMOKE_OK')
finally:
    if proc.poll() is None:
        proc.terminate()
        proc.wait(timeout=10)
