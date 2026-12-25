"""现场生成推理侧第三档（档 3）检查夹具：合成模型经环境变量注入给用例。

四条 OpenVINO 用例（vision-tier3.txt）经 AM_SDK_PARITY_MODEL 读取模型路径
（与 fallback_matrix 同一变量；未设时回落仓内常量路径的真实模型，行为不变）。
本脚本把 [1,3,640,640] 恒等合成模型写到 --output 夹具目录并把该路径写进配方，
默认不触碰仓内任何既有文件；目标文件已存在时拒绝写入并按非零退出。

生成期需要 onnx/numpy；测试运行期不需要。用法见 --help。
"""
import argparse
import sys
import time
from pathlib import Path

for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

REPO_ROOT = Path(__file__).resolve().parents[3]


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def build_static_640(path: Path) -> None:
    import onnx
    from onnx import TensorProto, helper

    images = helper.make_tensor_value_info(
        "images", TensorProto.FLOAT, [1, 3, 640, 640])
    out = helper.make_tensor_value_info("output0", TensorProto.FLOAT, [1, 3, 640, 640])
    graph = helper.make_graph(
        [helper.make_node("Identity", ["images"], ["output0"])],
        "static-640", [images], [out])
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    model.ir_version = 9
    onnx.checker.check_model(model)
    onnx.save(model, path)
    print(f"  {path} ([1,3,640,640] identity)")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="生成档 3 检查夹具（合成模型写夹具目录），返回环境变量配方。"
                    "注意：--recipe-file 会覆盖已有配方文件；其余目标文件已存在时拒绝写入")
    parser.add_argument("--ov-dir", type=Path, required=True,
                        help="OpenVINO 运行库目录（绝对路径；fetch-ci-runtime-openvino.py 解包目录）")
    parser.add_argument("--ort-dir", type=Path, required=True,
                        help="ORT 运行库目录（绝对路径；用于展开运行库两项）")
    parser.add_argument("--output", type=Path, default=None,
                        help="夹具目录（绝对路径；必须不存在；默认 <仓根>/.local/tests/"
                             "ci-gates/tier3-<时间戳>）")
    parser.add_argument("--recipe-file", type=Path, default=None,
                        help="把环境配方按每行 NAME=VALUE 写入该文件（直接覆盖已有文件；"
                             "可直接 source 或并入 GITHUB_ENV）")
    args = parser.parse_args()
    if not args.ov_dir.is_absolute():
        fail("--ov-dir must be an absolute path")
    if not args.ort_dir.is_absolute():
        fail("--ort-dir must be an absolute path")
    if args.output is None:
        stamp = time.strftime("%Y%m%d-%H%M%S")
        args.output = REPO_ROOT / ".local" / "tests" / "ci-gates" / f"tier3-{stamp}"
    if not args.output.is_absolute():
        fail("--output must be an absolute path")
    if args.output.exists():
        fail(f"output dir already exists: {args.output}（换新目录或在干净检出里运行）")
    args.output.mkdir(parents=True)
    model_path = args.output / "static-640.onnx"

    import numpy  # noqa: F401  生成器共同依赖，提前失败给明确报错
    import onnx  # noqa: F401

    build_static_640(model_path)

    ort_lib = "onnxruntime.dll" if sys.platform == "win32" else "libonnxruntime.so"
    recipe = {
        "AM_SDK_PARITY_MODEL": model_path,
        "AM_SDK_OPENVINO_DIR": args.ov_dir,
        "AM_RT_ORT_LIBRARY": args.ort_dir / ort_lib,
        "AM_SDK_ORT_LIBRARY": args.ort_dir / ort_lib,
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
        print(f"recipe file: {args.recipe_file}（已有同名文件被覆盖）")


if __name__ == "__main__":
    main()
