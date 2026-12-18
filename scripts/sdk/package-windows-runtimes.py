"""Assemble local Windows runtime test ZIPs from pinned files. No release mode."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import zipfile

from local_paths import ROOT, is_junction, local_path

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


def members(kind, binaries, sources):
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
            expected = members(kind, getattr(args, kind.replace("-", "_")), args.materials)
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
    try:
        run(parser.parse_args())
    except (ValueError, OSError, zipfile.BadZipFile) as error:
        sys.exit(str(error))
