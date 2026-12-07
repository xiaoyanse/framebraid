"""Run a frozen consumer binding against an explicitly selected candidate DLL pair."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--baseline", default="v0.6.5")
    parser.add_argument("--dll-dir", type=Path, required=True)
    parser.add_argument("--runtime-dir", type=Path, required=True)
    parser.add_argument("--model", type=Path, required=True,
                        help="Synthetic image-dynamic.onnx from generate-batch-samples.py")
    args = parser.parse_args()
    dll_dir, runtime_dir, model_path = (p.resolve(strict=True) for p in
                                        (args.dll_dir, args.runtime_dir, args.model))
    root = Path(__file__).resolve().parents[2]
    commit = subprocess.check_output(
        ["git", "rev-parse", "--verify", "--end-of-options", args.baseline + "^{commit}"],
        cwd=root, text=True).strip()
    tests = root / ".local/tests"
    tests.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="binding-compat-", dir=tests) as tmp:
        old = Path(tmp)
        for name in ("amrt_sdk.py", "safe_sdk.py", "load_diagnostics.py"):
            data = subprocess.check_output(
                ["git", "show", commit + ":sdk/bindings/python/" + name], cwd=root)
            (old / name).write_bytes(data)
        result = subprocess.run(
            [sys.executable, "-B", str(Path(__file__).resolve()), "--",
             str(old), str(dll_dir), str(runtime_dir), str(model_path)],
            timeout=60, stdout=subprocess.PIPE, text=True)
        result.check_returncode()
        print(json.dumps({"baselineCommit": commit, **json.loads(result.stdout)}))


def smoke(old, dll_dir, runtime_dir, model_path):
    sys.path.insert(0, old)
    import amrt_sdk as a
    from safe_sdk import CameraContext, SdkError, VisionContext
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "sdk/bindings/python"))
    from library_names import library_path

    dll_dir = Path(dll_dir)
    for kind, path in ((CameraContext, library_path(dll_dir, "camera")),
                       (VisionContext, library_path(dll_dir, "vision"))):
        try:
            with kind(path):
                raise AssertionError("previous binding must be rejected by a new major library")
        except SdkError as error:
            assert error.code == a.AM_ERR_SDK_ABI_UNSUPPORTED, error.code
    print(json.dumps({"previous_binding_rejected": True, "consumerAbi": a.AM_ABI_VERSION,
                      "media": "init rejected", "vision": "init rejected"}))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--"]:
        smoke(*sys.argv[2:])
    else:
        main()
