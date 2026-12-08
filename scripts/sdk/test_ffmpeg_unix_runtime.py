"""核对 unix 构建脚本的纯函数与两档配方：参数表、白名单、解析与版本换算，不触发真实构建。"""
import importlib.util
from pathlib import Path
import unittest

_PROFILES = importlib.util.spec_from_file_location(
    "ffmpeg_unix_profiles", Path(__file__).with_name("ffmpeg_unix_profiles.py"))
profiles = importlib.util.module_from_spec(_PROFILES)
_PROFILES.loader.exec_module(profiles)

_STEPS = importlib.util.spec_from_file_location(
    "ffmpeg_unix_build_steps", Path(__file__).with_name("ffmpeg_unix_build_steps.py"))
steps = importlib.util.module_from_spec(_STEPS)
_STEPS.loader.exec_module(steps)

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

ENCODE_CONFIG_SAMPLE = """
#define CONFIG_GPL 1
#define CONFIG_LIBX264 1
#define CONFIG_NONFREE 0
#define CONFIG_VERSION3 0
#define HAVE_PTHREADS 1
"""

ENCODE_COMPONENTS_SAMPLE = """
#define CONFIG_RTMP_PROTOCOL 1
#define CONFIG_FLV_MUXER 1
#define CONFIG_MP4_MUXER 1
#define CONFIG_LIBX264_ENCODER 1
"""

GOLDEN_DECODE_ARGS = [
    "--enable-shared", "--disable-static", "--disable-autodetect",
    "--disable-gpl", "--disable-nonfree", "--disable-version3",
    "--disable-programs", "--disable-doc", "--disable-avdevice",
    "--disable-avfilter", "--disable-debug", "--enable-pthreads",
    "--disable-everything", "--enable-avcodec", "--enable-avformat",
    "--enable-avutil", "--enable-swscale", "--enable-swresample", "--enable-network",
    "--enable-decoder=h264,hevc,mjpeg", "--enable-parser=h264,hevc,mjpeg",
    "--enable-demuxer=h264,hevc,mjpeg,rtsp,rtp,sdp,mov,matroska,mpegts",
    "--enable-protocol=file,tcp,udp,rtp,http",
    "--enable-bsf=h264_mp4toannexb,hevc_mp4toannexb,extract_extradata,filter_units",
]
DECODE_DEMUXER_ARG = "--enable-demuxer=h264,hevc,mjpeg,rtsp,rtp,sdp,mov,matroska,mpegts"
DECODE_PROTOCOL_ARG = "--enable-protocol=file,tcp,udp,rtp,http"
ENCODE_PROTOCOL_ARG = "--enable-protocol=file,tcp,udp,rtp,http,rtmp"
ENCODE_ADDED = ["--enable-gpl", ENCODE_PROTOCOL_ARG, "--enable-libx264",
                "--enable-encoder=libx264", "--enable-muxer=mp4,flv"]


class ConfigureOptionTests(unittest.TestCase):
    def test_decode_options_match_golden(self):
        options = profiles.profile_configure_args("decode", "/p/install")
        self.assertEqual(options, GOLDEN_DECODE_ARGS + ["--prefix=/p/install"])

    def test_decode_options_are_decode_only(self):
        options = profiles.profile_configure_args("decode", "/p/install")
        self.assertEqual(options[-1], "--prefix=/p/install")
        for token in ("--enable-shared", "--disable-static", "--disable-gpl",
                      "--enable-pthreads", "--disable-everything", "--enable-network"):
            self.assertIn(token, options)
        self.assertIn("--enable-decoder=h264,hevc,mjpeg", options)
        self.assertIn(DECODE_DEMUXER_ARG, options)
        for forbidden in ("--enable-gpl", "--enable-libx264", "--enable-schannel",
                          "--enable-w32threads", "--disable-pthreads"):
            self.assertNotIn(forbidden, options)

    def test_encode_options_equal_decode_plus_five(self):
        decode_args = profiles.profile_configure_args("decode", "/p/install")
        encode_args = profiles.profile_configure_args("encode", "/p/install")
        self.assertEqual([arg for arg in encode_args if arg not in decode_args], ENCODE_ADDED)
        self.assertEqual([arg for arg in decode_args if arg not in encode_args],
                         ["--disable-gpl", DECODE_PROTOCOL_ARG])

    def test_encode_excludes_aac_mov_tls_https(self):
        encode_args = profiles.profile_configure_args("encode", "/p/install")
        self.assertEqual([arg for arg in encode_args if "muxer" in arg],
                         [DECODE_DEMUXER_ARG, "--enable-muxer=mp4,flv"])
        self.assertEqual([arg for arg in encode_args if "protocol" in arg], [ENCODE_PROTOCOL_ARG])
        self.assertEqual([arg for arg in encode_args if "encoder" in arg],
                         ["--enable-encoder=libx264"])
        joined = " ".join(arg for arg in encode_args if arg not in GOLDEN_DECODE_ARGS)
        for forbidden in ("aac", "mov", "tls", "https", "nonfree", "version3"):
            self.assertNotIn(forbidden, joined)

    def test_profile_argument_rules(self):
        profiles.check_x264_arg("decode", None)
        profiles.check_x264_arg("encode", Path("x/x264.tar.gz"))
        with self.assertRaisesRegex(ValueError, "encode 档必须提供"):
            profiles.check_x264_arg("encode", None)
        with self.assertRaisesRegex(ValueError, "decode 档不接受"):
            profiles.check_x264_arg("decode", Path("x/x264.tar.gz"))

    def test_parser_choices_and_defaults(self):
        self.assertEqual(profiles.PROFILES, ("decode", "encode"))
        args = unix.make_parser().parse_args([])
        self.assertEqual(args.profile, "decode")
        self.assertIsNone(args.x264_archive)
        with self.assertRaises(SystemExit):
            unix.make_parser().parse_args(["--profile", "encode-only"])
        with self.assertRaises(SystemExit):
            unix.make_parser().parse_args(["--profile", "DECODE"])

    def test_linux_targets_need_no_extra_flags(self):
        for target in ("linux-x64", "linux-arm64"):
            self.assertEqual(unix.target_configure_args(target, "decode", "/p/install"),
                             profiles.profile_configure_args("decode", "/p/install"))

    def test_linux_x64_disables_x86asm_only_on_request(self):
        plain = unix.target_configure_args("linux-x64", "decode", "/p/install", disable_x86asm=False)
        self.assertNotIn("--disable-x86asm", plain)
        disabled = unix.target_configure_args("linux-x64", "decode", "/p/install", disable_x86asm=True)
        self.assertIn("--disable-x86asm", disabled)

    def test_android_options_add_cross_toolchain(self):
        options = unix.target_configure_args("android-arm64", "decode", "/p/install",
                                             tools=FAKE_TOOLS)
        for token in ("--enable-cross-compile", "--target-os=android", "--arch=aarch64",
                      "--pkg-config=false", "--cc=/t/cc", "--cxx=/t/cxx",
                      "--ar=/t/llvm-ar"):
            self.assertIn(token, options)
        self.assertNotIn("--readelf=/t/llvm-readelf", options)

    def test_android_encode_requires_host_pkg_config(self):
        options = unix.target_configure_args("android-arm64", "encode", "/p/install",
                                             tools=FAKE_TOOLS,
                                             android_pkg_config="/usr/bin/pkg-config")
        self.assertIn("--pkg-config=/usr/bin/pkg-config", options)
        self.assertNotIn("--pkg-config=false", options)
        decode_options = unix.target_configure_args("android-arm64", "decode", "/p/install",
                                                    tools=FAKE_TOOLS)
        self.assertIn("--pkg-config=false", decode_options)

    def test_encode_profile_needs_no_target_extras(self):
        for target in ("linux-x64", "linux-arm64"):
            self.assertEqual(unix.target_configure_args(target, "encode", "/p/install"),
                             profiles.profile_configure_args("encode", "/p/install"))


class X264SourceTests(unittest.TestCase):
    def test_constants_match_spec(self):
        self.assertEqual(profiles.X264_COMMIT, "c24e06c2e184345ceb33eb20a15d1024d9fd3497")
        self.assertEqual(profiles.X264_SHA256,
                         "090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689")
        self.assertEqual(profiles.X264_BUILD, 164)

    def test_configure_flags_static_pic_no_probe_inputs(self):
        options = profiles.x264_configure_args("/t/x264-install")
        self.assertEqual(options[0], "--prefix=/t/x264-install")
        for token in ("--enable-static", "--disable-shared", "--enable-pic", "--disable-cli",
                      "--disable-lavf", "--disable-swscale", "--disable-ffms",
                      "--disable-opencl"):
            self.assertIn(token, options)
        self.assertNotIn("--disable-asm", options)
        self.assertNotIn("--enable-shared", options)

    def test_android_cross_host_and_env(self):
        self.assertIn("--host=aarch64-linux-android",
                      profiles.x264_configure_args("/t/x264-install", android=True))
        self.assertEqual(profiles.x264_cross_env(FAKE_TOOLS),
                         {"CC": "/t/cc", "AR": "/t/llvm-ar",
                          "RANLIB": "/t/llvm-ranlib", "STRIP": "/t/llvm-strip"})

    def test_link_options_and_pkg_config_env(self):
        self.assertEqual(profiles.x264_link_options("/t/x264-install"),
                         ("--extra-cflags=-I/t/x264-install/include",
                          "--extra-ldflags=-L/t/x264-install/lib",
                          "--extra-libs=-lx264 -lm -lpthread -ldl"))
        self.assertEqual(profiles.x264_link_options("/t/x264-install", android=True)[2],
                         "--extra-libs=-lx264 -lm -ldl")
        pkgconfig = "/t/x264-install/lib/pkgconfig"
        self.assertEqual(profiles.x264_pkg_config_env("/t/x264-install"),
                         {"PKG_CONFIG_PATH": pkgconfig, "PKG_CONFIG_LIBDIR": pkgconfig})


class AssertionProfileTests(unittest.TestCase):
    def test_license_strings_per_profile(self):
        self.assertEqual(profiles.expected_license("decode"), "LGPL version 2.1 or later")
        self.assertEqual(profiles.expected_license("encode"), "GPL version 2 or later")

    def test_license_ids_per_profile(self):
        self.assertEqual(profiles.license_id("decode"), "LGPL-2.1-or-later")
        self.assertEqual(profiles.license_id("encode"), "GPL-2.0-or-later")

    def test_scope_text_per_profile(self):
        self.assertEqual(profiles.scope_text("decode"),
                         "H264/HEVC/MJPEG 传输与软解；无程序、无传输层加密、无硬件解码")
        self.assertEqual(profiles.scope_text("encode"),
                         "H264/HEVC/MJPEG 传输与软解；libx264 编码、MP4/FLV 封装与 RTMP 推流；"
                         "无程序、无传输层加密、无硬件编解码")

    def test_tokens_per_profile(self):
        self.assertEqual(profiles.profile_config_tokens("encode"), (
            "#define CONFIG_GPL 1", "#define CONFIG_LIBX264 1",
            "#define CONFIG_NONFREE 0", "#define CONFIG_VERSION3 0", "#define HAVE_PTHREADS 1"))
        self.assertEqual(profiles.profile_component_tokens("decode"), ())
        self.assertEqual(profiles.profile_component_tokens("encode"),
                         ("#define CONFIG_RTMP_PROTOCOL 1", "#define CONFIG_MP4_MUXER 1",
                          "#define CONFIG_FLV_MUXER 1", "#define CONFIG_LIBX264_ENCODER 1"))

    def test_encode_config_header_passes_and_reports(self):
        self.assertEqual(profiles.missing_config_tokens(ENCODE_CONFIG_SAMPLE,
                                                       profiles.ENCODE_CONFIG_TOKENS), [])
        text = ENCODE_CONFIG_SAMPLE.replace("#define HAVE_PTHREADS 1\n", "")
        self.assertEqual(profiles.missing_config_tokens(text, profiles.ENCODE_CONFIG_TOKENS),
                         ["#define HAVE_PTHREADS 1"])

    def test_component_macros_asserted_from_components_header(self):
        self.assertEqual(profiles.missing_component_tokens(
            ENCODE_COMPONENTS_SAMPLE, profiles.profile_component_tokens("encode")), [])
        text = ENCODE_COMPONENTS_SAMPLE.replace("#define CONFIG_MP4_MUXER 1\n", "")
        self.assertEqual(profiles.missing_component_tokens(
            text, profiles.profile_component_tokens("encode")), ["#define CONFIG_MP4_MUXER 1"])

    def test_missing_components_header_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "禁止降级"):
            profiles.missing_component_tokens(None, profiles.profile_component_tokens("encode"))

    def test_license_files_per_profile(self):
        self.assertEqual(profiles.license_copies("decode", "/ff"),
                         [(Path("/ff/COPYING.LGPLv2.1"), "COPYING.LGPLv2.1"),
                          (Path("/ff/LICENSE.md"), "LICENSE.md")])
        self.assertEqual(profiles.license_copies("encode", "/ff", "/x264"),
                         [(Path("/ff/COPYING.LGPLv2.1"), "COPYING.LGPLv2.1"),
                          (Path("/ff/LICENSE.md"), "LICENSE.md"),
                          (Path("/ff/COPYING.GPLv2"), "COPYING.GPLv2"),
                          (Path("/x264/COPYING"), "x264-COPYING")])

    def test_encode_record_fields_carry_x264_provenance(self):
        fields = profiles.encode_record_fields()
        self.assertEqual(set(fields), {"x264"})
        x264 = fields["x264"]
        self.assertEqual(x264["commit"], profiles.X264_COMMIT)
        self.assertEqual(x264["sha256"], profiles.X264_SHA256)
        self.assertEqual(x264["build"], 164)
        self.assertIn("静态", x264["linkage"])
        self.assertIn("libavcodec", x264["linkage"])

    def test_smoke_probes_cover_encoder_and_muxers(self):
        self.assertEqual(profiles.smoke_probes(),
                         [("avcodec", "avcodec_find_encoder_by_name", ("libx264",)),
                          ("avformat", "av_guess_format", ("mp4", None, 0)),
                          ("avformat", "av_guess_format", ("flv", None, 0))])


class ImportWhitelistTests(unittest.TestCase):
    def test_linux_core_and_loader_allowed(self):
        self.assertEqual(profiles.unexpected_imports(
            "linux-x64", ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2",
                          "librt.so.1", "ld-linux-x86-64.so.2"]), [])
        self.assertEqual(profiles.unexpected_imports(
            "linux-arm64", ["libc.so.6", "ld-linux-aarch64.so.1"]), [])

    def test_linux_rejects_compiler_runtime(self):
        self.assertEqual(profiles.unexpected_imports(
            "linux-x64", ["libc.so.6", "libgcc_s.so.1", "libstdc++.so.6"]),
            ["libgcc_s.so.1", "libstdc++.so.6"])

    def test_android_whitelist(self):
        self.assertEqual(profiles.unexpected_imports(
            "android-arm64", ["libc.so", "libm.so", "libdl.so", "liblog.so"]), [])
        self.assertEqual(profiles.unexpected_imports(
            "android-arm64", ["libc.so", "libc.so.6", "libgcc_s.so.1"]),
            ["libc.so.6", "libgcc_s.so.1"])

    def test_ffmpeg_own_sonames_are_not_compiler_runtime(self):
        sonames = {"libavutil.so.61", "libswresample.so.7", "libswscale.so.10",
                   "libavcodec.so.63", "libavformat.so.63"}
        self.assertEqual(profiles.unexpected_imports(
            "linux-x64", ["libc.so.6", "libm.so.6", "libavutil.so.61",
                          "libavcodec.so.63", "ld-linux-x86-64.so.2"], sonames=sonames), [])
        self.assertEqual(profiles.unexpected_imports(
            "android-arm64", ["libc.so", "liblog.so", "libavutil.so"],
            sonames={"libavutil.so", "libavcodec.so", "libavformat.so",
                     "libswresample.so", "libswscale.so"}), [])
        self.assertEqual(profiles.unexpected_imports(
            "linux-x64", ["libavutil.so.61", "libgcc_s.so.1"], sonames=sonames),
            ["libgcc_s.so.1"])

    def test_x264_soname_is_never_allowed(self):
        for target in ("linux-x64", "linux-arm64", "android-arm64"):
            self.assertEqual(profiles.unexpected_imports(target, ["libx264.so.164", "libx264.so"]),
                             ["libx264.so.164", "libx264.so"])


class ParsingTests(unittest.TestCase):
    def test_parse_needed_extracts_only_needed_entries(self):
        self.assertEqual(profiles.parse_needed(READELF_D_SAMPLE), ["libc.so.6", "libm.so.6"])

    def test_readelf_machine(self):
        self.assertEqual(profiles.readelf_machine(READELF_H_X64), "Advanced Micro Devices X86-64")
        self.assertEqual(profiles.readelf_machine(READELF_H_ARM), "AArch64")
        with self.assertRaisesRegex(ValueError, "Machine"):
            profiles.readelf_machine("ELF Header:\n  Class: ELF64\n")

    def test_properties_value(self):
        text = "Pkg.Desc = Android NDK\nPkg.Revision = 27.2.12479018\nPkg.Url=example\n"
        self.assertEqual(profiles.properties_value(text, "Pkg.Revision"), "27.2.12479018")
        self.assertEqual(profiles.properties_value("Pkg.Revision=27.2.12479018\n", "Pkg.Revision"),
                         "27.2.12479018")
        with self.assertRaisesRegex(ValueError, "缺失"):
            profiles.properties_value(text, "Other.Key")


class ConfigCheckTests(unittest.TestCase):
    def test_valid_config_passes(self):
        self.assertEqual(profiles.missing_config_tokens(CONFIG_SAMPLE,
                                                       profiles.DECODE_CONFIG_TOKENS), [])

    def test_violated_token_is_reported(self):
        text = CONFIG_SAMPLE.replace("#define CONFIG_GPL 0", "#define CONFIG_GPL 1")
        self.assertEqual(profiles.missing_config_tokens(text, profiles.DECODE_CONFIG_TOKENS),
                         ["#define CONFIG_GPL 0"])
        text = CONFIG_SAMPLE.replace("#define HAVE_PTHREADS 1", "")
        self.assertEqual(profiles.missing_config_tokens(text, profiles.DECODE_CONFIG_TOKENS),
                         ["#define HAVE_PTHREADS 1"])

    def test_macro_string_extraction(self):
        self.assertEqual(profiles.config_macro_string(CONFIG_SAMPLE, "FFMPEG_LICENSE"),
                         "LGPL version 2.1 or later")
        with self.assertRaisesRegex(ValueError, "缺少宏"):
            profiles.config_macro_string('#define OTHER "x"', "FFMPEG_LICENSE")

    def test_version_from_macros(self):
        self.assertEqual(profiles.version_from_macros(CONFIG_SAMPLE, "avutil"),
                         61 << 16 | 3 << 8 | 100)
        self.assertEqual(profiles.version_from_macros(CONFIG_SAMPLE, "swresample"),
                         7 << 16 | 1 << 8 | 100)
        with self.assertRaisesRegex(ValueError, "LIBAVCODEC_VERSION_MAJOR"):
            profiles.version_from_macros(CONFIG_SAMPLE, "avcodec")

    def test_version_macros_with_aligned_spacing(self):
        text = ("#define LIBAVUTIL_VERSION_MAJOR  61\n#define LIBAVUTIL_VERSION_MINOR   3\n"
                "#define LIBAVUTIL_VERSION_MICRO 100\n")
        self.assertEqual(profiles.version_from_macros(text, "avutil"), 61 << 16 | 3 << 8 | 100)


class VersionContractTests(unittest.TestCase):
    def test_major_versions_and_load_order(self):
        self.assertEqual(list(profiles.LIBRARIES),
                         ["avutil", "swresample", "swscale", "avcodec", "avformat"])
        self.assertEqual(list(profiles.LIBRARIES.values()), [61, 7, 10, 63, 63])

    def test_check_version_accepts_matching_major(self):
        profiles.check_version("avutil", 61 << 16 | 3 << 8 | 100)
        profiles.check_version("avformat", 63 << 16)
        with self.assertRaisesRegex(ValueError, "主版本不符"):
            profiles.check_version("avutil", 60 << 16)


class NeutralInstallPrefixTests(unittest.TestCase):
    def test_default_layout_and_record_shape_unchanged(self):
        args = unix.make_parser().parse_args([])
        self.assertIsNone(args.install_prefix)
        configure_prefix, stage_dir, install_dir = unix.install_layout(Path("/out"))
        self.assertEqual(configure_prefix, str(Path("/out/install")))
        self.assertIsNone(stage_dir)
        self.assertEqual(install_dir, Path("/out/install"))
        self.assertEqual(unix.install_command(None), ["make", "install"])
        self.assertEqual(unix.install_prefix_record(None), {})

    def test_explicit_prefix_swaps_configure_destdir_and_layout(self):
        configure_prefix, stage_dir, install_dir = unix.install_layout(
            Path("/out"), "/opt/framebraid/decode-linux-arm64")
        self.assertEqual(configure_prefix, "/opt/framebraid/decode-linux-arm64")
        self.assertEqual(stage_dir, Path("/out/stage"))
        self.assertEqual(install_dir, Path("/out/stage/opt/framebraid/decode-linux-arm64"))
        self.assertEqual(unix.install_command(stage_dir),
                         ["make", "install", "DESTDIR=" + str(Path("/out/stage"))])
        options = unix.target_configure_args("linux-arm64", "decode", configure_prefix)
        self.assertEqual(options, profiles.profile_configure_args("decode", configure_prefix))
        self.assertEqual(options[-1], "--prefix=/opt/framebraid/decode-linux-arm64")
        self.assertEqual(unix.install_prefix_record("/opt/framebraid/decode-linux-arm64"),
                         {"installPrefix": "/opt/framebraid/decode-linux-arm64",
                          "installPrefixNote": "二进制内嵌的 configure 命令行使用该前缀"})

    def test_relative_prefix_is_rejected(self):
        for bad in ("opt/framebraid", "./opt/framebraid", ""):
            with self.assertRaisesRegex(ValueError, "绝对路径"):
                unix.install_layout(Path("/out"), bad)


class SourceConstantTests(unittest.TestCase):
    def test_constants_reuse_windows_script(self):
        self.assertEqual(unix.load_reference().__dict__["SOURCE_COMMIT"], win.SOURCE_COMMIT)
        self.assertEqual(win.SOURCE_COMMIT, "303510f9d1")
        self.assertEqual(win.SOURCE_SHA256,
                         "5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a")


if __name__ == "__main__":
    unittest.main()
