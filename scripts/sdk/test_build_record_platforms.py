"""构建记录平台维度取值的单元测试，只测纯函数，不执行构建。"""
import sys
import unittest
sys.dont_write_bytecode = True
import build_record_platforms as platforms


class PlatformMappingTests(unittest.TestCase):
    def test_windows_maps_to_dll_names_host_triple_and_plain_release_dir(self):
        self.assertEqual(platforms.sdk_library_names("windows"),
                         ["am_camera.dll", "am_vision.dll"])
        self.assertEqual(platforms.target_triple("windows"), "x86_64-pc-windows-msvc")
        self.assertEqual(platforms.output_subdir("windows"), "release")

    def test_linux_variants_share_so_names_with_distinct_triples(self):
        for key, triple in [("linux-x64", "x86_64-unknown-linux-gnu"),
                            ("linux-arm64", "aarch64-unknown-linux-gnu")]:
            self.assertEqual(platforms.sdk_library_names(key),
                             ["libam_camera.so", "libam_vision.so"])
            self.assertEqual(platforms.target_triple(key), triple)
            self.assertEqual(platforms.output_subdir(key), f"{triple}/release")

    def test_android_arm64_maps_to_so_names_and_ndk_triple(self):
        self.assertEqual(platforms.sdk_library_names("android-arm64"),
                         ["libam_camera.so", "libam_vision.so"])
        self.assertEqual(platforms.target_triple("android-arm64"), "aarch64-linux-android")
        self.assertEqual(platforms.output_subdir("android-arm64"), "aarch64-linux-android/release")

    def test_base_platform_normalizes_variant_keys(self):
        self.assertEqual(platforms.base_platform("windows"), "windows")
        self.assertEqual(platforms.base_platform("linux-x64"), "linux")
        self.assertEqual(platforms.base_platform("linux-arm64"), "linux")
        self.assertEqual(platforms.base_platform("android-arm64"), "android")

    def test_unknown_platform_raises_value_error(self):
        for key in ["darwin", "sunos", "linux-mips", "windows-arm64", "Windows"]:
            with self.assertRaises(ValueError):
                platforms.require_platform(key)


if __name__ == "__main__":
    unittest.main()
