"""Produce two unpacked developer extensions without npm dependencies."""
from pathlib import Path
import json, shutil, base64, hashlib

root = Path(__file__).resolve().parent
key = (root/'manifests/chromium.pub').read_text().strip()
digest = hashlib.sha256(base64.b64decode(key)).hexdigest()[:32]
assert ''.join(chr(97+int(c,16)) for c in digest) == 'dokdagpkpajnflfdblodkflikgcbcoai'
for name in ('firefox','chromium'):
    out = root/'dist'/name
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True,exist_ok=True)
    for src in (root/'src').iterdir():
        if src.suffix in ('.js','.css','.html'):
            shutil.copyfile(src, out/src.name)
    shutil.copyfile(root.parent/'gui/src-tauri/icons/icon.png', out/'apex.png')
    m = dict(manifest_version=3, name='Maglev Desktop',version='0.1.0',
        description='Review selected links in Maglev Desktop.',
        action=dict(default_popup='popup.html',default_title='Maglev Desktop', default_icon='apex.png'),
        icons={'128':'apex.png'},permissions=['activeTab','scripting','contextMenus','nativeMessaging','storage'],
        incognito='not_allowed',commands={'_execute_action':{'suggested_key':{'default':'Alt+Shift+M'}}})
    if name=='firefox':
        m.update(background={'scripts':['shared.js','background.js']},
                 browser_specific_settings={'gecko':{'id':'maglev-desktop@extensions.invalid',
                 'strict_min_version':'140.0','data_collection_permissions':{'required':['none']}}})
    else:
        m.update(background={'service_worker':'background.js'},key=key)
    (out/'manifest.json').write_text(json.dumps(m,indent=2)+'\n')
