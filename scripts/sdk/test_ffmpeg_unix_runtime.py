"""核对 unix 构建脚本的纯函数：参数表、白名单、解析与版本换算，不触发真实构建。"""
import importlib.util
from pathlib import Path
import unittest

_UNIX = importlib.util.spec_from_file_location(
    "ffmpeg_runtime_unix", Path(__file__).with_name("build-ffmpeg-runtime-unix.py"))
unix = importlib.util.module_from_spec(_UNIX)
_UNIX.loader.exec_module(unix)

_WIN = importlib.util.spec_from_file_location(
    "ffmpeg_builder_windows", Path(__file__).with_name("build-ffmpeg-runtime.py"))
win = importlib.util.module_from_spec(_WIN)
_WIN.loader.exec_module(win)

FAKE_TOOLS = {"cc": "/t/cc", "cxx": "/t/cxx", "ar": "/t/llvm-ar", "nm": "/t/llvm-nm",
              "ranlib": "/t/llvm-ranlib", "strip": "/t/llvm-strip", "readelf": "/t/llvm-readelf"}

READELF_D_SAMPLE = """
Dynamic section at offset 0x1d8 contains 30 entries:
  Tag        Type                         Name/Value
 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]
 0x0000000000000001 (NEEDED)             Shared library: [libm.so.6]
 0x000000000000000e (SONAME)             Library soname: [libavutil.so.61]
"""

READELF_H_X64 = """
ELF Header:
  Class:                             ELF64
  Machine:                           Advanced Micro Devices X86-64
"""

READELF_H_ARM = """
ELF Header:
  Class:                             ELF64
  Machine:                           AArch64
"""

CONFIG_SAMPLE = """
#define FFMPEG_CONFIGURATION "--enable-shared --disable-static"
#define FFMPEG_LICENSE "LGPL version 2.1 or later"
#define LIBAVUTIL_VERSION_MAJOR 61
#define LIBAVUTIL_VERSION_MINOR 3
#define LIBAVUTIL_VERSION_MICRO 100
#define LIBSWRESAMPLE_VERSION_MAJOR 7
#define LIBSWRESAMPLE_VERSION_MINOR 1
#define LIBSWRESAMPLE_VERSION_MICRO 100
#define CONFIG_GPL 0
#define CONFIG_NONFREE 0
#define CONFIG_VERSION3 0
#define HAVE_PTHREADS 1
"""


class ConfigureOptionTests(unittest.TestCase):
    def test_base_options_are_decode_only(self):
        options = unix.base_configure_args("/p/install")
        self.assertEqual(options[-1], "--prefix=/p/install")
        for token in ("--enable-shared", "--disable-static", "--disable-gpl",
                      "--enable-pthreads", "--disable-everything", "--enable-network"):
            self.assertIn(token, options)
        self.assertIn("--enable-decoder=h264,hevc,mjpeg", options)
        self.assertIn("--enable-demuxer=h264,hevc,mjpeg,rtsp,rtp,sdp,mov,matroska,mpegts", options)
        for forbidden in ("--enable-gpl", "--enable-libx264", "--enable-schannel",
                          "--enable-w32threads", "--disable-pthreads"):
            self.assertNotIn(forbidden, options)

    def test_linux_targets_need_no_extra_flags(self):
        for target in ("linux-x64", "linux-arm64"):
            self.assertEqual(unix.target_configure_args(target, "/p/install"),
                             unix.base_configure_args("/p/install"))

    def test_linux_x64_disables_x86asm_only_on_request(self):
        plain = unix.target_configure_args("linux-x64", "/p/install", disable_x86asm=False)
        self.assertNotIn("--disable-x86asm", plain)
        disabled = unix.target_configure_args("linux-x64", "/p/install", disable_x86asm=True)
        self.assertIn("--disable-x86asm", disabled)

    def test_android_options_add_cross_toolchain(self):
        options = unix.target_configure_args("android-arm64", "/p/install", tools=FAKE_TOOLS)
        for token in ("--enable-cross-compile", "--target-os=android", "--arch=aarch64",
                      "--pkg-config=false", "--cc=/t/cc", "--cxx=/t/cxx",
                      "--ar=/t/llvm-ar"):
            self.assertIn(token, options)
        self.assertNotIn("--readelf=/t/llvm-readelf", options)


class ImportWhitelistTests(unittest.TestCase):
    def test_linux_core_and_loader_allowed(self):
        self.assertEqual(unix.unexpected_imports(
            "linux-x64", ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2",
                          "librt.so.1", "ld-linux-x86-64.so.2"]), [])
        self.assertEqual(unix.unexpected_imports(
            "linux-arm64", ["libc.so.6", "ld-linux-aarch64.so.1"]), [])

    def test_linux_rejects_compiler_runtime(self):
        self.assertEqual(unix.unexpected_imports(
            "linux-x64", ["libc.so.6", "libgcc_s.so.1", "libstdc++.so.6"]),
            ["libgcc_s.so.1", "libstdc++.so.6"])

    def test_android_whitelist(self):
        self.assertEqual(unix.unexpected_imports(
            "android-arm64", ["libc.so", "libm.so", "libdl.so", "liblog.so"]), [])
        self.assertEqual(unix.unexpected_imports(
            "android-arm64", ["libc.so", "libc.so.6", "libgcc_s.so.1"]),
            ["libc.so.6", "libgcc_s.so.1"])

    def test_ffmpeg_own_sonames_are_not_compiler_runtime(self):
        sonames = {"libavutil.so.61", "libswresample.so.7", "libswscale.so.10",
                   "libavcodec.so.63", "libavformat.so.63"}
        self.assertEqual(unix.unexpected_imports(
            "linux-x64", ["libc.so.6", "libm.so.6", "libavutil.so.61",
                          "libavcodec.so.63", "ld-linux-x86-64.so.2"], sonames=sonames), [])
        self.assertEqual(unix.unexpected_imports(
            "android-arm64", ["libc.so", "liblog.so", "libavutil.so"],
            sonames={"libavutil.so", "libavcodec.so", "libavformat.so",
                     "libswresample.so", "libswscale.so"}), [])
        self.assertEqual(unix.unexpected_imports(
            "linux-x64", ["libavutil.so.61", "libgcc_s.so.1"], sonames=sonames),
            ["libgcc_s.so.1"])


class ParsingTests(unittest.TestCase):
    def test_parse_needed_extracts_only_needed_entries(self):
        self.assertEqual(unix.parse_needed(READELF_D_SAMPLE), ["libc.so.6", "libm.so.6"])

    def test_readelf_machine(self):
        self.assertEqual(unix.readelf_machine(READELF_H_X64), "Advanced Micro Devices X86-64")
        self.assertEqual(unix.readelf_machine(READELF_H_ARM), "AArch64")
        with self.assertRaisesRegex(ValueError, "Machine"):
            unix.readelf_machine("ELF Header:\n  Class: ELF64\n")

    def test_properties_value(self):
        text = "Pkg.Desc = Android NDK\nPkg.Revision = 27.2.12479018\nPkg.Url=example\n"
        self.assertEqual(unix.properties_value(text, "Pkg.Revision"), "27.2.12479018")
        self.assertEqual(unix.properties_value("Pkg.Revision=27.2.12479018\n", "Pkg.Revision"),
                         "27.2.12479018")
        with self.assertRaisesRegex(ValueError, "缺失"):
            unix.properties_value(text, "Other.Key")


class ConfigCheckTests(unittest.TestCase):
    def test_valid_config_passes(self):
        self.assertEqual(unix.missing_config_tokens(CONFIG_SAMPLE), [])

    def test_violated_token_is_reported(self):
        text = CONFIG_SAMPLE.replace("#define CONFIG_GPL 0", "#define CONFIG_GPL 1")
        self.assertEqual(unix.missing_config_tokens(text), ["#define CONFIG_GPL 0"])
        text = CONFIG_SAMPLE.replace("#define HAVE_PTHREADS 1", "")
        self.assertEqual(unix.missing_config_tokens(text), ["#define HAVE_PTHREADS 1"])

    def test_macro_string_extraction(self):
        self.assertEqual(unix.config_macro_string(CONFIG_SAMPLE, "FFMPEG_LICENSE"),
                         "LGPL version 2.1 or later")
        with self.assertRaisesRegex(ValueError, "缺少宏"):
            unix.config_macro_string("#define OTHER \"x\"", "FFMPEG_LICENSE")

    def test_version_from_macros(self):
        self.assertEqual(unix.version_from_macros(CONFIG_SAMPLE, "avutil"),
                         61 << 16 | 3 << 8 | 100)
        self.assertEqual(unix.version_from_macros(CONFIG_SAMPLE, "swresample"),
                         7 << 16 | 1 << 8 | 100)
        with self.assertRaisesRegex(ValueError, "LIBAVCODEC_VERSION_MAJOR"):
            unix.version_from_macros(CONFIG_SAMPLE, "avcodec")

    def test_version_macros_with_aligned_spacing(self):
        text = ("#define LIBAVUTIL_VERSION_MAJOR  61\n#define LIBAVUTIL_VERSION_MINOR   3\n"
                "#define LIBAVUTIL_VERSION_MICRO 100\n")
        self.assertEqual(unix.version_from_macros(text, "avutil"), 61 << 16 | 3 << 8 | 100)


class VersionContractTests(unittest.TestCase):
    def test_major_versions_and_load_order(self):
        self.assertEqual(list(unix.LIBRARIES),
                         ["avutil", "swresample", "swscale", "avcodec", "avformat"])
        self.assertEqual(list(unix.LIBRARIES.values()), [61, 7, 10, 63, 63])

    def test_check_version_accepts_matching_major(self):
        unix.check_version("avutil", 61 << 16 | 3 << 8 | 100)
        unix.check_version("avformat", 63 << 16)
        with self.assertRaisesRegex(ValueError, "主版本不符"):
            unix.check_version("avutil", 60 << 16)


class SourceConstantTests(unittest.TestCase):
    def test_constants_reuse_windows_script(self):
        self.assertEqual(unix.load_reference().__dict__["SOURCE_COMMIT"], win.SOURCE_COMMIT)
        self.assertEqual(win.SOURCE_COMMIT, "303510f9d1")
        self.assertEqual(win.SOURCE_SHA256,
                         "5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a")


if __name__ == "__main__":
    unittest.main()
