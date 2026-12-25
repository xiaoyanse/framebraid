"""按清单逐条以独立子进程运行 Python 集成脚本并与清单对账。

清单格式见 scripts/sdk/ci-gates/python-tier1.txt 头注。要点：
- `# segment: <名称>` 起段（`# platform:` 在段已有条目后再出现也视为起段）；
  段内 `# platform: windows[,linux]` 限定平台（缺省全平台）、`# timeout: 秒`
  覆盖该段单条超时、`# note:` 为任意注释。
- 每个非注释行 = 「脚本 + 参数模板」一次运行；占位符 `{名称}` 由
  `--set 名称=值` 或 `--set-file`（每行 NAME=VALUE，另支持 `PATH+=目录`
  表示把目录前插到子进程 PATH）展开；参数可用单/双引号包住含空格的值。
- 每条 = 一次独立 `python -B <脚本> <参数>` 子进程，cwd 为仓根，退出码
  直取自子进程（不经管道）；实跑数必须等于清单条数、零失败才退出 0。
- 子进程环境默认剥除继承的 AM_SDK_* / AM_RT_* / FB_* 变量，只保留
  `--set-file` 与 `--env-file` 显式给出的值，防止宿主残留变量假绿。
用法见 --help。
"""
import argparse
import os
import re
import shlex
import subprocess
import sys
import time
from pathlib import Path

for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

REPO_ROOT = Path(__file__).resolve().parents[2]
STRIPPED_ENV_PREFIXES = ("AM_SDK_", "AM_RT_", "FB_")
PLACEHOLDER = re.compile(r"\{([A-Za-z][A-Za-z0-9_]*)\}")


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def tokenize(line: str, where: str) -> list[str]:
    """把清单行拆成参数：引号成组包住含空格的值，反斜杠按字面处理。"""
    tokens: list[str] = []
    index = 0
    length = len(line)
    while index < length:
        while index < length and line[index].isspace():
            index += 1
        if index >= length:
            break
        quote = line[index]
        if quote in "\"'":
            index += 1
            end = line.find(quote, index)
            if end < 0:
                fail(f"{where}: 引号不闭合: {line}")
            tokens.append(line[index:end])
            index = end + 1
        else:
            end = index
            while end < length and not line[end].isspace() and line[end] not in "\"'":
                end += 1
            tokens.append(line[index:end])
            index = end
    return tokens


def parse_manifest(path: Path) -> list[dict]:
    segments: list[dict] = []
    current: dict | None = None
    order = 0
    for number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        where = f"{path}:{number}"
        if not line or line.startswith("# note:"):
            continue
        if line.startswith("#"):
            starts_segment = False
            marker = re.match(r"#\s*segment:\s*(\S+)", line)
            platform = re.match(r"#\s*platform:\s*(\S+)", line)
            timeout = re.match(r"#\s*timeout:\s*(\d+)", line)
            if marker:
                starts_segment = True
                name = marker.group(1)
            elif platform and current is not None and current["entries"]:
                starts_segment = True
                name = current["name"]
            if starts_segment:
                order += 1
                current = {"name": name, "order": order, "platforms": None,
                           "timeout": None, "entries": []}
                segments.append(current)
            elif current is None:
                pass
            elif platform:
                current["platforms"] = {item.strip().lower()
                                        for item in platform.group(1).split(",") if item.strip()}
            elif timeout:
                current["timeout"] = int(timeout.group(1))
            continue
        if current is None:
            fail(f"{where}: 条目出现在任何 '# segment:' 之前: {line}")
        current["entries"].append({"where": where, "line": line})
    segments = [segment for segment in segments if segment["entries"]]
    if not segments:
        fail(f"{path}: 没有可运行的段")
    return segments


def load_set_file(path: Path, values: dict[str, str], path_prepend: list[str]) -> None:
    for number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("PATH+="):
            path_prepend.append(Path(line[len("PATH+="):]).expanduser())
            continue
        if "=" not in line:
            fail(f"{path}:{number}: 既不是 NAME=VALUE 也不是 PATH+=目录: {line}")
        name, value = line.split("=", 1)
        if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name):
            fail(f"{path}:{number}: 非法变量名 {name!r}")
        values[name] = value


def render(tokens: list[str], values: dict[str, str], where: str) -> list[str]:
    rendered: list[str] = []
    for token in tokens:
        def substitute(match: re.Match) -> str:
            name = match.group(1)
            if name not in values:
                fail(f"{where}: 未知占位符 {{{name}}}（可用: {sorted(values)}）")
            return values[name]
        rendered.append(PLACEHOLDER.sub(substitute, token))
    return rendered


def child_env(values: dict[str, str], path_prepend: list[str]) -> dict[str, str]:
    environment = {key: value for key, value in os.environ.items()
                   if not key.startswith(STRIPPED_ENV_PREFIXES)}
    if path_prepend:
        existing = environment.get("PATH", os.defpath)
        directories = [str(item) for item in path_prepend]
        environment["PATH"] = os.pathsep.join([*directories, existing])
    return environment


def main() -> None:
    parser = argparse.ArgumentParser(
        description="按清单逐条独立子进程运行 Python 集成脚本并与清单对账（零失败、零遗漏才退出 0）")
    parser.add_argument("manifest", type=Path, help="清单文件路径（如 ci-gates/python-tier1.txt）")
    parser.add_argument("--set", dest="sets", action="append", default=[], metavar="NAME=VALUE",
                        help="占位符取值（可多次，覆盖 --set-file 同名值）")
    parser.add_argument("--set-file", action="append", default=[], type=Path, metavar="FILE",
                        help="每行 NAME=VALUE 的配方文件（可多次；另支持 PATH+=目录 行）")
    parser.add_argument("--log-dir", type=Path, default=None,
                        help="每条输出的落盘目录（缺省只在控制台打印）")
    parser.add_argument("--platform", default=None, metavar="NAME",
                        help="按清单段的 '# platform:' 标记过滤（不区分大小写；无标记段全平台运行）")
    parser.add_argument("--only", action="append", default=[], metavar="SUBSTRING",
                        help="只跑「段名/脚本名」含该子串的条目（可多次，任一命中即入选）")
    parser.add_argument("--dry-run", action="store_true",
                        help="只解析清单并打印渲染后的命令，不执行")
    parser.add_argument("--timeout", type=int, default=600, metavar="SECONDS",
                        help="单条子进程超时，默认 600 秒（段内 '# timeout:' 可覆盖）")
    parser.add_argument("--python", default=sys.executable, metavar="EXE",
                        help="运行条目用的解释器（默认当前解释器）")
    args = parser.parse_args()
    if not args.manifest.is_file():
        fail(f"manifest not found: {args.manifest}")

    values: dict[str, str] = {}
    path_prepend: list[str] = []
    for file in args.set_file:
        load_set_file(file, values, path_prepend)
    for item in args.sets:
        if "=" not in item:
            fail(f"--set 需要 NAME=VALUE 形式: {item}")
        name, value = item.split("=", 1)
        values[name] = value

    segments = parse_manifest(args.manifest)
    if args.platform:
        key = args.platform.strip().lower()
        before = len(segments)
        segments = [s for s in segments if s["platforms"] is None or key in s["platforms"]]
        print(f"platform filter: {key} -> {len(segments)}/{before} segment(s)")
        if not segments:
            fail(f"no segments for platform {key}")
    planned: list[dict] = []
    for segment in segments:
        for entry in segment["entries"]:
            tokens = tokenize(entry["line"], entry["where"])
            if not tokens:
                fail(f"{entry['where']}: 空条目")
            script = Path(tokens[0])
            if not script.suffix == ".py":
                fail(f"{entry['where']}: 条目必须以 .py 脚本开头: {tokens[0]}")
            script_path = script if script.is_absolute() else REPO_ROOT / "scripts/sdk" / script
            if not script_path.is_file():
                fail(f"{entry['where']}: 脚本不存在: {script_path}")
            planned.append({"segment": segment, "script_path": script_path,
                            "argv": render(tokens[1:], values, entry["where"]),
                            "timeout": segment["timeout"] or args.timeout,
                            "where": entry["where"]})
    if args.only:
        wanted = [item.lower() for item in args.only]
        planned = [item for item in planned
                   if any(key in f"{item['segment']['name']}/{item['script_path'].stem.lower()}"
                          for key in wanted)]
        if not planned:
            fail("no entries match --only " + ", ".join(args.only))

    print(f"env passthrough (after strip {', '.join(STRIPPED_ENV_PREFIXES)}):")
    for name in sorted(values):
        print(f"  {name}={values[name]}")
    for item in path_prepend:
        print(f"  PATH+={item}")
    print(f"manifest: {len(planned)} entrie(s) to run")

    if args.dry_run:
        for item in planned:
            command = [args.python, "-B", str(item["script_path"]), *item["argv"]]
            print(f"[{item['segment']['name']}] $ {shlex.join(command)}")
        print(f"dry-run: {len(planned)} command(s), no subprocess invoked")
        return

    log_dir = None
    if args.log_dir is not None:
        log_dir = args.log_dir.resolve()
        log_dir.mkdir(parents=True, exist_ok=True)
    environment = child_env(values, path_prepend)
    results: list[dict] = []
    failures: list[str] = []
    for index, item in enumerate(planned, 1):
        segment_name = item["segment"]["name"]
        command = [args.python, "-B", str(item["script_path"]), *item["argv"]]
        print(f"[{index}/{len(planned)}] [{segment_name}] {item['script_path'].name}")
        print(f"  $ {shlex.join(command)}")
        started = time.monotonic()
        try:
            completed = subprocess.run(
                command, cwd=str(REPO_ROOT), env=environment, timeout=item["timeout"],
                capture_output=True, text=True, encoding="utf-8", errors="replace")
            returncode = completed.returncode
            output = (completed.stdout or "") + (completed.stderr or "")
        except subprocess.TimeoutExpired as expired:
            returncode = None
            output = (expired.stdout or "")
            if isinstance(output, bytes):
                output = output.decode("utf-8", "replace")
            output += (expired.stderr or "")
            if isinstance(output, bytes):
                output = output.decode("utf-8", "replace")
            output += f"\n[runner] timed out after {item['timeout']}s"
        elapsed = time.monotonic() - started
        if log_dir is not None:
            log_path = log_dir / f"{index:03d}-{segment_name}-{item['script_path'].stem}.log"
            log_path.write_text(
                "$ " + shlex.join(command) + f"\n\nexit={returncode}\n\n{output}",
                encoding="utf-8")
        status = "ok" if returncode == 0 else ("timeout" if returncode is None else "failed")
        print(f"  exit={returncode} elapsed={elapsed:.1f}s status={status}")
        if returncode != 0:
            tail = "\n".join(output.splitlines()[-40:])
            print(f"  --- output tail ---\n{tail}")
            reason = f"timed out after {item['timeout']}s" if returncode is None else f"exit={returncode}"
            failures.append(f"[{segment_name}] {item['script_path'].name}: {reason}")
        results.append({"segment": segment_name, "script": item["script_path"].name,
                        "returncode": returncode, "elapsed": elapsed, "status": status})

    print("\nreconciliation:")
    print(f"{'segment':<18} {'exit':<7} {'sec':>6}  script")
    for row in results:
        exit_text = str(row["returncode"]) if row["returncode"] is not None else "timeout"
        print(f"{row['segment']:<18} {exit_text:<7} {row['elapsed']:>6.1f}  {row['script']}")
    ok_count = sum(1 for row in results if row["status"] == "ok")
    print(f"\nplanned={len(planned)} executed={len(results)} ran_ok={ok_count} "
          f"failed={len(failures)} missing={len(planned) - len(results)}")
    if failures or len(results) != len(planned):
        print(f"\nRESULT: FAIL ({len(failures)} problem(s))")
        for item in failures:
            print(f"  - {item}")
        raise SystemExit(1)
    print("\nRESULT: PASS (planned == executed, zero failures)")


if __name__ == "__main__":
    main()
