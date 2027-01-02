"""Explicit Linux per-user registration. Never replace another manifest."""
import argparse, json, os, sys
from pathlib import Path
dirs = {'firefox':'.mozilla/native-messaging-hosts', 'chrome':'.config/google-chrome/NativeMessagingHosts',
        'chromium':'.config/chromium/NativeMessagingHosts', 'brave':'.config/BraveSoftware/Brave-Browser/NativeMessagingHosts',
        'edge':'.config/microsoft-edge/NativeMessagingHosts'}
p=argparse.ArgumentParser()
p.add_argument('action',choices=['install','check','remove'])
p.add_argument('browser',choices=dirs)
p.add_argument('host',type=Path)
a=p.parse_args()
if sys.platform!='linux':
    sys.exit('Only Linux registration is supported')
exe=a.host.resolve()
if a.action!='remove' and (not exe.is_file() or not os.access(exe,os.X_OK) or exe.name!='maglev-native' or exe.stat().st_mode & 0o022):
    sys.exit('Expected a non-group/world-writable executable named maglev-native')
name='org.maglev.desktop'
target=Path.home()/dirs[a.browser]/(name+'.json')
manifest={'name':name,'description':'Maglev Desktop review bridge','path':str(exe),'type':'stdio'}
if a.browser=='firefox':
    manifest['allowed_extensions']=['maglev-desktop@extensions.invalid']
else:
    manifest['allowed_origins']=['chrome-extension://dokdagpkpajnflfdblodkflikgcbcoai/']
data=json.dumps(manifest,indent=2)+'\n'
if target.is_symlink() or any(x.is_symlink() for x in target.parents):
    sys.exit('Refusing redirected manifest location')
if target.exists():
    if not target.is_file() or target.stat().st_size>16384 or target.read_text()!=data:
        sys.exit('Registration conflict. Existing file preserved.')
    if a.action=='remove':
        target.unlink()
elif a.action=='install':
    target.parent.mkdir(mode=0o700,parents=True,exist_ok=True)
    with target.open('x') as out:
        out.write(data)
elif a.action=='check':
    sys.exit('Not registered')
print(a.browser,a.action,'OK')
