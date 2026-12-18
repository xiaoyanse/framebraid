"""Assemble local Windows runtime test ZIPs from pinned files. No release mode."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import zipfile

from local_paths import ROOT, is_junction, local_path
from ffmpeg_unix_profiles import X264_BUILD, X264_COMMIT, X264_SHA256

MATERIALS = ROOT / "sdk/third-party"
KINDS = ("ffmpeg-decode", "ffmpeg-encode", "onnxruntime-cpu")


def pinned(base, name, expected):
    path = base / name
    if not path.is_relative_to(base) or ".." in Path(name).parts:
        raise ValueError("invalid material path")
    if any(p.is_symlink() or is_junction(p) for p in (path, *path.parents)):
        raise ValueError(f"linked material: {name}")
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"material mismatch: {name}")
    return data


def source_encode(binaries, sources, x264):
    """Only the reviewed build is accepted. Keep historical MSYS2 packages separate."""
    profile = "windows-encode-source.json"
    raw = (MATERIALS / profile).read_bytes()
    lock = json.loads(raw)
    base = json.loads((MATERIALS / "profiles/minimal-20261026.json").read_bytes())
    archive = next(entry for entry in base["artifacts"] if entry["id"] == "ffmpeg-source")
    if lock["sourceSha256"] != archive["sha256"] or lock["x264Sha256"] != X264_SHA256:
        raise ValueError("source pin mismatch")
    xname = f"libx264-{X264_BUILD}.dll"
    names = {row["file"] for row in base["binaries"] if row["group"] == "ffmpeg"} | {xname}
    if set(lock["binaries"]) != names or xname not in lock["binaries"]["avcodec-63.dll"]["imports"]:
        raise ValueError("incomplete encoder dependency set")
    files = {"runtime/" + name: pinned(binaries, name, item["sha256"])
             for name, item in lock["binaries"].items()}
    files["sources/" + archive["file"]] = pinned(sources, archive["file"], archive["sha256"])
    files[f"sources/x264-{X264_COMMIT}.tar.gz"] = pinned(x264.parent, x264.name, X264_SHA256)
    files["sources/" + profile] = raw
    for name in ("build-ffmpeg-runtime.py", "ffmpeg_unix_profiles.py"):
        data = Path(__file__).with_name(name).read_bytes().replace(b"\r\n", b"\n")
        if hashlib.sha256(data).hexdigest() != lock["recipes"][name]:
            raise ValueError(f"recipe mismatch: {name}")
        files["sources/" + name] = data
    for item in base["texts"]:
        if item["path"].startswith(("toolchain/", "ffmpeg/")):
            files["licenses/" + item["path"]] = pinned(MATERIALS, item["path"], item["sha256"])
    licenses = json.loads((MATERIALS / "unix-runtime-materials.json").read_bytes())
    for name, digest in licenses["ffmpeg"]["encodeAdditionalLicenseFiles"].items():
        files["licenses/" + name] = pinned(MATERIALS, name, digest)
    files["sources/BUILD.md"] = (MATERIALS / "windows-encode-build.md").read_bytes()
    return finish(files, {"kind": "ffmpeg-encode", "platform": "windows-x64",
                          "scope": "local-test-only", "distributionApproved": False,
                          "materials": profile, "materialsSha256": hashlib.sha256(raw).hexdigest(),
                          "sourceClosure": "pinned-sources-and-recipes"})


def members(kind, binaries, sources, x264=None):
    if kind == "ffmpeg-encode" and x264 is not None:
        return source_encode(binaries, sources, x264)
    cpu = kind == "onnxruntime-cpu"
    encode = kind == "ffmpeg-encode"
    profile = "materials-lock.json" if encode else "profiles/minimal-20261026.json"
    raw = (MATERIALS / profile).read_bytes()
    lock = json.loads(raw)
    group = "onnxruntime-cpu" if cpu else "ffmpeg"
    files = {}
    for item in lock["binaries"]:
        if item["group"] == group and not item.get("packagingScope"):
            name = item["file"]
            files["runtime/" + name] = pinned(binaries, name, item["sha256"])
    if not files or (any("x264" in n for n in files) != encode):
        raise ValueError("runtime profile mismatch")
    for text in lock["texts"]:
        if text["path"].startswith("onnxruntime/") != cpu:
            continue
        base = sources if text.get("external") else MATERIALS
        files["licenses/" + text["path"]] = pinned(
            base, text.get("externalPath", text["path"]), text["sha256"])
    if encode:
        licenses = json.loads((MATERIALS / "unix-runtime-materials.json").read_bytes())
        for name, digest in licenses["ffmpeg"]["encodeAdditionalLicenseFiles"].items():
            files["licenses/" + name] = pinned(MATERIALS, name, digest)
    # The general lock's old LGPL distribution recipe is not the x264 build recipe.
    ids = {"ort-wheel"} if cpu else {"ffmpeg-source"}
    if not cpu and not encode:
        ids.add("ffmpeg-build-recipes")
    artifacts = {}
    for entry in lock["artifacts"]:
        if entry["id"] in ids:
            data = pinned(sources, entry["file"], entry["sha256"])
            artifacts[entry["id"]] = entry["sha256"]
            if not cpu:
                files["sources/" + entry["file"]] = data
    if artifacts.keys() != ids:
        raise ValueError("missing source artifact")
    record = {"kind": kind, "platform": "windows-x64", "scope": "local-test-only",
              "distributionApproved": False, "materials": profile,
              "materialsSha256": hashlib.sha256(raw).hexdigest(), "artifacts": artifacts,
              "sourceClosure": None if cpu else lock["sourceClosure"]["ffmpegStaticDependencies"]}
    return finish(files, record)


def finish(files, record):
    files["runtime.json"] = (json.dumps(record, indent=2, sort_keys=True) + "\n").encode()
    files["SHA256SUMS.txt"] = "".join(
        f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(files.items())
    ).encode()
    return files


def verify(path, expected):
    with zipfile.ZipFile(path) as archive:
        if sorted(archive.namelist()) != sorted(expected):
            raise ValueError(f"wrong members: {path.name}")
        for name, data in expected.items():
            if archive.read(name) != data:
                raise ValueError(f"wrong contents: {name}")


def run(args):
    target = local_path(args.output, "tests", fresh=not args.verify)
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        stage = Path(tmp) / "packages"
        if not args.verify:
            stage.mkdir()
        for kind in KINDS:
            expected = members(kind, getattr(args, kind.replace("-", "_")), args.materials, args.x264_source)
            path = (target if args.verify else stage) / f"{kind}-windows-x64-local.zip"
            if args.verify:
                local_path(path, "tests")
            else:
                with zipfile.ZipFile(path, "x") as archive:
                    for name, data in sorted(expected.items()):
                        archive.writestr(zipfile.ZipInfo(name), data, zipfile.ZIP_DEFLATED)
            verify(path, expected)
            print(hashlib.sha256(path.read_bytes()).hexdigest(), path.name)
        if not args.verify:
            stage.rename(target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in (*KINDS, "materials", "output"):
        parser.add_argument("--" + option, type=Path, required=True)
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--x264-source", type=Path, help="Select the source-built encoding profile")
    try:
        run(parser.parse_args())
    except (ValueError, OSError, zipfile.BadZipFile) as error:
        sys.exit(str(error))
