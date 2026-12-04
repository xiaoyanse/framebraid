"""Unix 运行库 decode/encode/tls 三档配方与断言常量单源；纯数据与纯函数，不含构建执行代码。"""
from pathlib import Path
import re

PROFILES = ("decode", "encode", "tls")
LIBRARIES = {"avutil": 61, "swresample": 7, "swscale": 10, "avcodec": 63, "avformat": 63}
LINUX_ALLOWED_IMPORTS = ("libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1")
ANDROID_ALLOWED_IMPORTS = ("libc.so", "libm.so", "libdl.so", "liblog.so")
EXPECTED_MACHINES = {"linux-x64": "Advanced Micro Devices X86-64",
                     "linux-arm64": "AArch64", "android-arm64": "AArch64"}

DECODE_LICENSE = "LGPL version 2.1 or later"
ENCODE_LICENSE = "GPL version 2 or later"
LICENSE_IDS = {"decode": "LGPL-2.1-or-later", "encode": "GPL-2.0-or-later",
               "tls": "LGPL-2.1-or-later"}

DECODE_CONFIG_TOKENS = ("#define CONFIG_GPL 0", "#define CONFIG_NONFREE 0",
                        "#define CONFIG_VERSION3 0", "#define HAVE_PTHREADS 1")
ENCODE_CONFIG_TOKENS = ("#define CONFIG_GPL 1", "#define CONFIG_LIBX264 1",
                        "#define CONFIG_NONFREE 0", "#define CONFIG_VERSION3 0",
                        "#define HAVE_PTHREADS 1")
ENCODE_COMPONENT_TOKENS = ("#define CONFIG_RTMP_PROTOCOL 1", "#define CONFIG_MP4_MUXER 1",
                           "#define CONFIG_FLV_MUXER 1", "#define CONFIG_LIBX264_ENCODER 1")
TLS_CONFIG_TOKENS = ("#define CONFIG_GPL 0", "#define CONFIG_GNUTLS 1",
                     "#define CONFIG_NONFREE 0", "#define CONFIG_VERSION3 0",
                     "#define HAVE_PTHREADS 1")
TLS_COMPONENT_TOKENS = ("#define CONFIG_TLS_PROTOCOL 1", "#define CONFIG_HTTPS_PROTOCOL 1")

DECODE_STATIC_ARGS = (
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
)
DECODE_PROTOCOL_ARG = "--enable-protocol=file,tcp,udp,rtp,http"
ENCODE_PROTOCOL_ARG = "--enable-protocol=file,tcp,udp,rtp,http,rtmp"
ENCODE_EXTRA_ARGS = ("--enable-libx264", "--enable-encoder=libx264", "--enable-muxer=mp4,flv")
TLS_PROTOCOL_ARG = "--enable-protocol=file,tcp,udp,rtp,http,https,tls"
TLS_EXTRA_ARGS = ("--enable-gnutls",)

X264_COMMIT = "c24e06c2e184345ceb33eb20a15d1024d9fd3497"
X264_SHA256 = "090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689"
X264_BUILD = 164
X264_CONFIGURE_ARGS = ("--enable-static", "--disable-shared", "--enable-pic", "--disable-cli",
                       "--disable-opencl", "--disable-lavf", "--disable-swscale", "--disable-ffms")
X264_LICENSE_FILE = "COPYING"
X264_LICENSE_COPY_NAME = "x264-COPYING"

DECODE_LICENSE_FILES = ("COPYING.LGPLv2.1", "LICENSE.md")
ENCODE_LICENSE_FILES = DECODE_LICENSE_FILES + ("COPYING.GPLv2",)

GNUTLS_VERSION = "3.8.14"
GNUTLS_SHA256 = "7e2d258071f5db9620aa7ff34259331d004f7beafa3eb18560cfaf60acfbf02a"
NETTLE_VERSION = "3.10.2"
NETTLE_SHA256 = "fe9ff51cb1f2abb5e65a6b8c10a92da0ab5ab6eaf26e7fc2b675c45f1fb519b5"
LIBTASN1_VERSION = "4.21.0"
LIBTASN1_SHA256 = "1d8a444a223cc5464240777346e125de51d8e6abf0b8bac742ac84609167dc87"
GMP_VERSION = "6.3.0"
GMP_SHA256 = "a3c2b80201b89e68616f4ad30bc66aee4927c3ce50e33929ca819d5c43538898"
TLS_ARCHIVE_NAMES = {"gnutls": "gnutls-3.8.14.tar.xz", "nettle": "nettle_3.10.2.orig.tar.gz",
                     "libtasn1": "libtasn1-4.21.0.tar.gz", "gmp": "gmp-6.3.0.tar.xz"}
TLS_ARCHIVE_SHA256 = {"gnutls": GNUTLS_SHA256, "nettle": NETTLE_SHA256,
                      "libtasn1": LIBTASN1_SHA256, "gmp": GMP_SHA256}
TLS_SOURCE_TOP_DIRS = {"gnutls": "gnutls-3.8.14", "nettle": "nettle-3.10.2",
                       "libtasn1": "libtasn1-4.21.0", "gmp": "gmp-6.3.0"}
TLS_REQUIRED_ARCHIVES = ("libtasn1", "nettle", "gnutls")
SYSTEM_GMP_MIN = (6, 2)
TLS_CHAIN_LIBRARIES = {"libtasn1": 6, "libnettle": 8, "libhogweed": 6, "libgnutls": 30}
GMP_SONAME_MAJOR = 10
TLS_LICENSE_SOURCE_OF = {"libtasn1": "libtasn1", "libnettle": "nettle",
                         "libhogweed": "nettle", "libgnutls": "gnutls", "libgmp": "gmp"}
GNUTLS_TRUST_STORE = "/etc/ssl/certs/ca-certificates.crt"

LGPL_TEXT_SHA256 = {"v2": "20e50fe7aae3e56378ebf0417d9de904f55a0e61e4df315333e632a4d3555d95",
                    "v3": "a853c2ffec17057872340eee242ae4d96cbf2b520ae27d903e1b2fef1a5f9d1c"}
TLS_LICENSE_TEXTS = {
    "gnutls": ("COPYING.LESSERv2", "gnutls-COPYING.LESSERv2", LGPL_TEXT_SHA256["v2"]),
    "nettle": ("COPYING.LESSERv3", "nettle-COPYING.LESSERv3", LGPL_TEXT_SHA256["v3"]),
    "libtasn1": ("COPYING.LESSERv2", "libtasn1-COPYING.LESSERv2", LGPL_TEXT_SHA256["v2"]),
}
GMP_LICENSE_TEXT = ("COPYING.LESSERv3", "gmp-COPYING.LESSERv3", LGPL_TEXT_SHA256["v3"])
TLS_LICENSE_NOTES = {
    "gnutls": "库按 LGPLv2.1+ 分发（随附源码树 COPYING.LESSERv2 文本）；源码树另有 COPYING（GPLv3）",
    "nettle": "库按 LGPLv3+ 分发（随附源码树 COPYING.LESSERv3 文本）；源码树另有 GPLv2/GPLv3 文本",
    "hogweed": "随 nettle 源码构建，来源与许可同 nettle",
    "libtasn1": "库按 LGPLv2.1+ 分发（随附源码树 COPYING.LESSERv2 文本）；源码树另有 COPYING（GPLv3）",
    "gmp": "库按 LGPLv3+ 分发（随附源码树 COPYING.LESSERv3 文本）；源码树另有 GPL 文本",
}


def profile_configure_args(profile, prefix):
    options = list(DECODE_STATIC_ARGS)
    options.append("--prefix=" + prefix)
    if profile == "tls":
        protocol_index = options.index(DECODE_PROTOCOL_ARG)
        options[protocol_index] = TLS_PROTOCOL_ARG
        options[protocol_index + 1:protocol_index + 1] = list(TLS_EXTRA_ARGS)
        return options
    if profile != "encode":
        return options
    options[options.index("--disable-gpl")] = "--enable-gpl"
    protocol_index = options.index(DECODE_PROTOCOL_ARG)
    options[protocol_index] = ENCODE_PROTOCOL_ARG
    options[protocol_index + 1:protocol_index + 1] = list(ENCODE_EXTRA_ARGS)
    return options


def profile_config_tokens(profile):
    if profile == "encode":
        return ENCODE_CONFIG_TOKENS
    if profile == "tls":
        return TLS_CONFIG_TOKENS
    return DECODE_CONFIG_TOKENS


def profile_component_tokens(profile):
    if profile == "encode":
        return ENCODE_COMPONENT_TOKENS
    if profile == "tls":
        return TLS_COMPONENT_TOKENS
    return ()


def expected_license(profile):
    return ENCODE_LICENSE if profile == "encode" else DECODE_LICENSE


def tls_chain_configure_args(component, prefix, android_build=None):
    options = ["--prefix=" + str(prefix), "--libdir=" + str(prefix) + "/lib"]
    if component == "gnutls":
        options += ["--with-included-unistring", "--without-p11-kit", "--without-idn",
                    "--disable-guile", "--disable-doc", "--disable-tools", "--disable-cxx",
                    "--disable-libdane", "--with-default-trust-store-file=" + GNUTLS_TRUST_STORE]
    elif component == "nettle":
        options += ["--disable-documentation", "--disable-example"]
    elif component == "libtasn1":
        options += ["--disable-doc"]
    if android_build:
        options += ["--build=" + android_build, "--host=aarch64-linux-android",
                    "--enable-shared", "--disable-static"]
        if component == "gnutls":
            options.remove("--with-default-trust-store-file=" + GNUTLS_TRUST_STORE)
            options.append("--without-default-trust-store-file")
    return options


def parse_gmp_version(text):
    parts = text.strip().split(".")
    if not parts or not all(part.isdigit() for part in parts):
        raise ValueError("libgmp 版本无法解析：" + text)
    return tuple(int(part) for part in parts)


def gmp_route(version_text):
    if version_text is None:
        return "source"
    return "system" if parse_gmp_version(version_text) >= SYSTEM_GMP_MIN else "source"


def tls_license_text_target(component):
    if component == "gmp":
        return GMP_LICENSE_TEXT
    return TLS_LICENSE_TEXTS[component]


def check_x264_arg(profile, x264_archive):
    if profile == "encode" and x264_archive is None:
        raise ValueError("encode 档必须提供 --x264-archive")
    if profile != "encode" and x264_archive is not None:
        raise ValueError(f"{profile} 档不接受 --x264-archive")


def check_tls_archive_arg(profile, tls_archives):
    if profile == "tls" and tls_archives is None:
        raise ValueError("tls 档必须提供 --tls-archives")
    if profile != "tls" and tls_archives is not None:
        raise ValueError(f"{profile} 档不接受 --tls-archives")


def check_tls_target(profile, target):
    if profile == "tls" and target == "android-arm64":
        raise ValueError("tls 档不支持 android-arm64 的正式构建：设备运行未经验证。"
                         "本机交叉构建请显式使用 --experimental-android-tls。")


def check_tls_x86asm(profile, disable_x86asm):
    if profile == "tls" and disable_x86asm:
        raise ValueError("tls 档禁止 --disable-x86asm：x86_64 目标必须带 x86 汇编构建")


def license_id(profile):
    return LICENSE_IDS[profile]


def scope_text(profile):
    if profile == "encode":
        return ("H264/HEVC/MJPEG 传输与软解；libx264 编码、MP4/FLV 封装与 RTMP 推流；"
                "无程序、无传输层加密、无硬件编解码")
    if profile == "tls":
        return ("H264/HEVC/MJPEG 传输与软解；GnuTLS 传输层加密（TLS/HTTPS 协议）；"
                "无程序、无硬件解码")
    return "H264/HEVC/MJPEG 传输与软解；无程序、无传输层加密、无硬件解码"


def license_copies(profile, ffmpeg_source_dir, x264_source_dir=None):
    files = ENCODE_LICENSE_FILES if profile == "encode" else DECODE_LICENSE_FILES
    entries = [(Path(ffmpeg_source_dir) / name, name) for name in files]
    if profile == "encode":
        entries.append((Path(x264_source_dir) / X264_LICENSE_FILE, X264_LICENSE_COPY_NAME))
    return entries


def tls_record_fields(gmp_route, system_gmp_version=None):
    entries = [
        {"name": "libtasn1", "version": LIBTASN1_VERSION, "sha256": LIBTASN1_SHA256,
         "licenseFile": TLS_LICENSE_TEXTS["libtasn1"][1], "license": TLS_LICENSE_NOTES["libtasn1"]},
        {"name": "nettle", "version": NETTLE_VERSION, "sha256": NETTLE_SHA256,
         "licenseFile": TLS_LICENSE_TEXTS["nettle"][1], "license": TLS_LICENSE_NOTES["nettle"]},
        {"name": "hogweed", "version": NETTLE_VERSION, "sha256": NETTLE_SHA256,
         "licenseFile": TLS_LICENSE_TEXTS["nettle"][1], "license": TLS_LICENSE_NOTES["hogweed"]},
        {"name": "gnutls", "version": GNUTLS_VERSION, "sha256": GNUTLS_SHA256,
         "licenseFile": TLS_LICENSE_TEXTS["gnutls"][1], "license": TLS_LICENSE_NOTES["gnutls"]},
    ]
    if gmp_route == "source":
        entries.append({"name": "gmp", "version": GMP_VERSION, "sha256": GMP_SHA256,
                        "licenseFile": GMP_LICENSE_TEXT[1], "license": TLS_LICENSE_NOTES["gmp"]})
    else:
        entries.append({"name": "gmp", "version": system_gmp_version, "sha256": None,
                        "licenseFile": None,
                        "license": "系统 libgmp-dev 提供，不随运行库分发（LGPLv3+）"})
    return {"tlsChain": entries, "gmpRoute": gmp_route}


def x264_configure_args(prefix, android=False):
    options = ["--prefix=" + str(prefix)] + list(X264_CONFIGURE_ARGS)
    if android:
        options.append("--host=aarch64-linux-android")
    return options


def x264_cross_env(tools):
    return {"CC": str(tools["cc"]), "AR": str(tools["ar"]),
            "RANLIB": str(tools["ranlib"]), "STRIP": str(tools["strip"])}


def x264_link_options(prefix, android=False):
    # bionic 没有 libpthread（线程接口在 libc 里），安卓交叉时链接行不能带 -lpthread。
    libs = "-lx264 -lm -ldl" if android else "-lx264 -lm -lpthread -ldl"
    return ("--extra-cflags=-I" + prefix + "/include",
            "--extra-ldflags=-L" + prefix + "/lib",
            "--extra-libs=" + libs)


def x264_pkg_config_env(prefix):
    pkgconfig = str(prefix) + "/lib/pkgconfig"
    return {"PKG_CONFIG_PATH": pkgconfig, "PKG_CONFIG_LIBDIR": pkgconfig}


def encode_record_fields():
    return {"x264": {"commit": X264_COMMIT, "sha256": X264_SHA256, "build": X264_BUILD,
                     "linkage": "x264 以 PIC 静态库链入 libavcodec，无独立 SONAME"}}


def smoke_probes():
    return [("avcodec", "avcodec_find_encoder_by_name", ("libx264",))] + [
        ("avformat", "av_guess_format", (name, None, 0)) for name in ("mp4", "flv")]


def unexpected_imports(target, names, sonames=()):
    allowed = ANDROID_ALLOWED_IMPORTS if target == "android-arm64" else LINUX_ALLOWED_IMPORTS
    return [name for name in names if name not in allowed and name not in sonames
            and not (target != "android-arm64" and name.startswith("ld-linux-"))]


def parse_needed(readelf_output):
    names = []
    for line in readelf_output.splitlines():
        if "(NEEDED)" in line:
            match = re.search(r"\[(.+)\]", line)
            if match:
                names.append(match.group(1))
    return names


def readelf_machine(readelf_output):
    for line in readelf_output.splitlines():
        if line.lstrip().startswith("Machine:"):
            return line.split(":", 1)[1].strip()
    raise ValueError("readelf -h 输出缺少 Machine 字段")


def missing_config_tokens(config_text, tokens):
    return [token for token in tokens if token not in config_text]


def missing_component_tokens(component_text, tokens):
    if component_text is None:
        raise ValueError("编码档缺少 config_components.h；禁止降级跳过")
    return [token for token in tokens if token not in component_text]


def config_macro_string(config_text, macro):
    match = re.search('#define %s "(.*)"' % macro, config_text)
    if not match:
        raise ValueError("config.h 缺少宏：" + macro)
    return match.group(1)


def version_from_macros(config_text, library):
    prefix = "LIB" + library.upper() + "_VERSION_"
    values = {}
    for suffix in ("MAJOR", "MINOR", "MICRO"):
        match = re.search(r"#define %s%s\s+(\d+)" % (prefix, suffix), config_text)
        if not match:
            raise ValueError("版本宏缺失：" + prefix + suffix)
        values[suffix] = int(match.group(1))
    return values["MAJOR"] << 16 | values["MINOR"] << 8 | values["MICRO"]


def check_version(library, version_int):
    if version_int >> 16 != LIBRARIES[library]:
        raise ValueError(f"{library} 主版本不符：期望 {LIBRARIES[library]}，实际 {version_int >> 16}")


def properties_value(text, key):
    for line in text.splitlines():
        name, separator, value = line.partition("=")
        if separator and name.strip() == key:
            return value.strip()
    raise ValueError("属性缺失：" + key)
