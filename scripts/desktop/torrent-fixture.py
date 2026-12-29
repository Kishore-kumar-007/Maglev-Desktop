"""Disposable loopback tracker, HTTP origin and read-only test peer for native GUI QA."""
import hashlib
import http.server
import pathlib
import socket
import socketserver
import struct
import tempfile
import threading
import time
import urllib.parse


def encode(x):
    if isinstance(x, int):
        return b"i%d" % x + b"e"
    if isinstance(x, list):
        return b"l" + b"".join(map(encode, x)) + b"e"
    if isinstance(x, dict):
        return b"d" + b"".join(encode(k) + encode(v) for k, v in sorted(x.items())) + b"e"
    if isinstance(x, str):
        x = x.encode()
    return b"%d:" % len(x) + x


piece = 65536
payload = bytes(range(256)) * 65536
info = encode({"files": [
    {"length": 12 << 20, "path": ["Maps", "Elevation.dat"]},
    {"length": 4 << 20, "path": ["Index.bin"]}],
    "name": "Field survey", "piece length": piece,
    "pieces": b"".join(hashlib.sha1(payload[i:i+piece]).digest()
                       for i in range(0, len(payload), piece))})
digest = hashlib.sha1(info).digest()


class Peer(socketserver.StreamRequestHandler):
    def handle(self):
        def send(msg):
            self.wfile.write(struct.pack(">I", len(msg)) + msg)

        self.connection.settimeout(40)
        try:
            hello = self.rfile.read(68)
            if hello[28:48] != digest:
                return
            self.wfile.write(hello[:20] + bytes.fromhex("0000000000100000") + digest + b"LOCAL-MAGLEV-SEED-01")
            send(b"\x05" + bytes([255]) * 32)
            send(b"\x14\x00" + encode({"m": {"ut_metadata": 1}, "metadata_size": len(info)}))
            send(b"\x01")
            metadata_id = 1
            while header := self.rfile.read(4):
                length, = struct.unpack(">I", header)
                if length > 65536:
                    return
                msg = self.rfile.read(length)
                if msg.startswith(b"\x14\x00") and b"ut_metadatai" in msg:
                    metadata_id = int(msg.split(b"ut_metadatai")[1].split(b"e")[0])
                if msg.startswith(b"\x14\x01"):
                    time.sleep(2)
                    send(bytes([20, metadata_id]) + encode({"msg_type": 1, "piece": 0, "total_size": len(info)}) + info)
                if msg.startswith(b"\x06"):
                    i, off, size = struct.unpack(">III", msg[1:])
                    pos = i * piece + off
                    time.sleep(.04)
                    send(b"\x07" + msg[1:9] + payload[pos:pos+min(size, 16384)])
        except (OSError, struct.error, ValueError):
            return


class Origin(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/announce"):
            data = encode({"interval": 90, "peers": socket.inet_aton("127.0.0.1") + struct.pack(">H", peer.server_address[1])})
        else:
            data = payload
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        if self.command != "HEAD":
            for i in range(0, len(data), 16384):
                self.wfile.write(data[i:i+16384])
                time.sleep(.03)

    do_HEAD = do_GET

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    with socketserver.ThreadingTCPServer(("127.0.0.1", 0), Peer) as peer, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Origin) as server:
        threading.Thread(target=peer.serve_forever, daemon=True).start()
        tracker = f"http://127.0.0.1:{server.server_port}/announce"
        root = pathlib.Path(tempfile.mkdtemp(prefix="torrent-qa-"))
        (root / "survey.torrent").write_bytes(b"d8:announce" + encode(tracker) + b"4:info" + info + b"e")
        print(root, flush=True)
        print(f"magnet:?xt=urn:btih:{digest.hex()}&tr={urllib.parse.quote(tracker, safe='')}", flush=True)
        print(f"http://127.0.0.1:{server.server_port}/survey.bin", flush=True)
        server.serve_forever()
