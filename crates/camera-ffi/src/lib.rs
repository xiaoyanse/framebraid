#![allow(clippy::missing_safety_doc)]
//! 对外C入口遵循公开头文件的指针寿命约定；不复制业务服务层。
use am_sdk_support::{abi::*, common, context, status};
mod archive;
mod captures;
mod decoder;
mod encode;
mod frames;
mod hardware;
mod probe;
mod reader;
mod shared;
mod sources;
mod stream;
mod subscriptions;
mod telemetry;
mod threads;
am_sdk_support::queue_exports!(amc_context_t, amc_get_queue_policy, amc_set_queue_policy);
am_sdk_support::common_exports!(
    false,
    amc_context_t,
    amc_init_params_t,
    context::initialize_camera,
    amc_get_abi_version,
    amc_get_version_info,
    amc_init,
    amc_shutdown,
    amc_shutdown_query,
    amc_get_init_error,
    amc_get_limits,
    amc_set_limits,
    amc_get_last_error,
    amc_status_name,
    amc_object_query_state,
    amc_object_request_close,
    amc_object_destroy
);

// 平台差异收敛为纯函数：能力表与解码器入口守卫共用同一判定，避免两处漂移
pub(crate) fn standalone_decoder_supported(windows_x64: bool, linux: bool, android: bool) -> bool {
    windows_x64 || linux || android
}

// 同一谓词服务编码器、推流、存档写三处入口守卫，避免三处漂移
pub(crate) fn software_encode_supported(windows_x64: bool, linux: bool, android: bool) -> bool {
    windows_x64 || linux || android
}

pub(crate) fn capability_bits_for(windows_x64: bool, linux: bool, android: bool) -> (u32, u32) {
    let mut feature_bits = if windows_x64 {
        (AMC_CAP_DECODE_H264
            | AMC_CAP_DECODE_H265
            | AMC_CAP_BSF_ANNEXB
            | AMC_CAP_ENCODED_H264
            | AMC_CAP_ENCODED_H265
            | AMC_CAP_DECODE_MJPEG
            | AMC_CAP_CAPTURE_ISAPI
            | AMC_CAP_CAPTURE_CONTINUOUS
            | AMC_CAP_PUSH
            | AMC_CAP_PULL
            | AMC_CAP_REUSE) as u32
            | AMC_CAP_SCALE as u32
    } else if linux || android {
        (AMC_CAP_DECODE_H264
            | AMC_CAP_DECODE_H265
            | AMC_CAP_DECODE_MJPEG
            | AMC_CAP_CAPTURE_ISAPI
            | AMC_CAP_CAPTURE_CONTINUOUS
            | AMC_CAP_PUSH
            | AMC_CAP_PULL
            | AMC_CAP_REUSE
            | AMC_CAP_BSF_ANNEXB) as u32
            | AMC_CAP_SCALE as u32
    } else {
        0
    };
    if standalone_decoder_supported(windows_x64, linux, android) {
        feature_bits |= AMC_CAP_DECODER_STANDALONE as u32;
    }
    let pixel_formats = if windows_x64 || linux || android {
        15
    } else {
        0
    };
    (feature_bits, pixel_formats)
}

#[cfg(test)]
pub(crate) fn open_shared_camera_ctx(params: &amc_init_params_t) -> usize {
    // 并行测试共享进程域的上下文准入上限；名额被占满时等待其它测试释放
    for _ in 0..600 {
        match unsafe { context::initialize_camera(domain(), params) } {
            Ok(key) => return key,
            Err(AM_ERR_SDK_RESOURCE_EXHAUSTED) => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(other) => panic!("camera ctx init: {other}"),
        }
    }
    panic!("camera ctx admission never freed")
}

#[cfg(all(windows, not(test)))]
unsafe extern "C" fn release_sdk_statics() {
    // 这里只回收空域的Rust静态堆，绝不在loader锁中补关线程、库或用户回调。
    if sdk_unload_ready()
        && decoder::config::unload_ready()
        && frames::unload_ready()
        && sources::unload_ready()
    {
        unsafe {
            decoder::config::unload_static();
            frames::unload_static();
            sources::unload_static();
            sdk_unload_domain();
        }
    }
}
#[cfg(all(windows, not(test)))]
extern "C" {
    fn atexit(callback: unsafe extern "C" fn()) -> i32;
}
#[cfg(all(windows, not(test)))]
unsafe extern "C" fn register_sdk_unload() {
    // .CRT$XCU 的回调由 CRT 在装载时执行一次；卸载钩子经 atexit 登记，CRT 才会在卸载本库时调用它
    let _ = unsafe { atexit(release_sdk_statics) };
}
#[cfg(all(windows, not(test)))]
#[used]
#[unsafe(link_section = ".CRT$XCU")]
static SDK_UNLOAD_INIT: unsafe extern "C" fn() = register_sdk_unload;
#[no_mangle]
pub unsafe extern "C" fn amc_query_capability(
    ctx: *mut amc_context_t,
    out: *mut amc_capability_t,
) -> i32 {
    status(domain(), ctx as usize, || unsafe {
        common::camera_capability(domain(), ctx as usize, out)?;
        let mut budget_cap: amc_capability_t = am_sdk_support::args::read(out, 4)?;
        budget_cap.feature_bits |= AMC_CAP_WORKER_BUDGET as u32;
        am_sdk_support::args::write(out, budget_cap)?;
        let (feature_bits, pixel_formats) = capability_bits_for(
            cfg!(all(windows, target_arch = "x86_64")),
            cfg!(target_os = "linux"),
            cfg!(target_os = "android"),
        );
        if feature_bits != 0 || pixel_formats != 0 {
            let mut value: amc_capability_t = am_sdk_support::args::read(out, 4)?;
            value.feature_bits |= feature_bits;
            value.pixel_formats |= pixel_formats;
            am_sdk_support::args::write(out, value)?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod capability_tests {
    use super::*;

    #[test]
    fn windows_x64_bit_set_matches_previous_literal() {
        let windows_before = (AMC_CAP_DECODE_H264
            | AMC_CAP_DECODE_H265
            | AMC_CAP_DECODER_STANDALONE
            | AMC_CAP_BSF_ANNEXB
            | AMC_CAP_ENCODED_H264
            | AMC_CAP_ENCODED_H265
            | AMC_CAP_DECODE_MJPEG
            | AMC_CAP_CAPTURE_ISAPI
            | AMC_CAP_CAPTURE_CONTINUOUS
            | AMC_CAP_PUSH
            | AMC_CAP_PULL
            | AMC_CAP_REUSE
            | AMC_CAP_SCALE) as u32;
        assert_eq!(
            capability_bits_for(true, false, false),
            (windows_before, 15)
        );
    }

    #[test]
    fn linux_reports_capture_pipeline_and_standalone_decoder() {
        let (linux_bits, linux_pixels) = capability_bits_for(false, true, false);
        assert_eq!(
            linux_bits & (AMC_CAP_ENCODED_H264 | AMC_CAP_ENCODED_H265) as u32,
            0
        );
        assert_eq!(
            linux_bits & (AMC_CAP_BSF_LENGTH_PREFIX | AMC_CAP_SHARED_FRAME_POOL) as u32,
            0
        );
        for bit in [
            AMC_CAP_DECODE_H264,
            AMC_CAP_DECODE_H265,
            AMC_CAP_DECODE_MJPEG,
            AMC_CAP_CAPTURE_ISAPI,
            AMC_CAP_CAPTURE_CONTINUOUS,
            AMC_CAP_PUSH,
            AMC_CAP_PULL,
            AMC_CAP_REUSE,
            AMC_CAP_SCALE,
            AMC_CAP_DECODER_STANDALONE,
            AMC_CAP_BSF_ANNEXB,
        ] {
            assert_eq!(linux_bits & bit as u32, bit as u32);
        }
        assert_eq!(linux_pixels, 15);
    }

    #[test]
    fn other_platforms_report_zero_platform_bits() {
        assert_eq!(capability_bits_for(false, false, false), (0, 0));
    }

    #[test]
    fn standalone_decoder_entry_matches_capability_table() {
        assert!(standalone_decoder_supported(true, false, false));
        assert!(standalone_decoder_supported(false, true, false));
        assert!(standalone_decoder_supported(false, false, true));
        assert!(!standalone_decoder_supported(false, false, false));
    }

    #[test]
    fn software_encode_entry_matches_capability_table() {
        assert!(software_encode_supported(true, true, true));
        assert!(software_encode_supported(true, true, false));
        assert!(software_encode_supported(true, false, true));
        assert!(software_encode_supported(false, true, true));
        assert!(software_encode_supported(true, false, false));
        assert!(software_encode_supported(false, true, false));
        assert!(software_encode_supported(false, false, true));
        assert!(!software_encode_supported(false, false, false));
    }

    #[test]
    fn android_reports_capture_pipeline_and_standalone_decoder() {
        let (android_bits, android_pixels) = capability_bits_for(false, false, true);
        let (linux_bits, _) = capability_bits_for(false, true, false);
        assert_eq!(android_bits, linux_bits);
        assert_eq!(android_pixels, 15);
        let android_expected = (AMC_CAP_DECODE_H264
            | AMC_CAP_DECODE_H265
            | AMC_CAP_DECODE_MJPEG
            | AMC_CAP_CAPTURE_ISAPI
            | AMC_CAP_CAPTURE_CONTINUOUS
            | AMC_CAP_PUSH
            | AMC_CAP_PULL
            | AMC_CAP_REUSE
            | AMC_CAP_SCALE
            | AMC_CAP_DECODER_STANDALONE
            | AMC_CAP_BSF_ANNEXB) as u32;
        assert_eq!(android_bits, android_expected);
    }

    #[test]
    fn query_capability_real_path_matches_platform_table() {
        let params = amc_init_params_t {
            abi_version: AM_ABI_VERSION,
            ..Default::default()
        };
        let ctx = open_shared_camera_ctx(&params);
        let mut caps = amc_capability_t::default();
        assert_eq!(unsafe { amc_query_capability(ctx as _, &mut caps) }, 0);
        let (feature_bits, pixel_formats) = capability_bits_for(
            cfg!(all(windows, target_arch = "x86_64")),
            cfg!(target_os = "linux"),
            cfg!(target_os = "android"),
        );
        let mut state = 0;
        assert_eq!(unsafe { amc_shutdown(ctx as _, 100, &mut state) }, 0);
        assert_eq!(amc_object_destroy(ctx as _), 0);
        let shared = if cfg!(feature = "shared-frames") && am_sdk_support::SHARED_IMPLEMENTED {
            AMC_CAP_SHARED_FRAME_POOL as u32
        } else {
            0
        };
        assert_eq!(
            caps.feature_bits,
            feature_bits | AMC_CAP_WORKER_BUDGET as u32 | shared
        );
        assert_eq!(caps.pixel_formats, pixel_formats);
    }
}
