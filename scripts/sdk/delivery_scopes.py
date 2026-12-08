"""分发归档口径单源：目标平台集合与本地候选、开发者预览、正式候选三种分发标记的判定。"""
import re

from build_record_platforms import TARGET_TRIPLES

PLATFORMS = tuple(platform for platform in TARGET_TRIPLES if platform != "windows")
FORMAL_PLATFORMS = ("linux-x64", "linux-arm64")
FORMAL_KINDS = ("sdk", "ffmpeg-decode", "ffmpeg-encode", "onnxruntime-cpu")


def preview_scope(platform, version, kind):
    return (platform == "linux-x64" and re.fullmatch(r"\d+\.\d+\.\d+-preview\.\d+", version)
            and kind in {"sdk", "ffmpeg-decode", "onnxruntime-cpu"})


def formal_scope(platform, version, kind):
    return (platform in FORMAL_PLATFORMS and re.fullmatch(r"\d+\.\d+\.\d+", version)
            and kind in FORMAL_KINDS)
