"""Unix 运行库 decode/encode 两档配方与断言常量单源；纯数据与纯函数，不含构建执行代码。"""
from pathlib import Path
import re

PROFILES = ("decode", "encode")
LIBRARIES = {"avutil": 61, "swresample": 7, "swscale": 10, "avcodec": 63, "avformat": 63}
LINUX_ALLOWED_IMPORTS = ("libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1")
ANDROID_ALLOWED_IMPORTS = ("libc.so", "libm.so", "libdl.so", "liblog.so")
EXPECTED_MACHINES = {"linux-x64": "Advanced Micro Devices X86-64",
                     "linux-arm64": "AArch64", "android-arm64": "AArch64"}

DECODE_LICENSE = "LGPL version 2.1 or later"
ENCODE_LICENSE = "GPL version 2 or later"
LICENSE_IDS = {"decode": "LGPL-2.1-or-later", "encode": "GPL-2.0-or-later"}

DECODE_CONFIG_TOKENS = ("#define CONFIG_GPL 0", "#define CONFIG_NONFREE 0",
                        "#define CONFIG_VERSION3 0", "#define HAVE_PTHREADS 1")
ENCODE_CONFIG_TOKENS = ("#define CONFIG_GPL 1", "#define CONFIG_LIBX264 1",
                        "#define CONFIG_NONFREE 0", "#define CONFIG_VERSION3 0",
                        "#define HAVE_PTHREADS 1")
ENCODE_COMPONENT_TOKENS = ("#define CONFIG_RTMP_PROTOCOL 1", "#define CONFIG_MP4_MUXER 1",
                           "#define CONFIG_FLV_MUXER 1", "#define CONFIG_LIBX264_ENCODER 1")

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

X264_COMMIT = "c24e06c2e184345ceb33eb20a15d1024d9fd3497"
X264_SHA256 = "090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689"
X264_BUILD = 164
X264_CONFIGURE_ARGS = ("--enable-static", "--disable-shared", "--enable-pic", "--disable-cli",
                       "--disable-opencl", "--disable-lavf", "--disable-swscale", "--disable-ffms")
X264_LICENSE_FILE = "COPYING"
X264_LICENSE_COPY_NAME = "x264-COPYING"

DECODE_LICENSE_FILES = ("COPYING.LGPLv2.1", "LICENSE.md")
ENCODE_LICENSE_FILES = DECODE_LICENSE_FILES + ("COPYING.GPLv2",)


def profile_configure_args(profile, prefix):
    options = list(DECODE_STATIC_ARGS)
    options.append("--prefix=" + prefix)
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
    return DECODE_CONFIG_TOKENS


def profile_component_tokens(profile):
    if profile == "encode":
        return ENCODE_COMPONENT_TOKENS
    return ()


def expected_license(profile):
    return ENCODE_LICENSE if profile == "encode" else DECODE_LICENSE


def check_x264_arg(profile, x264_archive):
    if profile == "encode" and x264_archive is None:
        raise ValueError("encode 档必须提供 --x264-archive")
    if profile != "encode" and x264_archive is not None:
        raise ValueError(f"{profile} 档不接受 --x264-archive")


def license_id(profile):
    return LICENSE_IDS[profile]


def scope_text(profile):
    if profile == "encode":
        return ("H264/HEVC/MJPEG 传输与软解；libx264 编码、MP4/FLV 封装与 RTMP 推流；"
                "无程序、无传输层加密、无硬件编解码")
    return "H264/HEVC/MJPEG 传输与软解；无程序、无传输层加密、无硬件解码"


def license_copies(profile, ffmpeg_source_dir, x264_source_dir=None):
    files = ENCODE_LICENSE_FILES if profile == "encode" else DECODE_LICENSE_FILES
    entries = [(Path(ffmpeg_source_dir) / name, name) for name in files]
    if profile == "encode":
        entries.append((Path(x264_source_dir) / X264_LICENSE_FILE, X264_LICENSE_COPY_NAME))
    return entries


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
