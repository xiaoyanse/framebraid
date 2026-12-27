"""Create and recheck local candidates, scoped Linux preview archives, and formal Linux release-candidate archives."""
import argparse
from dataclasses import dataclass
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import sys
import tarfile
import tempfile
import zipfile

from build_record_platforms import ROOT, TARGET_TRIPLES, sdk_library_names
from delivery_checkout import require_sdk_checkout
from delivery_scopes import PLATFORMS, formal_scope, preview_scope
from ffmpeg_unix_profiles import LIBRARIES, X264_COMMIT, X264_SHA256, expected_license
from local_paths import is_junction, local_path

MATERIALS = ROOT / "sdk/third-party"
MANIFEST = "candidate-manifest.json"
SUMS = "SHA256SUMS.txt"
SDK_THIRD_PARTY_NOTICE = "sdk/third-party/NOTICE.md"
TEST_MODELS_PREFIX = "sdk/third-party/test-models/"


def material_profiles():
    return json.loads((MATERIALS / "unix-runtime-materials.json").read_text(encoding="utf-8"))


@dataclass(frozen=True)
class Entry:
    data: bytes = b""
    mode: int = 0o644
    link: str = ""


def digest(data):
    return hashlib.sha256(data).hexdigest()


def json_entry(value):
    return Entry((json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode("utf-8"))


def read_file(path):
    if any(part.is_symlink() or is_junction(part) for part in (path, *path.parents)):
        raise ValueError(f"linked input: {path}")
    if not path.is_file():
        raise ValueError(f"missing regular input: {path}")
    return path.read_bytes()


def describe(name, entry):
    if entry.link:
        return {"path": name, "symlink": entry.link}
    return {"path": name, "bytes": len(entry.data), "sha256": digest(entry.data),
            "mode": f"{entry.mode:04o}"}


def safe_name(name):
    parts = name.split("/")
    if (any(part in ("", ".", "..") for part in parts) or "\\" in name or ":" in name
            or any(ord(char) < 32 for char in name)):
        raise ValueError(f"unsafe archive member: {name!r}")


def archive_members(archive, *, allow_directories=False):
    members = {}
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as bundle:
            for item in bundle.infolist():
                name = item.filename
                safe_name(name)
                mode = item.external_attr >> 16
                if name in members or item.is_dir() or not stat.S_ISREG(mode):
                    raise ValueError(f"unexpected ZIP member: {name}")
                members[name] = Entry(bundle.read(item), stat.S_IMODE(mode))
    else:
        with tarfile.open(archive, "r:gz") as bundle:
            names = set()
            for item in bundle:
                name = item.name.rstrip("/") if item.isdir() else item.name
                safe_name(name)
                if name in names:
                    raise ValueError(f"duplicate TAR member: {name}")
                names.add(name)
                if item.isfile():
                    extracted = bundle.extractfile(item)
                    if extracted is None:
                        raise ValueError(f"unreadable TAR member: {name}")
                    members[name] = Entry(extracted.read(), stat.S_IMODE(item.mode))
                elif item.issym():
                    safe_name(item.linkname)
                    if "/" in item.linkname:
                        raise ValueError(f"link target must be in the same directory: {name}")
                    members[name] = Entry(link=item.linkname)
                elif not (allow_directories and item.isdir()):
                    raise ValueError(f"unexpected TAR member: {name}")
    return members


def checksum_entry(members):
    return Entry("".join(f"{digest(entry.data)}  {name}\n"
                         for name, entry in sorted(members.items()) if not entry.link)
                 .encode("utf-8"))


def reject_rknn_payloads(members):
    # The review lock identifies test inputs only. Enabling redistribution
    # requires a separate licensing and packaging change.
    blocked = {item["sha256"] for item in material_profiles()["rknn"]["platforms"].values()}
    for name, entry in members.items():
        leaf = PurePosixPath(name).name.lower()
        if (leaf == "librknnrt.so" or leaf.startswith("librknnrt.so.")
                or leaf.endswith(".rknn") or digest(entry.data) in blocked):
            raise ValueError("RKNN runtime and models are not approved for distribution")


def reject_test_model_payloads(members):
    # Test-fixture weights are AGPL-3.0 and must not ship; see AGENTS.md and
    # docs/RELEASE_CHECKLIST.md.
    for name in members:
        if name.startswith(TEST_MODELS_PREFIX):
            raise ValueError(f"AGPL-3.0 test fixture models must not ship: {name}")


def verify_archive(archive):
    members = archive_members(archive)
    reject_rknn_payloads(members)
    reject_test_model_payloads(members)
    manifest = json.loads(members[MANIFEST].data)
    sums = members.pop("sdk/" + SUMS if manifest["kind"] == "sdk" else SUMS)
    if sums != checksum_entry(members):
        raise ValueError("archive SHA256SUMS.txt differs from actual files")
    members.pop(MANIFEST)
    approved_preview = (manifest.get("distribution") == "developer-preview"
                        and manifest.get("releaseEligible") is True
                        and preview_scope(manifest["platform"], manifest["version"], manifest["kind"]))
    local_candidate = (manifest.get("distribution") is None and manifest.get("releaseEligible") is False)
    approved_formal = (manifest.get("distribution") == "release-candidate"
                       and manifest.get("releaseEligible") is False
                       and formal_scope(manifest["platform"], manifest["version"], manifest["kind"]))
    if (manifest.get("schemaVersion") != 1
            or not (approved_preview or local_candidate or approved_formal)
            or manifest.get("members") != [describe(name, entry)
                                           for name, entry in sorted(members.items())]):
        raise ValueError("archive member inventory differs from manifest")
    platform = manifest["platform"]
    if platform not in PLATFORMS or (archive.suffix == ".zip") != (platform == "android-arm64"):
        raise ValueError("archive container does not match target platform")
    kind = manifest["kind"]
    prefix = native_prefix(platform) if kind == "sdk" else "runtime/"
    libraries = [name for name in members if name.startswith(prefix) and ".so" in name]
    record_name = "sdk/build-record.json" if kind == "sdk" else "build-record.json"
    build_record = json.loads(members[record_name].data)
    if kind == "sdk":
        required = {"sdk/LICENSE", "sdk/NOTICE", SDK_THIRD_PARTY_NOTICE,
                    "sdk/third-party/README.md", "sdk/INTEGRATION.md", "sdk/RELEASE-NOTES.md",
                    "sdk/include/am_camera.h", "sdk/include/am_vision.h",
                    "sdk/bindings/csharp/Native.cs", "sdk/bindings/python/amrt_sdk.py"}
        expected_libs = {prefix + name for name in sdk_library_names(platform)}
        if (not required <= members.keys() or set(libraries) != expected_libs
                or any(name.startswith("runtime/") for name in members)
                or build_record["platform"] != platform
                or approved_preview and build_record.get("sdkVersion") != manifest["version"]
                or approved_formal and build_record.get("sdkVersion") not in (None, manifest["version"])):
            raise ValueError("invalid SDK archive layout")
    elif kind in ("ffmpeg-decode", "ffmpeg-encode", "onnxruntime-cpu"):
        materials = material_profiles()
        if kind == "onnxruntime-cpu":
            verify_ort_member(members, build_record, platform, materials["onnxruntime"])
        expected_libs = {"runtime/" + row["file"] for row in build_record["binaries"]}
        expected_links = ({} if platform == "android-arm64" else
                          {name: entry.link for filename in expected_libs
                           for name, entry in linux_links(PurePosixPath(filename).name).items()})
        expected_licenses = {"licenses/" + name: sha for name, sha in
                             runtime_licenses(materials, kind).items()}
        if ({name for name in libraries if not members[name].link} != expected_libs
                or {name: entry.link for name, entry in members.items() if entry.link} != expected_links
                or {name for name in members if name.startswith("licenses/")} != expected_licenses.keys()
                or any(digest(members[name].data) != sha for name, sha in expected_licenses.items())
                or build_record["target"] != platform):
            raise ValueError("invalid runtime archive layout")
    else:
        raise ValueError(f"unknown package kind: {kind}")
    if (set(build_record_binary_paths(build_record, prefix)) != expected_libs
            or any(len(members[name].data) != row["bytes"] or digest(members[name].data) != row["sha256"]
                   for name, row in build_record_binary_paths(build_record, prefix).items())):
        raise ValueError("archive libraries differ from build record")
    for name, entry in members.items():
        if entry.link:
            target = PurePosixPath(name).with_name(entry.link).as_posix()
            if (target not in members or target == name or not name.startswith("runtime/")
                    or name.removesuffix(".so").split(".so.")[0] != target.split(".so.")[0]
                    or len(target) <= len(name)):
                raise ValueError(f"invalid runtime link: {name}")
        elif name in expected_libs:
            check_elf(entry.data, name, platform)
    return {"file": archive.name, "platform": platform, "kind": kind,
            "members": len(members) + 2, "bytes": archive.stat().st_size,
            "sha256": digest(archive.read_bytes())}


def build_record_binary_paths(record, prefix):
    return {prefix + row["file"]: row for row in record["binaries"]}


def ort_member_name(source):
    return PurePosixPath(source["member"]).name


def ort_lock_version(source, materials):
    return source.get("version", materials["version"])


def verify_ort_member(members, record, platform, materials):
    source = materials["platforms"][platform]
    if (record.get("upstreamPrebuilt") != source or record.get("version") != ort_lock_version(source, materials)
            or record.get("license") != materials["license"] or record.get("schemaVersion") != 1):
        raise ValueError("ORT upstream provenance does not match the platform lock")
    filename = ort_member_name(source)
    rows = record.get("binaries", [])
    entry = members.get("runtime/" + filename)
    if len(rows) != 1 or rows[0].get("file") != filename or entry is None or entry.link:
        raise ValueError("ORT library name does not match the platform lock")
    if digest(entry.data) != source["memberSha256"]:
        raise ValueError("ORT library SHA-256 does not match the platform lock")


def native_prefix(platform):
    return "jniLibs/arm64-v8a/" if platform == "android-arm64" else "sdk/"


def linux_links(filename):
    soname = filename.rsplit(".", 2)[0]
    alias = soname.rsplit(".", 1)[0]
    return {"runtime/" + soname: Entry(link=filename), "runtime/" + alias: Entry(link=soname)}


def check_elf(data, name, platform):
    # ELF64 little endian, ET_DYN, EM_X86_64 or EM_AARCH64.
    machine = 62 if platform == "linux-x64" else 183
    if (len(data) < 64 or data[:7] != b"\x7fELF\x02\x01\x01"
            or int.from_bytes(data[16:18], "little") != 3
            or int.from_bytes(data[18:20], "little") != machine):
        raise ValueError(f"not a shared ELF64 for {platform}: {name}")


def add_record_binary(members, name, data, record, platform, mode=0o755):
    check_elf(data, name, platform)
    if len(data) != record["bytes"] or digest(data) != record["sha256"]:
        raise ValueError(f"build record hash or size does not match {name}")
    members[name] = Entry(data, mode)


def sdk_package(args):
    record_data = read_file(args.build_record)
    record = json.loads(record_data)
    if args.public_preview or args.formal_release:
        require_sdk_checkout(ROOT, record.get("sourceCommit"), formal=args.formal_release)
    sdk_names = set(sdk_library_names(args.platform))
    if (record.get("platform") != args.platform or record.get("targetTriple") != TARGET_TRIPLES[args.platform]
            or args.public_preview and record.get("sdkVersion") != args.version
            or args.formal_release and record.get("sdkVersion") not in (None, args.version)
            or record.get("configuration") != "release" or record.get("exitCode") != 0
            or {row["file"] for row in record["binaries"]} != sdk_names
            or len(record["binaries"]) != len(sdk_names)
            or not record.get("toolchain", {}).get("ndkVersion" if args.platform == "android-arm64"
                                                  else "glibcVersion")):
        raise ValueError("SDK build record platform, toolchain or libraries do not match")
    artifacts = {"sdk/build-record.json": Entry(record_data)}
    prefix = native_prefix(args.platform)
    for row in record["binaries"]:
        filename = row["file"]
        add_record_binary(artifacts, prefix + filename, read_file(args.dll_dir / filename), row, args.platform)
    tracked = subprocess.check_output(["git", "-C", str(ROOT), "ls-files", "-z", "--",
                                       "sdk/include", "sdk/bindings", "sdk/abi", "sdk/examples"])
    for relative in tracked.decode("utf-8").strip("\0").split("\0"):
        if relative and not re.search(r"(?:__pycache__/|\.(?:pyc|exe|dll|lib|onnx|pt|bin)$)", relative, re.I):
            artifacts[relative] = Entry(read_file(ROOT / relative))
    third_party = subprocess.check_output(["git", "-C", str(ROOT), "ls-files", "-z", "--", "sdk/third-party"])
    for relative in third_party.decode("utf-8").split("\0"):
        if relative and Path(relative).name != ".gitattributes" and not relative.startswith(TEST_MODELS_PREFIX):
            artifacts[relative] = Entry(read_file(ROOT / relative))
    for name in ("LICENSE", "NOTICE"):
        artifacts["sdk/" + name] = Entry(read_file(ROOT / name))
    for name in ("README.md", "INTEGRATION.md"):
        artifacts["sdk/" + name] = Entry(read_file(ROOT / "sdk" / name))
    scope = (
        "Linux x86_64 developer preview. The accompanying runtime archives cover clear-text media "
        "read/decode and CPU ONNX inference. TLS, encoding, GPU, ARM64 and Android are outside this delivery.\n\n"
        "Linux x86_64 开发者预览版。配套运行库覆盖明文媒体读取、软解和 ONNX CPU 推理。"
        "本次交付范围不含 TLS、编码、GPU、ARM64 和 Android。\n\n"
        if args.public_preview else
        "Local verification candidate / 本地核验候选。\n\n"
    )
    notes = (
        f"# FrameBraid {args.version} · {args.platform}\n\n"
        f"Source commit / 源码提交: `{record['sourceCommit']}`\n\n"
        f"Target / 目标: `{record['targetTriple']}`\n\n"
        f"{scope}"
        "Match the C headers and language bindings in this archive. "
        "Deploy the matching FFmpeg and ONNX Runtime from their separate runtime archives. "
        "See the integration guide for native library paths.\n\n"
        "请配套使用包内 C 头文件和语言绑定。FFmpeg 与 ONNX Runtime 从对应档包部署，"
        "原生库路径见接入说明。\n\n"
        "Build provenance / 构建记录: [build-record.json](build-record.json). "
        "Checksums / 逐件校验值: [SHA256SUMS.txt](SHA256SUMS.txt).\n"
    )
    artifacts["sdk/RELEASE-NOTES.md"] = Entry(notes.encode("utf-8"))
    return artifacts


def add_licenses(artifacts, licenses):
    for name, sha in licenses.items():
        data = read_file(MATERIALS / name)
        if digest(data) != sha:
            raise ValueError(f"license hash differs from registered material: {name}")
        artifacts["licenses/" + name] = Entry(data)


def runtime_licenses(materials, kind):
    if kind == "onnxruntime-cpu":
        return {"onnxruntime/" + name: sha for name, sha in materials["onnxruntime"]["licenseFiles"].items()}
    licenses = dict(materials["ffmpeg"]["decodeLicenseFiles"])
    if kind == "ffmpeg-encode":
        licenses.update(materials["ffmpeg"]["encodeAdditionalLicenseFiles"])
    return licenses


def ffmpeg_package(args):
    data = read_file(args.ffmpeg_record)
    record = json.loads(data)
    profile = next((name for name in ("decode", "encode")
                    if record["profile"] == f"ffmpeg-sdk-{name}-{args.platform}"), None)
    pins = json.loads((ROOT / "sdk/runtime/ffmpeg-build/minimal-20261026.json").read_text(encoding="utf-8"))
    if (not profile or record.get("target") != args.platform
            or any(record.get(key) != pins[key] for key in ("sourceCommit", "sourceSha256"))
            or record.get("license") != ("LGPL-2.1-or-later" if profile == "decode" else "GPL-2.0-or-later")
            or record.get("libraryLicenses", {}).get("avformat") != expected_license(profile)
            or (args.platform == "linux-x64" and record.get("x86Assembly") is not True)):
        raise ValueError("FFmpeg candidate requires the matching pinned non-encrypted build record")
    if profile == "encode" and (record.get("x264", {}).get("commit") != X264_COMMIT
                                or record.get("x264", {}).get("sha256") != X264_SHA256):
        raise ValueError("FFmpeg encode record lacks the pinned x264 build input")
    rows = record["binaries"]
    android = args.platform == "android-arm64"
    patterns = [rf"lib{name}\.so" + ("" if android else rf"\.{major}\.\d+\.\d+")
                for name, major in LIBRARIES.items()]
    if len(rows) != len(patterns) or not all(
            sum(bool(re.fullmatch(pattern, row["file"])) for row in rows) == 1 for pattern in patterns):
        raise ValueError("FFmpeg record lacks the five expected shared libraries")
    if any(any(re.search(r"gnutls|ssl|crypto|mbedtls|x264", name, re.I)
               for name in row.get("directImports", [])) for row in rows):
        raise ValueError("unexpected encryption or shared x264 dependency")
    source = None
    if args.ffmpeg_archive:
        if any(part.is_symlink() or is_junction(part)
               for part in (args.ffmpeg_archive, *args.ffmpeg_archive.parents)):
            raise ValueError("linked FFmpeg archive")
        source = archive_members(args.ffmpeg_archive, allow_directories=True)
    artifacts = {"build-record.json": Entry(data)}
    for row in rows:
        name = row["file"]
        member = "runtime/" + name
        if source is not None:
            original = source[member]
            if original.link:
                raise ValueError(f"FFmpeg library must be a real archive file: {member}")
            library = original.data
            mode = original.mode & 0o777
        else:
            path = args.ffmpeg_dir / name
            library = read_file(path)
            mode = 0o755 if sys.platform == "win32" else stat.S_IMODE(path.stat().st_mode) & 0o777
        add_record_binary(artifacts, member, library, row, args.platform, mode)
        if not android:
            artifacts.update(linux_links(name))
    return "ffmpeg-" + profile, artifacts


def ort_package(args, materials):
    source = materials["platforms"][args.platform]
    archive_bytes = read_file(args.ort_archive)
    if digest(archive_bytes) != source["sha256"]:
        raise ValueError("ORT archive SHA-256 does not match the platform lock")
    with zipfile.ZipFile(io.BytesIO(archive_bytes)) as archive:
        library = archive.read(source["member"])
    if digest(library) != source["memberSha256"]:
        raise ValueError("ORT library SHA-256 does not match the platform lock")
    name = ort_member_name(source)
    row = {"file": name, "sha256": digest(library), "bytes": len(library)}
    record = {"schemaVersion": 1, "target": args.platform, "version": ort_lock_version(source, materials),
              "license": materials["license"], "upstreamPrebuilt": source, "binaries": [row]}
    artifacts = {"build-record.json": json_entry(record)}
    add_record_binary(artifacts, "runtime/" + name, library, row, args.platform)
    if args.platform != "android-arm64":
        artifacts.update(linux_links(name))
    return artifacts


def write_archive(archive, members, platform, kind, version, *, public_preview=False,
                  formal_release=False):
    reject_rknn_payloads(members)
    reject_test_model_payloads(members)
    if public_preview and formal_release:
        raise ValueError("public preview and formal release are mutually exclusive")
    if public_preview and not preview_scope(platform, version, kind):
        raise ValueError("public preview covers only Linux x86_64 SDK, LGPL decode, and ORT CPU")
    if formal_release and not formal_scope(platform, version, kind):
        raise ValueError("formal release covers only Linux x86_64/ARM64 SDK, decode, encode, "
                         "and ORT CPU archives with a plain x.y.z version")
    manifest = {"schemaVersion": 1, "platform": platform, "kind": kind, "version": version,
                "releaseEligible": public_preview, "members": [describe(name, entry)
                                                      for name, entry in sorted(members.items())]}
    if public_preview:
        manifest["distribution"] = "developer-preview"
    elif formal_release:
        manifest["distribution"] = "release-candidate"
    members[MANIFEST] = json_entry(manifest)
    members["sdk/" + SUMS if kind == "sdk" else SUMS] = checksum_entry(members)
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive, "x") as bundle:
            for name, entry in sorted(members.items()):
                if entry.link:
                    raise ValueError("Android archive cannot contain symbolic links")
                info = zipfile.ZipInfo(name)
                info.create_system = 3
                info.external_attr = (stat.S_IFREG | entry.mode) << 16
                bundle.writestr(info, entry.data, compress_type=zipfile.ZIP_DEFLATED)
    else:
        with tarfile.open(archive, "x:gz") as bundle:
            for name, entry in sorted(members.items()):
                info = tarfile.TarInfo(name)
                if entry.link:
                    info.type = tarfile.SYMTYPE
                    info.linkname = entry.link
                    info.mode = 0o777
                    bundle.addfile(info)
                else:
                    info.mode = entry.mode
                    info.size = len(entry.data)
                    bundle.addfile(info, io.BytesIO(entry.data))


def package(args):
    if args.public_preview and args.formal_release:
        raise ValueError("public preview and formal release are mutually exclusive")
    if not args.platform or not re.fullmatch(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z][0-9A-Za-z.-]*)?", args.version or ""):
        raise ValueError("a target platform and version such as 0.8.7 are required")
    output = Path(args.output)
    group = next((group for group in ("releases", "evidence", "tests")
                  if ROOT / ".local" / group in output.parents), "")
    output = local_path(output, group)
    inputs = [value for value in (args.dll_dir, args.build_record, args.ffmpeg_dir, args.ffmpeg_record,
                                  args.ffmpeg_archive, args.ort_archive) if value is not None]
    for item in inputs:
        if not item.is_absolute() or item.resolve() == output or output in item.resolve().parents:
            raise ValueError("inputs must be absolute and outside the archive output")
    if output.exists() and (not output.is_dir() or any(output.iterdir())):
        raise ValueError("refuse nonempty output")
    packages = {}
    materials = material_profiles()
    if args.dll_dir or args.build_record:
        if not (args.dll_dir and args.build_record):
            raise ValueError("SDK candidate needs --dll-dir and --build-record")
        packages["sdk"] = sdk_package(args)
    if args.ffmpeg_dir or args.ffmpeg_record or args.ffmpeg_archive:
        if not args.ffmpeg_record or bool(args.ffmpeg_dir) == bool(args.ffmpeg_archive):
            raise ValueError("FFmpeg candidate needs --ffmpeg-record and exactly one runtime input")
        kind, artifacts = ffmpeg_package(args)
        packages[kind] = artifacts
    if args.ort_archive:
        packages["onnxruntime-cpu"] = ort_package(args, materials["onnxruntime"])
    if not packages:
        raise ValueError("provide SDK or non-encrypted runtime input")
    for kind, members in packages.items():
        if kind != "sdk":
            add_licenses(members, runtime_licenses(materials, kind))
    extension = ".zip" if args.platform == "android-arm64" else ".tar.gz"
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".candidate-", dir=output) as temporary:
        if any(item.name != Path(temporary).name for item in output.iterdir()):
            raise ValueError("candidate output is in use")
        results = []
        for kind, members in packages.items():
            label = "SDK" if kind == "sdk" else "Runtime-" + kind
            archive = Path(temporary) / f"FrameBraid-{label}-{args.platform}-{args.version}{extension}"
            write_archive(archive, members, args.platform, kind, args.version,
                          public_preview=args.public_preview, formal_release=args.formal_release)
            results.append(verify_archive(archive))
        for result in results:
            (Path(temporary) / result["file"]).rename(output / result["file"])
    return {"archives": results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--platform", choices=PLATFORMS)
    parser.add_argument("--version")
    parser.add_argument("--public-preview", action="store_true")
    parser.add_argument("--formal-release", action="store_true")
    for name in ("dll-dir", "build-record", "ffmpeg-dir", "ffmpeg-record", "ffmpeg-archive", "ort-archive"):
        parser.add_argument("--" + name, type=Path)
    args = parser.parse_args()
    try:
        if args.verify:
            result = verify_archive(args.verify)
        elif args.output:
            result = package(args)
        else:
            parser.error("--output or --verify is required")
        print(json.dumps(result))
    except (OSError, ValueError, KeyError, TypeError, tarfile.TarError, zipfile.BadZipFile) as error:
        print(f"candidate archive: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
