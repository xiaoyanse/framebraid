use crate::{
    abi::*,
    args, clock,
    context::{self, Context},
    handles::Domain,
    Result,
};
use std::{
    cell::Cell,
    ffi::c_char,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};

mod build_info {
    include!(concat!(env!("OUT_DIR"), "/sdk_version.rs"));
}

#[derive(Default)]
struct InitFailure {
    code: i32,
    seq: u64,
    time: i64,
    detail: Option<String>,
}
static INIT_ERROR: Mutex<InitFailure> = Mutex::new(InitFailure {
    code: 0,
    seq: 0,
    time: i64::MIN,
    detail: None,
});
static INIT_SEQUENCE: AtomicU64 = AtomicU64::new(0);
// init 失败详情在调用线程暂存，随 init_error 一起入槽；init 入口先清空防串扰。
// 纪律：仅在 init 失败分支返回错误码前立即设置（同线程），不设则消息为裸状态名。
thread_local! {
    static INIT_NOTE: Cell<Option<String>> = const { Cell::new(None) };
}
pub fn init_note(note: String) {
    INIT_NOTE.with(|slot| slot.set(Some(note)));
}
pub(crate) fn clear_init_note() {
    INIT_NOTE.with(|slot| slot.set(None));
}
pub fn init_error(code: i32) {
    if let Ok(mut error) = INIT_ERROR.lock() {
        let seq = INIT_SEQUENCE.fetch_add(1, Ordering::AcqRel) + 1;
        *error = InitFailure {
            code,
            seq,
            time: if code == 0 {
                i64::MIN
            } else {
                clock::monotonic_ms()
            },
            detail: INIT_NOTE.with(|slot| slot.take()),
        };
    }
}

/// # Safety
/// out须指向已初始化size的公开版本结构。
pub unsafe fn version(out: *mut am_version_info_t) -> Result<()> {
    let value = am_version_info_t {
        abi_major: AM_ABI_VERSION >> 16,
        abi_minor: AM_ABI_VERSION & 0xffff,
        package_version_utf8: build_info::PACKAGE_VERSION.as_ptr(),
        build_target_utf8: build_info::BUILD_TARGET.as_ptr(),
        runtime_notes_utf8: build_info::BUILD_NOTES.as_ptr(),
        ..Default::default()
    };
    unsafe { args::write(out, value) }
}
pub fn name(code: i32) -> *const c_char {
    status_name(code).unwrap_or(c"sdk.unknownStatus").as_ptr()
}

/// # Safety
/// out须指向size已设置的可写结构。
pub unsafe fn get_init_error(out: *mut am_init_error_t) -> Result<()> {
    let error = INIT_ERROR.lock().map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?;
    let mut value = am_init_error_t {
        code: error.code,
        source_utf8: c"sdk.init".as_ptr(),
        failed_at_ms: error.time,
        attempt_seq: error.seq,
        ..Default::default()
    };
    let text = status_name(error.code)
        .unwrap_or(c"sdk.internalError")
        .to_bytes()
        .to_vec();
    // 参数类失败附「字段名/传入值/合法区间」详情（P1-6）；详情为调用线程登记的 ASCII 文本。
    let text = match error.detail.as_ref() {
        Some(detail) => {
            let mut composed = text;
            composed.extend_from_slice(b": ");
            composed.extend_from_slice(detail.as_bytes());
            composed
        }
        None => text,
    };
    let text = fit_message(&text, 255);
    for (to, from) in value.message.iter_mut().take(255).zip(text) {
        *to = from as c_char;
    }
    unsafe { args::write(out, value) }
}
// 255 字节上限内的确定性截断（合同错误上下文编码约定）：优先级由详情自身顺序表达
// （状态名最先，随后缺件点名/系统码/路径，路径最先被裁），「…」收尾且保持 UTF-8 边界
// 完整；缓冲 NUL 位由调用方 256 字节缓冲自带。
fn fit_message(text: &[u8], cap: usize) -> Vec<u8> {
    if text.len() <= cap {
        return text.to_vec();
    }
    let ellipsis = "…".as_bytes();
    let mut take = cap.saturating_sub(ellipsis.len());
    while take > 0 && !std::str::from_utf8(&text[..take]).is_ok() {
        take -= 1;
    }
    let mut fitted = text[..take].to_vec();
    fitted.extend_from_slice(ellipsis);
    fitted
}
/// # Safety
/// key为本库句柄，out结构可写。
pub unsafe fn last_error(domain: &Domain, key: usize, out: *mut am_error_info_t) -> Result<()> {
    let (code, detail) = crate::diagnostics::snapshot(domain, key)?;
    let value = am_error_info_t {
        code,
        message_utf8: detail.map_or_else(|| name(code), |d| d.message.as_ptr()),
        source_utf8: detail.map_or(c"sdk.object".as_ptr(), |d| d.source.as_ptr()),
        fault_class: detail.map_or(0, |d| d.fault_class),
        retryable: matches!(
            code,
            AM_ERR_SDK_TRY_AGAIN
                | AM_ERR_SDK_QUEUE_FULL
                | AM_ERR_SDK_RESOURCE_EXHAUSTED
                | AM_ERR_SDK_DEADLINE_EXCEEDED
        ) as u32,
        ..Default::default()
    };
    unsafe { args::write(out, value) }
}
/// # Safety
/// out结构可写，ctx为本库Context。
pub unsafe fn limits(domain: &Domain, key: usize, out: *mut am_limits_t) -> Result<()> {
    let entry = domain.get(key)?;
    let ctx = entry.data::<Context>()?;
    let value = *ctx.limits.lock().map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?;
    unsafe { args::write(out, value) }
}
/// # Safety
/// pointer须指向声明大小可读的 limits 结构，支持 ABI 1.8 完整前缀。
pub unsafe fn set_limits(domain: &Domain, key: usize, pointer: *const am_limits_t) -> Result<()> {
    crate::callbacks::reject_reentry()?;
    let entry = domain.active(key)?;
    let ctx = entry.data::<Context>()?;
    let previous = std::mem::offset_of!(am_limits_t, device_resident_budget_bytes);
    let mut candidate = unsafe { args::read_versioned(pointer, previous) }?;
    let mut limits = ctx.limits.lock().map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?;
    // ABI 1.9：device_resident_budget_bytes=0 为未设置（保持当前值——=0 忽略
    // 惯例，am_sdk_types.h 注释）。若照抄 0 入账，后续"冻结包络内只可调低"
    // 会把任何合法预算误判为扩容而永久锁死。
    if candidate.device_resident_budget_bytes == 0 {
        candidate.device_resident_budget_bytes = limits.device_resident_budget_bytes;
    }
    if !limits_within(&candidate, &limits) {
        return Err(AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
    }
    *limits = candidate;
    Ok(())
}
/// # Safety
/// 所有输出遵循对应C结构，ctx为本库句柄。
pub unsafe fn camera_capability(
    domain: &Domain,
    key: usize,
    out: *mut amc_capability_t,
) -> Result<()> {
    let entry = domain.get(key)?;
    let ctx = entry.data::<Context>()?;
    let l = *ctx.limits.lock().map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?;
    let value = amc_capability_t {
        feature_bits: if context::shared_state(domain, 0) == AM_SFP_DISABLED as u32 {
            AMC_CAP_SHARED_FRAME_POOL as u32
        } else {
            0
        },
        max_sources: l.max_sources,
        max_decoders: l.max_decoders,
        max_subscribers_per_source: l.max_subscribers_per_source,
        frame_budget_bytes: l.frame_budget_bytes,
        shared_pool_state: context::shared_state(domain, ctx.flags),
        ..Default::default()
    };
    unsafe { args::write(out, value) }
}
/// # Safety
/// out为完整或兼容前缀能力结构。
pub unsafe fn vision_capability(
    domain: &Domain,
    key: usize,
    out: *mut amv_capability_t,
    features: u32,
    dtypes: u32,
) -> Result<()> {
    let entry = domain.get(key)?;
    let ctx = entry.data::<Context>()?;
    let value = amv_capability_t {
        feature_bits: features
            | if context::shared_state(domain, 0) == AM_SFP_DISABLED as u32 {
                AMV_CAP_SHARED_FRAME_POOL as u32
            } else {
                0
            },
        shared_pool_state: context::shared_state(domain, ctx.flags),
        dtype_bits: dtypes,
        max_batch_items: if features & AMV_CAP_BATCH as u32 != 0 {
            64
        } else {
            0
        },
        max_models: ctx
            .limits
            .lock()
            .map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?
            .max_models,
        infer_parallelism: ctx.thread_budget.map_or(0, |b| b.parallel),
        result_retention_default_ms: SDK_RESULT_TTL_MS,
        ..Default::default()
    };
    unsafe { args::write(out, value) }
}

/// 两库使用同一实现模板，状态在各自导出模块的Domain内，不跨库误收句柄。
#[macro_export]
macro_rules! common_exports {
    ($vision:expr,$context:ty,$params:ty,$initialize:path,$abi:ident,$version:ident,$init:ident,$shutdown:ident,$query:ident,$initerr:ident,$getlimits:ident,$setlimits:ident,$geterror:ident,$name:ident,$state:ident,$requestclose:ident,$destroy:ident) => {
        static SDK_DOMAIN: $crate::unload::UnloadCell<$crate::handles::Domain> =
            $crate::unload::UnloadCell::new();
        fn domain() -> &'static $crate::handles::Domain {
            SDK_DOMAIN.get_or_init(|| {
                $crate::handles::Domain::with_shared($vision, cfg!(feature = "shared-frames"))
            })
        }
        #[cfg(all(windows, not(test)))]
        fn sdk_unload_ready() -> bool {
            SDK_DOMAIN
                .get()
                .is_none_or(|domain| domain.idle_for_unload())
        }
        #[cfg(all(windows, not(test)))]
        unsafe fn sdk_unload_domain() {
            // 隔离区只在DLL终止时释放；SDK仍加载时不改变地址隔离承诺。
            let _ = unsafe { SDK_DOMAIN.clear_if(|domain| domain.idle_for_unload()) };
        }
        #[no_mangle]
        pub extern "C" fn $abi() -> u32 {
            $crate::abi::AM_ABI_VERSION
        }
        #[no_mangle]
        pub unsafe extern "C" fn $version(out: *mut $crate::abi::am_version_info_t) -> i32 {
            $crate::status(domain(), 0, || unsafe { $crate::common::version(out) })
        }
        #[no_mangle]
        pub unsafe extern "C" fn $init(params: *const $params, out: *mut *mut $context) -> i32 {
            let code = $crate::status(domain(), 0, || {
                $crate::callbacks::reject_reentry()?;
                $crate::args::pointer(out)?;
                unsafe {
                    out.write(std::ptr::null_mut());
                    let key = $initialize(domain(), params)?;
                    out.write(key as *mut $context);
                }
                Ok(())
            });
            if code != 0 {
                $crate::common::init_error(code);
            }
            code
        }
        #[no_mangle]
        pub unsafe extern "C" fn $shutdown(ctx: *mut $context, timeout: u32, out: *mut u32) -> i32 {
            $crate::status(domain(), ctx as usize, || {
                $crate::callbacks::reject_reentry()?;
                $crate::args::pointer(out)?;
                domain()
                    .get(ctx as usize)?
                    .data::<$crate::context::Context>()?;
                let state = domain().close(ctx as usize, timeout)?;
                unsafe {
                    out.write(state);
                }
                Ok(())
            })
        }
        #[no_mangle]
        pub unsafe extern "C" fn $query(ctx: *mut $context, out: *mut u32) -> i32 {
            $crate::status(domain(), ctx as usize, || {
                domain()
                    .get(ctx as usize)?
                    .data::<$crate::context::Context>()?;
                $crate::args::pointer(out)?;
                unsafe {
                    out.write(domain().state(ctx as usize)?);
                }
                Ok(())
            })
        }
        #[no_mangle]
        pub unsafe extern "C" fn $initerr(out: *mut $crate::abi::am_init_error_t) -> i32 {
            $crate::status(domain(), 0, || unsafe {
                $crate::common::get_init_error(out)
            })
        }
        #[no_mangle]
        pub unsafe extern "C" fn $getlimits(
            ctx: *mut $context,
            out: *mut $crate::abi::am_limits_t,
        ) -> i32 {
            $crate::status(domain(), ctx as usize, || unsafe {
                $crate::common::limits(domain(), ctx as usize, out)
            })
        }
        #[no_mangle]
        pub unsafe extern "C" fn $setlimits(
            ctx: *mut $context,
            limits: *const $crate::abi::am_limits_t,
        ) -> i32 {
            $crate::status(domain(), ctx as usize, || unsafe {
                $crate::common::set_limits(domain(), ctx as usize, limits)
            })
        }
        #[no_mangle]
        pub unsafe extern "C" fn $geterror(
            key: *const std::ffi::c_void,
            out: *mut $crate::abi::am_error_info_t,
        ) -> i32 {
            $crate::status(domain(), key as usize, || unsafe {
                $crate::common::last_error(domain(), key as usize, out)
            })
        }
        #[no_mangle]
        pub extern "C" fn $name(code: i32) -> *const std::ffi::c_char {
            $crate::common::name(code)
        }
        #[no_mangle]
        pub unsafe extern "C" fn $state(key: *const std::ffi::c_void, out: *mut u32) -> i32 {
            $crate::status(domain(), key as usize, || {
                $crate::args::pointer(out)?;
                let state = domain().state(key as usize)?;
                unsafe {
                    out.write(state);
                }
                Ok(())
            })
        }
        #[no_mangle]
        pub extern "C" fn $requestclose(key: *const std::ffi::c_void) -> i32 {
            $crate::status(domain(), key as usize, || {
                domain().request_close(key as usize)
            })
        }
        #[no_mangle]
        pub extern "C" fn $destroy(key: *mut std::ffi::c_void) -> i32 {
            $crate::status(domain(), key as usize, || {
                $crate::callbacks::reject_reentry()?;
                domain().destroy(key as usize)
            })
        }
    };
}

#[cfg(test)]
mod common_tests {
    use super::*;

    #[test]
    fn fit_message_keeps_short_text_and_truncates_with_utf8_safe_ellipsis() {
        assert_eq!(
            fit_message(b"vision.runtimeLoadFailed", 255),
            b"vision.runtimeLoadFailed"
        );
        let mut text = b"vision.runtimeLoadFailed: os_error=126|path=".to_vec();
        text.extend_from_slice("中文路径组件".repeat(40).as_bytes());
        let fitted = fit_message(&text, 255);
        assert!(fitted.len() <= 255, "len={}", fitted.len());
        assert!(fitted.ends_with("…".as_bytes()));
        assert!(
            std::str::from_utf8(&fitted).is_ok(),
            "截断结果必须保持完整 UTF-8 边界"
        );
        assert!(fitted.starts_with(b"vision.runtimeLoadFailed: os_error=126|path="));
    }
}
