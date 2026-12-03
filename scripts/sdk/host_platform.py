"""宿主平台助手：取与 SDK 单调时钟同基的整数毫秒，检测本进程是否已装载 SDK 动态库，按平台给出初始化特性位与「共享帧、硬件解码是否有实现」，枚举本进程线程名，在 Linux 上按 /proc 取私有字节与描述符读数并用 dlclose 关闭装载句柄；不加载任何 SDK 动态库。"""
import ctypes
import os
import platform
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "sdk/bindings/python"))
from library_names import library_name

# 共享帧与硬件解码目前都只在 Windows x64 有实现；其余平台请求共享帧特性位时初始化按合同返回不支持码，
# 「优先硬解」直接按软件解码执行。
WINDOWS_X64 = sys.platform == "win32" and platform.machine().lower() in {"amd64", "x86_64"}
SHARED_FRAMES_IMPLEMENTED = WINDOWS_X64
HARDWARE_DECODE_IMPLEMENTED = WINDOWS_X64


def init_feature_flags(a, shared=False):
    """初始化特性位：平台有实现且调用方要共享帧时才请求，否则为 0。"""
    return a.AM_INIT_SHARED_FRAMES if shared and SHARED_FRAMES_IMPLEMENTED else 0


def resolve_csc(path):
    """定位 C# 编译器：给定路径已是存在的文件就原样返回；否则 Windows 返回 None，其它平台从 PATH 找 csc。"""
    import shutil
    if path.is_file():
        return path
    return None if sys.platform == "win32" else shutil.which("csc")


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


def module_map_lines(key=None, name=None):
    """本进程地址空间里文件名主体等于给定库的映射行数；name 直接给装载名（library_names 之外的依赖，如 ONNX Runtime）。"""
    # maps 里的库常带版本后缀（libavcodec.so.63），按「.so 之前的主体」比对才能命中。
    body = (library_name(key) if name is None else name).split(".so")[0]
    matches = 0
    with open("/proc/self/maps", encoding="utf-8", errors="replace") as maps:
        for line in maps:
            fields = line.split(None, 5)
            if len(fields) < 6:
                continue
            if os.path.basename(fields[5].strip()).split(".so")[0] == body:
                matches += 1
    return matches


def module_loaded(key):
    name = library_name(key)
    if sys.platform == "win32":
        kernel = ctypes.WinDLL("kernel32")
        kernel.GetModuleHandleW.argtypes = [ctypes.c_wchar_p]
        kernel.GetModuleHandleW.restype = ctypes.c_void_p
        return bool(kernel.GetModuleHandleW(name))
    if sys.platform.startswith("linux"):
        return module_map_lines(key) > 0
    raise RuntimeError("SDK module check unavailable on %r" % (sys.platform,))


def linux_private_bytes():
    """本进程私有字节（smaps_rollup 的 Private_Clean + Private_Dirty）；读不到就失败，不换口径。"""
    try:
        rollup = Path("/proc/self/smaps_rollup").read_text(encoding="utf-8")
    except OSError as error:
        raise RuntimeError("private bytes reading needs /proc/self/smaps_rollup (Linux): {}".format(error)) from error
    total_kib = 0
    for line in rollup.splitlines():
        label, _, value = line.partition(":")
        if label in ("Private_Clean", "Private_Dirty"):
            total_kib += int(value.split()[0])
    return total_kib * 1024


def linux_descriptor_count():
    """本进程打开的文件描述符数（/proc/self/fd 条目数）。"""
    return len(os.listdir("/proc/self/fd"))


_dlclose = None


def close_library(handle):
    """dlclose 一个装载句柄并返回其返回值；只有 Linux 提供这个卸载口径。"""
    global _dlclose
    if not sys.platform.startswith("linux"):
        raise RuntimeError("native library close is only available on Linux")
    if _dlclose is None:
        libc = ctypes.CDLL(None)
        libc.dlclose.argtypes = [ctypes.c_void_p]
        libc.dlclose.restype = ctypes.c_int
        _dlclose = libc.dlclose
    return _dlclose(handle)


class _ThreadEntry(ctypes.Structure):
    _fields_ = [("size", ctypes.c_uint32), ("usage", ctypes.c_uint32), ("tid", ctypes.c_uint32),
                ("pid", ctypes.c_uint32), ("priority", ctypes.c_int32),
                ("delta", ctypes.c_int32), ("flags", ctypes.c_uint32)]


_thread_kernel = None


def _windows_thread_api():
    global _thread_kernel
    if _thread_kernel is None:
        k = ctypes.WinDLL("kernel32", use_last_error=True)
        for name, args, result in [
            ("CreateToolhelp32Snapshot", [ctypes.c_uint32, ctypes.c_uint32], ctypes.c_void_p),
            ("Thread32First", [ctypes.c_void_p, ctypes.POINTER(_ThreadEntry)], ctypes.c_int),
            ("Thread32Next", [ctypes.c_void_p, ctypes.POINTER(_ThreadEntry)], ctypes.c_int),
            ("OpenThread", [ctypes.c_uint32, ctypes.c_int, ctypes.c_uint32], ctypes.c_void_p),
            ("GetThreadDescription", [ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)], ctypes.c_int32),
            ("CloseHandle", [ctypes.c_void_p], ctypes.c_int),
            ("LocalFree", [ctypes.c_void_p], ctypes.c_void_p),
        ]:
            fn = getattr(k, name)
            fn.argtypes, fn.restype = args, result
        _thread_kernel = k
    return _thread_kernel


def _windows_thread_names():
    k = _windows_thread_api()
    snapshot = k.CreateToolhelp32Snapshot(4, 0)
    assert snapshot != ctypes.c_void_p(-1).value, ctypes.get_last_error()
    names = []
    entry = _ThreadEntry()
    entry.size = ctypes.sizeof(entry)
    try:
        more = k.Thread32First(snapshot, ctypes.byref(entry))
        while more:
            if entry.pid == os.getpid():
                handle = k.OpenThread(0x0800, 0, entry.tid)
                if not handle and ctypes.get_last_error() == 87:
                    # 快照之后线程可能已退出；仅跳过这一明确的不存在错误。
                    more = k.Thread32Next(snapshot, ctypes.byref(entry))
                    continue
                assert handle, (entry.tid, ctypes.get_last_error())
                try:
                    label = ctypes.c_void_p()
                    code = k.GetThreadDescription(handle, ctypes.byref(label))
                    assert code >= 0, (entry.tid, hex(code & 0xffffffff))
                    try:
                        names.append(ctypes.wstring_at(label) if label else "")
                    finally:
                        k.LocalFree(label)
                finally:
                    k.CloseHandle(handle)
            more = k.Thread32Next(snapshot, ctypes.byref(entry))
    finally:
        k.CloseHandle(snapshot)
    return names


def _comm_thread_names(task_dir):
    # 内核只保留线程名前 15 字符，这里同样截断，让伪 /proc 自测与真实内核读数同形；调用方前缀（短于 15 字符）匹配不受影响。
    names = []
    for task in task_dir.iterdir():
        try:
            name = (task / "comm").read_text(encoding="utf-8", errors="replace")
        except OSError:
            # 线程可能在列出之后、读取之前退出。
            continue
        names.append((name[:-1] if name.endswith("\n") else name)[:15])
    return names


def thread_names(proc_root=None):
    """取本进程线程名清单；proc_root 注入伪 /proc 根目录供解析自测，生产调用不传。"""
    if proc_root is not None:
        return _comm_thread_names(Path(proc_root) / "self" / "task")
    if sys.platform == "win32":
        return _windows_thread_names()
    if sys.platform.startswith("linux"):
        return _comm_thread_names(Path("/proc") / "self" / "task")
    raise RuntimeError("thread name listing unavailable on %r" % (sys.platform,))


def ffmpeg_library_name(component, major, platform_key=None):
    """FFmpeg 运行库装载名，与 crates/am-camera/src/media/ffmpeg_names.rs 同表：
    Windows <组件>-<主版本>.dll；Linux lib<组件>.so.<主版本>；安卓 lib<组件>.so（不带主版本）。
    platform_key 缺省按运行平台取；安卓上 sys.platform 仍是 linux，经 getandroidapilevel 区分。"""
    resolved = sys.platform if platform_key is None else platform_key
    key = {"win32": "windows", "linux": "linux"}.get(resolved, resolved)
    if key == "windows":
        return "{}-{}.dll".format(component, major)
    if key == "linux" and platform_key is None and hasattr(sys, "getandroidapilevel"):
        key = "android"
    if key == "android":
        return "lib{}.so".format(component)
    if key == "linux":
        return "lib{}.so.{}".format(component, major)
    raise RuntimeError("FFmpeg runtime file name unavailable on %r" % (resolved,))


def onnxruntime_library_name():
    """ONNX Runtime 运行库装载名，与 crates/vision/src/backend.rs 同表：Windows onnxruntime.dll；其它平台 libonnxruntime.so。"""
    return "onnxruntime.dll" if sys.platform == "win32" else "libonnxruntime.so"
