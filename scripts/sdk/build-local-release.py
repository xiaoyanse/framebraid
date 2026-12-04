"""记录指定平台干净提交的真实 Cargo Release 构建与输入指纹，输出放仓内忽略的 .local 分类。"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform as host_platform
import re
import subprocess
import sys
import time
from build_record_platforms import TARGET_TRIPLES, output_subdir, sdk_library_names, target_triple
from local_paths import local_path


ROOT = Path(__file__).resolve().parents[2]


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sdk_version():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked", "--offline"],
        cwd=ROOT,
    ))
    members = set(metadata["workspace_members"])
    versions = {package["version"] for package in metadata["packages"] if package["id"] in members}
    if len(versions) != 1:
        raise ValueError("SDK workspace members must agree on the package version")
    return versions.pop()


def inputs():
    names = git("ls-files").splitlines()
    selected = [name for name in names if name.startswith(("crates/", "src/")) or
                name in ["Cargo.toml", "Cargo.lock"]]
    return [{"path": name, "bytes": (ROOT / name).stat().st_size,
             "sha256": digest(ROOT / name)} for name in selected]


def ndk_version():
    root = os.environ.get("ANDROID_NDK_HOME") or os.environ.get("NDK_HOME")
    if not root:
        raise RuntimeError("安卓构建记录需要 ANDROID_NDK_HOME 或 NDK_HOME 指向 NDK 目录")
    properties = {}
    for line in (Path(root) / "source.properties").read_text(encoding="utf-8").splitlines():
        key, sep, value = line.partition("=")
        if sep:
            properties[key.strip()] = value.strip()
    revision = properties.get("Pkg.Revision")
    if not revision:
        raise RuntimeError(f"NDK source.properties 缺少 Pkg.Revision：{root}")
    return revision


def toolchain_info(platform, target_libc=None):
    if target_libc is not None:
        if platform not in ("linux-x64", "linux-arm64"):
            raise ValueError("--target-libc is only for Linux cross-build records")
        target = target_libc.read_bytes()
        expected_machine = 62 if platform == "linux-x64" else 183
        release = re.search(rb"GNU C Library [^\x00\r\n]*release version ([0-9.]+[0-9])", target)
        if (target[:7] != b"\x7fELF\x02\x01\x01"
                or int.from_bytes(target[18:20], "little") != expected_machine or not release):
            raise ValueError("--target-libc must be the target ELF64 GNU libc.so.6")
        return {"glibcVersion": release[1].decode("ascii"),
                "glibcSource": "target libc.so.6", "glibcSha256": hashlib.sha256(target).hexdigest()}
    if platform == "windows":
        return {}
    if platform == "android-arm64":
        return {"ndkVersion": ndk_version()}
    machine = "aarch64" if platform == "linux-arm64" else "x86_64"
    if not sys.platform.startswith("linux") or host_platform.machine() != machine:
        raise ValueError("Linux cross-build requires --target-libc from the target sysroot")
    try:
        first = subprocess.run(["ldd", "--version"], capture_output=True, text=True,
                               check=False).stdout.splitlines()
        if first and first[0].strip():
            return {"glibcVersion": first[0].strip()}
        version = subprocess.check_output(["getconf", "GNU_LIBC_VERSION"], text=True).strip()
    except (OSError, subprocess.CalledProcessError) as error:
        raise RuntimeError("无法读取 glibc 版本：主机缺少 ldd 与 getconf，或调用失败") from error
    if not version:
        raise RuntimeError("无法读取 glibc 版本")
    return {"glibcVersion": version}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--record", type=Path, required=True)
    parser.add_argument("--platform", default="windows", choices=sorted(TARGET_TRIPLES))
    parser.add_argument("--target-libc", type=Path, help="libc.so.6 from the selected Linux cross sysroot")
    args = parser.parse_args()
    if git("status", "--porcelain"):
        raise ValueError("Build record requires a clean committed checkout")
    record = local_path(args.record, "evidence", fresh=True)
    if record.with_suffix(".log").exists():
        raise ValueError("Refuse existing build log")
    commit = git("rev-parse", "HEAD")
    toolchain = toolchain_info(args.platform, args.target_libc)
    before = inputs()
    version = sdk_version()
    triple = target_triple(args.platform)
    command = ["cargo", "build", "--release"]
    if args.platform != "windows":
        command += ["--target", triple]
    command += ["--workspace", "--locked", "--offline", "--features",
                "am-camera-ffi/shared-frames,am-vision-ffi/shared-frames"]
    target = local_path(os.environ.get("CARGO_TARGET_DIR", ROOT / ".local/build/current"), "build")
    os.environ["CARGO_TARGET_DIR"] = str(target)
    start = time.monotonic()
    result = subprocess.run(command, cwd=ROOT, capture_output=True)
    record.parent.mkdir(parents=True, exist_ok=True)
    record.with_suffix(".log").write_bytes(result.stdout + result.stderr)
    if result.returncode:
        raise RuntimeError("Cargo Release failed; see the recorded log")
    if before != inputs() or git("rev-parse", "HEAD") != commit or git("status", "--porcelain"):
        raise ValueError("Source changed during build")
    compiler = subprocess.check_output(["rustc", "-vV"], text=True)
    artifacts = target / output_subdir(args.platform)
    binaries = [{"file": name, "bytes": (artifacts / name).stat().st_size,
                 "sha256": digest(artifacts / name)}
                for name in sdk_library_names(args.platform)]
    data = {"schemaVersion": 1, "configuration": "release", "exitCode": 0,
            "sdkVersion": version,
            "sourceCommit": commit, "command": command, "compiler": compiler,
            "elapsedSeconds": round(time.monotonic() - start, 3),
            "buildTimingScope": "Actual Cargo invocation; may reuse unchanged compilation artifacts",
            "platform": args.platform, "targetTriple": triple,
            "toolchain": toolchain,
            "buildInputs": before, "binaries": binaries}
    record.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"sourceCommit": commit, "binaries": binaries}))
