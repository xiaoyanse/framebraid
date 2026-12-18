"""Offline tests for the local Windows runtime packager."""
import hashlib
import json
from pathlib import Path
import runpy
import tempfile
import unittest
import zipfile

from local_paths import ROOT

package = runpy.run_path(str(Path(__file__).with_name("package-windows-runtimes.py")))


class RuntimeSets(unittest.TestCase):
    def setUp(self):
        base = ROOT / ".local/tests"
        base.mkdir(parents=True, exist_ok=True)
        tmp = tempfile.TemporaryDirectory(dir=base)
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)

    def test_pin(self):
        data = b"fixture"
        (self.base / "test.dll").write_bytes(data)
        pin = package["pinned"]
        digest = hashlib.sha256(data).hexdigest()
        self.assertEqual(pin(self.base, "test.dll", digest), data)
        with self.assertRaisesRegex(ValueError, "mismatch"):
            pin(self.base, "test.dll", "0" * 64)
        with self.assertRaisesRegex(ValueError, "invalid material"):
            pin(self.base, "../test.dll", digest)

    def test_encode_sources_and_imports(self):
        lock = json.loads((package["MATERIALS"] / "windows-encode-source.json").read_bytes())
        self.assertEqual(lock["x264Sha256"], package["X264_SHA256"])
        self.assertEqual(lock["x264Commit"], package["X264_COMMIT"])
        xname = f"libx264-{package['X264_BUILD']}.dll"
        self.assertIn(xname, lock["binaries"]["avcodec-63.dll"]["imports"])
        system = {"kernel32.dll", "msvcrt.dll", "bcrypt.dll", "user32.dll", "ole32.dll", "ws2_32.dll"}
        for row in lock["binaries"].values():
            for dep in row["imports"]:
                self.assertTrue(dep.lower() in system or dep in lock["binaries"], dep)
        for name, digest in lock["recipes"].items():
            data = Path(__file__).with_name(name).read_bytes().replace(b"\r\n", b"\n")
            self.assertEqual(hashlib.sha256(data).hexdigest(), digest)

    def test_exact_members_and_contents(self):
        path = self.base / "local.zip"
        expected = {"runtime/test.dll": b"fixture", "runtime.json": b"{}"}
        with zipfile.ZipFile(path, "x") as archive:
            for name, data in expected.items():
                archive.writestr(name, data)
        verify = package["verify"]
        verify(path, expected)
        for other in ({"runtime.json": b"{}"}, dict(expected, extra=b""),
                      {**expected, "runtime/test.dll": b"other"}):
            with self.assertRaises(ValueError):
                verify(path, other)


if __name__ == "__main__":
    unittest.main()
