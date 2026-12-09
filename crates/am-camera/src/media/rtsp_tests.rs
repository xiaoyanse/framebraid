//! RTSP 打开参数链测试（媒体质量整改问题二）：
//! 七参数全集的生效验证——本地文件源 fmt 层字段读回、RTSP 真源六项全消费、
//! 解码器低延迟装配读回、720 缩放走 sws AREA（对齐参考 INTER_AREA）。
//! 依赖 mediamtx/ffmpeg 的用例按项目惯例不可用即跳过。

use super::ffmpeg_lib::api;
use super::ffmpeg_sys::{AVFMT_FLAG_NOBUFFER, AV_CODEC_FLAG_LOW_DELAY};
use super::rtsp::{apply_low_latency, open_input, OpenCategory, OpenError};
use super::rtsp_error::open_error_from_rc;
use super::testkit::{ensure_mediamtx, which_ffmpeg};

/// 本地文件源：实时流低延迟选项不得套用（议题 #37：nobuffer 使探测读掉的包不可回放，
/// 文件循环播放丢首包）——nobuffer 不置位、probesize/analyzeduration 不再是低延迟档。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）；CI无运行库环境跳过"]
fn open_options_applied_on_local_file() {
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/media/testdata/probe_source.mp4");
    if !sample.is_file() {
        eprintln!("[媒体整改] 本地样本缺失，跳过");
        return;
    }
    let input = open_input(sample.to_str().unwrap(), std::ptr::null())
        .expect("本地文件打开应成功（含打开选项验证）");
    let (flags, probesize, analyzed, max_delay) = input.open_option_state();
    eprintln!(
        "[媒体整改] 本地文件读回: flags={flags:#x} probesize={probesize} analyzeduration={analyzed} max_delay={max_delay}"
    );
    assert!(
        flags & AVFMT_FLAG_NOBUFFER == 0,
        "文件源不应带 nobuffer（探测读掉的包须可回放）"
    );
    assert!(
        probesize > 32,
        "文件源不应带极小 probesize=32，实际 {probesize}"
    );
    assert!(
        analyzed > 0,
        "文件源不应带 analyzeduration=0，实际 {analyzed}"
    );
    assert_eq!(max_delay, 0, "max_delay 两源同为 0");
}

/// 本地文件源探测后读回：首包应从文件时间轴起点开始且为关键帧
/// （议题 #37 现象复现：nobuffer 探测丢首包时首读 pts 前移且缺 IDR）。
#[test]
#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）；CI无运行库环境跳过"]
fn file_source_first_packet_preserved_after_probe() {
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/media/testdata/probe_source.mp4");
    if !sample.is_file() {
        eprintln!("[媒体整改] 本地样本缺失，跳过");
        return;
    }
    let mut input =
        open_input(sample.to_str().unwrap(), std::ptr::null()).expect("本地文件打开应成功");
    let video = input.probe_video().expect("流探测应成功");
    let first = loop {
        match input.read_video_packet(video.stream_index) {
            Ok(Some(packet)) => break packet,
            Ok(None) => continue,
            Err(error) => panic!("读包失败: {error}"),
        }
    };
    eprintln!(
        "[issue37] 首包读数: pts={} dts={} keyframe={}",
        first.pts, first.dts, first.keyframe
    );
    assert_eq!(
        first.pts, 0,
        "文件源首包应从时间轴起点开始（探测读掉的包须可回放）"
    );
    assert!(first.keyframe, "文件首包应带关键帧标志（起头 IDR）");
}

/// RTSP 真源（mediamtx+ffmpeg 自产，同 live_pipeline 模式）：
/// 六项参数全消费（rtsp_transport/reorder_queue_size 未留在 dict）+ fmt 层字段读回。
#[test]
fn open_options_all_consumed_on_rtsp_source() {
    let Some(ffmpeg) = which_ffmpeg() else {
        eprintln!("[媒体整改] 未找到 ffmpeg 命令，RTSP 参数用例跳过");
        return;
    };
    let server = ensure_mediamtx();
    if server.is_none() && !super::testkit::port_open(8554) {
        eprintln!("[媒体整改] 未找到 mediamtx 且 8554 未监听，RTSP 参数用例跳过");
        return;
    }
    let path = format!("p08-opts-{}", std::process::id());
    let url = format!("rtsp://127.0.0.1:8554/{path}");
    let mut pusher = std::process::Command::new(&ffmpeg)
        .args([
            "-loglevel",
            "error",
            "-re",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=15",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-tune",
            "zerolatency",
            "-g",
            "15",
            "-f",
            "rtsp",
            &url,
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("ffmpeg 推流子进程应可启动");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        std::thread::sleep(std::time::Duration::from_millis(3000));
        let input = open_input(&url, std::ptr::null())
            .expect("RTSP 打开应成功（含六项参数消费验证，未消费即失败）");
        let video = input.probe_video().expect("流探测应成功");
        let (flags, probesize, analyzed, max_delay) = input.open_option_state();
        eprintln!(
            "[媒体整改] RTSP 源读回: flags={flags:#x} probesize={probesize} analyzeduration={analyzed} max_delay={max_delay} fps={:?}",
            video.fps
        );
        assert!(flags & AVFMT_FLAG_NOBUFFER != 0);
        assert!(probesize > 0 && probesize <= 32);
        assert!(analyzed <= 0);
        assert_eq!(max_delay, 0);
    }));
    let _ = pusher.kill();
    let _ = pusher.wait();
    if let Some(mut server) = server {
        let _ = server.kill();
        let _ = server.wait();
    }
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

/// 解码器低延迟装配：LOW_DELAY 标志 + thread_count=1 读回（thread_type 经选项系统写入）。
#[test]
fn decoder_low_latency_applied() {
    let Ok(lib) = api() else {
        eprintln!("[媒体整改] FFmpeg DLL 不可用，解码器低延迟用例跳过");
        return;
    };
    // SAFETY：h264 内建解码器静态指针；ctx 释放前完成读写。
    unsafe {
        let codec = (lib.avcodec_find_decoder)(27); // AV_CODEC_ID_H264
        assert!(!codec.is_null(), "h264 解码器应存在");
        let ctx = (lib.avcodec_alloc_context3)(codec);
        assert!(!ctx.is_null());
        apply_low_latency(lib, ctx).expect("低延迟装配应成功（含读回验证）");
        assert!(
            (*ctx).flags & AV_CODEC_FLAG_LOW_DELAY != 0,
            "LOW_DELAY 位读回应置位"
        );
        assert_eq!((*ctx).thread_count, 1, "thread_count 读回应为 1");
        (lib.avcodec_free_context)(&mut { ctx });
    }
}

/// 本地 SDP 不含尺寸，验证已知 MJPEG 编码和探测中的停止信号。
#[test]
#[ignore = "需要显式 FFmpeg 运行库"]
fn rtsp_mjpeg_header_and_probe_cancellation() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        let mut pending = Vec::new();
        let mut bytes = [0u8; 2048];
        while let Ok(n) = socket.read(&mut bytes) {
            if n == 0 {
                break;
            }
            pending.extend_from_slice(&bytes[..n]);
            while let Some(end) = pending.windows(4).position(|w| w == b"\r\n\r\n") {
                let request = String::from_utf8_lossy(&pending[..end + 4]);
                let seq = request
                    .lines()
                    .find_map(|line| line.strip_prefix("CSeq: "))
                    .unwrap_or("1");
                let method = request.split_whitespace().next().unwrap_or("");
                let sdp = "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=fixture\r\nt=0 0\r\nm=video 0 RTP/AVP 26\r\na=control:track1\r\na=rtpmap:26 JPEG/90000\r\n";
                let extra = match method {
                    "DESCRIBE" => format!("Content-Type: application/sdp\r\nContent-Base: rtsp://{addr}/fixture/\r\nContent-Length: {}\r\n\r\n{sdp}", sdp.len()),
                    "SETUP" => "Session: fixture\r\nTransport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n\r\n".to_string(),
                    "PLAY" => "Session: fixture\r\n\r\n".to_string(),
                    _ => "Public: OPTIONS, DESCRIBE, SETUP, PLAY, TEARDOWN\r\n\r\n".to_string(),
                };
                let response = format!("RTSP/1.0 200 OK\r\nCSeq: {seq}\r\n{extra}");
                if socket.write_all(response.as_bytes()).is_err() {
                    return;
                }
                pending.drain(..end + 4);
            }
        }
    });
    let stop = Arc::new(AtomicBool::new(false));
    let input = open_input(&format!("rtsp://{addr}/fixture"), Arc::as_ptr(&stop)).unwrap();
    let header = input.probe_streams_header();
    assert_eq!(header.len(), 1);
    assert_eq!(
        (header[0].codec_id, header[0].width, header[0].height),
        (7, 0, 0)
    );
    let signal = Arc::clone(&stop);
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        signal.store(true, Ordering::Relaxed);
    });
    let start = Instant::now();
    let _ = input.probe_video();
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "探测未及时响应停止信号"
    );
    stopper.join().unwrap();
    drop(input);
    server.join().unwrap();
}

/// 加密/HTTP 形态在入口拒绝（守卫在运行库装载之前，无需 FFmpeg、不联网）。
#[test]
fn open_input_rejects_non_rtsp_url_schemes_at_entry() {
    for url in [
        "rtsps://127.0.0.1:322/live",
        "https://127.0.0.1:1/ISAPI/x",
        "http://127.0.0.1:1/mjpeg",
    ] {
        let error = match open_input(url, std::ptr::null()) {
            Ok(_) => panic!("{url}: non-rtsp scheme should be rejected"),
            Err(error) => error,
        };
        assert_eq!(
            error.to_string(),
            "不支持的源地址方案：只接受 rtsp:// 与本地文件路径"
        );
        assert_eq!(error.category(), OpenCategory::Unsupported);
        assert!(!error.to_string().contains("tls"));
        assert!(!error.to_string().contains("加密"));
    }
}

/// 结构化错误分类：401/403 分立（防锁号判据），超时/取消/网络按类别，
/// 文本兜底与既有分类同表（过渡期）。
#[test]
fn open_error_categories_split_auth_and_keep_timeout_network() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    const RC_EXIT: i32 = -0x5449_5845;

    let category = |rc: i32, message: &str, stop: *const AtomicBool| {
        open_error_from_rc(rc, message.to_string(), stop).category()
    };
    assert_eq!(
        category(
            -825242872,
            "打开输入失败: Server returned 401 Unauthorized",
            std::ptr::null()
        ),
        OpenCategory::AuthRejected
    );
    assert_eq!(
        category(
            -858797304,
            "打开输入失败: method DESCRIBE failed: 403 Forbidden",
            std::ptr::null()
        ),
        OpenCategory::AuthForbidden
    );
    assert_eq!(
        category(-110, "打开输入失败: Connection timed out", std::ptr::null()),
        OpenCategory::Timeout
    );
    assert_eq!(
        category(-10060, "打开输入失败: timeout", std::ptr::null()),
        OpenCategory::Timeout
    );

    // stop 置位的中止归 Cancelled；同一文本无 stop 时仍是超时（deadline 触发）。
    let stop = Arc::new(AtomicBool::new(true));
    assert_eq!(
        category(
            RC_EXIT,
            "打开输入失败: Immediate exit requested",
            Arc::as_ptr(&stop)
        ),
        OpenCategory::Cancelled
    );
    assert_eq!(
        category(
            RC_EXIT,
            "打开输入失败: Immediate exit requested",
            std::ptr::null()
        ),
        OpenCategory::Timeout
    );
    stop.store(false, Ordering::Relaxed);
    assert_eq!(
        category(
            RC_EXIT,
            "打开输入失败: Immediate exit requested",
            Arc::as_ptr(&stop)
        ),
        OpenCategory::Timeout
    );

    // 未知返回码走文本兜底（与 classify_open_failure 同表）。
    assert_eq!(
        category(-1, "打开输入失败: Connection refused", std::ptr::null()),
        OpenCategory::Network
    );
    assert_eq!(
        category(-1, "主机解析失败: bad host", std::ptr::null()),
        OpenCategory::Network
    );
    assert_eq!(
        category(-1, "打开输入失败: Invalid data found", std::ptr::null()),
        OpenCategory::Other
    );

    // 401/403 归认证族；Network/Timeout/Invalid 不是认证。
    let rejected = open_error_from_rc(
        -825242872,
        "打开输入失败: Server returned 401 Unauthorized".to_string(),
        std::ptr::null(),
    );
    let forbidden = open_error_from_rc(
        -858797304,
        "打开输入失败: method DESCRIBE failed: 403 Forbidden".to_string(),
        std::ptr::null(),
    );
    assert!(rejected.is_auth());
    assert!(forbidden.is_auth());
    let generic = OpenError::new(OpenCategory::Invalid, "invalid".to_string());
    let timeout = OpenError::new(OpenCategory::Timeout, "timeout".to_string());
    let network = OpenError::new(OpenCategory::Network, "network".to_string());
    assert!(!generic.is_auth());
    assert!(!timeout.is_auth());
    assert!(!network.is_auth());
}

/// 文案钉住：open_input 一族 Display 与既有 String 失败文案逐字一致
/// （锚点对照 codec_probe_tests 的文本匹配输入串）。
#[test]
fn open_error_display_matches_legacy_strings_verbatim() {
    let pinned = |rc: i32, message: &str| {
        let error = open_error_from_rc(rc, message.to_string(), std::ptr::null());
        assert_eq!(error.to_string(), message);
    };
    pinned(-825242872, "打开输入失败: Server returned 401 Unauthorized");
    pinned(
        -858797304,
        "打开输入失败: method DESCRIBE failed: 403 Forbidden",
    );
    pinned(-1, "打开输入失败: Immediate exit requested");
    pinned(-1, "TCP 预连接失败: os error 10060");
    pinned(-1, "TCP 预连接失败: Connection refused");
    pinned(-1, "主机解析失败: bad host");
    pinned(-1, "打开输入失败: Invalid data found");
    pinned(-1, "打开输入失败: No such file or directory");
    assert_eq!(
        OpenError::new(OpenCategory::Invalid, "端口非法".to_string()).to_string(),
        "端口非法"
    );
    assert_eq!(
        OpenError::new(
            OpenCategory::Unsupported,
            "不支持的源地址方案：只接受 rtsp:// 与本地文件路径".to_string()
        )
        .to_string(),
        "不支持的源地址方案：只接受 rtsp:// 与本地文件路径"
    );
}
