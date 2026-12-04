"""Generate synthetic ONNX graphs and exercise profile configuration through the C ABI."""
import argparse
import ctypes as c
import hashlib
import json
from pathlib import Path
import statistics
import sys
import time

import inference_shared as common

a, sized, check = common.a, common.size, common.check
PROFILES = {
    "detect": "detect-yolo11n-nms-v1",
    "classify": "classify-yolo11n-prob-v1",
    "segment": "segment-yolo11n-nms-v1",
    "obb": "obb-yolo11n-nms-v1",
    "pose": "pose-yolo26-e2e-coco17-v1",
}


CONFIDENCE_CASES = {
    "high-f32": ("1.00000001", None),
    "low-f32": ("-1e-50", None),
    "high-f64": ("1.0000000000000000001", None),
    "low-f64": ("-1e-400", None),
    "high-exponent": ("1e99999999999999999999", None),
    "zero": ("0", [1, 2]),
    "one": ("1", []),
    "one-exponent": ("0.0100e+2", []),
    "below-one": ("0.9999999999999999999", []),
    "tiny-positive": ("1e-400", [1, 2]),
    "negative-zero": ("-0e99999999999999999999", [1, 2]),
    "default": (None, [1, 2]),
    "explicit": ("0.6", [1]),
}


def generate(root):
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    root.mkdir(parents=True, exist_ok=True)

    def graph(name, size, outputs, config=None, bad_digest=False, *, dtype=TensorProto.FLOAT,
              confidence_token=None):
        nodes = []
        descriptors = []
        for i, values in enumerate(outputs):
            output = f"output{i}"
            nodes.append(helper.make_node("Constant", [], [output], value=numpy_helper.from_array(values)))
            descriptors.append(helper.make_tensor_value_info(output, TensorProto.FLOAT, values.shape))
        image = helper.make_tensor_value_info("images", dtype, [1, 3, size, size])
        model = helper.make_model(helper.make_graph(nodes, name, [image], descriptors),
                                  opset_imports=[helper.make_opsetid("", 17)], ir_version=9)
        if config is not None:
            wire = json.dumps(config, ensure_ascii=False, separators=(",", ":"))
            if confidence_token is not None:
                wire = wire[:-1] + ',"confidence":' + confidence_token + "}"
            helper.set_model_props(model, {"framebraid.profile_config.v1": wire,
                                          "framebraid.profile_config.sha256":
                                              ("0" * 64 if bad_digest else hashlib.sha256(wire.encode()).hexdigest())})
        onnx.checker.check_model(model)
        onnx.save(model, root / f"{name}.onnx")

    def head(size, classes, extras=0):
        anchors = sum((size // stride) ** 2 for stride in (8, 16, 32))
        values = np.zeros((1, 4 + classes + extras, anchors), dtype=np.float32)
        values[0, :4, 0] = [size / 4, size / 4, size / 5, size / 5]
        values[0, :4, 1] = [size * .75, size * .75, size / 5, size / 5]
        values[0, 5, 0] = .9
        values[0, 6 if classes > 2 else 4, 1] = .4
        return values

    def config(task):
        return {"profileId": PROFILES[task], "inputSize": 320, "confidence": .6,
                "classCount": 3, "classNames": ["first", "中", "third"]}

    graph("fixed", 640, [head(640, 80)])
    graph("detect", 320, [head(320, 3)], config("detect"))
    graph("detect-other", 320, [head(320, 3)],
          dict(config("detect"), classNames=["other", "changed", "new"]))
    graph("classify", 320, [np.array([[.05, .25, .7]], dtype=np.float32)], config("classify"))
    segment_head = head(320, 3, 32)
    segment_head[0, 7, 0] = 1.
    prototypes = np.zeros((1, 32, 80, 80), dtype=np.float32)
    prototypes[0, 0].fill(1.)
    graph("segment", 320, [segment_head, prototypes], config("segment"))
    graph("obb", 320, [head(320, 3, 1)], config("obb"))
    pose = np.zeros((1, 300, 57), dtype=np.float32)
    pose[0, 0, :6] = [80, 80, 240, 240, .9, 0]
    pose[0, 0, 6:] = [160, 160, .9] * 17
    pose_config = dict(config("pose"), classCount=1, classNames=["person"])
    graph("pose", 320, [pose], pose_config)
    graph("wrong-kpt", 320, [pose[..., :-3]], pose_config)
    graph("wrong-classes", 320, [head(320, 3)], dict(config("detect"), classCount=4, classNames=["x"] * 4))
    graph("bad-digest", 320, [head(320, 3)], config("detect"), bad_digest=True)
    graph("bad-field", 320, [head(320, 3)], dict(config("detect"), layout="row-major"))
    graph("bad-names", 320, [head(320, 3)], dict(config("detect"), classNames=["x"]))
    graph("bad-size", 320, [head(320, 3)], dict(config("detect"), inputSize=321))
    graph("configured-double", 320, [head(320, 3)], config("detect"), dtype=TensorProto.DOUBLE)
    graph("fixed-double", 640, [head(640, 80)], dtype=TensorProto.DOUBLE)
    threshold_config = config("detect")
    del threshold_config["confidence"]
    for case, (token, _) in CONFIDENCE_CASES.items():
        graph(f"confidence-{case}", 320, [head(320, 3)], threshold_config, confidence_token=token)


def image_input():
    # Uniform RGB PNG, no model or imaging library required on the execution host.
    import struct
    import zlib

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    raw = (b"\x00" + bytes([80, 120, 160]) * 8) * 8
    png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 8, 8, 8, 2, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
    data = (c.c_ubyte * len(png)).from_buffer_copy(png)
    image = sized(a.am_image_input_t)
    image.kind, image.encoded, image.encoded_size = a.AM_IMG_PNG, data, len(data)
    return image


def load(vision, ctx, path, task, *, memory=False, raw=False, policy=None):
    handle = c.POINTER(a.amv_model_t)()
    p = sized(a.am_model_memory_desc_t if memory else a.am_model_desc_t)
    p.load_mode = a.AM_LOAD_RAW if raw else a.AM_LOAD_PROFILE
    p.profile_id = PROFILES[task].encode()
    if policy is not None:
        p.backend = c.pointer(policy)
    if memory:
        data = (c.c_ubyte * path.stat().st_size).from_buffer_copy(path.read_bytes())
        p.bytes, p.size = data, len(data)
        code = vision.amv_model_load_memory(ctx, c.byref(p), c.byref(handle))
    else:
        p.path_utf8 = str(path.resolve()).encode()
        p.intra_threads = 1
        code = vision.amv_model_load(ctx, c.byref(p), c.byref(handle))
    return code, handle


def infer(vision, ctx, model, image, inspect, threshold=None):
    params = None
    if threshold is not None:
        params = sized(a.am_infer_params_t)
        params.confidence_threshold = threshold
    result, request = c.POINTER(a.amv_result_t)(), c.c_uint64()
    check(vision.amv_infer_image_sync(model, c.byref(image), c.byref(params) if params else None,
                                      c.byref(result), c.byref(request)))
    try:
        return inspect(result.contents)
    finally:
        check(vision.amv_result_ack(ctx, request.value))
        check(vision.amv_result_release(result))


def boxes(value):
    assert value.task == a.AM_TASK_DETECT
    return [(item.class_id, item.class_name_utf8, tuple(item.bounds), item.confidence)
            for item in value.detect.boxes[:value.detect.count]]


def edges(vision, ctx, root):
    image = image_input()
    observations = {}
    expected = {}

    def observe(case, fixture, *, raw=False, memory=False):
        code, model = load(vision, ctx, root / f"{fixture}.onnx", "detect", raw=raw, memory=memory)
        result = {"code": code, "handle": bool(model)}
        try:
            if code:
                diagnostic = sized(a.am_error_info_t)
                check(vision.amv_get_last_error(ctx, c.byref(diagnostic)))
                result["source"] = diagnostic.source_utf8.decode()
                result["message"] = diagnostic.message_utf8.decode()
            elif model:
                result["classes"] = [item[0] for item in infer(vision, ctx, model, image, boxes)]
        finally:
            if model:
                common.close_model(vision, model)
        observations[case] = result

    def rejection(code, source, reason):
        return {"code": code, "handle": False, "source": source, "message": reason}

    for case, memory in (("double-profile-path", False), ("double-profile-memory", True)):
        observe(case, "configured-double", memory=memory)
        expected[case] = rejection(a.AM_ERR_VISION_PROFILE_UNSUPPORTED, "vision.profile.config",
                                   "tensorContractMismatch")
    for case, fixture, raw in (("double-raw", "configured-double", True),
                               ("double-fixed", "fixed-double", False)):
        observe(case, fixture, raw=raw)
        expected[case] = rejection(a.AM_ERR_VISION_TENSOR_TYPE_UNSUPPORTED, "sdk.object",
                                   "vision.tensorTypeUnsupported")
    for case, (_, classes) in CONFIDENCE_CASES.items():
        observe(case, f"confidence-{case}")
        if classes is None:
            expected[case] = rejection(a.AM_ERR_VISION_PROFILE_UNSUPPORTED, "vision.profile.config",
                                       "confidenceRange")
        else:
            expected[case] = {"code": 0, "handle": True, "classes": classes}

    print(json.dumps(observations, ensure_ascii=False), flush=True)
    mismatches = {case: expected[case] for case, actual in observations.items()
                  if actual != expected[case]}
    assert not mismatches, mismatches


def functional(vision, ctx, root):
    image = image_input()
    models = {}
    try:
        for name, task in (("detect", "detect"), ("detect-other", "detect"), ("classify", "classify"),
                           ("segment", "segment"), ("obb", "obb"), ("pose", "pose")):
            code, model = load(vision, ctx, root / f"{name}.onnx", task, memory=name == "detect-other")
            check(code)
            models[name] = model
            info = sized(a.am_model_info_t)
            check(vision.amv_model_get_info(model, c.byref(info)))
            assert list(info.inputs[0].shape[:4]) == [1, 3, 320, 320]

        default = infer(vision, ctx, models["detect"], image, boxes)
        assert [item[:2] for item in default] == [(1, "中".encode())]
        other_model = models.pop("detect-other")

        def boxes_after_close(value):
            common.close_model(vision, other_model)
            return boxes(value)

        other = infer(vision, ctx, other_model, image, boxes_after_close)
        assert [item[:2] for item in other] == [(1, b"changed")]
        assert infer(vision, ctx, models["detect"], image, boxes) == default
        explicit = infer(vision, ctx, models["detect"], image, boxes, threshold=0.0)
        assert [item[:2] for item in explicit] == [(1, "中".encode()), (2, b"third")]
        classes = infer(vision, ctx, models["classify"], image,
                       lambda v: [(item.class_id, item.class_name_utf8)
                                  for item in v.classify.entries[:v.classify.count]])
        assert classes == [(2, b"third")]
        def mask(result):
            assert result.segment.count == 1
            item = result.segment.instances[0]
            return c.string_at(item.mask_bits, item.mask_stride_bytes * item.mask_height)

        assert any(infer(vision, ctx, models["segment"], image, mask))
        assert infer(vision, ctx, models["obb"], image, lambda v: v.obb.count) == 1
        assert infer(vision, ctx, models["pose"], image, lambda v: v.pose.detections[0].kpt_count) == 17

        for name, task, reason in (
            ("wrong-kpt", "pose", b"tensorContractMismatch"),
            ("wrong-classes", "detect", b"tensorContractMismatch"),
            ("bad-digest", "detect", b"digestMismatch"),
            ("bad-field", "detect", b"invalidJson"),
            ("bad-names", "detect", b"classNamesCount"),
            ("bad-size", "detect", b"inputSizeRange"),
        ):
            code, invalid = load(vision, ctx, root / f"{name}.onnx", task, memory=name == "bad-field")
            check(code, a.AM_ERR_VISION_PROFILE_UNSUPPORTED)
            assert not invalid
            diagnostic = sized(a.am_error_info_t)
            check(vision.amv_get_last_error(ctx, c.byref(diagnostic)))
            assert (diagnostic.source_utf8, diagnostic.message_utf8) == (b"vision.profile.config", reason)

        code, raw = load(vision, ctx, root / "bad-digest.onnx", "detect", raw=True)
        check(code)
        try:
            dims = (c.c_int64 * 4)(1, 3, 320, 320)
            pixels = (c.c_float * (3 * 320 * 320))()
            tensor = a.am_tensor_in_t()
            tensor.name, tensor.dtype, tensor.shape = b"images", a.AM_DTYPE_F32, dims
            tensor.shape_len, tensor.data_size = 4, c.sizeof(pixels)
            tensor.data = c.cast(pixels, c.c_void_p)
            tensor.flags = a.AM_TENSOR_CONTIGUOUS
            result, request = c.POINTER(a.amv_result_t)(), c.c_uint64()
            check(vision.amv_infer_tensors_sync(raw, 1, c.byref(tensor), None, c.byref(result), c.byref(request)))
            assert result.contents.raw_output_count == 1 and result.contents.detect.count == 0
            check(vision.amv_result_ack(ctx, request.value))
            check(vision.amv_result_release(result))
        finally:
            common.close_model(vision, raw)
        return {"configuredTasks": len(PROFILES), "rejected": 6, "rawInference": "ok",
                "configuredClassIds": [value[0] for value in explicit]}
    finally:
        for model in models.values():
            common.close_model(vision, model)


def native_fallback(vision, ctx, root):
    cases = (
        ("detect", False, 0, a.AM_OK, None),
        ("detect", False, 1, a.AM_ERR_VISION_BACKEND_STRICT_UNAVAILABLE, None),
        ("configured-double", False, 0, a.AM_ERR_VISION_PROFILE_UNSUPPORTED, "tensorContractMismatch"),
        ("configured-double", False, 1, a.AM_ERR_VISION_PROFILE_UNSUPPORTED, "tensorContractMismatch"),
        ("wrong-classes", False, 1, a.AM_ERR_VISION_PROFILE_UNSUPPORTED, "tensorContractMismatch"),
        ("configured-double", True, 1, a.AM_ERR_VISION_BACKEND_STRICT_UNAVAILABLE, None),
        ("fixed-double", False, 1, a.AM_ERR_VISION_BACKEND_STRICT_UNAVAILABLE, None),
    )
    image = image_input()
    failures = []
    for memory in (False, True):
        for fixture, raw, strict, expected, reason in cases:
            policy = sized(a.am_backend_policy_t)
            policy.requested, policy.strict = a.AM_BACKEND_OPENVINO_NATIVE, strict
            code, model = load(vision, ctx, root / f"{fixture}.onnx", "detect",
                               memory=memory, raw=raw, policy=policy)
            observed = {"fixture": fixture, "memory": memory, "strict": strict,
                        "raw": raw, "code": code, "handle": bool(model)}
            correct = code == expected and bool(model) == (expected == a.AM_OK)
            try:
                if model:
                    info = sized(a.am_model_info_t)
                    check(vision.amv_model_get_info(model, c.byref(info)))
                    actual = info.execution
                    classes = [item[0] for item in infer(vision, ctx, model, image, boxes)]
                    observed.update(backend=actual.actual, fallback=bool(actual.fallback_reason_utf8),
                                    classes=classes)
                    correct &= actual.actual == a.AM_BACKEND_CPU and bool(actual.fallback_reason_utf8)
                    correct &= classes == [1]
                else:
                    diagnostic = sized(a.am_error_info_t)
                    check(vision.amv_get_last_error(ctx, c.byref(diagnostic)))
                    observed.update(source=diagnostic.source_utf8.decode(),
                                    message=diagnostic.message_utf8.decode())
                    if reason is not None:
                        correct &= (observed["source"], observed["message"]) == ("vision.profile.config", reason)
                    elif expected == a.AM_ERR_VISION_BACKEND_STRICT_UNAVAILABLE:
                        correct &= observed["source"] == "vision.backend.openvino-native"
            finally:
                if model:
                    common.close_model(vision, model)
            print(json.dumps(observed, ensure_ascii=False), flush=True)
            if not correct:
                failures.append(observed)
    assert not failures, failures


def benchmark(vision, ctx, root, rounds):
    code, model = load(vision, ctx, root / "fixed.onnx", "detect")
    check(code)
    try:
        image = image_input()
        reference = infer(vision, ctx, model, image, boxes)
        assert [item[:2] for item in reference] == [(1, None), (2, None)]
        for _ in range(20):
            assert infer(vision, ctx, model, image, boxes) == reference
        samples = []
        cpu = time.process_time()
        wall = time.perf_counter()
        for _ in range(rounds):
            started = time.perf_counter_ns()
            result = infer(vision, ctx, model, image, boxes)
            samples.append((time.perf_counter_ns() - started) / 1_000_000)
            assert result == reference
        wall = time.perf_counter() - wall
        cpu = time.process_time() - cpu
        return {"samplesMs": samples, "p50Ms": statistics.median(samples),
                "p95Ms": sorted(samples)[(95 * rounds + 99) // 100 - 1],
                "wallSeconds": wall, "processCpuSeconds": cpu,
                "effective": rounds, "failures": 0, "output": reference}
    finally:
        common.close_model(vision, model)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixtures", type=Path, required=True)
    parser.add_argument("--generate", action="store_true")
    parser.add_argument("--dll-dir", type=Path)
    parser.add_argument("--runtime-dir", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--benchmark", type=int)
    mode.add_argument("--edges", action="store_true")
    mode.add_argument("--native-fallback", action="store_true")
    args = parser.parse_args()
    if args.generate:
        generate(args.fixtures)
        return
    vision = c.CDLL(str(common.library_path(args.dll_dir.resolve(), "vision")))
    a.bind(vision, "amv_")
    init = sized(a.amv_init_params_t)
    init.abi_version, init.infer_threads, init.total_thread_budget = a.AM_ABI_VERSION, 1, 2
    runtimes = (c.c_char_p * 1)(str(args.runtime_dir.resolve()).encode())
    init.runtime_dirs_utf8, init.runtime_dir_count = runtimes, 1
    ctx = c.POINTER(a.amv_context_t)()
    check(vision.amv_init(c.byref(init), c.byref(ctx)))
    try:
        if args.edges:
            edges(vision, ctx, args.fixtures)
        elif args.native_fallback:
            native_fallback(vision, ctx, args.fixtures)
        else:
            result = (benchmark(vision, ctx, args.fixtures, args.benchmark) if args.benchmark
                      else functional(vision, ctx, args.fixtures))
            print(json.dumps(result, ensure_ascii=False))
    finally:
        state = c.c_uint32()
        check(vision.amv_shutdown(ctx, 5000, c.byref(state)))
        assert state.value == a.AM_LIFECYCLE_CLOSED
        check(vision.amv_object_destroy(ctx))


if __name__ == "__main__":
    main()
