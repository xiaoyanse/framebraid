//! 假相机冒烟用例（受管认证守卫批 3a 第一段）：接真实解码档运行库
//! （AM_RT_FFMPEG_DIR）按项目惯例 ignore 显式执行，不静默跳过；
//! 单元用例在 fake_rtsp.rs / fake_rtsp_stream.rs 内，不依赖运行库。

use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use super::fake_rtsp::{FakeRtspCamera, Script, DEFAULT_PASSWORD, DEFAULT_USERNAME};
use super::fake_rtsp_stream::SampleSource;
use super::h264::session::{DenyReason, H264Hub, H264Message, GOP_CACHE_MAX_BYTES};
use super::rtsp::{decode_first_frame, open_input, OpenCategory, FIRST_FRAME_BUDGET};
use super::testkit::wait_until;

fn sample_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/media/testdata/probe_source.mp4")
}

fn sample_available() -> bool {
    sample_path().is_file()
}

fn sample_source() -> SampleSource {
    SampleSource::load(&sample_path(), 40).expect("样本应可解封装为合成流源")
}

fn counts_of(camera: &FakeRtspCamera) -> std::sync::Arc<super::fake_rtsp::ServerCounts> {
    camera.counts()
}

fn print_readings(camera: &FakeRtspCamera, label: &str) {
    let counts = camera.counts();
    eprintln!(
        "[auth-guard] {label} 计数: requests={} credentialed_total={} options={} describe={} setup={} play={} teardown={} other={} 401={} 403={} connections={} aus_sent={}",
        counts.requests.load(Ordering::Relaxed),
        counts.credentialed_total.load(Ordering::Relaxed),
        counts.credentialed_options.load(Ordering::Relaxed),
        counts.credentialed_describe.load(Ordering::Relaxed),
        counts.credentialed_setup.load(Ordering::Relaxed),
        counts.credentialed_play.load(Ordering::Relaxed),
        counts.credentialed_teardown.load(Ordering::Relaxed),
        counts.credentialed_other.load(Ordering::Relaxed),
        counts.responses_401.load(Ordering::Relaxed),
        counts.responses_403.load(Ordering::Relaxed),
        counts.connections.load(Ordering::Relaxed),
        counts.access_units_sent.load(Ordering::Relaxed),
    );
    eprintln!(
        "[auth-guard] {label} 应答流水:\n{}",
        camera.log_snapshot().join("\n")
    );
}

/// 正向：正确凭据挑战→认证成功→解出首帧；各命令带凭据计数=1。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_happy_path_digest_auth_then_decodes_first_frame() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera = FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let frame = decode_first_frame(&camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD))
        .expect("正确凭据应打开并解出首帧");
    assert_eq!((frame.width, frame.height), (640, 360));
    assert!(frame.data.iter().any(|&byte| byte != 0), "首帧像素不应全黑");
    let counts = counts_of(&camera);
    assert_eq!(counts.credentialed_options.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_describe.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_setup.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_play.load(Ordering::Relaxed), 1);
    assert!(
        wait_until(Duration::from_secs(2), || counts
            .credentialed_teardown
            .load(Ordering::Relaxed)
            >= 1),
        "关闭路径应发出带凭据 TEARDOWN"
    );
    print_readings(&camera, "正向");
    camera.stop();
}

/// 错误密码：401 重试一次后打开失败，类别 AuthRejected；
/// 单轮打开带凭据发送总数=1（OPTIONS 挑战重试一次，DESCRIBE 不可达）——4.4 等强度钉数。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_wrong_password_rejected_single_credentialed_round() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera = FakeRtspCamera::start(Script::HappyPath, sample_source()).expect("假相机应可启动");
    let error = match open_input(
        &camera.url(DEFAULT_USERNAME, "definitely-wrong-password"),
        std::ptr::null(),
    ) {
        Ok(_) => panic!("错误密码必须打开失败"),
        Err(error) => error,
    };
    assert_eq!(error.category(), OpenCategory::AuthRejected);
    let counts = counts_of(&camera);
    assert_eq!(counts.credentialed_total.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_options.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_describe.load(Ordering::Relaxed), 0);
    assert_eq!(counts.credentialed_setup.load(Ordering::Relaxed), 0);
    print_readings(&camera, "错误密码");
    camera.stop();
}

/// stale nonce 流：DESCRIBE 首个带凭据请求吃 401+stale，重试后放行出帧（自愈路径不误伤）。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_stale_nonce_recovers_and_streams() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera = FakeRtspCamera::start(Script::StaleOnce, sample_source()).expect("假相机应可启动");
    let frame = decode_first_frame(&camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD))
        .expect("stale 自愈路径应出帧");
    assert_eq!((frame.width, frame.height), (640, 360));
    let counts = counts_of(&camera);
    assert_eq!(counts.credentialed_options.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_describe.load(Ordering::Relaxed), 2);
    assert_eq!(counts.credentialed_setup.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_play.load(Ordering::Relaxed), 1);
    assert!(
        counts.responses_401.load(Ordering::Relaxed) >= 1,
        "stale 401 应至少出现一次"
    );
    print_readings(&camera, "stale自愈");
    camera.stop();
}

/// 连续 stale 直到耗尽：attempts<2 下同码浮出，类别 AuthRejected；
/// 单轮带凭据发送总数=1（stale 重试耗尽只发生在 OPTIONS 第二发）。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_stale_always_exhausted_rejected() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera =
        FakeRtspCamera::start(Script::StaleAlways, sample_source()).expect("假相机应可启动");
    let error = match open_input(
        &camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD),
        std::ptr::null(),
    ) {
        Ok(_) => panic!("连续 stale 耗尽应打开失败"),
        Err(error) => error,
    };
    assert_eq!(error.category(), OpenCategory::AuthRejected);
    let counts = counts_of(&camera);
    assert_eq!(counts.credentialed_total.load(Ordering::Relaxed), 1);
    assert_eq!(counts.credentialed_options.load(Ordering::Relaxed), 1);
    print_readings(&camera, "stale耗尽");
    camera.stop();
}

/// 仅 NTLM 挑战（未支持方案）：凭据从未发送，零带凭据请求。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_ntlm_only_rejected_without_sending_credentials() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera = FakeRtspCamera::start(Script::NtlmOnly, sample_source()).expect("假相机应可启动");
    let error = match open_input(
        &camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD),
        std::ptr::null(),
    ) {
        Ok(_) => panic!("仅 NTLM 挑战应打开失败"),
        Err(error) => error,
    };
    assert_eq!(error.category(), OpenCategory::AuthRejected);
    let counts = counts_of(&camera);
    assert_eq!(counts.credentialed_total.load(Ordering::Relaxed), 0);
    assert!(counts.requests.load(Ordering::Relaxed) >= 1);
    assert!(counts.responses_401.load(Ordering::Relaxed) >= 1);
    print_readings(&camera, "仅NTLM");
    camera.stop();
}

/// 403：类别 AuthForbidden，凭据未参与（首请求即拒）。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_forbidden_rejected_as_forbidden_category() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera = FakeRtspCamera::start(Script::Forbidden, sample_source()).expect("假相机应可启动");
    let error = match open_input(
        &camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD),
        std::ptr::null(),
    ) {
        Ok(_) => panic!("403 应打开失败"),
        Err(error) => error,
    };
    assert_eq!(error.category(), OpenCategory::AuthForbidden);
    let counts = counts_of(&camera);
    assert_eq!(counts.credentialed_total.load(Ordering::Relaxed), 0);
    assert!(counts.responses_403.load(Ordering::Relaxed) >= 1);
    print_readings(&camera, "403");
    camera.stop();
}

/// 发送请求后提前断连：非认证类别（网络/超时/其他，实测值随读数钉入验证记录）。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_early_disconnect_maps_to_non_auth_category() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera = FakeRtspCamera::start(Script::DisconnectOnFirstRequest, sample_source())
        .expect("假相机应可启动");
    let error = match open_input(
        &camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD),
        std::ptr::null(),
    ) {
        Ok(_) => panic!("提前断连应打开失败"),
        Err(error) => error,
    };
    let category = error.category();
    eprintln!("[auth-guard] 提前断连 实测类别: {category:?} 文案: {error}");
    assert!(
        !error.is_auth(),
        "提前断连不应归认证类别，实测 {category:?}: {error}"
    );
    assert!(
        matches!(
            category,
            OpenCategory::Network | OpenCategory::Timeout | OpenCategory::Other
        ),
        "提前断连应归网络/超时/其他，实测 {category:?}"
    );
    print_readings(&camera, "提前断连");
    camera.stop();
}

/// 首帧收敛（#127 回归钉）：探测期喂真实流使其干净收口，此后持续发送
/// 只有参数集、无切片的视频包——永不解出完整帧，应按 Timeout 收敛而非悬挂。
/// 注：解包器只投递切片包，此场景的 E2E 收敛由既有读包窗口保证；预算语义的
/// 取更早/不延长闭环在 rtsp.rs deadline_tests 单元测试。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_undecodable_video_packets_return_timeout_within_budget() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera =
        FakeRtspCamera::start(Script::UndecodableVideo, sample_source()).expect("假相机应可启动");
    let started = std::time::Instant::now();
    let error = match decode_first_frame(&camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD)) {
        Ok(_) => panic!("只有参数集的流不应解出首帧"),
        Err(error) => error,
    };
    let elapsed = started.elapsed();
    let limit = FIRST_FRAME_BUDGET + Duration::from_secs(15);
    eprintln!(
        "[issue127] 持续无切片流 实测类别: {:?} 文案: {error} 耗时: {elapsed:?}（上限 {limit:?}）",
        error.category()
    );
    assert_eq!(error.category(), OpenCategory::Timeout);
    assert!(
        elapsed < limit,
        "应在中断预算内返回，实测 {elapsed:?}（上限 {limit:?}）"
    );
    print_readings(&camera, "无切片流");
    camera.stop();
}

/// 首帧总预算（#127）回归：SDP 第二条音频流持续发包、视频流零包；
/// 单次读窗口本已对它设界（约 5s），此用例钉住其仍按 Timeout 返回且不劣化。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
fn smoke_only_non_video_packets_return_timeout_within_budget() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera = FakeRtspCamera::start(Script::OnlyNonVideoPackets, sample_source())
        .expect("假相机应可启动");
    let started = std::time::Instant::now();
    let error = match decode_first_frame(&camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD)) {
        Ok(_) => panic!("视频流零包不应解出首帧"),
        Err(error) => error,
    };
    let elapsed = started.elapsed();
    let limit = FIRST_FRAME_BUDGET + Duration::from_secs(15);
    eprintln!(
        "[issue127] 仅非视频流包 实测类别: {:?} 文案: {error} 耗时: {elapsed:?}（上限 {limit:?}）",
        error.category()
    );
    assert_eq!(error.category(), OpenCategory::Timeout);
    assert!(
        elapsed < limit,
        "应在中断预算内返回，实测 {elapsed:?}（上限 {limit:?}）"
    );
    print_readings(&camera, "仅非视频流包");
    camera.stop();
}

/// 独立裁判入口：起假相机驻留 120 秒供 ffmpeg 命令行直连核对
/// （FAKE_RTSP_PORT 指定端口，默认 18556；只驻留线程，无子进程）。
#[test]
#[ignore = "独立裁判入口：仅供外部命令行直连，不进常规验证"]
fn standalone_fake_camera_for_external_probe() {
    assert!(sample_available(), "样本缺失");
    let port: u16 = std::env::var("FAKE_RTSP_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(18556);
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().expect("端口应合法");
    let camera =
        FakeRtspCamera::start_at(addr, Script::HappyPath, sample_source()).expect("假相机应可启动");
    eprintln!(
        "[auth-guard] 独立裁判连接地址: {}（120 秒后自动退出）",
        camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD)
    );
    wait_until(Duration::from_secs(120), || false);
    print_readings(&camera, "独立裁判");
    camera.stop();
}

/// H264 订阅终态端到端：首连接放行出帧，断连重连恒 401 认证终态；
/// 在订队列收到 Closed(1008, media.sourceAuthFailed) 后 terminal() 必已非空。
#[tokio::test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]
async fn hub_subscribe_surfaces_auth_terminal_after_closed_message() {
    assert!(sample_available(), "样本缺失（冒烟不静默跳过）");
    let camera =
        FakeRtspCamera::start(Script::ExpireAfterPlay, sample_source()).expect("假相机应可启动");
    let hub = H264Hub::new(Arc::new(|_| None), GOP_CACHE_MAX_BYTES);
    let url = camera.url(DEFAULT_USERNAME, DEFAULT_PASSWORD);
    let subscribe_deadline = std::time::Instant::now() + Duration::from_secs(10);
    let subscription = loop {
        match hub.subscribe(&url) {
            Ok(subscription) => break subscription,
            Err(DenyReason::NotReady) => {
                assert!(
                    std::time::Instant::now() < subscribe_deadline,
                    "会话应就绪并允许订阅"
                );
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(other) => panic!("就绪前不应出现其他拒绝: {other:?}"),
        }
    };
    let closed_deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        assert!(
            std::time::Instant::now() < closed_deadline,
            "应期限内收到认证终态关闭消息"
        );
        let message = tokio::time::timeout(Duration::from_secs(5), subscription.recv())
            .await
            .expect("recv 不应超过 5s")
            .expect("关闭消息前订阅不应静默结束");
        if let H264Message::Closed(1008, reason) = message {
            assert_eq!(reason.as_ref(), "media.sourceAuthFailed");
            break;
        }
    }
    assert_eq!(subscription.terminal(), Some(DenyReason::AuthFailed));
    print_readings(&camera, "订阅终态");
    camera.stop();
}
