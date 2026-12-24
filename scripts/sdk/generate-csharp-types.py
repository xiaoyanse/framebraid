"""从生成的 ctypes ABI 选取 C# 主流程所需布局，不另维护 ABI 真相源。"""
import argparse
import ctypes as c
import json
from pathlib import Path
import sys
sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "sdk" if (ROOT / "sdk").is_dir() else ROOT
sys.path.insert(0, str(SDK / "bindings/python"))
import amrt_sdk as a

SELECTED = ["am_capture_continuous_desc_t", "am_capture_stats_t", "am_batch_item_t",
            "am_batch_options_t", "am_batch_receipt_t", "am_limits_t", "am_stats_t",
            "am_version_info_t", "amc_init_params_t", "amv_init_params_t", "am_model_desc_t",
            "am_backend_policy_t", "am_image_input_t", "am_infer_params_t",
            "am_raw_preprocess_t", "am_tensor_out_t", "amv_result_t",
            "am_pose_detection_t", "am_keypoint_t", "am_detect_box_t", "am_classify_entry_t",
            "am_segment_instance_t", "am_obb_instance_t",
            "am_request_snapshot_t", "am_error_info_t", "am_frame_view_t",
            "am_frame_meta_t", "am_pixel_view_t", "am_frame_assoc_t",
            "am_source_desc_t", "am_credential_data_t", "am_capture_request_t",
            "am_captured_image_t", "am_frame_sub_desc_t", "am_shared_pool_config_t",
            "am_shared_pool_attach_desc_t", "am_shared_frame_view_t", "am_backend_candidate_t",
            "am_backend_selection_t", "am_pool_desc_t", "am_batching_options_t", "am_model_memory_desc_t", "amv_capability_t", "amc_capability_t",
            "amv_load_options_t"]


def generate():
    needed = {}

    def visit(kind):
        if kind.__name__ in needed:
            return
        needed[kind.__name__] = kind
        for _, field in kind._fields_:
            if issubclass(field, c.Structure):
                visit(field)
    for name in SELECTED:
        visit(getattr(a, name))
    primitives = {c.c_uint32: "uint", c.c_int32: "int", c.c_uint64: "ulong",
                  c.c_int64: "long", c.c_float: "float", c.c_double: "double",
                  c.c_ubyte: "byte", c.c_char: "byte"}

    def typename(kind):
        return primitives.get(kind, kind.__name__ if issubclass(kind, c.Structure) else "IntPtr")

    lines = ["// 从公开 ctypes ABI 选取生成；运行 scripts/sdk/generate-csharp-types.py 更新。",
             "using System;", "using System.Runtime.InteropServices;", "namespace AmrtSdk {"]
    for name, kind in needed.items():
        lines += ["    [StructLayout(LayoutKind.Sequential)]", "    public struct " + name + " {"]
        for field, value in kind._fields_:
            if issubclass(value, c.Array):
                lines.append("        [MarshalAs(UnmanagedType.ByValArray, SizeConst = %d)]" % value._length_)
                target = typename(value._type_) + "[]"
            else:
                target = typename(value)
            lines.append("        public %s @%s;" % (target, field))
        lines += ["    }", ""]
    lines += ["    public enum am_probe_status_e : int {"]
    lines += ["        AM_PROBE_%s = %d," % (name, getattr(a, "AM_PROBE_" + name))
              for name in ("OK", "TIMEOUT", "AUTH_FAILED", "UNREACHABLE", "UNSUPPORTED", "PENDING")]
    lines += ["    }", ""]
    lines += ["    public static class AbiConstants {",
              "        public const uint AbiVersion = %dU;" % a.AM_ABI_VERSION,
              "        public const uint PixelViewMagic = %dU;" % a.AM_PIXEL_VIEW_MAGIC,
              "        public const uint SubscriptionPull = %dU;" % a.AM_SUB_PULL,
              "    }",
              "    public static class VisionCapabilities {",
              "        public const uint OrderedSelection = %dU;" % a.AMV_CAP_ORDERED_SELECTION,
              "        public const uint GpuCascade = %dU;" % a.AMV_CAP_GPU_CASCADE,
              "    }", "}", ""]
    return "\n".join(lines)


def library_names():
    return json.loads((SDK / "bindings/library-names.json").read_text(encoding="utf-8"))


def hardware_functions():
    names = ["amc_query_capability", "amc_set_worker_budget", "amc_get_worker_budget", "amc_get_abi_version", "amc_probe_decode_hardware", "amc_get_decode_hardware_report", "amc_source_set_decode_policy", "amv_get_abi_version", "amv_query_capability", "amv_probe_inference_hardware", "amv_get_inference_hardware_report", "amv_model_load_selected", "amv_model_load_memory_selected", "amv_get_model_selection_report", "amv_get_selection_attempt_report"]
    names.extend(("amc_get_version_info", "amv_get_version_info"))
    names.extend(("amc_capture_continuous_start", "amc_capture_continuous_stop",
                  "amc_capture_sub_pull", "amc_capture_sub_get_stats",
                  "amv_infer_batch", "amv_receipt_release"))
    for prefix in ("amc_", "amv_"):
        names.extend(prefix + suffix for suffix in ("get_limits", "get_stats", "stats_release"))
    primitive = {c.c_uint32: "uint", c.c_uint64: "ulong", c.c_int32: "int"}
    lines = ["// Generated from the public ctypes ABI; do not edit.",
             "using System;", "using System.Runtime.InteropServices;",
             "namespace AmrtSdk {", "    internal static partial class Native {"]
    lines.append("        internal const uint WorkerBudgetCapability = " + str(a.AMC_CAP_WORKER_BUDGET) + "U;")
    for name in names:
        result, args = a.FUNCTIONS[name]
        out_type = {"amc_capture_continuous_stop": "out uint",
                    "amc_capture_continuous_start": "out IntPtr", "amc_capture_sub_pull": "out IntPtr",
                    "amc_get_stats": "out IntPtr", "amv_get_stats": "out IntPtr"}.get(name)
        types = [primitive.get(kind, "IntPtr") for kind in args]
        if out_type:
            types[-1] = out_type
        parameters = ", ".join(t + " arg" + str(i) for i, t in enumerate(types))
        constant = "LibraryNames.Camera" if name.startswith("amc_") else "LibraryNames.Vision"
        lines.append("        [DllImport(" + constant + ", CallingConvention=CallingConvention.Cdecl)]")
        lines.append("        internal static extern " + primitive[result] + " " + name + "(" + parameters + ");")
    return "\n".join(lines + ["    }", "}", ""])


def library_names_class():
    data = library_names()
    stems = {key: item["stem"] for key, item in data["libraries"].items()}
    platforms = data["platforms"]
    non_windows = [item for name, item in platforms.items() if name != "windows"]
    prefixes = {item["prefix"] for item in non_windows}
    extensions = {item["extension"] for item in non_windows}
    if len(prefixes) != 1 or len(extensions) != 1:
        raise SystemExit("library-names.json non-Windows platforms must share one prefix and extension; "
                         "this generator emits a single non-Windows FileName branch")
    prefix, extension = prefixes.pop(), extensions.pop()
    lines = ["// 由 scripts/sdk/generate-csharp-types.py 按 sdk/bindings/library-names.json 生成，不手改。",
             "using System;", "namespace AmrtSdk {",
             "    // 导入声明用词干；.NET 在 Windows 补 .dll，在 Linux 与安卓自动加 lib 前缀与 .so。",
             "    internal static class LibraryNames {",
             '        internal const string Camera = "%s";' % stems["camera"],
             '        internal const string Vision = "%s";' % stems["vision"],
             "",
             "        internal static string FileName(string stem) {",
             "            if (Environment.OSVersion.Platform == PlatformID.Win32NT) {",
             '                return stem + "%s";' % platforms["windows"]["extension"],
             "            }",
             '            return "%s" + stem + "%s";' % (prefix, extension),
             "        }",
             "    }", "}", ""]
    return "\n".join(lines)


def write_generated(path, content):
    newline = b"\r\n" if path.exists() and b"\r\n" in path.read_bytes() else b"\n"
    path.write_bytes(content.encode("utf-8").replace(b"\n", newline))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    target = SDK / "bindings/csharp/NativeTypes.cs"
    expected = generate()
    if args.check:
        if not target.is_file() or target.read_text(encoding="utf-8") != expected:
            raise SystemExit("C# ABI layouts differ; regenerate selected types")
    else:
        target.parent.mkdir(parents=True, exist_ok=True)
        write_generated(target, expected)
    names = SDK / "bindings/csharp/LibraryNames.cs"
    expected = library_names_class()
    if args.check:
        if not names.is_file() or names.read_text(encoding="utf-8") != expected:
            raise SystemExit("C# library names differ; regenerate")
    else:
        write_generated(names, expected)
    extension = SDK / "bindings/csharp/NativeHardware.cs"
    if args.check:
        if not extension.is_file() or extension.read_text(encoding="utf-8") != hardware_functions():
            raise SystemExit("C# hardware declarations differ; regenerate")
    else:
        write_generated(extension, hardware_functions())
