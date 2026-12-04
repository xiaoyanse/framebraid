"""Archive round trips and negative cases for local Unix candidate packages."""
from copy import deepcopy
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch
import zipfile


package = runpy.run_path(str(Path(__file__).with_name("package-unix-delivery.py")))
Entry = package["Entry"]
write_archive = package["write_archive"]
verify_archive = package["verify_archive"]


def candidate_elf(machine):
    return (b"\x7fELF\x02\x01\x01" + bytes(9) + b"\x03\x00"
            + machine.to_bytes(2, "little") + bytes(44))


def ort_members(platform, library, materials, filename=None, *, provenance=True):
    ort = materials["onnxruntime"]
    source = ort["platforms"][platform]
    filename = filename or Path(source["member"]).name
    record = {"schemaVersion": 1, "target": platform, "version": ort["version"],
              "license": ort["license"], "binaries": [{"file": filename, "bytes": len(library),
                                                       "sha256": package["digest"](library)}]}
    if provenance:
        record["upstreamPrebuilt"] = source
    members = {"runtime/" + filename: Entry(library, 0o755),
               "build-record.json": package["json_entry"](record)}
    if platform != "android-arm64":
        members.update(package["linux_links"](filename))
    package["add_licenses"](members, package["runtime_licenses"](materials, "onnxruntime-cpu"))
    return members


def fixture_materials(platform, library):
    materials = deepcopy(package["material_profiles"]())
    materials["onnxruntime"]["platforms"][platform]["memberSha256"] = package["digest"](library)
    return materials


def fixture_lock(materials):
    return patch.dict(verify_archive.__globals__, {"material_profiles": lambda: materials})


class ArchiveTests(unittest.TestCase):
    def test_public_preview_is_explicit_and_readable(self):
        library = candidate_elf(62)
        materials = fixture_materials("linux-x64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "preview.tar.gz"
            write_archive(target, ort_members("linux-x64", library, materials),
                          "linux-x64", "onnxruntime-cpu", "0.8.8-preview.1", public_preview=True)
            self.assertEqual(verify_archive(target)["platform"], "linux-x64")
            manifest = package["json"].loads(package["archive_members"](target)[package["MANIFEST"]].data)
            self.assertTrue(manifest["releaseEligible"])
            self.assertEqual(manifest["distribution"], "developer-preview")

    def test_public_preview_rejects_unapproved_platforms_profiles_and_versions(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "preview.tar.gz"
            for platform, kind, version in (
                ("linux-arm64", "sdk", "0.8.8-preview.1"),
                ("linux-x64", "ffmpeg-encode", "0.8.8-preview.1"),
                ("linux-x64", "sdk", "0.8.8"),
            ):
                with self.subTest(platform=platform, kind=kind, version=version):
                    with self.assertRaisesRegex(ValueError, "public preview covers only"):
                        write_archive(target, {}, platform, kind, version, public_preview=True)
            self.assertFalse(target.exists())

    def test_runtime_material_digests_are_valid_sha256(self):
        profiles = package["material_profiles"]()
        self.assertEqual(set(profiles["onnxruntime"]["platforms"]), set(package["PLATFORMS"]))
        for source in profiles["onnxruntime"]["platforms"].values():
            for key in ("sha256", "memberSha256"):
                self.assertRegex(source[key], r"^[a-f0-9]{64}$")

    def test_tar_preserves_executable_library_and_links(self):
        library = candidate_elf(62)
        materials = fixture_materials("linux-x64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "linux.tar.gz"
            members = ort_members("linux-x64", library, materials)
            write_archive(target, members, "linux-x64", "onnxruntime-cpu", "0.8.7")
            self.assertEqual(verify_archive(target)["members"], 8)
            actual = package["archive_members"](target)
            self.assertEqual(actual["runtime/libonnxruntime.so.1.24.1"].mode, 0o755)
            self.assertEqual(actual["runtime/libonnxruntime.so"].link, "libonnxruntime.so.1")

    def test_zip_rejects_duplicate_member(self):
        library = candidate_elf(183)
        materials = fixture_materials("android-arm64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "android.zip"
            write_archive(target, ort_members("android-arm64", library, materials),
                          "android-arm64", "onnxruntime-cpu", "0.8.7")
            self.assertEqual(verify_archive(target)["members"], 6)
            with zipfile.ZipFile(target, "a") as archive, self.assertWarns(UserWarning):
                archive.writestr("SHA256SUMS.txt", b"corrupted")
            with self.assertRaisesRegex(ValueError, "unexpected ZIP member"):
                verify_archive(target)

    def test_wrong_architecture_fails_even_with_valid_manifest(self):
        library = candidate_elf(62)
        materials = fixture_materials("android-arm64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "android.zip"
            write_archive(target, ort_members("android-arm64", library, materials),
                          "android-arm64", "onnxruntime-cpu", "0.8.7")
            with self.assertRaisesRegex(ValueError, "not a shared ELF64"):
                verify_archive(target)

    def test_ort_refuses_self_reported_member_without_trusted_provenance(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "android.zip"
            materials = package["material_profiles"]()
            members = ort_members("android-arm64", candidate_elf(183), materials, provenance=False)
            write_archive(target, members, "android-arm64", "onnxruntime-cpu", "0.8.7")
            with self.assertRaisesRegex(ValueError, "ORT upstream provenance"):
                verify_archive(target)

    def test_ort_refuses_substituted_elf_even_when_record_and_checksums_agree(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "android.zip"
            materials = package["material_profiles"]()
            members = ort_members("android-arm64", candidate_elf(183), materials)
            write_archive(target, members, "android-arm64", "onnxruntime-cpu", "0.8.7")
            with self.assertRaisesRegex(ValueError, "ORT library SHA-256"):
                verify_archive(target)

    def test_ort_refuses_wrong_filename_even_when_bytes_match_the_lock(self):
        library = candidate_elf(183)
        materials = fixture_materials("android-arm64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "android.zip"
            members = ort_members("android-arm64", library, materials, "libsubstitute.so")
            write_archive(target, members, "android-arm64", "onnxruntime-cpu", "0.8.7")
            with self.assertRaisesRegex(ValueError, "ORT library name"):
                verify_archive(target)

    def test_sdk_verifier_requires_third_party_notice(self):
        platform = "android-arm64"
        library = candidate_elf(183)
        filenames = package["sdk_library_names"](platform)
        rows = [{"file": name, "bytes": len(library), "sha256": package["digest"](library)}
                for name in filenames]
        members = {"jniLibs/arm64-v8a/" + name: Entry(library, 0o755) for name in filenames}
        members["sdk/build-record.json"] = package["json_entry"]({"platform": platform, "binaries": rows})
        for name in ("LICENSE", "NOTICE", "INTEGRATION.md", "RELEASE-NOTES.md", "third-party/README.md",
                     "include/am_camera.h", "include/am_vision.h", "bindings/csharp/Native.cs",
                     "bindings/python/amrt_sdk.py"):
            members["sdk/" + name] = Entry(b"fixture")
        with tempfile.TemporaryDirectory() as output:
            missing = Path(output) / "missing-notice.zip"
            write_archive(missing, dict(members), platform, "sdk", "0.8.7")
            with self.assertRaisesRegex(ValueError, "invalid SDK archive layout"):
                verify_archive(missing)
            present = Path(output) / "with-notice.zip"
            members[package["SDK_THIRD_PARTY_NOTICE"]] = Entry(b"third-party declaration")
            write_archive(present, members, platform, "sdk", "0.8.7")
            self.assertEqual(verify_archive(present)["kind"], "sdk")

    def test_tar_link_cannot_escape_runtime(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "linux.tar.gz"
            members = ort_members("linux-x64", candidate_elf(62), package["material_profiles"]())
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
