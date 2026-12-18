"""Local-only MJPEG disconnect and retry-limit regression against the real SDK."""
import ctypes as c
import io
from pathlib import Path
import select
import socket
import sys
import threading
import time

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "sdk/bindings/python"))
import amrt_sdk as a
from safe_sdk import CameraContext, Source, sized


def check(rc):
    if rc:
        raise RuntimeError(rc)


def run(dll, case):
    data = io.BytesIO()
    Image.new("RGB", (4, 3)).save(data, "JPEG")
    jpeg = data.getvalue()
    part = (b"--frame\r\nContent-Type: image/jpeg\r\nContent-Length: "
            + str(len(jpeg)).encode() + b"\r\n\r\n" + jpeg + b"\r\n")
    header = (b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; "
              b"boundary=frame\r\nConnection: close\r\n\r\n")
    with socket.socket() as listener, CameraContext(str(Path(dll).resolve())) as ctx:
        listener.bind(("127.0.0.1", 0))
        listener.listen()
        listener.settimeout(5)
        lib = ctx.library
        desc = sized(a.am_source_desc_t)
        desc.kind = a.AM_SRC_MJPEG_URL
        desc.url_utf8 = ("http://127.0.0.1:%d/video" % listener.getsockname()[1]).encode()
        src = c.POINTER(a.amc_source_t)()
        check(lib.amc_source_open(ctx._require(), c.byref(desc), c.byref(src)))
        with Source(ctx, src, lib.amc_source_close) as source:
            creds = sized(a.am_credential_data_t)
            creds.username_utf8, creds.password_utf8 = b"loopback", b"fixture"
            check(lib.amc_credentials_set(src, c.byref(creds)))
            policy = sized(a.am_reconnect_policy_t)
            policy.initial_backoff_ms, policy.max_backoff_ms = 10, 20
            policy.max_attempts = int(case == "limit")
            check(lib.amc_source_set_reconnect_policy(src, c.byref(policy)))

            def status():
                value = sized(a.am_source_status_t)
                check(lib.amc_source_get_status(src, c.byref(value)))
                return value

            def send(count):
                conn, _ = listener.accept()
                conn.settimeout(3)
                buf = b""
                while b"\r\n\r\n" not in buf:
                    chunk = conn.recv(4096)
                    if not chunk or len(buf) > 16384:
                        raise RuntimeError("request")
                    buf += chunk
                conn.sendall(header + part * count)
                return conn

            with source.frames(0, a.AM_PF_RGBA8) as sub:
                def pull():
                    with sub.pull(2000) as frame:
                        meta = sized(a.am_frame_meta_t)
                        check(lib.amc_frame_get_meta(frame._require(), c.byref(meta)))
                        if len(frame.copy_planes()[0]) != 48:
                            raise RuntimeError("frame size")
                        return meta.source_generation, meta.seq

                before = status().generation
                with send(2):
                    if case == "ordered":
                        first = pull()
                        if first[0] != before:
                            raise RuntimeError(first)
                if case == "limit":
                    end = time.monotonic() + 3
                    while not status().reconnect_attempts:
                        if time.monotonic() > end:
                            raise RuntimeError("retry limit not reached")
                        time.sleep(.005)
                    if select.select([listener], [], [], .1)[0]:
                        raise RuntimeError("unexpected retry after reaching limit")
                    policy.max_backoff_ms = 30
                    result = []
                    start = time.monotonic()
                    worker = threading.Thread(target=lambda: result.append(
                        lib.amc_source_set_reconnect_policy(src, c.byref(policy))))
                    worker.start()
                    worker.join(1)
                    elapsed = time.monotonic() - start
                    if worker.is_alive():
                        # Wake the old worker before reporting the regression.
                        listener.close()
                        check(lib.amc_credentials_set(src, c.byref(creds)))
                        worker.join(3)
                        raise RuntimeError("policy blocked until revision change")
                    if result != [0] or select.select([listener], [], [], .1)[0]:
                        raise RuntimeError(result)
                    print(case, "update_ms", round(elapsed * 1000, 3))
                    return
                with send(3):
                    frames = [pull(), pull()]
                    current = status()
                    if (current.state != a.AM_SRC_LIVE or current.generation <= before
                            or any(f[0] != current.generation for f in frames)
                            or frames[0][1] >= frames[1][1]):
                        raise RuntimeError(frames)
                    if case == "late":
                        out = c.POINTER(a.amc_frame_t)()
                        rc = lib.amc_frame_pull(sub._require(), 100, c.byref(out))
                        if rc != a.AM_ERR_SDK_DEADLINE_EXCEEDED or out:
                            raise RuntimeError(rc)
                    print(case, before, frames, "timeout=9" if case == "late" else first)


if __name__ == "__main__":
    for name in ("ordered", "late", "limit"):
        run(sys.argv[1], name)
