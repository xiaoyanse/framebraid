"""下载自动检查用 FFmpeg 共享运行库到指定目录，核对哈希后解包并自检；不安装到系统路径。"""
import argparse
import hashlib
import os
import platform
import shutil
import sys
import tarfile
import urllib.request
import zipfile
from pathlib import Path

# 检查机控制台编码不受控（Windows 默认 cp1252），打印统一走 UTF-8，
# 打不出的字符用替换符，绝不因打印本身崩溃。
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

TAG = "autobuild-2026-12-24-14-01"
BASE_URL = f"https://github.com/BtbN/FFmpeg-Builds/releases/download/{TAG}"
CHECKSUMS_NAME = "checksums.sha256"

ARTIFACTS = {
    ("win64", "lgpl"): (
        "ffmpeg-n9.1-58-gdc3fa0e87b-win64-lgpl-shared-9.1.zip",
        "ef7f4a6d1a268cdff484d0d92d44746401b04aa2bfa6d3da08fd56f84417b9e5",
    ),
    ("win64", "gpl"): (
        "ffmpeg-n9.1-58-gdc3fa0e87b-win64-gpl-shared-9.1.zip",
        "590a5ed3a7ce224f96afeb0732ceff800e0e2f5beb889d912efb1756d44fe94f",
    ),
    ("linux64", "lgpl"): (
        "ffmpeg-n9.1-58-gdc3fa0e87b-linux64-lgpl-shared-9.1.tar.xz",
        "6b9b289c6f19180f04b43c3cc73293ba212da8b749a4323896787751f32811a8",
    ),
    ("linux64", "gpl"): (
        "ffmpeg-n9.1-58-gdc3fa0e87b-linux64-gpl-shared-9.1.tar.xz",
        "14dccd23067a8741dd55aa105cf884560477e462d65115a599bdcb519fcd5060",
    ),
    ("linux-arm64", "lgpl"): (
        "ffmpeg-n9.1-58-gdc3fa0e87b-linuxarm64-lgpl-shared-9.1.tar.xz",
        "0c7701225925dcc1b27932bb256711a5dc400fbbeeba61f216a3bde46b776db0",
    ),
    ("linux-arm64", "gpl"): (
        "ffmpeg-n9.1-58-gdc3fa0e87b-linuxarm64-gpl-shared-9.1.tar.xz",
        "8fd5ffa6b056838407ff9d71a3736ff4dbfac1a459e05d14756d2002d6492c78",
    ),
}

WINDOWS_LIBS = [
    "avutil-61.dll",
    "swresample-7.dll",
    "swscale-10.dll",
    "avcodec-63.dll",
    "avformat-63.dll",
]
UNIX_LIBS = [
    "libavutil.so.61",
    "libswresample.so.7",
    "libswscale.so.10",
    "libavcodec.so.63",
    "libavformat.so.63",
]


def detect_platform() -> str:
    if sys.platform == "win32":
        return "win64"
    if platform.machine().lower() in ("aarch64", "arm64"):
        return "linux-arm64"
    return "linux64"


def fail(message: str) -> None:
    print(f"错误: {message}", file=sys.stderr)
    raise SystemExit(1)


def download(url: str, destination: Path, expected_sha256: str | None = None) -> None:
    if expected_sha256 and destination.is_file() and sha256_of(destination) == expected_sha256:
        print(f"已存在且哈希一致，跳过下载: {destination.name}")
        return
    print(f"下载 {url}")
    try:
        with urllib.request.urlopen(url) as response, destination.open("wb") as handle:
            shutil.copyfileobj(response, handle)
    except OSError as error:
        fail(f"下载失败 {url}: {error}")


def sha256_of(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def verify_checksums_file(checksums_path: Path, artifact_name: str, expected: str) -> None:
    for line in checksums_path.read_text(encoding="utf-8").splitlines():
        parts = line.split(maxsplit=1)
        if len(parts) == 2 and parts[1].strip().lstrip("*") == artifact_name:
            if parts[0].lower() != expected:
                fail(f"官方校验和文件中 {artifact_name} 的哈希 {parts[0]} 与预期 {expected} 不一致")
            return
    fail(f"官方校验和文件中找不到 {artifact_name}")


def extract(archive: Path, target: Path) -> None:
    name = archive.name
    try:
        if name.endswith(".zip"):
            with zipfile.ZipFile(archive) as bundle:
                bundle.extractall(target)
        elif name.endswith(".tar.xz"):
            with tarfile.open(archive, "r:xz") as bundle:
                bundle.extractall(target, filter="data")
        else:
            fail(f"不认识的归档格式: {archive.name}")
    except (OSError, ValueError, tarfile.TarError, zipfile.BadZipFile) as error:
        fail(f"解包失败 {archive.name}: {error}")


def locate_root(target: Path, artifact_name: str) -> Path:
    stem = artifact_name
    for suffix in (".tar.xz", ".zip"):
        if stem.endswith(suffix):
            stem = stem[: -len(suffix)]
            break
    candidate = target / stem
    if candidate.is_dir():
        return candidate
    roots = [entry for entry in target.iterdir() if entry.is_dir() and (entry / "bin").exists()]
    if len(roots) == 1:
        return roots[0]
    fail(f"无法定位 {artifact_name} 的解包根目录（期望 {candidate}）")


def self_check(root: Path, platform: str) -> tuple[Path, Path]:
    expected_libs = WINDOWS_LIBS if platform == "win64" else UNIX_LIBS
    cli_name = "ffmpeg.exe" if platform == "win64" else "ffmpeg"
    runtime_dir = None
    for directory in [root, root / "bin", root / "lib"]:
        if all((directory / name).is_file() for name in expected_libs):
            runtime_dir = directory
            break
    if runtime_dir is None:
        searched = ", ".join(str(item) for item in [root, root / "bin", root / "lib"])
        fail(f"五个运行库不齐全（需要 {expected_libs}），已查 {searched}")
    bin_dir = root / "bin"
    if not (bin_dir / cli_name).is_file():
        fail(f"{bin_dir} 下没有 {cli_name}")
    return runtime_dir, bin_dir


def main() -> None:
    default_platform = detect_platform()
    parser = argparse.ArgumentParser(
        description="下载自动检查用 FFmpeg 共享运行库（按写死标签与哈希），解包后自检库名与命令行程序"
    )
    parser.add_argument("target", type=Path, help="下载与解包目标目录（绝对路径；已有同哈希归档时跳过下载）")
    parser.add_argument("--flavor", choices=("lgpl", "gpl"), default="lgpl", help="构建档位（默认 lgpl）")
    parser.add_argument(
        "--platform", choices=("win64", "linux64", "linux-arm64"), default=default_platform, help=f"目标平台（默认 {default_platform}）"
    )
    parser.add_argument(
        "--paths-file", type=Path, default=None,
        help="把运行库与命令行程序目录按每行 NAME=VALUE 写入该文件"
             "（FFMPEG_RT_DIR / FFMPEG_BIN / FFMPEG_FLAVOR /"
             " AM_RT_FFMPEG_DIR / AM_SDK_FFMPEG_DIR / LD_LIBRARY_PATH）"
    )
    args = parser.parse_args()
    target = args.target.resolve()
    if not args.target.is_absolute():
        fail("目标目录必须是绝对路径")
    target.mkdir(parents=True, exist_ok=True)

    artifact_name, expected_sha256 = ARTIFACTS[(args.platform, args.flavor)]
    archive_path = target / artifact_name
    download(f"{BASE_URL}/{artifact_name}", archive_path, expected_sha256)
    actual = sha256_of(archive_path)
    if actual != expected_sha256:
        fail(f"{artifact_name} 哈希不匹配: 实际 {actual} 预期 {expected_sha256}")
    print(f"哈希一致: {actual}")

    checksums_path = target / CHECKSUMS_NAME
    if not checksums_path.is_file():
        download(f"{BASE_URL}/{CHECKSUMS_NAME}", checksums_path)
    verify_checksums_file(checksums_path, artifact_name, expected_sha256)
    print(f"官方校验和文件二次对账一致: {artifact_name}")

    extract(archive_path, target)
    root = locate_root(target, artifact_name)
    runtime_dir, bin_dir = self_check(root, args.platform)
    print(f"运行库目录: {runtime_dir.resolve()}")
    print(f"命令行程序目录: {bin_dir.resolve()}")
    print(f"自检通过: flavor={args.flavor} platform={args.platform}")
    if args.platform != detect_platform():
        print(f"真装载自检: 跳过（目标平台 {args.platform} 与主机平台不一致，装载在目标检查机验证）")
    if args.paths_file is not None:
        args.paths_file.parent.mkdir(parents=True, exist_ok=True)
        # 非 Windows 装载是裸 dlopen 绝对路径（ffmpeg_lib.rs load_library 的
        # cfg(not(windows)) 分支），libavcodec 等的同目录依赖解析取决于 .so 自带
        # 的 RUNPATH；把运行库目录放到 LD_LIBRARY_PATH 最前兜底，原有值保留在后。
        existing = os.environ.get("LD_LIBRARY_PATH", "")
        ld_path = f"{runtime_dir.resolve().as_posix()}:{existing}" if existing else runtime_dir.resolve().as_posix()
        # 值统一正斜杠：文件要支持 source 导出，Windows 反斜杠会被 shell 当转义吞掉
        args.paths_file.write_text(
            f"FFMPEG_RT_DIR={runtime_dir.resolve().as_posix()}\n"
            f"FFMPEG_BIN={bin_dir.resolve().as_posix()}\n"
            f"FFMPEG_FLAVOR={args.flavor}\n"
            f"AM_RT_FFMPEG_DIR={runtime_dir.resolve().as_posix()}\n"
            f"AM_SDK_FFMPEG_DIR={runtime_dir.resolve().as_posix()}\n"
            f"LD_LIBRARY_PATH={ld_path}\n",
            encoding="utf-8")
        print(f"paths file: {args.paths_file}")


if __name__ == "__main__":
    main()
