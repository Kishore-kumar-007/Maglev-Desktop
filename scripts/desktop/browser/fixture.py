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
        self.send_response(200)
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
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        self.wfile.write(b"""
<title>Local fixture</title>
<style>body{font:16px sans-serif;margin:30px}a{display:inline-block;width:160px}</style>
<a href="/sample">Sample download</a><a href="/next">Next page</a><a
 href="magnet:?xt=urn:btih:0123456789012345678901234567890123456789">Magnet</a>
<h3>Loopback test</h3>
<div><button style="width:160px" onclick="probe()">Test permission</button>
<form style="display:inline" method="post" action="/post">
<button style="width:160px">POST attachment</button></form></div>
<script>
async function probe() {
  const verdict = 'Notification' in window ? await Notification.requestPermission() : 'unsupported';
  await fetch('/probe/permission-' + verdict);
}
const bridge = window.__TAURI_INTERNALS__ || window.ipc || window.webkit?.messageHandlers?.ipc;
const result = bridge ? 'present' : 'absent';
document.body.append(location.pathname + ' / Native bridge: ' + result);
fetch('/probe/' + result);
window.open('/unexpected-popup');
</script>""")


server = ThreadingHTTPServer(('127.0.0.1', 0), Site)
print(server.server_port, flush=True)
server.serve_forever()
