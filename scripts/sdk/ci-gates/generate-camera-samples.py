"""生成相机自动检查所需的合成媒体样本到新目录，并打印各环境变量应指向的路径。"""
import argparse
import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path

# 检查机控制台编码不受控（Windows 默认 cp1252），打印统一走 UTF-8，
# 打不出的字符用替换符，绝不因打印本身崩溃。
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

SEEK_FPS = 25
SEEK_FRAMES = 100
SEEK_KEYINT = 12
SEEK_TIMESTEP = 12800

JOBS = [
    ("one.h264", ["-f", "lavfi", "-i", "color=c=red:s=256x144:r=1", "-frames:v", "1",
                  "-c:v", "libx264", "-threads", "1", "-preset", "ultrafast",
                  "-tune", "zerolatency", "-f", "h264"]),
    ("one.hevc", ["-f", "lavfi", "-i", "color=c=red:s=256x144:r=1", "-frames:v", "1",
                  "-c:v", "libx265", "-x265-params", "pools=none:frame-threads=1:log-level=error",
                  "-f", "hevc"]),
    ("first-lowdelay.hevc", ["-f", "lavfi", "-i", "color=c=red:s=256x144:r=1", "-frames:v", "1",
                             "-c:v", "libx265",
                             "-x265-params", "pools=none:frame-threads=1:log-level=error:bframes=0",
                             "-f", "hevc"]),
    ("alternate-lowdelay.hevc", ["-f", "lavfi", "-i", "color=c=blue:s=128x96:r=1", "-frames:v", "1",
                                 "-c:v", "libx265",
                                 "-x265-params", "pools=none:frame-threads=1:log-level=error:bframes=0",
                                 "-f", "hevc"]),
    ("alternate.h264", ["-f", "lavfi", "-i", "color=c=blue:s=128x96:r=1", "-frames:v", "1",
                        "-c:v", "libx264", "-threads", "1", "-preset", "ultrafast",
                        "-tune", "zerolatency", "-f", "h264"]),
    ("same-size-blue.h264", ["-f", "lavfi", "-i", "color=c=blue:s=256x144:r=1", "-frames:v", "1",
                             "-c:v", "libx264", "-threads", "1", "-preset", "ultrafast",
                             "-tune", "zerolatency", "-f", "h264"]),
    ("alternate10.h264", ["-f", "lavfi", "-i", "color=c=blue:s=128x96:r=1", "-frames:v", "1",
                          "-c:v", "libx264", "-pix_fmt", "yuv420p10le", "-threads", "1",
                          "-preset", "ultrafast", "-tune", "zerolatency", "-f", "h264"]),
    ("blue-1080.h264", ["-f", "lavfi", "-i", "color=c=blue:s=1920x1080:r=1", "-frames:v", "1",
                        "-c:v", "libx264", "-threads", "1", "-preset", "ultrafast",
                        "-tune", "zerolatency", "-f", "h264"]),
    ("multi-h264.mp4", ["-f", "lavfi", "-i", "testsrc2=size=64x64:rate=6", "-frames:v", "12",
                        "-c:v", "libx264", "-threads", "1",
                        "-x264-params", "bframes=3:keyint=12:repeat-headers=1", "-f", "mp4"]),
    ("seek-sample.mp4", ["-f", "lavfi", "-i", f"testsrc2=size=320x180:rate={SEEK_FPS}",
                         "-frames:v", str(SEEK_FRAMES), "-c:v", "libx264", "-threads", "1",
                         "-x264-params",
                         f"keyint={SEEK_KEYINT}:min-keyint={SEEK_KEYINT}:scenecut=0:bframes=0:repeat-headers=1",
                         "-video_track_timescale", str(SEEK_TIMESTEP), "-f", "mp4"]),
]

ENV_MAP = [
    ("AM_SDK_CODEC_SAMPLES", "directory", None),
    ("AM_SDK_FILE_SOURCE_SAMPLE", "file", "multi-h264.mp4"),
    ("AM_SDK_H264_SAMPLE", "file", "blue-1080.h264"),
    ("AM_SDK_SEEK_SAMPLE", "file", "seek-sample.mp4"),
]


def run_ffmpeg(ffmpeg: Path, parameters: list[str], destination: Path) -> None:
    command = [str(ffmpeg), "-hide_banner", "-loglevel", "error", "-n", *parameters, str(destination)]
    try:
        subprocess.run(command, check=True, stdin=subprocess.DEVNULL)
    except subprocess.CalledProcessError as error:
        sys.exit(f"样本生成失败 {destination.name}: exit {error.returncode} {' '.join(command)}")


def sha256_of(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def ffprobe_seek_windows(ffprobe: Path, sample: Path) -> None:
    command = [str(ffprobe), "-v", "error", "-select_streams", "v:0",
               "-show_entries", "packet=pts,flags", "-of", "json", str(sample)]
    try:
        payload = json.loads(subprocess.check_output(command, text=True))
    except (subprocess.CalledProcessError, json.JSONDecodeError) as error:
        sys.exit(f"ffprobe 失败: {error}")
    keyframe_ms = []
    for packet in payload.get("packets", []):
        if "K" in packet.get("flags", ""):
            keyframe_ms.append(int(packet["pts"]) * 1000 // SEEK_TIMESTEP)
    duration_command = [str(ffprobe), "-v", "error", "-show_entries", "format=duration",
                        "-of", "json", str(sample)]
    payload = json.loads(subprocess.check_output(duration_command, text=True))
    duration_ms = round(float(payload["format"]["duration"]) * 1000)
    backward_window, forward_window, total_window = (1000, 1499), (1501, 2000), (3900, 4100)
    backward = [value for value in keyframe_ms if value <= 1500]
    forward = [value for value in keyframe_ms if value >= 1500]
    backward_hit = backward[-1] if backward else None
    forward_hit = forward[0] if forward else None
    checks = {
        "duration_in_3900_4100": total_window[0] <= duration_ms <= total_window[1],
        "backward_seek_1500_lands_in_1000_1499": backward_hit in range(1000, 1500),
        "forward_seek_1500_lands_in_1501_2000": forward_hit in range(forward_window[0], forward_window[1] + 1),
        "first_keyframe_is_0": bool(keyframe_ms) and keyframe_ms[0] == 0,
    }
    print(f"跳转样本: {sample}")
    print(f"  时长 ms: {duration_ms}（窗口 {total_window}）")
    print(f"  关键帧 ms: {keyframe_ms}")
    print(f"  后退 seek(1500) 落点: {backward_hit}（窗口 {backward_window}）")
    print(f"  前进 seek(1500) 落点: {forward_hit}（窗口 {forward_window}）")
    for name, passed in checks.items():
        print(f"  {'通过' if passed else '失败'}: {name}")
    if not all(checks.values()):
        sys.exit("跳转样本窗口断言不满足")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="生成相机自动检查样本（H.264/H.265/MP4/seek 夹具），打印各环境变量应指向的路径"
    )
    parser.add_argument("--output", required=True, type=Path, help="样本输出目录（必须是不存在的绝对路径）")
    parser.add_argument("--ffmpeg", type=Path, default=Path("ffmpeg"), help="ffmpeg 命令行路径（默认取 PATH 上的 ffmpeg）")
    parser.add_argument("--ffprobe", type=Path, default=None,
                        help="ffprobe 命令行路径（显式指定优先；默认先找 --ffmpeg 同目录，再找 PATH）；用于跳转样本窗口自检")
    parser.add_argument("--recipe-file", type=Path, default=None,
                        help="把环境变量配方按每行 NAME=VALUE 写入该文件（可直接 source 或并入 GITHUB_ENV）")
    args = parser.parse_args()
    output = args.output.resolve()
    if not args.output.is_absolute():
        sys.exit("--output 必须是绝对路径")
    if output.exists():
        sys.exit(f"输出目录已存在，不覆盖: {output}")
    output.mkdir(parents=True)
    ffmpeg = args.ffmpeg.resolve() if args.ffmpeg.is_absolute() else args.ffmpeg

    for name, parameters in JOBS:
        run_ffmpeg(ffmpeg, parameters, output / name)
    records = []
    for name, _ in JOBS:
        content = (output / name).read_bytes()
        records.append({"name": name, "bytes": len(content), "sha256": sha256_of(output / name)})
        print(f"{name}: {len(content)} bytes sha256={records[-1]['sha256']}")

    probe_name = "ffprobe.exe" if sys.platform == "win32" else "ffprobe"
    if args.ffprobe is not None:
        ffprobe = args.ffprobe
    else:
        sibling = ffmpeg.parent / probe_name
        found = shutil.which(probe_name)
        ffprobe = sibling if sibling.is_file() else (Path(found) if found else sibling)
    if ffprobe.is_file():
        ffprobe_seek_windows(ffprobe, output / "seek-sample.mp4")
    else:
        print(f"警告: 未找到 ffprobe（{ffprobe}），跳过跳转样本窗口自检；可用 --ffprobe 显式指定")

    (output / "samples.json").write_text(
        json.dumps({"files": records, "seekFps": SEEK_FPS, "seekFrames": SEEK_FRAMES,
                    "seekKeyint": SEEK_KEYINT, "seekTimescale": SEEK_TIMESTEP}, indent=2) + "\n",
        encoding="utf-8")
    for variable, kind, member in ENV_MAP:
        if kind == "directory":
            print(f"{variable}={output}")
        else:
            print(f"{variable}={output / member}")
    if args.recipe_file is not None:
        args.recipe_file.parent.mkdir(parents=True, exist_ok=True)
        # 值统一正斜杠：文件要支持 source 导出，Windows 反斜杠会被 shell 当转义吞掉
        args.recipe_file.write_text(
            "".join(
                f"{variable}={(output if kind == 'directory' else output / member).as_posix()}\n"
                for variable, kind, member in ENV_MAP),
            encoding="utf-8")
        print(f"recipe file: {args.recipe_file}")


if __name__ == "__main__":
    main()
