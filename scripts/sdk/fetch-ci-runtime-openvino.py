"""下载并解包自动检查用的 OpenVINO CPU 运行库（PyPI 官方轮子，Apache-2.0）。

版本钉死：2026.5.1（本仓 ov_sys 绑定按 2025.x/2026.x 符号线核对，见
crates/vision/src/engine/ov_sys.rs 头注）。仅用于自动检查环境装配，不安装到
系统路径，不随产品分发。用法见 --help。任一步失败按非零退出码结束。
"""
import argparse
import ctypes
import hashlib
import platform
import shutil
import sys
import urllib.request
import zipfile
from pathlib import Path

# 检查机控制台编码不受控（Windows 默认 cp1252），打印统一走 UTF-8，
# 打不出的字符用替换符，绝不因打印本身崩溃。
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

OPENVINO_VERSION = "2026.5.1"

# 各平台钉住的轮子：文件名、下载地址与 sha256 取自 PyPI 公开元数据
# （https://pypi.org/pypi/openvino/2026.5.1/json），写死防漂移。
WHEELS = {
    "windows-x64": {
        "file": "openvino-2026.5.1-23908-cp313-cp313-win_amd64.whl",
        "url": "https://files.pythonhosted.org/packages/07/45/5d3717a5400f50923584d3ee2c4a18bc637965d2ce535e71f9e29cce94b2/openvino-2026.5.1-23908-cp313-cp313-win_amd64.whl",
        "sha256": "1640e3b5c5c9b43c74ad75b6bd04da657b1302f3bab6cdb46372b3a362bb6b6d",
        "lib": "openvino_c.dll",
    },
    "linux-x64": {
        "file": "openvino-2026.5.1-23908-cp313-cp313-manylinux_2_28_x86_64.whl",
        "url": "https://files.pythonhosted.org/packages/96/64/af9e527e236ab98e420230743bded3dcb059e6d11f244e928982a4b1689a/openvino-2026.5.1-23908-cp313-cp313-manylinux_2_28_x86_64.whl",
        "sha256": "8a237a208e312063189f97240c7f706382c6e5044ea5d30a0fc1c0ffe7df2d06",
        "lib": "libopenvino_c.so",
    },
    "linux-arm64": {
        "file": "openvino-2026.5.1-23908-cp313-cp313-manylinux_2_35_aarch64.whl",
        "url": "https://files.pythonhosted.org/packages/0c/7e/6f1809be1d7afc955a82b46abf15137bee33aac39b8c8bedaa7b18df2508/openvino-2026.5.1-23908-cp313-cp313-manylinux_2_35_aarch64.whl",
        "sha256": "0d64efef1ce27dc08f43b2bdbb10f6a667876dc60f11d9697c55ce6e9405be4b",
        "lib": "libopenvino_c.so",
    },
}

# 装载 openvino_c 与读 ONNX 模型、跑 CPU 插件必需的伴生件；解包后逐件核对，
# 缺件按失败处理（只抽 libs 子集，不要求全轮子在盘）。
REQUIRED_MEMBERS = {
    "windows-x64": [
        "openvino_c.dll", "openvino.dll", "openvino_intel_cpu_plugin.dll",
        "openvino_onnx_frontend.dll", "openvino_ir_frontend.dll", "tbb12.dll",
    ],
    # Linux 前端库与 C 库一样带版本后缀（soname），插件不带；逐件按轮子实况写死。
    "linux-x64": [
        "libopenvino_c.so.2651", "libopenvino.so.2651",
        "libopenvino_intel_cpu_plugin.so", "libopenvino_onnx_frontend.so.2651",
        "libopenvino_ir_frontend.so.2651", "libtbb.so.12",
    ],
    "linux-arm64": [
        "libopenvino_c.so.2651", "libopenvino.so.2651",
        "libopenvino_arm_cpu_plugin.so", "libopenvino_onnx_frontend.so.2651",
        "libopenvino_ir_frontend.so.2651", "libtbb.so.12",
    ],
}


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def detect_platform() -> str:
    system = platform.system()
    machine = platform.machine().lower()
    if system == "Windows" and machine in ("amd64", "x86_64"):
        return "windows-x64"
    if system == "Linux" and machine == "x86_64":
        return "linux-x64"
    if system == "Linux" and machine in ("aarch64", "arm64"):
        return "linux-arm64"
    fail(f"unsupported platform: {system}/{machine}")


def download_and_verify(entry: dict, download_dir: Path) -> Path:
    target = download_dir / entry["file"]
    if not target.exists():
        request = urllib.request.Request(
            entry["url"],
            headers={"User-Agent": "ci-runtime-fetch/1.0"},
        )
        with urllib.request.urlopen(request) as response, target.open("wb") as sink:
            shutil.copyfileobj(response, sink)
    digest = hashlib.sha256(target.read_bytes()).hexdigest()
    if digest != entry["sha256"]:
        target.unlink()
        fail(f"sha256 mismatch for {target.name}: got {digest}")
    print(f"verified {target.name} sha256={digest}")
    return target


def extract(archive: Path, entry: dict, target_dir: Path) -> None:
    target_dir.mkdir(parents=True, exist_ok=True)
    extracted = 0
    with zipfile.ZipFile(archive) as wheel:
        for info in wheel.infolist():
            if info.is_dir() or not info.filename.startswith("openvino/libs/"):
                continue
            out_path = target_dir / Path(info.filename).name
            with wheel.open(info) as source, out_path.open("wb") as sink:
                shutil.copyfileobj(source, sink)
            extracted += 1
    if extracted == 0:
        fail(f"no openvino/libs/ members in {archive.name}")
    for name in REQUIRED_MEMBERS[target_dir_platform_key(entry)]:
        if not (target_dir / name).is_file():
            fail(f"missing runtime file after extract: {name}")
    print(f"extracted {extracted} files from {archive.name}")


def target_dir_platform_key(entry: dict) -> str:
    for key, value in WHEELS.items():
        if value is entry:
            return key
    fail("unknown wheel entry")


def ensure_unversioned_c_so(target_dir: Path, entry: dict) -> None:
    # Linux 轮子的 libopenvino_c 只有带版本号的 libopenvino_c.so.<版本>，没有裸名；
    # SDK 装载找裸名（ov_sys library_name），缺了就由带版本的真实文件复制一份
    # （不建符号链接，Windows 检查机/打包场景对链接不友好）。
    if not entry["lib"].endswith(".so"):
        return
    library = target_dir / entry["lib"]
    if library.is_file():
        return
    versioned = sorted(target_dir.glob("libopenvino_c.so.*"))
    if not versioned:
        fail(f"no versioned libopenvino_c.so.* to provide {entry['lib']}")
    shutil.copyfile(versioned[0], library)
    print(f"copied {versioned[0].name} -> {library.name}")


class OvVersion(ctypes.Structure):
    # struct ov_version_t { const char* buildNumber; const char* description; }
    _fields_ = [("buildNumber", ctypes.c_char_p), ("description", ctypes.c_char_p)]


def probe_version(target_dir: Path, entry: dict, skip_load: bool) -> None:
    library = target_dir / entry["lib"]
    if not library.is_file():
        fail(f"missing runtime library after extract: {library}")
    print(f"openvino version (wheel): {OPENVINO_VERSION}")
    print("runtime files:")
    for path in sorted(target_dir.iterdir()):
        print(f"  {path.name} ({path.stat().st_size} bytes)")
    if skip_load:
        print("runtime self-check: skipped (host platform differs)")
        return
    # 装载自检：真加载运行库并取 buildNumber；装载或取版本失败按失败处理，
    # 因为测试也要真装载同一个文件。Windows 用与 SDK 装载相同参数
    # （LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|DEFAULT_DIRS），依赖与插件从 DLL
    # 同目录解析（ov_sys open_library 0x1100 同参）。
    try:
        if sys.platform == "win32":
            lib = ctypes.WinDLL(str(library), winmode=0x1100)
        else:
            lib = ctypes.CDLL(str(library))
        lib.ov_get_openvino_version.restype = ctypes.c_int
        lib.ov_get_openvino_version.argtypes = [ctypes.POINTER(OvVersion)]
        info = OvVersion()
        status = lib.ov_get_openvino_version(ctypes.byref(info))
        if status != 0 or info.buildNumber is None:
            fail(f"ov_get_openvino_version failed: status={status}")
        print(f"runtime self-check: openvino {info.buildNumber.decode(errors='replace')}")
        lib.ov_version_free.argtypes = [ctypes.POINTER(OvVersion)]
        lib.ov_version_free(ctypes.byref(info))
    except OSError as exc:
        fail(f"runtime library failed to load in self-check: {exc}")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="下载 OpenVINO CPU 运行库到目标目录（自动检查装配用）")
    parser.add_argument("--target-dir", required=True, type=Path,
                        help="运行库解包目标目录（须为绝对路径，不存在则创建）")
    parser.add_argument("--platform", default=None, choices=sorted(WHEELS),
                        help="平台标签，默认按当前平台识别")
    parser.add_argument("--download-dir", type=Path, default=None,
                        help="轮子下载缓存目录，默认目标目录同级 .downloads")
    parser.add_argument("--paths-file", type=Path, default=None,
                        help="把运行库路径按每行 NAME=VALUE 写入该文件"
                             "（OV_DIR / OV_LIBRARY / OV_LIBRARY_BASENAME）")
    args = parser.parse_args()
    if not args.target_dir.is_absolute():
        fail("--target-dir must be an absolute path")
    label = args.platform or detect_platform()
    entry = WHEELS[label]
    download_dir = args.download_dir or args.target_dir.parent / ".downloads"
    download_dir.mkdir(parents=True, exist_ok=True)
    archive = download_and_verify(entry, download_dir)
    extract(archive, entry, args.target_dir)
    ensure_unversioned_c_so(args.target_dir, entry)
    probe_version(args.target_dir, entry, skip_load=label != detect_platform())
    if args.paths_file is not None:
        args.paths_file.parent.mkdir(parents=True, exist_ok=True)
        # 值统一正斜杠：文件要支持 source 导出，Windows 反斜杠会被 shell 当转义吞掉
        args.paths_file.write_text(
            f"OV_DIR={args.target_dir.as_posix()}\n"
            f"OV_LIBRARY={(args.target_dir / entry['lib']).as_posix()}\n"
            f"OV_LIBRARY_BASENAME={entry['lib']}\n",
            encoding="utf-8")
        print(f"paths file: {args.paths_file}")
    print(f"done: {label} openvino {OPENVINO_VERSION} -> {args.target_dir}")


if __name__ == "__main__":
    main()
