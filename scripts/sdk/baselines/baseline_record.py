"""基线记录的平台解析：平台键、记录文件定位与平台校验；纯函数，不做测量。"""
import json
import math
import platform as _platform
from pathlib import Path

from library_names import platform_key as system_platform_key

UNRECORDED_EXIT_CODE = 3

# 播种五轮逐轮「本轮比值／记录比值−1」实测（播种运行 52176597823 原始值）：Windows
# 1440p 0%～+8.1%、2160p −0.2%～+8.0%；Linux x64 −4.5%～0%、−8.4%～+1.0%；ARM64
# −7.1%～+3.5%、−7.4%～+0.4%。25% 约为最大正向离散的三倍，覆盖机型差异、拦 SDK
# 相对回退；局限：两臂同超绝对容差时，25% 以内的 SDK 相对回退拦不住。
PAIRED_RATIO_TOLERANCE_PCT = 25.0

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


_STATUS_KEYS = frozenset({"within", "slower", "faster"})


def paired_decode_timing(sdk_obs, cv_obs, sdk_ref, cv_ref, sdk_status, cv_status,
                         ratio_tolerance_pct=PAIRED_RATIO_TOLERANCE_PCT):
    """CI 共享检查机路径的配对判定：绝对状态由调用方按每格容差与下限用
    decode_timing 算出后传入（与逐门表同一把尺），本函数只补比值腿——
    同机同跑两臂，机型快慢对比值无影响；只有比值腿用 ratio_tolerance_pct。"""
    values = (sdk_obs, cv_obs, sdk_ref, cv_ref)
    if (not all(math.isfinite(v) for v in values) or min(values) <= 0
            or not math.isfinite(ratio_tolerance_pct) or ratio_tolerance_pct < 0
            or sdk_status not in _STATUS_KEYS or cv_status not in _STATUS_KEYS):
        raise ValueError("invalid paired decode timing or tolerance")
    if sdk_status != "slower":
        return "within"
    if (cv_status == "slower"
            and sdk_obs / cv_obs <= sdk_ref / cv_ref * (1 + ratio_tolerance_pct / 100.0)):
        return "env-slower"
    return "slower"
