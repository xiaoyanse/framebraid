"""Create synthetic RK3588 fixtures in an empty test directory (Toolkit2 2.5)."""
from pathlib import Path

import numpy as np
import onnx
import onnxruntime as ort
from onnx import TensorProto, helper, numpy_helper
from rknn.api import RKNN


def build(classify):
    rng = np.random.default_rng(41)
    prefix = "class-" if classify else ""
    name, output = ("images", "output0") if classify else ("image", "out")
    shape = [1, 3, 224, 224] if classify else [1, 3, 8, 8]
    target = [1, 1000] if classify else [1, 4, 8, 8]
    if classify:
        weights = rng.uniform(-1, 1, (1000, 3, 1, 1)).astype(np.float32)
        bias = rng.uniform(-1, 1, 1000).astype(np.float32)
        bias[41] = 8
        image = np.full(shape, 128 / 255, np.float32)
    else:
        weights = np.array([
            [.5, .125, .25], [.25, .75, -.25], [.125, .125, .75], [-.25, .375, .5]
        ], np.float32).reshape(4, 3, 1, 1)
        bias = np.arange(1, 5, dtype=np.float32)
        image = np.arange(192, dtype=np.float32).reshape(1, 8, 8, 3).transpose(0, 3, 1, 2)

    nodes = [helper.make_node("Conv", ["avg" if classify else name, "w", "b"],
                              ["out"], kernel_shape=[1, 1])]
    if classify:
        nodes.insert(0, helper.make_node("GlobalAveragePool", [name], ["avg"]))
        nodes.extend([
            helper.make_node("Flatten", ["out"], ["logits"]),
            helper.make_node("Softmax", ["logits"], [output], axis=1),
        ])
    graph = helper.make_graph(
        nodes, "fixture",
        [helper.make_tensor_value_info(name, TensorProto.FLOAT, shape)],
        [helper.make_tensor_value_info(output, TensorProto.FLOAT, target)],
        [numpy_helper.from_array(weights, "w"), numpy_helper.from_array(bias, "b")],
    )
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 12)])
    model.ir_version = 8
    path = "class.onnx" if classify else "conv.onnx"
    onnx.save(model, path)
    cpu = ort.InferenceSession(path, providers=["CPUExecutionProvider"])
    cpu.run(None, {name: image})[0].tofile("class.bin" if classify else "golden.bin")

    names = []
    for i in range(6 if classify else 12):
        sample = rng.uniform(0, 1, shape) if classify else rng.integers(0, 256, shape)
        names.append(f"{prefix}cal{i}.npy")
        np.save(names[-1], sample.astype(np.float32))
    data = prefix + "data.txt"
    Path(data).write_text("\n".join(names) + "\n", encoding="ascii")
    for mode in ("fp16", "int8"):
        api = RKNN(verbose=False)
        try:
            api.config(target_platform="rk3588", optimization_level=1)
            if api.load_onnx(model=path) != 0:
                raise RuntimeError(path)
            quant = mode == "int8"
            if api.build(do_quantization=quant, dataset=data if quant else None) != 0:
                raise RuntimeError(mode)
            if api.export_rknn(prefix + mode + ".rknn") != 0:
                raise RuntimeError(mode)
        finally:
            api.release()


if __name__ == "__main__":
    if any(Path.cwd().iterdir()):
        raise SystemExit("Run in an empty fixture directory")
    build(False)
    build(True)
