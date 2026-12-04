"""Archive round trips and negative cases for local Unix candidate packages."""
from pathlib import Path
import runpy
import tempfile
import unittest
import zipfile


package = runpy.run_path(str(Path(__file__).with_name("package-unix-delivery.py")))
Entry = package["Entry"]
write_archive = package["write_archive"]
verify_archive = package["verify_archive"]


def ort_members(platform, machine):
    # Only the ELF header is read by the packaging gate.
    library = b"\x7fELF\x02\x01\x01" + bytes(9) + b"\x03\x00" + machine.to_bytes(2, "little") + bytes(44)
    filename = "libonnxruntime.so" if platform == "android-arm64" else "libonnxruntime.so.1.24.1"
    record = {"target": platform, "binaries": [{"file": filename, "bytes": len(library),
                                                  "sha256": package["digest"](library)}]}
    members = {"runtime/" + filename: Entry(library, 0o755),
               "build-record.json": package["json_entry"](record)}
    package["add_licenses"](members, package["runtime_licenses"](package["material_profiles"](),
                                                                 "onnxruntime-cpu"))
    return members


class ArchiveTests(unittest.TestCase):
    def test_runtime_material_digests_are_valid_sha256(self):
        profiles = package["material_profiles"]()
        self.assertEqual(set(profiles["onnxruntime"]["platforms"]), set(package["PLATFORMS"]))
        for source in profiles["onnxruntime"]["platforms"].values():
            for key in ("sha256", "memberSha256"):
                self.assertRegex(source[key], r"^[a-f0-9]{64}$")

    def test_tar_preserves_executable_library_and_links(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "linux.tar.gz"
            members = ort_members("linux-x64", 62)
            members["runtime/libonnxruntime.so"] = Entry(link="libonnxruntime.so.1")
            members["runtime/libonnxruntime.so.1"] = Entry(link="libonnxruntime.so.1.24.1")
            write_archive(target, members, "linux-x64", "onnxruntime-cpu", "0.8.7")
            self.assertEqual(verify_archive(target)["members"], 8)
            actual = package["archive_members"](target)
            self.assertEqual(actual["runtime/libonnxruntime.so.1.24.1"].mode, 0o755)
            self.assertEqual(actual["runtime/libonnxruntime.so"].link, "libonnxruntime.so.1")

    def test_zip_rejects_duplicate_member(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "android.zip"
            write_archive(target, ort_members("android-arm64", 183),
                          "android-arm64", "onnxruntime-cpu", "0.8.7")
            self.assertEqual(verify_archive(target)["members"], 6)
            with zipfile.ZipFile(target, "a") as archive, self.assertWarns(UserWarning):
                archive.writestr("SHA256SUMS.txt", b"corrupted")
            with self.assertRaisesRegex(ValueError, "unexpected ZIP member"):
                verify_archive(target)

    def test_wrong_architecture_fails_even_with_valid_manifest(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "android.zip"
            write_archive(target, ort_members("android-arm64", 62),
                          "android-arm64", "onnxruntime-cpu", "0.8.7")
            with self.assertRaisesRegex(ValueError, "not a shared ELF64"):
                verify_archive(target)

    def test_tar_link_cannot_escape_runtime(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "linux.tar.gz"
            members = ort_members("linux-x64", 62)
            members["runtime/libonnxruntime.so"] = Entry(link="../licenses/onnxruntime/LICENSE")
            write_archive(target, members, "linux-x64", "onnxruntime-cpu", "0.8.7")
            with self.assertRaisesRegex(ValueError, "unsafe archive member"):
                verify_archive(target)

    def test_cross_build_glibc_record_uses_target_elf(self):
        build = runpy.run_path(str(Path(__file__).with_name("build-local-release.py")))
        with tempfile.TemporaryDirectory() as output:
            libc = Path(output) / "libc.so.6"
            libc.write_bytes(b"\x7fELF\x02\x01\x01" + bytes(11) + b"\xb7\x00" + bytes(44)
                             + b"GNU C Library (Debian GLIBC) stable release version 2.36.\0")
            record = build["toolchain_info"]("linux-arm64", libc)
            self.assertEqual(record["glibcVersion"], "2.36")
            self.assertEqual(record["glibcSha256"], package["digest"](libc.read_bytes()))
            with self.assertRaisesRegex(ValueError, "target ELF64 GNU libc"):
                build["toolchain_info"]("linux-x64", libc)


if __name__ == "__main__":
    unittest.main()
