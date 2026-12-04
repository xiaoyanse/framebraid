"""Private loopback fixtures for the camera TLS acceptance entry point."""
import contextlib
import datetime as dt
from itertools import cycle
from pathlib import Path
import re
import socket
import socketserver
import ssl
import struct
import subprocess
import threading


HOST = "127.0.0.1"


def tool(program, *args, cwd):
    process = subprocess.run([program, *args], cwd=cwd, capture_output=True, timeout=35)
    if process.returncode:
        raise RuntimeError(f"fixture command {args[0]} exited {process.returncode}")
    return process.stdout


def certificates(root, openssl):
    for name in ("trusted", "untrusted"):
        tool(openssl, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
             "-subj", f"/CN=FrameBraid loopback {name}", "-addext", "basicConstraints=critical,CA:TRUE",
             "-addext", "keyUsage=critical,keyCertSign", "-keyout", f"ca-{name}.key", "-out", f"ca-{name}.crt", cwd=root)
        (root / f"{name}.index").touch()
        (root / f"{name}.serial").write_text("01\n", encoding="ascii")
    tool(openssl, "req", "-new", "-newkey", "rsa:2048", "-nodes",
         "-subj", "/CN=FrameBraid SDK fixture", "-keyout", "leaf.key", "-out", "leaf.csr", cwd=root)
    now = dt.datetime.now(dt.timezone.utc)
    for variant, issuer, name, start, end in (
        ("trusted", "trusted", f"IP:{HOST}", now - dt.timedelta(hours=1), now + dt.timedelta(days=1)),
        ("untrusted", "untrusted", f"IP:{HOST}", now - dt.timedelta(hours=1), now + dt.timedelta(days=1)),
        ("mismatch", "trusted", "DNS:mismatch.invalid", now - dt.timedelta(hours=1), now + dt.timedelta(days=1)),
        ("expired", "trusted", f"IP:{HOST}", now - dt.timedelta(days=3), now - dt.timedelta(days=1)),
    ):
        (root / "sign.ini").write_text(
            f"[ca]\ndefault_ca=fixture\n[fixture]\n"
            f"database={issuer}.index\nserial={issuer}.serial\nnew_certs_dir=.\n"
            f"private_key=ca-{issuer}.key\ncertificate=ca-{issuer}.crt\nunique_subject=no\n"
            f"default_md=sha256\npolicy=subject\nx509_extensions=server\n"
            f"[subject]\ncommonName=supplied\n[server]\nbasicConstraints=critical,CA:FALSE\n"
            f"keyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName={name}\n",
            encoding="ascii",
        )
        date = lambda value: value.strftime("%Y%m%d%H%M%SZ")
        tool(openssl, "ca", "-batch", "-notext", "-config", "sign.ini", "-in", "leaf.csr", "-out",
             f"{variant}.crt", "-startdate", date(start), "-enddate", date(end), cwd=root)
    dates = tool(openssl, "x509", "-in", "expired.crt", "-noout", "-dates", cwd=root).decode("ascii").strip()
    tool(openssl, "verify", "-no_check_time", "-verify_ip", HOST, "-CAfile", "ca-trusted.crt", "expired.crt", cwd=root)
    status = subprocess.run([openssl, "x509", "-in", "expired.crt", "-noout", "-checkend", "0"],
                            cwd=root, capture_output=True, timeout=15)
    if status.returncode != 1 or b"Certificate will expire" not in status.stdout:
        raise ValueError("the expired fixture certificate is not expired")
    return dates


@contextlib.contextmanager
def container_trust(enabled, root):
    if not enabled:
        yield
        return
    if not Path("/.dockerenv").is_file():
        raise ValueError("--container-trust requires a disposable Docker container")
    bundle = Path("/etc/ssl/certs/ca-certificates.crt")
    original = bundle.read_bytes()
    try:
        bundle.write_bytes(original + b"\n" + (root / "ca-trusted.crt").read_bytes())
        yield
    finally:
        bundle.write_bytes(original)


def sample(root, ffmpeg):
    base = ("-nostdin", "-hide_banner", "-loglevel", "error", "-f", "lavfi",
            "-i", "testsrc2=size=128x96:rate=10")
    tool(ffmpeg, *base, "-frames:v", "1", "-threads", "1", "-c:v", "mjpeg", "frame.jpg", cwd=root)
    tool(ffmpeg, *base, "-frames:v", "8", "-threads", "1", "-c:v", "libx264", "-g", "1",
         "-preset", "ultrafast", "-tune", "zerolatency", "-f", "h264", "frames.h264", cwd=root)
    access_units = []
    pending = []
    for nal in re.split(rb"\x00{2,}\x01", (root / "frames.h264").read_bytes()):
        if nal:
            pending.append(nal)
            if nal[0] & 31 in (1, 5):
                access_units.append(tuple(pending))
                pending.clear()
    if len(access_units) != 8:
        raise ValueError("synthetic H.264 must provide eight single-slice access units")
    return (root / "frame.jpg").read_bytes(), access_units


class Loopback(socketserver.ThreadingTCPServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, protocol, variant, root, samples):
        self.protocol = protocol
        self.variant = variant
        self.samples = samples
        self.stop = threading.Event()
        self.tls_observed = threading.Event()
        self.lock = threading.Lock()
        self.counts = dict(accepted=0, tlsAccepted=0, requests=0, plaintextOnTls=0, tlsRejected=0)
        self.tls = None
        if variant not in ("plain", "stall"):
            self.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            self.tls.load_cert_chain(root / f"{variant}.crt", root / "leaf.key")
        super().__init__((HOST, 0), Handler)

    def bump(self, key):
        with self.lock:
            self.counts[key] += 1
        if key in ("tlsAccepted", "tlsRejected"):
            self.tls_observed.set()

    def snapshot(self):
        with self.lock:
            return dict(self.counts)

    def __enter__(self):
        self.thread = threading.Thread(target=self.serve_forever, kwargs={"poll_interval": .05})
        self.thread.start()
        return self

    def __exit__(self, *exc):
        self.stop.set()
        self.shutdown()
        self.server_close()
        self.thread.join()


class Handler(socketserver.BaseRequestHandler):
    def handle(self):
        server = self.server
        server.bump("accepted")
        if server.variant == "stall":
            server.stop.wait(30)
            return
        conn = self.request
        conn.settimeout(3)
        try:
            if server.tls:
                first = conn.recv(1, socket.MSG_PEEK)
                if first != b"\x16":
                    if first:
                        server.bump("plaintextOnTls")
                    return
                try:
                    conn = server.tls.wrap_socket(conn, server_side=True)
                except ssl.SSLError:
                    server.bump("tlsRejected")
                    return
                server.bump("tlsAccepted")
            if server.protocol == "rtsp":
                self.rtsp(conn)
            else:
                self.http(conn)
        except (OSError, EOFError):
            return
        finally:
            conn.close()

    def headers(self, reader):
        request = reader.readline(8192)
        if not request:
            raise EOFError
        self.server.bump("requests")
        headers = {}
        for _ in range(64):
            line = reader.readline(8192)
            if line in (b"\r\n", b"\n"):
                return request.split(b" ", 1)[0], headers
            if not line:
                break
            name, _, value = line.partition(b":")
            headers[name.strip().lower()] = value.strip()
        raise EOFError

    def http(self, conn):
        with conn.makefile("rb") as reader:
            self.headers(reader)
        jpeg = self.server.samples[0]
        if self.server.protocol == "isapi":
            conn.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nConnection: close\r\n"
                         + f"Content-Length: {len(jpeg)}\r\n\r\n".encode() + jpeg)
            return
        conn.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=frame\r\n\r\n")
        part = b"--frame\r\nContent-Type: image/jpeg\r\n" + f"Content-Length: {len(jpeg)}\r\n\r\n".encode()
        while not self.server.stop.is_set():
            conn.sendall(part + jpeg + b"\r\n")
            self.server.stop.wait(.1)

    def rtsp(self, conn):
        sdp = (b"v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=FrameBraid fixture\r\nt=0 0\r\n"
               b"m=video 0 RTP/AVP 96\r\nc=IN IP4 127.0.0.1\r\na=rtpmap:96 H264/90000\r\n"
               b"a=fmtp:96 packetization-mode=1\r\na=control:stream0\r\n")
        with conn.makefile("rb") as reader:
            while not self.server.stop.is_set():
                verb, fields = self.headers(reader)
                head = b"RTSP/1.0 200 OK\r\nCSeq: " + fields.get(b"cseq", b"1") + b"\r\n"
                body = b""
                if verb == b"OPTIONS":
                    head += b"Public: OPTIONS, DESCRIBE, SETUP, PLAY, TEARDOWN\r\n"
                elif verb == b"DESCRIBE":
                    head += f"Content-Type: application/sdp\r\nContent-Length: {len(sdp)}\r\n".encode()
                    body = sdp
                elif verb == b"SETUP":
                    head += b"Session: 01234567\r\nTransport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n"
                elif verb in (b"PLAY", b"TEARDOWN"):
                    head += b"Session: 01234567\r\n"
                conn.sendall(head + b"\r\n" + body)
                if verb == b"PLAY":
                    self.stream(conn)
                    return
                if verb == b"TEARDOWN":
                    return

    def stream(self, conn):
        sequence = timestamp = 0
        for unit in cycle(self.server.samples[1]):
            for pos, nal in enumerate(unit):
                if len(nal) <= 1200:
                    payloads = [nal]
                else:
                    payloads = []
                    for start in range(1, len(nal), 1198):
                        end = min(start + 1198, len(nal))
                        header = bytes(((nal[0] & 0x60) | 28,
                                        (nal[0] & 31) | (128 if start == 1 else 0) |
                                        (64 if end == len(nal) else 0)))
                        payloads.append(header + nal[start:end])
                for part, payload in enumerate(payloads):
                    marker = pos == len(unit) - 1 and part == len(payloads) - 1
                    packet = struct.pack("!BBHII", 128, 96 | (128 if marker else 0), sequence,
                                         timestamp, 0x1234) + payload
                    conn.sendall(b"$" + struct.pack("!BH", 0, len(packet)) + packet)
                    sequence = (sequence + 1) & 0xFFFF
            timestamp = (timestamp + 9000) & 0xFFFFFFFF
            if self.server.stop.wait(.1):
                return
