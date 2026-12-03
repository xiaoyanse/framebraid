"""MediaMTX 回环服务支撑：随机端口、等端口开/关、生成配置、起停进程；只清理自己起的进程。"""
import socket
import subprocess
import time
from pathlib import Path


def free_port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def wait_port(port, process, want_open, timeout_s):
    """轮询回环端口到期望状态；process 给出时一并守进程存活。"""
    deadline = time.monotonic() + timeout_s
    while True:
        assert process is None or process.poll() is None, f"mediamtx exited while waiting on port {port}"
        opened = False
        try:
            with socket.create_connection(("127.0.0.1", port), 0.2):
                opened = True
        except OSError:
            pass
        if opened == want_open:
            return
        assert time.monotonic() < deadline, f"loopback port {port} never {'opened' if want_open else 'closed'}"
        time.sleep(0.05)


def server_config(path, rtsp_port, rtmp_port):
    # 只开 RTMP 与 RTSP、仅回环；paths.all_others 接受任意路径发布/读取（同 rtmp-gate.yml 口径）。
    path.write_text(
        f"logLevel: warn\nrtspAddress: 127.0.0.1:{rtsp_port}\nrtspTransports: [tcp]\nrtmp: yes\n"
        f"rtmpAddress: 127.0.0.1:{rtmp_port}\nhls: no\nwebrtc: no\nsrt: no\nmoq: no\napi: no\npprof: no\n"
        "paths:\n  all_others:\n",
        encoding="utf-8",
    )


def start_server(mediamtx, config, log):
    executable = Path(mediamtx).resolve()
    if not executable.is_file():
        raise FileNotFoundError(f"mediamtx executable not found: {executable}")
    return subprocess.Popen([str(executable), str(config)], cwd=str(config.parent),
                            stdout=log, stderr=subprocess.STDOUT)


def stop(process):
    if process is None or process.poll() is not None:
        return
    process.terminate()
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait(timeout=5)
