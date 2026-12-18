"""Check callback admission against an actual Vision DLL, one domain per process."""
import argparse
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "sdk/bindings/python"))
import amrt_sdk as abi
from safe_sdk import SdkError, VisionContext


def check(args):
    total, parallel, intra, expected = args.case
    with VisionContext(args.dll, [args.runtime], total_thread_budget=total,
                       infer_threads=parallel) as vision:
        with vision.load_model(args.model, "pose-yolo26-e2e-coco17-v1", intra_threads=intra) as model:
            try:
                model.enable_notifications()
            except SdkError as exc:
                if expected or exc.code != abi.AM_ERR_SDK_RESOURCE_EXHAUSTED:
                    raise
                print(total, parallel, intra, "budget enforced")
                return
            assert expected, "callback exceeded the thread budget"
            request = model.infer_encoded(args.image.read_bytes(), asynchronous=True)
            assert model.notifications.get(timeout=10)[0] == request
            with vision.fetch(request) as result:
                assert result.copy_pose()
            vision.ack(request)
            model.enable_notifications(False)
            print(total, parallel, intra, "callback delivered")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for option in ("dll", "runtime", "model", "image"):
        parser.add_argument("--" + option, type=Path, required=True)
    parser.add_argument("--case", nargs=4, type=int, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.case:
        check(args)
    else:
        # Requires at least eight available CPU threads and the reference bus image.
        for case in [(4, 0, 0, 1), (8, 0, 0, 1), (4, 4, 1, 0), (4, 3, 2, 0),
                     (2, 0, 0, 1), (1, 0, 0, 0), (5, 0, 0, 1)]:
            subprocess.run([sys.executable, "-B", __file__, *sys.argv[1:], "--case",
                            *map(str, case)], check=True, timeout=60)
