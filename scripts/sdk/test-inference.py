"""实际推理DLL与共享帧所有权验证；无需服务、相机或业务库。"""
import argparse
import ctypes as c
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
sys.dont_write_bytecode = True
import threading
import time
import zlib
import struct
from concurrent.futures import ThreadPoolExecutor

ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "sdk" if (ROOT / "sdk/bindings").is_dir() else ROOT
sys.path.insert(0, str(SDK / "bindings/python"))
import amrt_sdk as a
from library_names import library_path
spec = importlib.util.spec_from_file_location("shared_test", Path(__file__).with_name("test-shared-frames.py"))
shared = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shared)
size, check = shared.sized, shared.checked
infer_spec = importlib.util.spec_from_file_location("inference_shared", Path(__file__).with_name("inference_shared.py"))
infer = importlib.util.module_from_spec(infer_spec)
infer_spec.loader.exec_module(infer)
initialize, load, close_model, outputs, sync, wait = (infer.initialize, infer.load, infer.close_model,
                                                      infer.outputs, infer.sync, infer.wait)
child_inference, cross_process, shared_inference = (infer.child_inference, infer.cross_process,
                                                    infer.shared_inference)


def png():
    def chunk(kind, content):
        return struct.pack(">I", len(content))+kind+content+struct.pack(">I", zlib.crc32(kind+content))
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR", struct.pack(">IIBBBBB", 4, 4, 8, 2, 0, 0, 0))+chunk(b"IDAT", zlib.compress(b"".join(b"\x00"+bytes(range(y*12,y*12+12)) for y in range(4))))+chunk(b"IEND", b"")


def basic(vision, ctx, directory):
    profiles = json.loads((ROOT / "crates/vision/resources/profiles.json").read_text(encoding="utf-8"))["profiles"]
    # 无样本文件的条目（sampleSha256=ignore）不参与五件配对。
    profiles = [p for p in profiles if p["sampleSha256"] != "ignore"]
    files = ["yolo26n-pose.onnx", "yolo11n.onnx", "yolo11n-cls.onnx", "yolo11n-seg.onnx", "yolo11n-obb.onnx"]
    records = []
    data = (c.c_ubyte * len(png())).from_buffer_copy(png())
    image = size(a.am_image_input_t)
    image.kind, image.encoded, image.encoded_size = a.AM_IMG_PNG, data, len(data)
    for index, (profile, filename) in enumerate(zip(profiles, files)):
        path = directory / filename
        assert hashlib.sha256(path.read_bytes()).hexdigest() == profile["sampleSha256"]
        model, uid = load(vision, ctx, path, profile["id"], memory=index % 2 == 1)
        result, rid, code = sync(vision, ctx, model, image, deadline=1)
        assert result.contents.task == index+1
        assert result.contents.model.model_uid == uid
        raw = outputs(result)
        if index == 0:
            # 同步超时返回即可复用输入，不等后台工作执行完再释放原缓冲。
            p = size(a.am_infer_params_t)
            p.confidence_threshold, p.sync_deadline_ms = 0.25, 1
            later, lid = c.POINTER(a.amv_result_t)(), c.c_uint64()
            code2 = vision.amv_infer_image_sync(model, c.byref(image), c.byref(p), c.byref(later), c.byref(lid))
            assert code2 == a.AM_ERR_SDK_DEADLINE_EXCEEDED
            c.memset(data, 0, len(data))
            wait(vision, ctx, lid.value)
            check(vision.amv_result_fetch(ctx, lid.value, c.byref(later)))
            assert outputs(later) == raw
            check(vision.amv_result_ack(ctx, lid.value))
            check(vision.amv_result_release(later))
            c.memmove(data, png(), len(data))
        again = c.POINTER(a.amv_result_t)()
        check(vision.amv_result_fetch(ctx, rid, c.byref(again)))
        assert c.addressof(result.contents) == c.addressof(again.contents)
        snapshot = c.POINTER(a.am_request_snapshot_t)()
        check(vision.amv_request_query(ctx, rid, c.byref(snapshot)))
        check(vision.amv_result_ack(ctx, rid))
        assert snapshot.contents.state == a.AM_REQ_DONE
        check(vision.amv_result_fetch(ctx, rid, c.byref(again)), a.AM_ERR_SDK_RESULT_EXPIRED)
        assert outputs(result) == raw
        # fetch移交的第二个引用即使ack后也必须显式释放。
        check(vision.amv_result_release(result))
        check(vision.amv_result_release(result))
        check(vision.amv_request_snapshot_release(snapshot))
        close_model(vision, model)
        records.append({"profile": profile["id"], "outputs": len(raw), "syncTimedOutThenFetched": code != 0})
    return records


def pressure(vision, ctx, directory):
    model, _ = load(vision, ctx, directory/"yolo11n-cls.onnx", "classify-yolo11n-prob-v1")
    data, frame, assoc, pixel = shared.sample()
    gate, entered, counter_lock = threading.Event(), threading.Event(), threading.Lock()
    counts = {"retain": 0, "release": 0}
    retain_type, release_type = type(pixel.retain_owner), type(pixel.release_owner)

    @retain_type
    def retain(owner):
        with counter_lock:
            counts["retain"] += 1

    @release_type
    def release(owner):
        with counter_lock:
            first = counts["release"] == 0
            counts["release"] += 1
        if first:
            entered.set()
            gate.wait(10)

    pixel.owner_handle, pixel.retain_owner, pixel.release_owner = 1, retain, release
    image = size(a.am_image_input_t)
    image.kind, image.flags, image.view = a.AM_IMG_PIXEL_VIEW, a.AM_INPUT_BORROW_RETAINED, c.pointer(pixel)
    policy = size(a.am_realtime_policy_t)
    policy.max_inflight, policy.replace_oldest, policy.slot_count, policy.fair_round_robin = 2, 1, 1, 0
    check(vision.amv_set_realtime_policy(model, c.byref(policy)))
    ids, rejected = [], 0
    try:
        rid = c.c_uint64()
        check(vision.amv_infer_image_async(model, c.byref(image), None, c.byref(rid)))
        ids.append(rid.value)
        assert entered.wait(5)
        burst = 50
        for _ in range(burst):
            rid = c.c_uint64(999)
            code = vision.amv_infer_image_async(model, c.byref(image), None, c.byref(rid))
            if code == a.AM_ERR_SDK_QUEUE_FULL:
                assert rid.value == 0
                rejected += 1
            else:
                check(code)
                ids.append(rid.value)
        # 合同§3.7：replace_oldest=1下满员背压走"最旧PENDING进Replaced"，替换即设计内语义；
        # sdk.queueFull未承诺在此配置出现，拒绝路径由pressure_rejects单独验收。
        assert rejected == 0 and len(ids) == 1 + burst, (rejected, len(ids))
        # 关闭不把正在release屏障中的输入当成已释放；pending替换保留单一终态。
        state = c.c_uint32()
        check(vision.amv_model_close(model, 0, c.byref(state)))
        assert state.value == a.AM_LIFECYCLE_CLOSING
        gate.set()
        replaced = 0
        for index, rid in enumerate(ids):
            expected = a.AM_REQ_CANCELED if index in [0, len(ids)-1] else a.AM_REQ_REPLACED
            wait(vision, ctx, rid, expected)
            if expected == a.AM_REQ_REPLACED:
                replaced += 1
            check(vision.amv_result_ack(ctx, rid))
        assert replaced == len(ids) - 2
        close_model(vision, model)
        assert counts["retain"] == counts["release"]
    finally:
        gate.set()
    return {"accepted": len(ids), "rejected": rejected, "balancedOwners": counts}


def pressure_rejects(vision, ctx, directory):
    # 合同§3.7+sdk.queueFull：replace_oldest=0时满员提交必须被拒（未接受，requestId为0），已接受的照常完成。
    model, _ = load(vision, ctx, directory/"yolo11n-cls.onnx", "classify-yolo11n-prob-v1")
    data, frame, assoc, pixel = shared.sample()
    gate, entered = threading.Event(), threading.Event()
    counter_lock = threading.Lock()
    counts = {"retain": 0, "release": 0}
    retain_type, release_type = type(pixel.retain_owner), type(pixel.release_owner)

    @retain_type
    def retain(owner):
        with counter_lock:
            counts["retain"] += 1

    @release_type
    def release(owner):
        with counter_lock:
            first = counts["release"] == 0
            counts["release"] += 1
        if first:
            entered.set()
            gate.wait(10)

    pixel.owner_handle, pixel.retain_owner, pixel.release_owner = 1, retain, release
    image = size(a.am_image_input_t)
    image.kind, image.flags, image.view = a.AM_IMG_PIXEL_VIEW, a.AM_INPUT_BORROW_RETAINED, c.pointer(pixel)
    policy = size(a.am_realtime_policy_t)
    policy.max_inflight, policy.replace_oldest, policy.slot_count, policy.fair_round_robin = 2, 0, 1, 0
    check(vision.amv_set_realtime_policy(model, c.byref(policy)))
    ids, rejected = [], 0
    try:
        rid = c.c_uint64()
        check(vision.amv_infer_image_async(model, c.byref(image), None, c.byref(rid)))
        ids.append(rid.value)
        assert entered.wait(5)
        burst = 20
        for _ in range(burst):
            rid = c.c_uint64(999)
            code = vision.amv_infer_image_async(model, c.byref(image), None, c.byref(rid))
            if code == a.AM_ERR_SDK_QUEUE_FULL:
                assert rid.value == 0
                rejected += 1
            else:
                check(code)
                ids.append(rid.value)
        assert len(ids) == policy.max_inflight and rejected == burst - (policy.max_inflight - 1), (len(ids), rejected, burst)
        gate.set()
        for rid in ids:
            wait(vision, ctx, rid, a.AM_REQ_DONE)
            check(vision.amv_result_ack(ctx, rid))
        close_model(vision, model)
        assert counts["retain"] == counts["release"]
    finally:
        gate.set()
    return {"accepted": len(ids), "rejected": rejected, "balancedOwners": counts}


def expiry_and_fetch_race(vision, directory, runtime):
    ctx = initialize(vision, runtime)
    model, _ = load(vision, ctx, directory/"yolo11n-cls.onnx", "classify-yolo11n-prob-v1")
    data, frame, assoc, pixel = shared.sample()
    image = size(a.am_image_input_t)
    image.kind, image.view = a.AM_IMG_PIXEL_VIEW, c.pointer(pixel)
    result, rid, _ = sync(vision, ctx, model, image)
    reference = outputs(result)
    check(vision.amv_result_release(result))

    def fetch_many(_):
        for _ in range(100):
            view = c.POINTER(a.amv_result_t)()
            check(vision.amv_result_fetch(ctx, rid, c.byref(view)))
            assert outputs(view) == reference
            check(vision.amv_result_release(view))

    with ThreadPoolExecutor(max_workers=4) as pool:
        list(pool.map(fetch_many, range(4)))
    check(vision.amv_result_ack(ctx, rid))
    policy = size(a.am_queue_policy_t)
    check(vision.amv_get_queue_policy(ctx, a.AM_Q_RESULTS, c.byref(policy)))
    policy.ttl_ms = 40
    check(vision.amv_set_queue_policy(ctx, a.AM_Q_RESULTS, c.byref(policy)))
    held, rid, _ = sync(vision, ctx, model, image)
    time.sleep(0.15)
    snapshot = c.POINTER(a.am_request_snapshot_t)()
    check(vision.amv_request_query(ctx, rid, c.byref(snapshot)), a.AM_ERR_SDK_RESULT_EXPIRED)
    assert outputs(held) == reference
    close_model(vision, model)
    state = c.c_uint32()
    check(vision.amv_shutdown(ctx, 0, c.byref(state)))
    assert state.value == a.AM_LIFECYCLE_CLOSING
    check(vision.amv_result_release(held))
    shared.close(vision, ctx, False)
    return {"fetchReleaseRaces": 400, "ttlExternalHold": True}


def rejected_inputs(vision, runtime, directory):
    ctx = initialize(vision, runtime)
    model, _ = load(vision, ctx, directory/"yolo11n-cls.onnx", "classify-yolo11n-prob-v1")
    data, frame, assoc, pixel = shared.sample()
    image = size(a.am_image_input_t)
    image.kind, image.view = a.AM_IMG_PIXEL_VIEW, c.pointer(pixel)
    frame.plane_size_bytes[0] = 1
    rid = c.c_uint64(123)
    check(vision.amv_infer_image_async(model, c.byref(image), None, c.byref(rid)), a.AM_ERR_VISION_IMAGE_VIEW_INVALID)
    assert rid.value == 0
    frame.plane_size_bytes[0] = 48
    limits = size(a.am_limits_t)
    check(vision.amv_get_limits(ctx, c.byref(limits)))
    limits.external_hold_max_bytes = 8000
    check(vision.amv_set_limits(ctx, c.byref(limits)))
    first, first_id, _ = sync(vision, ctx, model, image)
    second, second_id = c.POINTER(a.amv_result_t)(), c.c_uint64()
    check(vision.amv_infer_image_sync(model, c.byref(image), None, c.byref(second), c.byref(second_id)),
          a.AM_ERR_SDK_RESOURCE_EXHAUSTED)
    assert second_id.value and not second
    duplicate = c.POINTER(a.amv_result_t)()
    check(vision.amv_result_fetch(ctx, first_id, c.byref(duplicate)))
    check(vision.amv_result_release(duplicate))
    check(vision.amv_result_release(first))
    check(vision.amv_result_fetch(ctx, second_id.value, c.byref(second)))
    check(vision.amv_result_release(second))
    check(vision.amv_result_ack(ctx, first_id))
    check(vision.amv_result_ack(ctx, second_id.value))
    policy = size(a.am_queue_policy_t)
    check(vision.amv_get_queue_policy(ctx, a.AM_Q_REALTIME_INFER, c.byref(policy)))
    policy.max_items = 0
    check(vision.amv_set_queue_policy(ctx, a.AM_Q_REALTIME_INFER, c.byref(policy)))
    check(vision.amv_infer_image_async(model, c.byref(image), None, c.byref(rid)), a.AM_ERR_SDK_QUEUE_FULL)
    assert rid.value == 0
    snapshot = c.POINTER(a.am_request_snapshot_t)()
    check(vision.amv_request_query(ctx, 123, c.byref(snapshot)), a.AM_ERR_SDK_REQUEST_UNKNOWN)
    close_model(vision, model)
    shared.close(vision, ctx, False)
    return {"badPlaneRejected": True, "zeroQueueRejectsNew": True, "unacceptedIdIsZero": True,
            "externalHoldLimit": True, "duplicateFetchChargedOnce": True}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dll-dir", type=Path, required=True)
    parser.add_argument("--runtime-dir", type=Path, required=True)
    parser.add_argument("--model-dir", type=Path, required=True)
    parser.add_argument("--child", action="store_true")
    parser.add_argument("--shared-pose-only", action="store_true",
                        help="仅验证两个 Pose 模型实例的共享帧正常与关闭竞争")
    args = parser.parse_args()
    if args.child:
        child_inference(args)
        return
    camera = c.CDLL(str(library_path(args.dll_dir, "camera").resolve()))
    vision = c.CDLL(str(library_path(args.dll_dir, "vision").resolve()))
    a.bind(camera, "amc_")
    missing = a.bind(vision, "amv_")
    ctx = initialize(vision, args.runtime_dir)
    if args.shared_pose_only:
        try:
            result = [shared_inference(camera, vision, ctx, args.model_dir, cancel, second_pose=True)
                      for cancel in (False, True)]
            print(json.dumps(result, ensure_ascii=False))
        finally:
            shared.close(vision, ctx, False)
        return
    result = {"profiles": basic(vision, ctx, args.model_dir), "shared": []}
    for cancel in [False, True]:
        result["shared"].append(shared_inference(camera, vision, ctx, args.model_dir, cancel))
    result["pressure"] = pressure(vision, ctx, args.model_dir)
    result["pressureRejects"] = pressure_rejects(vision, ctx, args.model_dir)
    shared.close(vision, ctx, False)
    result["expiry"] = expiry_and_fetch_race(vision, args.model_dir, args.runtime_dir)
    result["rejects"] = rejected_inputs(vision, args.runtime_dir, args.model_dir)
    result["crossProcess"] = cross_process(camera, args)
    result["actualVisionExports"] = sum(n.startswith("amv_") for n in a.FUNCTIONS)-len(missing)
    result["scope"] = "real CPU inference and shared retained inputs; final G0-G3 pending"
    print(json.dumps(result, ensure_ascii=False))


if __name__ == "__main__":
    main()
