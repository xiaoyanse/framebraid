"""下载并解包自动检查用的 ONNX Runtime CPU 运行库（PyPI 官方轮子，MIT 许可）。

版本钉死：1.24.4（本仓 ort crate 要求 API 24，即 1.24 线，见 crates/vision/Cargo.toml）。
仅用于自动检查环境装配，不安装到系统路径，不随产品分发。
用法见 --help。任一步失败按非零退出码结束。
"""
import argparse
import ctypes
import hashlib
import platform
import shutil
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

# 检查机控制台编码不受控（Windows 默认 cp1252），打印统一走 UTF-8，
# 打不出的字符用替换符，绝不因打印本身崩溃。
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

ORT_VERSION = "1.24.4"

# 各平台钉住的轮子：文件名、下载地址与 sha256 取自 PyPI 公开元数据
# （https://pypi.org/pypi/onnxruntime/1.24.4/json），写死防漂移。
WHEELS = {
    "windows-x64": {
        "file": "onnxruntime-1.24.4-cp313-cp313-win_amd64.whl",
        "url": "https://files.pythonhosted.org/packages/05/fb/a592736d968c2f58e12de4d52088dda8e0e724b26ad5c0487263adb45875/onnxruntime-1.24.4-cp313-cp313-win_amd64.whl",
        "sha256": "3b6ba8b0181a3aa88edab00eb01424ffc06f42e71095a91186c2249415fcff93",
        "lib": "onnxruntime.dll",
    },
    "linux-x64": {
        "file": "onnxruntime-1.24.4-cp313-cp313-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl",
        "url": "https://files.pythonhosted.org/packages/7f/72/105ec27a78c5aa0154a7c0cd8c41c19a97799c3b12fc30392928997e3be3/onnxruntime-1.24.4-cp313-cp313-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl",
        "sha256": "e30c972bc02e072911aabb6891453ec73795386c0af2b761b65444b8a4c4745f",
        "lib": "libonnxruntime.so",
    },
    "linux-arm64": {
        "file": "onnxruntime-1.24.4-cp313-cp313-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl",
        "url": "https://files.pythonhosted.org/packages/8b/25/d7908de8e08cee9abfa15b8aa82349b79733ae5865162a3609c11598805d/onnxruntime-1.24.4-cp313-cp313-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl",
        "sha256": "dc4aaed1e5e1aaacf2343c838a30a7c3ade78f13eeb16817411f929d04040a13",
        "lib": "libonnxruntime.so",
    },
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
            if info.is_dir() or "/capi/" not in info.filename:
                continue
            out_path = target_dir / Path(info.filename).name
            with wheel.open(info) as source, out_path.open("wb") as sink:
                shutil.copyfileobj(source, sink)
            print(f"extracted {Path(info.filename).name}")
            extracted += 1
    if extracted == 0:
        fail(f"no onnxruntime/capi/ members in {archive.name}")


def ensure_unversioned_so(target_dir: Path, entry: dict) -> None:
    # Linux 轮子的 capi 下只有带版本号的 libonnxruntime.so.<版本>，没有裸名文件；
    # SDK 装载与 probe_version 都找裸名（entry["lib"]），缺了就由带版本的真实文件
    # 复制一份（不建符号链接，Windows 检查机/打包场景对链接不友好）。
    if not entry["lib"].endswith(".so"):
        return
    library = target_dir / entry["lib"]
    if library.is_file():
        return
    versioned = sorted(target_dir.glob("libonnxruntime.so.*"))
    if not versioned:
        fail(f"no versioned libonnxruntime.so.* to provide {entry['lib']}")
    shutil.copyfile(versioned[0], library)
    print(f"copied {versioned[0].name} -> {library.name}")


class OrtApiBase(ctypes.Structure):
    # struct OrtApiBase { const OrtApi* (*GetApi)(uint32_t); const char* (*GetVersionString)(void); }
    _fields_ = [("GetApi", ctypes.c_void_p), ("GetVersionString", ctypes.c_void_p)]


def probe_version(target_dir: Path, entry: dict, skip_load: bool) -> None:
    library = target_dir / entry["lib"]
    if not library.is_file():
        fail(f"missing runtime library after extract: {library}")
    if entry["lib"] == "onnxruntime.dll":
        shared = target_dir / "onnxruntime_providers_shared.dll"
        if not shared.is_file():
            fail(f"missing runtime file: {shared}")
    print(f"ort version (wheel): {ORT_VERSION}")
    print("runtime files:")
    for path in sorted(target_dir.iterdir()):
        print(f"  {path.name} ({path.stat().st_size} bytes)")
    if skip_load:
        print("runtime self-check: skipped (host platform differs)")
        return
    # 装载自检：真加载运行库并取 GetVersionString；装载或取符失败按失败处理，
    # 因为测试也要真装载同一个文件。
    try:
        lib = ctypes.cdll.LoadLibrary(str(library))
        lib.OrtGetApiBase.restype = ctypes.c_void_p
        base = ctypes.cast(lib.OrtGetApiBase(), ctypes.POINTER(OrtApiBase)).contents
        getter = ctypes.CFUNCTYPE(ctypes.c_char_p)(base.GetVersionString)
        getter.restype = ctypes.c_char_p
        print(f"runtime self-check: onnxruntime {getter().decode()}")
    except OSError as exc:
        fail(f"runtime library failed to load in self-check: {exc}")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="下载 ONNX Runtime CPU 运行库到目标目录（自动检查装配用）")
    parser.add_argument("--target-dir", required=True, type=Path,
                        help="运行库解包目标目录（须为绝对路径，不存在则创建）")
    parser.add_argument("--platform", default=None, choices=sorted(WHEELS),
                        help="平台标签，默认按当前平台识别")
    parser.add_argument("--download-dir", type=Path, default=None,
                        help="轮子下载缓存目录，默认目标目录同级 .downloads")
    parser.add_argument("--paths-file", type=Path, default=None,
                        help="把运行库路径按每行 NAME=VALUE 写入该文件"
                             "（ORT_DIR / ORT_LIBRARY / ORT_LIBRARY_BASENAME）")
    args = parser.parse_args()
    if not args.target_dir.is_absolute():
        fail("--target-dir must be an absolute path")
    label = args.platform or detect_platform()
    entry = WHEELS[label]
    download_dir = args.download_dir or args.target_dir.parent / ".downloads"
    download_dir.mkdir(parents=True, exist_ok=True)
    archive = download_and_verify(entry, download_dir)
    extract(archive, entry, args.target_dir)
    ensure_unversioned_so(args.target_dir, entry)
    probe_version(args.target_dir, entry, skip_load=label != detect_platform())
    if args.paths_file is not None:
        args.paths_file.parent.mkdir(parents=True, exist_ok=True)
        # 值统一正斜杠：文件要支持 source 导出，Windows 反斜杠会被 shell 当转义吞掉
        args.paths_file.write_text(
            f"ORT_DIR={args.target_dir.as_posix()}\n"
            f"ORT_LIBRARY={(args.target_dir / entry['lib']).as_posix()}\n"
            f"ORT_LIBRARY_BASENAME={entry['lib']}\n",
            encoding="utf-8")
        print(f"paths file: {args.paths_file}")
    print(f"done: {label} ort {ORT_VERSION} -> {args.target_dir}")


if __name__ == "__main__":
    main()
