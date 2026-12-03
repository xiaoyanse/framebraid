"""独立编码器门：合成帧实调 amc_encoder_*，按 Annex B/GOP/尺寸断言输出包流；--expect-unsupported 用解码档运行库验证编码器缺失按合同返回不支持；不用样本文件、模型、摄像头与 FFmpeg CLI。"""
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
FPS_NUM, FPS_DEN, FRAME_COUNT = 30, 1, 35
MIN_PACKETS = 30  # 编码器有延迟时包数少于帧数；zerolatency 实测 1:1=35，下限保守取 30
REASON_ENCODER_MISSING = "FFmpeg encoder is not available in the loaded runtime"
RECEIVE_DEADLINE_S = 10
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


def annexb_nals(data):
    """按起始码切 NAL；不带起始码或切出空 NAL 返回 None（数据残缺不猜测）。"""
    matches, at = [], 0
    while (found := data.find(b"\x00\x00\x01", at)) >= 0:
        matches.append(found)
        at = found + 3
    if not matches:
        return None
    zero_starts = []
    for k in matches:
        z = k
        while z > 0 and data[z - 1] == 0:
            z -= 1
        zero_starts.append(z)
    if zero_starts[0] != 0:
        return None
    payloads = []
    for index, k in enumerate(matches):
        end = zero_starts[index + 1] if index + 1 < len(matches) else len(data)
        payload = data[k + 3:end]
        if not payload:
            return None
        payloads.append(payload)
    return payloads


class BitReader:
    def __init__(self, data):
        self.data = data
        self.pos = 0

    def bit(self):
        if self.pos >= len(self.data) * 8:
            raise ValueError("sps bit overflow")
        value = (self.data[self.pos >> 3] >> (7 - (self.pos & 7))) & 1
        self.pos += 1
        return value

    def bits(self, count):
        return sum(self.bit() << (count - 1 - i) for i in range(count))

    def ue(self):
        zeros = 0
        while self.bit() == 0:
            zeros += 1
            if zeros > 31:
                raise ValueError("sps ue overflow")
        return (1 << zeros) - 1 + (self.bits(zeros) if zeros else 0)

    def se(self):
        value = self.ue()
        return (value + 1) // 2 if value % 2 else -(value // 2)


def skip_scaling_lists(reader, size):
    last_scale, next_scale = 8, 8
    for _ in range(size):
        if next_scale != 0:
            next_scale = (last_scale + reader.se() + 256) % 256
        if next_scale != 0:
            last_scale = next_scale


def parse_sps_dimensions(rbsp):
    """SPS RBSP → (宽, 高)；只深解 Constrained/Main/High 族（66/77/88/100/110/122/244），其余抛 ValueError 由调用方退化为「未解析」。"""
    reader = BitReader(rbsp)
    profile_idc = reader.bits(8)
    reader.bits(16)
    reader.ue()
    chroma_format = 1
    if profile_idc in (100, 110, 122, 244):
        chroma_format = reader.ue()
        if chroma_format == 3:
            reader.bit()
        reader.ue()
        reader.ue()
        reader.bit()
        if reader.bit():
            for _ in range(8):
                if reader.bit():
                    skip_scaling_lists(reader, 16)
                else:
                    skip_scaling_lists(reader, 64)
    elif profile_idc not in (66, 77, 88):
        raise ValueError("unsupported profile %d" % profile_idc)
    reader.ue()
    poc_type = reader.ue()
    if poc_type == 0:
        reader.ue()
    elif poc_type == 1:
        reader.bit()
        reader.se()
        reader.se()
        for _ in range(reader.ue()):
            reader.se()
    elif poc_type != 2:
        raise ValueError("unknown poc type %d" % poc_type)
    reader.ue()
    reader.bit()
    width_mbs = reader.ue() + 1
    height_map = reader.ue() + 1
    frame_mbs_only = reader.bit()
    if not frame_mbs_only:
        reader.bit()
    reader.bit()
    crop = [0, 0, 0, 0]
    if reader.bit():
        crop = [reader.ue() for _ in range(4)]
    sub = {0: (1, 1), 1: (2, 2), 2: (2, 1), 3: (1, 1)}[chroma_format]
    unit_x = 1 if chroma_format == 0 else sub[0]
    unit_y = (2 - frame_mbs_only) if chroma_format == 0 else sub[1] * (2 - frame_mbs_only)
    width = width_mbs * 16 - (crop[0] + crop[1]) * unit_x
    height = (2 - frame_mbs_only) * height_map * 16 - (crop[2] + crop[3]) * unit_y
    if width <= 0 or height <= 0:
        raise ValueError("non-positive sps dimensions")
    return width, height


def unescape_rbsp(payload):
    body = payload[1:]
    out, i = bytearray(), 0
    while i < len(body):
        if i + 2 < len(body) and body[i] == 0 and body[i + 1] == 0 and body[i + 2] == 3:
            out.extend((0, 0))
            i += 3
        else:
            out.append(body[i])
            i += 1
    return bytes(out)


def encoder_config():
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


def check_config_rejected(lib, ctx, field, value):
    cfg = encoder_config()
    setattr(cfg, field, value)
    encoder = c.POINTER(a.amc_encoder_t)()
    code = lib.amc_encoder_create(ctx, c.byref(cfg), c.byref(encoder))
    assert code == a.AM_ERR_SDK_INVALID_ARGUMENT and not encoder, (field, value, code)
    return code


def collect_packets(lib, encoder):
    # drain 是同步冲刷，返回后包队列已定；receive(wait=0) 取到 TRY_AGAIN 即收空。
    packets = []
    deadline = time.monotonic() + RECEIVE_DEADLINE_S
    while True:
        pkt = c.POINTER(a.am_encoded_packet_t)()
        code = lib.amc_encoder_receive(encoder, 0, c.byref(pkt))
        if code == a.AM_ERR_SDK_TRY_AGAIN:
            break
        checked(code)
        assert time.monotonic() < deadline, len(packets)
        raw = c.string_at(pkt.contents.data, pkt.contents.size)
        packets.append({"size": len(raw), "flags": pkt.contents.flags, "pts": pkt.contents.pts, "payload": raw})
        checked(lib.amc_encoded_packet_release(pkt))
    return packets


def assert_packet_stream(packets, readings):
    assert len(packets) >= MIN_PACKETS, len(packets)
    nals_per_packet = []
    for row in packets:
        assert row["payload"].startswith((b"\x00\x00\x01", b"\x00\x00\x00\x01")), row["payload"][:8]
        nals = annexb_nals(row["payload"])
        assert nals, row["payload"][:8]
        nals_per_packet.append([payload[0] & 0x1F for payload in nals])
    first_types = nals_per_packet[0]
    assert 7 in first_types and 8 in first_types, first_types
    idr_positions = [index for index, types in enumerate(nals_per_packet) if 5 in types]
    assert idr_positions and idr_positions[0] == 0, idr_positions
    assert all(b - a == GOP_SIZE for a, b in zip(idr_positions, idr_positions[1:])), idr_positions
    pts = [row["pts"] for row in packets]
    assert all(x <= y for x, y in zip(pts, pts[1:])), pts
    sps_size = None
    for payload in annexb_nals(packets[0]["payload"]):
        if payload[0] & 0x1F == 7:
            try:
                sps_size = parse_sps_dimensions(unescape_rbsp(payload))
            except ValueError:
                sps_size = None
            break
    readings.update({
        "packets": len(packets), "minPackets": MIN_PACKETS, "firstPacketNals": first_types,
        "idrPositions": idr_positions, "idrGap": GOP_SIZE, "ptsMonotonic": True,
        "ptsFirstLast": [pts[0], pts[-1]], "annexBSplitClean": True,
        "flagsFirst": packets[0]["flags"], "flagsLast": packets[-1]["flags"],
        "spsParsed": sps_size is not None,
        "spsSize": list(sps_size) if sps_size is not None else "unparsed",
    })


def open_library(args):
    directory = Path(args.dll_dir).resolve()
    dll_directory = add_dll_directory(directory)
    lib = c.CDLL(str(library_path(directory, "camera")))
    a.bind(lib, "amc_")
    return dll_directory, lib


def run_positive(lib, runtime_dir, report):
    ctx = init_context(lib, runtime_dir)
    report["configValidation"] = {name + str(value): check_config_rejected(lib, ctx, name, value)
                                  for name, value in (("width", 0), ("width", 8193), ("height", 15))}
    encoder = c.POINTER(a.amc_encoder_t)()
    checked(lib.amc_encoder_create(ctx, c.byref(encoder_config()), c.byref(encoder)))
    data, pixel = synthetic_pixel()
    started = host.sdk_clock_ms()
    for _ in range(FRAME_COUNT):
        checked(lib.amc_encoder_encode(encoder, c.byref(pixel)))
    encode_ms = host.sdk_clock_ms() - started
    checked(lib.amc_encoder_drain(encoder))
    packets = collect_packets(lib, encoder)
    readings = {"frames": FRAME_COUNT, "encodeMs": encode_ms, "encoderInfoExport": False}
    assert_packet_stream(packets, readings)
    report["encoding"] = readings
    del data
    state = c.c_uint32()
    checked(lib.amc_encoder_close(encoder, 1000, c.byref(state)))
    assert state.value == a.AM_LIFECYCLE_CLOSED, state.value
    report["close"] = {"state": state.value}
    checked(lib.amc_object_destroy(encoder))
    close_context(lib, ctx)


def run_expect_unsupported(lib, runtime_dir, report):
    ctx = init_context(lib, runtime_dir)
    encoder = c.POINTER(a.amc_encoder_t)()
    code = lib.amc_encoder_create(ctx, c.byref(encoder_config()), c.byref(encoder))
    assert code == a.AM_ERR_SDK_NOT_SUPPORTED and not encoder, {
        "expected": a.AM_ERR_SDK_NOT_SUPPORTED, "observed": code}
    info = sized(a.am_error_info_t)
    checked(lib.amc_get_last_error(ctx, c.byref(info)))
    details = {"code": info.code, "message": info.message_utf8.decode(),
               "source": info.source_utf8.decode(), "faultClass": info.fault_class}
    assert details["message"].startswith(REASON_ENCODER_MISSING) and "libx264" in details["message"], details
    report["unsupported"] = {"entry": "amc_encoder_create", "code": code,
                             "reasonExpected": REASON_ENCODER_MISSING,
                             "reasonStringPresent": details["message"].startswith(REASON_ENCODER_MISSING),
                             "details": details}
    close_context(lib, ctx)


def main(args):
    out = local_path(args.output, "evidence", fresh=True)
    out.mkdir(parents=True)
    assert Path(args.runtime_dir).is_absolute(), args.runtime_dir
    report = {"platform": sys.platform, "runtimeDir": str(Path(args.runtime_dir).resolve()),
              "expectUnsupported": args.expect_unsupported,
              "config": {"width": WIDTH, "height": HEIGHT, "bitrateKbps": BITRATE_KBPS, "gop": GOP_SIZE,
                         "fps": [FPS_NUM, FPS_DEN], "frames": FRAME_COUNT}}
    dll_directory, lib = open_library(args)
    try:
        if args.expect_unsupported:
            run_expect_unsupported(lib, args.runtime_dir, report)
        else:
            run_positive(lib, args.runtime_dir, report)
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
    parser.add_argument("--runtime-dir", required=True, help="FFmpeg 运行库目录（绝对路径，编码档含 libx264）")
    parser.add_argument("--output", required=True, help="结果 JSON 目录（必须还不存在，在 .local/evidence 下）")
    parser.add_argument("--expect-unsupported", action="store_true", help="解码档运行库：编码器入口必须返回不支持")
    args = parser.parse_args()
    main(args)
