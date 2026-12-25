"""现场生成推理侧第一档（档 1）检查夹具：合成模型与四色 PNG。

包装仓内既有生成器（generate-batch-samples.py、generate-tensor-samples.py、
generate-io-boundary-inputs.py），另补 red/green/blue/yellow 四张纯色 PNG。
生成期需要 onnx/numpy；测试运行期不需要。夹具只写检查工作区目录，
不落仓不提交。用法见 --help。
"""
import argparse
import struct
import subprocess
import sys
import time
import zlib
from pathlib import Path

# 检查机控制台编码不受控（Windows 默认 cp1252），打印统一走 UTF-8，
# 打不出的字符用替换符，绝不因打印本身崩溃。
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

REPO_ROOT = Path(__file__).resolve().parents[3]
SDK_SCRIPTS = Path(__file__).resolve().parents[1]

COLORS = {
    "red": (255, 0, 0),
    "green": (0, 255, 0),
    "blue": (0, 0, 255),
    "yellow": (255, 255, 0),
}


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def png_chunk(kind: bytes, payload: bytes) -> bytes:
    return (struct.pack(">I", len(payload)) + kind + payload
            + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF))


def write_solid_png(path: Path, size: int, rgb: tuple[int, int, int]) -> None:
    row = b"\x00" + bytes(rgb) * size
    body = row * size
    header = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", header)
        + png_chunk(b"IDAT", zlib.compress(body))
        + png_chunk(b"IEND", b""))


def build_image_dynamic(path: Path) -> None:
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    images = helper.make_tensor_value_info(
        "images", TensorProto.FLOAT, ["batch", 3, 224, 224])
    out = helper.make_tensor_value_info("out0", TensorProto.FLOAT, ["batch", 9])
    mean = helper.make_node("ReduceMean", ["images"], ["mean"],
                            axes=[2, 3], keepdims=0)
    doubled = helper.make_node("Mul", ["mean", "two"], ["doubled"])
    quad = helper.make_node("Mul", ["mean", "four"], ["quad"])
    concat = helper.make_node("Concat", ["mean", "doubled", "quad"], ["out0"], axis=1)
    graph = helper.make_graph(
        [mean, doubled, quad, concat], "image-dynamic", [images], [out],
        initializer=[
            numpy_helper.from_array(np.array(2.0, dtype=np.float32), "two"),
            numpy_helper.from_array(np.array(4.0, dtype=np.float32), "four"),
        ],
    )
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    model.ir_version = 9
    meta = model.metadata_props.add()
    meta.key, meta.value = "am.sdk.batch_axis", "0"
    onnx.checker.check_model(model)
    onnx.save(model, path)
    print("  image-dynamic.onnx ([batch,3,224,224] -> [batch,9])")


def run_generator(script: str, output: Path) -> None:
    command = [sys.executable, "-B", str(SDK_SCRIPTS / script), "--output", str(output)]
    print(f"  $ {' '.join(command)}")
    result = subprocess.run(command, cwd=str(SDK_SCRIPTS),
                            capture_output=True, text=True,
                            encoding="utf-8", errors="replace")
    if result.returncode != 0:
        print(result.stdout)
        print(result.stderr, file=sys.stderr)
        fail(f"{script} exited {result.returncode}")
    print(f"  {script} ok")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="生成档 1 检查夹具（合成模型 + 四色 PNG），返回环境变量配方")
    parser.add_argument("--output", type=Path, default=None,
                        help="夹具根目录（绝对路径；默认 <仓根>/.local/tests/ci-gates/tier1-<时间戳>）。"
                             "io-boundary 生成器自身要求输出落在仓内 .local/tests 之下，"
                             "因此 --output 也必须在该目录下")
    parser.add_argument("--ort-dir", type=Path, default=None,
                        help="ORT 运行库目录（绝对路径；--recipe-file 时必填，用于展开运行库两项）")
    parser.add_argument("--recipe-file", type=Path, default=None,
                        help="把环境配方按每行 NAME=VALUE 写入该文件（可直接 source 或并入 GITHUB_ENV）")
    args = parser.parse_args()
    if args.recipe_file is not None:
        if args.ort_dir is None:
            fail("--recipe-file requires --ort-dir")
        if not args.ort_dir.is_absolute():
            fail("--ort-dir must be an absolute path")
    if args.output is None:
        stamp = time.strftime("%Y%m%d-%H%M%S")
        args.output = REPO_ROOT / ".local" / "tests" / "ci-gates" / f"tier1-{stamp}"
    if not args.output.is_absolute():
        fail("--output must be an absolute path")
    if ".local" not in args.output.parts:
        fail("generate-io-boundary-inputs.py requires output under <repo>/.local/tests")
    if args.output.exists():
        fail(f"output dir already exists: {args.output}")
    args.output.mkdir(parents=True)

    print("generating synthetic models:")
    run_generator("generate-batch-samples.py", args.output / "batch-samples")
    run_generator("generate-tensor-samples.py", args.output / "tensor-samples")
    io_out = args.output / "io-boundary"
    run_generator("generate-io-boundary-inputs.py", io_out)

    print("generating batch-image fixtures:")
    batch_image = args.output / "batch-image"
    batch_image.mkdir()
    # generate-batch-samples.py 的 image-dynamic.onnx 输入是 [batch,3,2,2]，
    # 而 FFI batch/pool e2e 按 224x224 预处理并断言 [1,9] 输出；仓内既有正确
    # 模型规格在 .local/tests/batch-image/make_fixtures.py（224 ReduceMean→
    # Concat 布局），此处按同一规格现场生成。
    build_image_dynamic(batch_image / "image-dynamic.onnx")
    for name, rgb in COLORS.items():
        write_solid_png(batch_image / f"{name}.png", 32, rgb)
        print(f"  {name}.png (32x32 solid {rgb})")

    ort_lib = "onnxruntime.dll" if sys.platform == "win32" else "libonnxruntime.so"
    ort_dir = args.ort_dir if args.ort_dir is not None else Path("<ort_runtime_dir>")
    recipe = {
        "AM_SDK_ORT_LIBRARY": ort_dir / ort_lib,
        "AM_SDK_ORT_DIR": ort_dir,
        "AM_SDK_BATCH_SAMPLE_DIR": args.output / "batch-samples",
        "AM_SDK_RAW_MODEL": args.output / "tensor-samples" / "image.onnx",
        "AM_SDK_MATMUL_MODEL": args.output / "tensor-samples" / "matmul.onnx",
        "AM_SDK_IO_BOUNDARY_DIR": io_out,
        "AM_SDK_TEST_FIXTURES": args.output,
    }
    print("\nenvironment recipe:")
    for name, value in recipe.items():
        print(f"  {name}={value}")
    if args.recipe_file is not None:
        args.recipe_file.parent.mkdir(parents=True, exist_ok=True)
        # 值统一正斜杠：文件要支持 source 导出，Windows 反斜杠会被 shell 当转义吞掉
        args.recipe_file.write_text(
            "".join(f"{name}={Path(value).as_posix()}\n" for name, value in recipe.items()),
            encoding="utf-8")
        print(f"recipe file: {args.recipe_file}")


if __name__ == "__main__":
    main()
