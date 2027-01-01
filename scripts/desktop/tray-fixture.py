"""Synthetic StatusNotifierWatcher for tray-smoke.sh. Never use the user's bus."""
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
watcher = 'org.kde.StatusNotifierWatcher'
items = []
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


def start():
    (root/'state/desktop.json').write_text(json.dumps({'prefs': {
        'folder': str(root/'Downloads'), 'tray': {'enabled': True, 'close': True, 'start_hidden': True}}}))
    return subprocess.Popen([binary], stdout=log, stderr=log)


def register(conn, sender, path, iface, method, params, invocation):
    items.append((sender, params.unpack()[0]))
    invocation.return_value(None)


def call(name, signature, args):
    return bus.call_sync(items[-1][0], menu_path, 'com.canonical.dbusmenu', name,
                         GLib.Variant(signature, args), None, Gio.DBusCallFlags.NONE, 3000).unpack()


def activate(label):
    layout = call('GetLayout', '(iias)', (0, -1, ['label']))[1]
    ids = {props.get('label'): key for key, props, _ in layout[2]}
    print(list(ids), flush=True)
    call('Event', '(isvu)', (ids[label], 'clicked', GLib.Variant('s', ''), 0))


log = (root/'app.log').open('w')
proc = start()
try:
    # No watcher: close must really exit even with saved hide preferences.
    window = wait(visible)
    wait(lambda: (root/'state/owner.lock').exists())
    subprocess.run([str(root/'close'), window], check=True)
    assert proc.wait(timeout=15) == 0
    xml = f"""<node><interface name="{watcher}">
    <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
    <method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
    </interface></node>"""
    node = Gio.DBusNodeInfo.new_for_xml(xml)
    bus.register_object('/StatusNotifierWatcher', node.interfaces[0], register, lambda *_: GLib.Variant("b", True), None)
    ready = []
    owner = Gio.bus_own_name_on_connection(bus, watcher, Gio.BusNameOwnerFlags.NONE,
                                    lambda *_: ready.append(True), None)
    wait(lambda: ready)
    proc = start()
    wait(lambda: items)
    print(items, flush=True)
    menu_path = bus.call_sync(items[-1][0],items[-1][1],'org.freedesktop.DBus.Properties','Get',GLib.Variant('(ss)',('org.kde.StatusNotifierItem','Menu')), None,Gio.DBusCallFlags.NONE,3000).unpack()[0]
    wait(lambda: not visible())
    for _ in range(2):
        activate('Show Maglev Desktop')
        window = wait(visible)
        subprocess.run([str(root/'close'), window], check=True)
        wait(lambda: not visible())
        assert proc.poll() is None
    # A second invocation must only restore the first instance.
    assert subprocess.run([binary], stdout=log, stderr=log, timeout=12).returncode == 0
    window = wait(visible)
    subprocess.run([str(root/'close'), window], check=True)
    wait(lambda: not visible())
    activate('Pause all HTTP downloads')
    def mode(expected):
        path = root / 'state/http-queue.json'
        return path.exists() and json.loads(path.read_text()) == expected
    wait(lambda: mode('paused'))
    activate('Resume all HTTP downloads')
    wait(lambda: mode('running'))
    activate('Quit Maglev Desktop')
    assert proc.wait(timeout=15) == 0
    import fcntl
    with (root/'state/owner.lock').open('r+') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    items.clear()
    proc = start()
    wait(lambda: items)
    wait(lambda: not visible())
    Gio.bus_unown_name(owner)
    window = wait(visible)
    subprocess.run([str(root/'close'), window], check=True)
    assert proc.wait(timeout=15) == 0
    print('TRAY_SMOKE_OK')
finally:
    if proc.poll() is None:
        proc.terminate()
        proc.wait(timeout=10)
