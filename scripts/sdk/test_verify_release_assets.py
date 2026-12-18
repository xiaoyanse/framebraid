"""verify-release-assets 的目录比对与清单核对回归，不联网。"""

import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import unittest


spec = importlib.util.spec_from_file_location(
    "verify_release_assets", Path(__file__).with_name("verify-release-assets.py"))
verify = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verify)

FILE_DLL_A = b"MZ fake camera dll payload\n"
FILE_DLL_B = b"\x00\x01fake vision dll\x02"
FILE_RECORD = b'{"commit": "480963e"}\n'
BASE_FILES = {"am_camera.dll": FILE_DLL_A, "am_vision.dll": FILE_DLL_B, "build-record.json": FILE_RECORD}


def temp_dir():
    base = os.environ.get("PM_TMP_ROOT") or "D:/scratch"
    root = Path(base) / "014-framebraid" / "pytest"
    root.mkdir(parents=True, exist_ok=True)
    return tempfile.TemporaryDirectory(prefix="issue11-assets-", dir=str(root))


def populate(directory, files):
    directory.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (directory / name).write_bytes(data)


def write_manifest(path, lines):
    path.write_text("".join(f"{line}\n" for line in lines), encoding="ascii", newline="\n")
    return path


def digest_of(data):
    return hashlib.sha256(data).hexdigest()


class VerifyReleaseAssets(unittest.TestCase):
    def run_verify(self, release, download, manifest=None, json_output=None, version=None):
        argv = ["--release-dir", str(release), "--download-dir", str(download)]
        if version is not None:
            argv += ["--formal-version", version]
        if manifest is not None:
            argv += ["--manifest", str(manifest)]
        if json_output is not None:
            argv += ["--json", str(json_output)]
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            code = verify.main(argv)
        return code, stdout.getvalue(), stderr.getvalue()

    def base_pair(self, root, extra_release=None, extra_download=None):
        """成对目录：基础三件 + 默认清单（两 DLL 行）双份同放，缺件/多件/改字经 extra 注入。"""
        release, download = root / "release", root / "download"
        populate(release, BASE_FILES)
        populate(download, BASE_FILES)
        manifest = write_manifest(release / "SHA256SUMS.txt", [
            f"{digest_of(FILE_DLL_A)}  am_camera.dll",
            f"{digest_of(FILE_DLL_B)}  am_vision.dll",
        ])
        populate(download, {"SHA256SUMS.txt": manifest.read_bytes()})
        if extra_release:
            populate(release, extra_release)
        if extra_download:
            populate(download, extra_download)
        return release, download

    def test_formal_set(self):
        names = list(BASE_FILES) + ["FrameBraid-SDK-source-0.12.0.zip",
                                   "FrameBraid-SDK-windows-x64-0.12.0.zip"]
        for arch in ("x64", "arm64"):
            for kind in ("SDK", "Runtime-ffmpeg-decode", "Runtime-ffmpeg-encode",
                         "Runtime-onnxruntime-cpu"):
                names.append(f"FrameBraid-{kind}-linux-{arch}-0.12.0.tar.gz")
        with temp_dir() as tmp:
            root = Path(tmp)
            a, b = root / "release", root / "download"
            files = {n: n.encode() for n in names}
            files["SHA256SUMS.txt"] = "".join(
                f"{digest_of(files[n])}  {n}\n" for n in names[:2]).encode()
            populate(a, files)
            populate(b, files)
            lines = [f"{digest_of(data)}  {name}" for name, data in files.items()]

            def run(rows, version="0.12.0"):
                return self.run_verify(a, b, write_manifest(root / "all", rows), version=version)[0]

            self.assertEqual(run(lines), 0)
            self.assertEqual(run(lines, "0.12.0-rc1"), 2)
            self.assertEqual(self.run_verify(a, b, version="0.12.0")[0], 2)
            self.assertEqual(self.run_verify(a, a, root / "all", version="0.12.0")[0], 2)
            self.assertEqual(run(lines, "0.11.0"), 1)
            for rows in ([], lines[:2], lines + [lines[0]], lines[1:]):
                self.assertEqual(run(rows), 1)
            for folder in (a, b):
                populate(folder, {"extra.zip": b"x"})
            self.assertEqual(run(lines + [f"{digest_of(b'x')}  extra.zip"]), 1)
            for folder in (a, b):
                (folder / "extra.zip").unlink()
                (folder / "SHA256SUMS.txt").write_bytes(b"")
            self.assertEqual(run(lines[:-1] + [f"{digest_of(b'')}  SHA256SUMS.txt"]), 1)
            for folder in (a, b):
                populate(folder, files)
                (folder / names[-1]).unlink()
            self.assertEqual(run([line for line in lines if not line.endswith(names[-1])]), 1)

    def test_identical_directories_exit_zero_with_all_ok(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root)
            code, stdout, stderr = self.run_verify(release, download, json_output=root / "result.json")
            self.assertEqual(code, 0)
            self.assertEqual(stdout, "")
            self.assertEqual(stderr, "")
            result = json.loads((root / "result.json").read_text(encoding="utf-8"))
            self.assertTrue(result["ok"])
            self.assertEqual([entry["status"] for entry in result["files"]], ["ok"] * 4)

    def test_file_missing_from_download_exits_one(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root, extra_download={})
            (download / "am_camera.dll").unlink()
            code, stdout, stderr = self.run_verify(release, download)
            self.assertEqual(code, 1)
            self.assertTrue(stdout.startswith("FAIL"))
            self.assertIn("missing=1", stdout)
            self.assertIn("PROBLEM missing am_camera.dll", stderr)

    def test_unexpected_file_in_download_exits_one(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root, extra_download={"extra.txt": b"stray"})
            code, stdout, stderr = self.run_verify(release, download)
            self.assertEqual(code, 1)
            self.assertIn("unexpected=1", stdout)
            self.assertIn("PROBLEM unexpected extra.txt", stderr)

    def test_single_byte_flip_exits_one_with_mismatch(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            flipped = FILE_DLL_A[:-1] + bytes([FILE_DLL_A[-1] ^ 0xFF])
            release, download = self.base_pair(root, extra_download={"am_camera.dll": flipped})
            code, stdout, stderr = self.run_verify(release, download)
            self.assertEqual(code, 1)
            self.assertIn("mismatch=1", stdout)
            self.assertIn("PROBLEM mismatch am_camera.dll", stderr)

    def test_size_difference_exits_one_with_mismatch(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root, extra_download={"am_vision.dll": FILE_DLL_B[:4]})
            code, stdout, _ = self.run_verify(release, download)
            self.assertEqual(code, 1)
            self.assertIn("mismatch=1", stdout)

    def test_manifest_line_for_absent_file_exits_one(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root)
            manifest = write_manifest(root / "SHA256SUMS.txt", [f"{digest_of(FILE_DLL_A)}  ghost.dll"])
            code, _, stderr = self.run_verify(release, download, manifest=manifest)
            self.assertEqual(code, 1)
            self.assertIn("file not in release dir: ghost.dll", stderr)

    def test_manifest_hash_mismatch_exits_one(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root)
            manifest = write_manifest(root / "SHA256SUMS.txt", [f"{'0' * 64}  am_camera.dll"])
            code, _, stderr = self.run_verify(release, download, manifest=manifest)
            self.assertEqual(code, 1)
            self.assertIn("hash mismatch for am_camera.dll", stderr)

    def test_absent_directories_exit_two_without_traceback(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root)
            code, _, stderr = self.run_verify(root / "nope", download)
            self.assertEqual(code, 2)
            self.assertTrue(stderr.startswith("ERROR"))
            self.assertNotIn("Traceback", stderr)
            code, _, _ = self.run_verify(release, root / "nope")
            self.assertEqual(code, 2)

    def test_absent_manifest_exits_two(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root)
            code, _, stderr = self.run_verify(release, download, manifest=root / "absent.txt")
            self.assertEqual(code, 2)
            self.assertIn("manifest not found", stderr)

    def test_json_output_matches_contract_shape(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            release, download = self.base_pair(root)
            json_path = root / "nested" / "result.json"
            code, stdout, _ = self.run_verify(release, download, json_output=json_path)
            self.assertEqual(code, 0)
            self.assertEqual(stdout, "")
            result = json.loads(json_path.read_text(encoding="utf-8"))
            self.assertEqual(set(result), {"files", "ok"})
            for entry in result["files"]:
                self.assertEqual(set(entry), {"name", "status", "bytes", "sha256"})
                self.assertIsInstance(entry["bytes"], int)
                self.assertRegex(entry["sha256"], r"^[0-9a-f]{64}$")

    def test_manifest_writer_keeps_lf_line_endings(self):
        with temp_dir() as tmp:
            root = Path(tmp)
            manifest = write_manifest(root / "SHA256SUMS.txt", [
                f"{digest_of(FILE_DLL_A)}  am_camera.dll",
                f"{digest_of(FILE_DLL_B)}  am_vision.dll",
            ])
            raw = manifest.read_bytes()
            self.assertTrue(raw.endswith(b"\n"))
            self.assertNotIn(b"\r", raw)


if __name__ == "__main__":
    unittest.main()
