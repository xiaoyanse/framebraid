//! 受管 RTSP 认证守卫批 3a 第二段：design §8 用例 1～16 经 C ABI 端到端
//! （真实解码档运行库＋假相机回环，按项目惯例 ignore 显式执行）。
//! 本文件承载夹具与用例 1～8；用例 9～16 在 auth_guard_e2e_cases.rs。
//! 4.4 等强度钉值依据：第一段实测错误密码单轮打开带凭据发送数=1
//! （FFmpeg attempts<2 每命令最多两发；OPTIONS 失败即断链，DESCRIBE 不可达）。

use super::tests::status_of;
use super::*;
use am_camera_core::media::fake_rtsp::{
    FakeRtspCamera, Script, ServerCounts, DEFAULT_PASSWORD, DEFAULT_USERNAME,
};
use am_camera_core::media::fake_rtsp_stream::SampleSource;
use std::ffi::{CStr, CString};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) const LIVE_LIMIT: Duration = Duration::from_secs(15);
pub(super) const TERMINAL_LIMIT: Duration = Duration::from_secs(10);
pub(super) const WINDOW: Duration = Duration::from_millis(3500);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counts {
    pub(super) requests: usize,
    pub(super) credentialed: usize,
    pub(super) options: usize,
    pub(super) describe: usize,
    pub(super) setup: usize,
    pub(super) play: usize,
    pub(super) teardown: usize,
    pub(super) other: usize,
    pub(super) responses_401: usize,
    pub(super) responses_403: usize,
    pub(super) connections: usize,
    pub(super) aus_sent: usize,
}

impl Counts {
    pub(super) fn of(counts: &Arc<ServerCounts>) -> Self {
        Self {
            requests: counts.requests.load(Ordering::Relaxed),
            credentialed: counts.credentialed_total.load(Ordering::Relaxed),
            options: counts.credentialed_options.load(Ordering::Relaxed),
            describe: counts.credentialed_describe.load(Ordering::Relaxed),
            setup: counts.credentialed_setup.load(Ordering::Relaxed),
            play: counts.credentialed_play.load(Ordering::Relaxed),
            teardown: counts.credentialed_teardown.load(Ordering::Relaxed),
            other: counts.credentialed_other.load(Ordering::Relaxed),
            responses_401: counts.responses_401.load(Ordering::Relaxed),
            responses_403: counts.responses_403.load(Ordering::Relaxed),
            connections: counts.connections.load(Ordering::Relaxed),
            aus_sent: counts.access_units_sent.load(Ordering::Relaxed),
        }
    }
}

#[derive(Default)]
pub(super) struct EventLog {
    pub(super) rejected: AtomicUsize,
    pub(super) waiting: AtomicUsize,
    pub(super) rejected_final: AtomicUsize,
    pub(super) waiting_final: AtomicUsize,
    sequence: Mutex<Vec<(i32, String)>>,
}

unsafe extern "C" fn event_cb(
    _src: *mut amc_source_t,
    kind: i32,
    detail: *const am_event_detail_t,
    user: *mut std::ffi::c_void,
) {
    let log = unsafe { &*(user as *const EventLog) };
    let reason = if detail.is_null() {
        String::new()
    } else {
        unsafe {
            CStr::from_ptr((*detail).reason_utf8)
                .to_string_lossy()
                .into_owned()
        }
    };
    match kind {
        AM_EVENT_AUTH_REJECTED => {
            log.rejected.fetch_add(1, Ordering::AcqRel);
            if reason.starts_with("camera.credentialsRejectedFinal") {
                log.rejected_final.fetch_add(1, Ordering::AcqRel);
            }
        }
        AM_EVENT_AUTH_WAITING => {
            log.waiting.fetch_add(1, Ordering::AcqRel);
            if reason.starts_with("camera.credentialsRejectedFinal") {
                log.waiting_final.fetch_add(1, Ordering::AcqRel);
            }
        }
        _ => {}
    }
    if let Ok(mut sequence) = log.sequence.lock() {
        sequence.push((kind, reason));
    }
}

pub(super) fn sample_source() -> SampleSource {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../am-camera/src/media/testdata/probe_source.mp4");
    assert!(path.is_file(), "样本缺失（e2e 不静默跳过）");
    SampleSource::load(&path, 40).expect("样本应可解封装为合成流源")
}

pub(super) fn creds(username: &str, password: &str) -> (CString, CString, am_credential_data_t) {
    let user = CString::new(username).unwrap();
    let pass = CString::new(password).unwrap();
    let data = am_credential_data_t {
        username_utf8: user.as_ptr(),
        password_utf8: pass.as_ptr(),
        ..Default::default()
    };
    (user, pass, data)
}

pub(super) fn wait_for(limit: Duration, mut check: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + limit;
    while !check() {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

pub(super) fn shared_of(source: usize) -> Arc<SharedSource> {
    get(source)
        .unwrap()
        .data::<Source>()
        .unwrap()
        .shared
        .clone()
}

pub(super) fn detail_of(source: usize) -> (i32, &'static CStr) {
    let (code, detail) = am_sdk_support::diagnostics::snapshot(domain(), source).unwrap();
    (code, detail.unwrap().message)
}

pub(super) fn print_readings(camera: &FakeRtspCamera, label: &str) {
    eprintln!(
        "[auth-e2e] {label} 计数: {:?}",
        Counts::of(&camera.counts())
    );
    eprintln!(
        "[auth-e2e] {label} 流水:\n{}",
        camera.log_snapshot().join("\n")
    );
}

pub(super) struct E2e {
    pub(super) ctx: usize,
    sources: Vec<usize>,
}

impl E2e {
    pub(super) fn new() -> Self {
        let params = amc_init_params_t {
            abi_version: AM_ABI_VERSION,
            ..Default::default()
        };
        Self {
            ctx: crate::open_shared_camera_ctx(&params),
            sources: Vec::new(),
        }
    }

    pub(super) fn open(
        &mut self,
        camera: &FakeRtspCamera,
        guard: u64,
        username: &str,
        password: &str,
    ) -> usize {
        let url = CString::new(format!("rtsp://{}", camera.addr())).unwrap();
        let (user, pass, data) = creds(username, password);
        let desc = am_source_desc_t {
            kind: AM_SRC_RTSP_URL as u32,
            url_utf8: url.as_ptr(),
            creds: &data,
            auth_guard: guard,
            ..Default::default()
        };
        let mut out = std::ptr::null_mut();
        assert_eq!(
            unsafe { api::amc_source_open(self.ctx as *mut _, &desc, &mut out) },
            AM_OK as i32
        );
        drop((user, pass, url, data));
        let handle = out as usize;
        self.sources.push(handle);
        handle
    }

    pub(super) fn open_provider(
        &mut self,
        camera: &FakeRtspCamera,
        guard: u64,
        provider: &am_credential_provider_t,
    ) -> usize {
        let url = CString::new(format!("rtsp://{}", camera.addr())).unwrap();
        let desc = am_source_desc_t {
            kind: AM_SRC_RTSP_URL as u32,
            url_utf8: url.as_ptr(),
            provider,
            auth_guard: guard,
            ..Default::default()
        };
        let mut out = std::ptr::null_mut();
        assert_eq!(
            unsafe { api::amc_source_open(self.ctx as *mut _, &desc, &mut out) },
            AM_OK as i32
        );
        drop(url);
        let handle = out as usize;
        self.sources.push(handle);
        handle
    }

    pub(super) fn watch(&self, handle: usize) -> Arc<EventLog> {
        let log: Arc<EventLog> = Arc::default();
        assert_eq!(
            unsafe {
                api::amc_source_set_event_callback(
                    handle as *mut _,
                    Some(event_cb),
                    Arc::as_ptr(&log).cast_mut().cast(),
                )
            },
            AM_OK as i32
        );
        log
    }

    pub(super) fn close_only(&mut self, handle: usize) {
        domain().close(handle, 2000).unwrap();
        self.sources.retain(|left| *left != handle);
    }
}

impl Drop for E2e {
    fn drop(&mut self) {
        for source in self.sources.drain(..) {
            domain().close(source, 2000).unwrap();
            destroy_with_retry("source", source);
        }
        domain().close(self.ctx, 2000).unwrap();
        destroy_with_retry("ctx", self.ctx);
    }
}

/// 拆解期后台线程（事件泵/解码退出）短暂持有句柄 Arc 时 destroy 返回
/// TRY_AGAIN；有界轮询到 Arc 归零，避免把瞬态占用放大成用例失败。
pub(super) fn destroy_with_retry(label: &str, key: usize) {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        match domain().destroy(key) {
            Ok(()) => return,
            Err(code) if code == AM_ERR_SDK_TRY_AGAIN && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(code) => panic!("destroy 应成功 label={label} key={key}: {code}"),
        }
    }
}

/// 用例 1：正常挑战→认证成功出帧；STRICT 与 OFF 行为一致，各命令带凭据计数=1。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case01_challenge_then_stream_identical_strict_and_off() {
    for guard in [AM_AUTH_GUARD_STRICT as u64, AM_AUTH_GUARD_OFF as u64] {
        let camera =
            FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
        let mut f = E2e::new();
        let handle = f.open(&camera, guard, DEFAULT_USERNAME, DEFAULT_PASSWORD);
        let events = f.watch(handle);
        assert!(
            wait_for(LIVE_LIMIT, || status_of(handle).state == AM_SRC_LIVE),
            "guard={guard} 应出帧进入 LIVE"
        );
        let counts = camera.counts();
        assert_eq!(counts.credentialed_options.load(Ordering::Relaxed), 1);
        assert_eq!(counts.credentialed_describe.load(Ordering::Relaxed), 1);
        assert_eq!(counts.credentialed_setup.load(Ordering::Relaxed), 1);
        assert_eq!(counts.credentialed_play.load(Ordering::Relaxed), 1);
        assert!(counts.access_units_sent.load(Ordering::Relaxed) > 0);
        assert_eq!(events.rejected.load(Ordering::Acquire), 0);
        assert_eq!(events.waiting.load(Ordering::Acquire), 0);
        print_readings(&camera, &format!("用例1 guard={guard}"));
        drop(f);
        camera.stop();
    }
}

/// 用例 2：错误密码 401 重试一次后终态；观察窗口零新增；等强度钉值=1。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case02_wrong_password_terminal_zero_new_sends_and_equal_strength() {
    let camera = FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        "definitely-wrong-password",
    );
    let events = f.watch(handle);
    assert!(
        wait_for(TERMINAL_LIMIT, || status_of(handle).state
            == AM_SRC_AUTH_WAITING),
        "错误密码应停留 AUTH_WAITING"
    );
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
    assert!(
        wait_for(TERMINAL_LIMIT, || events
            .waiting_final
            .load(Ordering::Acquire)
            >= 1),
        "终态等待事件应送达"
    );
    let (code, message) = detail_of(handle);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FINAL_FAILED);
    assert_eq!(message, c"camera.credentialsRejectedFinal");
    let before = Counts::of(&camera.counts());
    assert_eq!(
        before.credentialed, 1,
        "4.4 等强度钉值：STRICT 错误密码单轮打开带凭据发送总数=1"
    );
    assert_eq!(before.options, 1);
    assert_eq!(before.describe, 0);
    std::thread::sleep(WINDOW);
    let after = Counts::of(&camera.counts());
    assert_eq!(
        after.credentialed, before.credentialed,
        "终态后观察窗口≥3秒零新增带凭据请求"
    );
    assert_eq!(after.requests, before.requests);
    print_readings(&camera, "用例2");
    drop(f);
    camera.stop();
}

/// 用例 3：stale nonce 流自愈，不产生终态，同命令允许 2 次带凭据发送。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case03_stale_nonce_self_heals_without_terminal() {
    let camera = FakeRtspCamera::start(Script::StaleOnce, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let events = f.watch(handle);
    assert!(wait_for(LIVE_LIMIT, || status_of(handle).state == AM_SRC_LIVE));
    let counts = camera.counts();
    assert_eq!(counts.credentialed_describe.load(Ordering::Relaxed), 2);
    assert_eq!(counts.credentialed_setup.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_play.load(Ordering::Relaxed), 1);
    assert_eq!(events.rejected.load(Ordering::Acquire), 0);
    assert!(events
        .sequence
        .lock()
        .unwrap()
        .iter()
        .all(|(kind, _)| *kind != AM_EVENT_AUTH_REJECTED));
    print_readings(&camera, "用例3");
    drop(f);
    camera.stop();
}

/// 用例 4：连续 stale 耗尽（已知窄缺口）——STRICT 误锁为终态；同凭据重提交恰好一次重试后再锁。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case04_stale_always_narrow_gap_latches_and_one_resubmit_retry() {
    let camera =
        FakeRtspCamera::start(Script::StaleAlways, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let events = f.watch(handle);
    let counts = camera.counts();
    assert!(
        wait_for(TERMINAL_LIMIT, || status_of(handle).state
            == AM_SRC_AUTH_WAITING),
        "窄缺口：连续 stale 在 STRICT 下按同码锁存"
    );
    let shared = shared_of(handle);
    assert!(shared.guard.latched(shared.credential_version()));
    assert!(
        wait_for(TERMINAL_LIMIT, || events
            .rejected_final
            .load(Ordering::Acquire)
            >= 1),
        "终态事件应送达"
    );
    assert_eq!(counts.credentialed_total.load(Ordering::Relaxed), 1);
    std::thread::sleep(WINDOW);
    assert_eq!(
        counts.credentialed_total.load(Ordering::Relaxed),
        1,
        "锁存后零新增发送"
    );
    let (user, pass, data) = creds(DEFAULT_USERNAME, DEFAULT_PASSWORD);
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass, data));
    assert!(
        wait_for(TERMINAL_LIMIT, || Counts::of(&counts).credentialed >= 2),
        "同凭据重提交（新代）应触发恰好一次重试"
    );
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_AUTH_WAITING));
    assert!(shared.guard.latched(shared.credential_version()));
    drop(shared);
    std::thread::sleep(WINDOW);
    assert_eq!(Counts::of(&counts).credentialed, 2, "再锁后零新增发送");
    print_readings(&camera, "用例4");
    drop(f);
    camera.stop();
}

/// 用例 5：仅 NTLM 挑战（窄缺口）——凭据从未发送即锁存；换凭据重试一轮仍零带凭据。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case05_ntlm_only_locks_without_sending_credentials() {
    let camera = FakeRtspCamera::start(Script::NtlmOnly, sample_source()).expect("假相机应可启动");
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
    assert_eq!(
        counts.credentialed_total.load(Ordering::Relaxed),
        0,
        "未支持方案凭据从未发送"
    );
    assert!(Counts::of(&counts).requests >= 1);
    let frozen = Counts::of(&counts);
    std::thread::sleep(WINDOW);
    assert_eq!(Counts::of(&counts).credentialed, 0);
    assert_eq!(
        Counts::of(&counts).requests,
        frozen.requests,
        "锁存期服务端零新增请求"
    );
    let (user, pass, data) = creds(DEFAULT_USERNAME, "other-password");
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass, data));
    assert!(
        wait_for(TERMINAL_LIMIT, || Counts::of(&counts).requests
            > frozen.requests),
        "换凭据应触发新一轮尝试"
    );
    assert!(wait_for(TERMINAL_LIMIT, || status_of(handle).state
        == AM_SRC_AUTH_WAITING));
    assert_eq!(
        Counts::of(&counts).credentialed,
        0,
        "重试轮依旧零带凭据发送"
    );
    print_readings(&camera, "用例5");
    drop(f);
    camera.stop();
}

/// 用例 6：服务器提前断连——非终态、网络类错误，退避重连持续。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case06_early_disconnect_is_non_terminal_network_error() {
    let camera = FakeRtspCamera::start(Script::DisconnectOnFirstRequest, sample_source())
        .expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let events = f.watch(handle);
    let counts = camera.counts();
    assert!(
        wait_for(TERMINAL_LIMIT, || status_of(handle).state
            == AM_SRC_RECONNECT_WAIT),
        "提前断连应走退避重连等待"
    );
    assert_eq!(events.rejected.load(Ordering::Acquire), 0);
    let (code, message) = detail_of(handle);
    eprintln!(
        "[auth-e2e] 用例6 实测错误码: {code} 文案: {}",
        message.to_string_lossy()
    );
    assert_ne!(code, AM_ERR_CAMERA_AUTH_FINAL_FAILED);
    let before = Counts::of(&counts);
    std::thread::sleep(Duration::from_secs(4));
    let after = Counts::of(&counts);
    assert!(
        after.connections > before.connections,
        "退避窗口内应有重连尝试"
    );
    assert_ne!(status_of(handle).state, AM_SRC_AUTH_WAITING);
    print_readings(&camera, "用例6");
    drop(f);
    camera.stop();
}

/// 用例 7：取消/关闭——读流中断与打开中断均无终态；关闭完成后零新增带凭据发送。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case07_close_paths_have_no_terminal_and_no_new_credentialed_sends() {
    let camera = FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let events = f.watch(handle);
    assert!(wait_for(LIVE_LIMIT, || status_of(handle).state == AM_SRC_LIVE));
    let counts = camera.counts();
    let live = Counts::of(&counts);
    f.close_only(handle);
    assert!(wait_for(Duration::from_secs(5), || Counts::of(&counts)
        .teardown
        >= 1));
    assert_eq!(events.rejected.load(Ordering::Acquire), 0);
    std::thread::sleep(WINDOW);
    let after = Counts::of(&counts);
    assert_eq!(
        after.credentialed,
        live.credentialed + 1,
        "关闭路径只新增带凭据 TEARDOWN 一发"
    );
    assert_eq!(status_of(handle).state, AM_SRC_CLOSED);
    destroy_with_retry("case7-stream", handle);
    drop(f);

    let camera2 =
        FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let mut g = E2e::new();
    let open_interrupt = g.open(
        &camera2,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let open_events = g.watch(open_interrupt);
    g.close_only(open_interrupt);
    assert!(wait_for(Duration::from_secs(5), || status_of(
        open_interrupt
    )
    .state
        == AM_SRC_CLOSED));
    std::thread::sleep(WINDOW);
    let interrupt_counts = Counts::of(&camera2.counts());
    let frozen = Counts::of(&camera2.counts());
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        Counts::of(&camera2.counts()),
        frozen,
        "关闭完成后计数应冻结"
    );
    eprintln!("[auth-e2e] 用例7 打开中断计数: {interrupt_counts:?}");
    assert_eq!(open_events.rejected.load(Ordering::Acquire), 0);
    destroy_with_retry("case7-open", open_interrupt);
    drop(g);
    camera2.stop();
    print_readings(&camera, "用例7 读流中断");
}

/// 用例 8：读流期会话失效——中断表现为断连而非 401；退避重连的新 open 轮拿终态；终态后零新增。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn case08_session_expiry_mid_stream_reconnects_into_terminal() {
    let camera =
        FakeRtspCamera::start(Script::ExpireAfterPlay, sample_source()).expect("假相机应可启动");
    let mut f = E2e::new();
    let handle = f.open(
        &camera,
        AM_AUTH_GUARD_STRICT as u64,
        DEFAULT_USERNAME,
        DEFAULT_PASSWORD,
    );
    let events = f.watch(handle);
    let counts = camera.counts();
    assert!(
        wait_for(LIVE_LIMIT, || status_of(handle).state == AM_SRC_LIVE),
        "首连接应出帧"
    );
    assert!(Counts::of(&counts).aus_sent >= 8);
    assert!(
        events.rejected.load(Ordering::Acquire) == 0,
        "断连前无认证终态"
    );
    assert!(
        wait_for(TERMINAL_LIMIT, || matches!(
            status_of(handle).state,
            AM_SRC_RECONNECT_WAIT | AM_SRC_CONNECTING
        )),
        "会话失效应表现为断连/退避而非 401 终态"
    );
    let (code, _) = detail_of(handle);
    eprintln!("[auth-e2e] 用例8 中断实测错误码: {code}");
    assert_ne!(
        code, AM_ERR_CAMERA_AUTH_FINAL_FAILED,
        "读流期失效不得直接出终态"
    );
    assert!(
        wait_for(TERMINAL_LIMIT, || status_of(handle).state
            == AM_SRC_AUTH_WAITING),
        "退避重连的新 open 轮应拿终态"
    );
    assert!(
        wait_for(TERMINAL_LIMIT, || events
            .rejected_final
            .load(Ordering::Acquire)
            >= 1),
        "终态事件应送达"
    );
    let shared = shared_of(handle);
    assert!(shared.guard.latched(shared.credential_version()));
    drop(shared);
    let before = Counts::of(&counts);
    std::thread::sleep(WINDOW);
    let after = Counts::of(&counts);
    assert_eq!(
        after.credentialed, before.credentialed,
        "终态后零新增带凭据请求"
    );
    assert_eq!(after.requests, before.requests);
    print_readings(&camera, "用例8");
    drop(f);
    camera.stop();
}
