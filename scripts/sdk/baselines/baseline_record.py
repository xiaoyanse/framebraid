"""基线记录的平台解析：平台键、记录文件定位与平台校验；纯函数，不做测量。"""
import json
import math
import platform as _platform
from pathlib import Path

from library_names import platform_key as system_platform_key

UNRECORDED_EXIT_CODE = 3

_ARCH_KEYS = {"amd64": "x64", "x86_64": "x64", "arm64": "arm64", "aarch64": "arm64"}


def platform_key(system=None, machine=None):
    machine = (machine if machine is not None else _platform.machine()).lower()
    return f"{system_platform_key(system)}-{_ARCH_KEYS.get(machine, machine)}"


def resolve(baseline, key):
    baseline = Path(baseline)
    if key == "windows-x64":
        return baseline
    sibling = baseline.with_name(f"{baseline.stem}.{key}{baseline.suffix}")
    return sibling if sibling.exists() else None


def load(path, key):
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    recorded = data.get("platform", "windows-x64")
    if recorded != key:
        raise ValueError(f"基线文件的平台不符: 记录 {recorded} != 当前平台 {key}")
    return data


def decode_timing(observed, reference, tolerance_pct=25.0, abs_floor_ms=2.0):
    """Latency is lower-is-better. Flag large gains for review without failing."""
    if (not all(math.isfinite(v) for v in (observed, reference, tolerance_pct, abs_floor_ms))
            or min(observed, reference) <= 0 or min(tolerance_pct, abs_floor_ms) < 0):
        raise ValueError("invalid decode timing or tolerance")
    limit = max(reference * tolerance_pct / 100.0, abs_floor_ms)
    if observed > reference + limit:
        return "slower"
    if observed < reference - limit:
        return "faster"
    return "within"
