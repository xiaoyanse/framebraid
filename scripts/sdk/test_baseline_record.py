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


class PairedDecodeTimingTests(unittest.TestCase):
    def statuses(self, sdk_obs, cv_obs, sdk_ref, cv_ref, tolerance_pct=25.0, abs_floor_ms=2.0):
        return (baseline_record.decode_timing(sdk_obs, sdk_ref, tolerance_pct, abs_floor_ms),
                baseline_record.decode_timing(cv_obs, cv_ref, tolerance_pct, abs_floor_ms))

    def test_both_arms_equally_slower_is_environment(self):
        self.assertEqual(
            baseline_record.paired_decode_timing(12.0, 16.0, 6.0, 8.0, *self.statuses(12.0, 16.0, 6.0, 8.0)),
            "env-slower")

    def test_sdk_over_limit_cv_within_is_regression(self):
        # SDK 超绝对容差（13.5>10+2.5）、对照臂没超（4.5≤4+2），比值腿即使过也不算环境差异
        self.assertEqual(
            baseline_record.paired_decode_timing(13.5, 4.5, 10.0, 4.0, *self.statuses(13.5, 4.5, 10.0, 4.0)),
            "slower")

    def test_within_absolute_tolerance_is_within(self):
        self.assertEqual(
            baseline_record.paired_decode_timing(6.5, 8.5, 6.0, 8.0, *self.statuses(6.5, 8.5, 6.0, 8.0)),
            "within")

    def test_sdk_faster_is_within(self):
        self.assertEqual(
            baseline_record.paired_decode_timing(5.0, 8.0, 6.0, 8.0, *self.statuses(5.0, 8.0, 6.0, 8.0)),
            "within")

    def test_ratio_worse_but_within_tolerance_is_environment(self):
        # sdk 6→10、cv 8→12.5：比值 0.75→0.8（+6.7%，未超 25%），两臂绝对值同超容差
        self.assertEqual(
            baseline_record.paired_decode_timing(10.0, 12.5, 6.0, 8.0, *self.statuses(10.0, 12.5, 6.0, 8.0)),
            "env-slower")

    def test_ratio_worse_over_tolerance_is_regression(self):
        # 比值 0.75→1.25（恶化 67%，超 25%）
        self.assertEqual(
            baseline_record.paired_decode_timing(15.0, 12.0, 6.0, 8.0, *self.statuses(15.0, 12.0, 6.0, 8.0)),
            "slower")

    def test_per_cell_tolerance_overrides_paired_default(self):
        # 每格绝对容差 37% 时 12.5 对参考 10 判 within（限 3.7）；按 25% 会是 slower——以每格为准
        sdk_status = baseline_record.decode_timing(12.5, 10.0, 37.0, 2.0)
        self.assertEqual(sdk_status, "within")
        self.assertEqual(
            baseline_record.paired_decode_timing(
                12.5, 8.0, 10.0, 8.0, sdk_status, baseline_record.decode_timing(8.0, 8.0, 37.0, 2.0)),
            "within")

    def test_incident_20261228_run52234202802_is_environment(self):
        # 逐门表状态用记录里每格容差（1440p 37%、2160p 38%）与 abs_floor 2.0 算出
        s1, c1 = self.statuses(12.973, 14.007, 8.268, 8.383, 37.0)
        self.assertEqual(
            baseline_record.paired_decode_timing(12.973, 14.007, 8.268, 8.383, s1, c1), "env-slower")
        s2, c2 = self.statuses(25.07, 29.66, 16.298, 17.616, 38.0)
        self.assertEqual(
            baseline_record.paired_decode_timing(25.07, 29.66, 16.298, 17.616, s2, c2), "env-slower")

    def test_custom_ratio_tolerance_pct(self):
        # 容差 70%：两臂绝对值同超容差（6+4.2=10.2／8+5.6=13.6），比值 1.25 在限 1.275 内
        self.assertEqual(
            baseline_record.paired_decode_timing(
                15.0, 14.0, 6.0, 8.0, *self.statuses(15.0, 14.0, 6.0, 8.0, 70.0, 0.0),
                ratio_tolerance_pct=70.0),
            "env-slower")

    def test_invalid_statuses_raise_value_error(self):
        for status in ("", "slower ", "Slower", "fail"):
            with self.assertRaises(ValueError):
                baseline_record.paired_decode_timing(10.0, 10.0, 6.0, 8.0, status, "within")
            with self.assertRaises(ValueError):
                baseline_record.paired_decode_timing(10.0, 10.0, 6.0, 8.0, "within", status)

    def test_invalid_inputs_raise_value_error(self):
        for value in (0, -1, float("inf"), float("nan")):
            with self.assertRaises(ValueError):
                baseline_record.paired_decode_timing(value, 10.0, 6.0, 8.0, "within", "within")
            with self.assertRaises(ValueError):
                baseline_record.paired_decode_timing(10.0, value, 6.0, 8.0, "within", "within")
            with self.assertRaises(ValueError):
                baseline_record.paired_decode_timing(10.0, 10.0, value, 8.0, "within", "within")
            with self.assertRaises(ValueError):
                baseline_record.paired_decode_timing(10.0, 10.0, 6.0, value, "within", "within")
        for tolerance in (-1, float("inf"), float("nan")):
            with self.assertRaises(ValueError):
                baseline_record.paired_decode_timing(
                    10.0, 10.0, 6.0, 8.0, "within", "within", ratio_tolerance_pct=tolerance)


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
