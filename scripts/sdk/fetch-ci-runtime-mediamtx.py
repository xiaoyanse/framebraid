"""下载自动检查用 MediaMTX 单文件服务到指定目录，核对哈希后解包并自检；不安装到系统路径。"""
import argparse
import hashlib
import shutil
import subprocess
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

VERSION = "v1.23.0"
BASE_URL = f"https://github.com/bluenviron/mediamtx/releases/download/{VERSION}"
CHECKSUMS_NAME = "checksums.sha256"

ARTIFACTS = {
    "linux_arm64": (
        f"mediamtx_{VERSION}_linux_arm64.tar.gz",
        "012019f4a4b63f3b6a0fded157ec849b0731e16a650e074ce0111f6769dbb8ef",
    ),
    "win64": (
        f"mediamtx_{VERSION}_windows_amd64.zip",
        "4bd2a2d5347c9644faa1479aacfb6bd7d376870f4b27a60de829ac8d3c5a1534",
    ),
    "linux64": (
        f"mediamtx_{VERSION}_linux_amd64.tar.gz",
        "cd82c51ba450f2a495a54e3a2780c63cfe06fc2686ef453171b71759f1c30bbc",
    ),
}

BINARY_NAMES = {"win64": "mediamtx.exe", "linux64": "mediamtx", "linux_arm64": "mediamtx"}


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
        elif name.endswith(".tar.gz"):
            with tarfile.open(archive, "r:gz") as bundle:
                bundle.extractall(target, filter="data")
        else:
            fail(f"不认识的归档格式: {archive.name}")
    except (OSError, ValueError, tarfile.TarError, zipfile.BadZipFile) as error:
        fail(f"解包失败 {archive.name}: {error}")


def locate_binary(target: Path, platform: str) -> Path:
    binary_name = BINARY_NAMES[platform]
    candidates = [target / binary_name]
    candidates.extend(entry / binary_name for entry in target.iterdir() if entry.is_dir())
    found = [candidate for candidate in candidates if candidate.is_file()]
    if len(found) == 1:
        return found[0]
    fail(f"无法在 {target} 定位唯一的 {binary_name}（找到 {len(found)} 个）")


def self_check(binary: Path, platform: str) -> None:
    if platform != ("win64" if sys.platform == "win32" else "linux64"):
        print(f"目标平台 {platform} 非当前主机，跳过运行自检")
        return
    try:
        result = subprocess.run([str(binary), "--version"], capture_output=True, text=True, timeout=30)
    except (OSError, subprocess.SubprocessError) as error:
        fail(f"自检运行失败 {binary.name}: {error}")
    reported = (result.stdout or result.stderr).strip()
    if result.returncode != 0 or reported != VERSION:
        fail(f"--version 自检不一致: exit {result.returncode} 输出 {reported!r} 预期 {VERSION}")
    print(f"自检通过: --version 输出 {reported}")


def main() -> None:
    default_platform = "win64" if sys.platform == "win32" else "linux64"
    parser = argparse.ArgumentParser(
        description="下载自动检查用 MediaMTX 回环流媒体服务（按写死版本与哈希），解包后自检"
    )
    parser.add_argument("target", type=Path, help="下载与解包目标目录（绝对路径；已有同哈希归档时跳过下载）")
    parser.add_argument(
        "--platform", choices=("win64", "linux64", "linux_arm64"), default=default_platform, help=f"目标平台（默认 {default_platform}）"
    )
    parser.add_argument(
        "--paths-file", type=Path, default=None,
        help="把服务可执行文件路径按 MEDIAMTX_BIN=VALUE 写入该文件"
    )
    args = parser.parse_args()
    target = args.target.resolve()
    if not args.target.is_absolute():
        fail("目标目录必须是绝对路径")
    target.mkdir(parents=True, exist_ok=True)

    artifact_name, expected_sha256 = ARTIFACTS[args.platform]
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
    binary = locate_binary(target, args.platform)
    self_check(binary, args.platform)
    print(f"服务可执行文件: {binary.resolve()}")
    print(f"自检通过: platform={args.platform}")
    if args.paths_file is not None:
        args.paths_file.parent.mkdir(parents=True, exist_ok=True)
        # 值统一正斜杠：文件要支持 source 导出，Windows 反斜杠会被 shell 当转义吞掉
        args.paths_file.write_text(f"MEDIAMTX_BIN={binary.resolve().as_posix()}\n", encoding="utf-8")
        print(f"paths file: {args.paths_file}")


if __name__ == "__main__":
    main()
