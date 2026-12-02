"""两个 SDK 动态库文件名的取值助手；数据单源是 bindings/library-names.json。"""
import json
import os
import sys
from pathlib import Path

_DATA_PATH = Path(__file__).resolve().parents[1] / "library-names.json"

_SYS_PLATFORM_KEYS = {"win32": "windows", "linux": "linux"}


def _data():
    return json.loads(_DATA_PATH.read_text(encoding="utf-8"))


def platform_key(platform=None):
    """sys.platform 名映射到 JSON 平台键；显式传入允许直接用 JSON 平台键。"""
    resolved = sys.platform if platform is None else platform
    key = _SYS_PLATFORM_KEYS.get(resolved, resolved)
    if key not in _data()["platforms"]:
        raise ValueError("unknown library platform: %r" % (resolved,))
    return key


def library_name(key, platform=None):
    """按库键与平台键返回完整文件名（前缀 + 词干 + 扩展）。"""
    libraries = _data()["libraries"]
    if key not in libraries:
        raise KeyError(key)
    platform_entry = _data()["platforms"][platform_key(platform)]
    library = libraries[key]
    return platform_entry["prefix"] + library["stem"] + platform_entry["extension"]


def library_path(dll_dir, key, platform=None):
    return Path(dll_dir) / library_name(key, platform)


class _NoDirectoryHandle:
    """非 Windows 上无需登记搜索目录；保留与 Windows 相同的关闭接口。"""
    def close(self) -> None:
        return None


def add_dll_directory(path) -> object:
    """Windows 上登记动态库搜索目录并返回带 close 的句柄；其余平台返回空操作句柄。"""
    if sys.platform == "win32":
        return os.add_dll_directory(str(path))
    return _NoDirectoryHandle()
