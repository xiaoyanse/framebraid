#!/usr/bin/env python3
"""发布附件回验器：比对发布原件目录与下载回验目录的同名附件字节数与 SHA-256，并核对 SHA256SUMS 清单行。

用法：
  python verify-release-assets.py --release-dir <原件目录> --download-dir <下载回验目录>
      [--manifest <SHA256SUMS.txt>] [--formal-version X.Y.Z] [--json <result.json>]

判定：ok 一致；missing 原件有而下载缺；unexpected 下载多出；mismatch 字节数或哈希不同。
清单逐行（sha256␣␣文件名，LF）须在原件目录找到同名文件且哈希一致；不给 --manifest 时取原件目录内 SHA256SUMS.txt。
退出码：全部一致且清单无误=0；存在不一致=1；目录或清单缺失、读文件失败=2（错误信息写 stderr，无堆栈）。
"""

import argparse
import hashlib
import json
import re
import sys
import tarfile
from pathlib import Path
import zipfile

CHUNK_SIZE = 1024 * 1024
MANIFEST_NAME = "SHA256SUMS.txt"
HASH_PATTERN = re.compile(r"[0-9a-fA-F]{64}")
FORBIDDEN_MEMBER_PREFIX = "sdk/third-party/test-models/"
STATUS_OK = "ok"
STATUS_MISSING = "missing"
STATUS_UNEXPECTED = "unexpected"
STATUS_MISMATCH = "mismatch"


def sha256_of(path):
    digest = hashlib.sha256()
    size = 0
    with path.open("rb") as stream:
        while True:
            chunk = stream.read(CHUNK_SIZE)
            if not chunk:
                break
            digest.update(chunk)
            size += len(chunk)
    return size, digest.hexdigest()


def collect_files(directory):
    return {entry.name: entry for entry in directory.iterdir() if entry.is_file()}


def compare_files(release_files, download_files):
    entries = []
    for name in sorted(set(release_files) | set(download_files)):
        release = release_files.get(name)
        download = download_files.get(name)
        if release is None:
            size, digest = sha256_of(download)
            status = STATUS_UNEXPECTED
        elif download is None:
            size, digest = sha256_of(release)
            status = STATUS_MISSING
        else:
            size, digest = sha256_of(release)
            download_size, download_digest = sha256_of(download)
            matched = size == download_size and digest == download_digest
            status = STATUS_OK if matched else STATUS_MISMATCH
        entries.append({"name": name, "status": status, "bytes": size, "sha256": digest})
    return entries


def formal_assets(version):
    from delivery_scopes import FORMAL_KINDS, FORMAL_PLATFORMS

    names = {"am_camera.dll", "am_vision.dll", "build-record.json", MANIFEST_NAME,
             f"FrameBraid-SDK-source-{version}.zip", f"FrameBraid-SDK-windows-x64-{version}.zip"}
    for platform in FORMAL_PLATFORMS:
        for kind in FORMAL_KINDS:
            label = "SDK" if kind == "sdk" else "Runtime-" + kind
            names.add(f"FrameBraid-{label}-{platform}-{version}.tar.gz")
    return names


def check_forbidden_members(files):
    """逐包扫描条目：AGPL-3.0 测试夹具模型不得随任何发布包分发（见 AGENTS.md、RELEASE_CHECKLIST）。"""
    problems = []
    for name in sorted(files):
        path = files[name]
        try:
            if path.suffix.lower() == ".zip":
                with zipfile.ZipFile(path) as archive:
                    members = archive.namelist()
            elif path.name.endswith(".tar.gz"):
                with tarfile.open(path, "r:gz") as archive:
                    members = [item.name for item in archive]
            else:
                continue
        except (OSError, zipfile.BadZipFile, tarfile.TarError):
            continue
        leaked = [member for member in members
                  if member.replace("\\", "/").startswith(FORBIDDEN_MEMBER_PREFIX)]
        if leaked:
            problems.append(f"{name}: AGPL-3.0 测试夹具泄漏：包内含 {FORBIDDEN_MEMBER_PREFIX} "
                            f"条目 {len(leaked)} 件，例如 {leaked[0]}")
    return problems


def check_manifest(manifest_path, release_files, required=None):
    problems = []
    seen = set()
    text = manifest_path.read_text(encoding="utf-8")
    for number, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if not stripped:
            continue
        parts = stripped.split(None, 1)
        if len(parts) != 2 or not HASH_PATTERN.fullmatch(parts[0]):
            problems.append(f"manifest line {number}: malformed entry")
            continue
        expected = parts[0].lower()
        name = parts[1].strip()
        if name in seen:
            problems.append(f"manifest line {number}: duplicate entry: {name}")
        seen.add(name)
        source = release_files.get(name)
        if source is None:
            problems.append(f"manifest line {number}: file not in release dir: {name}")
            continue
        if sha256_of(source)[1] != expected:
            problems.append(f"manifest line {number}: hash mismatch for {name}")
    if not seen:
        problems.append("empty manifest")
    if required is not None:
        for name in sorted(required - seen):
            problems.append(f"missing manifest entry: {name}")
        for name in sorted(release_files.keys() - required):
            problems.append(f"unexpected release asset: {name}")
    return problems


def build_parser():
    parser = argparse.ArgumentParser(description="Verify downloaded release assets against local originals.")
    parser.add_argument("--release-dir", required=True, help="目录：发布附件原件")
    parser.add_argument("--download-dir", required=True, help="目录：下载回验件（须已存在）")
    parser.add_argument("--manifest", default=None,
                        help=f"清单路径（默认 <release-dir>/{MANIFEST_NAME}）")
    parser.add_argument("--json", dest="json_output", default=None, help="机读结果输出路径")
    parser.add_argument("--formal-version", help="正式版本 X.Y.Z，另需 --manifest 指向全部附件摘要")
    return parser


def summarize(entries):
    counts = {status: 0 for status in (STATUS_OK, STATUS_MISSING, STATUS_UNEXPECTED, STATUS_MISMATCH)}
    for entry in entries:
        counts[entry["status"]] += 1
    return counts


def main(argv):
    args = build_parser().parse_args(argv)
    try:
        release_dir = Path(args.release_dir)
        download_dir = Path(args.download_dir)
        if not release_dir.is_dir():
            raise FileNotFoundError(f"release dir not found: {release_dir}")
        if not download_dir.is_dir():
            raise FileNotFoundError(f"download dir not found: {download_dir}")
        manifest_path = Path(args.manifest) if args.manifest else release_dir / MANIFEST_NAME
        if not manifest_path.is_file():
            raise FileNotFoundError(f"manifest not found: {manifest_path}")

        release_files = collect_files(release_dir)
        entries = compare_files(release_files, collect_files(download_dir))
        required = None
        if args.formal_version is not None:
            if not args.manifest or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", args.formal_version):
                raise ValueError("formal verification requires X.Y.Z and --manifest")
            if release_dir.samefile(download_dir):
                raise ValueError("formal verification requires separate directories")
            required = formal_assets(args.formal_version)
        manifest_problems = check_manifest(manifest_path, release_files, required)
        manifest_problems.extend(check_forbidden_members(release_files))
        if required and MANIFEST_NAME in release_files:
            dlls = {n: p for n, p in release_files.items() if n.endswith(".dll")}
            manifest_problems.extend(check_manifest(release_files[MANIFEST_NAME], dlls,
                                                    {"am_camera.dll", "am_vision.dll"}))
        passed = not manifest_problems and all(entry["status"] == STATUS_OK for entry in entries)

        if args.json_output:
            json_path = Path(args.json_output)
            json_path.parent.mkdir(parents=True, exist_ok=True)
            with json_path.open("w", encoding="utf-8", newline="\n") as stream:
                json.dump({"files": entries, "ok": passed}, stream, indent=2)
                stream.write("\n")
        else:
            counts = summarize(entries)
            if passed:
                print(f"PASS {counts[STATUS_OK]}/{len(entries)} files verified, manifest ok")
            else:
                print(f"FAIL missing={counts[STATUS_MISSING]} unexpected={counts[STATUS_UNEXPECTED]} "
                      f"mismatch={counts[STATUS_MISMATCH]} manifest_problems={len(manifest_problems)}")
        if not passed:
            for entry in entries:
                if entry["status"] != STATUS_OK:
                    print(f"PROBLEM {entry['status']} {entry['name']}", file=sys.stderr)
            for problem in manifest_problems:
                print(f"PROBLEM {problem}", file=sys.stderr)
        return 0 if passed else 1
    except (OSError, ValueError) as error:
        print(f"ERROR {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
