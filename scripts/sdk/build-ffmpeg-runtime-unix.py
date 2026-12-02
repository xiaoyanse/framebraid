"""Linux/安卓主机构建 FFmpeg 解码档共享运行库；源码常量复用 Windows 脚本，构建记录与其同形。"""
import argparse
import ctypes
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tarfile

LIBRARIES = {"avutil": 61, "swresample": 7, "swscale": 10, "avcodec": 63, "avformat": 63}
TARGETS = ("linux-x64", "linux-arm64", "android-arm64")
LINUX_ALLOWED_IMPORTS = ("libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1")
ANDROID_ALLOWED_IMPORTS = ("libc.so", "libm.so", "libdl.so", "liblog.so")
EXPECTED_LICENSE = "LGPL version 2.1 or later"
CONFIG_TOKENS = ("#define CONFIG_GPL 0", "#define CONFIG_NONFREE 0",
                 "#define CONFIG_VERSION3 0", "#define HAVE_PTHREADS 1")
EXPECTED_MACHINES = {"linux-x64": "Advanced Micro Devices X86-64",
                     "linux-arm64": "AArch64", "android-arm64": "AArch64"}


def load_reference():
    spec = importlib.util.spec_from_file_location(
        "ffmpeg_builder_windows", Path(__file__).with_name("build-ffmpeg-runtime.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha256_stream(handle):
    hasher = hashlib.sha256()
    for chunk in iter(lambda: handle.read(1048576), b""):
        hasher.update(chunk)
    return hasher.hexdigest()


def digest(path):
    with Path(path).open("rb") as handle:
        return sha256_stream(handle)


def base_configure_args(prefix):
    return [
        "--enable-shared", "--disable-static", "--disable-autodetect",
        "--disable-gpl", "--disable-nonfree", "--disable-version3",
        "--disable-programs", "--disable-doc", "--disable-avdevice",
        "--disable-avfilter", "--disable-debug", "--enable-pthreads",
        "--disable-everything", "--enable-avcodec", "--enable-avformat",
        "--enable-avutil", "--enable-swscale", "--enable-swresample", "--enable-network",
        "--enable-decoder=h264,hevc,mjpeg", "--enable-parser=h264,hevc,mjpeg",
        "--enable-demuxer=h264,hevc,mjpeg,rtsp,rtp,sdp,mov,matroska,mpegts",
        "--enable-protocol=file,tcp,udp,rtp,http",
        "--enable-bsf=h264_mp4toannexb,hevc_mp4toannexb,extract_extradata,filter_units",
        "--prefix=" + prefix,
    ]


def target_configure_args(target, prefix, tools=None, disable_x86asm=False):
    options = base_configure_args(prefix)
    if target == "linux-x64" and disable_x86asm:
        options.append("--disable-x86asm")
    if target == "android-arm64":
        options += ["--enable-cross-compile", "--target-os=android", "--arch=aarch64",
                    "--cc=" + str(tools["cc"]), "--cxx=" + str(tools["cxx"]),
                    "--ar=" + str(tools["ar"]), "--nm=" + str(tools["nm"]),
                    "--ranlib=" + str(tools["ranlib"]), "--strip=" + str(tools["strip"]),
                    "--pkg-config=false"]
    return options


def unexpected_imports(target, names, sonames=()):
    allowed = ANDROID_ALLOWED_IMPORTS if target == "android-arm64" else LINUX_ALLOWED_IMPORTS
    return [name for name in names if name not in allowed and name not in sonames
            and not (target != "android-arm64" and name.startswith("ld-linux-"))]


def parse_needed(readelf_output):
    names = []
    for line in readelf_output.splitlines():
        if "(NEEDED)" in line:
            match = re.search(r"\[(.+)\]", line)
            if match:
                names.append(match.group(1))
    return names


def readelf_machine(readelf_output):
    for line in readelf_output.splitlines():
        if line.lstrip().startswith("Machine:"):
            return line.split(":", 1)[1].strip()
    raise ValueError("readelf -h 输出缺少 Machine 字段")


def missing_config_tokens(config_text):
    return [token for token in CONFIG_TOKENS if token not in config_text]


def config_macro_string(config_text, macro):
    match = re.search('#define %s "(.*)"' % macro, config_text)
    if not match:
        raise ValueError("config.h 缺少宏：" + macro)
    return match.group(1)


def version_from_macros(config_text, library):
    prefix = "LIB" + library.upper() + "_VERSION_"
    values = {}
    for suffix in ("MAJOR", "MINOR", "MICRO"):
        match = re.search(r"#define %s%s\s+(\d+)" % (prefix, suffix), config_text)
        if not match:
            raise ValueError("版本宏缺失：" + prefix + suffix)
        values[suffix] = int(match.group(1))
    return values["MAJOR"] << 16 | values["MINOR"] << 8 | values["MICRO"]


def properties_value(text, key):
    for line in text.splitlines():
        name, separator, value = line.partition("=")
        if separator and name.strip() == key:
            return value.strip()
    raise ValueError("属性缺失：" + key)


def check_version(library, version_int):
    if version_int >> 16 != LIBRARIES[library]:
        raise ValueError(f"{library} 主版本不符：期望 {LIBRARIES[library]}，实际 {version_int >> 16}")


def command_output(description, command):
    completed = subprocess.run([str(item) for item in command], capture_output=True, text=True)
    if completed.returncode != 0:
        raise ValueError(f"{description}失败（退出码 {completed.returncode}）：{completed.stderr.strip()}")
    return completed.stdout


def run_step(description, command, log_path, cwd, env=None):
    with Path(log_path).open("wb") as log:
        completed = subprocess.run([str(item) for item in command], stdout=log,
                                   stderr=subprocess.STDOUT, cwd=str(cwd), env=env)
    if completed.returncode != 0:
        raise ValueError(f"{description}失败（退出码 {completed.returncode}），日志：{log_path}")


def extract_source(archive, source_root, resume, top_dir):
    source_root.mkdir(parents=True, exist_ok=True)
    dest = source_root.resolve()
    source_dir = source_root / top_dir
    with tarfile.open(archive) as package:
        if resume and source_dir.is_dir():
            for member in package:
                if member.isfile():
                    actual = (dest / member.name).resolve()
                    if not actual.is_relative_to(dest):
                        raise ValueError("源码成员越界：" + member.name)
                    if not actual.is_file():
                        raise ValueError("续建源码缺失文件：" + member.name)
                    if digest(actual) != sha256_stream(package.extractfile(member)):
                        raise ValueError("续建源码已变化：" + member.name)
            return source_dir
        members = package.getmembers()
        for member in members:
            if not (member.isfile() or member.isdir()):
                raise ValueError("源码归档含非常规成员：" + member.name)
            if not (dest / member.name).resolve().is_relative_to(dest):
                raise ValueError("源码成员越界：" + member.name)
        try:
            package.extractall(source_root, members=members, filter="data")
        except TypeError:
            package.extractall(source_root, members=members)
    if not (source_dir / "configure").is_file():
        raise ValueError("源码根目录不符合冻结归档")
    return source_dir


def write_android_wrappers(tools_dir, clang, clangxx, sysroot, api):
    tools_dir.mkdir(parents=True, exist_ok=True)
    template = '#!/bin/sh\nexec "%s" --target=aarch64-linux-android%d --sysroot "%s" "$@"\n'
    wrappers = {}
    for name, compiler in (("cc", clang), ("cxx", clangxx)):
        path = tools_dir / name
        path.write_text(template % (compiler, api, sysroot), encoding="utf-8")
        path.chmod(0o755)
        wrappers[name] = path
    return wrappers


def android_tools(ndk_root, api, tools_dir):
    prebuilt = ndk_root / "toolchains/llvm/prebuilt/linux-x86_64"
    clang = prebuilt / "bin/clang"
    clangxx = prebuilt / "bin/clang++"
    sysroot = prebuilt / "sysroot"
    properties = ndk_root / "source.properties"
    for path in (clang, sysroot, properties):
        if not path.exists():
            raise ValueError("NDK 目录缺少 " + str(path))
    revision = properties_value(properties.read_text(encoding="utf-8"), "Pkg.Revision")
    wrappers = write_android_wrappers(tools_dir, clang, clangxx, sysroot, api)
    tools = {"cc": wrappers["cc"], "cxx": wrappers["cxx"],
             "ar": prebuilt / "bin/llvm-ar", "nm": prebuilt / "bin/llvm-nm",
             "ranlib": prebuilt / "bin/llvm-ranlib", "strip": prebuilt / "bin/llvm-strip",
             "readelf": prebuilt / "bin/llvm-readelf"}
    return tools, revision, clang


def runtime_file_name(target, install_lib, library):
    if target == "android-arm64":
        candidate = install_lib / f"lib{library}.so"
        if candidate.is_symlink() or not candidate.is_file():
            raise ValueError(f"安卓运行库不符合命名：lib{library}.so")
        return candidate
    matches = [path for path in sorted(install_lib.glob(f"lib{library}.so.*"))
               if not path.is_symlink()]
    if len(matches) != 1:
        raise ValueError(f"{library} 带版本运行库数量不符：{len(matches)}")
    return matches[0]


def clear_stale(path):
    if path.is_symlink() or path.is_file():
        path.unlink()
    elif path.exists():
        raise ValueError("runtime 目录含同名子目录：" + path.name)


def stage_runtime(target, install_lib, runtime_dir):
    runtime_dir.mkdir(exist_ok=True)
    real_names = []
    for library in LIBRARIES:
        path = runtime_file_name(target, install_lib, library)
        shutil.copy2(path, runtime_dir / path.name)
        real_names.append(path.name)
        if target != "android-arm64":
            major = LIBRARIES[library]
            clear_stale(runtime_dir / f"lib{library}.so.{major}")
            os.symlink(path.name, runtime_dir / f"lib{library}.so.{major}")
            clear_stale(runtime_dir / f"lib{library}.so")
            os.symlink(f"lib{library}.so.{major}", runtime_dir / f"lib{library}.so")
    expected = sorted(real_names)
    if target != "android-arm64":
        for library in LIBRARIES:
            expected += [f"lib{library}.so.{LIBRARIES[library]}", f"lib{library}.so"]
    actual = sorted(path.name for path in runtime_dir.iterdir())
    if actual != sorted(expected):
        raise ValueError("runtime 目录内容与预期不符：" + "、".join(actual))


def load_native_library(path, library):
    loaded = ctypes.CDLL(str(path))
    version = getattr(loaded, library + "_version")
    version.restype = ctypes.c_uint
    version_int = version()
    check_version(library, version_int)
    configuration = getattr(loaded, library + "_configuration")
    configuration.restype = ctypes.c_char_p
    license_fn = getattr(loaded, library + "_license")
    license_fn.restype = ctypes.c_char_p
    return version_int, license_fn().decode(), configuration().decode()


def build(args):
    os.environ["LC_ALL"] = "C"
    if args.target is None or args.source_archive is None or args.output_root is None:
        raise ValueError("缺少 --target / --source-archive / --output-root 之一")
    if not 1 <= args.jobs <= 32:
        raise ValueError("jobs 范围 1～32")
    target = args.target
    machine = platform.machine()
    required_machine = {"linux-x64": "x86_64", "linux-arm64": "aarch64"}.get(target)
    if required_machine and machine != required_machine:
        raise ValueError(f"{target} 只支持 {required_machine} 主机原生构建，不支持交叉")
    if target == "linux-x64" and not args.disable_x86asm and not (shutil.which("nasm") or shutil.which("yasm")):
        raise ValueError("x86 汇编需要 PATH 上有 nasm 或 yasm，或改用 --disable-x86asm")
    reference = load_reference()
    archive = args.source_archive.resolve(strict=True)
    if digest(archive) != reference.SOURCE_SHA256:
        raise ValueError("FFmpeg 源码归档 SHA-256 不匹配；禁止混配版本")
    root = args.output_root.resolve()
    repo_root = Path(__file__).resolve().parents[2]
    if root == archive.parent or root == repo_root:
        raise ValueError("输出必须使用专属构建目录")
    root.mkdir(parents=True, exist_ok=True)
    revision = None
    compiler_command = ["gcc", "--version"]
    readelf_command = ["readelf"]
    tools = None
    if target == "android-arm64":
        if args.ndk is None:
            raise ValueError("android-arm64 必须提供 --ndk")
        tools, revision, clang = android_tools(args.ndk.resolve(), args.api, root / "tools")
        readelf_command = [tools["readelf"]]
        compiler_command = [clang, "--version"]
    elif shutil.which("readelf") is None:
        raise ValueError("缺少 readelf")
    source_dir = extract_source(archive, root / "source", args.resume,
                                "FFmpeg-" + reference.SOURCE_COMMIT)
    build_dir = root / "build"
    build_dir.mkdir(exist_ok=True)
    prefix = str(root / "install")
    options = target_configure_args(target, prefix, tools=tools,
                                    disable_x86asm=args.disable_x86asm)
    options_file = root / "configure.args.json"
    if args.resume and options_file.is_file() and json.loads(options_file.read_text(encoding="utf-8")) != options:
        raise ValueError("不允许复用不同 configure 参数的构建目录")
    resume = args.resume and (build_dir / "config.h").is_file() and options_file.is_file()
    options_file.write_text(json.dumps(options, indent=2) + "\n", encoding="utf-8")
    if not resume:
        run_step("configure", [source_dir / "configure"] + options,
                 root / "configure.log", build_dir)
    run_step("编译", ["make", "-j", str(args.jobs)], root / "build.log", build_dir)
    run_step("安装", ["make", "install"], root / "install.log", build_dir)
    config_text = (build_dir / "config.h").read_text(encoding="utf-8")
    if missing_tokens := missing_config_tokens(config_text):
        raise ValueError("构建策略未生效：" + "、".join(missing_tokens))
    license_line = config_macro_string(config_text, "FFMPEG_LICENSE")
    if license_line != EXPECTED_LICENSE:
        raise ValueError(f"许可不符：期望 {EXPECTED_LICENSE}，实际 {license_line}")
    configuration_string = config_macro_string(config_text, "FFMPEG_CONFIGURATION")
    install_lib = root / "install/lib"
    runtime_dir = root / "runtime"
    stage_runtime(target, install_lib, runtime_dir)
    sonames = {f"lib{library}.so" if target == "android-arm64"
               else f"lib{library}.so.{LIBRARIES[library]}" for library in LIBRARIES}
    binaries = []
    for library in LIBRARIES:
        path = runtime_file_name(target, install_lib, library)
        machine_value = readelf_machine(command_output("readelf -h", readelf_command + ["-h", path]))
        if machine_value != EXPECTED_MACHINES[target]:
            raise ValueError(f"{library} 目标架构不符：期望 {EXPECTED_MACHINES[target]}，实际 {machine_value}")
        imports = parse_needed(command_output("readelf -d", readelf_command + ["-d", path]))
        unexpected = unexpected_imports(target, imports, sonames)
        if unexpected:
            raise ValueError("存在意外的编译器运行库动态依赖：" + "、".join(unexpected))
        binaries.append({"group": "ffmpeg", "file": path.name, "sha256": digest(path),
                         "bytes": path.stat().st_size, "directImports": imports})
    versions, licenses, library_configurations = {}, {}, {}
    if target == "android-arm64":
        include_root = root / "install/include"
        headers = "".join(path.read_text(encoding="utf-8")
                          for library in LIBRARIES
                          for path in sorted((include_root / ("lib" + library)).glob("*.h")))
        versions = {library: version_from_macros(headers, library) for library in LIBRARIES}
        for library in LIBRARIES:
            check_version(library, versions[library])
        licenses = {library: license_line for library in LIBRARIES}
        library_configurations = {library: configuration_string for library in LIBRARIES}
    else:
        for library in LIBRARIES:
            versions[library], licenses[library], library_configurations[library] = load_native_library(
                runtime_file_name(target, install_lib, library), library)
    for name in ("COPYING.LGPLv2.1", "LICENSE.md"):
        shutil.copy2(source_dir / name, root / name)
    shutil.copy2(build_dir / "config.h", root / "config.h")
    compiler_line = command_output("编译器版本查询", compiler_command).splitlines()[0]
    toolchain = {"ndk": revision, "clang": compiler_line} if revision else {"gcc": compiler_line}
    record = {"schemaVersion": 1, "profile": "ffmpeg-sdk-decode-" + target, "target": target,
              "sourceCommit": reference.SOURCE_COMMIT, "sourceSha256": reference.SOURCE_SHA256,
              "sourceArchive": str(archive), "configure": options, "sourceModified": False,
              "license": "LGPL-2.1-or-later", "externalMediaLibraries": [],
              "threadBackend": "pthreads", "compiler": compiler_line, "toolchain": toolchain,
              "versions": versions, "actualConfigurations": configuration_string,
              "binaries": binaries, "decoderHardwareConfigs": {},
              "libraryLicenses": licenses, "libraryConfigurations": library_configurations,
              "scope": "H264/HEVC/MJPEG 传输与软解；无程序、无传输层加密、无硬件解码",
              "buildHost": {"machine": machine, "system": platform.system(),
                            "pythonVersion": platform.python_version()}}
    if target == "linux-x64":
        record["x86Assembly"] = not args.disable_x86asm
    record_path = root / "build-record.json"
    record_path.write_text(json.dumps(record, indent=2, ensure_ascii=False) + "\n",
                           encoding="utf-8")
    print(json.dumps({"runtime": str(runtime_dir), "record": str(record_path)}), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", choices=TARGETS)
    parser.add_argument("--source-archive", type=Path)
    parser.add_argument("--output-root", type=Path)
    parser.add_argument("--ndk", type=Path)
    parser.add_argument("--api", type=int, default=30)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--disable-x86asm", action="store_true")
    parser.add_argument("--resume", action="store_true", help="仅复用相同 configure 参数且源码未改的本次构建目录")
    args = parser.parse_args()
    try:
        if not sys.platform.startswith("linux"):
            raise ValueError("本脚本只支持在 Linux 主机运行；Windows 请使用 build-ffmpeg-runtime.py")
        build(args)
    except (ValueError, OSError) as error:
        print("错误：" + str(error), file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
