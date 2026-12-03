#!/usr/bin/env python3
"""发布附件回验器：比对发布原件目录与下载回验目录的同名附件字节数与 SHA-256，并核对 SHA256SUMS 清单行。

用法：
  python verify-release-assets.py --release-dir <原件目录> --download-dir <下载回验目录>
      [--manifest <SHA256SUMS.txt>] [--json <result.json>]

判定：ok 一致；missing 原件有而下载缺；unexpected 下载多出；mismatch 字节数或哈希不同。
清单逐行（sha256␣␣文件名，LF）须在原件目录找到同名文件且哈希一致；不给 --manifest 时取原件目录内 SHA256SUMS.txt。
退出码：全部一致且清单无误=0；存在不一致=1；目录或清单缺失、读文件失败=2（错误信息写 stderr，无堆栈）。
"""

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

CHUNK_SIZE = 1024 * 1024
MANIFEST_NAME = "SHA256SUMS.txt"
HASH_PATTERN = re.compile(r"[0-9a-fA-F]{64}")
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


def check_manifest(manifest_path, release_files):
    problems = []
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
        source = release_files.get(name)
        if source is None:
            problems.append(f"manifest line {number}: file not in release dir: {name}")
            continue
        if sha256_of(source)[1] != expected:
            problems.append(f"manifest line {number}: hash mismatch for {name}")
    return problems


def build_parser():
    parser = argparse.ArgumentParser(description="Verify downloaded release assets against local originals.")
    parser.add_argument("--release-dir", required=True, help="目录：发布附件原件")
    parser.add_argument("--download-dir", required=True, help="目录：下载回验件（须已存在）")
    parser.add_argument("--manifest", default=None,
                        help=f"清单路径（默认 <release-dir>/{MANIFEST_NAME}）")
    parser.add_argument("--json", dest="json_output", default=None, help="机读结果输出路径")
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
        manifest_problems = check_manifest(manifest_path, release_files)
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
    except (OSError, UnicodeDecodeError) as error:
        print(f"ERROR {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
