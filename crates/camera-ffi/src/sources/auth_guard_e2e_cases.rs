//! 受管 RTSP 认证守卫批 3a 第二段：design §8 用例 9～16 经 C ABI 端到端；
//! 夹具与共享助手在 auth_guard_e2e_tests.rs。

use super::auth_guard_e2e_tests::{
    creds, detail_of, print_readings, sample_source, shared_of, wait_for, Counts, E2e, LIVE_LIMIT,
    TERMINAL_LIMIT, WINDOW,
};
use super::tests::status_of;
use super::*;
use crate::probe::amc_probe_streams;
use am_camera_core::media::fake_rtsp::{
    FakeRtspCamera, Script, DEFAULT_PASSWORD, DEFAULT_USERNAME,
};
use std::ffi::{CStr, CString};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// 用例 9：并发两源＋凭据轮换——A 终态不影响 B；B 换新凭据自动恢复出帧，A 保持锁存零新增。
/// 旧代迟到证据不锁新代由批 2b 单测 concurrent_sources_stay_independent_and_stale_evidence_misses_new_generation 承载。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case09_concurrent_sources_rotation_is_independent() {
    let camera_a =
        FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let camera_b =
        FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let a = f.open(
        &camera_a,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        "definitely-wrong-password",
    );
    let b = f.open(
        &camera_b,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        "definitely-wrong-password",
    );
    let events_a = f.watch(a);
    let events_b = f.watch(b);
    let counts_a = camera_a.counts();
    let counts_b = camera_b.counts();
    assert!(wait_for(TERMINAL_LIMIT, || status_of(a).state == AM_SRC_AUTH_WAITING));
    assert!(wait_for(TERMINAL_LIMIT, || status_of(b).state == AM_SRC_AUTH_WAITING));
    let (sa, sb) = (shared_of(a), shared_of(b));
    assert!(sa.guard.latched(sa.credential_version()));
    assert!(sb.guard.latched(sb.credential_version()));
    drop((sa, sb));
    assert_eq!(Counts::of(&counts_a).credentialed, 1);
    assert_eq!(Counts::of(&counts_b).credentialed, 1);
    assert!(
        wait_for(TERMINAL_LIMIT, || events_a
            .rejected_final
            .load(Ordering::Acquire)
            >= 1),
        "A 首轮终态事件应送达"
    );
    assert!(
        wait_for(TERMINAL_LIMIT, || events_b
            .rejected_final
            .load(Ordering::Acquire)
            >= 1),
        "B 首轮终态事件应送达"
    );
    let (user, pass, data) = creds(DEFAULT_USERNAME, DEFAULT_PASSWORD);
    assert_eq!(
        unsafe { api::amc_credentials_set(b as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass, data));
    assert!(
        wait_for(LIVE_LIMIT, || status_of(b).state == AM_SRC_LIVE),
        "新凭据代应自动恢复出帧"
    );
    assert!(Counts::of(&counts_b).aus_sent > 0);
    assert_eq!(
        status_of(a).state,
        AM_SRC_AUTH_WAITING,
        "A 的终态不受 B 恢复影响"
    );
    assert_eq!(
        events_b.rejected_final.load(Ordering::Acquire),
        1,
        "B 恢复后不再有新终态事件"
    );
    let frozen = Counts::of(&counts_a);
    std::thread::sleep(WINDOW);
    assert_eq!(Counts::of(&counts_a), frozen, "A 锁存期内其相机零新增请求");
    print_readings(&camera_a, "用例9 源A");
    print_readings(&camera_b, "用例9 源B");
    drop(f);
    camera_a.stop();
    camera_b.stop();
}

/// 用例 10：OFF 行为不变——401 与 403 同走既有 AUTH_WAITING＋空转防护语义，无 AUTH_REJECTED。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case10_off_mode_keeps_existing_401_and_403_readings() {
    let camera_401 =
        FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera_401,
        AM_AUTH_GUARD_OFF as u64,
        DEFAULT_USERNAME,
        "definitely-wrong-password",
    );
    let events = f.watch(handle);
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_AUTH_WAITING));
    let shared = shared_of(handle);
    assert!(!shared.guard.latched(shared.credential_version()));
    drop(shared);
    assert_eq!(events.rejected.load(Ordering::Acquire), 0);
    let (code, message) = detail_of(handle);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FAILED);
    assert_eq!(message, c"camera.authFailed");
    let frozen = Counts::of(&camera_401.counts());
    std::thread::sleep(WINDOW);
    assert_eq!(
        Counts::of(&camera_401.counts()),
        frozen,
        "OFF 认证等待同样受空转防护，计数冻结"
    );
    drop(f);
    camera_401.stop();

    let camera_403 =
        FakeRtspCamera::start(Script::Forbidden, sample_source()).expect("假相机应可启动");
    let mut g = E2e::new();
    let handle = g.open(
        &camera_403,
        AM_AUTH_GUARD_OFF as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let events = g.watch(handle);
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_AUTH_WAITING));
    assert_eq!(events.rejected.load(Ordering::Acquire), 0);
    let (code, message) = detail_of(handle);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FAILED, "403 关闭态与 401 读数一致");
    assert_eq!(message, c"camera.authFailed");
    let counts = camera_403.counts();
    assert_eq!(counts.credentialed_total.load(Ordering::Relaxed), 0);
    let frozen_403 = Counts::of(&counts);
    std::thread::sleep(WINDOW);
    assert_eq!(
        Counts::of(&counts),
        frozen_403,
        "OFF 403 计数应冻结（空转防护）"
    );
    print_readings(&camera_403, "用例10 403-OFF");
    drop(g);
    camera_403.stop();
}

/// 用例 11：403 两种口径——默认独立子类可观测不锁存且有限退避重试；FORBIDDEN_FINAL 开启计入终态。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case11_forbidden_default_backoff_and_flag_terminal() {
    let camera = FakeRtspCamera::start(Script::Forbidden, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let events = f.watch(handle);
    let counts = camera.counts();
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_RECONNECT_WAIT));
    let shared = shared_of(handle);
    assert!(!shared.guard.latched(shared.credential_version()));
    drop(shared);
    assert_eq!(events.rejected.load(Ordering::Acquire), 0);
    let (code, message) = detail_of(handle);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FAILED);
    assert_eq!(message, c"camera.authForbidden");
    let before = Counts::of(&counts);
    std::thread::sleep(Duration::from_secs(4));
    let after = Counts::of(&counts);
    assert!(
        after.requests > before.requests,
        "默认口径应有限退避重试（服务端可观测）"
    );
    assert_eq!(after.credentialed, 0, "首请求未带凭据即 403，凭据不参与");
    assert_ne!(status_of(handle).state, AM_SRC_AUTH_WAITING);
    print_readings(&camera, "用例11 默认");
    drop(f);
    camera.stop();

    let camera_final =
        FakeRtspCamera::start(Script::Forbidden, sample_source()).expect("假相机应可启动");
    let mut g = E2e::new();
    let handle = g.open(
        &camera_final,
        AM_AUTH_GUARD_STRICT as u64 | AM_AUTH_GUARD_FORBIDDEN_FINAL as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let events = g.watch(handle);
    let counts = camera_final.counts();
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_AUTH_WAITING));
    let shared = shared_of(handle);
    assert!(shared.guard.latched(shared.credential_version()));
    drop(shared);
    assert!(
        wait_for(TERMINAL_LIMIT, || events
            .rejected_final
            .load(Ordering::Acquire)
            >= 1),
        "终态事件应送达"
    );
    let (code, message) = detail_of(handle);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FINAL_FAILED);
    assert_eq!(message, c"camera.credentialsRejectedFinal");
    let frozen = Counts::of(&counts);
    std::thread::sleep(WINDOW);
    assert_eq!(Counts::of(&counts), frozen, "终态口径锁存后零新增");
    print_readings(&camera_final, "用例11 FORBIDDEN_FINAL");
    drop(g);
    camera_final.stop();
}

/// 用例 12：终态后 amc_credentials_set 新凭据——自动重连出帧、锁存解除。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case12_new_credentials_after_terminal_reconnect_and_stream() {
    let camera = FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        "definitely-wrong-password",
    );
    let events = f.watch(handle);
    let counts = camera.counts();
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_AUTH_WAITING));
    assert_eq!(Counts::of(&counts).credentialed, 1);
    let (user, pass, data) = creds(DEFAULT_USERNAME, DEFAULT_PASSWORD);
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass, data));
    assert!(wait_for(LIVE_LIMIT, || status_of(handle).state == AM_SRC_LIVE));
    let shared = shared_of(handle);
    assert!(!shared.guard.latched(shared.credential_version()));
    drop(shared);
    let after = Counts::of(&counts);
    assert!(
        after.credentialed >= 5,
        "恢复轮应带凭据走完 OPTIONS/DESCRIBE/SETUP/PLAY，实测 {after:?}"
    );
    assert!(after.aus_sent > 0);
    assert_eq!(
        events.rejected.load(Ordering::Acquire),
        1,
        "恢复前恰有一次终态事件"
    );
    print_readings(&camera, "用例12");
    drop(f);
    camera.stop();
}

/// 用例 13：同凭据重提交——恰好一次重试（新代语义），再 401 再锁，之后零新增。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case13_same_credentials_resubmit_exactly_one_retry_then_relatch() {
    let camera = FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        "definitely-wrong-password",
    );
    let events = f.watch(handle);
    let counts = camera.counts();
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_AUTH_WAITING));
    assert_eq!(Counts::of(&counts).credentialed, 1);
    let shared = shared_of(handle);
    assert!(shared.guard.latched(shared.credential_version()));
    let (user, pass, data) = creds(DEFAULT_USERNAME, "definitely-wrong-password");
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass, data));
    assert!(
        wait_for(TERMINAL_LIMIT, || Counts::of(&counts).credentialed >= 2),
        "同凭据重提交应触发恰好一次重试"
    );
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_AUTH_WAITING));
    assert!(shared.guard.latched(shared.credential_version()));
    drop(shared);
    std::thread::sleep(WINDOW);
    assert_eq!(
        Counts::of(&counts).credentialed,
        2,
        "再锁后零新增带凭据请求"
    );
    assert_eq!(
        events.rejected_final.load(Ordering::Acquire),
        2,
        "两代各出一次终态事件"
    );
    print_readings(&camera, "用例13");
    drop(f);
    camera.stop();
}

/// 用例 14：probe 受管——错误密码探测单轮带凭据；同凭据再探测被锁存拦截不重发。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case14_probe_managed_single_credentialed_round_and_latch_interception() {
    let camera = FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let f = E2e::new();
    let url = CString::new(format!("rtsp://{}", camera.addr())).unwrap();
    let names = [url.as_ptr()];
    let counts = camera.counts();
    let (user, pass, data) = creds(DEFAULT_USERNAME, "definitely-wrong-password");
    let request = am_probe_request_t {
        candidate_count: 1,
        references_utf8: names.as_ptr(),
        creds: &data,
        force_refresh: 1,
        auth_guard: AM_AUTH_GUARD_STRICT as u64,
        ..Default::default()
    };
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &request, &mut out) },
        AM_OK as i32
    );
    let result = unsafe { (out as *const am_probe_result_t).read() };
    let row = unsafe { result.candidates.read() };
    assert_eq!(row.status, AM_PROBE_AUTH_FAILED, "错误密码探测应报认证失败");
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    assert_eq!(
        Counts::of(&counts).credentialed,
        1,
        "探测单轮带凭据（OPTIONS 挑战重试一次）"
    );
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &request, &mut out) },
        AM_OK as i32
    );
    let result = unsafe { (out as *const am_probe_result_t).read() };
    let row = unsafe { result.candidates.read() };
    assert_eq!(row.status, AM_PROBE_AUTH_FAILED, "同凭据再探测仍报认证失败");
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    assert_eq!(
        Counts::of(&counts).credentialed,
        1,
        "凭据未变时探测缓存不失效，不重复带凭据轮"
    );
    drop((user, pass, data));
    let (fresh_user, fresh_pass, fresh) = creds(DEFAULT_USERNAME, "other-password");
    let fresh_request = am_probe_request_t {
        candidate_count: 1,
        references_utf8: names.as_ptr(),
        creds: &fresh,
        force_refresh: 1,
        auth_guard: AM_AUTH_GUARD_STRICT as u64,
        ..Default::default()
    };
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &fresh_request, &mut out) },
        AM_OK as i32
    );
    let result = unsafe { (out as *const am_probe_result_t).read() };
    let row = unsafe { result.candidates.read() };
    assert_eq!(row.status, AM_PROBE_AUTH_FAILED);
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    assert_eq!(
        Counts::of(&counts).credentialed,
        2,
        "不同凭据内容是恢复路径，应真实探测一轮"
    );
    drop((fresh_user, fresh_pass, fresh));
    print_readings(&camera, "用例14");
    drop(f);
    camera.stop();
}

type ProviderStep = (&'static CStr, &'static CStr, u32);

struct ProviderScript {
    calls: AtomicUsize,
    steps: Mutex<Vec<ProviderStep>>,
}

unsafe extern "C" fn scripted_fetch(
    user: *mut std::ffi::c_void,
    known: u32,
    out: *mut am_credential_data_t,
    version: *mut u32,
) -> i32 {
    let script = unsafe { &*(user as *const ProviderScript) };
    let step = script.calls.fetch_add(1, Ordering::AcqRel);
    let plan = script.steps.lock().unwrap();
    let (username, password, next) = plan
        .get(step)
        .or_else(|| plan.last())
        .copied()
        .unwrap_or((c"", c"", known));
    unsafe {
        out.write(am_credential_data_t {
            username_utf8: username.as_ptr(),
            password_utf8: password.as_ptr(),
            ..Default::default()
        });
        version.write(next);
    }
    AM_OK as i32
}

fn unchanged_detail_of(source: usize) -> bool {
    let (_, detail) = detail_of(source);
    detail == c"camera.credentialUnchanged"
}

/// 用例 15（#54 回归）：provider 返回更高版本号但内容与上次失败相同——
/// 停留 AUTH_WAITING、原因 camera.credentialUnchanged、零新增带凭据请求；STRICT 与 OFF 同验。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case15_provider_same_content_after_rejection_parks_without_refetch() {
    for guard in [AM_AUTH_GUARD_STRICT as u64, AM_AUTH_GUARD_OFF as u64] {
        let camera =
            FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
        let mut f = E2e::new();
        let script = Arc::new(ProviderScript {
            calls: AtomicUsize::new(0),
            steps: Mutex::new(vec![
                (c"camera", c"definitely-wrong-password", 1),
                (c"camera", c"definitely-wrong-password", 2),
            ]),
        });
        let provider = am_credential_provider_t {
            fetch: Some(scripted_fetch),
            user_data: Arc::as_ptr(&script).cast_mut().cast(),
            fetch_timeout_ms: 5000,
            ..Default::default()
        };
        let handle = f.open_provider(&camera, guard, &provider);
        let events = f.watch(handle);
        let counts = camera.counts();
        assert!(wait_for(TERMINAL_LIMIT, || script
            .calls
            .load(Ordering::Acquire)
            >= 1));
        assert!(
            wait_for(TERMINAL_LIMIT, || status_of(handle).state
                == AM_SRC_AUTH_WAITING),
            "guard={guard} 服务端 401 后应进入认证等待"
        );
        assert!(wait_for(TERMINAL_LIMIT, || script
            .calls
            .load(Ordering::Acquire)
            >= 2));
        assert!(
            wait_for(Duration::from_secs(5), || unchanged_detail_of(handle)),
            "内容未变的更高版本号应命中空转防护"
        );
        assert_eq!(status_of(handle).state, AM_SRC_AUTH_WAITING);
        let shared = shared_of(handle);
        assert_eq!(shared.credential_version(), 1, "内容未变的更新不得写入凭据");
        if guard == AM_AUTH_GUARD_OFF as u64 {
            assert!(
                !shared.guard.latched(shared.credential_version()),
                "OFF 不锁存"
            );
            assert_eq!(
                events.rejected.load(Ordering::Acquire),
                0,
                "OFF 无 AUTH_REJECTED"
            );
        } else {
            assert!(
                shared.guard.latched(shared.credential_version()),
                "STRICT 真实 401 终态锁存"
            );
            assert!(
                wait_for(TERMINAL_LIMIT, || events
                    .rejected_final
                    .load(Ordering::Acquire)
                    >= 1),
                "终态事件应送达"
            );
        }
        drop(shared);
        let frozen = Counts::of(&counts);
        let calls = script.calls.load(Ordering::Acquire);
        std::thread::sleep(WINDOW);
        assert_eq!(
            Counts::of(&counts),
            frozen,
            "guard={guard} 驻留期服务端零新增"
        );
        assert_eq!(
            script.calls.load(Ordering::Acquire),
            calls,
            "guard={guard} 驻留期不得再触发提供方取数"
        );
        print_readings(&camera, &format!("用例15 guard={guard}"));
        drop(f);
        camera.stop();
    }
}

/// 用例 16：空凭据——不锁存、按凭据未提供处理；提供正确凭据后可恢复出帧。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case16_empty_credentials_never_latch_and_recover() {
    let camera = FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(&camera, AM_AUTH_GUARD_STRICT as u64, "", "");
    let events = f.watch(handle);
    let counts = camera.counts();
    assert!(
        wait_for(TERMINAL_LIMIT, || matches!(
            status_of(handle).state,
            AM_SRC_AUTH_WAITING | AM_SRC_RECONNECT_WAIT
        )),
        "空凭据应进入认证等待或重连等待"
    );
    let observed = status_of(handle).state;
    eprintln!("[auth-e2e] 用例16 空凭据实测状态: {observed}");
    let shared = shared_of(handle);
    assert!(
        !shared.guard.latched(shared.credential_version()),
        "空凭据不得锁存"
    );
    drop(shared);
    assert_eq!(
        events.rejected.load(Ordering::Acquire),
        0,
        "空凭据按未提供处理，无终态事件"
    );
    let empty_readings = Counts::of(&counts);
    assert!(
        empty_readings.credentialed <= 1,
        "空凭据不得形成有效带凭据重试链"
    );
    let (user, pass, data) = creds(DEFAULT_USERNAME, DEFAULT_PASSWORD);
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass, data));
    assert!(
        wait_for(LIVE_LIMIT, || status_of(handle).state == AM_SRC_LIVE),
        "正确凭据应恢复出帧"
    );
    print_readings(&camera, "用例16");
    drop(f);
    camera.stop();
}
