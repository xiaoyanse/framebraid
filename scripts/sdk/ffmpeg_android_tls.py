"""Android TLS 交叉构建的固定工具链、重链与 ELF 门禁。"""
import os
from pathlib import Path
import re
import shlex
import shutil

import ffmpeg_unix_build_steps as steps
import ffmpeg_unix_profiles as profiles

NDK_REVISION = "27.2.12479018"
NDK_SHA256 = "59c2f6dc96743b5daf5d1626684640b20a6bd2b1d85b13156b90333741bad5cc"
API = 30
CHAIN = ("libgmp", *profiles.TLS_CHAIN_LIBRARIES)


def unpack_ndk(archive, root, ledger):
    if steps.digest(archive) != NDK_SHA256:
        raise ValueError("Android 实验配方要求冻结的 Linux x86_64 NDK r27c 归档 SHA-256")
    steps.run_step("NDK 解包", ["unzip", "-q", archive, "-d", root / "ndk"],
                   root / "ndk-extract.log", root, ledger=ledger)
    return root / "ndk/android-ndk-r27c"


def target_environment(prefix, tools):
    excluded = {"CPP", "CFLAGS", "CXXFLAGS", "LIBS", "AS", "LD", "CONFIG_SITE",
                "CPATH", "C_INCLUDE_PATH", "CPLUS_INCLUDE_PATH", "LIBRARY_PATH",
                "PKG_CONFIG", "PKG_CONFIG_PATH", "PKG_CONFIG_SYSROOT_DIR", "MAKEFLAGS", "MFLAGS"}
    env = {key: value for key, value in os.environ.items()
           if key not in excluded and not key.startswith("ac_cv_")}
    env.update({name.upper(): str(tools[name]) for name in
                ("cc", "cxx", "ar", "nm", "ranlib", "strip")})
    env.update(CC_FOR_BUILD="gcc", CPPFLAGS=f"-I{prefix / 'include'}",
               LDFLAGS=f"-L{prefix / 'lib'}", PKG_CONFIG_LIBDIR=str(prefix / "lib/pkgconfig"))
    return env


def dynamic_tags(output, tag):
    return re.findall(rf"\({tag}\).*?\[([^\]]+)\]", output)


def has_search_path(output):
    return "(RPATH)" in output or "(RUNPATH)" in output


def relink_gnutls(root, tools, prefix, env, ledger):
    build = root / "tls-gnutls-build"
    config = (build / "config.h").read_text(encoding="utf-8")
    if re.search(r"^#define DEFAULT_TRUST_STORE_(FILE|DIR|PKCS11)\s+", config, re.MULTILINE):
        raise ValueError("实验 GnuTLS 检出默认信任根配置")
    installed = prefix / "lib/libgnutls.so"
    readelf = [tools["readelf"], "-d"]
    before = steps.command_output("GnuTLS 原始 ELF", readelf + [installed])
    (root / "gnutls-before-dynamic.txt").write_text(before, encoding="utf-8")
    if not has_search_path(before):
        return
    commands = [shlex.split(line.removeprefix("libtool: link: "))
                for line in (root / "tls-gnutls-build.log").read_text(encoding="utf-8").splitlines()
                if line.startswith("libtool: link: ") and line.rstrip().endswith("-o .libs/libgnutls.so")]
    if len(commands) != 1:
        raise ValueError("GnuTLS 共享库链接命令无法唯一定位")
    original = commands[0]
    if (original[0] != str(tools["cc"]) or "-shared" not in original
            or original[-2:] != ["-o", ".libs/libgnutls.so"]):
        raise ValueError("GnuTLS 链接命令与固定 Android 构建不符")
    command = original[:-2]
    pair = ["-Wl,-rpath", f"-Wl,{prefix / 'lib'}"]
    for _ in range(2):
        if pair[0] not in command:
            raise ValueError("GnuTLS 缺少预期的构建目录搜索路径")
        index = command.index(pair[0])
        if command[index:index + 2] != pair:
            raise ValueError("GnuTLS 链接命令含未知搜索路径")
        del command[index:index + 2]
    corrected = installed.with_name("libgnutls.so.relinked")
    steps.run_step("重链 GnuTLS", command + ["-o", corrected],
                   root / "gnutls-relink.log", build / "lib", env=env, ledger=ledger)
    after = steps.command_output("GnuTLS 重链 ELF", readelf + [corrected])
    (root / "gnutls-after-dynamic.txt").write_text(after, encoding="utf-8")
    if has_search_path(after) or any(dynamic_tags(before, tag) != dynamic_tags(after, tag)
                                     for tag in ("SONAME", "NEEDED")):
        raise ValueError("GnuTLS 重链后的搜索路径或依赖与配方不符")
    nm = [Path(tools["readelf"]).with_name("llvm-nm"), "-D", "--defined-only"]
    exports = [sorted(line.split()[-1] for line in
                      steps.command_output("GnuTLS 导出", nm + [path]).splitlines() if line.strip())
               for path in (installed, corrected)]
    if not exports[0] or exports[0] != exports[1]:
        raise ValueError("GnuTLS 重链后的导出名称变化")
    print(f"GnuTLS 重链保留 {len(exports[0])} 个导出名称", flush=True)
    corrected.replace(installed)


def stage_chain(prefix, runtime):
    runtime.mkdir(exist_ok=True)
    staged = {}
    for name in CHAIN:
        filename = name + ".so"
        shutil.copy2(prefix / "lib" / filename, runtime / filename)
        staged[name] = filename
    return staged


def inspect_elf(root, tools, path):
    output = steps.command_output("Android ELF", [tools["readelf"], "-W", "-h", "-l", "-d", path])
    (root / f"{path.name}.readelf.txt").write_text(output, encoding="utf-8")
    if (not re.search(r"^\s*Class:\s+ELF64$", output, re.MULTILINE)
            or profiles.readelf_machine(output) != profiles.EXPECTED_MACHINES["android-arm64"]
            or has_search_path(output)):
        raise ValueError(f"{path.name} 的 ELF 类别、架构或搜索路径不符")
    return output


def audit_runtime(root, tools, runtime, chain, ledger):
    libraries = {f"lib{name}.so": "ffmpeg" for name in profiles.LIBRARIES}
    libraries.update({filename: "tls-chain" for filename in chain.values()})
    if len(libraries) != 10 or set(libraries) != {path.name for path in runtime.iterdir()}:
        raise ValueError("Android 实验运行库必须包含指定的十个库")
    binaries = {}
    for filename, group in libraries.items():
        path = runtime / filename
        elf = inspect_elf(root, tools, path)
        imports = profiles.parse_needed(elf)
        if dynamic_tags(elf, "SONAME") != [filename] or profiles.unexpected_imports(
                "android-arm64", imports, libraries):
            raise ValueError(f"{filename} 的 SONAME 或 NEEDED 不符合 Android 闭包")
        binaries[filename] = {"group": group, "file": filename, "sha256": steps.digest(path),
                              "bytes": path.stat().st_size, "directImports": imports,
                              "loadAlignment": re.findall(r"^\s*LOAD\s+.*\s(0x[0-9a-f]+)$",
                                                          elf, re.MULTILINE)}
        if not binaries[filename]["loadAlignment"]:
            raise ValueError(f"{filename} 缺少 ELF LOAD 对齐读数")
    if "libgnutls.so" not in binaries["libavformat.so"]["directImports"]:
        raise ValueError("Android TLS 档 avformat 未链接 GnuTLS")
    seen = set()
    pending = ["libgnutls.so"]
    while pending:
        name = pending.pop()
        if name not in seen:
            seen.add(name)
            pending.extend(dep for dep in binaries[name]["directImports"] if dep in binaries)
    if seen != set(chain.values()) or "libgmp.so" not in binaries["libhogweed.so"]["directImports"]:
        raise ValueError("Android TLS 链缺少固定的五库依赖闭包")

    source = root / "android-tls-link-probe.c"
    source.write_text(
        "#include <libavformat/avformat.h>\n"
        "int main(void) {\n"
        "    return avformat_license() == 0 || avformat_network_init() < 0;\n"
        "}\n", encoding="utf-8")
    probe = root / "android-tls-link-probe"
    steps.run_step("NDK 探针交叉链接",
                   [tools["cc"], "-Werror", f"-I{root / 'install/include'}", source,
                    f"-L{runtime}", f"-Wl,-rpath-link,{runtime}",
                    "-Wl,--no-allow-shlib-undefined", "-lavformat", "-o", probe],
                   root / "android-tls-link-probe.log", root, ledger=ledger)
    elf = inspect_elf(root, tools, probe)
    symbols = steps.command_output("NDK 探针导入",
                                   [tools["readelf"], "-W", "--dyn-syms", probe])
    (root / "android-tls-link-probe.imports.txt").write_text(symbols, encoding="utf-8")
    imports = ("avformat_license", "avformat_network_init")
    if ("/system/bin/linker64" not in elf or "libavformat.so" not in profiles.parse_needed(elf)
            or not all(re.search(rf"\bUND\s+{symbol}(?:@\S+)?(?:\s|$)", symbols)
                       for symbol in imports)):
        raise ValueError("NDK 探针缺少 Android 解释器或预期 avformat 动态导入")
    return list(binaries.values()), {"file": probe.name, "sha256": steps.digest(probe),
                                     "imports": list(imports)}
