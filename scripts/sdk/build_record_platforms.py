"""构建记录的平台维度取值：平台键归一、库名、Cargo 目标三元组与输出子目录。"""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIBRARY_NAMES_PATH = ROOT / "sdk/bindings/library-names.json"

TARGET_TRIPLES = {
    "windows": "x86_64-pc-windows-msvc",
    "linux-x64": "x86_64-unknown-linux-gnu",
    "linux-arm64": "aarch64-unknown-linux-gnu",
    "android-arm64": "aarch64-linux-android",
}

BASE_PLATFORMS = {
    "windows": "windows",
    "linux-x64": "linux",
    "linux-arm64": "linux",
    "android-arm64": "android",
}


def require_platform(platform):
    if platform not in TARGET_TRIPLES:
        raise ValueError(f"未知构建平台：{platform}")
    return platform


def base_platform(platform):
    return BASE_PLATFORMS[require_platform(platform)]


def sdk_library_names(platform):
    data = json.loads(LIBRARY_NAMES_PATH.read_text(encoding="utf-8"))
    spec = data["platforms"][base_platform(platform)]
    return [spec["prefix"] + library["stem"] + spec["extension"]
            for library in data["libraries"].values()]


def target_triple(platform):
    return TARGET_TRIPLES[require_platform(platform)]


def output_subdir(platform):
    require_platform(platform)
    if platform == "windows":
        return "release"  # Windows 构建不带 --target，产物直接落在 target/release
    return f"{target_triple(platform)}/release"
