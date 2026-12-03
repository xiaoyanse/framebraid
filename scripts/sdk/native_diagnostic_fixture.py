"""构建缺符号测试库：Windows 用MSVC出无CRT/无入口点DLL，其它平台用本机cc/clang出无导出空共享库；远机可复用此预构建样本。"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def compiler_path(explicit=None):
    if explicit:
        return Path(explicit).resolve()
    found = shutil.which("cl.exe")
    if found:
        return Path(found)
    vswhere = Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)"),
                   "Microsoft Visual Studio/Installer/vswhere.exe")
    if vswhere.is_file():
        installation = subprocess.check_output([str(vswhere), "-latest", "-products", "*",
                                                "-property", "installationPath"], text=True).strip()
        root = Path(installation, "VC/Tools/MSVC")
        for version in sorted(root.glob("*"), reverse=True):
            compiler = version / "bin/Hostx64/x64/cl.exe"
            if compiler.is_file():
                return compiler
    raise RuntimeError("MSVC compiler unavailable; build the safe fixture elsewhere and pass --symbol-fixture. Do not rename a system DLL as a fixture.")


def _run(commands):
    for command in commands:
        result = subprocess.run(command, capture_output=True, timeout=30)
        if result.returncode:
            raise RuntimeError((result.returncode, result.stdout.decode("utf-8", "replace"),
                                result.stderr.decode("utf-8", "replace")))


def _compiler(compiler=None):
    if sys.platform == "win32":
        return compiler_path(compiler)
    return shutil.which(compiler) if compiler else (shutil.which("cc") or shutil.which("clang"))


def _build_windows(cl, output, source):
    with tempfile.TemporaryDirectory(prefix="am-sdk-fixture-build-") as temporary:
        obj = Path(temporary, source.stem + ".obj")
        _run([
            [str(cl), "/nologo", "/utf-8", "/c", "/GS-", "/Zl", "/O1", "/Fo" + str(obj), str(source)],
            [str(cl.with_name("link.exe")), "/nologo", "/DLL", "/NOENTRY", "/NODEFAULTLIB",
             "/MACHINE:X64", "/DYNAMICBASE", "/NXCOMPAT", "/Brepro", "/OUT:" + str(output), str(obj)],
        ])


def _fixture_source(name):
    return Path(__file__).with_name("fixtures") / name


def build_fixture(output, compiler=None):
    output = Path(output).resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    if sys.platform == "win32":
        _build_windows(_compiler(compiler), output, _fixture_source("native-diagnostic.c"))
        return output
    cc = _compiler(compiler)
    if cc is None:
        return None
    with tempfile.TemporaryDirectory(prefix="am-sdk-fixture-build-") as temporary:
        source = Path(temporary, "empty.c")
        source.write_text("", encoding="utf-8")
        _run([[cc, "-shared", "-fPIC", "-o", str(output), str(source)]])
    return output


def build_version_fixture(output, compiler=None):
    output = Path(output).resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    source = _fixture_source("native-diagnostic-version.c")
    if sys.platform == "win32":
        _build_windows(_compiler(compiler), output, source)
        return output
    cc = _compiler(compiler)
    if cc is None:
        return None
    _run([[cc, "-shared", "-fPIC", "-o", str(output), str(source)]])
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", required=True)
    parser.add_argument("--compiler")
    args = parser.parse_args()
    print(build_fixture(args.output, args.compiler))
