use super::{api::*, *};
use std::time::{Duration, Instant};

#[test]
fn file_controls_reject_non_file_sources() {
    let mut fixture = Fixture::new();
    let source = fixture.open(std::ptr::null(), std::ptr::null(), 0) as *mut amc_source_t;
    let mut position = 0.0;
    assert_eq!(
        unsafe { amc_source_seek(source, 0.0, 0, &mut position) },
        AM_ERR_SDK_NOT_SUPPORTED
    );
    assert_eq!(
        unsafe { amc_source_get_duration(source, &mut position) },
        AM_ERR_SDK_NOT_SUPPORTED
    );
    assert_eq!(
        unsafe { amc_source_set_rate(source, 1.0) },
        AM_ERR_SDK_NOT_SUPPORTED
    );
    assert_eq!(
        unsafe { amc_source_set_loop(source, 1) },
        AM_ERR_SDK_NOT_SUPPORTED
    );
}

#[test]
#[ignore = "requires AM_RT_FFMPEG_DIR and AM_SDK_SEEK_SAMPLE"]
fn file_seek_modes_rate_and_eof_revival() {
    use std::ffi::CString;
    let directory = CString::new(std::env::var("AM_RT_FFMPEG_DIR").unwrap()).unwrap();
    let sample = CString::new(std::env::var("AM_SDK_SEEK_SAMPLE").unwrap()).unwrap();
    let dirs = [directory.as_ptr()];
    let params = amc_init_params_t {
        abi_version: AM_ABI_VERSION,
        runtime_dirs_utf8: dirs.as_ptr(),
        runtime_dir_count: 1,
        ..Default::default()
    };
    let ctx = crate::open_shared_camera_ctx(&params);
    let desc = am_source_desc_t {
        kind: AM_SRC_FILE as u32,
        url_utf8: sample.as_ptr(),
        ..Default::default()
    };
    let mut source = std::ptr::null_mut();
    assert_eq!(unsafe { amc_source_open(ctx as _, &desc, &mut source) }, 0);
    let sub_desc = am_encoded_sub_desc_t {
        mode: AM_SUB_PULL,
        codec_mask: AM_CODEC_H264,
        ..Default::default()
    };
    let mut sub = std::ptr::null_mut();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let result =
            unsafe { crate::subscriptions::amc_subscribe_encoded(source, &sub_desc, &mut sub) };
        if result == 0 {
            break;
        }
        assert_eq!(result, AM_ERR_CAMERA_PROBE_PENDING);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(50));
    }
    for rate in [0.0, -1.0, f64::NEG_INFINITY, f64::NAN] {
        assert_eq!(
            unsafe { amc_source_set_rate(source, rate) },
            AM_ERR_SDK_INVALID_ARGUMENT
        );
    }
    assert_eq!(unsafe { amc_source_set_rate(source, f64::INFINITY) }, 0);
    let mut position = 0.0;
    for (mode, min, max) in [(0, 1000.0, 1500.0), (1, 1500.0, 2000.1)] {
        assert_eq!(
            unsafe { amc_source_seek(source, 1500.0, mode, &mut position) },
            0
        );
        assert!(
            position >= min && position < max,
            "mode={mode} position={position}"
        );
    }
    assert_eq!(
        unsafe { amc_source_seek(source, 1500.0, 2, &mut position) },
        0
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut first = true;
    loop {
        assert!(Instant::now() < deadline);
        let mut packet = std::ptr::null_mut();
        let result = unsafe { crate::subscriptions::amc_encoded_pull(sub, 100, &mut packet) };
        if result == AM_ERR_CAMERA_STREAM_ENDED {
            break;
        }
        if result == AM_ERR_SDK_DEADLINE_EXCEEDED {
            continue;
        }
        assert_eq!(result, 0);
        if first {
            let p = unsafe { &*packet };
            assert!(
                (p.pts as f64) * (p.time_base_num as f64) * 1000.0 / (p.time_base_den as f64)
                    >= 1500.0
            );
            first = false;
        }
        assert_eq!(
            unsafe { crate::subscriptions::amc_encoded_packet_release(packet) },
            0
        );
    }
    assert!(!first);
    assert_eq!(unsafe { amc_source_seek(source, 0.0, 0, &mut position) }, 0);
    let mut packet = std::ptr::null_mut();
    assert_eq!(
        unsafe { crate::subscriptions::amc_encoded_pull(sub, 2000, &mut packet) },
        0
    );
    assert_eq!(
        unsafe { crate::subscriptions::amc_encoded_packet_release(packet) },
        0
    );
    assert_eq!(unsafe { amc_source_set_loop(source, 1) }, 0);
    assert_eq!(unsafe { amc_source_seek(source, 0.0, 0, &mut position) }, 0);
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut starts = 0;
    while starts < 2 {
        assert!(Instant::now() < deadline, "loop did not replay");
        let mut packet = std::ptr::null_mut();
        let result = unsafe { crate::subscriptions::amc_encoded_pull(sub, 100, &mut packet) };
        if result == AM_ERR_SDK_DEADLINE_EXCEEDED {
            continue;
        }
        assert_eq!(result, 0);
        let p = unsafe { &*packet };
        if (p.pts as f64) * (p.time_base_num as f64) * 1000.0 / (p.time_base_den as f64) < 1.0 {
            starts += 1;
        }
        assert_eq!(
            unsafe { crate::subscriptions::amc_encoded_packet_release(packet) },
            0
        );
    }
    let mut lifecycle = 0;
    assert_eq!(
        unsafe { crate::subscriptions::amc_encoded_unsubscribe(sub, 2000, &mut lifecycle) },
        0
    );
    domain().destroy(sub as usize).unwrap();
    assert_eq!(unsafe { amc_source_close(source, 2000, &mut lifecycle) }, 0);
    domain().destroy(source as usize).unwrap();
    domain().close(ctx, 2000).unwrap();
    domain().destroy(ctx).unwrap();
}

#[test]
fn file_source_rejects_credentials_provider_and_stream_kind() {
    let f = Fixture::new();
    let creds = am_credential_data_t::default();
    let provider = am_credential_provider_t::default();
    let mut desc = am_source_desc_t {
        kind: AM_SRC_FILE as u32,
        url_utf8: c"missing-file-source-test.mp4".as_ptr(),
        ..Default::default()
    };
    let mut out = std::ptr::null_mut();
    desc.creds = &creds;
    assert_eq!(
        unsafe { amc_source_open(f.ctx as _, &desc, &mut out) },
        AM_ERR_SDK_INVALID_ARGUMENT
    );
    desc.creds = std::ptr::null();
    desc.provider = &provider;
    assert_eq!(
        unsafe { amc_source_open(f.ctx as _, &desc, &mut out) },
        AM_ERR_SDK_INVALID_ARGUMENT
    );
    desc.provider = std::ptr::null();
    desc.stream_kind_utf8 = c"main".as_ptr();
    assert_eq!(
        unsafe { amc_source_open(f.ctx as _, &desc, &mut out) },
        AM_ERR_SDK_INVALID_ARGUMENT
    );
}

#[test]
fn file_source_missing_path_reports_details_with_null_and_empty_stream() {
    let f = Fixture::new();
    let mut desc = am_source_desc_t {
        kind: AM_SRC_FILE as u32,
        url_utf8: c"missing-file-source-test.mp4".as_ptr(),
        ..Default::default()
    };
    for stream in [std::ptr::null(), c"".as_ptr()] {
        desc.stream_kind_utf8 = stream;
        let mut out = std::ptr::null_mut();
        assert_eq!(
            unsafe { amc_source_open(f.ctx as _, &desc, &mut out) },
            AM_ERR_CAMERA_URL_INVALID
        );
        let mut error = am_error_info_t::default();
        assert_eq!(
            unsafe { crate::amc_get_last_error(f.ctx as _, &mut error) },
            0
        );
        let message = unsafe { CStr::from_ptr(error.message_utf8) }.to_string_lossy();
        assert!(
            message.contains("path=") && message.contains("reason="),
            "{message}"
        );
        assert!(out.is_null());
    }
}

#[test]
fn encrypted_source_urls_are_rejected_as_url_invalid() {
    let f = Fixture::new();
    let cases = [
        (
            AM_SRC_RTSP_URL as u32,
            c"rtsps://127.0.0.1:322/live".as_ptr(),
        ),
        (
            AM_SRC_MJPEG_URL as u32,
            c"https://127.0.0.1:1/mjpeg".as_ptr(),
        ),
        (
            AM_SRC_ISAPI_URL as u32,
            c"https://127.0.0.1:1/ISAPI/x".as_ptr(),
        ),
    ];
    for (kind, url) in cases {
        let desc = am_source_desc_t {
            kind,
            url_utf8: url,
            ..Default::default()
        };
        let mut out = std::ptr::null_mut();
        assert_eq!(
            unsafe { amc_source_open(f.ctx as _, &desc, &mut out) },
            AM_ERR_CAMERA_URL_INVALID,
            "{}",
            unsafe { CStr::from_ptr(url) }.to_string_lossy()
        );
        assert!(out.is_null());
        let mut error = am_error_info_t::default();
        assert_eq!(
            unsafe { crate::amc_get_last_error(f.ctx as _, &mut error) },
            0
        );
        let message = unsafe { CStr::from_ptr(error.message_utf8) }.to_string_lossy();
        assert!(
            !message.to_lowercase().contains("tls") && !message.contains("加密"),
            "{message}"
        );
    }
}

#[test]
#[ignore = "显式设置 AM_RT_FFMPEG_DIR 和 AM_SDK_FILE_SOURCE_SAMPLE（合成 MP4 文件）"]
fn file_source_pull_drains_after_eof() {
    use std::ffi::CString;
    let directory = CString::new(std::env::var("AM_RT_FFMPEG_DIR").unwrap()).unwrap();
    let sample = CString::new(std::env::var("AM_SDK_FILE_SOURCE_SAMPLE").unwrap()).unwrap();
    let dirs = [directory.as_ptr()];
    let params = amc_init_params_t {
        abi_version: AM_ABI_VERSION,
        runtime_dirs_utf8: dirs.as_ptr(),
        runtime_dir_count: 1,
        ..Default::default()
    };
    let ctx = crate::open_shared_camera_ctx(&params);
    let desc = am_source_desc_t {
        kind: AM_SRC_FILE as u32,
        url_utf8: sample.as_ptr(),
        ..Default::default()
    };
    let mut source = std::ptr::null_mut();
    assert_eq!(unsafe { amc_source_open(ctx as _, &desc, &mut source) }, 0);
    let sub_desc = am_encoded_sub_desc_t {
        mode: AM_SUB_PULL,
        codec_mask: AM_CODEC_H264,
        ..Default::default()
    };
    let mut sub = std::ptr::null_mut();
    // FILE 源与流源同序：订阅驱动启动 demux，codec 探测完成前订阅返回 PROBE_PENDING，
    // 短退避重试（对齐流源真机测试的时序处理）。
    let subscribe_deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let result =
            unsafe { crate::subscriptions::amc_subscribe_encoded(source, &sub_desc, &mut sub) };
        if result == 0 {
            break;
        }
        assert_eq!(
            result, AM_ERR_CAMERA_PROBE_PENDING,
            "unexpected subscribe error"
        );
        assert!(
            Instant::now() < subscribe_deadline,
            "codec probe did not settle"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut count = 0;
    loop {
        assert!(Instant::now() < deadline, "FILE source did not reach EOF");
        let mut packet = std::ptr::null_mut();
        let result = unsafe { crate::subscriptions::amc_encoded_pull(sub, 100, &mut packet) };
        if result == AM_ERR_CAMERA_STREAM_ENDED {
            break;
        }
        if result == AM_ERR_SDK_DEADLINE_EXCEEDED {
            continue;
        }
        assert_eq!(result, 0);
        count += 1;
        assert_eq!(
            unsafe { crate::subscriptions::amc_encoded_packet_release(packet) },
            0
        );
    }
    assert!(count > 0);
    assert_eq!(status_of(source as usize).state, AM_SRC_EOF);
    let mut lifecycle = 0;
    assert_eq!(
        unsafe { crate::subscriptions::amc_encoded_unsubscribe(sub, 2000, &mut lifecycle) },
        0
    );
    domain().destroy(sub as usize).unwrap();
    assert_eq!(unsafe { amc_source_close(source, 2000, &mut lifecycle) }, 0);
    assert_eq!(lifecycle, AM_LIFECYCLE_CLOSED as u32);
    domain().destroy(source as usize).unwrap();
    domain().close(ctx, 2000).unwrap();
    domain().destroy(ctx).unwrap();
}

#[test]
fn source_decode_policy_is_shared_frozen_on_push_subscription_and_closed_report_is_idle() {
    let mut f = Fixture::new();
    let desc = am_source_desc_t {
        kind: AM_SRC_RTSP_URL as u32,
        url_utf8: c"rtsp://127.0.0.1:9/isolated".as_ptr(),
        reuse: 1,
        ..Default::default()
    };
    let mut first = std::ptr::null_mut();
    assert_eq!(unsafe { amc_source_open(f.ctx as _, &desc, &mut first) }, 0);
    f.sources.push(first as usize);
    let set = hardware::amc_source_set_decode_policy;
    assert_eq!(unsafe { set(first, AM_DHW_SOFTWARE_ONLY as u32) }, 0);
    let mut second = std::ptr::null_mut();
    assert_eq!(
        unsafe { amc_source_open(f.ctx as _, &desc, &mut second) },
        0
    );
    f.sources.push(second as usize);
    assert_eq!(
        unsafe { set(first, AM_DHW_PREFER_HW as u32) },
        AM_ERR_CAMERA_MODE_CONFLICT
    );
    assert_eq!(unsafe { set(second, AM_DHW_SOFTWARE_ONLY as u32) }, 0);
    let mut lifecycle = 0;
    assert_eq!(unsafe { amc_source_close(second, 100, &mut lifecycle) }, 0);
    assert_eq!(unsafe { set(first, AM_DHW_PREFER_HW as u32) }, 0);
    let subscription = am_frame_sub_desc_t {
        pixel_format: AM_PF_RGBA8 as u32,
        mode: AM_SUB_PUSH,
        ..Default::default()
    };
    let mut sub = std::ptr::null_mut();
    assert_eq!(
        unsafe { crate::subscriptions::amc_subscribe_frames(first, &subscription, &mut sub) },
        0
    );
    assert_eq!(
        unsafe { set(first, AM_DHW_SOFTWARE_ONLY as u32) },
        AM_ERR_CAMERA_MODE_CONFLICT,
        "尚无回调的push订阅也必须冻结策略"
    );
    let report: serde_json::Value =
        serde_json::from_slice(&hardware::report(first as usize).unwrap()).unwrap();
    assert_eq!(report["policy_locked"], true);
    assert_eq!(report["actual_backend"], serde_json::Value::Null);
    let closed: serde_json::Value =
        serde_json::from_slice(&hardware::report(second as usize).unwrap()).unwrap();
    assert_eq!(closed["state"], "closed");
    assert_eq!(closed["selection"], serde_json::Value::Null);
    assert_eq!(closed["decoder_active"], false);
    assert_eq!(
        unsafe { crate::subscriptions::amc_frame_unsubscribe(sub, 100, &mut lifecycle) },
        0
    );
    domain().destroy(sub as usize).unwrap();
    assert_eq!(
        unsafe { set(first, AM_DHW_SOFTWARE_ONLY as u32) },
        AM_ERR_CAMERA_MODE_CONFLICT,
        "撤销订阅后不隐式解锁"
    );
    let isapi = f.open(std::ptr::null(), std::ptr::null(), 0);
    assert_eq!(
        unsafe { set(isapi as _, AM_DHW_PREFER_HW as u32) },
        AM_ERR_CAMERA_MODE_CONFLICT
    );
    get(first as usize)
        .unwrap()
        .data::<Source>()
        .unwrap()
        .request_close();
    let closing: serde_json::Value =
        serde_json::from_slice(&hardware::report(first as usize).unwrap()).unwrap();
    assert_eq!(closing["state"], "closing", "排空前不能报告closed");
    assert_eq!(closing["decoder_active"], false);
    let _callback = am_sdk_support::callbacks::Scope::enter();
    assert_eq!(
        unsafe { set(first, AM_DHW_PREFER_HW as u32) },
        AM_ERR_SDK_CALLBACK_CONTRACT_VIOLATION
    );
}

pub(super) struct Fixture {
    ctx: usize,
    sources: Vec<usize>,
}
impl Fixture {
    pub(super) fn new() -> Self {
        let params = amc_init_params_t {
            abi_version: AM_ABI_VERSION,
            ..Default::default()
        };
        let ctx = crate::open_shared_camera_ctx(&params);
        Self {
            ctx,
            sources: Vec::new(),
        }
    }
    pub(super) fn open(
        &mut self,
        creds: *const am_credential_data_t,
        provider: *const am_credential_provider_t,
        reuse: u32,
    ) -> usize {
        let desc = am_source_desc_t {
            kind: AM_SRC_ISAPI_URL as u32,
            url_utf8: c"http://127.0.0.1:9/ISAPI/Streaming/channels/101/picture".as_ptr(),
            creds,
            provider,
            reuse,
            ..Default::default()
        };
        let mut out = std::ptr::null_mut();
        assert_eq!(
            unsafe { amc_source_open(self.ctx as *mut _, &desc, &mut out) },
            AM_OK as i32
        );
        self.sources.push(out as usize);
        out as usize
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for source in self.sources.drain(..) {
            domain().close(source, 2000).unwrap();
            domain().destroy(source).unwrap();
        }
        domain().close(self.ctx, 2000).unwrap();
        domain().destroy(self.ctx).unwrap();
    }
}
pub(super) fn status_of(source: usize) -> am_source_status_t {
    let mut out = am_source_status_t::default();
    assert_eq!(
        unsafe { amc_source_get_status(source as *mut _, &mut out) },
        AM_OK as i32
    );
    out
}
pub(super) fn wait(mut check: impl FnMut() -> bool) {
    // 等待条件多依赖后台打开失败轮：单轮合法延迟可达运行库中断上限（5 秒）＋退避。
    let until = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn source_waiting_reuse_rotation_and_close_keep_consumers_independent() {
    let mut f = Fixture::new();
    let a = f.open(std::ptr::null(), std::ptr::null(), 1);
    assert_eq!(status_of(a).state, AM_SRC_WAITING_CREDENTIALS);
    let b = f.open(std::ptr::null(), std::ptr::null(), 1);
    assert_eq!(status_of(a).source_id, status_of(b).source_id);
    let creds = am_credential_data_t {
        username_utf8: c"test".as_ptr(),
        password_utf8: c"only-isolated-test".as_ptr(),
        ..Default::default()
    };
    assert_eq!(
        unsafe { amc_credentials_set(a as *mut _, &creds) },
        AM_OK as i32
    );
    assert_eq!(status_of(b).generation, 2);
    let c = f.open(std::ptr::null(), std::ptr::null(), 1);
    assert_ne!(status_of(c).source_id, status_of(b).source_id);
    let d = f.open(&creds, std::ptr::null(), 1);
    assert_eq!(status_of(d).source_id, status_of(b).source_id);
    let mut lifecycle = 99;
    assert_eq!(
        unsafe { amc_source_close(a as *mut _, 0, &mut lifecycle) },
        AM_OK as i32
    );
    assert_eq!(lifecycle, AM_LIFECYCLE_CLOSED as u32);
    assert_eq!(status_of(a).state, AM_SRC_CLOSED);
    assert_eq!(status_of(b).state, AM_SRC_CONNECTING);
    let invalid = am_reconnect_policy_t {
        initial_backoff_ms: 1,
        max_backoff_ms: 60001,
        ..Default::default()
    };
    assert_eq!(
        unsafe { amc_source_set_reconnect_policy(b as *mut _, &invalid) },
        AM_ERR_SDK_LIMIT_OUT_OF_RANGE
    );
}

#[test]
fn request_failure_is_handle_scoped_while_source_failure_broadcast_skips_closed_aliases() {
    let mut f = Fixture::new();
    let first = f.open(std::ptr::null(), std::ptr::null(), 1);
    let second = f.open(std::ptr::null(), std::ptr::null(), 1);
    assert_eq!(status_of(first).source_id, status_of(second).source_id);
    let shared = get(first).unwrap().data::<Source>().unwrap().shared.clone();
    let first_key = get(first)
        .unwrap()
        .data::<Source>()
        .unwrap()
        .key
        .load(Ordering::Acquire);
    let request_detail = am_sdk_support::diagnostics::Detail {
        message: c"camera.badImageData",
        source: c"camera.isapi",
        fault_class: AM_FAULT_DECODE as u32,
    };
    shared.record_handle_failure(first_key, AM_ERR_CAMERA_CODEC_UNSUPPORTED, request_detail);
    let first_error = am_sdk_support::diagnostics::snapshot(domain(), first).unwrap();
    let second_error = am_sdk_support::diagnostics::snapshot(domain(), second).unwrap();
    assert_eq!(first_error.0, AM_ERR_CAMERA_CODEC_UNSUPPORTED);
    assert_eq!(first_error.1.unwrap().fault_class, AM_FAULT_DECODE as u32);
    assert_eq!(second_error.0, AM_OK as i32);
    assert!(
        second_error.1.is_none(),
        "request error leaked to shared alias"
    );

    let source_detail = am_sdk_support::diagnostics::Detail {
        message: c"camera.captureFailed",
        source: c"camera.isapi",
        fault_class: AM_FAULT_NETWORK as u32,
    };
    shared.record_failure(AM_ERR_CAMERA_UNREACHABLE, source_detail);
    for key in [first, second] {
        let error = am_sdk_support::diagnostics::snapshot(domain(), key).unwrap();
        assert_eq!(error.0, AM_ERR_CAMERA_UNREACHABLE);
        assert_eq!(error.1.unwrap().fault_class, AM_FAULT_NETWORK as u32);
    }

    let mut lifecycle = 0;
    assert_eq!(
        unsafe { amc_source_close(second as *mut _, 200, &mut lifecycle) },
        AM_OK as i32
    );
    assert_eq!(status_of(second).state, AM_SRC_CLOSED);
    let closed_error = am_sdk_support::diagnostics::snapshot(domain(), second).unwrap();
    shared.record_failure(
        AM_ERR_CAMERA_AUTH_FAILED,
        am_sdk_support::diagnostics::Detail {
            message: c"camera.authFailed",
            source: c"camera.isapi",
            fault_class: AM_FAULT_AUTH as u32,
        },
    );
    assert_eq!(
        am_sdk_support::diagnostics::snapshot(domain(), first)
            .unwrap()
            .0,
        AM_ERR_CAMERA_AUTH_FAILED
    );
    assert_eq!(
        am_sdk_support::diagnostics::snapshot(domain(), second)
            .unwrap()
            .0,
        closed_error.0,
        "source failure must not rewrite a closed alias"
    );
    domain().destroy(second).unwrap();
    f.sources.retain(|key| *key != second);
}

struct ProviderGate {
    entered: AtomicBool,
    release: AtomicBool,
    dropped: AtomicUsize,
}
unsafe extern "C" fn fetch(
    user: *mut c_void,
    known: u32,
    out: *mut am_credential_data_t,
    version: *mut u32,
) -> i32 {
    let gate = unsafe { &*(user as *const ProviderGate) };
    gate.entered.store(true, Ordering::Release);
    while !gate.release.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1));
    }
    unsafe {
        out.write(am_credential_data_t {
            username_utf8: c"test".as_ptr(),
            password_utf8: c"test".as_ptr(),
            ..Default::default()
        });
        version.write(known + 1);
    }
    AM_OK as i32
}
unsafe extern "C" fn dropped(user: *mut c_void) {
    unsafe { &*(user as *const ProviderGate) }
        .dropped
        .fetch_add(1, Ordering::AcqRel);
}
#[test]
fn provider_timeout_does_not_spawn_replacements_or_outlive_close_barrier() {
    let mut f = Fixture::new();
    let gate = Box::new(ProviderGate {
        entered: AtomicBool::new(false),
        release: AtomicBool::new(false),
        dropped: AtomicUsize::new(0),
    });
    let provider = am_credential_provider_t {
        fetch: Some(fetch),
        on_drop: Some(dropped),
        user_data: (&*gate as *const ProviderGate).cast_mut().cast(),
        fetch_timeout_ms: 5,
        ..Default::default()
    };
    let source = f.open(std::ptr::null(), &provider, 0);
    wait(|| gate.entered.load(Ordering::Acquire));
    std::thread::sleep(Duration::from_millis(10));
    assert_eq!(status_of(source).state, AM_SRC_AUTH_WAITING);
    assert_eq!(
        get(source)
            .unwrap()
            .data::<Source>()
            .unwrap()
            .shared
            .state_code
            .load(Ordering::Acquire),
        AM_SRC_CONNECTING as u32
    );
    assert_eq!(gate.dropped.load(Ordering::Acquire), 0);
    let mut lifecycle = 99;
    assert_eq!(
        unsafe { amc_source_close(source as *mut _, 0, &mut lifecycle) },
        AM_OK as i32
    );
    assert_eq!(lifecycle, AM_LIFECYCLE_CLOSING as u32);
    gate.release.store(true, Ordering::Release);
    wait(|| domain().state(source).unwrap() == AM_LIFECYCLE_CLOSED as u32);
    assert_eq!(gate.dropped.load(Ordering::Acquire), 1);
}

#[test]
fn shared_claim_never_resurrects_last_closed_owner() {
    let credentials = Credentials::default();
    let owners = AtomicUsize::new(1);
    let stop = AtomicBool::new(false);
    assert!(credentials.claim(None, None, &owners, &stop));
    assert_eq!(owners.load(Ordering::Acquire), 2);
    owners.store(0, Ordering::Release);
    assert!(!credentials.claim(None, None, &owners, &stop));
    assert_eq!(owners.load(Ordering::Acquire), 0);
}

#[test]
fn final_auth_rejection_invalidates_static_credentials_until_explicit_update() {
    let mut f = Fixture::new();
    let creds = am_credential_data_t {
        username_utf8: c"test".as_ptr(),
        password_utf8: c"test".as_ptr(),
        ..Default::default()
    };
    let source = f.open(&creds, std::ptr::null(), 0);
    let entry = get(source).unwrap();
    let shared = &entry.data::<Source>().unwrap().shared;
    assert!(shared.secret().is_ok());
    shared.report(
        AM_SRC_AUTH_WAITING as u32,
        AM_FAULT_AUTH as u32,
        c"camera.authenticationRejected",
    );
    assert!(matches!(
        shared.secret(),
        Err(AM_ERR_CAMERA_AUTH_FINAL_FAILED)
    ));
    assert_eq!(shared.generation.load(Ordering::Acquire), 2);
    assert_eq!(status_of(source).state, AM_SRC_AUTH_WAITING);
    drop(entry);
    assert_eq!(
        unsafe { amc_credentials_set(source as *mut _, &creds) },
        AM_OK as i32
    );
    assert!(get(source)
        .unwrap()
        .data::<Source>()
        .unwrap()
        .shared
        .secret()
        .is_ok());
}

struct EventGate {
    entered: AtomicBool,
    release: AtomicBool,
    calls: AtomicUsize,
    reentry: AtomicI64,
}
unsafe extern "C" fn event(
    src: *mut amc_source_t,
    _: i32,
    _: *const am_event_detail_t,
    user: *mut c_void,
) {
    let gate = unsafe { &*(user as *const EventGate) };
    gate.calls.fetch_add(1, Ordering::AcqRel);
    let mut state = 0;
    gate.reentry.store(
        unsafe { amc_source_close(src, 0, &mut state) } as i64,
        Ordering::Release,
    );
    let mut snapshot = am_source_status_t::default();
    assert_eq!(
        unsafe { amc_source_get_status(src, &mut snapshot) },
        AM_OK as i32
    );
    gate.entered.store(true, Ordering::Release);
    while !gate.release.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn source_event_unregister_waits_for_callback_and_rejects_blocking_reentry() {
    let mut f = Fixture::new();
    let source = f.open(std::ptr::null(), std::ptr::null(), 0);
    let gate = Arc::new(EventGate {
        entered: AtomicBool::new(false),
        release: AtomicBool::new(false),
        calls: AtomicUsize::new(0),
        reentry: AtomicI64::new(0),
    });
    assert_eq!(
        unsafe {
            amc_source_set_event_callback(
                source as *mut _,
                Some(event),
                Arc::as_ptr(&gate).cast_mut().cast(),
            )
        },
        AM_OK as i32
    );
    let entry = get(source).unwrap();
    entry.data::<Source>().unwrap().shared.event(
        AM_EVENT_STATE_CHANGED,
        AM_EVENT_SCOPE_SOURCE,
        0,
        AM_FAULT_NONE as u32,
        c"camera.test",
    );
    drop(entry);
    wait(|| gate.entered.load(Ordering::Acquire));
    assert_eq!(
        gate.reentry.load(Ordering::Acquire),
        AM_ERR_SDK_CALLBACK_CONTRACT_VIOLATION as i64
    );
    let completed = Arc::new(AtomicBool::new(false));
    let completed_worker = completed.clone();
    let unregister = std::thread::spawn(move || {
        assert_eq!(
            unsafe { amc_source_set_event_callback(source as *mut _, None, std::ptr::null_mut()) },
            AM_OK as i32
        );
        completed_worker.store(true, Ordering::Release);
    });
    std::thread::sleep(Duration::from_millis(10));
    assert!(!completed.load(Ordering::Acquire));
    gate.release.store(true, Ordering::Release);
    unregister.join().unwrap();
    assert!(completed.load(Ordering::Acquire));
    assert_eq!(gate.calls.load(Ordering::Acquire), 1);
}

#[test]
fn reused_source_registry_reclaims_dead_aliases_without_events() {
    let mut f = Fixture::new();
    let anchor = f.open(std::ptr::null(), std::ptr::null(), 1);
    let shared = get(anchor)
        .unwrap()
        .data::<Source>()
        .unwrap()
        .shared
        .clone();
    let mut peak = 0;
    for _ in 0..256 {
        let alias = f.open(std::ptr::null(), std::ptr::null(), 1);
        assert_eq!(status_of(alias).source_id, shared.source_id);
        peak = peak.max(shared.sources.lock().unwrap().len());
        assert_eq!(f.sources.pop(), Some(alias));
        domain().close(alias, 100).unwrap();
        domain().destroy(alias).unwrap();
    }
    eprintln!("alias_registry_peak={peak}; cycles=256");
    assert_eq!(peak, 2, "无事件的共享源不能累积已销毁句柄的Weak和Arc分配体");
    assert_eq!(status_of(anchor).state, AM_SRC_WAITING_CREDENTIALS);
}

#[test]
fn alias_storage_is_charged_and_failed_growth_keeps_owner_and_registry() {
    use am_sdk_support::context::Context;
    let mut f = Fixture::new();
    let anchor = f.open(std::ptr::null(), std::ptr::null(), 1);
    let entry = get(anchor).unwrap();
    let shared = entry.data::<Source>().unwrap().shared.clone();
    drop(entry);
    let unit = size_of::<(usize, Weak<Source>)>();
    let camera = &shared.state;
    let initial = camera.control_usage_snapshot().unwrap();
    assert_eq!(initial, (0, unit), "源别名底层槽必须持续计控制字节");
    let context = camera.ctx.data::<Context>().unwrap();
    context.queues.lock().unwrap()[AM_Q_CONTROL as usize].max_bytes = (3 * unit - 1) as u64;
    let desc = am_source_desc_t {
        kind: AM_SRC_ISAPI_URL as u32,
        url_utf8: c"http://127.0.0.1:9/ISAPI/Streaming/channels/101/picture".as_ptr(),
        reuse: 1,
        ..Default::default()
    };
    let before = shared.owners.load(Ordering::Acquire);
    let mut out = std::ptr::dangling_mut();
    let result = unsafe { amc_source_open(f.ctx as _, &desc, &mut out) };
    if !out.is_null() {
        domain().close(out as usize, 100).unwrap();
        domain().destroy(out as usize).unwrap();
    }
    assert_eq!(result, AM_ERR_SDK_RESOURCE_EXHAUSTED);
    assert!(out.is_null());
    assert_eq!(shared.owners.load(Ordering::Acquire), before);
    assert_eq!(shared.sources.lock().unwrap().len(), 1);
    assert_eq!(camera.control_usage_snapshot().unwrap(), initial);
    context.queues.lock().unwrap()[AM_Q_CONTROL as usize].max_bytes = (3 * unit) as u64;
    let alias = f.open(std::ptr::null(), std::ptr::null(), 1);
    assert_eq!(status_of(alias).source_id, shared.source_id);
    assert_eq!(camera.control_usage_snapshot().unwrap(), (0, 2 * unit));
    assert_eq!(context.buffers.load(Ordering::Acquire), 0);
    let mut lifecycle = 0;
    assert_eq!(
        unsafe { amc_source_close(alias as _, 100, &mut lifecycle) },
        0
    );
    assert_eq!(camera.control_usage_snapshot().unwrap(), (0, 2 * unit));
    assert_eq!(shared.owners.load(Ordering::Acquire), 1);
    eprintln!(
        "alias_slot_bytes={unit}; initial={}; growth_overlap={}; retained={}",
        unit,
        3 * unit,
        2 * unit
    );
}

#[test]
fn domain_source_registry_has_fixed_retained_capacity_and_refuses_before_publication() {
    let maximum = SDK_MAX_REGISTERED_HANDLES as usize;
    let owner = Arc::new(42usize);
    let mut rows = Vec::new();
    reserve_registry(&mut rows).unwrap();
    let capacity = rows.capacity();
    for _ in 0..maximum {
        reserve_registry(&mut rows).unwrap();
        rows.push(Arc::downgrade(&owner));
    }
    assert_eq!(
        reserve_registry(&mut rows),
        Err(AM_ERR_SDK_RESOURCE_EXHAUSTED)
    );
    assert_eq!(rows.len(), maximum);
    assert_eq!(rows.capacity(), capacity);
    drop(owner);
    rows.retain(|source| source.strong_count() > 0);
    assert_eq!(rows.len(), 0);
    reserve_registry(&mut rows).unwrap();
    assert_eq!(rows.capacity(), maximum);
    eprintln!(
        "source_global_index_slots={maximum}; source_global_index_bytes={}",
        capacity * size_of::<Weak<usize>>()
    );
}
