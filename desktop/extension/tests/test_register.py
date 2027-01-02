"""Unit tests for register.py using temporary directories only."""
import importlib.util
import json
import os
import stat
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SPEC = importlib.util.spec_from_file_location(
    'maglev_register',
    Path(__file__).resolve().parent.parent / 'register.py',
)
register = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(register)


def make_host(directory: Path, mode=0o755) -> Path:
    host = directory / 'maglev-native'
    host.write_text('#!/bin/sh\nexit 0\n', encoding='utf-8')
    host.chmod(mode)
    return host


class RegisterTest(unittest.TestCase):
    def test_brave_origin_and_nightly_with_xdg_config_home(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / 'home'
            xdg = root / 'custom-xdg'
            home.mkdir()
            host = make_host(root)
            env = {'XDG_CONFIG_HOME': str(xdg)}

            for browser, subdir in (
                ('brave-origin', 'BraveSoftware/Brave-Origin/NativeMessagingHosts'),
                ('brave-origin-nightly', 'BraveSoftware/Brave-Origin-Nightly/NativeMessagingHosts'),
            ):
                target = register.run('install', browser, host, env=env, home=home)
                self.assertEqual(target, xdg / subdir / 'org.maglev.desktop.json')
                self.assertFalse((home / '.config').exists())
                payload = json.loads(target.read_text(encoding='utf-8'))
                self.assertEqual(payload['path'], str(host.resolve()))
                self.assertEqual(payload['allowed_origins'], [register.CHROME_ORIGIN])
                register.run('check', browser, host, env=env, home=home)
                register.run('remove', browser, host, env=env, home=home)
                self.assertFalse(target.exists())

    def test_relative_xdg_config_home_falls_back_to_dot_config(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / 'home'
            home.mkdir()
            target = register.manifest_path('chromium', env={'XDG_CONFIG_HOME': 'relative/cfg'}, home=home)
            self.assertEqual(target, home / '.config/chromium/NativeMessagingHosts/org.maglev.desktop.json')

    def test_non_utf8_existing_manifest_reports_conflict(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / 'home'
            xdg = root / 'xdg'
            home.mkdir()
            host = make_host(root)
            env = {'XDG_CONFIG_HOME': str(xdg)}
            target = register.manifest_path('brave-origin', env=env, home=home)
            target.parent.mkdir(parents=True, exist_ok=True)
            raw = b'\xff\xfe\x00invalid-utf8'
            target.write_bytes(raw)

            with self.assertRaises(SystemExit) as ctx:
                register.run('install', 'brave-origin', host, env=env, home=home)
            self.assertIn('Registration conflict', str(ctx.exception))
            self.assertEqual(target.read_bytes(), raw)

    def test_rejects_foreign_owned_host_binary(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / 'home'
            xdg = root / 'xdg'
            home.mkdir()
            host = make_host(root)
            real_stat = Path.stat

            def fake_stat(self, *args, **kwargs):
                st = real_stat(self, *args, **kwargs)
                if self == host.resolve():
                    return os.stat_result((
                        st.st_mode, st.st_ino, st.st_dev, st.st_nlink,
                        st.st_uid + 1, st.st_gid, st.st_size,
                        st.st_atime, st.st_mtime, st.st_ctime,
                    ))
                return st

            with mock.patch.object(Path, 'stat', fake_stat):
                with self.assertRaises(SystemExit) as ctx:
                    register.run('install', 'chromium', host, env={'XDG_CONFIG_HOME': str(xdg)}, home=home)
            self.assertIn('owned by the current user', str(ctx.exception))

    def test_firefox_still_uses_home_mozilla(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = root / 'home'
            xdg = root / 'xdg'
            home.mkdir()
            target = register.manifest_path('firefox', env={'XDG_CONFIG_HOME': str(xdg)}, home=home)
            self.assertEqual(target, home / '.mozilla/native-messaging-hosts/org.maglev.desktop.json')


if __name__ == '__main__':
    unittest.main()
