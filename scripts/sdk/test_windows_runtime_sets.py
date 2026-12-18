"""Offline tests for the local Windows runtime packager."""
import hashlib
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
