"""汇总计时播种原始 JSON：离散度表＋三个记录文件的建议内容；只读输入、只打印。

输入目录按 timing-seed-<平台>-<轮次> 产物名下载后传入，脚本在其内递归找
seed-<平台>-run<轮次>.json。有效轮＝节拍门（62）与解码基线门（65）退出码都
为 0，且解码基线门的结果在、ok 为真；任一不满足＝无效轮，不进计算、单列注明
是哪道门、退出码多少。notes 带 noisy: 的轮照常进计算、表上打标；--exclude
只在主线程点名剔除时用，必须同时给 --exclude-reason，剔除清单与原因在输出
最前单列。记录容差公式（出处 docs/PERFORMANCE_ACCEPTANCE.md）：
tolerance_pct = max(25, ceil((max-min)/median*100) + 10)，abs_floor_ms = 2.0；
记录文件一格一个 tolerance_pct、两臂共用，取两臂各自容差的较大者。
"""
import argparse
import json
import math
import re
import sys
from pathlib import Path
from statistics import median

PLATFORM_DEFAULT = ("windows-x64", "linux-x64", "linux-arm64")
RUNS_DEFAULT = tuple(range(1, 6))
HEIGHTS = (1440, 2160)
ARMS = ("sdk", "cv")
SPREAD_REVIEW_PCT = 40.0
ABS_FLOOR_MS = 2.0
SEED_FILE_RE = re.compile(r"^seed-(?P<platform>.+)-run(?P<run>\d+)\.json$")
RECORD_NAMES = {
    "windows-x64": "ci-recorded.json",
    "linux-x64": "ci-recorded.linux-x64.json",
    "linux-arm64": "ci-recorded.linux-arm64.json",
}


def emit(lines):
    print("\n".join(lines))


def fail(message):
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def collect(seed_dir, platforms, runs):
    """在目录内递归找 seed JSON，返回 (rounds, missing, duplicates)。"""
    rounds, duplicates = {}, []
    seen = set()
    for path in sorted(Path(seed_dir).rglob("seed-*.json")):
        match = SEED_FILE_RE.match(path.name)
        if not match or match.group("platform") not in platforms:
            continue
        run = int(match.group("run"))
        if run not in runs:
            continue
        key = (match.group("platform"), run)
        if key in seen:
            duplicates.append(str(path))
            continue
        seen.add(key)
        rounds[key] = json.loads(path.read_text(encoding="utf-8"))
    expected = {(p, r) for p in platforms for r in runs}
    missing = sorted(f"{p}:run{r}" for p, r in expected - set(rounds))
    return rounds, missing, duplicates


def round_state(data, excludes):
    """一轮的有效性与标记：无效＝任一门退出码非零或缺解码结果。

    节拍门失败的轮说明当时机器状态不对，同一轮的解码数值也不采信。
    """
    platform, run = data["platform"], int(data["run"])
    reasons = []
    for gate, label in (("gate62", "节拍门"), ("gate65", "解码基线门")):
        gate_data = data.get(gate) or {}
        if gate_data.get("exit") != 0:
            reasons.append(f"{label} exit={gate_data.get('exit')}")
    result = (data.get("gate65") or {}).get("result")
    if not (isinstance(result, dict) and result.get("ok") is True):
        reasons.append("解码基线门结果缺失或 ok 非真")
    valid = not reasons
    excluded = (platform, run) in excludes
    noisy = any(str(note).startswith("noisy:") for note in data.get("notes", []))
    return {"valid": valid, "reasons": reasons, "excluded": excluded, "noisy": noisy,
            "result": result if valid else None}


def arm_p_values(state, height, arm):
    for cell in state["result"].get("cells", []):
        if cell.get("height") == height:
            arm_data = cell.get(arm) or {}
            return arm_data.get("p50_ms"), arm_data.get("p95_ms")
    return None, None


def cell_jpeg_sha256(state, height):
    for cell in state["result"].get("cells", []):
        if cell.get("height") == height:
            return cell.get("jpeg_sha256")
    return None


def tolerance_of(values):
    med = median(values)
    spread = (max(values) - min(values)) / med * 100
    tol = max(25.0, math.ceil(spread) + 10)
    return med, spread, tol


def aggregate(platforms, rounds, excludes):
    """四格×平台的各轮 p50/p95 聚合；返回 (series, invalid_rounds, excluded_rounds)。

    series[(平台, 高度, 臂)][轮] = (p50_ms, p95_ms)。
    """
    series, invalid, excluded = {}, [], []
    jpeg = {}
    for platform in platforms:
        for run in sorted(r for (p, r) in rounds if p == platform):
            state = round_state(rounds[(platform, run)], excludes)
            tag = f"{platform}:run{run}"
            if not state["valid"]:
                invalid.append((tag, state["reasons"]))
                continue
            if state["excluded"]:
                excluded.append(tag)
                continue
            for height in HEIGHTS:
                sha = cell_jpeg_sha256(state, height)
                if sha is not None:
                    jpeg.setdefault((platform, height), set()).add(sha)
                for arm in ARMS:
                    p50, p95 = arm_p_values(state, height, arm)
                    if p50 is None:
                        continue
                    series.setdefault((platform, height, arm), {})[run] = (p50, p95)
    return series, invalid, excluded, jpeg


def render_series_table(series):
    lines = ["| 平台 | 格 | 轮数 | 各轮 p50 (ms) | 中位数 | 最小 | 最大 | 离散% | 容差% | 标记 |",
             "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"]
    for key in sorted(series):
        platform, height, arm = key
        by_run = series[key]
        values = [by_run[run][0] for run in sorted(by_run)]
        med, spread, tol = tolerance_of(values)
        marks = []
        if spread > SPREAD_REVIEW_PCT:
            marks.append(f"离散>{SPREAD_REVIEW_PCT:.0f}%，须附调查记录")
        lines.append(f"| {platform} | {height}p {arm} | {len(values)} | "
                     f"{', '.join(f'{v:.3f}' for v in values)} | {med:.3f} | "
                     f"{min(values):.3f} | {max(values):.3f} | {spread:.1f} | {tol:.0f} | "
                     f"{'；'.join(marks) if marks else ''} |")
    return lines


def render_record(platform, series, jpeg, warmup, samples, seeded_at_max,
                  dll_note, runtime_note, marked_rounds):
    cells = []
    for height in HEIGHTS:
        entry = {"height": height}
        sha = list(jpeg.get((platform, height), {None}))[0]
        if sha is not None and len(jpeg.get((platform, height), set())) > 1:
            marked_rounds.append(f"{platform} {height}p: 各轮输入 jpeg_sha256 不一致（{sha}…）")
        if sha is not None:
            entry["jpeg_sha256"] = sha
        tol = None
        tols = []
        for arm in ARMS:
            by_run = series.get((platform, height, arm), {})
            if not by_run:
                return None, f"{platform} {height}p {arm} 无有效轮"
            values = [by_run[run][0] for run in sorted(by_run)]
            p95_values = [by_run[run][1] for run in sorted(by_run)]
            med, spread, arm_tol = tolerance_of(values)
            entry[f"{arm}_p50_ms"] = round(med, 3)
            entry[f"{arm}_p95_ms"] = round(median(p95_values), 3) if all(v is not None for v in p95_values) else None
            tols.append(arm_tol)
            if spread > SPREAD_REVIEW_PCT:
                marked_rounds.append(f"{platform} {height}p {arm}: 离散 {spread:.1f}%")
        entry["tolerance_pct"] = max(tols)
        entry["abs_floor_ms"] = ABS_FLOOR_MS
        cells.append(entry)
    record = {
        "schema": "framebraid.baselines.v1",
        "recorded_at": seeded_at_max,
        "platform": platform,
        "dll": dll_note,
        "runtime": runtime_note,
        "decode": {"warmup": warmup, "samples": samples, "cells": cells},
        "exemptions": [],
    }
    return record, None


def warmup_samples_of(platform, rounds, excludes):
    """该平台有效轮的 warmup/samples；不一致返回错误文案（同一套流程才可比）。"""
    warmups, samples = set(), set()
    for run in sorted(r for (p, r) in rounds if p == platform):
        state = round_state(rounds[(platform, run)], excludes)
        if not state["valid"]:
            continue
        result = state["result"]
        warmups.add(result.get("warmup"))
        samples.add(result.get("samples"))
    if len(warmups) > 1 or len(samples) > 1:
        return (None, None,
                f"{platform}: 有效轮 warmup/samples 不一致（warmup={sorted(warmups, key=str)}, "
                f"samples={sorted(samples, key=str)}），数据不是同一套流程量出来的")
    return next(iter(warmups), None), next(iter(samples), None), None


def render(platforms, rounds, excludes, exclude_reason):
    series, invalid, excluded, jpeg = aggregate(platforms, rounds, excludes)
    lines = ["# 计时播种汇总（只出参考建议，不判红）", ""]
    # 剔除与无效轮放最前，核对时先看
    lines += ["## 剔除与无效轮", ""]
    if excluded:
        lines += [f"点名剔除轮（不进计算）：{'；'.join(excluded)}"]
        lines += [f"剔除原因：{exclude_reason}" if exclude_reason else "剔除原因：未提供"]
    else:
        lines += ["点名剔除轮：无"]
    if invalid:
        lines += ["无效轮（不进计算）：" + "；".join(
            f"{tag}（{'；'.join(reasons)}）" for tag, reasons in invalid)]
    else:
        lines += ["无效轮：无"]
    lines += ["", "## 逐格离散度", ""]
    lines += render_series_table(series)
    noisy = [f"{data['platform']}:run{int(data['run'])}" for data in rounds.values()
             if round_state(data, excludes)["noisy"]]
    lines += ["", f"noisy 轮（照常进计算）：{'；'.join(sorted(noisy)) if noisy else '无'}", ""]
    seeded_at = [data.get("seeded_at") for data in rounds.values() if data.get("seeded_at")]
    seeded_at_max = max(seeded_at) if seeded_at else "未知"
    run_urls = sorted({data.get("run_url") for data in rounds.values() if data.get("run_url")})
    lines += ["## 运行链接", ""]
    lines += [f"- {url}" for url in run_urls] or ["- 无"]
    lines += ["", f"recorded_at（取各轮 seeded_at 最大值）：{seeded_at_max}", ""]
    lines += ["## 三个记录文件的建议内容（核对后另存提交，脚本不写仓内文件）", ""]
    marked = []
    carriers = {
        "windows-x64": ("BtbN LGPL 取件钉值（fetch-ci-runtime-ffmpeg.py 现行），托管运行器",
                        "托管运行器构建（ref 见 build_ref，构建提交见 build_commit）"),
        "linux-x64": ("随版 ffmpeg-decode 档包（发布页钉哈希），托管运行器",
                      "托管运行器构建（ref 见 build_ref，构建提交见 build_commit）"),
        "linux-arm64": ("随版 ffmpeg-decode 档包（发布页钉哈希），托管运行器",
                        "托管运行器交叉构建（ref 见 build_ref，构建提交见 build_commit）"),
    }
    for platform in platforms:
        warmup, samples, problem = warmup_samples_of(platform, rounds, excludes)
        if problem:
            fail(problem)
        record, problem = render_record(platform, series, jpeg, warmup, samples,
                                        seeded_at_max, carriers[platform][1],
                                        carriers[platform][0], marked)
        lines += [f"### {RECORD_NAMES[platform]}", ""]
        if problem:
            lines += [f"（缺 {problem}，未出建议内容）", ""]
            continue
        lines += ["```json", json.dumps(record, ensure_ascii=False, indent=1), "```", ""]
    if marked:
        lines += ["离散度超 40% 的格（须附调查记录）：" + "；".join(marked), ""]
    return lines


def self_test():
    """内存合成 15 份 schema 数据，断言中位数、容差、无效轮、剔除与缺份报错。"""
    platforms = list(PLATFORM_DEFAULT)
    runs = list(RUNS_DEFAULT)
    rounds = {}
    base = {1440: 10.0, 2160: 20.0}
    for p_index, platform in enumerate(platforms):
        for run in runs:
            cells = []
            for height in HEIGHTS:
                value = base[height] + p_index + run * 0.1
                cells.append({"height": height, "jpeg_sha256": "x",
                              "sdk": {"p50_ms": value, "p95_ms": value * 1.1},
                              "cv": {"p50_ms": value * 1.2, "p95_ms": value * 1.3}})
            exit65 = 1 if (platform == "windows-x64" and run == 5) else 0
            exit62 = 1 if (platform == "linux-x64" and run == 2) else 0
            notes = ["noisy:before"] if (platform == "linux-x64" and run == 1) else []
            rounds[(platform, run)] = {
                "platform": platform, "run": run, "seeded_at": f"2026-12-27T0{run}:00:00Z",
                "run_url": f"https://example/run/{p_index}{run}", "notes": notes,
                "gate62": {"exit": exit62},
                "gate65": {"exit": exit65, "result": None if exit65 else
                           {"ok": True, "warmup": 5, "samples": 30,
                            "cells": [{"height": c["height"],
                                       "sdk": dict(c["sdk"]), "cv": dict(c["cv"])} for c in cells]}},
            }
    excludes = {("linux-arm64", 1)}
    series, invalid, excluded, jpeg = aggregate(platforms, rounds, excludes)
    invalid_map = {tag: reasons for tag, reasons in invalid}
    assert "windows-x64:run5" in invalid_map, invalid_map
    assert any("解码基线门 exit=1" in r for r in invalid_map["windows-x64:run5"]), invalid_map
    assert "linux-x64:run2" in invalid_map, invalid_map
    assert any("节拍门 exit=1" in r for r in invalid_map["linux-x64:run2"]), invalid_map
    assert excluded == ["linux-arm64:run1"], excluded
    values = [series[("windows-x64", 1440, "sdk")][r][0] for r in (1, 2, 3, 4)]
    assert median(values) == 10.25, values
    med, spread, tol = tolerance_of(values)
    assert med == 10.25 and tol == 25.0, (med, tol)
    med2, spread2, tol2 = tolerance_of([10.0, 20.0, 10.0, 10.0])
    assert tol2 == max(25.0, math.ceil(spread2) + 10) and tol2 > 25.0, (spread2, tol2)
    assert series[("linux-arm64", 1440, "sdk")].get(1) is None, "被剔除轮不进格值"
    assert all(5 not in v for (p, h, a), v in series.items() if p == "windows-x64"), "无效轮不进格值"
    error = warmup_samples_of("windows-x64", rounds, excludes)[2]
    assert error is None, error
    mismatched = dict(rounds)
    altered = dict(mismatched[("windows-x64", 1)])
    altered["gate65"] = {"exit": 0, "result": dict(altered["gate65"]["result"])}
    altered["gate65"]["result"]["samples"] = 15
    mismatched[("windows-x64", 1)] = altered
    mismatch = warmup_samples_of("windows-x64", mismatched, excludes)[2]
    assert mismatch is not None and "不一致" in mismatch, mismatch
    # 格容差＝两臂容差的较大者：sdk 臂离散大、cv 臂恒定
    big = {("windows-x64", 1440, "sdk"): {1: (10.0, 11.0), 2: (30.0, 31.0), 3: (10.0, 11.0), 4: (10.0, 11.0)},
           ("windows-x64", 1440, "cv"): {1: (12.0, 13.0), 2: (12.0, 13.0), 3: (12.0, 13.0), 4: (12.0, 13.0)},
           ("windows-x64", 2160, "sdk"): {1: (20.0, 21.0), 2: (20.0, 21.0), 3: (20.0, 21.0), 4: (20.0, 21.0)},
           ("windows-x64", 2160, "cv"): {1: (24.0, 25.0), 2: (24.0, 25.0), 3: (24.0, 25.0), 4: (24.0, 25.0)}}
    jpeg = {("windows-x64", 1440): {"x"}, ("windows-x64", 2160): {"y"}}
    marked = []
    record, problem = render_record("windows-x64", big, jpeg, 5, 30, "t", "dll-note", "runtime-note", marked)
    assert problem is None, problem
    sdk_tol = tolerance_of([10.0, 30.0, 10.0, 10.0])[2]
    cell1440 = record["decode"]["cells"][0]
    assert cell1440["tolerance_pct"] == sdk_tol, (cell1440, sdk_tol)
    lines = render(platforms, rounds, excludes, None)
    joined = "\n".join(lines)
    assert "windows-x64:run5" in joined and "节拍门 exit=1" in joined
    assert "noisy 轮" in joined and "ci-recorded.linux-x64.json" in joined
    assert "## 剔除与无效轮" in joined and "剔除原因：未提供" in joined
    missing = collect(Path("self-test-missing 目录不存在"), platforms, runs)[1]
    assert len(missing) == 15, missing
    print("self-test OK: 中位数/容差公式/格容差取两臂较大者/双门无效轮判定/"
          "warmup与samples不一致报错/点名剔除/缺份报错（不建目录） 各条通过")


def main():
    parser = argparse.ArgumentParser(
        description="汇总计时播种原始 JSON（只读输入、只打印；记录文件核对后另存提交）",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=(
            "输入目录约定：按 timing-seed-<平台>-<轮次> 产物名下载到同一目录（可含子目录），"
            "脚本递归找 seed-<平台>-run<轮次>.json。\n"
            "有效性规则：节拍门（62）与解码基线门（65）退出码都为 0 且解码结果在、ok 为真的轮"
            "才算有效；任一不满足＝无效轮，不进计算、单列注明是哪道门与退出码；"
            "notes 带 noisy: 的轮照常进计算、表上打标；--exclude 只在点名剔除时用。\n"
            "示例：python -B scripts/sdk/ci-gates/summarize-timing-seed.py --dir <采集目录>"
        ))
    parser.add_argument("--dir", type=Path, help="播种产物采集目录（递归查找 seed-*.json）")
    parser.add_argument("--platform", action="append", default=None,
                        help="平台键（可重复；缺省三平台全算）")
    parser.add_argument("--runs", default=",".join(str(r) for r in RUNS_DEFAULT),
                        help="轮次逗号列表（缺省 1,2,3,4,5）")
    parser.add_argument("--exclude", action="append", default=None,
                        help="点名剔除轮，格式 平台:轮（可重复；必须配 --exclude-reason）")
    parser.add_argument("--exclude-reason", default=None,
                        help="剔除原因文本，原样打进输出；--exclude 出现时必填")
    parser.add_argument("--self-test", action="store_true",
                        help="内存合成 15 份数据自测，不读 --dir")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    if args.dir is None:
        fail("--dir 必填（或用 --self-test）")
    platforms = tuple(args.platform) if args.platform else PLATFORM_DEFAULT
    unknown = [p for p in platforms if p not in RECORD_NAMES]
    if unknown:
        fail(f"未知平台键: {unknown}（已知：{sorted(RECORD_NAMES)}）")
    try:
        runs = tuple(int(r) for r in args.runs.split(","))
    except ValueError:
        fail(f"--runs 必须是逗号分隔整数，got: {args.runs!r}")
    excludes = set()
    if args.exclude:
        if not args.exclude_reason:
            fail("使用 --exclude 时必须给 --exclude-reason")
        for item in args.exclude:
            try:
                platform, run = item.rsplit(":", 1)
                excludes.add((platform, int(run)))
            except ValueError:
                fail(f"--exclude 格式应为 平台:轮，got: {item!r}")
        unknown = [p for p, _ in excludes if p not in RECORD_NAMES]
        if unknown:
            fail(f"--exclude 里有未知平台键: {unknown}")
    rounds, missing, duplicates = collect(args.dir, platforms, runs)
    if duplicates:
        fail(f"重复的播种 JSON（同平台同轮多份）: {duplicates}")
    if missing:
        fail(f"缺 {len(missing)} 份播种 JSON: {'；'.join(missing)}")
    absent = [f"{p}:run{r}" for p, r in sorted(excludes) if (p, r) not in rounds]
    if absent:
        fail(f"--exclude 指到的轮不在采集目录: {'；'.join(absent)}")
    emit(render(platforms, rounds, excludes, args.exclude_reason))


if __name__ == "__main__":
    main()
