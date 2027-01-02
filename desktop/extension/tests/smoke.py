"""Run under smoke.sh only. Dedicated X display, HOME, Firefox profile and IPC namespace."""
import http.server,json,os,pathlib,socket,struct,subprocess as sp,time,threading,uuid
home=pathlib.Path.home()
assert home.parent==pathlib.Path('/tmp') and os.environ['MAGLEV_STATE_DIR']==str(home/'state')
base=pathlib.Path('desktop/extension')
host=pathlib.Path('desktop/native-host/target/debug/maglev-native').resolve()
manifest=home/'.mozilla/native-messaging-hosts/org.maglev.desktop.json'
app=os.getenv('MAGLEV_GUI_BIN','desktop/gui/src-tauri/target/debug/maglev-desktop')
log=(home/'session.log').open('w')
procs=[]
def launch(*args):
    p=sp.Popen(args,stdout=log,stderr=log)
    procs.append(p)
    return p
def run(*args):
    return sp.check_output(args,text=True).strip()
def wait(fn):
    until=time.monotonic()+25
    while time.monotonic()<until:
        try:
            result=fn()
            if result:return result
        except (OSError,ValueError,sp.CalledProcessError):pass
        time.sleep(.1)
    raise RuntimeError(str(fn))
def shot(name):
    time.sleep(.65)
    run('ffmpeg','-y','-loglevel','error','-f','x11grab','-video_size','1366x768','-i',os.environ['DISPLAY'],'-frames:v','1',str(home/(name+'.png')))
def msg(op,links=None,key=None,chrome=False):
    req={'v':1,'id':key or str(uuid.uuid4()),'op':op,'links':links or []}
    body=json.dumps(req).encode()
    args=['chrome-extension://dokdagpkpajnflfdblodkflikgcbcoai/'] if chrome else [manifest,'maglev-desktop@extensions.invalid']
    out=sp.check_output([host,*args],input=struct.pack('=I',len(body))+body,timeout=6)
    assert len(out)==4+struct.unpack('=I',out[:4])[0]
    result=json.loads(out[4:])
    assert result['id']==req['id']
    return result
def add(action,browser='firefox'):
    run('python3',base/'register.py',action,browser,host)
def win(pattern):
    return wait(lambda:run('xdotool','search','--onlyvisible','--name',pattern).splitlines()[0])
hits=[]
class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self,*args):pass
    def do_GET(self):
        hits.append(self.path)
        if self.path!='/':
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header('Content-Type','text/html')
        self.end_headers()
        self.wfile.write(b'<title>Maglev fixture</title><a href="/demo.zip">Archive</a><a href="/demo.zip">Again</a><a href="/manual.pdf">Guide</a>')
def firefox():
    server=http.server.HTTPServer(('127.0.0.1',0),Site)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    profile=home/'profile'
    (profile/'user.js').write_text('''user_pref("marionette.port",0);
user_pref("browser.shell.checkDefaultBrowser",false);
user_pref("browser.startup.homepage_override.mstone","ignore");
user_pref("browser.startup.firstrunSkipsHomepage",true);
user_pref("datareporting.policy.dataSubmissionEnabled",false);
user_pref("browser.newtabpage.enabled",false);
user_pref("browser.discovery.enabled",false);
user_pref("browser.aboutwelcome.enabled",false);
user_pref("browser.tabs.warnOnClose",false);
user_pref("browser.ctrlTab.sortByRecentlyUsed",false);
''')
    ff=launch('firefox','-no-remote','-profile',profile,'-marionette','about:blank')
    port=wait(lambda:int((profile/'MarionetteActivePort').read_text().strip()))
    sock=socket.create_connection(('127.0.0.1',port),10)
    stream=sock.makefile('rb')
    def read():
        length=b''
        while (c:=stream.read(1))!=b':':
            if not c:raise EOFError()
            length+=c
        return json.loads(stream.read(int(length)))
    read()
    def call(name,**params):
        packet=json.dumps([0,1,name,params]).encode()
        sock.sendall(str(len(packet)).encode()+b':'+packet)
        result=read()
        assert not result[2],result[2]
        return result[3]
    call('WebDriver:NewSession',capabilities={})
    print(call('Addon:Install',path=str((base/'dist/firefox').resolve()),temporary=True))
    call('WebDriver:Navigate',url='http://127.0.0.1:%s/'%server.server_port)
    window=win('Maglev fixture')
    run('xdotool','windowmove',window,'0','0','windowsize',window,'1180','690','windowfocus',window)
    time.sleep(.7)
    run('xdotool','key','alt+shift+m')
    shot('popup')
    run('xdotool','mousemove','971','195','click','1')
    shot('found')
    run('xdotool','mousemove','840','279','click','1','mousemove','846','440','click','1')
    def saved():
        return json.loads((home/'state/linkgrabber.json').read_text())['items']
    wait(lambda:len(saved())==4)
    assert all(x['status']=='unknown' for x in saved())
    assert not any(p in hits for p in ('/demo.zip','/manual.pdf'))
    assert not list((home/'Downloads').iterdir())
    shot('staged')
    print('FIREFOX_STAGE_OK')
    shot('linkgrabber')
    run('xdotool','windowraise',window,'windowfocus',window,'key','Escape')
    run('xdotool','mousemove','43','103','click','3')
    shot('context')
    run('xdotool','key','Escape')
    return ff
try:
    for b in ['firefox','chromium','chrome','edge','brave']:
        for op in ['install','install','check','remove','remove']:add(op,b)
    add('install')
    assert msg('status')['status']=='disconnected'
    (home/'state/desktop.json').write_text(json.dumps({'prefs':{'folder':str(home/'Downloads'),'integration':True}}))
    gui=launch(app)
    window=win('^Maglev Desktop$')
    wait(lambda:msg('status')['status']=='ok')
    assert msg('status',chrome=True)['status']=='ok'
    links=['https://fixture.invalid/a.zip','https://fixture.invalid/b.zip']
    r=msg('stage',links,'stable')
    assert r['added']==2 and r==msg('stage',links,'stable')
    assert msg('stage',links[::-1],'stable')['status']=='conflict'
    assert msg('stage',links)['duplicates']==2
    assert msg('stage',['file:///unsafe'])['status']=='invalid'
    print('IPC_OK')
    ff=firefox()
    samples=[]
    for _ in range(20):
        start=time.monotonic()
        assert msg('status')['status']=='ok'
        samples.append((time.monotonic()-start)*1000)
    print('status median ms',round(sum(sorted(samples)[9:11])/2,2))
    for n in (1,100):
        batch=[f'https://fixture.invalid/{n}-{i}.bin' for i in range(n)]
        start=time.monotonic()
        assert msg('stage',batch)['added']==n
        print('stage',n,'ms',round((time.monotonic()-start)*1000,2))
        assert msg('stage',batch)['duplicates']==n
    assert not list((home/'Downloads').iterdir())
    run(home/'close',window)
    assert gui.wait(timeout=12)==0
    assert msg('status')['status']=='disconnected'
    browser=win('Maglev fixture')
    run('xdotool','windowfocus',browser,'key','alt+shift+m')
    shot('disconnected')
    add('remove')
    print('DISCONNECT_OK')
finally:
    for p in reversed(procs):
        if p.poll() is None:
            p.terminate()
            p.wait(timeout=10)
