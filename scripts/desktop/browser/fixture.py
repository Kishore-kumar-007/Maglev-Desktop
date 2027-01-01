"""Disposable HTTP pages for the native WebKit smoke test."""
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class Site(BaseHTTPRequestHandler):
    def do_POST(self):
        self.send_response(200)
        self.send_header('Content-Disposition', 'attachment; filename=post.bin')
        self.send_header('Content-Type', 'application/octet-stream')
        self.end_headers()
        self.wfile.write(b'POST should stay in WebKit')

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        if self.path == '/transfer.bin':
            # A resumable, slow 16 MiB object for the normal Windows build.
            size = 16 << 20
            import re
            match = re.fullmatch(r'bytes=(\d+)-(\d*)', self.headers.get('Range', ''))
            start, end = 0, size - 1
            if match:
                start = int(match[1])
                end = min(end, int(match[2] or end))
                if start > end:
                    self.send_error(416)
                    return
                self.send_response(206)
                self.send_header('Content-Range', f'bytes {start}-{end}/{size}')
            else:
                self.send_response(200)
            self.send_header('ETag', '"qa-v1"')
            self.send_header('Accept-Ranges', 'bytes')
            self.send_header('Content-Type', 'application/octet-stream')
            self.send_header('Content-Length', str(end-start+1))
            self.end_headers()
            if self.command == 'GET':
                for pos in range(start, end+1, 32768):
                    self.wfile.write(b'M' * min(32768, end-pos+1))
                    time.sleep(.08)
            return
        self.send_response(200)
        self.send_header('Cache-Control', 'no-store')
        if self.path == '/discover':
            self.send_header('Content-Type', 'text/html')
            self.end_headers()
            self.wfile.write(b"""<title>Local discovery</title><script>
              for (const path of ['a.zip?q=one','a.zip?q=two','b.pdf','ignored.m4s'])
                fetch('/discovery/'+path);
              fetch('/discovery/private.zip',{method:'POST'});
            </script>""")
            return
        if self.path.startswith('/discovery/'):
            payload = b'fixture' * 2048
            self.send_header('Content-Type', 'application/pdf' if self.path.endswith('.pdf') else 'application/octet-stream')
            self.send_header('Content-Length', str(len(payload)))
            self.end_headers()
            if self.command == 'GET':
                self.wfile.write(payload)
            return
        if self.path == '/sample':
            self.send_header('Content-Disposition', 'attachment; filename=sample.bin')
            self.send_header('Content-Type', 'application/octet-stream')
            self.send_header('Content-Length', str(4 * 1024 * 1024))
            self.end_headers()
            if self.command == 'GET':
                try:
                    for _ in range(128):
                        self.wfile.write(bytes(range(256)) * 128)
                        time.sleep(.12)
                except (BrokenPipeError, ConnectionResetError):
                    pass
            return
        if self.path.startswith('/probe/'):
            self.end_headers()
            return
        if self.path == '/allowed.js':
            self.send_header('Content-Type', 'application/javascript')
            self.end_headers()
            self.wfile.write(b"fetch('/probe/allowed-ran');")
            return
        if self.path == '/blocked-ad.js':
            self.send_header('Content-Type', 'application/javascript')
            self.end_headers()
            self.wfile.write(b"fetch('/probe/blocked-ran');")
            return
        if self.path == '/content-test':
            self.send_header('Content-Type', 'text/html')
            self.end_headers()
            self.wfile.write(b"""
<title>Content filter test</title>
<div class="smartbanner" id="banner">BANNER</div>
<p>Content filter fixture</p>
<script src="/allowed.js"></script>
<script src="/blocked-ad.js"></script>
<script>fetch('/probe/content-page');</script>""")
            return
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        self.wfile.write(b"""
<title>Local fixture</title>
<style>body{font:16px sans-serif;margin:30px}a{display:inline-block;width:160px}</style>
<a href="/sample">Sample download</a><a href="/next">Next page</a><a
 href="magnet:?xt=urn:btih:0123456789012345678901234567890123456789">Magnet</a><a target="_blank" href="/new-tab">Open new tab</a>
<h3>Loopback test</h3>
<div><button style="width:160px" onclick="probe()">Test permission</button>
<form style="display:inline" method="post" action="/post">
<button style="width:160px">POST attachment</button></form></div>
<script>
async function probe() {
  const verdict = 'Notification' in window ? await Notification.requestPermission() : 'unsupported';
  await fetch('/probe/permission-' + verdict);
}
const bridge = window.__TAURI_INTERNALS__ || window.__TAURI__ || window.ipc || window.webkit?.messageHandlers?.ipc || window.chrome?.webview;
const result = bridge ? 'present' : 'absent';
document.body.append(location.pathname + ' / Native bridge: ' + result);
fetch('/probe/' + result);
window.open('/unexpected-popup');
</script>""")


class Server(ThreadingHTTPServer):
    request_queue_size = 64


server = Server(('127.0.0.1', 0), Site)
print(server.server_port, flush=True)
server.serve_forever()
