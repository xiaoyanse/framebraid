"""TLS 依赖链（GnuTLS/Nettle/libtasn1/GMP）的构建、落盘与闭包断言；配方常量单源在 ffmpeg_unix_profiles。"""
import ctypes
import os
import shlex
import shutil
import subprocess
from pathlib import Path

import ffmpeg_unix_build_steps as steps
import ffmpeg_unix_profiles as profiles


def query_system_gmp():
    if shutil.which("pkg-config") is None:
        return None
    completed = subprocess.run(["pkg-config", "--modversion", "gmp"],
                               capture_output=True, text=True)
    if completed.returncode != 0:
        return None
    return completed.stdout.strip() or None


def verify_archives(archives_dir):
    archives = {}
    for name in profiles.TLS_REQUIRED_ARCHIVES:
        path = Path(archives_dir) / profiles.TLS_ARCHIVE_NAMES[name]
        if not path.is_file():
            raise ValueError("tls 档缺少源码归档：" + profiles.TLS_ARCHIVE_NAMES[name])
        archives[name] = path
    gmp_path = Path(archives_dir) / profiles.TLS_ARCHIVE_NAMES["gmp"]
    if gmp_path.is_file():
        archives["gmp"] = gmp_path
    for name, path in archives.items():
        if steps.digest(path) != profiles.TLS_ARCHIVE_SHA256[name]:
            raise ValueError(name + " 源码归档 SHA-256 不匹配；禁止混配版本")
    return archives


def native_source_gmp_environment(prefix, env):
    env = dict(env)
    library = str(prefix / "lib")
    for name, flag in (("CPPFLAGS", "-I" + str(prefix / "include")), ("LDFLAGS", "-L" + library)):
        env[name] = " ".join(filter(None, (shlex.quote(flag), env.get(name))))
    env["LD_LIBRARY_PATH"] = os.pathsep.join(filter(None, (library, env.get("LD_LIBRARY_PATH"))))
    return env


def absolute_search_paths(dynamic):
    return [part for line in dynamic.splitlines() if "(RPATH)" in line or "(RUNPATH)" in line
            for part in line.partition("[")[2].partition("]")[0].split(":") if part.startswith("/")]


def without_staging_rpath(command, library):
    result = []
    index = 0
    pair = ["-Wl,-rpath", "-Wl," + str(library)]
    while index < len(command):
        if command[index:index + 2] == pair:
            index += 2
        else:
            result.append(command[index])
            index += 1
    return result


def relink_native_gnutls(root, prefix, env, ledger):
    library = prefix / "lib"
    installed, = (path for path in library.glob("libgnutls.so.30.*") if not path.is_symlink())
    before = steps.command_output("GnuTLS 原始 ELF", ["readelf", "-d", installed])
    (root / "gnutls-before-dynamic.txt").write_text(before, encoding="utf-8")
    if not absolute_search_paths(before):
        return
    expected_output = ["-o", ".libs/" + installed.name]
    candidates = [shlex.split(line.removeprefix("libtool: link: "))
                  for line in (root / "tls-gnutls-build.log").read_text(encoding="utf-8").splitlines()
                  if line.startswith("libtool: link: ") and line.rstrip().endswith(expected_output[1])]
    if len(candidates) != 1 or candidates[0][-2:] != expected_output or "-shared" not in candidates[0]:
        raise ValueError("无法唯一定位 Linux GnuTLS 的实际共享库链接命令")
    original = candidates[0][:-2]
    command = without_staging_rpath(original, library)
    if command == original:
        raise ValueError("Linux GnuTLS 链接命令缺少已知暂存搜索路径")
    corrected = installed.with_name("libgnutls.relinked.so")
    steps.run_step("重链 Linux GnuTLS", command + ["-o", corrected], root / "gnutls-relink.log",
                   root / "tls-gnutls-build/lib", env=env, ledger=ledger)
    after = steps.command_output("GnuTLS 重链后的 ELF", ["readelf", "-d", corrected])
    (root / "gnutls-after-dynamic.txt").write_text(after, encoding="utf-8")
    for tag in ("SONAME", "NEEDED"):
        if [line.split("[")[-1] for line in before.splitlines() if f"({tag})" in line] != [
            line.split("[")[-1] for line in after.splitlines() if f"({tag})" in line
        ]:
            raise ValueError("Linux GnuTLS 重链改变了 SONAME 或 NEEDED")
    if absolute_search_paths(after):
        raise ValueError("Linux GnuTLS 重链仍含绝对搜索路径")
    exports = [sorted(line.split()[-1] for line in steps.command_output(
        "GnuTLS 导出", ["nm", "-D", "--defined-only", path]).splitlines() if line.strip())
        for path in (installed, corrected)]
    if not exports[0] or exports[0] != exports[1]:
        raise ValueError("Linux GnuTLS 重链改变了导出符号")
    corrected.replace(installed)


def build_tls_chain(archives_dir, root, jobs, android_env=None, ledger=None):
    archives = verify_archives(archives_dir)
    version_text = None if android_env is not None else query_system_gmp()
    route = profiles.gmp_route(version_text)
    if route == "source" and "gmp" not in archives:
        reason = "Android 交叉构建要求源码 GMP" if android_env is not None else "系统 libgmp-dev 不满足 >= 6.2"
        raise ValueError(reason + " 且 --tls-archives 缺 "
                         + profiles.TLS_ARCHIVE_NAMES["gmp"] + "；无法源码构建 GMP")
    prefix = root / "tls-install"
    source_dirs = {}
    configure = {}
    android_build = (steps.command_output("构建主机三元组", ["gcc", "-dumpmachine"]).strip()
                     if android_env is not None else None)
    order = (["gmp"] if route == "source" else []) + ["libtasn1", "nettle", "gnutls"]
    for name in order:
        source_dirs[name] = steps.extract_source(archives[name], root / (name + "-source"), False,
                                                 profiles.TLS_SOURCE_TOP_DIRS[name])
        build_dir = root / ("tls-" + name + "-build")
        build_dir.mkdir(exist_ok=True)
        options = profiles.tls_chain_configure_args(name, prefix, android_build)
        env = dict(os.environ if android_env is None else android_env)
        if android_env is None and route == "source" and name in {"nettle", "gnutls"}:
            env = native_source_gmp_environment(prefix, env)
            if name == "gnutls":
                options.append("--disable-rpath")
        configure[name] = options
        if name == "gnutls":
            if android_env is None:
                env["PKG_CONFIG_PATH"] = str(prefix / "lib" / "pkgconfig")
            env["GMP_CFLAGS"] = "-I" + str(prefix / "include")
            env["GMP_LIBS"] = "-L" + str(prefix / "lib") + " -lgmp"
        make_args = []
        if name == "gnutls" and (android_env is not None or route == "source"):
            make_args.append("V=1")
        if android_env is not None and name == "nettle":
            for library in ("nettle", "hogweed"):
                variable = "LIB" + library.upper()
                filename = f"lib{library}.so"
                make_args += [variable + "_SONAME=", variable + "_FILE=" + filename,
                              variable + "_LINK=$(CC) $(CFLAGS) $(LDFLAGS) "
                              "-shared -Wl,-soname," + filename]
        steps.run_step(name + " configure", [source_dirs[name] / "configure"] + options,
                       root / ("tls-" + name + "-configure.log"), build_dir, env=env, ledger=ledger)
        steps.run_step(name + " 编译", ["make", "-j", str(jobs), *make_args],
                       root / ("tls-" + name + "-build.log"), build_dir, env=env, ledger=ledger)
        steps.run_step(name + " 安装", ["make", "install", *make_args],
                       root / ("tls-" + name + "-install.log"), build_dir, env=env, ledger=ledger)
        if name == "gnutls" and android_env is None and route == "source":
            relink_native_gnutls(root, prefix, env, ledger)
    return {"prefix": str(prefix), "sourceDirs": source_dirs, "gmpRoute": route,
            "systemGmpVersion": version_text, "configure": configure}


def chain_stage_order(staged):
    names = ["libgmp"] + list(profiles.TLS_CHAIN_LIBRARIES)
    return [name for name in names if name in staged]


def chain_symlink_names(staged):
    majors = dict(profiles.TLS_CHAIN_LIBRARIES)
    majors["libgmp"] = profiles.GMP_SONAME_MAJOR
    return [f"{name}.so.{majors[name]}" for name in chain_stage_order(staged)]


def stage_tls_chain(install_lib, runtime_dir, include_gmp):
    install_lib = Path(install_lib)
    runtime_dir.mkdir(exist_ok=True)
    staged = {}
    names = (["libgmp"] if include_gmp else []) + list(profiles.TLS_CHAIN_LIBRARIES)
    for name in names:
        major = (profiles.GMP_SONAME_MAJOR if name == "libgmp"
                 else profiles.TLS_CHAIN_LIBRARIES[name])
        matches = [path for path in sorted(install_lib.glob(f"{name}.so.{major}.*"))
                   if not path.is_symlink()]
        if len(matches) != 1:
            raise ValueError(f"TLS 链 {name} 带版本运行库数量不符：{len(matches)}")
        path = matches[0]
        shutil.copy2(path, runtime_dir / path.name)
        (runtime_dir / path.name).chmod(0o755)
        soname_link = runtime_dir / f"{name}.so.{major}"
        if soname_link.is_symlink():
            soname_link.unlink()
        soname_link.symlink_to(path.name)
        staged[name] = path.name
    return staged


def chain_import_problems(target, imports, staged):
    majors = dict(profiles.TLS_CHAIN_LIBRARIES)
    majors["libgmp"] = profiles.GMP_SONAME_MAJOR
    allowed = {f"{name}.so.{majors[name]}" for name in staged}
    allowed.add(f"libgmp.so.{profiles.GMP_SONAME_MAJOR}")
    return profiles.unexpected_imports(target, imports, sonames=allowed)


def inspect_chain_binaries(target, readelf_command, runtime_dir, staged, *, reject_absolute_paths=False):
    binaries = []
    for name in chain_stage_order(staged):
        path = Path(runtime_dir) / staged[name]
        machine_value = profiles.readelf_machine(
            steps.command_output("readelf -h", readelf_command + ["-h", path]))
        if machine_value != profiles.EXPECTED_MACHINES[target]:
            raise ValueError(f"TLS 链 {name} 目标架构不符：期望 "
                             f"{profiles.EXPECTED_MACHINES[target]}，实际 {machine_value}")
        dynamic = steps.command_output("readelf -d", readelf_command + ["-d", path])
        if reject_absolute_paths and absolute_search_paths(dynamic):
            raise ValueError(f"TLS 链 {name} 含绝对运行库搜索路径")
        imports = profiles.parse_needed(dynamic)
        if problems := chain_import_problems(target, imports, staged):
            raise ValueError("TLS 链闭包存在未登记依赖：" + "、".join(problems))
        binaries.append({"group": "tls-chain", "file": path.name, "sha256": steps.digest(path),
                         "bytes": path.stat().st_size,
                         "permissions": format(path.stat().st_mode & 0o777, "03o"),
                         "directImports": imports})
    return binaries


def preload_chain_libraries(runtime_dir, staged):
    for name in chain_stage_order(staged):
        ctypes.CDLL(str(Path(runtime_dir) / staged[name]))


def copy_license_texts(source_dirs, staged, root):
    for name in chain_stage_order(staged):
        source_name = profiles.TLS_LICENSE_SOURCE_OF[name]
        text, copy_name, pinned = profiles.tls_license_text_target(source_name)
        source = Path(source_dirs[source_name]) / text
        if steps.digest(source) != pinned:
            raise ValueError(source_name + " 许可文本 SHA-256 与钉源不符：" + text)
        shutil.copy2(source, Path(root) / copy_name)
