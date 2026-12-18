#![allow(clippy::missing_safety_doc)]
use super::{error, lock, state::State};
use am_sdk_support::{
    abi::*,
    args, common,
    context::{self, Context},
    handles::Domain,
    status, Result,
};
use am_vision_core::sdk::runtime;
use std::{path::Path, sync::Mutex};

#[cfg(test)]
mod backends_tests;

static INITIALIZATION: Mutex<Option<i32>> = Mutex::new(None);
/// 矩阵六行（0..5）：backend=4（OpenVINO 原生，E1）随 v0.8 补齐（合同 §3.1 引擎段）；
/// backend=5（RKNN，ABI 2.1）原生引擎独立于 ORT。
pub struct Rows(pub Box<[am_backend_row_t; 6]>);
impl Default for Rows {
    fn default() -> Self {
        Self(Box::new([am_backend_row_t::default(); 6]))
    }
}
// note仅指向静态字符串；同ctx下一次查询是公布的有效期终点。
unsafe impl Send for Rows {}

// 「键|os_error=…|path=…|缺件点名…」→ 按「缺件点名→系统错误码→尝试路径」优先序重排为
// init 详情文本；255 字节截断由 get_init_error 统一执行（路径段排尾，最先被裁）。
fn runtime_load_detail(message: &str) -> Option<String> {
    let rest = message.strip_prefix("vision.runtimeLoadFailed|")?;
    let mut hint = None;
    let mut os_error = None;
    let mut path = None;
    for segment in rest.split('|') {
        if segment.starts_with("VC runtime files not found:") {
            hint = Some(segment);
        } else if segment.starts_with("os_error=") {
            os_error = Some(segment);
        } else if segment.starts_with("path=") {
            path = Some(segment);
        }
    }
    let mut parts: Vec<&str> = Vec::new();
    parts.extend(hint);
    parts.extend(os_error);
    parts.extend(path);
    (!parts.is_empty()).then(|| parts.join("|"))
}

unsafe fn initialize_inner(
    domain: &Domain,
    params: *const amv_init_params_t,
    retry: bool,
    failed: &mut Option<i32>,
) -> Result<usize> {
    let previous = *lock(&domain.thread_config)?;
    let key = unsafe { context::initialize_vision(domain, params) }?;
    let result = (|| {
        let entry = domain.get(key)?;
        let c = entry.data::<Context>()?;
        // E1：OpenVINO 原生引擎运行库按合同随 runtime_dirs 提供；定位不到不报错
        //（可选候选，装载期回退）。环境变量 AM_SDK_OPENVINO_DIR 仍可显式覆盖。
        runtime::note_openvino_dirs(&c.runtime_dirs);
        if !retry && c.runtime_dirs.is_empty() && c.flags & AM_INIT_SHARED_FRAMES as u64 != 0 {
            return Ok(());
        }
        // A native-only directory must work even after a failed ORT probe.
        if !retry
            && runtime::rknn_present(&c.runtime_dirs)
            && !c
                .runtime_dirs
                .iter()
                .any(|d| Path::new(d).join(runtime::library_name()).is_file())
        {
            return Ok(());
        }
        if !retry {
            if let Some(code) = failed {
                return Err(*code);
            }
        }
        let path = c
            .runtime_dirs
            .iter()
            .map(|d| Path::new(d).join(runtime::library_name()))
            .find(|p| p.is_file())
            .ok_or(AM_ERR_VISION_RUNTIME_MISSING)?;
        if let Err(failure) = runtime::initialize(&path) {
            // 1028 详情穿 init 边界（Refs #56）：核心错误串键后段重排进 init 详情槽，
            // 经 amv_get_init_error 下发；其余状态码不带详情，行为不变。
            if let Some(detail) = runtime_load_detail(&failure.0) {
                common::init_note(detail);
            }
            return Err(error(failure));
        }
        *failed = None;
        Ok(())
    })();
    if let Err(code) = result {
        if !runtime::initialized() {
            *failed = Some(code);
        }
        // 失败路径完整走收尾：close 与 destroy 都执行，`?` 短路会让注册槽滞留
        // （审计 A10）；destroy 对未关闭对象按合同拒绝，不构成强拆。
        let close_result = domain.close(key, 0);
        let destroy_result = domain.destroy(key);
        close_result?;
        destroy_result?;
        *lock(&domain.thread_config)? = previous;
        return Err(code);
    }
    Ok(key)
}
pub unsafe fn initialize(domain: &Domain, params: *const amv_init_params_t) -> Result<usize> {
    let mut failed = lock(&INITIALIZATION)?;
    unsafe { initialize_inner(domain, params, false, &mut failed) }
}
#[no_mangle]
pub unsafe extern "C" fn amv_backend_retry(params: *const amv_init_params_t) -> i32 {
    let code = status(crate::domain(), 0, || {
        am_sdk_support::callbacks::reject_reentry()?;
        let mut failed = lock(&INITIALIZATION)?;
        if crate::domain().context_count()? != 0 {
            return Err(AM_ERR_SDK_INVALID_ARGUMENT);
        }
        let key = unsafe { initialize_inner(crate::domain(), params, true, &mut failed) }?;
        crate::domain().close(key, 0)?;
        crate::domain().destroy(key)?;
        Ok(())
    });
    common::init_error(code);
    code
}
#[no_mangle]
pub unsafe extern "C" fn amv_query_backends(
    ctx: *mut amv_context_t,
    out: *mut am_backend_matrix_t,
) -> i32 {
    status(crate::domain(), ctx as usize, || unsafe {
        args::validate_output(out, std::mem::size_of::<am_backend_matrix_t>())?;
        args::write(out, am_backend_matrix_t::default())?;
        let state = State::get(ctx as usize)?;
        let context = state.context()?;
        let context = context.data::<Context>()?;
        let cuda = super::hardware::cached_cuda(context)?;
        let observed = runtime::query_snapshot(&context.runtime_dirs, cuda).map_err(error)?;
        let mut rows = lock(&state.backends)?;
        for (to, from) in rows.0.iter_mut().zip(observed) {
            *to = am_backend_row_t {
                backend: from.backend,
                hw_detected: from.hardware as u32,
                deps_present: from.dependencies as u32,
                provider_loadable: from.loaded as u32,
                verified: from.executed as u32,
                note_utf8: from.note.as_ptr(),
            };
        }
        args::write(
            out,
            am_backend_matrix_t {
                row_count: 6,
                rows: rows.0.as_ptr(),
                ..Default::default()
            },
        )
    })
}
