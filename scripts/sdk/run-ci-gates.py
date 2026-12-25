"""按清单文件逐段运行被忽略的检查门用例并与清单对账。

清单格式见 scripts/sdk/ci-gates/vision-tier1.txt 头注：`# crate: <包名>` 起段，
段内非注释行为用例全名；段内可加一行 `# platform: <名>[,<名>…]` 限定该段只在
这些平台运行（无该行的段全平台运行）；每个段 = 一次独立 `cargo test -p <crate>
--lib -- --ignored --exact ...` 进程。实跑数必须与清单一致、零失败，任一条没
跑到都按失败处理并以非零退出码结束。只读清单，不改任何源码。
用法见 --help。
"""
import argparse
import os
import re
import subprocess
import sys
import time
from pathlib import Path

# 检查机控制台编码不受控（Windows 默认 cp1252），打印统一走 UTF-8，
# 打不出的字符用替换符，绝不因打印本身崩溃。
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

LINE_OK = re.compile(r"^test\s+(\S+)\s+\.\.\.\s+ok$")
LINE_FAILED = re.compile(r"^test\s+(\S+)\s+\.\.\.\s+FAILED$")
LINE_SKIPPED = re.compile(r"^test\s+(\S+)\s+\.\.\.\s+ignored$")
LINE_RESULT = re.compile(r"^test result:\s*(\S+)\. (\d+) passed; (\d+) failed; (\d+) ignored")


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def parse_manifest(path: Path) -> list[dict]:
    segments: list[dict] = []
    current: dict | None = None
    order = 0
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("#"):
            marker = re.match(r"#\s*crate:\s*(\S+)", line)
            if marker:
                order += 1
                current = {"crate": marker.group(1), "tests": [], "order": order,
                           "platforms": None}
                segments.append(current)
                continue
            platform = re.match(r"#\s*platform:\s*(\S+)", line)
            if platform and current is not None:
                current["platforms"] = {item.strip().lower()
                                        for item in platform.group(1).split(",")
                                        if item.strip()}
            continue
        if current is None:
            fail(f"{path}: test name before any '# crate:' header: {line}")
        current["tests"].append(line)
    segments = [segment for segment in segments if segment["tests"]]
    if not segments:
        fail(f"{path}: no '# crate:' segments found")
    return segments


def segment_command(segment: dict, jobs: int | None) -> list[str]:
    crate = segment["crate"]
    command = ["cargo", "test", "-p", crate, "--lib"]
    if jobs:
        command += ["-j", str(jobs)]
    command += ["--", "--ignored", "--exact"] + segment["tests"]
    command += ["--test-threads", "1"]
    return command


def run_segment(segment: dict, jobs: int | None, timeout: int) -> dict:
    crate = segment["crate"]
    command = segment_command(segment, jobs)
    print(f"[segment {segment['order']}] crate={crate} tests={len(segment['tests'])}")
    print(f"  $ {' '.join(command)}")
    started = time.monotonic()
    environment = dict(os.environ)
    result = subprocess.run(
        command,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
        env=environment,
    )
    elapsed = time.monotonic() - started
    print(f"  segment wall time: {elapsed:.1f}s, cargo exit={result.returncode}")
    output = (result.stdout or "") + (result.stderr or "")
    ran: dict[str, str] = {}
    for line in output.splitlines():
        line = line.strip()
        ok = LINE_OK.match(line)
        failed = LINE_FAILED.match(line)
        skipped = LINE_SKIPPED.match(line)
        if ok:
            ran[ok.group(1)] = "ok"
        elif failed:
            ran[failed.group(1)] = "failed"
        elif skipped:
            ran[skipped.group(1)] = "ignored"
    summary = None
    for line in output.splitlines():
        matched = LINE_RESULT.match(line.strip())
        if matched:
            summary = matched
    if result.returncode != 0:
        tail = "\n".join(output.splitlines()[-30:])
        print(f"  cargo exit={result.returncode}\n{tail}")
    return {
        "segment": segment,
        "returncode": result.returncode,
        "ran": ran,
        "summary": summary,
        "elapsed": elapsed,
        "output": output,
    }


def main() -> None:
    parser = argparse.ArgumentParser(
        description="运行检查门清单并与清单逐条对账（零失败、零遗漏才退出 0）")
    parser.add_argument("manifest", type=Path, help="清单文件路径（如 vision-tier1.txt）")
    parser.add_argument("--crate", action="append", default=None, metavar="NAME",
                        help="只跑指定 crate 的段（可多次）")
    parser.add_argument("--platform", default=None, metavar="NAME",
                        help="按清单段的 '# platform:' 标记过滤（不区分大小写；无标记段全平台运行）")
    parser.add_argument("--dry-run", action="store_true",
                        help="只解析清单并打印将执行的命令与段数，不调用 cargo")
    parser.add_argument("--jobs", type=int, default=None, metavar="N",
                        help="传给 cargo 的并行编译度 -j N")
    parser.add_argument("--timeout", type=int, default=900, metavar="SECONDS",
                        help="每段进程超时，默认 900 秒")
    args = parser.parse_args()
    if not args.manifest.is_file():
        fail(f"manifest not found: {args.manifest}")
    segments = parse_manifest(args.manifest)
    if args.crate:
        wanted = set(args.crate)
        segments = [s for s in segments if s["crate"] in wanted]
        if not segments:
            fail(f"no segments for crates {sorted(wanted)}")
    if args.platform:
        key = args.platform.strip().lower()
        before = len(segments)
        segments = [s for s in segments
                    if s["platforms"] is None or key in s["platforms"]]
        print(f"platform filter: {key} -> {len(segments)}/{before} segment(s)")
        if not segments:
            fail(f"no segments for platform {key}")
    if args.dry_run:
        total = sum(len(s["tests"]) for s in segments)
        for segment in segments:
            marker = (sorted(segment["platforms"])
                      if segment["platforms"] is not None else "all")
            print(f"[segment {segment['order']}] crate={segment['crate']} "
                  f"tests={len(segment['tests'])} platforms={marker}")
            print(f"  $ {' '.join(segment_command(segment, args.jobs))}")
            for name in segment["tests"]:
                print(f"    {name}")
        print(f"dry-run: {len(segments)} segment(s), {total} test(s), no cargo invoked")
        return

    passthrough = sorted(
        f"{key}={value}" for key, value in os.environ.items()
        if key.startswith(("AM_SDK_", "AM_RT_", "FB_"))
    )
    print("env passthrough:")
    for item in passthrough:
        print(f"  {item}")

    total = sum(len(s["tests"]) for s in segments)
    print(f"manifest: {len(segments)} segment(s), {total} test(s)")
    failures: list[str] = []
    rows: list[dict] = []
    for segment in segments:
        try:
            outcome = run_segment(segment, args.jobs, args.timeout)
        except subprocess.TimeoutExpired:
            failures.append(
                f"segment {segment['order']} ({segment['crate']}): timed out after {args.timeout}s")
            continue
        crate = segment["crate"]
        for name in segment["tests"]:
            status = outcome["ran"].get(name)
            rows.append({"crate": crate, "name": name, "status": status})
            if status is None:
                failures.append(f"{crate} {name}: never ran in its segment")
            elif status == "failed":
                failures.append(f"{crate} {name}: test FAILED")
            elif status == "ignored":
                failures.append(f"{crate} {name}: reported as ignored (not actually run)")
        extra = set(outcome["ran"]) - set(segment["tests"])
        if extra:
            failures.append(
                f"segment {segment['order']} ({crate}): unexpected tests ran: {sorted(extra)}")
        if outcome["summary"] is None:
            failures.append(f"segment {segment['order']} ({crate}): no 'test result:' line")
        elif outcome["returncode"] != 0:
            failures.append(
                f"segment {segment['order']} ({crate}): cargo exit={outcome['returncode']}")

    print("\nreconciliation:")
    print(f"{'crate':<16} {'status':<8} test")
    for row in rows:
        print(f"{row['crate']:<16} {str(row['status']):<8} {row['name']}")
    planned = len(rows)
    ok_count = sum(1 for row in rows if row["status"] == "ok")
    print(f"\nplanned={planned} ran_ok={ok_count} "
          f"failed={sum(1 for r in rows if r['status'] == 'failed')} "
          f"missing={sum(1 for r in rows if r['status'] is None)}")
    if failures:
        print(f"\nRESULT: FAIL ({len(failures)} problem(s))")
        for item in failures:
            print(f"  - {item}")
        raise SystemExit(1)
    print("\nRESULT: PASS (planned == ran, zero failures)")


if __name__ == "__main__":
    main()
