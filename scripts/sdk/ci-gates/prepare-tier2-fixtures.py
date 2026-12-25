"""现场生成推理侧第二档（档 2）检查夹具：合成模型与纯色 PNG。

五类生成物（详见 scripts/sdk/ci-gates/vision-tier2.txt 段注）：
- static-640.onnx：[1,3,640,640] 恒等模型（openvino 回退矩阵 + idle_stop RAW 门）
- bad-run/gather-out-of-range.onnx：越界 Gather 运行期失败模型（selection 失败计数门）
- met2-s3/：pose 布局恒定输出模型（带 kpt 元数据）+ input.png（swap 三门 +
  preprocess 交替 JPEG 门）
- cascade-e2e/：双 detect 常量表模型 + input.png（手算锚框与断言坐标对齐）
- vocab-e2e/：Gather 常量表文本塔 + Mul 广播亲和头 + input.png

生成期需要 onnx/numpy；测试运行期不需要。夹具只写检查工作区目录，不落仓
不提交。用法见 --help。
"""
import argparse
import struct
import sys
import time
import zlib
from pathlib import Path

for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

REPO_ROOT = Path(__file__).resolve().parents[3]

# 与 crates/vision/src/decode.rs 的 KEYPOINT_NAMES 严格同序
KEYPOINTS = [
    "nose", "left_eye", "right_eye", "left_ear", "right_ear",
    "left_shoulder", "right_shoulder", "left_elbow", "right_elbow",
    "left_wrist", "right_wrist", "left_hip", "right_hip",
    "left_knee", "right_knee", "left_ankle", "right_ankle",
]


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


def save_model(model, path: Path, label: str) -> None:
    import onnx

    onnx.checker.check_model(model)
    onnx.save(model, path)
    print(f"  {path.name} ({label})")


def build_static_640(path: Path) -> None:
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    images = helper.make_tensor_value_info(
        "images", TensorProto.FLOAT, [1, 3, 640, 640])
    out = helper.make_tensor_value_info("output0", TensorProto.FLOAT, [1, 3, 640, 640])
    graph = helper.make_graph(
        [helper.make_node("Identity", ["images"], ["output0"])],
        "static-640", [images], [out])
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    model.ir_version = 9
    save_model(model, path, "[1,3,640,640] identity")


def build_bad_run(path: Path) -> None:
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    # 输入维用符号名：静态已知形状会让 ORT 在装载期解析 Shape 并拒绝越界索引；
    # 符号维使 Shape 值只在运行期可得，越界 Gather 落到真实 Run 失败。
    x = helper.make_tensor_value_info("x", TensorProto.FLOAT, ["n"])
    out = helper.make_tensor_value_info("output0", TensorProto.INT64, [1])
    graph = helper.make_graph(
        [helper.make_node("Shape", ["x"], ["shape"]),
         helper.make_node("Gather", ["shape", "index"], ["output0"])],
        "gather-out-of-range", [x], [out],
        initializer=[numpy_helper.from_array(
            np.array([3], dtype=np.int64), "index")])
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    model.ir_version = 9
    save_model(model, path, "out-of-range Gather (runtime failure)")


def build_pose_model(path: Path) -> None:
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    images = helper.make_tensor_value_info(
        "images", TensorProto.FLOAT, [1, 3, 640, 640])
    out = helper.make_tensor_value_info("output0", TensorProto.FLOAT, [1, 300, 57])
    row = np.zeros(57, dtype=np.float32)
    row[0:4] = [256.0, 256.0, 384.0, 384.0]
    row[4] = 0.5
    row[5] = 0.0
    row[6:] = np.tile(np.array([320.0, 320.0, 0.5], dtype=np.float32), 17)
    graph = helper.make_graph(
        [helper.make_node("Constant", [], ["table"],
                          value=numpy_helper.from_array(row, "table_values")),
         helper.make_node("Constant", [], ["shape"],
                          value=numpy_helper.from_array(
                              np.array([1, 300, 57], dtype=np.int64), "shape_values")),
         helper.make_node("Expand", ["table", "shape"], ["output0"])],
        "pose-constant", [images], [out])
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    model.ir_version = 9
    kpt_names = "{0: [" + ", ".join(f"'{name}'" for name in KEYPOINTS) + "]}"
    for key, value in [
        ("task", "pose"),
        ("end2end", "True"),
        ("kpt_shape", "[17, 3]"),
        ("kpt_names", kpt_names),
    ]:
        meta = model.metadata_props.add()
        meta.key, meta.value = key, value
    save_model(model, path, "[1,300,57] constant pose layout + kpt metadata")


def detect_table(rows, columns):
    """columns: anchor 列号 -> ([(class_id, 分数)], cxcywh)。返回 [rows, 8400] 表。

    类分数行：4+class_id 行写分数，其余类行 0；行 0..3 为 cxcywh 像素坐标。
    """
    import numpy as np

    table = np.zeros((1, rows, 8400), dtype=np.float32)
    for anchor, (scores, cxcywh) in columns.items():
        table[0, 0:4, anchor] = cxcywh
        for class_id, score in scores:
            table[0, 4 + class_id, anchor] = score
    return table


def build_detect_model(path: Path, name: str, table) -> None:
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    images = helper.make_tensor_value_info(
        "images", TensorProto.FLOAT, [1, 3, 640, 640])
    out = helper.make_tensor_value_info("output0", TensorProto.FLOAT, [1, 84, 8400])
    graph = helper.make_graph(
        [helper.make_node("Constant", [], ["table"],
                          value=numpy_helper.from_array(table, "table_values")),
         helper.make_node("Identity", ["table"], ["output0"])],
        name, [images], [out])
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    model.ir_version = 9
    save_model(model, path, "[1,84,8400] constant detect anchors")


def build_text_tower(path: Path) -> None:
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    table = np.zeros((8, 512), dtype=np.float32)
    for token_id, score in [(1, 0.9), (2, 0.5), (3, 0.047), (4, 0.9)]:
        table[token_id, 0] = score
    input_ids = helper.make_tensor_value_info(
        "input_ids", TensorProto.INT64, ["batch", 77])
    embeds = helper.make_tensor_value_info(
        "text_embeddings", TensorProto.FLOAT, ["batch", 512])
    graph = helper.make_graph(
        [helper.make_node("Gather", ["table", "input_ids"], ["rows"], axis=0),
         helper.make_node("Slice", ["rows", "start", "end", "axis"], ["first"]),
         helper.make_node("Squeeze", ["first", "axes"], ["text_embeddings"])],
        "text-tower", [input_ids], [embeds],
        initializer=[
            numpy_helper.from_array(table, "table"),
            numpy_helper.from_array(np.array([0], dtype=np.int64), "start"),
            numpy_helper.from_array(np.array([1], dtype=np.int64), "end"),
            numpy_helper.from_array(np.array([1], dtype=np.int64), "axis"),
            numpy_helper.from_array(np.array([1], dtype=np.int64), "axes"),
        ])
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    model.ir_version = 9
    save_model(model, path, "Gather constant text tower ([batch,77]i64->[batch,512])")


def build_affinity_head(path: Path) -> None:
    import numpy as np
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    images = helper.make_tensor_value_info(
        "images", TensorProto.FLOAT, ["batch", 3, 640, 640])
    text = helper.make_tensor_value_info(
        "text_embeddings", TensorProto.FLOAT, ["num_prompts", 512])
    out = helper.make_tensor_value_info("output0", TensorProto.FLOAT, ["rows", 8400])
    coords = np.array([[320.0], [320.0], [128.0], [128.0]], dtype=np.float32)
    graph = helper.make_graph(
        [helper.make_node("Constant", [], ["coords"],
                          value=numpy_helper.from_array(coords, "coords_values")),
         helper.make_node("Constant", [], ["ones"],
                          value=numpy_helper.from_array(
                              np.ones((1, 8400), dtype=np.float32), "ones_values")),
         helper.make_node("Mul", ["coords", "ones"], ["coord_rows"]),
         helper.make_node("Gather", ["text_embeddings", "col0"], ["scores"], axis=1),
         helper.make_node("Mul", ["scores", "ones"], ["score_rows"]),
         helper.make_node("Concat", ["coord_rows", "score_rows"], ["output0"], axis=0)],
        "affinity-head", [images, text], [out],
        initializer=[numpy_helper.from_array(
            np.array([0], dtype=np.int64), "col0")])
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    model.ir_version = 9
    save_model(model, path, "Mul broadcast affinity head ([rows,8400])")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="生成档 2 检查夹具（合成模型 + 纯色 PNG），返回环境变量配方")
    parser.add_argument("--output", type=Path, default=None,
                        help="夹具根目录（绝对路径；默认 <仓根>/.local/tests/ci-gates/"
                             "tier2-<时间戳>）")
    parser.add_argument("--ort-dir", type=Path, default=None,
                        help="ORT 运行库目录（绝对路径；--recipe-file 时必填，用于展开运行库三项）")
    parser.add_argument("--recipe-file", type=Path, default=None,
                        help="把环境配方按每行 NAME=VALUE 写入该文件（可直接 source 或并入 GITHUB_ENV）")
    args = parser.parse_args()
    if args.recipe_file is not None and args.ort_dir is None:
        fail("--recipe-file requires --ort-dir")
    if args.ort_dir is not None and not args.ort_dir.is_absolute():
        fail("--ort-dir must be an absolute path")
    if args.output is None:
        stamp = time.strftime("%Y%m%d-%H%M%S")
        args.output = REPO_ROOT / ".local" / "tests" / "ci-gates" / f"tier2-{stamp}"
    if not args.output.is_absolute():
        fail("--output must be an absolute path")
    if args.output.exists():
        fail(f"output dir already exists: {args.output}")
    args.output.mkdir(parents=True)

    import numpy  # noqa: F401  生成器共同依赖，提前失败给明确报错
    import onnx  # noqa: F401

    print("generating synthetic models:")
    build_static_640(args.output / "static-640.onnx")
    bad_run = args.output / "bad-run"
    bad_run.mkdir()
    build_bad_run(bad_run / "gather-out-of-range.onnx")
    met2 = args.output / "met2-s3"
    met2.mkdir()
    build_pose_model(met2 / "yolo26n-pose.onnx")
    cascade = args.output / "cascade-e2e"
    cascade.mkdir()
    # primary：anchor0=cx320,cy320,wh128 类3@0.9；anchor1=类7@0.8（断言只锁 box0
    # 坐标与两条计数/次序）。secondary：anchor0=cx320,cy320,128x64 类5@0.7；
    # anchor1=160,160,64x64 类6@0.1。坐标语义见
    # crates/vision/src/profiles/results.rs（cxcywh 像素、分数为原始概率）。
    build_detect_model(cascade / "primary.onnx", "cascade-primary", detect_table(84, {
        0: ([(3, 0.9)], [320.0, 320.0, 128.0, 128.0]),
        1: ([(7, 0.8)], [100.0, 100.0, 60.0, 60.0]),
    }))
    build_detect_model(cascade / "secondary.onnx", "cascade-secondary", detect_table(84, {
        0: ([(5, 0.7)], [320.0, 320.0, 128.0, 64.0]),
        1: ([(6, 0.1)], [160.0, 160.0, 64.0, 64.0]),
    }))
    vocab = args.output / "vocab-e2e"
    vocab.mkdir()
    build_text_tower(vocab / "text-tower.onnx")
    build_affinity_head(vocab / "affinity-head.onnx")
    print("generating solid PNGs:")
    for group in ("met2-s3", "cascade-e2e", "vocab-e2e"):
        png = args.output / group / "input.png"
        write_solid_png(png, 640, (128, 128, 128))
        print(f"  {group}/input.png (640x640 solid)")

    ort_lib = "onnxruntime.dll" if sys.platform == "win32" else "libonnxruntime.so"
    ort_dir = args.ort_dir if args.ort_dir is not None else Path("<ort_runtime_dir>")
    ort_file = ort_dir / ort_lib
    recipe = {
        "AM_SDK_ORT_LIBRARY": ort_file,
        "AM_RT_ORT_LIBRARY": ort_file,
        "AM_SDK_ORT_DIR": ort_dir,
        "AM_SDK_TEST_FIXTURES": args.output,
        "AM_SDK_PARITY_MODEL": args.output / "static-640.onnx",
        "AM_SDK_IDLE_STOP_MODEL": args.output / "static-640.onnx",
        "AM_SDK_BAD_RUN_MODEL": args.output / "bad-run" / "gather-out-of-range.onnx",
        "FRAMEBRAID_POSE_MODEL": args.output / "met2-s3" / "yolo26n-pose.onnx",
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
