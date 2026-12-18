"""Exercise the real Linux ARM64 SDK with an isolated test-only RKNN ABI stub."""
import os
from pathlib import Path
import platform
import re
import struct
import subprocess
import sys
import tempfile


def main(directory):
    root = Path(directory).resolve(strict=True)
    if platform.system() != "Linux" or platform.machine() != "aarch64":
        raise RuntimeError("requires Linux aarch64")
    if Path("/sys/class/devfreq/fdab0000.npu").exists():
        raise RuntimeError("requires a host without a Rockchip NPU")
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("AM_SDK_", "LD_")) and k not in
           ("MEMORY", "CLASSIFY", "TINY_BUDGET", "STUB_CASE")}
    env["LD_LIBRARY_PATH"] = str(root)
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        work = Path(tmp)
        model = work / "sample.rknn"
        model.write_bytes(b"RKNN" + bytes(12))
        ref = work / "golden.bin"
        ref.write_bytes(struct.pack("<256f", *range(256)))
        runtime = work / "librknnrt.so"

        def check(case, status, events, **extra):
            proc = subprocess.run([root / "probe", work, model, ref], cwd=work,
                                  env=dict(env, STUB_CASE=case, **extra),
                                  capture_output=True, text=True, timeout=30)
            trace = "".join(re.findall(r"^stub:(.)$", proc.stderr, re.M))
            expected = (f"SDK operation failed: {status}\n" if status
                        else "stub, no NPU")
            if (proc.returncode != int(bool(status)) or trace != events or
                    expected not in proc.stderr + proc.stdout):
                raise RuntimeError((case, proc.returncode, proc.stdout, proc.stderr))
            print(case, proc.returncode, status, trace, flush=True)

        check("missing", 1027, "")
        runtime.write_bytes(b"invalid ELF")
        check("broken", 1000, "")
        runtime.write_bytes((root / "stub.so").read_bytes())
        model.write_bytes(b"RKNN")
        check("truncated", 1000, "")
        model.write_bytes(b"RKNN" + bytes(12))
        check("init", 1000, "I")
        for case in ("runtime", "driver", "shape"):
            check(case, 1000, "ID")
        check("budget", 8, "ID", TINY_BUDGET="1")
        for case, calls in [("input", "S"), ("run", "SR"), ("get", "SRG"),
                            ("short", "SRGF"), ("release", "SRGF")]:
            check(case, 1019, "I" + calls + "D")
        check("file", 0, "I" + "SRGF" * 10 + "D")
        check("memory", 0, "I" + "SRGF" * 10 + "D", MEMORY="1")


if __name__ == "__main__":
    main(sys.argv[1])
