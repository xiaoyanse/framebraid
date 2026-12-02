#[allow(dead_code)]
#[path = "../build-support/version_info.rs"]
mod version_info;

use std::{ffi::OsStr, path::PathBuf};

#[cfg(windows)]
use std::path::Path;
use version_info::Fields;

fn camera_fields() -> Fields {
    Fields {
        file_description: "FrameBraid Media SDK",
        internal_name: "am_camera",
        original_filename: "am_camera.dll",
    }
}

#[test]
fn numeric_version_pads_three_parts_with_zero() {
    assert_eq!(version_info::numeric_version("0.8.5"), Ok([0, 8, 5, 0]));
}

#[test]
fn numeric_version_keeps_four_parts_unchanged() {
    assert_eq!(version_info::numeric_version("1.2.3.4"), Ok([1, 2, 3, 4]));
}

#[test]
fn numeric_version_strips_prerelease_and_build_metadata() {
    assert_eq!(
        version_info::numeric_version("0.9.0-beta.1+build.7"),
        Ok([0, 9, 0, 0])
    );
}

#[test]
fn numeric_version_rejects_empty_version() {
    assert!(version_info::numeric_version("").is_err());
}

#[test]
fn numeric_version_rejects_non_numeric_segment() {
    assert!(version_info::numeric_version("x.y").is_err());
}

#[test]
fn numeric_version_rejects_five_segments() {
    assert!(version_info::numeric_version("1.2.3.4.5").is_err());
}

#[test]
fn numeric_version_rejects_negative_segment() {
    assert!(version_info::numeric_version("1.-2").is_err());
}

#[test]
fn copyright_line_returns_first_copyright_line_trimmed() {
    let notice = "FrameBraid SDK\n\n  Copyright 2000 example  \nMore text\nCopyright 2001 other\n";
    assert_eq!(
        version_info::copyright_line(notice),
        Ok("Copyright 2000 example")
    );
}

#[test]
fn copyright_line_fails_without_copyright_line() {
    let notice = "FrameBraid SDK\n\nNo attribution here\n";
    assert!(version_info::copyright_line(notice).is_err());
}

#[test]
fn copyright_line_fails_when_holder_after_prefix_is_empty() {
    let notice = "Copyright   \nMore text\n";
    assert!(version_info::copyright_line(notice).is_err());
}

#[test]
fn rc_text_renders_fixed_info_and_all_string_fields() {
    let text = version_info::rc_text(
        &camera_fields(),
        "FrameBraid SDK",
        "Copyright 2000 example",
        [0, 8, 5, 0],
    )
    .unwrap();
    assert!(text.contains("1 VERSIONINFO"));
    assert!(text.contains("FILEVERSION 0, 8, 5, 0"));
    assert!(text.contains("PRODUCTVERSION 0, 8, 5, 0"));
    assert!(text.contains("FILEOS VOS_NT_WINDOWS32"));
    assert!(text.contains("FILETYPE VFT_DLL"));
    assert!(text.contains("FILEFLAGSMASK VS_FFI_FILEFLAGSMASK"));
    assert!(text.contains("FILEFLAGS VS_FFI_FILEFLAGS"));
    assert!(text.contains("VALUE \"FileDescription\", \"FrameBraid Media SDK\\0\""));
    assert!(text.contains("VALUE \"FileVersion\", \"0.8.5.0\\0\""));
    assert!(text.contains("VALUE \"InternalName\", \"am_camera\\0\""));
    assert!(text.contains("VALUE \"OriginalFilename\", \"am_camera.dll\\0\""));
    assert!(text.contains("VALUE \"ProductName\", \"FrameBraid SDK\\0\""));
    assert!(text.contains("VALUE \"ProductVersion\", \"0.8.5.0\\0\""));
    assert!(text.contains("VALUE \"LegalCopyright\", \"Copyright 2000 example\\0\""));
    assert!(text.contains("VALUE \"Translation\", 0x409, 1200"));
    assert!(!text.contains("CompanyName"));
    assert!(text
        .bytes()
        .all(|byte| (0x20..=0x7e).contains(&byte) || byte == b'\n'));
}

#[test]
fn rc_text_builds_version_text_from_numeric_parts() {
    let text = version_info::rc_text(
        &camera_fields(),
        "FrameBraid SDK",
        "Copyright 2000 example",
        [0, 9, 0, 0],
    )
    .unwrap();
    assert!(text.contains("FILEVERSION 0, 9, 0, 0"));
    assert!(text.contains("VALUE \"FileVersion\", \"0.9.0.0\\0\""));
    assert!(text.contains("VALUE \"ProductVersion\", \"0.9.0.0\\0\""));
    assert!(!text.contains("beta"));
}

#[test]
fn rc_text_rejects_non_ascii_input() {
    let fields = Fields {
        file_description: "媒体 SDK",
        internal_name: "am_camera",
        original_filename: "am_camera.dll",
    };
    assert!(version_info::rc_text(
        &fields,
        "FrameBraid SDK",
        "Copyright 2000 example",
        [0, 8, 5, 0]
    )
    .is_err());
}

#[test]
fn rc_text_rejects_double_quote_input() {
    let fields = Fields {
        file_description: "FrameBraid \"Media\" SDK",
        internal_name: "am_camera",
        original_filename: "am_camera.dll",
    };
    assert!(version_info::rc_text(
        &fields,
        "FrameBraid SDK",
        "Copyright 2000 example",
        [0, 8, 5, 0]
    )
    .is_err());
}

#[test]
fn rc_text_rejects_backslash_input() {
    let fields = Fields {
        file_description: "FrameBraid Media SDK",
        internal_name: "am\\camera",
        original_filename: "am_camera.dll",
    };
    assert!(version_info::rc_text(
        &fields,
        "FrameBraid SDK",
        "Copyright 2000 example",
        [0, 8, 5, 0]
    )
    .is_err());
}

#[test]
fn rc_text_rejects_empty_input() {
    assert!(
        version_info::rc_text(&camera_fields(), "", "Copyright 2000 example", [0, 8, 5, 0])
            .is_err()
    );
}

#[test]
fn rc_text_rejects_internal_name_not_matching_filename_stem() {
    let fields = Fields {
        file_description: "FrameBraid Media SDK",
        internal_name: "am_vision",
        original_filename: "am_camera.dll",
    };
    assert!(version_info::rc_text(
        &fields,
        "FrameBraid SDK",
        "Copyright 2000 example",
        [0, 8, 5, 0]
    )
    .is_err());
}

#[test]
fn kits_root_parses_registry_value_with_spaces_and_crlf() {
    let output = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows Kits\\Installed Roots\r\n    KitsRoot10    REG_SZ    C:\\Program Files (x86)\\Windows Kits\\10\\\r\n";
    assert_eq!(
        version_info::kits_root_from_reg_output(output),
        Some(PathBuf::from("C:\\Program Files (x86)\\Windows Kits\\10\\"))
    );
}

#[test]
fn kits_root_returns_none_without_registry_value_line() {
    assert_eq!(
        version_info::kits_root_from_reg_output("no installed roots here\r\n"),
        None
    );
}

// 以下三条按 Windows 路径写法断言资源编译器的查找与版本目录排序，只在 Windows 运行。
#[cfg(windows)]
#[test]
fn rc_on_path_finds_rc_in_first_directory_that_has_it() {
    let path = OsStr::new("Z:\\tools;C:\\sdk\\bin");
    let found = version_info::rc_on_path(Some(path), |candidate| {
        candidate == Path::new("C:\\sdk\\bin\\rc.exe")
    });
    assert_eq!(found, Some(PathBuf::from("C:\\sdk\\bin\\rc.exe")));
}

#[test]
fn rc_on_path_returns_none_when_path_missing_or_has_no_rc() {
    assert_eq!(version_info::rc_on_path(None, |_| true), None);
    assert_eq!(
        version_info::rc_on_path(Some(OsStr::new("Z:\\nothing")), |_| false),
        None
    );
}

#[cfg(windows)]
#[test]
fn newest_rc_prefers_highest_version_and_ignores_non_numeric_dirs() {
    let dirs = [
        PathBuf::from("10.0.19041.0"),
        PathBuf::from("arm64"),
        PathBuf::from("x64"),
        PathBuf::from("x86"),
        PathBuf::from("9.0"),
        PathBuf::from("10.0.26100.0"),
    ];
    let found = version_info::newest_rc(dirs.into_iter(), |candidate| {
        candidate == Path::new("10.0.26100.0\\x64\\rc.exe")
    });
    assert_eq!(found, Some(PathBuf::from("10.0.26100.0\\x64\\rc.exe")));
}

#[cfg(windows)]
#[test]
fn newest_rc_falls_back_to_next_version_when_top_has_no_rc() {
    let dirs = [PathBuf::from("10.0.26100.0"), PathBuf::from("10.0.19041.0")];
    let found = version_info::newest_rc(dirs.into_iter(), |candidate| {
        candidate == Path::new("10.0.19041.0\\x64\\rc.exe")
    });
    assert_eq!(found, Some(PathBuf::from("10.0.19041.0\\x64\\rc.exe")));
}

#[test]
fn newest_rc_returns_none_when_no_directory_qualifies() {
    let dirs = [PathBuf::from("arm64"), PathBuf::from("x86")];
    assert_eq!(version_info::newest_rc(dirs.into_iter(), |_| true), None);
    let empty: [PathBuf; 0] = [];
    assert_eq!(version_info::newest_rc(empty.into_iter(), |_| true), None);
}
