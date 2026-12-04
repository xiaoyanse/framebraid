"""Linux/安卓主机构建 FFmpeg decode/encode/tls 三档共享运行库；配方与断言单源在 ffmpeg_unix_profiles，TLS 链构建在 ffmpeg_tls_chain。"""
import argparse
import ctypes
import importlib.util
import json
import os
from pathlib import Path
import platform
import shlex
import shutil
import sys

import ffmpeg_android_tls as android_tls
import ffmpeg_unix_build_steps as steps
import ffmpeg_tls_chain as tls_chain
import ffmpeg_unix_profiles as profiles

TARGETS = ("linux-x64", "linux-arm64", "android-arm64")


def load_reference():
    spec = importlib.util.spec_from_file_location(
        "ffmpeg_builder_windows", Path(__file__).with_name("build-ffmpeg-runtime.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def target_configure_args(target, profile, prefix, tools=None, disable_x86asm=False,
                          android_pkg_config=None):
    options = profiles.profile_configure_args(profile, prefix)
    if target == "linux-x64" and disable_x86asm:
        options.append("--disable-x86asm")
    if target == "android-arm64":
        pkg_config_flag = "--pkg-config=" + (android_pkg_config or "false")
        options += ["--enable-cross-compile", "--target-os=android", "--arch=aarch64",
                    "--cc=" + str(tools["cc"]), "--cxx=" + str(tools["cxx"]),
                    "--ar=" + str(tools["ar"]), "--nm=" + str(tools["nm"]),
                    "--ranlib=" + str(tools["ranlib"]), "--strip=" + str(tools["strip"]),
                    pkg_config_flag]
    return options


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
    revision = profiles.properties_value(properties.read_text(encoding="utf-8"), "Pkg.Revision")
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


def stage_runtime(target, install_lib, runtime_dir, extra_names=()):
    runtime_dir.mkdir(exist_ok=True)
    real_names = []
    for library in profiles.LIBRARIES:
        path = runtime_file_name(target, install_lib, library)
        shutil.copy2(path, runtime_dir / path.name)
        real_names.append(path.name)
        if target != "android-arm64":
            major = profiles.LIBRARIES[library]
            clear_stale(runtime_dir / f"lib{library}.so.{major}")
            os.symlink(path.name, runtime_dir / f"lib{library}.so.{major}")
            clear_stale(runtime_dir / f"lib{library}.so")
            os.symlink(f"lib{library}.so.{major}", runtime_dir / f"lib{library}.so")
    expected = sorted(real_names)
    if target != "android-arm64":
        for library in profiles.LIBRARIES:
            expected += [f"lib{library}.so.{profiles.LIBRARIES[library]}", f"lib{library}.so"]
    expected += list(extra_names)
    actual = sorted(path.name for path in runtime_dir.iterdir())
    if actual != sorted(expected):
        raise ValueError("runtime 目录内容与预期不符：" + "、".join(actual))


def load_native_library(path, library):
    loaded = ctypes.CDLL(str(path))
    version = getattr(loaded, library + "_version")
    version.restype = ctypes.c_uint
    version_int = version()
    profiles.check_version(library, version_int)
    configuration = getattr(loaded, library + "_configuration")
    configuration.restype = ctypes.c_char_p
    license_fn = getattr(loaded, library + "_license")
    license_fn.restype = ctypes.c_char_p
    return version_int, license_fn().decode(), configuration().decode()


def build_x264(args, root, tools):
    archive = args.x264_archive.resolve(strict=True)
    if steps.digest(archive) != profiles.X264_SHA256:
        raise ValueError("x264 源码归档 SHA-256 不匹配；禁止混配版本")
    source_dir = steps.extract_source(archive, root / "x264-source", args.resume,
                                "x264-" + profiles.X264_COMMIT)
    prefix = str(root / "x264-install")
    build_dir = root / "x264-build"
    build_dir.mkdir(exist_ok=True)
    android = args.target == "android-arm64"
    env = dict(os.environ, **(profiles.x264_cross_env(tools) if android else {}))
    options = profiles.x264_configure_args(prefix, android=android)
    for description, log_name, command in (
            ("x264 configure", "x264-configure.log", [source_dir / "configure"] + options),
            ("x264 编译", "x264-build.log", ["make", "-j", str(args.jobs)]),
            ("x264 安装", "x264-install.log", ["make", "install"])):
        steps.run_step(description, command, root / log_name, build_dir, env=env)
    return prefix, source_dir


def smoke_runtime(target, runtime_dir, profile):
    if target == "android-arm64":
        return
    os.environ.pop("LD_LIBRARY_PATH", None)
    handles = []
    for library in profiles.LIBRARIES:
        handle = ctypes.CDLL(str(runtime_file_name(target, runtime_dir, library)))
        version = getattr(handle, library + "_version")
        version.restype = ctypes.c_uint
        profiles.check_version(library, version())
        handles.append(handle)
    if profile == "encode":
        order = list(profiles.LIBRARIES)
        for group, function_name, arguments in profiles.smoke_probes():
            function = getattr(handles[order.index(group)], function_name)
            function.restype = ctypes.c_void_p
            encoded = tuple(item.encode() if isinstance(item, str) else item for item in arguments)
            if not function(*encoded):
                raise ValueError(f"encode 冒烟失败：{function_name}{arguments} 为空")


def build(args):
    os.environ["LC_ALL"] = "C"
    if args.target is None or args.source_archive is None or args.output_root is None:
        raise ValueError("缺少 --target / --source-archive / --output-root 之一")
    profiles.check_x264_arg(args.profile, args.x264_archive)
    profiles.check_tls_archive_arg(args.profile, args.tls_archives)
    experimental = args.experimental_android_tls
    if experimental:
        if (args.profile, args.target) != ("tls", "android-arm64"):
            raise ValueError("--experimental-android-tls 只用于 tls 档 android-arm64")
        if args.ndk_archive is None or args.ndk is not None or args.api != android_tls.API or args.resume:
            raise ValueError("Android 实验配方需要 --ndk-archive、API 30 和干净输出，不接受 --ndk 或 --resume")
    else:
        profiles.check_tls_target(args.profile, args.target)
        if args.ndk_archive is not None:
            raise ValueError("--ndk-archive 只用于 --experimental-android-tls")
    profiles.check_tls_x86asm(args.profile, args.disable_x86asm)
    if not 1 <= args.jobs <= 32:
        raise ValueError("jobs 范围 1～32")
    target = args.target
    machine = platform.machine()
    if experimental and machine != "x86_64":
        raise ValueError("Android 实验配方需要 Linux x86_64 主机")
    required_machine = {"linux-x64": "x86_64", "linux-arm64": "aarch64"}.get(target)
    if required_machine and machine != required_machine:
        raise ValueError(f"{target} 只支持 {required_machine} 主机原生构建，不支持交叉")
    if target == "linux-x64" and not args.disable_x86asm and not (shutil.which("nasm") or shutil.which("yasm")):
        hint = "" if args.profile == "tls" else "，或改用 --disable-x86asm"
        raise ValueError("x86 汇编需要 PATH 上有 nasm 或 yasm" + hint)
    reference = load_reference()
    archive = args.source_archive.resolve(strict=True)
    if steps.digest(archive) != reference.SOURCE_SHA256:
        raise ValueError("FFmpeg 源码归档 SHA-256 不匹配；禁止混配版本")
    root = args.output_root.resolve()
    repo_root = Path(__file__).resolve().parents[2]
    if root == archive.parent or root == repo_root:
        raise ValueError("输出必须使用专属构建目录")
    if experimental and root.exists() and (not root.is_dir() or any(root.iterdir())):
        raise ValueError("Android 实验配方要求空的专属构建目录")
    root.mkdir(parents=True, exist_ok=True)
    ledger = root / "commands.jsonl" if experimental else None
    revision = None
    compiler_command = ["gcc", "--version"]
    readelf_command = ["readelf"]
    tools = x264_prefix = x264_source_dir = extra_options = configure_env = None
    chain_info = None
    if target == "android-arm64":
        if experimental:
            ndk = android_tls.unpack_ndk(args.ndk_archive.resolve(strict=True), root, ledger)
        elif args.ndk is None:
            raise ValueError("android-arm64 必须提供 --ndk")
        else:
            ndk = args.ndk.resolve()
        tools, revision, clang = android_tools(ndk, args.api, root / "tools")
        if experimental and revision != android_tls.NDK_REVISION:
            raise ValueError("NDK 归档的 Pkg.Revision 与实验配方不符")
        readelf_command = [tools["readelf"]]
        compiler_command = [clang, "--version"]
    elif shutil.which("readelf") is None:
        raise ValueError("缺少 readelf")
    if experimental:
        tls_prefix = root / "tls-install"
        configure_env = android_tls.target_environment(tls_prefix, tools)
        chain_info = tls_chain.build_tls_chain(args.tls_archives.resolve(strict=True), root,
                                               args.jobs, android_env=configure_env, ledger=ledger)
        android_tls.relink_gnutls(root, tools, tls_prefix, configure_env, ledger)
    elif args.profile == "tls":
        chain_info = tls_chain.build_tls_chain(args.tls_archives.resolve(strict=True),
                                               root, args.jobs)
        tls_prefix = Path(chain_info["prefix"])
        configure_env = dict(os.environ, PKG_CONFIG_PATH=str(tls_prefix / "lib" / "pkgconfig"))
        if chain_info["gmpRoute"] == "source":
            configure_env = tls_chain.native_source_gmp_environment(tls_prefix, configure_env)
            staged_library = shlex.quote(str(tls_prefix / "lib"))
            extra_options = [f"--extra-ldflags=-Wl,-rpath-link,{staged_library}"]
    source_dir = steps.extract_source(archive, root / "source", args.resume,
                                "FFmpeg-" + reference.SOURCE_COMMIT)
    build_dir = root / "build"
    build_dir.mkdir(exist_ok=True)
    prefix = str(root / "install")
    android_pkg_config = None
    if experimental or (args.profile == "encode" and target == "android-arm64"):
        android_pkg_config = shutil.which("pkg-config")
        if android_pkg_config is None:
            raise ValueError("此 Android 交叉构建需要宿主 PATH 上有 pkg-config")
    if args.profile == "encode":
        x264_prefix, x264_source_dir = build_x264(args, root, tools)
        extra_options = profiles.x264_link_options(x264_prefix, android=target == "android-arm64")
        configure_env = dict(os.environ, **profiles.x264_pkg_config_env(x264_prefix))
    options = target_configure_args(target, args.profile, prefix, tools=tools,
                                    disable_x86asm=args.disable_x86asm,
                                    android_pkg_config=android_pkg_config) + list(extra_options or ())
    options_file = root / "configure.args.json"
    if args.resume and options_file.is_file() and json.loads(options_file.read_text(encoding="utf-8")) != options:
        raise ValueError("不允许复用不同 configure 参数的构建目录")
    resume = args.resume and (build_dir / "config.h").is_file() and options_file.is_file()
    options_file.write_text(json.dumps(options, indent=2) + "\n", encoding="utf-8")
    if not resume:
        steps.run_step("configure", [source_dir / "configure"] + options,
                       root / "configure.log", build_dir, env=configure_env, ledger=ledger)
    steps.run_step("编译", ["make", "-j", str(args.jobs)], root / "build.log", build_dir, env=configure_env, ledger=ledger)
    steps.run_step("安装", ["make", "install"], root / "install.log", build_dir, env=configure_env, ledger=ledger)
    config_text = (build_dir / "config.h").read_text(encoding="utf-8")
    tokens = profiles.profile_config_tokens(args.profile)
    if missing_tokens := profiles.missing_config_tokens(config_text, tokens):
        raise ValueError("构建策略未生效：" + "、".join(missing_tokens))
    component_tokens = profiles.profile_component_tokens(args.profile)
    if experimental:
        component_tokens += ("#define CONFIG_RTSP_DEMUXER 1",)
    if component_tokens:
        components_path = build_dir / "config_components.h"
        component_text = (components_path.read_text(encoding="utf-8")
                          if components_path.is_file() else None)
        if missing_tokens := profiles.missing_component_tokens(component_text, component_tokens):
            raise ValueError("组件策略未生效：" + "、".join(missing_tokens))
    expected_license = profiles.expected_license(args.profile)
    license_line = profiles.config_macro_string(config_text, "FFMPEG_LICENSE")
    if license_line != expected_license:
        raise ValueError(f"许可不符：期望 {expected_license}，实际 {license_line}")
    configuration_string = profiles.config_macro_string(config_text, "FFMPEG_CONFIGURATION")
    install_lib = root / "install/lib"
    runtime_dir = root / "runtime"
    staged_chain = {}
    if experimental:
        staged_chain = android_tls.stage_chain(tls_prefix, runtime_dir)
        extra_names = list(staged_chain.values())
    elif args.profile == "tls":
        staged_chain = tls_chain.stage_tls_chain(Path(chain_info["prefix"]) / "lib", runtime_dir,
                                                 chain_info["gmpRoute"] == "source")
        extra_names = list(staged_chain.values()) + tls_chain.chain_symlink_names(staged_chain)
    else:
        extra_names = ()
    stage_runtime(target, install_lib, runtime_dir, extra_names=extra_names)
    if args.profile == "tls" and not experimental:
        tls_chain.preload_chain_libraries(runtime_dir, staged_chain)
    smoke_runtime(target, runtime_dir, args.profile)
    sonames = {f"lib{library}.so" if target == "android-arm64"
               else f"lib{library}.so.{profiles.LIBRARIES[library]}" for library in profiles.LIBRARIES}
    if args.profile == "tls" and not experimental:
        sonames |= set(tls_chain.chain_symlink_names(staged_chain))
        sonames.add(f"libgmp.so.{profiles.GMP_SONAME_MAJOR}")
    binaries = []
    ffmpeg_imports = {}
    reject_absolute_paths = args.profile == "tls" and not experimental and chain_info["gmpRoute"] == "source"
    for library in (() if experimental else profiles.LIBRARIES):
        path = runtime_file_name(target, install_lib, library)
        machine_value = profiles.readelf_machine(steps.command_output("readelf -h", readelf_command + ["-h", path]))
        if machine_value != profiles.EXPECTED_MACHINES[target]:
            raise ValueError(f"{library} 目标架构不符：期望 {profiles.EXPECTED_MACHINES[target]}，实际 {machine_value}")
        dynamic = steps.command_output("readelf -d", readelf_command + ["-d", path])
        if reject_absolute_paths and tls_chain.absolute_search_paths(dynamic):
            raise ValueError(f"{library} 含绝对运行库搜索路径")
        imports = profiles.parse_needed(dynamic)
        unexpected = profiles.unexpected_imports(target, imports, sonames)
        if unexpected:
            raise ValueError("存在意外的编译器运行库动态依赖：" + "、".join(unexpected))
        ffmpeg_imports[library] = imports
        binaries.append({"group": "ffmpeg", "file": path.name, "sha256": steps.digest(path),
                         "bytes": path.stat().st_size, "directImports": imports})
    if experimental:
        binaries, probe = android_tls.audit_runtime(root, tools, runtime_dir, staged_chain, ledger)
    elif args.profile == "tls":
        if "libgnutls.so.30" not in ffmpeg_imports["avformat"]:
            raise ValueError("tls 档 avformat 的 NEEDED 缺少 libgnutls.so.30")
        binaries += tls_chain.inspect_chain_binaries(
            target, readelf_command, runtime_dir, staged_chain,
            reject_absolute_paths=reject_absolute_paths)
    versions, licenses, library_configurations = {}, {}, {}
    if target == "android-arm64":
        include_root = root / "install/include"
        headers = "".join(path.read_text(encoding="utf-8")
                          for library in profiles.LIBRARIES
                          for path in sorted((include_root / ("lib" + library)).glob("*.h")))
        versions = {library: profiles.version_from_macros(headers, library)
                    for library in profiles.LIBRARIES}
        for library in profiles.LIBRARIES:
            profiles.check_version(library, versions[library])
        licenses = {library: license_line for library in profiles.LIBRARIES}
        library_configurations = {library: configuration_string for library in profiles.LIBRARIES}
    else:
        for library in profiles.LIBRARIES:
            versions[library], licenses[library], library_configurations[library] = load_native_library(
                runtime_file_name(target, install_lib, library), library)
    if args.profile == "tls" and licenses["avformat"] != expected_license:
        raise ValueError(f"运行时许可不符：期望 {expected_license}，实际 {licenses['avformat']}")
    for source_path, copy_name in profiles.license_copies(args.profile, source_dir, x264_source_dir):
        shutil.copy2(source_path, root / copy_name)
    if args.profile == "tls":
        tls_chain.copy_license_texts(chain_info["sourceDirs"], staged_chain, root)
    shutil.copy2(build_dir / "config.h", root / "config.h")
    shutil.copy2(build_dir / "config_components.h", root / "config_components.h")
    compiler_line = steps.command_output("编译器版本查询", compiler_command).splitlines()[0]
    toolchain = {"ndk": revision, "clang": compiler_line} if revision else {"gcc": compiler_line}
    record = {"schemaVersion": 1, "profile": "ffmpeg-sdk-" + args.profile + "-" + target,
              "target": target,
              "sourceCommit": reference.SOURCE_COMMIT, "sourceSha256": reference.SOURCE_SHA256,
              "sourceArchive": str(archive), "configure": options, "sourceModified": False,
              "license": profiles.license_id(args.profile), "externalMediaLibraries": [],
              "threadBackend": "pthreads", "compiler": compiler_line, "toolchain": toolchain,
              "versions": versions, "actualConfigurations": configuration_string,
              "binaries": binaries, "decoderHardwareConfigs": {},
              "libraryLicenses": licenses, "libraryConfigurations": library_configurations,
              "scope": profiles.scope_text(args.profile),
              "buildHost": {"machine": machine, "system": platform.system(),
                            "pythonVersion": platform.python_version()},
              **(profiles.encode_record_fields() if args.profile == "encode" else {}),
              **(profiles.tls_record_fields(chain_info["gmpRoute"],
                                            chain_info["systemGmpVersion"])
                 if args.profile == "tls" else {})}
    if args.profile == "tls":
        record["tlsChainConfigure"] = chain_info["configure"]
    if experimental:
        record.update(profile="ffmpeg-sdk-tls-android-arm64-experimental",
                      scope="Experimental cross-build only; device runtime pending.",
                      releaseEligible=False, defaultTrustStoreConfigured=False,
                      pendingValidation=["APK/device loading", "trust anchors",
                                         "16 KiB page compatibility", "SDK RTSPS"],
                      linkProbe=probe)
        toolchain.update(api=args.api, archiveSha256=android_tls.NDK_SHA256)
    if target == "linux-x64":
        record["x86Assembly"] = not args.disable_x86asm
    record_path = root / "build-record.json"
    record_path.write_text(json.dumps(record, indent=2, ensure_ascii=False) + "\n",
                           encoding="utf-8")
    print(json.dumps({"runtime": str(runtime_dir), "record": str(record_path)}), flush=True)


def make_parser():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=profiles.PROFILES, default="decode")
    parser.add_argument("--target", choices=TARGETS)
    parser.add_argument("--source-archive", type=Path)
    parser.add_argument("--output-root", type=Path)
    parser.add_argument("--ndk", type=Path)
    parser.add_argument("--ndk-archive", type=Path, help="实验配方的冻结 Linux x86_64 NDK r27c 归档")
    parser.add_argument("--experimental-android-tls", action="store_true",
                        help="仅做 Android TLS 实验交叉构建，设备运行待验")
    parser.add_argument("--api", type=int, default=30)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--disable-x86asm", action="store_true")
    parser.add_argument("--x264-archive", type=Path)
    parser.add_argument("--tls-archives", type=Path)
    parser.add_argument("--resume", action="store_true", help="仅复用相同 configure 参数且源码未改的本次构建目录")
    return parser


def main():
    args = make_parser().parse_args()
    try:
        if not sys.platform.startswith("linux"):
            raise ValueError("本脚本只支持在 Linux 主机运行；Windows 请使用 build-ffmpeg-runtime.py")
        build(args)
    except (ValueError, OSError) as error:
        print("错误：" + str(error), file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
