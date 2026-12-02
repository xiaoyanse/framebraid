"""宿主平台助手：取与 SDK 单调时钟同基的整数毫秒，检测本进程是否已装载 SDK 动态库，按平台给出初始化特性位；不加载任何 SDK 动态库。"""
import ctypes
import platform
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "sdk/bindings/python"))
from library_names import library_name

# 共享帧只在 Windows x64 有实现；其余平台请求该特性位时，初始化按合同返回不支持码。
SHARED_FRAMES_IMPLEMENTED = sys.platform == "win32" and platform.machine().lower() in {"amd64", "x86_64"}


def init_feature_flags(a, shared=False):
    """初始化特性位：平台有实现且调用方要共享帧时才请求，否则为 0。"""
    return a.AM_INIT_SHARED_FRAMES if shared and SHARED_FRAMES_IMPLEMENTED else 0


def sdk_clock_ms():
    if sys.platform == "win32":
        kernel = ctypes.WinDLL("kernel32")
        for name in ["QueryPerformanceCounter", "QueryPerformanceFrequency"]:
            fn = getattr(kernel, name)
            fn.argtypes, fn.restype = [ctypes.POINTER(ctypes.c_int64)], ctypes.c_int
        counter, frequency = ctypes.c_int64(), ctypes.c_int64()
        assert kernel.QueryPerformanceCounter(ctypes.byref(counter)) and kernel.QueryPerformanceFrequency(ctypes.byref(frequency))
        return counter.value * 1000 // frequency.value
    if sys.platform.startswith("linux"):
        return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1_000_000
    raise RuntimeError("SDK monotonic clock unavailable on %r" % (sys.platform,))


def module_loaded(key):
    name = library_name(key)
    if sys.platform == "win32":
        kernel = ctypes.WinDLL("kernel32")
        kernel.GetModuleHandleW.argtypes = [ctypes.c_wchar_p]
        kernel.GetModuleHandleW.restype = ctypes.c_void_p
        return bool(kernel.GetModuleHandleW(name))
    if sys.platform.startswith("linux"):
        suffix = "/" + name
        with open("/proc/self/maps", encoding="utf-8", errors="replace") as maps:
            return any(line.rstrip().endswith(suffix) for line in maps)
    raise RuntimeError("SDK module check unavailable on %r" % (sys.platform,))
