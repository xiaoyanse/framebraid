use super::tests::{status_of, wait};
use super::*;
use crate::probe::amc_probe_streams;
use am_camera_core::media::sdk_io::IoError;
use std::ffi::{c_char, CString};
use std::net::TcpListener;

#[derive(Default)]
struct EventCounter {
    auth_rejected: AtomicUsize,
    auth_waiting: AtomicUsize,
    rejected_reason: AtomicUsize,
    waiting_reason: AtomicUsize,
}

unsafe extern "C" fn event_cb(
    _src: *mut amc_source_t,
    kind: i32,
    detail: *const am_event_detail_t,
    user: *mut c_void,
) {
    let counter = unsafe { &*(user as *const EventCounter) };
    let matches_reason = || unsafe {
        !detail.is_null()
            && CStr::from_ptr((*detail).reason_utf8)
                .to_bytes()
                .starts_with(b"camera.credentialsRejectedFinal")
    };
    match kind {
        AM_EVENT_AUTH_REJECTED => {
            counter.auth_rejected.fetch_add(1, Ordering::AcqRel);
            if matches_reason() {
                counter.rejected_reason.fetch_add(1, Ordering::AcqRel);
            }
        }
        AM_EVENT_AUTH_WAITING => {
            counter.auth_waiting.fetch_add(1, Ordering::AcqRel);
            if matches_reason() {
                counter.waiting_reason.fetch_add(1, Ordering::AcqRel);
            }
        }
        _ => {}
    }
}

fn events_of(handle: usize) -> Arc<EventCounter> {
    let counter: Arc<EventCounter> = Arc::default();
    assert_eq!(
        unsafe {
            api::amc_source_set_event_callback(
                handle as *mut _,
                Some(event_cb),
                Arc::as_ptr(&counter).cast_mut().cast(),
            )
        },
        AM_OK as i32
    );
    counter
}

fn has_event(counter: &EventCounter, kind: i32, reason: &str) -> bool {
    match (kind, reason) {
        (AM_EVENT_AUTH_REJECTED, "credentialsRejectedFinal") => {
            counter.rejected_reason.load(Ordering::Acquire) > 0
        }
        (AM_EVENT_AUTH_WAITING, "credentialsRejectedFinal") => {
            counter.waiting_reason.load(Ordering::Acquire) > 0
        }
        (AM_EVENT_AUTH_REJECTED, _) => counter.auth_rejected.load(Ordering::Acquire) > 0,
        (AM_EVENT_AUTH_WAITING, "authenticationRejected") => {
            counter.auth_waiting.load(Ordering::Acquire) > 0
        }
        _ => false,
    }
}

fn creds(username: &str, password: &str) -> (CString, CString, am_credential_data_t) {
    let user = CString::new(username).unwrap();
    let pass = CString::new(password).unwrap();
    let data = am_credential_data_t {
        username_utf8: user.as_ptr(),
        password_utf8: pass.as_ptr(),
        ..Default::default()
    };
    (user, pass, data)
}

fn provided() -> Secret {
    Secret {
        username: "cam".to_string(),
        password: "bad".to_string(),
    }
}

fn shared_of(source: usize) -> Arc<SharedSource> {
    get(source)
        .unwrap()
        .data::<Source>()
        .unwrap()
        .shared
        .clone()
}

fn stamp_now(shared: &SharedSource) -> auth_guard::Stamp {
    auth_guard::Stamp {
        revision: 0,
        generation: shared.generation.load(Ordering::Acquire),
        credentials: shared.credential_version(),
    }
}

// 注入前把 hub 推入长退避：在途打开尝试的失败上报会在注入后覆盖状态，锁存语义断言必须排除该交错。
fn hold_hub_in_long_backoff(handle: usize) {
    let long_backoff = am_reconnect_policy_t {
        initial_backoff_ms: 60_000,
        max_backoff_ms: 60_000,
        jitter_ms: 0,
        ..Default::default()
    };
    assert_eq!(
        unsafe { api::amc_source_set_reconnect_policy(handle as *mut _, &long_backoff) },
        AM_OK as i32
    );
}

fn detail_message(source: usize) -> (&'static CStr, i32) {
    let (code, detail) = am_sdk_support::diagnostics::snapshot(domain(), source).unwrap();
    (detail.unwrap().message, code)
}

struct GuardFixture {
    ctx: usize,
    sources: Vec<usize>,
    connections: Arc<AtomicUsize>,
    port: u16,
    _listener: Arc<TcpListener>,
}
impl GuardFixture {
    fn new() -> Self {
        let params = amc_init_params_t {
            abi_version: AM_ABI_VERSION,
            ..Default::default()
        };
        let ctx = crate::open_shared_camera_ctx(&params);
        let listener = Arc::new(TcpListener::bind("127.0.0.1:0").unwrap());
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(AtomicUsize::new(0));
        let counter = connections.clone();
        let acceptor = Arc::downgrade(&listener);
        std::thread::spawn(move || loop {
            let Some(listener) = acceptor.upgrade() else {
                break;
            };
            match listener.accept() {
                Ok(_) => {
                    counter.fetch_add(1, Ordering::AcqRel);
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        });
        Self {
            ctx,
            sources: Vec::new(),
            connections,
            port,
            _listener: listener,
        }
    }
    fn url(&self, path: &str) -> CString {
        CString::new(format!("rtsp://127.0.0.1:{}{}", self.port, path)).unwrap()
    }
    fn open_desc(&mut self, kind: u32, url: &CString, guard: u64) -> i32 {
        let desc = am_source_desc_t {
            kind,
            url_utf8: url.as_ptr(),
            auth_guard: guard,
            ..Default::default()
        };
        let mut out = std::ptr::null_mut();
        let code = unsafe { api::amc_source_open(self.ctx as *mut _, &desc, &mut out) };
        if code == AM_OK as i32 {
            self.sources.push(out as usize);
        }
        code
    }
    fn open(&mut self, url: &CString, guard: u64, auth: Option<(&str, &str)>) -> usize {
        let (user, pass, data) = auth.map(|(u, p)| creds(u, p)).unwrap_or_else(|| {
            (
                CString::new("").unwrap(),
                CString::new("").unwrap(),
                am_credential_data_t::default(),
            )
        });
        let desc = am_source_desc_t {
            kind: AM_SRC_RTSP_URL as u32,
            url_utf8: url.as_ptr(),
            creds: auth
                .map(|_| &data as *const am_credential_data_t)
                .unwrap_or(std::ptr::null()),
            auth_guard: guard,
            ..Default::default()
        };
        let mut out = std::ptr::null_mut();
        assert_eq!(
            unsafe { api::amc_source_open(self.ctx as *mut _, &desc, &mut out) },
            AM_OK as i32
        );
        drop((user, pass));
        self.sources.push(out as usize);
        out as usize
    }
}
impl Drop for GuardFixture {
    fn drop(&mut self) {
        for source in self.sources.drain(..) {
            domain().close(source, 2000).unwrap();
            super::auth_guard_e2e_tests::destroy_with_retry("source", source);
        }
        domain().close(self.ctx, 2000).unwrap();
        super::auth_guard_e2e_tests::destroy_with_retry("ctx", self.ctx);
    }
}

#[test]
fn legacy_source_desc_size_opens_as_guard_off() {
    const _: () = assert!(size_of::<am_source_desc_t>() == 72);
    let mut f = GuardFixture::new();
    let url = f.url("/legacy");
    let mut legacy = [0u64; 8];
    let base = legacy.as_mut_ptr().cast::<u8>();
    unsafe {
        base.cast::<u32>().copy_from_nonoverlapping(&64u32, 1);
        base.add(4)
            .cast::<u32>()
            .copy_from_nonoverlapping(&(AM_SRC_RTSP_URL as u32), 1);
        base.add(8)
            .cast::<*const c_char>()
            .copy_from_nonoverlapping(&(url.as_ptr() as *const c_char), 1);
    }
    let mut out = std::ptr::null_mut();
    let code = unsafe {
        api::amc_source_open(
            f.ctx as *mut _,
            legacy.as_ptr().cast::<am_source_desc_t>(),
            &mut out,
        )
    };
    assert_eq!(code, AM_OK as i32, "旧大小源描述不得按结构尺寸拒绝");
    f.sources.push(out as usize);
    assert!(matches!(
        shared_of(out as usize).guard.mode(),
        auth_guard::Mode::Off
    ));
}

#[test]
fn new_size_desc_reads_strict_and_forbidden_final() {
    let mut f = GuardFixture::new();
    let a = f.open(&f.url("/strict"), AM_AUTH_GUARD_STRICT as u64, None);
    assert!(matches!(
        shared_of(a).guard.mode(),
        auth_guard::Mode::Strict {
            forbidden_final: false
        }
    ));
    let b = f.open(&f.url("/final"), 3, Some(("u", "p")));
    assert!(matches!(
        shared_of(b).guard.mode(),
        auth_guard::Mode::Strict {
            forbidden_final: true
        }
    ));
}

#[test]
fn legacy_probe_request_size_keeps_guard_off() {
    let f = GuardFixture::new();
    let names = [CString::new("unsupported:probe").unwrap()];
    let mut legacy = [0u64; 4];
    let base = legacy.as_mut_ptr().cast::<u8>();
    unsafe {
        base.cast::<u32>().copy_from_nonoverlapping(&32u32, 1);
        base.add(4).cast::<u32>().copy_from_nonoverlapping(&1u32, 1);
        base.add(8)
            .cast::<*const *const c_char>()
            .copy_from_nonoverlapping(&(names.as_ptr() as *const *const c_char), 1);
    }
    let mut out = std::ptr::null_mut();
    let code = unsafe {
        amc_probe_streams(
            f.ctx as *mut _,
            legacy.as_ptr().cast::<am_probe_request_t>(),
            &mut out,
        )
    };
    assert_eq!(code, AM_OK as i32, "旧大小探测请求不得按结构尺寸拒绝");
    let result = unsafe { (out as *const am_probe_result_t).read() };
    assert_eq!(result.candidate_count, 1);
    let row = unsafe { result.candidates.read() };
    assert_eq!(row.status, AM_PROBE_UNSUPPORTED);
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
}

#[test]
fn guard_out_of_scope_sources_values_and_probe_candidates_are_rejected() {
    let mut f = GuardFixture::new();
    let rtsp = f.url("/scope");
    let file = CString::new("Cargo.toml").unwrap();
    let isapi = CString::new("http://127.0.0.1:9/ISAPI/x").unwrap();
    let mjpeg = CString::new("http://127.0.0.1:9/x.mjpg").unwrap();
    let device_http = CString::new("http://127.0.0.1:9/dev").unwrap();
    assert_eq!(
        f.open_desc(AM_SRC_FILE as u32, &file, 1),
        AM_ERR_SDK_INVALID_ARGUMENT
    );
    assert_eq!(
        f.open_desc(AM_SRC_ISAPI_URL as u32, &isapi, 1),
        AM_ERR_SDK_INVALID_ARGUMENT
    );
    assert_eq!(
        f.open_desc(AM_SRC_MJPEG_URL as u32, &mjpeg, 3),
        AM_ERR_SDK_INVALID_ARGUMENT
    );
    assert_eq!(
        f.open_desc(AM_SRC_DEVICE_REF as u32, &device_http, 1),
        AM_ERR_SDK_INVALID_ARGUMENT
    );
    assert_eq!(
        f.open_desc(
            AM_SRC_RTSP_URL as u32,
            &rtsp,
            AM_AUTH_GUARD_FORBIDDEN_FINAL as u64
        ),
        AM_ERR_SDK_INVALID_ARGUMENT,
        "单独 2 值必须按无效参数拒绝"
    );
    assert_eq!(
        f.open_desc(AM_SRC_RTSP_URL as u32, &rtsp, 4),
        AM_ERR_SDK_INVALID_ARGUMENT
    );
    let device_rtsp = f.url("/device");
    assert_eq!(
        f.open_desc(
            AM_SRC_DEVICE_REF as u32,
            &device_rtsp,
            AM_AUTH_GUARD_STRICT as u64
        ),
        AM_OK as i32,
        "解析后为 rtsp:// 的 DEVICE_REF 属守卫范围"
    );
    let names = [rtsp.as_ptr(), isapi.as_ptr()];
    let request = am_probe_request_t {
        candidate_count: 2,
        references_utf8: names.as_ptr(),
        auth_guard: 1,
        ..Default::default()
    };
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &request, &mut out) },
        AM_ERR_SDK_INVALID_ARGUMENT,
        "探测候选含非 RTSP 地址且守卫非 0 整次拒绝"
    );
    assert!(out.is_null());
    let rtsp_only = [rtsp.as_ptr()];
    let allowed = am_probe_request_t {
        candidate_count: 1,
        references_utf8: rtsp_only.as_ptr(),
        auth_guard: AM_AUTH_GUARD_STRICT as u64,
        ..Default::default()
    };
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &allowed, &mut out) },
        AM_OK as i32
    );
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
}

#[test]
fn wrong_password_terminal_latches_with_zero_new_connections_and_recovers() {
    let mut f = GuardFixture::new();
    let handle = f.open(
        &f.url("/terminal"),
        AM_AUTH_GUARD_STRICT as u64,
        Some(("cam", "bad")),
    );
    // 注入终态前把 hub 推入长退避：在途连接尝试的失败上报会在锁存后覆盖状态。
    let long_backoff = am_reconnect_policy_t {
        initial_backoff_ms: 60_000,
        max_backoff_ms: 60_000,
        jitter_ms: 0,
        ..Default::default()
    };
    assert_eq!(
        unsafe { api::amc_source_set_reconnect_policy(handle as *mut _, &long_backoff) },
        AM_OK as i32
    );
    let counter = events_of(handle);
    let shared = shared_of(handle);
    wait(|| status_of(handle).state == AM_SRC_RECONNECT_WAIT);
    assert!(auth_guard::report_outcome(
        &shared,
        stamp_now(&shared),
        &provided(),
        IoError::AuthRejected
    ));
    assert!(shared.guard.latched(shared.credential_version()));
    wait(|| has_event(&counter, AM_EVENT_AUTH_REJECTED, "credentialsRejectedFinal"));
    wait(|| has_event(&counter, AM_EVENT_AUTH_WAITING, "credentialsRejectedFinal"));
    assert_eq!(status_of(handle).state, AM_SRC_AUTH_WAITING);
    let (message, code) = detail_message(handle);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FINAL_FAILED);
    assert_eq!(message, c"camera.credentialsRejectedFinal");
    let before = f.connections.load(Ordering::Acquire);
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(
        f.connections.load(Ordering::Acquire),
        before,
        "锁存期内不得有任何新连接到达服务器"
    );
    assert_eq!(status_of(handle).state, AM_SRC_AUTH_WAITING);
    let (user, pass, data) = creds("cam", "fixed");
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass));
    wait(|| !shared.guard.latched(shared.credential_version()));
    wait(|| {
        matches!(
            status_of(handle).state,
            AM_SRC_RECONNECT_WAIT | AM_SRC_CONNECTING
        )
    });
}

#[test]
fn empty_credentials_cancel_and_timeout_never_latch() {
    let mut f = GuardFixture::new();
    let handle = f.open(
        &f.url("/nolatch"),
        AM_AUTH_GUARD_STRICT as u64,
        Some(("cam", "bad")),
    );
    let counter = events_of(handle);
    let shared = shared_of(handle);
    let empty = Secret {
        username: String::new(),
        password: String::new(),
    };
    hold_hub_in_long_backoff(handle);
    wait(|| status_of(handle).state == AM_SRC_RECONNECT_WAIT);
    auth_guard::report_outcome(&shared, stamp_now(&shared), &empty, IoError::AuthRejected);
    assert!(!shared.guard.latched(shared.credential_version()));
    let (message, code) = detail_message(handle);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FAILED);
    assert_eq!(message, c"camera.authFailed");
    wait(|| has_event(&counter, AM_EVENT_AUTH_WAITING, "authenticationRejected"));
    auth_guard::report_outcome(&shared, stamp_now(&shared), &provided(), IoError::Closed);
    assert!(!shared.guard.latched(shared.credential_version()));
    assert_eq!(status_of(handle).state, AM_SRC_RECONNECT_WAIT);
    auth_guard::report_outcome(&shared, stamp_now(&shared), &provided(), IoError::Timeout);
    assert!(!shared.guard.latched(shared.credential_version()));
    assert!(!has_event(&counter, AM_EVENT_AUTH_REJECTED, ""));
}

#[test]
fn concurrent_sources_stay_independent_and_stale_evidence_misses_new_generation() {
    let mut f = GuardFixture::new();
    let a = f.open(
        &f.url("/pair-a"),
        AM_AUTH_GUARD_STRICT as u64,
        Some(("cam", "bad")),
    );
    let b = f.open(
        &f.url("/pair-b"),
        AM_AUTH_GUARD_STRICT as u64,
        Some(("cam", "bad")),
    );
    let (sa, sb) = (shared_of(a), shared_of(b));
    hold_hub_in_long_backoff(a);
    wait(|| status_of(a).state == AM_SRC_RECONNECT_WAIT);
    wait(|| status_of(b).state == AM_SRC_RECONNECT_WAIT);
    auth_guard::report_outcome(&sa, stamp_now(&sa), &provided(), IoError::AuthRejected);
    assert!(sa.guard.latched(sa.credential_version()));
    assert!(!sb.guard.latched(sb.credential_version()));
    let stale = stamp_now(&sa);
    let (user, pass, data) = creds("cam", "fixed");
    assert_eq!(
        unsafe { api::amc_credentials_set(a as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass));
    wait(|| sa.credential_version() != stale.credentials);
    auth_guard::report_outcome(&sa, stale, &provided(), IoError::AuthRejected);
    assert!(
        !sa.guard.latched(sa.credential_version()),
        "旧代迟到证据不得锁住新凭据代"
    );
    // 旧代证据在真实链路被 hub 的 current() 门丢弃，直接注入只验证锁存语义，不断言其后状态。
}

#[test]
fn same_credentials_resubmit_grants_exactly_one_retry_then_relatches() {
    let mut f = GuardFixture::new();
    let handle = f.open(
        &f.url("/resubmit"),
        AM_AUTH_GUARD_STRICT as u64,
        Some(("cam", "bad")),
    );
    let shared = shared_of(handle);
    wait(|| status_of(handle).state == AM_SRC_RECONNECT_WAIT);
    auth_guard::report_outcome(
        &shared,
        stamp_now(&shared),
        &provided(),
        IoError::AuthRejected,
    );
    assert!(shared.guard.latched(shared.credential_version()));
    let (user, pass, data) = creds("cam", "bad");
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass));
    wait(|| !shared.guard.latched(shared.credential_version()));
    wait(|| status_of(handle).state == AM_SRC_RECONNECT_WAIT);
    auth_guard::report_outcome(
        &shared,
        stamp_now(&shared),
        &provided(),
        IoError::AuthRejected,
    );
    assert!(shared.guard.latched(shared.credential_version()));
    let before = f.connections.load(Ordering::Acquire);
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(f.connections.load(Ordering::Acquire), before);
}

#[test]
fn late_stale_failure_report_keeps_resubmitted_credentials() {
    let mut f = GuardFixture::new();
    let handle = f.open(
        &f.url("/late-report"),
        AM_AUTH_GUARD_STRICT as u64,
        Some(("cam", "bad")),
    );
    let shared = shared_of(handle);
    hold_hub_in_long_backoff(handle);
    wait(|| status_of(handle).state == AM_SRC_RECONNECT_WAIT);
    let stale = stamp_now(&shared);
    assert!(auth_guard::report_outcome(
        &shared,
        stale,
        &provided(),
        IoError::AuthRejected
    ));
    let (user, pass, data) = creds("cam", "fixed");
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass));
    wait(|| shared.credential_version() != stale.credentials);
    wait(|| shared.secret().is_ok());
    assert!(shared.secret().is_ok());
    shared.report_auth_waiting(
        AM_FAULT_AUTH as u32,
        c"camera.authenticationRejected",
        Some(stale.credentials),
    );
    assert!(
        shared.secret().is_ok(),
        "迟到的旧代失败上报不得吞掉宿主重提交的新凭据"
    );
    assert_eq!(
        shared.credential_version(),
        stale.credentials + 1,
        "迟到上报不得改变凭据版本"
    );
    assert!(
        !shared.guard.latched(shared.credential_version()),
        "迟到旧代证据不得锁住新凭据代"
    );
    let (user, pass, data) = creds("cam", "fixed2");
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass));
    wait(|| {
        matches!(
            status_of(handle).state,
            AM_SRC_RECONNECT_WAIT | AM_SRC_CONNECTING
        )
    });
}

#[test]
fn forbidden_defaults_to_backoff_and_flag_counts_as_terminal() {
    let mut f = GuardFixture::new();
    let a = f.open(
        &f.url("/f403"),
        AM_AUTH_GUARD_STRICT as u64,
        Some(("cam", "bad")),
    );
    let sa = shared_of(a);
    hold_hub_in_long_backoff(a);
    wait(|| status_of(a).state == AM_SRC_RECONNECT_WAIT);
    assert!(!auth_guard::report_outcome(
        &sa,
        stamp_now(&sa),
        &provided(),
        IoError::AuthForbidden
    ));
    assert!(!sa.guard.latched(sa.credential_version()));
    let (message, code) = detail_message(a);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FAILED);
    assert_eq!(message, c"camera.authForbidden");
    assert_eq!(status_of(a).state, AM_SRC_RECONNECT_WAIT);
    let b = f.open(&f.url("/f403final"), 3, Some(("cam", "bad")));
    let sb = shared_of(b);
    hold_hub_in_long_backoff(b);
    wait(|| status_of(b).state == AM_SRC_RECONNECT_WAIT);
    assert!(auth_guard::report_outcome(
        &sb,
        stamp_now(&sb),
        &provided(),
        IoError::AuthForbidden
    ));
    assert!(sb.guard.latched(sb.credential_version()));
    let (message, code) = detail_message(b);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FINAL_FAILED);
    assert_eq!(message, c"camera.credentialsRejectedFinal");
    assert_eq!(status_of(b).state, AM_SRC_AUTH_WAITING);
}

#[test]
fn probe_intercepts_latched_generation_without_connecting_until_generation_changes() {
    let mut f = GuardFixture::new();
    let handle = f.open(
        &f.url("/probe"),
        AM_AUTH_GUARD_STRICT as u64,
        Some(("cam", "bad")),
    );
    let shared = shared_of(handle);
    let url = f.url("/probe");
    wait(|| status_of(handle).state == AM_SRC_RECONNECT_WAIT);
    auth_guard::report_outcome(
        &shared,
        stamp_now(&shared),
        &provided(),
        IoError::AuthRejected,
    );
    assert!(shared.guard.latched(shared.credential_version()));
    let names = [url.as_ptr()];
    let (rejected_user, rejected_pass, rejected) = creds("cam", "bad");
    let request = am_probe_request_t {
        candidate_count: 1,
        references_utf8: names.as_ptr(),
        creds: &rejected,
        auth_guard: AM_AUTH_GUARD_STRICT as u64,
        ..Default::default()
    };
    let before = f.connections.load(Ordering::Acquire);
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &request, &mut out) },
        AM_OK as i32
    );
    let result = unsafe { (out as *const am_probe_result_t).read() };
    let row = unsafe { result.candidates.read() };
    assert_eq!(
        row.status, AM_PROBE_AUTH_FAILED,
        "锁存期探测直接返回认证失败观察"
    );
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    assert_eq!(
        f.connections.load(Ordering::Acquire),
        before,
        "锁存期探测不得打开连接"
    );
    // 被拒内容之外的新凭据是恢复路径，不得被源锁存误拦。
    let (fresh_user, fresh_pass, fresh) = creds("cam", "fixed");
    let fresh_request = am_probe_request_t {
        candidate_count: 1,
        references_utf8: names.as_ptr(),
        creds: &fresh,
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
    assert_ne!(
        row.status, AM_PROBE_AUTH_FAILED,
        "不同凭据内容的探测不得被锁存误拦"
    );
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    drop((fresh_user, fresh_pass));
    let (user, pass, data) = creds("cam", "fixed");
    assert_eq!(
        unsafe { api::amc_credentials_set(handle as *mut _, &data) },
        AM_OK as i32
    );
    drop((user, pass));
    wait(|| !shared.guard.latched(shared.credential_version()));
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &request, &mut out) },
        AM_OK as i32
    );
    let result = unsafe { (out as *const am_probe_result_t).read() };
    let row = unsafe { result.candidates.read() };
    assert_ne!(row.status, AM_PROBE_AUTH_FAILED, "凭据代变化后拦截解除");
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    // request.creds 借用被拒凭据缓冲直到本次探测，提前释放即悬垂。
    drop((rejected_user, rejected_pass));
}

#[test]
fn probe_terminal_latch_blocks_retries_until_credential_identity_changes() {
    let f = GuardFixture::new();
    let url = f.url("/solo");
    let state = crate::frames::camera_state(f.ctx).unwrap();
    let cache = crate::probe::cache(&state).unwrap();
    let rejected = Secret {
        username: "cam".to_string(),
        password: "bad".to_string(),
    };
    // 打开期终态失败经 probe_with_error+outcome 建立锁存（端到端建立需真机/假相机，
    // 批 3 承载）；此处以与建立步同一张锁存表直接落键，检验拦截侧全部行为。
    cache.latch(url.to_str().unwrap(), cache.identity(&rejected));
    let names = [url.as_ptr()];
    let (user, pass, data) = creds("cam", "bad");
    let request = am_probe_request_t {
        candidate_count: 1,
        references_utf8: names.as_ptr(),
        creds: &data,
        force_refresh: 1,
        auth_guard: AM_AUTH_GUARD_STRICT as u64,
        ..Default::default()
    };
    let before = f.connections.load(Ordering::Acquire);
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &request, &mut out) },
        AM_OK as i32
    );
    let result = unsafe { (out as *const am_probe_result_t).read() };
    let row = unsafe { result.candidates.read() };
    assert_eq!(
        row.status, AM_PROBE_AUTH_FAILED,
        "终态锁存期 force_refresh=1 不得绕过"
    );
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    assert_eq!(
        f.connections.load(Ordering::Acquire),
        before,
        "终态锁存期不得有任何新连接"
    );
    drop((user, pass));
    // 换凭据内容＝新身份键＝再次尝试（恢复路径）。
    let (fresh_user, fresh_pass, fresh) = creds("cam", "fixed");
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
    assert_ne!(
        row.status, AM_PROBE_AUTH_FAILED,
        "凭据身份变化后锁存自然解除"
    );
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    drop((fresh_user, fresh_pass));
    // 换凭据探测是恢复路径，真实运行库下会发生一次连接；基线取其之后，
    // 锁存不变量只约束被拒凭据代的后续探测。
    let after_fresh = f.connections.load(Ordering::Acquire);
    // 同一被拒内容的守卫值 0 请求同样拦截：防锁号按凭据代，不按后续请求的开关。
    let (off_user, off_pass, off) = creds("cam", "bad");
    let off_request = am_probe_request_t {
        candidate_count: 1,
        references_utf8: names.as_ptr(),
        creds: &off,
        force_refresh: 1,
        auth_guard: AM_AUTH_GUARD_OFF as u64,
        ..Default::default()
    };
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &off_request, &mut out) },
        AM_OK as i32
    );
    let result = unsafe { (out as *const am_probe_result_t).read() };
    let row = unsafe { result.candidates.read() };
    assert_eq!(
        row.status, AM_PROBE_AUTH_FAILED,
        "被拒凭据代的探测不因请求守卫关闭而放行"
    );
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    drop((off_user, off_pass));
    assert_eq!(
        f.connections.load(Ordering::Acquire),
        after_fresh,
        "被拒凭据代的探测不得新增连接"
    );
}

#[test]
fn probe_non_terminal_failures_do_not_establish_latch() {
    let f = GuardFixture::new();
    let url = f.url("/neg");
    let names = [url.as_ptr()];
    let (user, pass, data) = creds("cam", "bad");
    let request = am_probe_request_t {
        candidate_count: 1,
        references_utf8: names.as_ptr(),
        creds: &data,
        force_refresh: 1,
        auth_guard: AM_AUTH_GUARD_STRICT as u64,
        ..Default::default()
    };
    // 失败类别随环境变化（无运行库=Unsupported，真实运行库=Unreachable），
    // 不变量是非终态：不得报成认证失败，且不得建立锁存。先释放结果再断言，
    // 断言失败也不得泄漏结果缓冲阻塞上下文关闭。
    let mut out = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_probe_streams(f.ctx as *mut _, &request, &mut out) },
        AM_OK as i32
    );
    let result = unsafe { (out as *const am_probe_result_t).read() };
    let row = unsafe { result.candidates.read() };
    let status = row.status;
    assert_eq!(
        unsafe { crate::probe::amc_probe_result_release(out) },
        AM_OK as i32
    );
    assert_ne!(status, AM_PROBE_AUTH_FAILED, "非终态失败不得报成认证终态");
    drop((user, pass));
    let state = crate::frames::camera_state(f.ctx).unwrap();
    let cache = crate::probe::cache(&state).unwrap();
    let rejected = Secret {
        username: "cam".to_string(),
        password: "bad".to_string(),
    };
    assert!(
        !cache.latched(url.to_str().unwrap(), cache.identity(&rejected)),
        "非终态失败不得建立探测锁存"
    );
}

#[test]
fn guard_off_keeps_closed_mode_readings_for_401_and_403() {
    let mut f = GuardFixture::new();
    let handle = f.open(
        &f.url("/off"),
        AM_AUTH_GUARD_OFF as u64,
        Some(("cam", "bad")),
    );
    let counter = events_of(handle);
    let shared = shared_of(handle);
    hold_hub_in_long_backoff(handle);
    wait(|| status_of(handle).state == AM_SRC_RECONNECT_WAIT);
    assert!(auth_guard::report_outcome(
        &shared,
        stamp_now(&shared),
        &provided(),
        IoError::AuthRejected
    ));
    assert!(!shared.guard.latched(shared.credential_version()));
    let (message, code) = detail_message(handle);
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FAILED);
    assert_eq!(message, c"camera.authFailed");
    assert_eq!(status_of(handle).state, AM_SRC_AUTH_WAITING);
    assert!(matches!(
        shared.secret(),
        Err(AM_ERR_CAMERA_AUTH_FINAL_FAILED)
    ));
    wait(|| has_event(&counter, AM_EVENT_AUTH_WAITING, "authenticationRejected"));
    assert!(!has_event(&counter, AM_EVENT_AUTH_REJECTED, ""));
    assert!(auth_guard::report_outcome(
        &shared,
        stamp_now(&shared),
        &provided(),
        IoError::AuthForbidden
    ));
    assert!(!shared.guard.latched(shared.credential_version()));
    let (message, _) = detail_message(handle);
    assert_eq!(message, c"camera.authFailed");
    assert_eq!(status_of(handle).state, AM_SRC_AUTH_WAITING);
    assert!(!has_event(&counter, AM_EVENT_AUTH_REJECTED, ""));
}
