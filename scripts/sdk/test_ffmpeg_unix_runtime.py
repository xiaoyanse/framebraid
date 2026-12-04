"""核对 unix 构建脚本的纯函数与三档配方：参数表、白名单、解析与版本换算，不触发真实构建。"""
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest

_PROFILES = importlib.util.spec_from_file_location(
    "ffmpeg_unix_profiles", Path(__file__).with_name("ffmpeg_unix_profiles.py"))
profiles = importlib.util.module_from_spec(_PROFILES)
_PROFILES.loader.exec_module(profiles)

_STEPS = importlib.util.spec_from_file_location(
    "ffmpeg_unix_build_steps", Path(__file__).with_name("ffmpeg_unix_build_steps.py"))
steps = importlib.util.module_from_spec(_STEPS)
_STEPS.loader.exec_module(steps)

_CHAIN = importlib.util.spec_from_file_location(
    "ffmpeg_tls_chain", Path(__file__).with_name("ffmpeg_tls_chain.py"))
chain = importlib.util.module_from_spec(_CHAIN)
_CHAIN.loader.exec_module(chain)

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
TLS_PROTOCOL_ARG = "--enable-protocol=file,tcp,udp,rtp,http,https,tls"
TLS_ADDED = [TLS_PROTOCOL_ARG, "--enable-gnutls"]

GNUTLS_SHA256 = "7e2d258071f5db9620aa7ff34259331d004f7beafa3eb18560cfaf60acfbf02a"
NETTLE_SHA256 = "fe9ff51cb1f2abb5e65a6b8c10a92da0ab5ab6eaf26e7fc2b675c45f1fb519b5"
LIBTASN1_SHA256 = "1d8a444a223cc5464240777346e125de51d8e6abf0b8bac742ac84609167dc87"
GMP_SHA256 = "a3c2b80201b89e68616f4ad30bc66aee4927c3ce50e33929ca819d5c43538898"
LGPL_V2_TEXT_SHA256 = "20e50fe7aae3e56378ebf0417d9de904f55a0e61e4df315333e632a4d3555d95"
LGPL_V3_TEXT_SHA256 = "a853c2ffec17057872340eee242ae4d96cbf2b520ae27d903e1b2fef1a5f9d1c"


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
        self.assertEqual(profiles.PROFILES, ("decode", "encode", "tls"))
        args = unix.make_parser().parse_args([])
        self.assertEqual(args.profile, "decode")
        self.assertIsNone(args.x264_archive)
        self.assertIsNone(args.tls_archives)
        with self.assertRaises(SystemExit):
            unix.make_parser().parse_args(["--profile", "encode-only"])
        with self.assertRaises(SystemExit):
            unix.make_parser().parse_args(["--profile", "DECODE"])

    def test_tls_options_equal_decode_plus_two(self):
        decode_args = profiles.profile_configure_args("decode", "/p/install")
        tls_args = profiles.profile_configure_args("tls", "/p/install")
        self.assertEqual([arg for arg in tls_args if arg not in decode_args], TLS_ADDED)
        self.assertEqual([arg for arg in decode_args if arg not in tls_args], [DECODE_PROTOCOL_ARG])
        self.assertEqual([arg for arg in tls_args if "protocol" in arg], [TLS_PROTOCOL_ARG])
        self.assertEqual(tls_args[tls_args.index(TLS_PROTOCOL_ARG) + 1], "--enable-gnutls")

    def test_tls_options_stay_ungpl_and_disable_x86asm_free(self):
        tls_args = profiles.profile_configure_args("tls", "/p/install")
        for token in ("--disable-gpl", "--disable-nonfree", "--disable-version3"):
            self.assertIn(token, tls_args)
        self.assertNotIn("--enable-gpl", tls_args)
        self.assertNotIn("--disable-x86asm", tls_args)
        self.assertNotIn("--enable-libx264", tls_args)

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


class TlsChainConstantTests(unittest.TestCase):
    def test_source_pins_match_measured_archives(self):
        self.assertEqual(profiles.TLS_ARCHIVE_NAMES,
                         {"gnutls": "gnutls-3.8.14.tar.xz", "nettle": "nettle_3.10.2.orig.tar.gz",
                          "libtasn1": "libtasn1-4.21.0.tar.gz", "gmp": "gmp-6.3.0.tar.xz"})
        self.assertEqual(profiles.TLS_ARCHIVE_SHA256,
                         {"gnutls": GNUTLS_SHA256, "nettle": NETTLE_SHA256,
                          "libtasn1": LIBTASN1_SHA256, "gmp": GMP_SHA256})
        self.assertEqual(profiles.GNUTLS_VERSION, "3.8.14")
        self.assertEqual(profiles.NETTLE_VERSION, "3.10.2")
        self.assertEqual(profiles.LIBTASN1_VERSION, "4.21.0")
        self.assertEqual(profiles.GMP_VERSION, "6.3.0")
        self.assertEqual(profiles.TLS_SOURCE_TOP_DIRS["nettle"], "nettle-3.10.2")
        self.assertEqual(profiles.TLS_SOURCE_TOP_DIRS["gnutls"], "gnutls-3.8.14")

    def test_chain_library_majors_match_sonames(self):
        self.assertEqual(list(profiles.TLS_CHAIN_LIBRARIES),
                         ["libtasn1", "libnettle", "libhogweed", "libgnutls"])
        self.assertEqual(list(profiles.TLS_CHAIN_LIBRARIES.values()), [6, 8, 6, 30])
        self.assertEqual(profiles.GMP_SONAME_MAJOR, 10)
        self.assertEqual(profiles.TLS_LICENSE_SOURCE_OF,
                         {"libtasn1": "libtasn1", "libnettle": "nettle",
                          "libhogweed": "nettle", "libgnutls": "gnutls", "libgmp": "gmp"})

    def test_license_texts_pinned_per_component(self):
        self.assertEqual(profiles.TLS_LICENSE_TEXTS["gnutls"],
                         ("COPYING.LESSERv2", "gnutls-COPYING.LESSERv2", LGPL_V2_TEXT_SHA256))
        self.assertEqual(profiles.TLS_LICENSE_TEXTS["nettle"],
                         ("COPYING.LESSERv3", "nettle-COPYING.LESSERv3", LGPL_V3_TEXT_SHA256))
        self.assertEqual(profiles.TLS_LICENSE_TEXTS["libtasn1"],
                         ("COPYING.LESSERv2", "libtasn1-COPYING.LESSERv2", LGPL_V2_TEXT_SHA256))
        self.assertEqual(profiles.GMP_LICENSE_TEXT,
                         ("COPYING.LESSERv3", "gmp-COPYING.LESSERv3", LGPL_V3_TEXT_SHA256))
        self.assertEqual(profiles.tls_license_text_target("gmp"), profiles.GMP_LICENSE_TEXT)

    def test_configure_args_pin_libdir_and_trust_store(self):
        for component in ("libtasn1", "nettle", "gnutls"):
            options = profiles.tls_chain_configure_args(component, "/t/tls-install")
            self.assertEqual(options[:2], ["--prefix=/t/tls-install", "--libdir=/t/tls-install/lib"])
        gnutls = profiles.tls_chain_configure_args("gnutls", "/t/tls-install")
        for token in ("--with-included-unistring", "--without-p11-kit", "--without-idn",
                      "--disable-guile", "--disable-doc", "--disable-tools", "--disable-cxx",
                      "--disable-libdane",
                      "--with-default-trust-store-file=/etc/ssl/certs/ca-certificates.crt"):
            self.assertIn(token, gnutls)
        self.assertNotIn("--enable-mini-gmp", gnutls)
        nettle = profiles.tls_chain_configure_args("nettle", "/t/tls-install")
        for token in ("--disable-documentation", "--disable-example"):
            self.assertIn(token, nettle)
        tasn1 = profiles.tls_chain_configure_args("libtasn1", "/t/tls-install")
        self.assertIn("--disable-doc", tasn1)
        self.assertEqual(len(tasn1), 3)

    def test_record_fields_shape(self):
        source = profiles.tls_record_fields("source")
        self.assertEqual(source["gmpRoute"], "source")
        names = [entry["name"] for entry in source["tlsChain"]]
        self.assertEqual(names, ["libtasn1", "nettle", "hogweed", "gnutls", "gmp"])
        gmp = source["tlsChain"][-1]
        self.assertEqual(gmp["sha256"], GMP_SHA256)
        self.assertEqual(gmp["licenseFile"], "gmp-COPYING.LESSERv3")
        system = profiles.tls_record_fields("system", "6.2.1")
        self.assertEqual(system["gmpRoute"], "system")
        gmp = system["tlsChain"][-1]
        self.assertEqual(gmp["version"], "6.2.1")
        self.assertIsNone(gmp["sha256"])
        self.assertIn("不随运行库分发", gmp["license"])
        for entry in source["tlsChain"][:4]:
            self.assertIn(entry["sha256"], (GNUTLS_SHA256, NETTLE_SHA256, LIBTASN1_SHA256))
            self.assertTrue(entry["licenseFile"])


class TlsGuardTests(unittest.TestCase):
    def test_experimental_android_requires_pinned_archive_and_clean_build(self):
        parser = unix.make_parser()
        base = ["--profile", "tls", "--target", "android-arm64", "--source-archive", "ffmpeg",
                "--output-root", "output", "--tls-archives", "tls", "--experimental-android-tls"]
        for options in ([], ["--ndk-archive", "ndk.zip", "--api", "29"],
                        ["--ndk-archive", "ndk.zip", "--resume"],
                        ["--ndk-archive", "ndk.zip", "--ndk", "unpacked"]):
            with self.subTest(options=options), self.assertRaisesRegex(ValueError, "API 30"):
                unix.build(parser.parse_args(base + options))
        with self.assertRaisesRegex(ValueError, "只用于 tls 档 android-arm64"):
            unix.build(parser.parse_args(base + ["--target", "linux-x64"]))

    def test_experimental_android_rejects_altered_ndk_before_unpack(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            archive = root / "ndk.zip"
            archive.write_bytes(b"altered input")
            with self.assertRaisesRegex(ValueError, "NDK r27c 归档 SHA-256"):
                unix.android_tls.unpack_ndk(archive, root, root / "commands.jsonl")
            self.assertFalse((root / "ndk").exists())

    def test_tls_archive_argument_rules(self):
        profiles.check_tls_archive_arg("tls", Path("t/archives"))
        profiles.check_tls_archive_arg("decode", None)
        profiles.check_tls_archive_arg("encode", None)
        with self.assertRaisesRegex(ValueError, "tls 档必须提供"):
            profiles.check_tls_archive_arg("tls", None)
        with self.assertRaisesRegex(ValueError, "decode 档不接受"):
            profiles.check_tls_archive_arg("decode", Path("t/archives"))

    def test_tls_rejects_x264_archive(self):
        profiles.check_x264_arg("tls", None)
        with self.assertRaisesRegex(ValueError, "tls 档不接受"):
            profiles.check_x264_arg("tls", Path("x/x264.tar.gz"))

    def test_tls_refuses_android_arm64(self):
        profiles.check_tls_target("tls", "linux-x64")
        profiles.check_tls_target("tls", "linux-arm64")
        profiles.check_tls_target("decode", "android-arm64")
        with self.assertRaisesRegex(ValueError, "未经验证"):
            profiles.check_tls_target("tls", "android-arm64")

    def test_tls_forbids_disabling_x86_assembly(self):
        profiles.check_tls_x86asm("tls", False)
        profiles.check_tls_x86asm("decode", True)
        with self.assertRaisesRegex(ValueError, "禁止 --disable-x86asm"):
            profiles.check_tls_x86asm("tls", True)

    def test_gmp_route_decision_boundary(self):
        self.assertEqual(profiles.gmp_route("6.2.1"), "system")
        self.assertEqual(profiles.gmp_route("6.2"), "system")
        self.assertEqual(profiles.gmp_route("6.3.0"), "system")
        self.assertEqual(profiles.gmp_route("6.1.2"), "source")
        self.assertEqual(profiles.gmp_route("5.9"), "source")
        self.assertEqual(profiles.gmp_route(None), "source")
        with self.assertRaisesRegex(ValueError, "无法解析"):
            profiles.parse_gmp_version("six.two")
        with self.assertRaisesRegex(ValueError, "无法解析"):
            profiles.parse_gmp_version("")


class TlsChainStagingTests(unittest.TestCase):
    def test_native_source_gmp_search_paths_precede_inherited_flags(self):
        prefix = Path("/build/private prefix")
        parent = {"CPPFLAGS": "-DTEST", "LDFLAGS": "-pthread", "LD_LIBRARY_PATH": "/existing"}
        env = chain.native_source_gmp_environment(prefix, parent)
        self.assertTrue(env["CPPFLAGS"].startswith("'-I"))
        self.assertTrue(env["CPPFLAGS"].endswith("' -DTEST"))
        self.assertTrue(env["LDFLAGS"].endswith("' -pthread"))
        self.assertEqual(env["LD_LIBRARY_PATH"], os.pathsep.join((str(prefix / "lib"), "/existing")))
        self.assertEqual(parent["CPPFLAGS"], "-DTEST")

    def test_absolute_rpath_and_runpath_are_detected(self):
        dynamic = ("0x0 (NEEDED) Shared library: [libgmp.so.10]\n"
                   "0x1 (RUNPATH) Library runpath: [$ORIGIN:/temporary/prefix/lib]\n"
                   "0x2 (RPATH) Library rpath: [/second/prefix/lib]")
        self.assertEqual(chain.absolute_search_paths(dynamic), ["/temporary/prefix/lib", "/second/prefix/lib"])
        self.assertEqual(chain.absolute_search_paths("0x1 (RUNPATH) Library runpath: [$ORIGIN]"), [])

    def test_native_relink_removes_only_the_exact_staging_pair(self):
        pair = ["-Wl,-rpath", "-Wl,/fixture/lib"]
        other = ["-Wl,-rpath", "-Wl,$ORIGIN"]
        self.assertEqual(chain.without_staging_rpath(["gcc", *pair, "-lgmp", *pair, *other], "/fixture/lib"),
                         ["gcc", "-lgmp", *other])

    @staticmethod
    def write_chain_install(root):
        install_lib = root / "lib"
        install_lib.mkdir()
        reals = {"libgnutls": "libgnutls.so.30.43.0", "libnettle": "libnettle.so.8.11",
                 "libhogweed": "libhogweed.so.6.11", "libtasn1": "libtasn1.so.6.6.5",
                 "libgmp": "libgmp.so.10.5.0"}
        for name, real in reals.items():
            (install_lib / real).write_bytes(b"\x7fELF" + name.encode())
        return install_lib, reals

    def test_stage_copies_real_files_and_creates_soname_links(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            install_lib, reals = self.write_chain_install(root)
            runtime_dir = root / "runtime"
            staged = chain.stage_tls_chain(install_lib, runtime_dir, include_gmp=True)
            self.assertEqual(staged, {name: real for name, real in reals.items()})
            for name, real in staged.items():
                self.assertFalse((runtime_dir / real).is_symlink())
                self.assertTrue((runtime_dir / real).is_file())
            self.assertEqual(chain.chain_symlink_names(staged),
                             ["libgmp.so.10", "libtasn1.so.6", "libnettle.so.8",
                              "libhogweed.so.6", "libgnutls.so.30"])
            self.assertEqual(chain.stage_tls_chain(install_lib, runtime_dir, include_gmp=True), staged)
            for soname in chain.chain_symlink_names(staged):
                library = soname.split(".so.", 1)[0]
                link = runtime_dir / soname
                self.assertTrue(link.is_symlink())
                self.assertEqual(link.resolve(strict=True), runtime_dir / reals[library])
            listing = sorted(path.name for path in runtime_dir.iterdir())
            self.assertEqual(listing, sorted(list(reals.values()) + chain.chain_symlink_names(staged)))

    def test_stage_without_gmp_omits_gmp_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            install_lib, reals = self.write_chain_install(root)
            runtime_dir = root / "runtime"
            staged = chain.stage_tls_chain(install_lib, runtime_dir, include_gmp=False)
            self.assertNotIn("libgmp", staged)
            listing = sorted(path.name for path in runtime_dir.iterdir())
            self.assertEqual(sorted(list(staged.values()) + chain.chain_symlink_names(staged)), listing)

    def test_stage_fails_on_missing_chain_library(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            install_lib, reals = self.write_chain_install(root)
            (install_lib / reals["libgnutls"]).unlink()
            with self.assertRaisesRegex(ValueError, "数量不符"):
                chain.stage_tls_chain(install_lib, root / "runtime", include_gmp=False)

    def test_stage_order_puts_gmp_first(self):
        staged = {"libgnutls": "libgnutls.so.30.43.0", "libnettle": "libnettle.so.8.11",
                  "libhogweed": "libhogweed.so.6.11", "libtasn1": "libtasn1.so.6.6.5",
                  "libgmp": "libgmp.so.10.5.0"}
        self.assertEqual(chain.chain_stage_order(staged),
                         ["libgmp", "libtasn1", "libnettle", "libhogweed", "libgnutls"])
        del staged["libgmp"]
        self.assertEqual(chain.chain_stage_order(staged),
                         ["libtasn1", "libnettle", "libhogweed", "libgnutls"])

    def test_chain_closure_allows_staged_and_system_gmp_only(self):
        staged = {"libgnutls": "libgnutls.so.30.43.0", "libnettle": "libnettle.so.8.11",
                  "libhogweed": "libhogweed.so.6.11", "libtasn1": "libtasn1.so.6.6.5"}
        self.assertEqual(chain.chain_import_problems(
            "linux-x64", ["libc.so.6", "ld-linux-x86-64.so.2", "libgmp.so.10",
                          "libtasn1.so.6", "libhogweed.so.6", "libnettle.so.8"], staged), [])
        self.assertEqual(chain.chain_import_problems(
            "linux-x64", ["libc.so.6", "libgmp.so.10"], {"libgmp": "libgmp.so.10.5.0"}), [])
        problems = chain.chain_import_problems(
            "linux-x64", ["libc.so.6", "libgmp.so.10", "libunistring.so.5",
                          "libstdc++.so.6"], staged)
        self.assertEqual(problems, ["libunistring.so.5", "libstdc++.so.6"])
        self.assertEqual(chain.chain_import_problems(
            "linux-arm64", ["libc.so.6", "ld-linux-aarch64.so.1", "libtasn1.so.6"],
            {"libtasn1": "libtasn1.so.6.6.5"}), [])

    def test_copy_license_texts_rejects_unpinned_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "gnutls"
            source.mkdir()
            (source / "COPYING.LESSERv2").write_text("not the pinned text", encoding="utf-8")
            staged = {"libgnutls": "libgnutls.so.30.43.0"}
            with self.assertRaisesRegex(ValueError, "钉源不符"):
                chain.copy_license_texts({"gnutls": source}, staged, root / "out")


class AssertionProfileTests(unittest.TestCase):
    def test_license_strings_per_profile(self):
        self.assertEqual(profiles.expected_license("decode"), "LGPL version 2.1 or later")
        self.assertEqual(profiles.expected_license("encode"), "GPL version 2 or later")
        self.assertEqual(profiles.expected_license("tls"), "LGPL version 2.1 or later")

    def test_license_ids_per_profile(self):
        self.assertEqual(profiles.license_id("decode"), "LGPL-2.1-or-later")
        self.assertEqual(profiles.license_id("encode"), "GPL-2.0-or-later")
        self.assertEqual(profiles.license_id("tls"), "LGPL-2.1-or-later")

    def test_scope_text_per_profile(self):
        self.assertEqual(profiles.scope_text("decode"),
                         "H264/HEVC/MJPEG 传输与软解；无程序、无传输层加密、无硬件解码")
        self.assertEqual(profiles.scope_text("encode"),
                         "H264/HEVC/MJPEG 传输与软解；libx264 编码、MP4/FLV 封装与 RTMP 推流；"
                         "无程序、无传输层加密、无硬件编解码")
        self.assertEqual(profiles.scope_text("tls"),
                         "H264/HEVC/MJPEG 传输与软解；GnuTLS 传输层加密（TLS/HTTPS 协议）；"
                         "无程序、无硬件解码")

    def test_tokens_per_profile(self):
        self.assertEqual(profiles.profile_config_tokens("encode"), (
            "#define CONFIG_GPL 1", "#define CONFIG_LIBX264 1",
            "#define CONFIG_NONFREE 0", "#define CONFIG_VERSION3 0", "#define HAVE_PTHREADS 1"))
        self.assertEqual(profiles.profile_config_tokens("tls"), (
            "#define CONFIG_GPL 0", "#define CONFIG_GNUTLS 1",
            "#define CONFIG_NONFREE 0", "#define CONFIG_VERSION3 0", "#define HAVE_PTHREADS 1"))
        self.assertEqual(profiles.profile_component_tokens("decode"), ())
        self.assertEqual(profiles.profile_component_tokens("encode"),
                         ("#define CONFIG_RTMP_PROTOCOL 1", "#define CONFIG_MP4_MUXER 1",
                          "#define CONFIG_FLV_MUXER 1", "#define CONFIG_LIBX264_ENCODER 1"))
        self.assertEqual(profiles.profile_component_tokens("tls"),
                         ("#define CONFIG_TLS_PROTOCOL 1", "#define CONFIG_HTTPS_PROTOCOL 1"))

    def test_tls_config_samples_pass_token_check(self):
        config = ("#define CONFIG_GPL 0\n#define CONFIG_GNUTLS 1\n#define CONFIG_NONFREE 0\n"
                  "#define CONFIG_VERSION3 0\n#define HAVE_PTHREADS 1\n")
        components = ("#define CONFIG_TLS_PROTOCOL 1\n#define CONFIG_HTTPS_PROTOCOL 1\n")
        self.assertEqual(profiles.missing_config_tokens(config, profiles.profile_config_tokens("tls")), [])
        self.assertEqual(profiles.missing_component_tokens(
            components, profiles.profile_component_tokens("tls")), [])
        broken = components.replace("#define CONFIG_HTTPS_PROTOCOL 1\n", "")
        self.assertEqual(profiles.missing_component_tokens(
            broken, profiles.profile_component_tokens("tls")), ["#define CONFIG_HTTPS_PROTOCOL 1"])

    def test_tls_license_copies_are_ffmpeg_texts_plus_chain_texts(self):
        self.assertEqual(profiles.license_copies("tls", "/ff"),
                         [(Path("/ff/COPYING.LGPLv2.1"), "COPYING.LGPLv2.1"),
                          (Path("/ff/LICENSE.md"), "LICENSE.md")])
        self.assertEqual(profiles.license_copies("tls", "/ff", "/x264"),
                         profiles.license_copies("tls", "/ff"))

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


class SourceConstantTests(unittest.TestCase):
    def test_constants_reuse_windows_script(self):
        self.assertEqual(unix.load_reference().__dict__["SOURCE_COMMIT"], win.SOURCE_COMMIT)
        self.assertEqual(win.SOURCE_COMMIT, "303510f9d1")
        self.assertEqual(win.SOURCE_SHA256,
                         "5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a")


if __name__ == "__main__":
    unittest.main()
