from http.server import BaseHTTPRequestHandler,HTTPServer
class Site(BaseHTTPRequestHandler):
 def do_GET(self):
  self.send_response(200)
  if self.path=='/sample':
   self.send_header('Content-Disposition','attachment; filename=sample.bin')
   self.send_header('Content-Type','application/octet-stream')
   self.end_headers()
   self.wfile.write(b'no automatic saving')
   return
  self.send_header('Content-Type','text/html')
  self.end_headers()
  self.wfile.write(b"""<title>Local fixture</title><style>body{font:16px sans-serif;margin:30px}a{display:inline-block;width:160px}</style><a href="/sample">Sample download</a><a href="/next">Next page</a><a href="magnet:?xt=urn:btih:0123456789012345678901234567890123456789">Magnet</a><h3>Loopback test</h3><script>document.write(location.pathname+' / Native bridge: '+(window.__TAURI_INTERNALS__||window.ipc||window.webkit?.messageHandlers?.ipc?'present':'absent'))</script>""")
s=HTTPServer(('127.0.0.1',0),Site)
print(s.server_port,flush=True)
s.serve_forever()
