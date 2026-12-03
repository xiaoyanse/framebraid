"""独立存档门：合成帧实调 amc_archive_*（单文件与分段）并写后用文件源读回断言；--expect-unsupported 用解码档运行库验证封装器缺失按合同返回不支持；不用样本文件、模型、摄像头与 FFmpeg CLI。"""
import argparse
import ctypes as c
import gc
import importlib.util
import json
from pathlib import Path
import sys
import time

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "sdk" if (ROOT / "sdk/bindings").is_dir() else ROOT
sys.path.insert(0, str(SDK / "bindings/python"))
import amrt_sdk as a
from library_names import add_dll_directory, library_path
from local_paths import local_path
from perf_common import process_resources
import host_platform as host

WIDTH, HEIGHT, BITRATE_KBPS, GOP_SIZE = 320, 240, 2500, 10
FPS_NUM, FPS_DEN, WRITE_FRAMES, SEGMENT_FRAMES = 30, 1, 45, 20
EXPECTED_SEGMENT_FILES = (WRITE_FRAMES + SEGMENT_FRAMES - 1) // SEGMENT_FRAMES
REASON_MUXER_MISSING = "FFmpeg muxer is not available in the loaded runtime"
PULL_TIMEOUT_MS, READBACK_DEADLINE_S, SUBSCRIBE_DEADLINE_S = 1000, 30, 10
WORKER_BASELINE_S = 2


def checked(code, expected=0):
    assert code == expected, (code, expected)


def sized(kind):
    value = kind()
    value.struct_size = c.sizeof(value)
    return value


def sdk_workers():
    # 与 test-module-lifecycle 的 workers() 同一口径。
    return sorted(name for name in host.thread_names() if name.startswith("am-sdk-infer-"))


def expected_workers_idle():
    deadline = time.monotonic() + WORKER_BASELINE_S
    while sdk_workers():
        assert time.monotonic() < deadline, sdk_workers()
        time.sleep(0.005)


def init_context(lib, runtime_dir):
    # 运行库只经 runtime_dirs_utf8 传给 SDK，宿主不改进程环境变量。
    p = sized(a.amc_init_params_t)
    p.abi_version = a.AM_ABI_VERSION
    p.runtime_dirs_utf8 = (c.c_char_p * 1)(str(Path(runtime_dir).resolve()).encode())
    p.runtime_dir_count = 1
    ctx = c.POINTER(a.amc_context_t)()
    checked(lib.amc_init(c.byref(p), c.byref(ctx)))
    return ctx


def close_context(lib, ctx):
    state = c.c_uint32()
    checked(lib.amc_shutdown(ctx, 100, c.byref(state)))
    assert state.value == a.AM_LIFECYCLE_CLOSED, state.value
    checked(lib.amc_object_destroy(ctx))


def archive_config():
    cfg = sized(a.am_encoder_config_t)
    cfg.width, cfg.height = WIDTH, HEIGHT
    cfg.bitrate_kbps, cfg.gop_size = BITRATE_KBPS, GOP_SIZE
    cfg.fps_num, cfg.fps_den = FPS_NUM, FPS_DEN
    return cfg


def synthetic_pixel():
    row = b"".join(bytes(((x * 7) & 255, (y * 5) & 255, ((x + y) * 3) & 255, 255)) for y in range(HEIGHT) for x in range(WIDTH))
    data = (c.c_ubyte * len(row)).from_buffer_copy(row)
    view = sized(a.am_frame_view_t)
    view.width, view.height, view.format = WIDTH, HEIGHT, a.AM_PF_RGBA8
    view.plane_count = 1
    view.planes[0] = c.cast(data, c.POINTER(c.c_ubyte))
    view.strides[0] = WIDTH * 4
    view.plane_size_bytes[0] = len(row)
    pixel = sized(a.am_pixel_view_t)
    pixel.magic = a.AM_PIXEL_VIEW_MAGIC
    pixel.view = c.pointer(view)
    return data, pixel


def write_session(lib, ctx, pixel, path_template, segment_frames):
    arch = c.POINTER(a.amc_archive_t)()
    checked(lib.amc_archive_open(ctx, path_template.encode(), c.byref(archive_config()), segment_frames, c.byref(arch)))
    started = host.sdk_clock_ms()
    for _ in range(WRITE_FRAMES):
        checked(lib.amc_archive_write(arch, c.byref(pixel)))
    write_ms = host.sdk_clock_ms() - started
    state = c.c_uint32()
    checked(lib.amc_archive_close(arch, 2000, c.byref(state)))
    assert state.value == a.AM_LIFECYCLE_CLOSED, state.value
    checked(lib.amc_object_destroy(arch))
    return {"frames": WRITE_FRAMES, "segmentFrames": segment_frames, "writeMs": write_ms, "closeState": state.value}


def nal_types(payload):
    """Annex B 包里的 NAL 类型清单；残缺数据按空表记录，不在此断言（读回断言只用类型集合）。"""
    types, at = [], 0
    while True:
        found = payload.find(b"\x00\x00\x01", at)
        if found < 0:
            break
        body_at = found + 3
        if body_at < len(payload):
            types.append(payload[body_at] & 0x1F)
        at = body_at
    return types


def read_back(lib, ctx, path):
    """文件源 → 编码流订阅（PULL）→ 拉到 FILE 源 EOF；回答「存档读在新平台是否可用」。"""
    desc = sized(a.am_source_desc_t)
    desc.kind, desc.url_utf8 = a.AM_SRC_FILE, str(path).encode()
    source = c.POINTER(a.amc_source_t)()
    checked(lib.amc_source_open(ctx, c.byref(desc), c.byref(source)))
    sub_desc = sized(a.am_encoded_sub_desc_t)
    sub_desc.codec_mask, sub_desc.mode = a.AM_CODEC_H264, a.AM_SUB_PULL
    sub = c.POINTER(a.amc_encoded_sub_t)()
    deadline = time.monotonic() + SUBSCRIBE_DEADLINE_S
    while True:
        code = lib.amc_subscribe_encoded(source, c.byref(sub_desc), c.byref(sub))
        if code != a.AM_ERR_CAMERA_PROBE_PENDING:
            break
        assert time.monotonic() < deadline, "subscribe probe pending timeout"
        time.sleep(0.05)
    checked(code)
    packets = []
    deadline = time.monotonic() + READBACK_DEADLINE_S
    while True:
        assert time.monotonic() < deadline, len(packets)
        pkt = c.POINTER(a.am_encoded_packet_t)()
        code = lib.amc_encoded_pull(sub, PULL_TIMEOUT_MS, c.byref(pkt))
        if code == a.AM_ERR_CAMERA_STREAM_ENDED:
            break
        assert code in (0, a.AM_ERR_SDK_TRY_AGAIN, a.AM_ERR_SDK_DEADLINE_EXCEEDED), code
        if code != 0:
            continue
        raw = c.string_at(pkt.contents.data, pkt.contents.size)
        packets.append({"size": len(raw), "flags": pkt.contents.flags, "pts": pkt.contents.pts,
                        "nals": nal_types(raw)})
        checked(lib.amc_encoded_packet_release(pkt))
    state = c.c_uint32()
    checked(lib.amc_encoded_unsubscribe(sub, 1000, c.byref(state)))
    assert state.value == a.AM_LIFECYCLE_CLOSED, state.value
    checked(lib.amc_object_destroy(sub))
    checked(lib.amc_source_close(source, 1000, c.byref(state)))
    assert state.value == a.AM_LIFECYCLE_CLOSED, state.value
    checked(lib.amc_object_destroy(source))
    pts = [row["pts"] for row in packets]
    idr_positions = [index for index, row in enumerate(packets) if 5 in row["nals"]]
    keyflagged = [index for index, row in enumerate(packets) if row["flags"] & a.AM_PKT_KEYFRAME]
    keyflagged_without_idr = [i for i in keyflagged if 5 not in packets[i]["nals"]]
    first_nals = packets[0]["nals"]
    # 先汇读数再断言：首个失败断言携带完整读数快照，红证据一次取全。
    readout = {"packets": len(packets),
               "ptsMonotonic": all(x <= y for x, y in zip(pts, pts[1:])),
               "ptsFirstLast": [pts[0], pts[-1]],
               "idrPositions": idr_positions, "idrGap": GOP_SIZE,
               "firstPacketNals": first_nals,
               "keyframeFlagged": keyflagged,
               "keyframeFlaggedWithoutIdr": keyflagged_without_idr,
               "flagsFirst": packets[0]["flags"]}
    assert readout["ptsMonotonic"], pts
    assert readout["packets"] == WRITE_FRAMES, readout
    assert pts[0] == 0, pts
    assert {7, 8, 5} <= set(first_nals), first_nals
    assert idr_positions, pts
    assert all(b - a == GOP_SIZE for a, b in zip(idr_positions, idr_positions[1:])), idr_positions
    assert not keyflagged_without_idr, keyflagged_without_idr
    return readout


def check_boxes(path):
    blob = path.read_bytes()
    ftyp_at, moov_at = blob.find(b"ftyp"), blob.find(b"moov")
    assert len(blob) > 0 and ftyp_at >= 0 and moov_at >= 0 and ftyp_at < moov_at, (path.name, len(blob), ftyp_at, moov_at)
    return {"bytes": len(blob), "ftypAt": ftyp_at, "moovAt": moov_at}


def open_library(args):
    directory = Path(args.dll_dir).resolve()
    dll_directory = add_dll_directory(directory)
    lib = c.CDLL(str(library_path(directory, "camera")))
    a.bind(lib, "amc_")
    return dll_directory, lib


def run_positive(lib, runtime_dir, work_dir, report):
    ctx = init_context(lib, runtime_dir)
    data, pixel = synthetic_pixel()
    single_path = work_dir / "archive-single.mp4"
    report["single"] = write_session(lib, ctx, pixel, str(single_path), 0)
    report["single"]["boxes"] = check_boxes(single_path)
    report["single"]["readback"] = read_back(lib, ctx, single_path)
    segmented = write_session(lib, ctx, pixel, str(work_dir / "archive-seg-%d.mp4"), SEGMENT_FRAMES)
    files = sorted(work_dir.glob("archive-seg-*.mp4"))
    assert len(files) == EXPECTED_SEGMENT_FILES, [f.name for f in files]
    segmented["segmentFiles"] = [{"name": f.name, **check_boxes(f)} for f in files]
    report["segmented"] = segmented
    del data
    close_context(lib, ctx)


def run_expect_unsupported(lib, runtime_dir, work_dir, report):
    ctx = init_context(lib, runtime_dir)
    arch = c.POINTER(a.amc_archive_t)()
    code = lib.amc_archive_open(ctx, str(work_dir / "archive-negative.mp4").encode(), c.byref(archive_config()), 0, c.byref(arch))
    assert code == a.AM_ERR_SDK_NOT_SUPPORTED and not arch, {
        "expected": a.AM_ERR_SDK_NOT_SUPPORTED, "observed": code}
    info = sized(a.am_error_info_t)
    checked(lib.amc_get_last_error(ctx, c.byref(info)))
    details = {"code": info.code, "message": info.message_utf8.decode(),
               "source": info.source_utf8.decode(), "faultClass": info.fault_class}
    assert details["message"].startswith(REASON_MUXER_MISSING) and "mp4" in details["message"], details
    assert not list(work_dir.iterdir()), [p.name for p in work_dir.iterdir()]
    report["unsupported"] = {"entry": "amc_archive_open", "code": code,
                             "reasonExpected": REASON_MUXER_MISSING,
                             "reasonStringPresent": details["message"].startswith(REASON_MUXER_MISSING),
                             "details": details}
    close_context(lib, ctx)


def main(args):
    out = local_path(args.output, "evidence", fresh=True)
    out.mkdir(parents=True)
    work = local_path(args.work, "tests", fresh=True)
    work.mkdir(parents=True)
    assert Path(args.runtime_dir).is_absolute(), args.runtime_dir
    report = {"platform": sys.platform, "runtimeDir": str(Path(args.runtime_dir).resolve()),
              "workDir": str(work), "expectUnsupported": args.expect_unsupported,
              "config": {"width": WIDTH, "height": HEIGHT, "bitrateKbps": BITRATE_KBPS, "gop": GOP_SIZE,
                         "fps": [FPS_NUM, FPS_DEN], "writeFrames": WRITE_FRAMES,
                         "segmentFrames": SEGMENT_FRAMES, "expectedSegmentFiles": EXPECTED_SEGMENT_FILES}}
    dll_directory, lib = open_library(args)
    try:
        if args.expect_unsupported:
            run_expect_unsupported(lib, args.runtime_dir, work, report)
        else:
            run_positive(lib, args.runtime_dir, work, report)
        expected_workers_idle()
        gc.collect()
        resources = process_resources()
        report["exitResources"] = dict(sdkWorkers=len(sdk_workers()), **resources)
        assert report["exitResources"]["sdkWorkers"] == 0, report["exitResources"]
    finally:
        dll_directory.close()
    (out / "result.json").write_bytes((json.dumps(report, indent=2) + "\n").encode("utf-8"))
    print(json.dumps(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--dll-dir", required=True)
    parser.add_argument("--runtime-dir", required=True, help="FFmpeg 运行库目录（绝对路径，编码档含 mp4 封装器）")
    parser.add_argument("--output", required=True, help="结果 JSON 目录（必须还不存在，在 .local/evidence 下）")
    parser.add_argument("--work", required=True, help="存档产物目录（必须还不存在，在 .local/tests 下）")
    parser.add_argument("--expect-unsupported", action="store_true", help="解码档运行库：存档入口必须返回不支持")
    args = parser.parse_args()
    main(args)
