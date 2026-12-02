"""两个动态库文件名取值助手的单元测试，不加载 DLL；数据单源为 sdk/bindings/library-names.json。"""
import sys
import unittest
import unittest.mock
from pathlib import Path
sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "sdk" if (ROOT / "sdk").is_dir() else ROOT
sys.path.insert(0, str(SDK / "bindings/python"))
import library_names


class LibraryNameTests(unittest.TestCase):
    def test_windows_names_match_cargo_cdylib_output(self):
        self.assertEqual(library_names.library_name("camera", "windows"), "am_camera.dll")
        self.assertEqual(library_names.library_name("vision", "windows"), "am_vision.dll")

    def test_linux_names_add_lib_prefix_and_so_suffix(self):
        self.assertEqual(library_names.library_name("camera", "linux"), "libam_camera.so")
        self.assertEqual(library_names.library_name("vision", "linux"), "libam_vision.so")

    def test_android_shares_linux_naming(self):
        self.assertEqual(library_names.library_name("camera", "android"), "libam_camera.so")
        self.assertEqual(library_names.library_name("vision", "android"), "libam_vision.so")

    def test_sys_platform_aliases_resolve(self):
        for alias, key in [("win32", "windows"), ("linux", "linux")]:
            self.assertEqual(library_names.platform_key(alias), key)
            self.assertEqual(library_names.library_name("camera", alias),
                             library_names.library_name("camera", key))

    def test_default_platform_follows_current_interpreter(self):
        self.assertEqual(library_names.platform_key(), library_names.platform_key(sys.platform))
        self.assertEqual(library_names.library_name("vision"),
                         library_names.library_name("vision", sys.platform))

    def test_unknown_key_raises_key_error(self):
        with self.assertRaises(KeyError):
            library_names.library_name("encoder")

    def test_unknown_platform_raises_value_error(self):
        with self.assertRaises(ValueError):
            library_names.platform_key("darwin")
        with self.assertRaises(ValueError):
            library_names.library_name("camera", "sunos")

    def test_library_path_joins_dll_dir(self):
        path = library_names.library_path(Path("bin"), "camera", "windows")
        self.assertEqual(path, Path("bin") / "am_camera.dll")

    def test_add_dll_directory_windows_returns_closable_handle(self):
        handle = library_names.add_dll_directory(Path(__file__).resolve().parent)
        self.assertTrue(callable(getattr(handle, "close", None)))
        handle.close()

    def test_add_dll_directory_non_windows_returns_noop_handle(self):
        with unittest.mock.patch("sys.platform", "linux"):
            handle = library_names.add_dll_directory("any/nonexistent/path")
        self.assertIsInstance(handle, library_names._NoDirectoryHandle)
        self.assertIsNone(handle.close())


if __name__ == "__main__":
    unittest.main()
