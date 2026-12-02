"""只验证构建身份和真实版本导出，不初始化媒体或推理运行库。"""

import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from local_paths import local_path


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "sdk/bindings/python"))
import amrt_sdk as a
from library_names import library_name, library_path
from importlib.util import module_from_spec, spec_from_file_location
host_spec = spec_from_file_location("host_platform", Path(__file__).with_name("host_platform.py"))
host = module_from_spec(host_spec)
host_spec.loader.exec_module(host)


def run(*command, cwd, env=None):
    return subprocess.check_output(command, cwd=cwd, env=env, text=True, encoding="utf-8").strip()


def git(root, *args):
    return run("git", *args, cwd=root)


def commit(root):
    git(root, "add", ".")
    git(root, "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
        "-c", "commit.gpgsign=false", "commit", "--quiet", "--no-verify", "-m", "fixture")
    return git(root, "rev-parse", "HEAD")


STANDARD_STRING_FIELDS = (
    "Comments", "CompanyName", "FileDescription", "FileVersion", "InternalName",
    "LegalCopyright", "LegalTrademarks", "OriginalFilename", "PrivateBuild",
    "ProductName", "ProductVersion", "SpecialBuild",
)


def _version_dll():
    version_dll = c.WinDLL("version")
    version_dll.GetFileVersionInfoSizeW.argtypes = (c.c_wchar_p, c.POINTER(c.c_uint32))
    version_dll.GetFileVersionInfoSizeW.restype = c.c_uint32
    version_dll.GetFileVersionInfoW.argtypes = (c.c_wchar_p, c.c_uint32, c.c_uint32, c.c_void_p)
    version_dll.GetFileVersionInfoW.restype = c.c_int
    version_dll.VerQueryValueW.argtypes = (c.c_void_p, c.c_wchar_p, c.POINTER(c.c_void_p), c.POINTER(c.c_uint))
    version_dll.VerQueryValueW.restype = c.c_int
    return version_dll


def file_version_info(path):
    """读取 DLL 的 Windows 版本资源：固定信息、Translation 与标准字符串字段；没有版本资源时返回 None。"""
    version_dll = _version_dll()
    size = version_dll.GetFileVersionInfoSizeW(str(path), None)
    if not size:
        return None
    data = c.create_string_buffer(size)
    if not version_dll.GetFileVersionInfoW(str(path), 0, size, data):
        return None
    base = c.cast(data, c.c_void_p).value

    def query(sub_block):
        found = c.c_void_p()
        found_size = c.c_uint()
        if not version_dll.VerQueryValueW(data, sub_block, c.byref(found), c.byref(found_size)):
            return None, None
        return found.value, found_size.value

    values = {"Translations": []}
    address, _ = query("\\")
    if address is not None and base is not None:
        signature, _, file_ms, file_ls, product_ms, product_ls = struct.unpack_from("<6I", data, address - base)
        if signature == 0xFEEF04BD:
            values["NumericFileVersion"] = (file_ms >> 16, file_ms & 0xFFFF, file_ls >> 16, file_ls & 0xFFFF)
            values["NumericProductVersion"] = (product_ms >> 16, product_ms & 0xFFFF, product_ls >> 16, product_ls & 0xFFFF)

    address, block_size = query("\\VarFileInfo\\Translation")
    if address is not None and base is not None:
        words = struct.unpack_from("<%dH" % (block_size // 2), data, address - base)
        values["Translations"] = [(words[index], words[index + 1]) for index in range(0, len(words), 2)]

    for language, codepage in values["Translations"]:
        for field in STANDARD_STRING_FIELDS:
            text_address, _ = query("\\StringFileInfo\\%04x%04x\\%s" % (language, codepage, field))
            if text_address is None:
                continue
            text = c.cast(c.c_void_p(text_address), c.c_wchar_p).value
            if text is not None:
                values[field] = text
    return values


class VersionTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="version-", dir=WORK)
        self.addCleanup(self.temporary.cleanup)
        self.base = Path(self.temporary.name)

    def fixture(self, directory, version="8.7.6"):
        root = self.base / directory
        crate = root / "crates/sdk-support"
        (crate / "src").mkdir(parents=True)
        (root / ".gitattributes").write_text("* -text\n", encoding="utf-8")
        (root / "Cargo.toml").write_text(
            '[workspace]\nmembers=["crates/sdk-support"]\nresolver="2"\n'
            '[workspace.package]\nversion="' + version + '"\nedition="2021"\n', encoding="utf-8")
        (crate / "Cargo.toml").write_text(
            '[package]\nname="version-probe"\nversion.workspace=true\nedition.workspace=true\n',
            encoding="utf-8")
        (crate / "build.rs").write_bytes((ROOT / "crates/sdk-support/build.rs").read_bytes())
        (crate / "src/main.rs").write_text(
            'include!(concat!(env!("OUT_DIR"), "/sdk_version.rs"));\n'
            'fn main() { for s in [PACKAGE_VERSION, BUILD_TARGET, BUILD_NOTES] '
            '{ println!("{}", s.to_str().unwrap()); } }\n', encoding="utf-8")
        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(self.base / "target")
        run("cargo", "generate-lockfile", "--offline", cwd=root, env=env)
        return root, env

    def probe(self, root, env):
        lines = run("cargo", "run", "--quiet", "--locked", "--offline", cwd=root, env=env).splitlines()
        self.assertEqual(len(lines), 3)
        return lines[0], lines[1], dict(item.split("=", 1) for item in lines[2].split(";"))

    def test_cargo_rebuild_tracks_version_head_and_dirty_inputs(self):
        root, env = self.fixture("repository")
        git(root, "init", "--quiet")
        first_commit = commit(root)
        first = self.probe(root, env)
        self.assertEqual(first[0], "8.7.6")
        self.assertEqual(first[2]["source_commit"], first_commit)
        self.assertEqual(first[2]["source_state"], "clean")
        manifest = root / "Cargo.toml"
        manifest.write_text(manifest.read_text().replace("8.7.6", "8.7.7"), encoding="utf-8")
        run("cargo", "generate-lockfile", "--offline", cwd=root, env=env)
        second_commit = commit(root)
        second = self.probe(root, env)
        self.assertEqual(second[0], "8.7.7")
        self.assertEqual(second[2]["source_commit"], second_commit)
        # 只推进提交、不改编译输入，也必须刷新嵌入的提交号。
        (root / "NOTES.md").write_text("fixture", encoding="utf-8")
        third_commit = commit(root)
        self.assertNotEqual(second_commit, third_commit)
        self.assertEqual(self.probe(root, env)[2]["source_commit"], third_commit)
        source = root / "crates/sdk-support/src/main.rs"
        source.write_text(source.read_text() + "// changed\n", encoding="utf-8")
        self.assertEqual(self.probe(root, env)[2]["source_state"], "dirty")
        self.assertEqual(first[2]["profile"], "debug")
        self.assertEqual(first[2]["support_shared_frames"], "disabled")

    def test_source_archive_does_not_claim_parent_repository(self):
        git(self.base, "init", "--quiet")
        (self.base / "outer.txt").write_text("outer repository", encoding="utf-8")
        commit(self.base)
        root, env = self.fixture("source-archive")
        value = self.probe(root, env)
        self.assertEqual(value[0], "8.7.6")
        self.assertEqual(value[2]["source_commit"], "unknown")
        self.assertEqual(value[2]["source_state"], "unknown")
        self.assertTrue(value[1])

    def test_both_real_dll_exports_agree_with_this_build(self):
        import tomllib
        expected = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
        target = run("rustc", "-vV", cwd=ROOT).split("host: ", 1)[1].splitlines()[0]
        values = []
        for key, prefix in [("camera", "amc_"), ("vision", "amv_")]:
            path = library_path(DLL_DIR, key).resolve(strict=True)
            library = c.CDLL(str(path))
            a.bind(library, prefix, require_all=True)
            function = getattr(library, prefix + "get_version_info")
            result = a.am_version_info_t()
            result.struct_size = c.sizeof(result)
            self.assertEqual(function(c.byref(result)), a.AM_OK)
            self.assertEqual(function(None), a.AM_ERR_SDK_NULL_ARGUMENT)
            self.assertEqual(result.package_version_utf8.decode(), expected)
            self.assertEqual(result.build_target_utf8.decode(), target)
            self.assertEqual((result.abi_major, result.abi_minor), (a.AM_ABI_VERSION >> 16, a.AM_ABI_VERSION & 0xffff))
            notes = dict(item.split("=", 1) for item in result.runtime_notes_utf8.decode().split(";"))
            self.assertEqual(notes["source_commit"], git(ROOT, "rev-parse", "HEAD"))
            self.assertEqual(notes["profile"], DLL_DIR.name)
            self.assertEqual(notes["support_shared_frames"], "enabled" if host.SHARED_FRAMES_IMPLEMENTED else "disabled")
            state = git(ROOT, "status", "--porcelain", "--untracked-files=all", "--",
                        "Cargo.toml", "Cargo.lock", "crates", "src")
            self.assertEqual(notes["source_state"], "dirty" if state else "clean")
            values.append((result.package_version_utf8, result.build_target_utf8, result.runtime_notes_utf8))
            OBSERVATIONS.append({"file": library_name(key), "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                                 "version": expected, "target": target, "notes": notes})
        self.assertEqual(values[0], values[1])

    @unittest.skipUnless(sys.platform == "win32", "Windows 文件版本资源只在 Windows 动态库上存在")
    def test_dll_file_properties_match_this_build(self):
        import tomllib
        workspace_version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
        expected_copyright = None
        for line in (ROOT / "NOTICE").read_text(encoding="utf-8").splitlines():
            stripped = line.strip()
            if stripped.startswith("Copyright "):
                expected_copyright = stripped
                break
        self.assertTrue(expected_copyright, "NOTICE 缺少 Copyright 行")
        core = workspace_version.split("-", 1)[0].split("+", 1)[0]
        numbers = [int(part) for part in core.split(".")]
        numeric = tuple(numbers + [0] * (4 - len(numbers)))
        version_text = ".".join(str(part) for part in numeric)
        camera_name = library_path(DLL_DIR, "camera").name
        vision_name = library_path(DLL_DIR, "vision").name
        expected = [
            (camera_name, Path(camera_name).stem, "FrameBraid Media SDK"),
            (vision_name, Path(vision_name).stem, "FrameBraid Vision SDK"),
        ]
        for name, internal_name, description in expected:
            values = file_version_info(DLL_DIR / name)
            self.assertIsNotNone(values, f"{name}: 没有版本资源")
            self.assertEqual(values.get("Translations"), [(0x409, 1200)], f"{name}: Translation 不符")
            self.assertEqual(values.get("FileVersion"), version_text, f"{name}: FileVersion 不符")
            self.assertEqual(values.get("ProductVersion"), version_text, f"{name}: ProductVersion 不符")
            self.assertEqual(values.get("NumericFileVersion"), numeric, f"{name}: NumericFileVersion 不符")
            self.assertEqual(values.get("NumericProductVersion"), numeric, f"{name}: NumericProductVersion 不符")
            self.assertEqual(values.get("OriginalFilename"), name, f"{name}: OriginalFilename 不符")
            self.assertEqual(values.get("InternalName"), internal_name, f"{name}: InternalName 不符")
            self.assertEqual(values.get("FileDescription"), description, f"{name}: FileDescription 不符")
            self.assertEqual(values.get("ProductName"), "FrameBraid SDK", f"{name}: ProductName 不符")
            self.assertEqual(values.get("LegalCopyright"), expected_copyright, f"{name}: LegalCopyright 不符")
            self.assertIn(values.get("CompanyName"), (None, ""), f"{name}: CompanyName 应为空或不存在")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--dll-dir", type=Path, required=True)
    parser.add_argument("--work-dir", type=Path, required=True)
    args = parser.parse_args()
    DLL_DIR = args.dll_dir.resolve(strict=True)
    WORK = local_path(args.work_dir, "tests")
    WORK.mkdir(parents=True, exist_ok=True)
    OBSERVATIONS = []
    result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(VersionTests))
    print(json.dumps({"tests": result.testsRun, "failures": len(result.failures),
                      "errors": len(result.errors), "dlls": OBSERVATIONS}, ensure_ascii=False))
    sys.exit(0 if result.wasSuccessful() else 1)
