//! 审计盲区回归（A10）：backend retry 失败路径完整回滚——注册槽不滞留，失败后保持可重试。
//! 共享进程域内存在其它测试刻意保留至进程结束的上下文（telemetry 测试按设计不关闭），
//! 公开导出的 context_count 前置门禁无法在其上确定性测试；A10 回滚语义位于
//! initialize_inner，用隔离域直调覆盖，导出层仅测自持上下文的确定性拒绝。
use super::{amv_backend_retry, initialize_inner, lock, INITIALIZATION};
use crate::domain;
use am_sdk_support::{abi::*, context, handles::Domain};
use std::{mem::size_of, ptr, sync::Mutex};

// amv_init/amv_backend_retry 出口都会写进程级 init 单槽；涉及槽读写的测试串行持锁，
// 防并行读数被另一测试的写入踩掉。
static INIT_SLOT_TEST_LOCK: Mutex<()> = Mutex::new(());

fn params() -> amv_init_params_t {
    amv_init_params_t {
        struct_size: size_of::<amv_init_params_t>() as u32,
        abi_version: AM_ABI_VERSION,
        infer_threads: 2,
        ..Default::default()
    }
}

#[test]
fn backend_retry_rolls_back_registration_and_stays_retryable_after_failure() {
    let _slot_guard = INIT_SLOT_TEST_LOCK.lock().unwrap();
    // 前置门禁：存在存活上下文时重试必须拒绝（本测试自持上下文，确定性触发）
    let mut occupied = None;
    for _ in 0..600 {
        match unsafe { context::initialize_vision(domain(), &params()) } {
            Ok(key) => {
                occupied = Some(key);
                break;
            }
            Err(AM_ERR_SDK_RESOURCE_EXHAUSTED) => {
                std::thread::sleep(std::time::Duration::from_millis(5))
            }
            Err(other) => panic!("vision ctx init: {other}"),
        }
    }
    let occupied = occupied.expect("vision ctx admission never freed");
    assert_eq!(
        unsafe { amv_backend_retry(&params()) },
        AM_ERR_SDK_INVALID_ARGUMENT
    );
    domain().close(occupied, 5000).unwrap();
    domain().destroy(occupied).unwrap();
    // A10回归位（隔离域，retry=true直调初始化内核）：失败路径 close+destroy
    // 完整收尾，注册槽归零；连续重试结果可复现，域仍可正常准入新上下文。
    let isolated = Domain::new(true);
    let mut outcomes = Vec::new();
    for _ in 0..2 {
        let mut failed = None;
        match unsafe { initialize_inner(&isolated, &params(), true, &mut failed) } {
            Ok(key) => {
                // 成功路径按 amv_backend_retry 同样由调用方收口
                isolated.close(key, 5000).unwrap();
                isolated.destroy(key).unwrap();
                outcomes.push(AM_ERR_SDK_OK);
            }
            Err(code) => outcomes.push(code),
        }
        assert_eq!(
            isolated.context_count().unwrap(),
            0,
            "每次重试后（成功经调用方收口/失败经回滚收口）注册槽必须归零，不得滞留"
        );
    }
    assert_eq!(
        outcomes[0], outcomes[1],
        "失败回滚后重试必须得到一致结果，不得滞留注册槽锁死后续重试"
    );
    assert!(
        outcomes[0] == AM_ERR_SDK_OK || outcomes[0] == AM_ERR_VISION_RUNTIME_MISSING,
        "无注入运行库时应为RUNTIME_MISSING失败回滚，环境提供运行库时为成功收口，实际 {}",
        outcomes[0]
    );
    let revived = unsafe { context::initialize_vision(&isolated, &params()) }.unwrap();
    assert_eq!(
        isolated.close(revived, 5000).unwrap(),
        AM_LIFECYCLE_CLOSED as u32,
        "失败/重试后域必须仍可正常准入并关闭新上下文"
    );
    assert!(isolated.destroy(revived).is_ok());
}

// 1028 预检详情穿 init 边界（兼容新增，Refs #56）：缺依赖夹具经 amv_init 失败后，
// amv_get_init_error 的 message 须带状态名、系统错误码与尝试路径。
#[test]
fn runtime_load_failure_carries_preflight_detail_through_init_error() {
    let Some(dir) = std::env::var_os("AMV_PREFLIGHT_FIXTURE_DIR").map(std::path::PathBuf::from)
    else {
        eprintln!("skip: fixture dir not provided (AMV_PREFLIGHT_FIXTURE_DIR)");
        return;
    };
    let message = init_failure_message_with_fixture(
        &dir,
        format!("amv-ffi-loadfail-{}-short", std::process::id()),
    );
    assert!(
        message.starts_with("vision.runtimeLoadFailed: "),
        "message={message}"
    );
    assert!(message.contains("os_error=126"), "message={message}");
    assert!(message.contains("path="), "message={message}");
    assert!(message.len() <= 255, "message={message}");
}

// 255 字节截断（合同错误上下文编码约定）：超长运行库目录让「状态名+详情」必超上限，
// 消息以「…」收尾、UTF-8 边界完整（状态名与系统码保留，路径最先被裁）。
#[test]
fn init_error_message_truncates_long_path_within_255_bytes() {
    let Some(dir) = std::env::var_os("AMV_PREFLIGHT_FIXTURE_DIR").map(std::path::PathBuf::from)
    else {
        eprintln!("skip: fixture dir not provided (AMV_PREFLIGHT_FIXTURE_DIR)");
        return;
    };
    let name = "L".repeat(160);
    let message = init_failure_message_with_fixture(
        &dir,
        format!("amv-ffi-trunc-{}-{name}", std::process::id()),
    );
    assert!(
        message.starts_with("vision.runtimeLoadFailed: "),
        "message={message}"
    );
    assert!(message.contains("os_error=126"), "message={message}");
    assert!(
        message.len() <= 255,
        "len={} message={message}",
        message.len()
    );
    assert!(message.ends_with('…'), "message={message}");
    // 路径最先被裁：路径尾段（文件名）不再出现在消息里。
    assert!(
        !message.contains("onnxruntime.dll"),
        "全路径应被裁掉：message={message}"
    );
}

// 借缺依赖夹具驱动一次真实 amv_init 1028（DLL 路径），回读 amv_get_init_error 文本；
// 夹具临时目录由本函数创建并回收。
fn init_failure_message_with_fixture(fixture_dir: &std::path::Path, leaf: String) -> String {
    let runtime_dir = std::env::temp_dir().join(leaf);
    std::fs::create_dir_all(&runtime_dir).unwrap();
    let deployed = runtime_dir.join(am_vision_core::sdk::runtime::library_name());
    std::fs::copy(fixture_dir.join("main.dll"), &deployed).unwrap();
    let dir_c = std::ffi::CString::new(runtime_dir.to_str().unwrap()).unwrap();
    let dirs = [dir_c.as_ptr()];
    let p = amv_init_params_t {
        runtime_dirs_utf8: dirs.as_ptr(),
        runtime_dir_count: 1,
        ..params()
    };
    // 两条用例各需一次全新装载尝试，先复位 P9 失败门（预检失败不消耗装载槽）。
    *lock(&INITIALIZATION).unwrap() = None;
    let slot_guard = INIT_SLOT_TEST_LOCK.lock().unwrap();
    let mut ctx = ptr::null_mut();
    let mut code = 0;
    for _ in 0..600 {
        code = unsafe { crate::amv_init(&p, &mut ctx) };
        if code != AM_ERR_SDK_RESOURCE_EXHAUSTED {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        code, AM_ERR_VISION_RUNTIME_LOAD_FAILED,
        "缺依赖夹具应经真实装载失败返回 1028"
    );
    let mut failure = am_init_error_t::default();
    assert_eq!(unsafe { crate::amv_get_init_error(&mut failure) }, 0);
    let message = unsafe { std::ffi::CStr::from_ptr(failure.message.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    drop(slot_guard);
    std::fs::remove_dir_all(&runtime_dir).unwrap();
    message
}

#[test]
fn runtime_load_detail_reorders_segments_by_disclosure_priority() {
    // 优先序：缺件点名→系统错误码→尝试路径（路径排尾，255 截断最先裁它）。
    let detail = super::runtime_load_detail(
        "vision.runtimeLoadFailed|os_error=126|path=C:\\app\\onnxruntime.dll|VC runtime files not found: msvcp140.dll; install Microsoft Visual C++ 2015-2022 Redistributable x64 (https://aka.ms/vs/17/release/vc_redist.x64.exe)",
    )
    .unwrap();
    assert!(detail.starts_with("VC runtime files not found: msvcp140.dll;"));
    assert!(detail.contains("os_error=126|path=C:\\app\\onnxruntime.dll"));
    // 其他键与纯键无详情：None（init 消息保持裸状态名）。
    assert_eq!(
        super::runtime_load_detail("vision.runtimeMissing|path=x"),
        None
    );
    assert_eq!(super::runtime_load_detail("vision.runtimeLoadFailed"), None);
}
