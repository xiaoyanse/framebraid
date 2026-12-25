"""amv_load_options_t（ABI 2.3）绑定面与选中加载路径：字段/默认值/旧结构大小照常/
校验拒绝（attempt_id 保持 0）；带运行库与样本模型真加载（test-inference-selection 同式）。
加载用例逐个装载验证后即关闭，除真跑档外不并发持有模型：线程预算按核数计，
少核检查机上并发持有多模型会让后续装载被准入拒绝，断言本身与核数无关。"""
import argparse
import ctypes as c
import importlib.util
import json
from pathlib import Path
import sys

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "sdk/bindings/python"))
import amrt_sdk as a
from library_names import library_path
from safe_sdk import sized

spec = importlib.util.spec_from_file_location("tensor_test", Path(__file__).with_name("test-tensors.py"))
t = importlib.util.module_from_spec(spec)
spec.loader.exec_module(t)


def check(code, expected=0):
    assert code == expected, (code, expected)


def load(lib, ctx, path, options=None, selection_size=None):
    values = (a.am_backend_candidate_t * 1)(a.am_backend_candidate_t(0, 0))
    policy = a.am_backend_selection_t()
    policy.struct_size = selection_size if selection_size is not None else c.sizeof(policy)
    policy.candidate_count, policy.candidates = 1, values
    policy.allow_fallback, policy.budget_ms = 0, 5000
    if options is not None:
        policy.options = c.pointer(options)
    desc = sized(a.am_model_desc_t)
    desc.load_mode = a.AM_LOAD_RAW
    desc.path_utf8, desc.intra_threads = str(path.resolve()).encode(), 2
    model, attempt = c.POINTER(a.amv_model_t)(), c.c_uint64()
    code = lib.amv_model_load_selected(ctx, c.byref(desc), c.byref(policy), c.byref(model), c.byref(attempt))
    return code, model, attempt.value


def rejected_load(lib, ctx, path, options, expected):
    code, model, attempt = load(lib, ctx, path, options)
    assert code == expected, (code, expected)
    assert not model and attempt == 0, "校验失败不产出模型、不产生尝试记录"


def main(args):
    dll = library_path(args.dll_dir.resolve(), "vision")
    lib = c.CDLL(str(dll))
    a.bind(lib, "amv_", require_all=True)
    results = {"options_struct_size": c.sizeof(a.amv_load_options_t)}
    assert results["options_struct_size"] == 12, "选项结构 3×u32"
    assert hasattr(a.am_backend_selection_t, "options"), "选择结构带 options 指针字段"
    zero = a.amv_load_options_t()
    assert (zero.struct_size, zero.cpu_idle_stop, zero.reserved) == (0, 0, 0), "字段默认值全零"
    ctx = t.base.initialize(lib, args.runtime_dir)
    path = args.sample_dir.resolve() / "image.onnx"
    enabled_model = None
    results["loads"] = []
    try:
        default_options = a.amv_load_options_t(struct_size=12, cpu_idle_stop=0, reserved=0)
        enabled_options = a.amv_load_options_t(struct_size=12, cpu_idle_stop=1, reserved=0)
        for name, options_arg, selection_size in [
            ("default", None, None),
            ("idle_stop_zero", default_options, None),
            ("idle_stop_enabled", enabled_options, None),
            ("old_prefix_32", enabled_options, 32),
        ]:
            code, model, attempt = load(lib, ctx, path, options_arg, selection_size)
            check(code)
            assert model and attempt, name
            results["loads"].append({"case": name, "attempt": attempt})
            # 逐个关闭，只留启用档供真跑段；少核机器上并发持有多模型会被线程预算准入拒绝。
            if name == "idle_stop_enabled":
                enabled_model = model
            else:
                lib.amv_model_close(model, 5000, c.byref(c.c_uint32()))
        rejected_load(lib, ctx, path, a.amv_load_options_t(struct_size=12, cpu_idle_stop=2, reserved=0), a.AM_ERR_SDK_INVALID_ARGUMENT)
        rejected_load(lib, ctx, path, a.amv_load_options_t(struct_size=12, cpu_idle_stop=0, reserved=1), a.AM_ERR_SDK_INVALID_ARGUMENT)
        rejected_load(lib, ctx, path, a.amv_load_options_t(struct_size=8, cpu_idle_stop=1, reserved=0), a.AM_ERR_SDK_STRUCT_SIZE_INVALID)
        results["rejections"] = ["cpu_idle_stop=2", "reserved=1", "struct_size=8"]
        # 启用档经张量入口真跑一次（样本模型 1×3×2×2），证明绑定传入路径可用。
        tensors = [t.Tensor("images", a.AM_DTYPE_F32, [1, 3, 2, 2], bytes(48))]
        result, rid = t.invoke(lib, ctx, enabled_model, tensors)
        actual = t.output(result)
        assert len(actual) == 1 and next(iter(actual.values()))[1] == [1, 3, 2, 2], actual
        t.release(lib, ctx, result, rid)
        results["enabled_inference"] = "ok"
    finally:
        if enabled_model is not None:
            lib.amv_model_close(enabled_model, 5000, c.byref(c.c_uint32()))
        check(lib.amv_shutdown(ctx, 1000, c.byref(c.c_uint32())))
    print(json.dumps(results, ensure_ascii=False))
    output = args.output.resolve()
    assert output.is_relative_to((ROOT / ".local").resolve())
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(results, ensure_ascii=False, indent=1), encoding="utf-8")


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--dll-dir", type=Path, required=True)
    p.add_argument("--runtime-dir", type=Path, required=True)
    p.add_argument("--sample-dir", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    main(p.parse_args())
