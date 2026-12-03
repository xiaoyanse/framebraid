"""回环 RTMP 推流门：SDK 推流端 + 本地 MediaMTX + SDK 软解当收流读者；不依赖 ffprobe，不连现场设备。"""
import argparse
import ctypes as c
import json
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "sdk" if (ROOT / "sdk/bindings").is_dir() else ROOT
sys.path.insert(0, str(SDK / "bindings/python"))
import amrt_sdk as a
from library_names import add_dll_directory, library_path
from local_paths import local_path
from perf_common import file_sha256, process_resources
import host_platform as host
from stream_loopback import free_port, server_config, start_server, stop, wait_port

WIDTH, HEIGHT = 320, 240
BLOCK_COLUMNS, BLOCK_ROWS = 4, 3
BLOCK_W, BLOCK_H = WIDTH // BLOCK_COLUMNS, HEIGHT // BLOCK_ROWS
FRAME_STRIDE = WIDTH * 4
TARGET_DECODED_FRAMES, WARMUP_FRAMES, RESTORE_WRITES = 20, 60, 30
FRAME_INTERVAL_S = 0.033
BITRATE_KBPS, GOP_SIZE, FPS_NUM, FPS_DEN = 2500, 10, 30, 1
STREAM_QUEUE_ITEMS, STREAM_QUEUE_BYTES = 64, 1 << 20
BLOCK_TOLERANCE = 12
# 探针跑实测块均值最大偏差 2；12 为其 6 倍且低于最小块间均值差 15，块/通道错乱必触发。
BLOCK_TOLERANCE_BASIS = ("probe run measured worst block-mean deviation 2; "
                         "12 is 6x that and below the 15 minimum between-block mean gap, "
                         "so a block or channel mix-up trips it")
CONNECT_BUDGET_CODES = (a.AM_ERR_CAMERA_TIMEOUT, a.AM_ERR_CAMERA_UNREACHABLE)
MAX_BACKOFF_MS = 30000
MUXER_DETAIL_PREFIX = "FFmpeg muxer is not available in the loaded runtime"


def checked(code):
    if code != a.AM_OK:
        raise RuntimeError(f"SDK error {code}")


def sized(kind):
    value = kind()
    value.struct_size = c.sizeof(value)
    return value


def close(lib, obj, method):
    state = c.c_uint32()
    deadline = time.monotonic() + 8
    while True:
        checked(method(obj, 250, c.byref(state)))
        if state.value == a.AM_LIFECYCLE_CLOSED:
            break
        assert time.monotonic() < deadline, state.value
    checked(lib.amc_object_destroy(obj))


def stats_snapshot(lib, ctx):
    pointer = c.POINTER(a.am_stats_t)()
    checked(lib.amc_get_stats(ctx, None, c.byref(pointer)))
    try:
        keys = ("frames_decoded", "frames_dropped", "dropped", "reconnect_count",
                "resync_count", "threads_active", "threads_peak", "external_held_items")
        return {key: getattr(pointer.contents, key) for key in keys}
    finally:
        checked(lib.amc_stats_release(pointer))


def sdk_workers():
    # 与 test-module-lifecycle 的 workers() 同一口径。
    return sorted(name for name in host.thread_names() if name.startswith("am-sdk-infer-"))


def wait_workers_back_to(baseline):
    deadline = time.monotonic() + 2
    while True:
        names = sdk_workers()
        if len(names) == len(baseline):
            return names
        assert time.monotonic() < deadline, names
        time.sleep(0.005)


def load_camera(dll_dir):
    dll_directory = add_dll_directory(Path(dll_dir).resolve())
    lib = c.CDLL(str(library_path(Path(dll_dir).resolve(), "camera")))
    a.bind(lib, "amc_", require_all=True)
    return dll_directory, lib


def init_context(lib, runtime_dir):
    # 运行库只经 runtime_dirs_utf8 传给 SDK，宿主不改进程环境变量。
    params = sized(a.amc_init_params_t)
    params.abi_version = a.AM_ABI_VERSION
    params.runtime_dirs_utf8 = (c.c_char_p * 1)(str(runtime_dir).encode())
    params.runtime_dir_count = 1
    ctx = c.POINTER(a.amc_context_t)()
    checked(lib.amc_init(c.byref(params), c.byref(ctx)))
    return ctx


def encoder_config():
    cfg = sized(a.am_encoder_config_t)
    cfg.width, cfg.height = WIDTH, HEIGHT
    cfg.bitrate_kbps, cfg.gop_size = BITRATE_KBPS, GOP_SIZE
    cfg.fps_num, cfg.fps_den = FPS_NUM, FPS_DEN
    cfg.queue_max_items, cfg.queue_max_bytes = STREAM_QUEUE_ITEMS, STREAM_QUEUE_BYTES
    return cfg


def open_stream(lib, ctx, url):
    stream = c.POINTER(a.amc_stream_t)()
    checked(lib.amc_stream_open(ctx, url.encode(), c.byref(encoder_config()), c.byref(stream)))
    assert stream, "stream handle must be non-null after open"
    return stream


def make_pixel_view(buffer):
    view = sized(a.am_frame_view_t)
    view.width, view.height, view.format = WIDTH, HEIGHT, a.AM_PF_RGBA8
    view.plane_count = 1
    view.planes[0] = c.cast(buffer, c.POINTER(c.c_ubyte))
    view.strides[0] = FRAME_STRIDE
    view.plane_size_bytes[0] = len(buffer)
    pixel = sized(a.am_pixel_view_t)
    pixel.magic = a.AM_PIXEL_VIEW_MAGIC
    pixel.view = c.pointer(view)
    return pixel


def paced_write(lib, stream, pixel, last_write):
    now = time.monotonic()
    if now - last_write < FRAME_INTERVAL_S:
        time.sleep(FRAME_INTERVAL_S - (now - last_write))
    checked(lib.amc_stream_write(stream, c.byref(pixel)))
    return time.monotonic()


def pump_frames(lib, stream, pixel, frames_count):
    last_write = time.monotonic()
    for _ in range(frames_count):
        last_write = paced_write(lib, stream, pixel, last_write)


def make_pattern():
    """4×3 个 80×80 纯色块合成帧：RGB 三通道阶梯错开，块间均值差可检出错乱。"""
    expected = [(30 + index * 19, 240 - index * 19, 60 + index * 15) for index in range(BLOCK_COLUMNS * BLOCK_ROWS)]
    raw = bytearray(WIDTH * HEIGHT * 4)
    for index, (red, green, blue) in enumerate(expected):
        row_chunk = bytes((red, green, blue, 255)) * BLOCK_W
        x0 = (index % BLOCK_COLUMNS) * BLOCK_W
        y0 = (index // BLOCK_COLUMNS) * BLOCK_H
        for y in range(y0, y0 + BLOCK_H):
            base = y * FRAME_STRIDE + x0 * 4
            raw[base:base + len(row_chunk)] = row_chunk
    return bytes(raw), expected


def block_means(pixels, stride):
    means = []
    for index in range(BLOCK_COLUMNS * BLOCK_ROWS):
        x0 = (index % BLOCK_COLUMNS) * BLOCK_W
        y0 = (index // BLOCK_COLUMNS) * BLOCK_H
        total_r = total_g = total_b = 0
        for y in range(y0, y0 + BLOCK_H):
            row = pixels[y * stride + x0 * 4:y * stride + (x0 + BLOCK_W) * 4]
            total_r += sum(row[0::4])
            total_g += sum(row[1::4])
            total_b += sum(row[2::4])
        count = BLOCK_W * BLOCK_H
        means.append((total_r // count, total_g // count, total_b // count))
    return means


def verify_pattern(collected, expected):
    worst = max(
        max(abs(actual[channel] - want[channel]) for channel in range(3))
        for pixels, stride in collected
        for actual, want in zip(block_means(pixels, stride), expected)
    )
    assert worst <= BLOCK_TOLERANCE, f"decoded block-mean deviation {worst} exceeds tolerance {BLOCK_TOLERANCE}"
    return worst


def error_info(lib, owner):
    info = sized(a.am_error_info_t)
    checked(lib.amc_get_last_error(owner, c.byref(info)))
    return {"code": info.code, "source": info.source_utf8.decode(),
            "message": info.message_utf8.decode(), "faultClass": info.fault_class}


def stream_status(lib, stream):
    status = sized(a.am_stream_status_t)
    checked(lib.amc_stream_get_status(stream, c.byref(status)))
    return {"connectionState": status.connection_state, "reconnectAttempts": status.reconnect_attempts,
            "bytesWritten": status.bytes_written, "backoffMs": status.backoff_ms,
            "lastErrorStatus": status.last_error_status}


def assert_connected_fresh(status):
    assert status["connectionState"] == a.AM_STREAM_CONNECTED, status
    assert status["reconnectAttempts"] == 0 and status["backoffMs"] == 0 and status["lastErrorStatus"] == 0, status


def open_reader(lib, ctx, stream, pixel, rtsp_url):
    """读者照现有 RTSP 门：带凭据（无凭据 SDK 静默不拨号）、encoded 订阅先行；
    订阅重试期间持续推帧——探测窗口要吃得到数据才收敛。"""
    creds = sized(a.am_credential_data_t)
    creds.username_utf8 = b"gate-reader"
    creds.password_utf8 = b"gate-local"
    desc = sized(a.am_source_desc_t)
    desc.kind, desc.url_utf8 = a.AM_SRC_RTSP_URL, rtsp_url.encode()
    desc.creds = c.pointer(creds)
    source = c.POINTER(a.amc_source_t)()
    checked(lib.amc_source_open(ctx, c.byref(desc), c.byref(source)))
    checked(lib.amc_source_set_decode_policy(source, a.AM_DHW_SOFTWARE_ONLY))
    encoded_desc = sized(a.am_encoded_sub_desc_t)
    encoded_desc.codec_mask, encoded_desc.mode = a.AM_CODEC_H264, a.AM_SUB_PULL
    encoded_desc.queue_max_items, encoded_desc.queue_max_bytes = 36, 8 * 1024 * 1024
    encoded = c.POINTER(a.amc_encoded_sub_t)()
    frames_desc = sized(a.am_frame_sub_desc_t)
    frames_desc.pixel_format, frames_desc.mode = a.AM_PF_RGBA8, a.AM_SUB_PULL
    frames_desc.queue_max_items, frames_desc.queue_max_bytes = 4, 2 * 1024 * 1024
    frames = c.POINTER(a.amc_frame_sub_t)()
    deadline = time.monotonic() + 30
    last_write = time.monotonic()
    while True:
        code = lib.amc_subscribe_encoded(source, c.byref(encoded_desc), c.byref(encoded))
        if code != a.AM_ERR_CAMERA_PROBE_PENDING:
            checked(code)
            break
        assert time.monotonic() < deadline, "encoded subscribe never left probe-pending"
        last_write = paced_write(lib, stream, pixel, last_write)
    while True:
        code = lib.amc_subscribe_frames(source, c.byref(frames_desc), c.byref(frames))
        if code != a.AM_ERR_CAMERA_PROBE_PENDING:
            checked(code)
            break
        assert time.monotonic() < deadline, "frames subscribe never left probe-pending"
        last_write = paced_write(lib, stream, pixel, last_write)
    return source, frames, encoded, creds


def collect_frames(lib, stream, pixel, frames, encoded):
    collected = []
    packets = 0
    deadline = time.monotonic() + 40
    last_write = time.monotonic()
    while len(collected) < TARGET_DECODED_FRAMES:
        assert time.monotonic() < deadline, f"decoded frame deadline: only {len(collected)} frames"
        last_write = paced_write(lib, stream, pixel, last_write)
        packet = c.POINTER(a.am_encoded_packet_t)()
        code = lib.amc_encoded_pull(encoded, 0, c.byref(packet))
        if code == a.AM_OK:
            packets += 1
            checked(lib.amc_encoded_packet_release(packet))
        elif code not in (a.AM_ERR_SDK_TRY_AGAIN, a.AM_ERR_SDK_DEADLINE_EXCEEDED):
            checked(code)
        frame = c.POINTER(a.amc_frame_t)()
        code = lib.amc_frame_pull(frames, 100, c.byref(frame))
        if code in (a.AM_ERR_SDK_TRY_AGAIN, a.AM_ERR_SDK_DEADLINE_EXCEEDED):
            continue
        checked(code)
        try:
            view = sized(a.am_frame_view_t)
            checked(lib.amc_frame_get_view(frame, c.byref(view)))
            shape = (view.width, view.height, view.format, view.plane_count)
            assert shape == (WIDTH, HEIGHT, a.AM_PF_RGBA8, 1), shape
            collected.append((c.string_at(view.planes[0], view.plane_size_bytes[0]), int(view.strides[0])))
        finally:
            checked(lib.amc_frame_release(frame))
    return collected, packets


def push_and_collect(lib, ctx, args, config, work, servers, pixel, expected, rtmp_port, rtsp_port):
    """起自己的服务端 → 推流建连 → SDK 软解读回并关读者；流句柄保持打开交还调用方。"""
    with (work / "server.log").open("wb") as log:
        servers.append(start_server(args.mediamtx, config, log))
        wait_port(rtmp_port, servers[-1], True, 8)
        wait_port(rtsp_port, servers[-1], True, 8)
        stream = open_stream(lib, ctx, f"rtmp://127.0.0.1:{rtmp_port}/gate/stream")
        status_open = stream_status(lib, stream)
        assert_connected_fresh(status_open)
        assert status_open["bytesWritten"] == 0, status_open
        pump_frames(lib, stream, pixel, WARMUP_FRAMES)
        source, frames, encoded, creds = open_reader(lib, ctx, stream, pixel,
                                                     f"rtsp://127.0.0.1:{rtsp_port}/gate/stream")
        try:
            collected, packets = collect_frames(lib, stream, pixel, frames, encoded)
        finally:
            close(lib, encoded, lib.amc_encoded_unsubscribe)
            close(lib, frames, lib.amc_frame_unsubscribe)
            close(lib, source, lib.amc_source_close)
            reader_stats = stats_snapshot(lib, ctx)
            assert reader_stats["external_held_items"] == 0, reader_stats
        status_pushed = stream_status(lib, stream)
        assert_connected_fresh(status_pushed)
        assert status_pushed["bytesWritten"] > 0, status_pushed
    worst = verify_pattern(collected, expected)
    return stream, status_open, status_pushed, collected, worst, reader_stats | {"encodedPackets": packets}


def build_identity(lib, dll, runtime_dir, scope):
    version = sized(a.am_version_info_t)
    checked(lib.amc_get_version_info(c.byref(version)))
    return {"dll_sha256": file_sha256(dll), "build_notes": version.runtime_notes_utf8.decode(),
            "runtime": {p.name: file_sha256(p) for p in sorted(runtime_dir.iterdir()) if p.is_file()},
            "observer_sha256": file_sha256(Path(__file__)), "scope": scope}


def disconnect_arm(lib, stream, pixel, mediamtx, config, servers, rtmp_port, bytes_before):
    """断线对照臂：停自己的服务端 → write 退避预算耗尽 → 重启服务端 → write 内部重连续推。"""
    with (Path(config).parent / "server.log").open("ab") as log:
        stop(servers.pop())
        wait_port(rtmp_port, None, False, 6)
        started = time.monotonic()
        broken_code = lib.amc_stream_write(stream, c.byref(pixel))
        disconnect_ms = int((time.monotonic() - started) * 1000)
        status_broken = stream_status(lib, stream)
        servers.append(start_server(mediamtx, config, log))
        wait_port(rtmp_port, servers[-1], True, 8)
        started = time.monotonic()
        checked(lib.amc_stream_write(stream, c.byref(pixel)))
        reconnect_ms = int((time.monotonic() - started) * 1000)
        pump_frames(lib, stream, pixel, RESTORE_WRITES)
        status_restored = stream_status(lib, stream)
    assert broken_code == a.AM_ERR_CAMERA_TIMEOUT, f"budget-exhausted write must be camera.timeout, got {broken_code}"
    assert status_broken["connectionState"] == a.AM_STREAM_DISCONNECTED, status_broken
    assert status_broken["reconnectAttempts"] > 0, status_broken
    assert 0 < status_broken["backoffMs"] <= MAX_BACKOFF_MS, status_broken
    assert status_broken["lastErrorStatus"] == broken_code, status_broken
    assert status_broken["bytesWritten"] >= bytes_before, status_broken
    attempts_after = status_broken["reconnectAttempts"]
    assert status_restored["connectionState"] == a.AM_STREAM_CONNECTED, status_restored
    assert status_restored["bytesWritten"] > bytes_before, status_restored
    assert status_restored["reconnectAttempts"] > attempts_after, status_restored
    assert status_restored["backoffMs"] > 0, status_restored
    assert status_restored["lastErrorStatus"] == a.AM_ERR_CAMERA_TIMEOUT, status_restored
    return {"writeStatus": broken_code, "writeElapsedMs": disconnect_ms, "bytesBefore": bytes_before,
            "statusAfter": status_broken,
            "reconnect": {"writeStatus": 0, "writeElapsedMs": reconnect_ms,
                          "attemptsAfterExhaustion": attempts_after, "statusAfter": status_restored}}


def refusal_arms(lib, ctx):
    rows = []
    for bad_url in ("rtmps://127.0.0.1:1/x", "http://127.0.0.1:1/x"):
        probe = c.POINTER(a.amc_stream_t)()
        code = lib.amc_stream_open(ctx, bad_url.encode(), c.byref(encoder_config()), c.byref(probe))
        rows.append({"url": bad_url, "status": code})
        assert code == a.AM_ERR_CAMERA_URL_INVALID and not probe, (bad_url, code)
    dead_port = free_port()
    dead_stream = c.POINTER(a.amc_stream_t)()
    started = time.monotonic()
    dead_code = lib.amc_stream_open(ctx, f"rtmp://127.0.0.1:{dead_port}/gate/stream".encode(),
                                    c.byref(encoder_config()), c.byref(dead_stream))
    elapsed = int((time.monotonic() - started) * 1000)
    assert dead_code in CONNECT_BUDGET_CODES and not dead_stream, (dead_code, dead_stream)
    return rows, {"port": dead_port, "status": dead_code, "elapsedMs": elapsed, "error": error_info(lib, ctx)}


def run_gate(args):
    work = local_path(args.work, "tests", fresh=True)
    output = local_path(args.output, "evidence", fresh=True)
    work.mkdir(parents=True)
    output.mkdir(parents=True)
    runtime_dir = Path(args.runtime_dir).resolve()
    dll_directory, lib = load_camera(args.dll_dir)
    servers = []
    try:
        workers_baseline = sdk_workers()
        ctx = init_context(lib, runtime_dir)
        try:
            identity = build_identity(lib, library_path(Path(args.dll_dir).resolve(), "camera"), runtime_dir,
                                      scope="loopback RTMP push; no ffprobe; not performance or soak")
            rtsp_port, rtmp_port = free_port(), free_port()
            assert rtsp_port != rtmp_port, (rtsp_port, rtmp_port)
            config = work / "mediamtx.yml"
            server_config(config, rtsp_port, rtmp_port)
            pattern_bytes, expected = make_pattern()
            buffer = (c.c_ubyte * len(pattern_bytes)).from_buffer_copy(pattern_bytes)
            pixel = make_pixel_view(buffer)
            stream, status_open, status_pushed, collected, worst, reader_stats = push_and_collect(
                lib, ctx, args, config, work, servers, pixel, expected, rtmp_port, rtsp_port)
            try:
                arm = disconnect_arm(lib, stream, pixel, args.mediamtx, config, servers, rtmp_port,
                                     status_pushed["bytesWritten"])
            finally:
                close(lib, stream, lib.amc_stream_close)
            url_rows, unreachable = refusal_arms(lib, ctx)
        finally:
            close(lib, ctx, lib.amc_shutdown)
        workers_after = wait_workers_back_to(workers_baseline)
        result = {"passed": True, "mode": "gate", "ports": {"rtmp": rtmp_port, "rtsp": rtsp_port},
                  "push": {"framesWritten": WARMUP_FRAMES + TARGET_DECODED_FRAMES + RESTORE_WRITES,
                           "decodedFrames": len(collected), "dimensions": [WIDTH, HEIGHT],
                           "blockTolerance": BLOCK_TOLERANCE, "blockToleranceBasis": BLOCK_TOLERANCE_BASIS,
                           "worstBlockMeanDeviation": worst,
                           "statusAfterOpen": status_open, "statusAfterPush": status_pushed},
                  "disconnectArm": arm, "urlRule": url_rows, "unreachable": unreachable, "reader": reader_stats,
                  "sdkWorkersBaseline": workers_baseline, "sdkWorkersAfter": workers_after,
                  "processResources": process_resources(), "identity": identity}
        (output / "result.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        return result
    finally:
        for process in servers:
            stop(process)
        dll_directory.close()


def run_negative(args):
    output = local_path(args.output, "evidence", fresh=True)
    output.mkdir(parents=True)
    runtime_dir = Path(args.runtime_dir).resolve()
    dll_directory, lib = load_camera(args.dll_dir)
    try:
        ctx = init_context(lib, runtime_dir)
        try:
            identity = build_identity(lib, library_path(Path(args.dll_dir).resolve(), "camera"), runtime_dir,
                                      scope="decode-only runtime must report unsupported with muxer-unavailable detail")
            stream = c.POINTER(a.amc_stream_t)()
            code = lib.amc_stream_open(ctx, b"rtmp://127.0.0.1:1/gate/stream",
                                       c.byref(encoder_config()), c.byref(stream))
            detail = error_info(lib, ctx)
            reading = {"mode": "expect-unsupported", "identity": identity,
                       "expected": {"status": a.AM_ERR_SDK_NOT_SUPPORTED, "messagePrefix": MUXER_DETAIL_PREFIX},
                       "actual": {"status": code, "streamNull": not stream, "detail": detail},
                       "ok": code == a.AM_ERR_SDK_NOT_SUPPORTED and not stream
                       and detail["message"].startswith(MUXER_DETAIL_PREFIX)}
            (output / "result.json").write_text(json.dumps(reading, ensure_ascii=False, indent=2) + "\n",
                                                encoding="utf-8")
            assert reading["ok"], (f"decode-only runtime contract mismatch: expected status "
                                   f"{a.AM_ERR_SDK_NOT_SUPPORTED} with detail message starting "
                                   f"{MUXER_DETAIL_PREFIX!r}, got status {code}, detail {detail}")
            return reading
        finally:
            close(lib, ctx, lib.amc_shutdown)
    finally:
        dll_directory.close()


def main(args):
    if args.expect_unsupported:
        result = run_negative(args)
    else:
        result = run_gate(args)
    summary = dict(result, identity={key: result["identity"][key] for key in ("dll_sha256", "scope")})
    print(json.dumps(summary, ensure_ascii=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--dll-dir", required=True)
    parser.add_argument("--runtime-dir", required=True, help="FFmpeg 运行库目录（绝对路径；编码档含 libx264）")
    parser.add_argument("--output", required=True, help="结果 JSON 目录（必须还不存在，在 .local/evidence 下）")
    parser.add_argument("--work", help="服务端日志与配置目录（必须还不存在，在 .local/tests 下）")
    parser.add_argument("--mediamtx", help="MediaMTX 可执行文件；--expect-unsupported 之外必填")
    parser.add_argument("--expect-unsupported", action="store_true",
                        help="解码档运行库：推流入口必须返回不支持且详情以封装器缺失短语开头")
    args = parser.parse_args()
    if not args.expect_unsupported and (args.work is None or args.mediamtx is None):
        parser.error("--work and --mediamtx are required unless --expect-unsupported")
    main(args)
