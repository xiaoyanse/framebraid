"""Archive round trips and negative cases for local Unix candidate packages."""
import argparse
from copy import deepcopy
import io
import json
from pathlib import Path
import runpy
import sys
import tarfile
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
    record = {"schemaVersion": 1, "target": platform,
              "version": source.get("version", ort["version"]),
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


class FormalReleaseTests(unittest.TestCase):
    def test_formal_release_is_explicit_and_marks_candidate_distribution(self):
        library = candidate_elf(62)
        materials = fixture_materials("linux-x64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "formal.tar.gz"
            write_archive(target, ort_members("linux-x64", library, materials),
                          "linux-x64", "onnxruntime-cpu", "0.9.0", formal_release=True)
            self.assertEqual(verify_archive(target)["platform"], "linux-x64")
            manifest = json.loads(package["archive_members"](target)[package["MANIFEST"]].data)
            self.assertFalse(manifest["releaseEligible"])
            self.assertEqual(manifest["distribution"], "release-candidate")

    def test_formal_release_rejects_preview_versions_other_platforms_and_kinds(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "formal.tar.gz"
            for platform, kind, version in (
                ("linux-x64", "sdk", "0.9.0-preview.1"),
                ("android-arm64", "sdk", "0.9.0"),
                ("linux-x64", "unknown-kind", "0.9.0"),
            ):
                with self.subTest(platform=platform, kind=kind, version=version):
                    with self.assertRaisesRegex(ValueError, "formal release covers only"):
                        write_archive(target, {}, platform, kind, version, formal_release=True)
            self.assertFalse(target.exists())

    def test_preview_and_formal_flags_are_mutually_exclusive(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "both.tar.gz"
            with self.assertRaisesRegex(ValueError, "mutually exclusive"):
                write_archive(target, {}, "linux-x64", "sdk", "0.9.0",
                              public_preview=True, formal_release=True)
            self.assertFalse(target.exists())

    def test_local_candidate_mode_unchanged_for_formal_versions(self):
        library = candidate_elf(62)
        materials = fixture_materials("linux-x64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "candidate.tar.gz"
            write_archive(target, ort_members("linux-x64", library, materials),
                          "linux-x64", "onnxruntime-cpu", "0.9.0")
            manifest = json.loads(package["archive_members"](target)[package["MANIFEST"]].data)
            self.assertNotIn("distribution", manifest)
            self.assertFalse(manifest["releaseEligible"])
            self.assertEqual(verify_archive(target)["kind"], "onnxruntime-cpu")

    def test_formal_sdk_verifier_binds_present_sdk_version_to_manifest(self):
        platform = "linux-x64"
        library = candidate_elf(62)
        filenames = package["sdk_library_names"](platform)
        rows = [{"file": name, "bytes": len(library), "sha256": package["digest"](library)}
                for name in filenames]
        record = {"platform": platform, "binaries": rows}
        members = {"sdk/" + name: Entry(library, 0o755) for name in filenames}
        members["sdk/build-record.json"] = package["json_entry"](record)
        for name in ("LICENSE", "NOTICE", "INTEGRATION.md", "RELEASE-NOTES.md", "third-party/README.md",
                     "include/am_camera.h", "include/am_vision.h", "bindings/csharp/Native.cs",
                     "bindings/python/amrt_sdk.py"):
            members["sdk/" + name] = Entry(b"fixture")
        members[package["SDK_THIRD_PARTY_NOTICE"]] = Entry(b"third-party declaration")
        with tempfile.TemporaryDirectory() as output:
            mismatch = Path(output) / "mismatch.tar.gz"
            members["sdk/build-record.json"] = package["json_entry"]({**record, "sdkVersion": "0.8.9"})
            write_archive(mismatch, dict(members), platform, "sdk", "0.9.0", formal_release=True)
            with self.assertRaisesRegex(ValueError, "invalid SDK archive layout"):
                verify_archive(mismatch)
            without_version = Path(output) / "without-version.tar.gz"
            members["sdk/build-record.json"] = package["json_entry"](record)
            write_archive(without_version, dict(members), platform, "sdk", "0.9.0", formal_release=True)
            self.assertEqual(verify_archive(without_version)["kind"], "sdk")

    def test_verify_rejects_tampered_archive_member(self):
        library = candidate_elf(62)
        materials = fixture_materials("linux-x64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "formal.tar.gz"
            write_archive(target, ort_members("linux-x64", library, materials),
                          "linux-x64", "onnxruntime-cpu", "0.9.0", formal_release=True)
            tampered = Path(output) / "tampered.tar.gz"
            members = package["archive_members"](target)
            name = "runtime/libonnxruntime.so.1.24.1"
            members[name] = Entry(b"\x7fELF" + bytes(len(members[name].data) - 4), 0o755)
            with tarfile.open(tampered, "w:gz") as bundle:
                for member_name, entry in sorted(members.items()):
                    info = tarfile.TarInfo(member_name)
                    if entry.link:
                        info.type = tarfile.SYMTYPE
                        info.linkname = entry.link
                    else:
                        info.mode = entry.mode
                        info.size = len(entry.data)
                        bundle.addfile(info, io.BytesIO(entry.data))
            with self.assertRaisesRegex(ValueError, "SHA256SUMS"):
                verify_archive(tampered)

    def test_checkout_binding_rejects_mismatched_commit_and_dirty_checkout(self):
        binding = sys.modules["delivery_checkout"]
        with patch.object(binding, "checkout_commit",
                          return_value="b16b00b5" + "0" * 32):
            with self.assertRaisesRegex(ValueError, "does not match the packaging checkout"):
                binding.require_sdk_checkout("unused-root", "c0ffee00" + "0" * 32, formal=True)
        with patch.object(binding, "checkout_commit",
                          return_value="c0ffee00" + "0" * 32), \
             patch.object(binding, "dirty_checkout", return_value=True):
            with self.assertRaisesRegex(ValueError, "clean checkout"):
                binding.require_sdk_checkout("unused-root", "c0ffee00" + "0" * 32, formal=True)
            binding.require_sdk_checkout("unused-root", "c0ffee00" + "0" * 32, formal=False)

    def test_preview_binding_message_and_commit_only_semantics_are_unchanged(self):
        binding = sys.modules["delivery_checkout"]
        with patch.object(binding, "checkout_commit",
                          return_value="b16b00b5" + "0" * 32):
            with self.assertRaisesRegex(ValueError, "public preview build record does not match checkout"):
                binding.require_sdk_checkout("unused-root", "c0ffee00" + "0" * 32, formal=False)

    def test_formal_sdk_packaging_binds_checkout_and_passes_on_match(self):
        library = candidate_elf(62)
        filenames = package["sdk_library_names"]("linux-x64")
        rows = [{"file": name, "bytes": len(library), "sha256": package["digest"](library)}
                for name in filenames]
        record = {"schemaVersion": 1, "platform": "linux-x64",
                  "targetTriple": "x86_64-unknown-linux-gnu", "configuration": "release",
                  "exitCode": 0, "sourceCommit": "c0ffee00" + "0" * 32,
                  "toolchain": {"glibcVersion": "2.36"}, "binaries": rows}

        def fake_check_output(command, text=True):
            if "ls-files" in command:
                names = ("sdk/third-party/README.md" if "sdk/third-party" in command
                         else "sdk/include/am_camera.h")
                return (names + "\0").encode("utf-8")
            raise AssertionError("unexpected subprocess call: %r" % (command,))

        with tempfile.TemporaryDirectory() as work:
            record_path = Path(work) / "build-record.json"
            record_path.write_bytes(package["json_entry"](record).data)
            dll_dir = Path(work) / "libs"
            dll_dir.mkdir()
            for name in filenames:
                (dll_dir / name).write_bytes(library)
            args = argparse.Namespace(platform="linux-x64", version="0.9.0", dll_dir=dll_dir,
                                      build_record=record_path, public_preview=False,
                                      formal_release=True)
            binding = sys.modules["delivery_checkout"]
            with patch.object(binding, "checkout_commit", return_value=record["sourceCommit"]), \
                 patch.object(binding, "dirty_checkout", return_value=True):
                with self.assertRaisesRegex(ValueError, "clean checkout"):
                    package["sdk_package"](args)
            with patch.dict(package, {"subprocess": argparse.Namespace(check_output=fake_check_output)}), \
                 patch.object(binding, "checkout_commit", return_value=record["sourceCommit"]), \
                 patch.object(binding, "dirty_checkout", return_value=False):
                artifacts = package["sdk_package"](args)
            self.assertIn("sdk/build-record.json", artifacts)
            self.assertIn("sdk/RELEASE-NOTES.md", artifacts)
            self.assertIn("sdk/libam_camera.so", artifacts)


class ArchiveTests(unittest.TestCase):
    def test_rknn_not_distributable_even_outside_runtime(self):
        with tempfile.TemporaryDirectory() as output:
            target = Path(output) / "candidate.zip"
            for name in ("sdk/vendor/librknnrt.so", "other/librknnrt.so.2",
                         "assets/example.rknn"):
                with self.assertRaisesRegex(ValueError, "RKNN"):
                    write_archive(target, {name: Entry(b"test")}, "android-arm64", "sdk", "0.10.0")
                self.assertFalse(target.exists())
            with zipfile.ZipFile(target, "w") as archive:
                info = zipfile.ZipInfo("extra/librknnrt.so")
                info.external_attr = 0o100644 << 16
                archive.writestr(info, b"test")
            with self.assertRaisesRegex(ValueError, "RKNN"):
                verify_archive(target)

    def test_renamed_rknn_library_is_rejected_by_digest(self):
        materials = deepcopy(package["material_profiles"]())
        rknn = materials["rknn"]
        self.assertEqual(set(rknn["platforms"]), {"linux-arm64", "android-arm64"})
        for source in rknn["platforms"].values():
            self.assertRegex(source["sha256"], r"^[a-f0-9]{64}$")
        rknn["platforms"]["linux-arm64"]["sha256"] = package["digest"](b"fixture")
        with fixture_lock(materials), self.assertRaisesRegex(ValueError, "RKNN"):
            package["reject_rknn_payloads"]({"extra/renamed.bin": Entry(b"fixture")})

    def test_public_preview_is_explicit_and_readable(self):
        library = candidate_elf(62)
        materials = fixture_materials("linux-x64", library)
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            target = Path(output) / "preview.tar.gz"
            write_archive(target, ort_members("linux-x64", library, materials),
                          "linux-x64", "onnxruntime-cpu", "0.8.8-preview.1", public_preview=True)
            self.assertEqual(verify_archive(target)["platform"], "linux-x64")
            manifest = json.loads(package["archive_members"](target)[package["MANIFEST"]].data)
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

    def test_ort_arm64_record_requires_platform_version(self):
        library = candidate_elf(183)
        materials = fixture_materials("linux-arm64", library)
        ort = materials["onnxruntime"]
        source = ort["platforms"]["linux-arm64"]
        self.assertNotEqual(source["version"], ort["version"])
        self.assertEqual(package["ort_lock_version"](ort["platforms"]["linux-x64"], ort),
                         ort["version"])
        with tempfile.TemporaryDirectory() as output, fixture_lock(materials):
            for valid in (True, False):
                target = Path(output) / f"arm64-{valid}.tar.gz"
                members = ort_members("linux-arm64", library, materials)
                if not valid:
                    record = json.loads(members["build-record.json"].data)
                    record["version"] = ort["version"]
                    members["build-record.json"] = package["json_entry"](record)
                write_archive(target, members, "linux-arm64", "onnxruntime-cpu", "0.10.0")
                if valid:
                    self.assertEqual(verify_archive(target)["platform"], "linux-arm64")
                else:
                    with self.assertRaisesRegex(ValueError, "provenance"):
                        verify_archive(target)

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
