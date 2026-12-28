"""解码基线：SDK 抓图解码路径 vs OpenCV 配对（同确定性 JPEG，同输入 sha256 铁律）。

同一确定性 JPEG（固定渐变+q85）喂两臂：SDK 臂走抓图 CPU_FRAME
（本地 Digest 替身请求/响应节流，单次=HTTP+MJPEG 解码+RGBA8 拷贝），
cv2 臂 cv2.imdecode 纯解码；P50/P95 + --baseline 漂移断言。
判读：退出码 0=过；输入、输出校验失败或 p50 增加超限=FAIL，明显下降提示复核。
用法：python baseline_decode.py --dll-dir <release> --runtime-dir <ffmpeg bin>
      [--baseline recorded.json] [--record candidate.json] [--output result.json] [--paired]
--record 把本轮测量写成当前平台的候选记录（只落本检出的 .local/ 下，带 --record 不做漂移断言）；
--paired 是 CI 参考记录路径的配对判定（须带 --baseline、不带 --record）：同机同跑两臂，
比 p50 比值与参考记录里的比值，机型快慢不误伤、SDK 相对回退仍判红；不带时判法不变；
其他平台的记录文件是同目录的 recorded.<平台键>.json，recorded.json 本身是 windows-x64 的记录。
"""
import argparse
import ctypes as c
import hashlib
import importlib.util
import json
import platform
import sys
import threading
import time
from datetime import date
from http.server import ThreadingHTTPServer
from pathlib import Path
from statistics import median

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "sdk" / "bindings" / "python"))
import amrt_sdk as a  # noqa: E402
from library_names import library_path  # noqa: E402
import baseline_record  # noqa: E402
import cv2  # noqa: E402
import numpy as np  # noqa: E402

spec = importlib.util.spec_from_file_location("capture_fixture", ROOT / "scripts" / "sdk" / "test-camera-capture.py")
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)

HEIGHTS = (1440, 2160)
WARMUP = 5
SAMPLES = 30
SEED_BASE = 20261010


def checked(lib, code, stage=""):
    if code != 0:
        name = lib.amc_status_name(code)
        message = name.decode() if name else ""
        raise AssertionError(f"{stage} code={code} {message}")


def sized(kind):
    value = kind()
    value.struct_size = c.sizeof(value)
    return value


def init_context(dll_dir, runtime_dir):
    lib = c.CDLL(str(library_path(dll_dir, "camera").resolve()))
    a.bind(lib, "amc_")
    dirs = (c.c_char_p * 1)(str(runtime_dir.resolve()).encode())
    params = sized(a.amc_init_params_t)
    params.abi_version = a.AM_ABI_VERSION
    params.runtime_dirs_utf8, params.runtime_dir_count = dirs, 1
    ctx = c.POINTER(a.amc_context_t)()
    checked(lib, lib.amc_init(c.byref(params), c.byref(ctx)), "amc_init")
    return lib, ctx


def fixture_jpeg(height):
    width = height * 16 // 9
    yy, xx = np.mgrid[0:height, 0:width]
    pixels = np.stack([(xx * 255 // width), (yy * 255 // height), ((xx + yy) * 255 // (width + height))],
                      axis=2).astype(np.uint8)
    ok, encoded = cv2.imencode(".jpg", pixels, [cv2.IMWRITE_JPEG_QUALITY, 85])
    if not ok:
        raise ValueError("JPEG encoding failed")
    return encoded.tobytes()


def summary(samples):
    ordered = sorted(samples)
    return {
        "p50_ms": round(median(samples), 3),
        "p95_ms": round(ordered[max(0, int(len(ordered) * 0.95) - 1)], 3),
    }


def check_pixels(width, height, bgr_at):
    # Spot-check the deterministic ramp outside the timed region. JPEG is lossy.
    for y in (height // 8, height // 2, height * 7 // 8):
        for x in (width // 8, width // 2, width * 7 // 8):
            expected = (x * 255 // width, y * 255 // height, (x + y) * 255 // (width + height))
            actual = bgr_at(x, y)
            if any(abs(int(a) - b) > 8 for a, b in zip(actual, expected, strict=True)):
                raise ValueError(f"decoded pixel mismatch at {x},{y}: {actual} vs {expected}")


def sdk_capture_arm(lib, ctx, port, jpeg, height):
    fixture.Fixture.image = jpeg
    source = fixture.open_source(lib, ctx, port)
    try:
        req = sized(a.am_capture_request_t)
        req.output_kind, req.deadline_ms = a.AM_CAP_CPU_FRAME, 10000
        out = c.POINTER(a.am_captured_image_t)()
        samples = []
        for i in range(WARMUP + SAMPLES):
            started = time.perf_counter()
            code = lib.amc_capture_sync(source, c.byref(req), c.byref(out))
            elapsed_ms = (time.perf_counter() - started) * 1000
            checked(lib, code, "capture_sync")
            try:
                view = out.contents.view.contents
                expected = (height * 16 // 9, height, a.AM_PF_RGBA8)
                dims = (view.width, view.height, view.format)
                if (dims != expected or view.plane_count != 1 or not view.planes[0]
                        or view.strides[0] != expected[0] * 4
                        or view.plane_size_bytes[0] != expected[0] * height * 4):
                    raise ValueError(f"invalid CPU frame layout: {dims}")

                def bgr_at(x, y):
                    offset = y * view.strides[0] + x * 4
                    return view.planes[0][offset:offset + 3][::-1]

                check_pixels(expected[0], height, bgr_at)
            finally:
                checked(lib, lib.amc_image_release(out), "image_release")
            if i >= WARMUP:
                samples.append(elapsed_ms)
        return summary(samples)
    finally:
        fixture.close_object(lib, source)


def cv_arm(jpeg, height):
    array = np.frombuffer(jpeg, dtype=np.uint8)
    samples = []
    for _ in range(WARMUP + SAMPLES):
        started = time.perf_counter()
        image = cv2.imdecode(array, cv2.IMREAD_COLOR)
        elapsed_ms = (time.perf_counter() - started) * 1000
        width = height * 16 // 9
        if image is None or image.shape != (height, width, 3):
            raise ValueError("invalid OpenCV frame")
        check_pixels(width, height, lambda x, y: image[y, x])
        samples.append(elapsed_ms)
    return summary(samples)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dll-dir", type=Path, required=True)
    parser.add_argument("--runtime-dir", type=Path, required=True)
    parser.add_argument("--baseline", type=Path, default=None)
    parser.add_argument("--record", type=Path, default=None)
    parser.add_argument("--output", type=Path, default=None)
    parser.add_argument("--paired", action="store_true")
    args = parser.parse_args()
    if args.paired and (args.baseline is None or args.record is not None):
        parser.error("--paired 须同时给 --baseline 且不给 --record")
    if args.record is not None and not args.record.resolve().is_relative_to((ROOT / ".local").resolve()):
        parser.error("--record 必须落在本检出的 .local/ 下")

    stage = "fixture"
    try:
        jpegs = {height: fixture_jpeg(height) for height in HEIGHTS}
        digests = {h: hashlib.sha256(j).hexdigest() for h, j in jpegs.items()}
        key = baseline_record.platform_key()
        baseline = None
        unrecorded = False
        if args.baseline:
            resolved = baseline_record.resolve(args.baseline, key)
            if resolved is None:
                unrecorded = not args.record
            else:
                baseline = baseline_record.load(resolved, key)
                if not args.record:
                    for height, digest in digests.items():
                        recorded = next(cc for cc in baseline["decode"]["cells"] if cc["height"] == height)
                        if digest != recorded["jpeg_sha256"]:
                            raise ValueError(f"{height}p 输入 sha256 漂移")
                    print("[input] fixture sha256 与 recorded.json 一致", flush=True)

        stage = "init"
        lib, ctx = init_context(args.dll_dir, args.runtime_dir)
        result = {
            "ok": True,
            "schema": "framebraid.baseline-decode/1",
            "arms": "sdk=capture_cpu_frame(http+decode+copy) vs cv=imdecode",
            "os": platform.platform(),
            "warmup": WARMUP,
            "samples": SAMPLES,
            "cells": [],
        }
        if unrecorded:
            result["baseline"] = {"platform": key, "status": "unrecorded"}
        limits = sized(a.am_limits_t)
        checked(lib, lib.amc_get_limits(ctx, c.byref(limits)), "get_limits")
        result["frame_budget_bytes"] = limits.frame_budget_bytes
        server = None
        try:
            stage = "server"
            server = ThreadingHTTPServer(("127.0.0.1", 0), fixture.Fixture)
            server.daemon_threads = True
            threading.Thread(target=server.serve_forever, daemon=True).start()
            for height in HEIGHTS:
                jpeg = jpegs[height]
                stage = f"sdk-{height}"
                sdk_stats = sdk_capture_arm(lib, ctx, server.server_address[1], jpeg, height)
                stage = f"cv-{height}"
                cv_stats = cv_arm(jpeg, height)
                cell = {"height": height, "jpeg_sha256": digests[height],
                        "sdk": sdk_stats, "cv": cv_stats}
                if baseline and not args.record:
                    recorded = next(cc for cc in baseline["decode"]["cells"] if cc["height"] == height)
                    cell["drift_ms"] = {
                        arm: round((sdk_stats if arm == "sdk" else cv_stats)["p50_ms"] - recorded[f"{arm}_p50_ms"], 3)
                        for arm in ("sdk", "cv")
                    }
                    stage = f"compare-{height}"
                    cell["timing"] = {}
                    for arm in ("sdk", "cv"):
                        observed = cell[arm]["p50_ms"]
                        reference = recorded[f"{arm}_p50_ms"]
                        status = baseline_record.decode_timing(
                            observed, reference, recorded.get("tolerance_pct", 25.0),
                            recorded.get("abs_floor_ms", 2.0))
                        cell["timing"][arm] = status
                        if status != "within":
                            print(f"[{status}] {height}p {arm} p50 {observed} ms vs {reference} ms",
                                  flush=True)
                        if status == "slower" and not args.paired:
                            result["ok"] = False
                    if args.paired:
                        sdk_ref, cv_ref = recorded["sdk_p50_ms"], recorded["cv_p50_ms"]
                        cell["paired"] = {
                            "abs_tolerance_pct": recorded.get("tolerance_pct", 25.0),
                            "abs_floor_ms": recorded.get("abs_floor_ms", 2.0),
                            "ratio_observed": round(sdk_stats["p50_ms"] / cv_stats["p50_ms"], 3),
                            "ratio_reference": round(sdk_ref / cv_ref, 3),
                            "ratio_tolerance_pct": baseline_record.PAIRED_RATIO_TOLERANCE_PCT,
                            "verdict": baseline_record.paired_decode_timing(
                                sdk_stats["p50_ms"], cv_stats["p50_ms"], sdk_ref, cv_ref,
                                cell["timing"]["sdk"], cell["timing"]["cv"]),
                        }
                        if cell["paired"]["verdict"] == "env-slower":
                            print(f"[env-slower] {height}p 两臂观测 sdk {sdk_stats['p50_ms']} ms /"
                                  f" cv {cv_stats['p50_ms']} ms，参考 sdk {sdk_ref} ms /"
                                  f" cv {cv_ref} ms；比值观测 {cell['paired']['ratio_observed']}"
                                  f" vs 参考 {cell['paired']['ratio_reference']}"
                                  f"（容差 {cell['paired']['ratio_tolerance_pct']:g}%）；"
                                  "对照臂同比例偏慢，判环境差异，不作回退结论", flush=True)
                        if cell["paired"]["verdict"] == "slower":
                            result["ok"] = False
                result["cells"].append(cell)
                print(f"[cell] {height}p sdk_p50={sdk_stats['p50_ms']:.2f}ms sdk_p95={sdk_stats['p95_ms']:.2f}ms", flush=True)
                print(f"[cell] {height}p cv_p50={cv_stats['p50_ms']:.2f}ms cv_p95={cv_stats['p95_ms']:.2f}ms", flush=True)
        finally:
            if server is not None:
                server.shutdown()
                server.server_close()
            checked(lib, lib.amc_shutdown(ctx, 100, c.byref(c.c_uint32())), "shutdown")
            lib.amc_object_destroy(ctx)
        if args.output:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_text(json.dumps(result, ensure_ascii=False, indent=1), encoding="utf-8")
        print(json.dumps(result, ensure_ascii=False))
        if not result["ok"]:
            sys.exit(1)
        if args.record:
            cells = [{"height": cell["height"], "jpeg_sha256": cell["jpeg_sha256"],
                      "sdk_p50_ms": cell["sdk"]["p50_ms"], "sdk_p95_ms": cell["sdk"]["p95_ms"],
                      "cv_p50_ms": cell["cv"]["p50_ms"], "cv_p95_ms": cell["cv"]["p95_ms"],
                      "tolerance_pct": 25.0, "abs_floor_ms": 2.0} for cell in result["cells"]]
            record = {"schema": "framebraid.baselines.v1", "recorded_at": date.today().isoformat(),
                      "platform": key, "dll": str(args.dll_dir), "runtime": str(args.runtime_dir),
                      "decode": {"warmup": WARMUP, "samples": SAMPLES, "cells": cells}}
            args.record.parent.mkdir(parents=True, exist_ok=True)
            args.record.write_text(json.dumps(record, ensure_ascii=False, indent=1), encoding="utf-8")
            print(f"[record] 候选记录已写入 {args.record}", flush=True)
        if unrecorded:
            print("该平台没有记录基线，本轮只出读数；用 --record 生成候选记录", flush=True)
            sys.exit(baseline_record.UNRECORDED_EXIT_CODE)
    except Exception as error:
        print(json.dumps({"ok": False, "stage": stage, "error": repr(error)}, ensure_ascii=False))
        sys.exit(1)


if __name__ == "__main__":
    main()
