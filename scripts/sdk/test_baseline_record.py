"""基线记录平台解析的单元测试，不加载 DLL、不做测量；临时目录只落本检出的 .local/tests。"""
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "sdk" if (ROOT / "sdk").is_dir() else ROOT
sys.path.insert(0, str(SDK / "bindings/python"))
sys.path.insert(0, str(Path(__file__).resolve().parent / "baselines"))
import baseline_record


def make_temp_dir(test):
    base = ROOT / ".local" / "tests"
    base.mkdir(parents=True, exist_ok=True)
    tmp = tempfile.TemporaryDirectory(dir=base)
    test.addCleanup(tmp.cleanup)
    return Path(tmp.name)


class DecodeTimingTests(unittest.TestCase):
    def test_faster_is_diagnostic_not_failure(self):
        self.assertEqual(baseline_record.decode_timing(18.49, 27.18), "faster")
        self.assertEqual(baseline_record.decode_timing(7.5, 10), "within")
        self.assertEqual(baseline_record.decode_timing(12.5, 10), "within")

    def test_regression_keeps_relative_and_absolute_limits(self):
        self.assertEqual(baseline_record.decode_timing(12.501, 10), "slower")
        self.assertEqual(baseline_record.decode_timing(6, 4), "within")
        self.assertEqual(baseline_record.decode_timing(6.001, 4), "slower")
        self.assertEqual(baseline_record.decode_timing(11.1, 10, 10, 0), "slower")

    def test_invalid_timings_cannot_pass_as_speedups(self):
        for value in (0, -1, float("inf"), float("nan")):
            with self.assertRaises(ValueError):
                baseline_record.decode_timing(value, 10)
            with self.assertRaises(ValueError):
                baseline_record.decode_timing(10, value)


class PlatformKeyTests(unittest.TestCase):
    def test_windows_amd64_normalizes_to_x64(self):
        self.assertEqual(baseline_record.platform_key("win32", "AMD64"), "windows-x64")

    def test_linux_x86_64_normalizes_to_x64(self):
        self.assertEqual(baseline_record.platform_key("linux", "x86_64"), "linux-x64")

    def test_arm_variants_normalize_to_arm64(self):
        self.assertEqual(baseline_record.platform_key("linux", "aarch64"), "linux-arm64")
        self.assertEqual(baseline_record.platform_key("win32", "ARM64"), "windows-arm64")

    def test_android_key_passthrough(self):
        self.assertEqual(baseline_record.platform_key("android", "aarch64"), "android-arm64")

    def test_unknown_arch_kept_lowercase(self):
        self.assertEqual(baseline_record.platform_key("linux", "RiscV"), "linux-riscv")

    def test_defaults_follow_current_interpreter(self):
        key = baseline_record.platform_key()
        self.assertEqual(key, baseline_record.platform_key(sys.platform))
        self.assertTrue(key.split("-")[0] in ("windows", "linux", "android"))


class ResolveTests(unittest.TestCase):
    def test_windows_x64_returns_given_file_itself(self):
        base = make_temp_dir(self)
        given = base / "recorded.json"
        self.assertEqual(baseline_record.resolve(given, "windows-x64"), given)

    def test_sibling_record_used_when_present(self):
        base = make_temp_dir(self)
        given = base / "recorded.json"
        sibling = base / "recorded.linux-arm64.json"
        sibling.write_text("{}", encoding="utf-8")
        self.assertEqual(baseline_record.resolve(given, "linux-arm64"), sibling)

    def test_sibling_name_keeps_stem_and_suffix(self):
        base = make_temp_dir(self)
        given = base / "other.json"
        sibling = base / "other.linux-x64.json"
        sibling.write_text("{}", encoding="utf-8")
        self.assertEqual(baseline_record.resolve(given, "linux-x64"), sibling)

    def test_missing_sibling_returns_none(self):
        base = make_temp_dir(self)
        self.assertIsNone(baseline_record.resolve(base / "recorded.json", "linux-arm64"))


class LoadTests(unittest.TestCase):
    def write_record(self, payload):
        base = make_temp_dir(self)
        path = base / "recorded.json"
        path.write_text(json.dumps(payload), encoding="utf-8")
        return path

    def test_matching_platform_accepted(self):
        path = self.write_record({"platform": "linux-arm64", "cadence": {"target_ms": 100}})
        self.assertEqual(baseline_record.load(path, "linux-arm64"),
                         {"platform": "linux-arm64", "cadence": {"target_ms": 100}})

    def test_missing_platform_defaults_to_windows_x64(self):
        path = self.write_record({"schema": "framebraid.baselines.v1"})
        self.assertEqual(baseline_record.load(path, "windows-x64"),
                         {"schema": "framebraid.baselines.v1"})
        with self.assertRaises(ValueError):
            baseline_record.load(path, "linux-arm64")

    def test_platform_mismatch_raises_value_error(self):
        path = self.write_record({"platform": "windows-x64"})
        with self.assertRaises(ValueError):
            baseline_record.load(path, "linux-arm64")

    def test_unrecorded_exit_code_is_three(self):
        self.assertEqual(baseline_record.UNRECORDED_EXIT_CODE, 3)


if __name__ == "__main__":
    unittest.main()
