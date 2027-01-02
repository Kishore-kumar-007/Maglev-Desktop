"""Explicit Linux per-user registration. Never replace another manifest."""
import argparse, json, os, sys
from pathlib import Path

NAME = 'org.maglev.desktop'
CHROME_ORIGIN = 'chrome-extension://dokdagpkpajnflfdblodkflikgcbcoai/'
FIREFOX_ID = 'maglev-desktop@extensions.invalid'

XDG_DIRS = {
    'chrome': 'google-chrome/NativeMessagingHosts',
    'chromium': 'chromium/NativeMessagingHosts',
    'brave': 'BraveSoftware/Brave-Browser/NativeMessagingHosts',
    'brave-origin': 'BraveSoftware/Brave-Origin/NativeMessagingHosts',
    'brave-origin-nightly': 'BraveSoftware/Brave-Origin-Nightly/NativeMessagingHosts',
    'edge': 'microsoft-edge/NativeMessagingHosts',
}
HOME_DIRS = {
    'firefox': '.mozilla/native-messaging-hosts',
}
BROWSERS = (*HOME_DIRS, *XDG_DIRS)


def config_home(env=None, home=None):
    env = os.environ if env is None else env
    home = Path.home() if home is None else Path(home)
    xdg = env.get('XDG_CONFIG_HOME', '')
    if xdg and os.path.isabs(xdg):
        return Path(xdg)
    return home / '.config'


def manifest_path(browser, env=None, home=None):
    home = Path.home() if home is None else Path(home)
    if browser in HOME_DIRS:
        return home / HOME_DIRS[browser] / (NAME + '.json')
    return config_home(env=env, home=home) / XDG_DIRS[browser] / (NAME + '.json')


def build_manifest(browser, exe):
    manifest = {
        'name': NAME,
        'description': 'Maglev Desktop review bridge',
        'path': str(exe),
        'type': 'stdio',
    }
    if browser == 'firefox':
        manifest['allowed_extensions'] = [FIREFOX_ID]
    else:
        manifest['allowed_origins'] = [CHROME_ORIGIN]
    return json.dumps(manifest, indent=2) + '\n'


def run(action, browser, host, env=None, home=None):
    if sys.platform != 'linux':
        raise SystemExit('Only Linux registration is supported')
    if browser not in BROWSERS:
        raise SystemExit(f'Unsupported browser: {browser}')
    exe = Path(host).resolve()
    if action != 'remove':
        if not exe.is_file() or not os.access(exe, os.X_OK) or exe.name != 'maglev-native':
            raise SystemExit('Expected a non-group/world-writable executable owned by the current user named maglev-native')
        st = exe.stat()
        if (st.st_mode & 0o022) or st.st_uid != os.getuid():
            raise SystemExit('Expected a non-group/world-writable executable owned by the current user named maglev-native')
    target = manifest_path(browser, env=env, home=home)
    data = build_manifest(browser, exe)
    if target.is_symlink() or any(x.is_symlink() for x in target.parents):
        raise SystemExit('Refusing redirected manifest location')
    if target.exists():
        if not target.is_file() or target.stat().st_size > 16384:
            raise SystemExit('Registration conflict. Existing file preserved.')
        try:
            existing = target.read_text(encoding='utf-8')
        except (OSError, UnicodeDecodeError):
            raise SystemExit('Registration conflict. Existing file preserved.')
        if existing != data:
            raise SystemExit('Registration conflict. Existing file preserved.')
        if action == 'remove':
            target.unlink()
    elif action == 'install':
        target.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        with target.open('x', encoding='utf-8') as out:
            out.write(data)
    elif action == 'check':
        raise SystemExit('Not registered')
    return target


def main(argv=None):
    p = argparse.ArgumentParser()
    p.add_argument('action', choices=['install', 'check', 'remove'])
    p.add_argument('browser', choices=BROWSERS)
    p.add_argument('host', type=Path)
    a = p.parse_args(argv)
    run(a.action, a.browser, a.host)
    print(a.browser, a.action, 'OK')


if __name__ == '__main__':
    main()
