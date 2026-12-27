"""Package Windows release-candidate delivery assets.

Inputs: a clean verified checkout (SOURCE_ROOT), the Release build output
directory holding the two DLLs (DLL_DIR), and the build record produced
with that build (BUILD_RECORD). Outputs, in --output: the bare DLL pair,
the Windows SDK zip, the source zip (``git archive`` of SOURCE_ROOT's
HEAD), SHA256SUMS.txt over the bare DLLs, and the standalone build record.
Package and source counts are derived from the inputs, not pinned per
release. Refuses dirty checkouts, records that disagree with HEAD or the
DLL bytes, and forbidden archive entries.
"""
import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

DLLS = ("am_camera.dll", "am_vision.dll")
DOC_FILES = ("sdk/INTEGRATION.md", "sdk/RELEASE-NOTES.md", "LICENSE")
REQUIRED = {"INTEGRATION.md", "LICENSE", "RELEASE-NOTES.md", "SHA256SUMS.txt", "build-record.json"}
FORBIDDEN_SUFFIXES = (".pyc", ".pyo", ".exp", ".lib", ".onnx")
FORBIDDEN_PARTS = {"__pycache__", ".local"}
SDK_PREFIX_LEN = len("sdk/")
# AGPL-3.0 test-fixture weights must not ship in any package or source zip;
# see AGENTS.md and docs/RELEASE_CHECKLIST.md.
TEST_MODELS_EXCLUDE = "sdk/third-party/test-models"
TEST_MODELS_PREFIX = TEST_MODELS_EXCLUDE + "/"


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root, text=True).strip()


def collect_sources(root):
    tracked = git(root, "ls-files", "sdk/include", "sdk/bindings").split()
    return [
        name
        for name in tracked
        if Path(name).suffix in (".h", ".cs", ".py", ".json") and "__pycache__" not in name
    ]


def stage_package(root, package, sources):
    for name in sources:
        target = package / name[SDK_PREFIX_LEN:]
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / name, target)
    for name in DOC_FILES:
        shutil.copyfile(root / name, package / Path(name).name)


def check_package(files, package_root):
    forbidden = [
        str(path)
        for path in files
        if FORBIDDEN_PARTS & set(path.relative_to(package_root).parts)
        or path.suffix.lower() in FORBIDDEN_SUFFIXES
    ]
    if forbidden:
        raise SystemExit(f"forbidden entries: {forbidden}")
    missing = REQUIRED - {path.name for path in files}
    if missing:
        raise SystemExit(f"missing required entries: {sorted(missing)}")


def write_windows_zip(out, package_name, files, package_files):
    windows_zip = out / f"{package_name}.zip"
    with zipfile.ZipFile(windows_zip, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in files:
            archive.write(path, path.relative_to(out).as_posix())
    with zipfile.ZipFile(windows_zip) as archive:
        names = archive.namelist()
        if len(names) != package_files or any(name.endswith("/") for name in names):
            raise SystemExit(f"zip entry count mismatch (expected {package_files} files, no directories)")
        for name in DLLS:
            zipped = hashlib.sha256(archive.read(f"{package_name}/sdk/{name}")).hexdigest()
            if zipped != sha(out / name):
                raise SystemExit(f"zip DLL differs from bare DLL: {name}")
    return windows_zip


def write_source_zip(root, out, source_name, commit, excludes):
    source_zip = out / f"{source_name}.zip"
    command = ["git", "archive", "--format=zip", f"--output={source_zip}", commit,
               *(f":(exclude){pattern}" for pattern in [TEST_MODELS_EXCLUDE, *excludes])]
    subprocess.check_call(command, cwd=root)
    with zipfile.ZipFile(source_zip) as archive:
        names = archive.namelist()
        source_entries = len(names)
        leaked = [name for name in names if name.startswith(TEST_MODELS_PREFIX)]
        if leaked:
            raise SystemExit(f"AGPL-3.0 test fixture models leaked into source zip: {leaked}")
        for expected in ("crates/vision/src/executor.rs", "crates/vision/src/executor/tests.rs",
                         "crates/camera-ffi/src/encode/frame_gpu.rs"):
            if expected not in names:
                raise SystemExit(f"source zip lacks {expected}")
    return source_zip, source_entries


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source_root", type=Path, help="verified checkout of the release commit")
    parser.add_argument("dll_dir", type=Path, help="Release build output directory with the two DLLs")
    parser.add_argument("build_record", type=Path, help="build-record.json produced with that build")
    parser.add_argument("--version", required=True, help="release version, e.g. 0.13.1")
    parser.add_argument("--output", type=Path,
                        help="asset output directory (default: <source_root>/.local/release/v<version>)")
    parser.add_argument("--package-tag", default="windows-x64",
                        help="platform tag in the package name FrameBraid-SDK-<tag>-<version>")
    parser.add_argument("--source-exclude", action="append", default=[], metavar="PATTERN",
                        help="pathspec pattern excluded from the source zip; repeatable")
    args = parser.parse_args()
    root, dll_dir, record_path = (arg.resolve() for arg in (args.source_root, args.dll_dir, args.build_record))
    package_name = f"FrameBraid-SDK-{args.package_tag}-{args.version}"
    source_name = f"FrameBraid-SDK-source-{args.version}"

    if git(root, "status", "--porcelain"):
        raise SystemExit("dirty checkout, refusing to package")
    commit = git(root, "rev-parse", "HEAD")
    record = json.loads(record_path.read_text(encoding="utf-8"))
    if record["sourceCommit"] != commit:
        raise SystemExit("build record disagrees with the packaged commit")
    for row in record["binaries"]:
        binary = dll_dir / row["file"]
        if binary.stat().st_size != row["bytes"] or sha(binary) != row["sha256"]:
            raise SystemExit(f"build record disagrees with DLL: {binary}")

    out = args.output.resolve() if args.output else root / ".local" / "release" / f"v{args.version}"
    if out.exists():
        raise SystemExit("output directory exists, refusing to overwrite")
    package = out / package_name / "sdk"
    package.mkdir(parents=True)
    for name in DLLS:
        shutil.copyfile(dll_dir / name, out / name)
        shutil.copyfile(dll_dir / name, package / name)
    sources = collect_sources(root)
    stage_package(root, package, sources)
    sums = "".join(f"{sha(out / name)}  {name}\n" for name in DLLS)
    (out / "SHA256SUMS.txt").write_text(sums, encoding="utf-8", newline="\n")
    shutil.copyfile(out / "SHA256SUMS.txt", package / "SHA256SUMS.txt")
    shutil.copyfile(record_path, out / "build-record.json")
    shutil.copyfile(record_path, package / "build-record.json")

    files = sorted(path for path in (out / package_name).rglob("*") if path.is_file())
    package_files = len(DLLS) + len(sources) + len(DOC_FILES) + 2
    if len(files) != package_files:
        raise SystemExit(f"package file count mismatch: {len(files)} (expected {package_files})")
    check_package(files, out / package_name)

    windows_zip = write_windows_zip(out, package_name, files, package_files)
    source_zip, source_entries = write_source_zip(root, out, source_name, commit, args.source_exclude)

    assets = [
        out / name
        for name in (*DLLS, windows_zip.name, source_zip.name, "SHA256SUMS.txt", "build-record.json")
    ]
    print(
        json.dumps(
            {
                "sourceCommit": commit,
                "packageFiles": len(files),
                "sourceEntries": source_entries,
                "assets": [
                    {"file": path.name, "bytes": path.stat().st_size, "sha256": sha(path)}
                    for path in assets
                ],
            },
            ensure_ascii=False,
            indent=1,
        )
    )


if __name__ == "__main__":
    main()
