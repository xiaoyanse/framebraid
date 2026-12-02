//! FFmpeg 运行库装载名的单源：组件表、冻结主版本、三平台（Windows/安卓/Linux）
//! 文件名与 vendor 叶子目录只在此定义；装载（ffmpeg_lib）、诊断（camera-ffi
//! decoder）与目录探测经本模块取值。Windows 文件名与既有对外文本逐字不变；
//! 安卓装出不带主版本号的 lib<组件>.so。
//! const fn 里 &str 字面量 match 仍不稳定（E0658），等值用字节循环实现。

/// 装载清单单源：组件标识按依赖顺序（avutil 无依赖先载）；主版本与平台文件名
/// 经 major_version/file_name 推出，跨平台文件名差异只落在这两个函数。
pub const COMPONENTS: [&str; 5] = ["avutil", "swresample", "swscale", "avcodec", "avformat"];

const WINDOWS_NAMES: [&str; 5] = [
    "avutil-61.dll",
    "swresample-7.dll",
    "swscale-10.dll",
    "avcodec-63.dll",
    "avformat-63.dll",
];
const UNIX_NAMES: [&str; 5] = [
    "libavutil.so.61",
    "libswresample.so.7",
    "libswscale.so.10",
    "libavcodec.so.63",
    "libavformat.so.63",
];
// 安卓 configure --target-os=android 装出 lib<组件>.so（不带主版本，SONAME/NEEDED 同名）。
const ANDROID_NAMES: [&str; 5] = [
    "libavutil.so",
    "libswresample.so",
    "libswscale.so",
    "libavcodec.so",
    "libavformat.so",
];

const fn eq_str(a: &str, b: &str) -> bool {
    let left = a.as_bytes();
    let right = b.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut i = 0;
    while i < left.len() {
        if left[i] != right[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn index_of(component: &str) -> Option<usize> {
    let mut i = 0;
    while i < COMPONENTS.len() {
        if eq_str(component, COMPONENTS[i]) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// 文件名规则三档：Windows / 安卓 / 其它（Linux）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    Windows,
    Android,
    Unix,
}

pub const fn target_os() -> TargetOs {
    if cfg!(windows) {
        TargetOs::Windows
    } else if cfg!(target_os = "android") {
        TargetOs::Android
    } else {
        TargetOs::Unix
    }
}

/// 冻结主版本线：手工 FFI 前缀只对这些主版本有效。
pub const fn major_version(component: &str) -> Option<u32> {
    match index_of(component) {
        Some(0) => Some(61),
        Some(1) => Some(7),
        Some(2) => Some(10),
        Some(3) => Some(63),
        Some(4) => Some(63),
        _ => None,
    }
}

/// 当前平台装载文件名：Windows `<组件>-<主版本>.dll`；安卓 `lib<组件>.so`（不带主版本）；
/// Linux `lib<组件>.so.<主版本>`。
pub const fn file_name(component: &str) -> &'static str {
    file_name_for(component, target_os())
}

/// 带目标系统参数的文件名（与 file_name 同表；三形态由测试固定）。
pub const fn file_name_for(component: &str, os: TargetOs) -> &'static str {
    match index_of(component) {
        Some(i) => match os {
            TargetOs::Windows => WINDOWS_NAMES[i],
            TargetOs::Android => ANDROID_NAMES[i],
            TargetOs::Unix => UNIX_NAMES[i],
        },
        None => "ffmpeg",
    }
}

/// vendor 运行库叶子目录：Windows=win-x64；aarch64 Linux=linux-arm64；
/// 安卓=android-arm64；其余=x86_64 Linux=linux-x64。
pub(crate) fn vendor_leaf() -> &'static str {
    vendor_leaf_for(
        cfg!(windows),
        cfg!(target_os = "android"),
        cfg!(target_arch = "aarch64"),
    )
}
pub(crate) const fn vendor_leaf_for(windows: bool, android: bool, aarch64: bool) -> &'static str {
    if windows {
        "win-x64"
    } else if android {
        "android-arm64"
    } else if aarch64 {
        "linux-arm64"
    } else {
        "linux-x64"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_table_fixes_order_majors_and_all_file_shapes() {
        assert_eq!(
            COMPONENTS,
            ["avutil", "swresample", "swscale", "avcodec", "avformat"]
        );
        for (component, major) in [
            ("avutil", 61u32),
            ("swresample", 7),
            ("swscale", 10),
            ("avcodec", 63),
            ("avformat", 63),
        ] {
            assert_eq!(major_version(component), Some(major));
            assert_eq!(
                file_name_for(component, TargetOs::Windows),
                format!("{component}-{major}.dll")
            );
            assert_eq!(
                file_name_for(component, TargetOs::Unix),
                format!("lib{component}.so.{major}")
            );
            // 安卓装出不带主版本号的 lib<组件>.so（NDK r27c/API 30 实测口径）。
            assert_eq!(
                file_name_for(component, TargetOs::Android),
                format!("lib{component}.so")
            );
        }
        assert_eq!(major_version("ffmpeg"), None);
        for os in [TargetOs::Windows, TargetOs::Android, TargetOs::Unix] {
            assert_eq!(file_name_for("nope", os), "ffmpeg");
        }
        assert_eq!(file_name("avutil"), file_name_for("avutil", target_os()));
    }
    #[test]
    fn vendor_leaf_matches_platform_table() {
        assert_eq!(vendor_leaf_for(true, false, false), "win-x64");
        assert_eq!(vendor_leaf_for(false, false, false), "linux-x64");
        assert_eq!(vendor_leaf_for(false, false, true), "linux-arm64");
        assert_eq!(vendor_leaf_for(false, true, true), "android-arm64");
    }
}
