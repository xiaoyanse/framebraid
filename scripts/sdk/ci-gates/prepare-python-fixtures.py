"""一条命令生成 python-tier1 清单所需的全部合成夹具，并写出运行配方文件。

包装既有生成器：prepare-tier1-fixtures.py（合成 ONNX 与 PNG）、
generate-camera-samples.py（H.264/H.265/MP4/seek 样本），另补清单专用样本
（frame*.h264/h265 1080p 单帧、multi-h265.mp4）与 check-mjpeg-reconnect 用
「SDK DLL + FFmpeg 运行库同目录」的装载目录。配方文件每行 NAME=VALUE
（供 run-python-gates.py --set-file 使用），另含一行 `PATH+=<GPL bin>`
给需要 ffmpeg/ffprobe 命令行的段。样本现场生成、不落仓不提交；用法见 --help。
"""
import argparse
import shutil
import subprocess
import sys
import time
from pathlib import Path

for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

REPO_ROOT = Path(__file__).resolve().parents[3]
CI_GATES = Path(__file__).resolve().parent
SDK_SCRIPTS = CI_GATES.parent

FFMPEG_DLL_NAMES = {
    "win32": [
        "avutil-61.dll", "swresample-7.dll", "swscale-10.dll",
        "avcodec-63.dll", "avformat-63.dll",
    ],
    "linux": [
        "libavutil.so.61", "libswresample.so.7", "libswscale.so.10",
        "libavcodec.so.63", "libavformat.so.63",
    ],
}[sys.platform]

CAMERA_LIB_NAME = "am_camera.dll" if sys.platform == "win32" else "libam_camera.so"

SDK_LIB_GLOB = "*.dll" if sys.platform == "win32" else "libam_*.so"

EXTRA_JOBS = [
    ("frame.h264", ["-f", "lavfi", "-i", "color=c=green:s=1920x1080:r=1", "-frames:v", "1",
                    "-c:v", "libx264", "-threads", "1", "-preset", "ultrafast",
                    "-tune", "zerolatency", "-f", "h264"]),
    ("frame.h265", ["-f", "lavfi", "-i", "color=c=green:s=1920x1080:r=1", "-frames:v", "1",
                    "-c:v", "libx265", "-x265-params", "pools=none:frame-threads=1:log-level=error",
                    "-f", "hevc"]),
    ("frame-main.h265", ["-f", "lavfi", "-i", "color=c=blue:s=1920x1080:r=1", "-frames:v", "1",
                         "-c:v", "libx265", "-x265-params", "pools=none:frame-threads=1:log-level=error",
                         "-f", "hevc"]),
    ("frame-main10.h265", ["-f", "lavfi", "-i", "color=c=blue:s=1920x1080:r=1", "-frames:v", "1",
                           "-c:v", "libx265", "-pix_fmt", "yuv420p10le",
                           "-x265-params", "pools=none:frame-threads=1:log-level=error",
                           "-f", "hevc"]),
    ("multi-h265.mp4", ["-f", "lavfi", "-i", "testsrc2=size=64x64:rate=6", "-frames:v", "12",
                        "-c:v", "libx265", "-threads", "1",
                        "-x265-params",
                        "pools=none:frame-threads=1:log-level=error:bframes=3:keyint=12:repeat-headers=1",
                        "-f", "mp4"]),
]


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def run(command: list[str]) -> None:
    print(f"  $ {Path(command[0]).name} {' '.join(command[1:])}")
    result = subprocess.run(command, capture_output=True, text=True,
                            encoding="utf-8", errors="replace")
    if result.returncode != 0:
        print(result.stdout)
        print(result.stderr, file=sys.stderr)
        fail(f"{Path(command[0]).name} exited {result.returncode}")


def run_ffmpeg(ffmpeg: Path, parameters: list[str], destination: Path) -> None:
    command = [str(ffmpeg), "-hide_banner", "-loglevel", "error", "-n",
               *parameters, str(destination)]
    result = subprocess.run(command, capture_output=True, text=True,
                            encoding="utf-8", errors="replace", stdin=subprocess.DEVNULL)
    if result.returncode != 0:
        fail(f"样本生成失败 {destination.name}: exit {result.returncode}\n{result.stderr}")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="生成 python-tier1 清单夹具（合成模型/相机样本/MJPEG 装载目录）并写运行配方")
    parser.add_argument("--ort-dir", required=True, type=Path,
                        help="ONNX Runtime CPU 运行库目录（绝对路径）")
    parser.add_argument("--ffmpeg-lgpl-dir", required=True, type=Path,
                        help="FFmpeg LGPL 档运行库目录（绝对路径）")
    parser.add_argument("--ffmpeg-gpl-dir", required=True, type=Path,
                        help="FFmpeg GPL 档运行库目录（绝对路径）")
    parser.add_argument("--ffmpeg-bin", required=True, type=Path,
                        help="ffmpeg/ffprobe 命令行目录（绝对路径，GPL 档 bin）")
    parser.add_argument("--dll-dir", required=True, type=Path,
                        help="双 DLL 来源目录（绝对路径；其中 DLL 会被复制进夹具目录）")
    parser.add_argument("--mediamtx", required=True, type=Path,
                        help="MediaMTX 服务可执行文件路径（绝对路径）")
    parser.add_argument("--output", type=Path, default=None,
                        help="夹具根目录（绝对路径；默认 <仓根>/.local/tests/gates-python-<时间戳>，"
                             "须在仓内 .local/tests 之下，目录必须尚不存在）")
    parser.add_argument("--recipe-file", required=True, type=Path,
                        help="把 run-python-gates.py --set-file 配方写入该文件")
    args = parser.parse_args()

    inputs = {"--ort-dir": args.ort_dir, "--ffmpeg-lgpl-dir": args.ffmpeg_lgpl_dir,
              "--ffmpeg-gpl-dir": args.ffmpeg_gpl_dir, "--ffmpeg-bin": args.ffmpeg_bin,
              "--dll-dir": args.dll_dir, "--mediamtx": args.mediamtx}
    for flag, path in inputs.items():
        if not path.is_absolute():
            fail(f"{flag} 必须是绝对路径: {path}")
        if flag == "--mediamtx":
            if not path.is_file():
                fail(f"{flag} 文件不存在: {path}")
        elif flag != "--ffmpeg-bin" and not path.is_dir():
            fail(f"{flag} 目录不存在: {path}")
    ffmpeg_cli = args.ffmpeg_bin / ("ffmpeg.exe" if sys.platform == "win32" else "ffmpeg")
    if not ffmpeg_cli.is_file():
        fail(f"缺 ffmpeg 命令行: {ffmpeg_cli}")

    if args.output is None:
        stamp = time.strftime("%Y%m%d-%H%M%S")
        args.output = REPO_ROOT / ".local" / "tests" / "gates-python" / f"run-{stamp}"
    if not args.output.is_absolute():
        fail("--output 必须是绝对路径")
    if ".local" not in args.output.parts or "tests" not in args.output.parts:
        fail("输出必须落在仓内 .local/tests 之下（多个被测脚本按 .local 边界取输出目录）")
    if args.output.exists():
        fail(f"输出目录已存在，不覆盖: {args.output}")
    args.output.mkdir(parents=True)
    args.recipe_file.parent.mkdir(parents=True, exist_ok=True)

    print("generating inference fixtures (tier-1 wrapper):")
    run([sys.executable, "-B", str(CI_GATES / "prepare-tier1-fixtures.py"),
         "--output", str(args.output / "inference"), "--ort-dir", str(args.ort_dir)])

    print("generating camera samples (GPL CLI):")
    samples = args.output / "camera-samples"
    cli = "ffmpeg.exe" if sys.platform == "win32" else "ffmpeg"
    run([sys.executable, "-B", str(CI_GATES / "generate-camera-samples.py"),
         "--output", str(samples), "--ffmpeg", str(args.ffmpeg_bin / cli)])
    for name, parameters in EXTRA_JOBS:
        run_ffmpeg(ffmpeg_cli, parameters, samples / name)
        print(f"  {name}: {(samples / name).stat().st_size} bytes")

    print("preparing DLL directories:")
    dlls = args.output / "dlls" / "release"
    dlls.mkdir(parents=True)
    for dll in sorted(args.dll_dir.glob(SDK_LIB_GLOB)):
        shutil.copyfile(dll, dlls / dll.name)
        print(f"  copied {dll.name}")
    mjpeg = args.output / "mjpeg-dlls"
    mjpeg.mkdir()
    for name in [CAMERA_LIB_NAME, *FFMPEG_DLL_NAMES]:
        source = args.dll_dir / name
        if not source.is_file():
            source = args.ffmpeg_lgpl_dir / name
        if not source.is_file():
            fail(f"MJPEG 装载目录缺件 {name}（--dll-dir 与 --ffmpeg-lgpl-dir 都没有）")
        shutil.copyfile(source, mjpeg / name)
        print(f"  copied {name}")

    evidence = REPO_ROOT / ".local" / "evidence" / "gates-python" / args.output.name
    evidence.mkdir(parents=True)
    recipe = {
        "dll_dir": dlls,
        "mjpeg_dll": mjpeg,
        "mjpeg_lib": mjpeg / CAMERA_LIB_NAME,
        "mediamtx_bin": args.mediamtx,
        "ort_dir": args.ort_dir,
        "ffmpeg_lgpl": args.ffmpeg_lgpl_dir,
        "ffmpeg_gpl": args.ffmpeg_gpl_dir,
        "tensor_dir": args.output / "inference" / "tensor-samples",
        "batch_dir": args.output / "inference" / "batch-samples",
        "batch_image_dir": args.output / "inference" / "batch-image",
        "codec_samples": samples,
        "work": args.output / "run-work",
        "evidence": evidence,
    }
    lines = [f"{name}={path.as_posix()}" for name, path in recipe.items()]
    lines.append(f"PATH+={args.ffmpeg_bin.as_posix()}")
    args.recipe_file.write_text("\n".join(lines) + "\n", encoding="utf-8")
    (args.output / "run-work").mkdir()
    print("\nrecipe:")
    for line in lines:
        print(f"  {line}")
    print(f"recipe file: {args.recipe_file}")


if __name__ == "__main__":
    main()
