"""推理脚本的初始化助手与共享帧段落；无实现平台按合同断言不支持码。只服务 test-inference.py。"""
import ctypes as c
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
sys.dont_write_bytecode = True
import threading
import time
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "sdk" if (ROOT / "sdk/bindings").is_dir() else ROOT
sys.path.insert(0, str(SDK / "bindings/python"))
import amrt_sdk as a
from library_names import library_path
host_spec = importlib.util.spec_from_file_location("host_platform", Path(__file__).with_name("host_platform.py"))
host = importlib.util.module_from_spec(host_spec)
host_spec.loader.exec_module(host)
spec = importlib.util.spec_from_file_location("shared_test", Path(__file__).with_name("test-shared-frames.py"))
shared = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shared)
size, check = shared.sized, shared.checked


def initialize(vision, directory, shared=None):
    p = size(a.amv_init_params_t)
    if shared is None:
        shared = host.SHARED_FRAMES_IMPLEMENTED
    p.abi_version, p.feature_flags = a.AM_ABI_VERSION, (a.AM_INIT_SHARED_FRAMES if shared else 0)
    p.infer_threads = 2
    dirs = (c.c_char_p * 1)(str(directory.resolve()).encode())
    p.runtime_dirs_utf8, p.runtime_dir_count = dirs, 1
    ctx = c.POINTER(a.amv_context_t)()
    check(vision.amv_init(c.byref(p), c.byref(ctx)))
    return ctx


def load(vision, ctx, path, profile, memory=False):
    handle = c.POINTER(a.amv_model_t)()
    p = size(a.am_model_memory_desc_t if memory else a.am_model_desc_t)
    p.profile_id = profile.encode()
    if memory:
        raw = path.read_bytes()
        data = (c.c_ubyte * len(raw)).from_buffer_copy(raw)
        p.bytes, p.size = data, len(raw)
        check(vision.amv_model_load_memory(ctx, c.byref(p), c.byref(handle)))
        c.memset(data, 0, len(data))
    else:
        p.path_utf8 = str(path.resolve()).encode()
        check(vision.amv_model_load(ctx, c.byref(p), c.byref(handle)))
    info = size(a.am_model_info_t)
    check(vision.amv_model_get_info(handle, c.byref(info)))
    assert info.execution.actual == a.AM_BACKEND_CPU
    assert info.execution.subgraph_cpu_nodes == 0
    assert info.input_count == 1 and info.inputs[0].name == b"images"
    return handle, info.identity.model_uid


def close_model(vision, model):
    state = c.c_uint32()
    deadline = time.monotonic()+5
    while True:
        check(vision.amv_model_close(model, 100, c.byref(state)))
        if state.value == a.AM_LIFECYCLE_CLOSED:
            break
        assert time.monotonic() < deadline, state.value
    while True:
        code = vision.amv_object_destroy(model)
        if code == 0:
            break
        assert code == a.AM_ERR_SDK_TRY_AGAIN, code
        assert time.monotonic() < deadline, code
        time.sleep(0.001)


def outputs(pointer):
    result = pointer.contents
    assert result.infer_end_ms >= result.infer_start_ms > 0
    return [(result.raw_outputs[i].name.decode(),
             list(result.raw_outputs[i].shape[:result.raw_outputs[i].shape_len]),
             c.string_at(result.raw_outputs[i].data, result.raw_outputs[i].data_size))
            for i in range(result.raw_output_count)]


def sync(vision, ctx, model, image, deadline=0):
    params = size(a.am_infer_params_t)
    params.confidence_threshold, params.sync_deadline_ms = 0.25, deadline
    result, rid = c.POINTER(a.amv_result_t)(), c.c_uint64()
    code = vision.amv_infer_image_sync(model, c.byref(image), c.byref(params), c.byref(result), c.byref(rid))
    if code == a.AM_ERR_SDK_DEADLINE_EXCEEDED:
        assert rid.value and not result
        wait(vision, ctx, rid.value)
        check(vision.amv_result_fetch(ctx, rid.value, c.byref(result)))
    else:
        check(code)
    return result, rid.value, code


def wait(vision, ctx, rid, expected=a.AM_REQ_DONE):
    deadline = time.monotonic()+10
    while True:
        snapshot = c.POINTER(a.am_request_snapshot_t)()
        check(vision.amv_request_query(ctx, rid, c.byref(snapshot)))
        state, error = snapshot.contents.state, snapshot.contents.error.contents.code
        check(vision.amv_request_snapshot_release(snapshot))
        if state >= a.AM_REQ_DONE:
            assert state == expected, (rid, state, error)
            return
        assert time.monotonic() < deadline, (rid, state)
        time.sleep(0.002)


def child_inference(args):
    message = json.loads(sys.stdin.readline())
    # 子进程只加载推理DLL；共享凭据不传本地句柄或指针。
    vision = c.CDLL(str(library_path(args.dll_dir, "vision").resolve()))
    a.bind(vision, "amv_")
    ctx = initialize(vision, args.runtime_dir, shared=True)
    models = [load(vision, ctx, args.model_dir/"yolo26n-pose.onnx", "pose-yolo26-e2e-coco17-v1")[0],
              load(vision, ctx, args.model_dir/"yolo11n-cls.onnx", "classify-yolo11n-prob-v1")[0]]
    data, frame, assoc, pixel = shared.sample()
    direct = size(a.am_image_input_t)
    direct.kind, direct.view = a.AM_IMG_PIXEL_VIEW, c.pointer(pixel)
    reference = []
    for model in models:
        baseline, rid, _ = sync(vision, ctx, model, direct)
        reference.append(outputs(baseline))
        check(vision.amv_result_ack(ctx, rid))
        check(vision.amv_result_release(baseline))
    pool = shared.attach(vision, ctx, shared.desc_from(message["attach"]))
    view = shared.borrow(vision, pool, message["publication"])
    bridge = size(a.am_pixel_view_t)
    check(vision.amv_shared_frame_as_pixel_view(pool, c.byref(view), c.byref(bridge)))
    image = size(a.am_image_input_t)
    image.kind, image.flags, image.view = a.AM_IMG_PIXEL_VIEW, a.AM_INPUT_BORROW_RETAINED, c.pointer(bridge)
    ids = []
    for model in models:
        rid = c.c_uint64()
        check(vision.amv_infer_image_async(model, c.byref(image), None, c.byref(rid)))
        ids.append(rid.value)
    check(vision.amv_shared_pool_return(pool, c.byref(view)))
    c.memset(c.byref(view), 0, c.sizeof(view))
    uids, hashes = [], []
    for index, (model, rid) in enumerate(zip(models, ids)):
        wait(vision, ctx, rid)
        result = c.POINTER(a.amv_result_t)()
        check(vision.amv_result_fetch(ctx, rid, c.byref(result)))
        assert outputs(result) == reference[index]
        assert result.contents.frame.contents.frame_id == assoc.frame_id
        assert result.contents.frame.contents.source_id == assoc.source_id
        uids.append(result.contents.model.model_uid)
        hashes.append(hashlib.sha256(reference[index][0][2]).hexdigest())
        check(vision.amv_result_ack(ctx, rid))
        check(vision.amv_result_release(result))
        close_model(vision, model)
    assert uids[0] != uids[1]
    shared.close(vision, pool, False, True)
    shared.close(vision, ctx, False)
    assert not host.module_loaded("camera")
    print(json.dumps({"models": 2, "sameFrame": assoc.frame_id, "rawMatchesOrdinary": True,
                      "onlyVisionDllLoaded": True, "rawSha256": hashes}))


def cross_process(camera, args):
    if not host.SHARED_FRAMES_IMPLEMENTED:
        shared.refuse_unsupported(camera)
        return {"sharedFrames": "not-supported-on-platform"}
    ctx = shared.init(camera, shared=True)
    pool, attach = shared.create(camera, ctx)
    data, frame, assoc, pixel = shared.sample()
    publication = shared.publish(camera, pool, pixel)
    command = [sys.executable, str(Path(__file__).resolve().with_name("test-inference.py")), "--child",
               "--dll-dir", str(args.dll_dir), "--runtime-dir", str(args.runtime_dir),
               "--model-dir", str(args.model_dir)]
    process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE, text=True, encoding="utf-8")
    try:
        stdout, stderr = process.communicate(json.dumps({"attach": shared.desc_json(attach),
                                                        "publication": publication})+"\n", timeout=20)
        assert process.returncode == 0, (stdout, stderr)
        result = json.loads(stdout)
        assert result["sameFrame"] == assoc.frame_id
        assert shared.stats(camera, pool).outstanding_borrows == 0
        shared.publish(camera, pool, pixel)
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=5)
    shared.close(camera, pool, True, True)
    shared.close(camera, ctx, True)
    return result


def shared_inference(camera, vision, ctx, directory, cancel=False, second_pose=False):
    if not host.SHARED_FRAMES_IMPLEMENTED:
        shared.refuse_unsupported(camera)
        return {"sharedFrames": "not-supported-on-platform", "cancel": cancel}
    camctx = shared.init(camera, shared=True)
    pool, desc = shared.create(camera, camctx)
    consumer = shared.attach(vision, ctx, desc)
    data, frame, assoc, pixel = shared.sample()
    publication = shared.publish(camera, pool, pixel)
    view = shared.borrow(vision, consumer, publication)
    bridge = size(a.am_pixel_view_t)
    check(vision.amv_shared_frame_as_pixel_view(consumer, c.byref(view), c.byref(bridge)))
    image = size(a.am_image_input_t)
    image.kind, image.flags, image.view = a.AM_IMG_PIXEL_VIEW, a.AM_INPUT_BORROW_RETAINED, c.pointer(bridge)
    original_release = type(bridge.release_owner)(c.cast(bridge.release_owner, c.c_void_p).value)
    gate, entered = threading.Event(), [threading.Event(), threading.Event()]
    release_count = []
    callback_type = type(bridge.release_owner)

    @callback_type
    def release(owner):
        index = len(release_count)
        release_count.append(owner)
        entered[index].set()
        gate.wait(10)
        original_release(owner)

    bridge.release_owner = release
    second_file = "yolo26n-pose.onnx" if second_pose else "yolo11n-cls.onnx"
    second_profile = "pose-yolo26-e2e-coco17-v1" if second_pose else "classify-yolo11n-prob-v1"
    models = [load(vision, ctx, directory/"yolo26n-pose.onnx", "pose-yolo26-e2e-coco17-v1")[0],
              load(vision, ctx, directory/second_file, second_profile)[0]]
    requests = []
    expected = []
    try:
        direct = size(a.am_image_input_t)
        direct.kind, direct.view = a.AM_IMG_PIXEL_VIEW, c.pointer(pixel)
        for model in models:
            baseline, bid, _ = sync(vision, ctx, model, direct)
            expected.append(outputs(baseline))
            check(vision.amv_result_ack(ctx, bid))
            check(vision.amv_result_release(baseline))
        for model in models:
            rid = c.c_uint64()
            check(vision.amv_infer_image_async(model, c.byref(image), None, c.byref(rid)))
            requests.append(rid.value)
        check(vision.amv_shared_pool_return(consumer, c.byref(view)))
        c.memset(c.byref(view), 0, c.sizeof(view))
        # 接受后立即return；两个真实ORT工作走到release时，释放屏障仍未通过。
        assert entered[0].wait(5) and entered[1].wait(5)
        retained = c.string_at(bridge.view.contents.planes[0], frame.plane_size_bytes[0])
        c.memset(data, 0xA5, len(data))
        shared.publish(camera, pool, pixel, a.AM_ERR_SDK_QUEUE_FULL)
        assert c.string_at(bridge.view.contents.planes[0], frame.plane_size_bytes[0]) == retained
        state = c.c_uint32()
        check(vision.amv_shared_pool_detach(consumer, 0, c.byref(state)))
        assert state.value == a.AM_LIFECYCLE_CLOSING
        if cancel:
            for model in models:
                check(vision.amv_model_close(model, 0, c.byref(state)))
                assert state.value == a.AM_LIFECYCLE_CLOSING
        gate.set()
        for index, (model, rid) in enumerate(zip(models, requests)):
            wait(vision, ctx, rid, a.AM_REQ_CANCELED if cancel else a.AM_REQ_DONE)
            if not cancel:
                result = c.POINTER(a.amv_result_t)()
                check(vision.amv_result_fetch(ctx, rid, c.byref(result)))
                assert result.contents.frame.contents.frame_id == assoc.frame_id
                assert result.contents.frame.contents.source_generation == assoc.source_generation
                assert result.contents.frame.contents.pts == assoc.pts
                assert outputs(result) == expected[index]
                check(vision.amv_result_release(result))
            check(vision.amv_result_ack(ctx, rid))
            close_model(vision, model)
        shared.close(vision, consumer, False, True)
        assert shared.stats(camera, pool).outstanding_borrows == 0
        shared.publish(camera, pool, pixel)
    finally:
        gate.set()
    shared.close(camera, pool, True, True)
    shared.close(camera, camctx, True)
    return {"samePublicationTwoModels": True, "heldBytesUnchanged": True,
            "releaseCalls": len(release_count), "cancel": cancel}
