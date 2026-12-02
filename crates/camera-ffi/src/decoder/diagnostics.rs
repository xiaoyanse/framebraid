use am_camera_core::media::ffmpeg_lib::FfmpegLoadError;
use am_camera_core::media::ffmpeg_names::{file_name_for, major_version, target_os, TargetOs};
use am_sdk_support::{
    abi::AM_FAULT_RESOURCE,
    diagnostics::{intern, Detail},
};

/// 组件已知时来源键带平台文件名；未知组件（"ffmpeg"）保持根键。
/// os 参数为 target_os() 注入（测试三形态），Windows 产出与历史逐字节相同。
fn source_text(component: &str, os: TargetOs) -> &'static std::ffi::CStr {
    if major_version(component).is_some() {
        intern(&format!("camera.ffmpeg.{}", file_name_for(component, os)))
    } else {
        c"camera.ffmpeg"
    }
}

/// 缺库文案的文件名：已知组件用其平台文件名；未知组件沿用 avutil 那条（历史行为）。
fn missing_file(component: &str, os: TargetOs) -> &'static str {
    if major_version(component).is_some() {
        file_name_for(component, os)
    } else {
        file_name_for("avutil", os)
    }
}

/// key+组件+OS码+版本 → 详情文本。Windows 分支保持历史字面量（含错误码 126/193/
/// 127/1114/5 条），非 Windows 用同结构文案并带 OS error 数值。
fn message_text(
    key: &str,
    component: &str,
    os_code: Option<i32>,
    version: Option<(u32, u32)>,
    os: TargetOs,
) -> &'static std::ffi::CStr {
    match key {
        "media.ffmpegIncomplete" | "media.ffmpegDirMissing" => {
            let file = missing_file(component, os);
            if os == TargetOs::Windows {
                intern(&format!(
                    "FFmpeg missing {file}; deploy the complete matched x64 runtime and pass its directory through runtime_dirs_utf8."
                ))
            } else {
                intern(&format!(
                    "FFmpeg missing {file}; deploy the complete matched shared libraries for this platform and pass their directory through runtime_dirs_utf8."
                ))
            }
        }
        "media.ffmpegSymbolMissing" => {
            if os == TargetOs::Windows {
                c"FFmpeg required exported symbol missing; use the complete matched runtime (avutil 61, swresample 7, swscale 10, avcodec 63, avformat 63), not renamed DLLs."
            } else {
                c"FFmpeg required exported symbol missing; use the complete matched runtime (avutil 61, swresample 7, swscale 10, avcodec 63, avformat 63), not renamed shared libraries."
            }
        }
        // 版本类失败带检测值与期望线（审计 A8）：经 sdk-support 驻留为 'static 详情文本。
        "media.ffmpegVersionMismatch" => match version {
            Some((detected, expected)) => intern(&format!(
                "FFmpeg ABI major version mismatch: {} reports major {}, required {}. Deploy a matched runtime through runtime_dirs_utf8.",
                file_name_for(component, os),
                detected,
                expected
            )),
            // 基线文案无平台专属措辞，各平台一致。
            None => c"FFmpeg ABI major version mismatch; required avutil 61, swresample 7, swscale 10, avcodec 63, avformat 63. Deploy a matched runtime through runtime_dirs_utf8.",
        },
        "media.ffmpegDirInvalid" => c"FFmpeg runtime directory cannot be resolved; pass an existing accessible directory through runtime_dirs_utf8.",
        "media.ffmpegDomainConflict" => {
            if os == TargetOs::Windows {
                c"FFmpeg already bound to a different runtime directory in this DLL; use the same explicit runtime directory for all contexts."
            } else {
                c"FFmpeg already bound to a different runtime directory in this library; use the same explicit runtime directory for all contexts."
            }
        }
        _ => {
            if os == TargetOs::Windows {
                match os_code {
                    Some(126) => c"FFmpeg LoadLibrary failed (Windows error 126): the named module or one of its dependent DLLs was not found. Deploy the matched runtime and its dependencies through runtime_dirs_utf8.",
                    Some(193) => c"FFmpeg LoadLibrary failed (Windows error 193): invalid native image or architecture mismatch. This SDK requires valid Windows x64 DLLs.",
                    Some(127) => c"FFmpeg LoadLibrary failed (Windows error 127): a dependent exported procedure was not found. Deploy a complete matching runtime; do not mix DLL versions.",
                    Some(1114) => c"FFmpeg LoadLibrary failed (Windows error 1114): native DLL initialization failed. Verify the runtime and its native dependencies before retrying.",
                    Some(5) => c"FFmpeg LoadLibrary failed (Windows error 5): access denied. Check runtime file access and system security policy.",
                    _ => c"FFmpeg native runtime could not be loaded; source identifies the failing module. Verify matching x64 DLLs, native dependencies and runtime_dirs_utf8. No VC++ or GPU failure is inferred.",
                }
            } else {
                match os_code {
                    Some(code) => intern(&format!(
                        "FFmpeg shared libraries could not be loaded (OS error {code}); deploy the matched runtime and its dependencies through runtime_dirs_utf8."
                    )),
                    _ => c"FFmpeg shared libraries could not be loaded; deploy the matched runtime and its dependencies through runtime_dirs_utf8.",
                }
            }
        }
    }
}

pub fn detail(error: FfmpegLoadError) -> Detail {
    let os = target_os();
    Detail {
        message: message_text(error.key, error.component, error.os_code, error.version, os),
        source: source_text(error.component, os),
        fault_class: AM_FAULT_RESOURCE as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_mismatch_detail_carries_detected_and_expected_major() {
        let error = FfmpegLoadError {
            key: "media.ffmpegVersionMismatch",
            component: "avcodec",
            os_code: None,
            version: Some((62, 63)),
        };
        let file = file_name_for("avcodec", target_os());
        let first = detail(error);
        assert_eq!(
            std::str::from_utf8(first.source.to_bytes()).unwrap(),
            format!("camera.ffmpeg.{file}")
        );
        let message = std::str::from_utf8(first.message.to_bytes()).unwrap();
        assert!(
            message.contains(&format!("{file} reports major 62")),
            "{message}"
        );
        assert!(message.contains("required 63"), "{message}");
        // 同内容驻留复用同一指针；无版本信息时回退静态基线文案。
        let again = detail(error);
        assert_eq!(first.message.as_ptr(), again.message.as_ptr());
        let bare = detail(FfmpegLoadError {
            key: "media.ffmpegVersionMismatch",
            component: "ffmpeg",
            os_code: None,
            version: None,
        });
        assert_eq!(
            std::str::from_utf8(bare.message.to_bytes()).unwrap(),
            "FFmpeg ABI major version mismatch; required avutil 61, swresample 7, swscale 10, avcodec 63, avformat 63. Deploy a matched runtime through runtime_dirs_utf8."
        );
    }

    /// Windows 对外文本逐字节锁定（含全部错误码分支与未知组件回退）。
    #[cfg(windows)]
    #[test]
    fn windows_texts_are_byte_identical_to_contract() {
        let w = TargetOs::Windows;
        for (component, file) in [
            ("avutil", "avutil-61.dll"),
            ("swresample", "swresample-7.dll"),
            ("swscale", "swscale-10.dll"),
            ("avcodec", "avcodec-63.dll"),
            ("avformat", "avformat-63.dll"),
        ] {
            assert_eq!(
                std::str::from_utf8(source_text(component, w).to_bytes()).unwrap(),
                format!("camera.ffmpeg.{file}")
            );
            assert_eq!(
                std::str::from_utf8(
                    message_text("media.ffmpegDirMissing", component, None, None, w).to_bytes()
                )
                .unwrap(),
                format!("FFmpeg missing {file}; deploy the complete matched x64 runtime and pass its directory through runtime_dirs_utf8.")
            );
        }
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegIncomplete", "ffmpeg", None, None, w).to_bytes()
            )
            .unwrap(),
            "FFmpeg missing avutil-61.dll; deploy the complete matched x64 runtime and pass its directory through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegSymbolMissing", "ffmpeg", None, None, w).to_bytes()
            )
            .unwrap(),
            "FFmpeg required exported symbol missing; use the complete matched runtime (avutil 61, swresample 7, swscale 10, avcodec 63, avformat 63), not renamed DLLs."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegVersionMismatch", "avcodec", None, Some((62, 63)), w)
                    .to_bytes()
            )
            .unwrap(),
            "FFmpeg ABI major version mismatch: avcodec-63.dll reports major 62, required 63. Deploy a matched runtime through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegDirInvalid", "ffmpeg", None, None, w).to_bytes()
            )
            .unwrap(),
            "FFmpeg runtime directory cannot be resolved; pass an existing accessible directory through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegDomainConflict", "ffmpeg", None, None, w).to_bytes()
            )
            .unwrap(),
            "FFmpeg already bound to a different runtime directory in this DLL; use the same explicit runtime directory for all contexts."
        );
        for (code, text) in [
            (126, "FFmpeg LoadLibrary failed (Windows error 126): the named module or one of its dependent DLLs was not found. Deploy the matched runtime and its dependencies through runtime_dirs_utf8."),
            (193, "FFmpeg LoadLibrary failed (Windows error 193): invalid native image or architecture mismatch. This SDK requires valid Windows x64 DLLs."),
            (127, "FFmpeg LoadLibrary failed (Windows error 127): a dependent exported procedure was not found. Deploy a complete matching runtime; do not mix DLL versions."),
            (1114, "FFmpeg LoadLibrary failed (Windows error 1114): native DLL initialization failed. Verify the runtime and its native dependencies before retrying."),
            (5, "FFmpeg LoadLibrary failed (Windows error 5): access denied. Check runtime file access and system security policy."),
            (999, "FFmpeg native runtime could not be loaded; source identifies the failing module. Verify matching x64 DLLs, native dependencies and runtime_dirs_utf8. No VC++ or GPU failure is inferred."),
        ] {
            assert_eq!(
                std::str::from_utf8(
                    message_text("media.ffmpegLibraryLoadFailed", "avcodec", Some(code), None, w)
                        .to_bytes()
                )
                .unwrap(),
                text
            );
        }
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegLibraryLoadFailed", "avcodec", None, None, w).to_bytes()
            )
            .unwrap(),
            "FFmpeg native runtime could not be loaded; source identifies the failing module. Verify matching x64 DLLs, native dependencies and runtime_dirs_utf8. No VC++ or GPU failure is inferred."
        );
    }

    /// Linux 形态：去 Windows 专属措辞、带 OS error 数值（os 参数注入，Windows
    /// 构建上同样可测）。
    #[test]
    fn unix_texts_drop_windows_wording() {
        let u = TargetOs::Unix;
        assert_eq!(
            std::str::from_utf8(source_text("avutil", u).to_bytes()).unwrap(),
            "camera.ffmpeg.libavutil.so.61"
        );
        assert_eq!(
            std::str::from_utf8(source_text("ffmpeg", u).to_bytes()).unwrap(),
            "camera.ffmpeg"
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegDirMissing", "swscale", None, None, u).to_bytes()
            )
            .unwrap(),
            "FFmpeg missing libswscale.so.10; deploy the complete matched shared libraries for this platform and pass their directory through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegIncomplete", "ffmpeg", None, None, u).to_bytes()
            )
            .unwrap(),
            "FFmpeg missing libavutil.so.61; deploy the complete matched shared libraries for this platform and pass their directory through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegSymbolMissing", "ffmpeg", None, None, u).to_bytes()
            )
            .unwrap(),
            "FFmpeg required exported symbol missing; use the complete matched runtime (avutil 61, swresample 7, swscale 10, avcodec 63, avformat 63), not renamed shared libraries."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegVersionMismatch", "avcodec", None, Some((62, 63)), u)
                    .to_bytes()
            )
            .unwrap(),
            "FFmpeg ABI major version mismatch: libavcodec.so.63 reports major 62, required 63. Deploy a matched runtime through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegDomainConflict", "ffmpeg", None, None, u).to_bytes()
            )
            .unwrap(),
            "FFmpeg already bound to a different runtime directory in this library; use the same explicit runtime directory for all contexts."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegLibraryLoadFailed", "avutil", Some(2), None, u).to_bytes()
            )
            .unwrap(),
            "FFmpeg shared libraries could not be loaded (OS error 2); deploy the matched runtime and its dependencies through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegLibraryLoadFailed", "avutil", None, None, u).to_bytes()
            )
            .unwrap(),
            "FFmpeg shared libraries could not be loaded; deploy the matched runtime and its dependencies through runtime_dirs_utf8."
        );
    }

    /// 安卓形态：文件名不带主版本号（lib<组件>.so），措辞与 Linux 同结构。
    #[test]
    fn android_texts_name_unversioned_sonames() {
        let a = TargetOs::Android;
        assert_eq!(
            std::str::from_utf8(source_text("avutil", a).to_bytes()).unwrap(),
            "camera.ffmpeg.libavutil.so"
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegDirMissing", "swscale", None, None, a).to_bytes()
            )
            .unwrap(),
            "FFmpeg missing libswscale.so; deploy the complete matched shared libraries for this platform and pass their directory through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegIncomplete", "ffmpeg", None, None, a).to_bytes()
            )
            .unwrap(),
            "FFmpeg missing libavutil.so; deploy the complete matched shared libraries for this platform and pass their directory through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegVersionMismatch", "avcodec", None, Some((62, 63)), a)
                    .to_bytes()
            )
            .unwrap(),
            "FFmpeg ABI major version mismatch: libavcodec.so reports major 62, required 63. Deploy a matched runtime through runtime_dirs_utf8."
        );
        assert_eq!(
            std::str::from_utf8(
                message_text("media.ffmpegLibraryLoadFailed", "avutil", Some(2), None, a).to_bytes()
            )
            .unwrap(),
            "FFmpeg shared libraries could not be loaded (OS error 2); deploy the matched runtime and its dependencies through runtime_dirs_utf8."
        );
    }
}
