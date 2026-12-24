//! RTSP 假相机（整文件 test-only，声明处 test/testkit 特性门控）：最小 TCP 文本协议
//! 实现，摘要认证按 RFC 7616 MD5 校验；逐请求只计「是否带 Authorization」，
//! 不落任何认证材料；场景脚本承载受管认证守卫用例的挑战/应答序列。

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::fake_rtsp_auth::{digest_challenge, ntlm_challenge, verify_digest, AuthConfig};
use super::fake_rtsp_stream::{interleaved_frame, RtpPacker, SampleSource};

pub use super::fake_rtsp_auth::{DEFAULT_PASSWORD, DEFAULT_USERNAME, NONCE_PRIMARY, NONCE_STALE};

const SESSION_ID: &str = "amfake-session-01";
const DATA_CHANNEL: u8 = 0;
const AUDIO_CHANNEL: u8 = 2;
const PAYLOAD_TYPE: u8 = 96;
const AUDIO_PAYLOAD_TYPE: u8 = 8;
const READ_POLL: Duration = Duration::from_millis(20);
const SEND_PACING: Duration = Duration::from_millis(20);
/// UndecodableVideo 探测期真实访问单元个数：find_stream_info 对 H264 需
/// 20 个包的 fps 分析（timebase 恒不可靠）与 7 个解码帧，喂满即干净收口。
const UNDECODABLE_PROBE_AUS: usize = 20;
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(30);

/// 场景脚本（design §8 用例服务端形态；错误密码复用 HappyPath，由口令校验拒绝）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    /// 挑战 → 校验通过放行 → PLAY 后出帧；校验不过恒 401 新挑战。
    HappyPath,
    /// 首个带凭据的 DESCRIBE 回 401+stale 新 nonce，重试后放行。
    StaleOnce,
    /// 每个带凭据请求恒 401+stale 新 nonce，直至客户端耗尽重试。
    StaleAlways,
    /// 仅 NTLM 挑战（未支持方案：凭据永不发送）。
    NtlmOnly,
    /// 首个请求即 403 Forbidden。
    Forbidden,
    /// 读到首个请求后直接断连，不回任何应答。
    DisconnectOnFirstRequest,
    /// 首连接按 HappyPath 放行出帧，发出 60 个访问单元（约 1.2 秒，须盖过
    /// ffmpeg 打开期探测读）后断连；后续连接恒 401。
    ExpireAfterPlay,
    /// PLAY 后持续发送非空视频包但只有参数集、无切片，永不解出完整帧。
    UndecodableVideo,
    /// SDP 带第二条音频媒体流，PLAY 后只在音频交错通道发包，视频流零包。
    OnlyNonVideoPackets,
}

/// 服务端计数：只有布尔与条数，无任何认证材料。
#[derive(Debug, Default)]
pub struct ServerCounts {
    pub connections: AtomicUsize,
    pub requests: AtomicUsize,
    pub credentialed_total: AtomicUsize,
    pub credentialed_options: AtomicUsize,
    pub credentialed_describe: AtomicUsize,
    pub credentialed_setup: AtomicUsize,
    pub credentialed_play: AtomicUsize,
    pub credentialed_teardown: AtomicUsize,
    pub credentialed_other: AtomicUsize,
    pub responses_401: AtomicUsize,
    pub responses_403: AtomicUsize,
    pub access_units_sent: AtomicUsize,
}

/// 应答流水（方法/CSeq/auth 布尔/状态码，不含认证材料）。
#[derive(Clone, Debug, Default)]
pub struct RequestLog(Arc<Mutex<Vec<String>>>);

impl RequestLog {
    fn push(&self, line: String) {
        if let Ok(mut entries) = self.0.lock() {
            entries.push(line);
        }
    }

    pub fn snapshot(&self) -> Vec<String> {
        self.0
            .lock()
            .map(|entries| entries.clone())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Options,
    Describe,
    Setup,
    Play,
    Teardown,
    GetParameter,
    Other,
}

impl Method {
    fn parse(text: &str) -> Method {
        match text {
            "OPTIONS" => Method::Options,
            "DESCRIBE" => Method::Describe,
            "SETUP" => Method::Setup,
            "PLAY" => Method::Play,
            "TEARDOWN" => Method::Teardown,
            "GET_PARAMETER" => Method::GetParameter,
            _ => Method::Other,
        }
    }
}

#[derive(Clone)]
struct Shared {
    stop: Arc<AtomicBool>,
    counts: Arc<ServerCounts>,
    log: RequestLog,
    auth: AuthConfig,
    script: Script,
    source: Arc<SampleSource>,
    base_url: String,
    sdp: String,
}

/// 假相机句柄：start 后在独立线程服务；Drop 置停并回收线程。
pub struct FakeRtspCamera {
    addr: SocketAddr,
    counts: Arc<ServerCounts>,
    log: RequestLog,
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl FakeRtspCamera {
    pub fn start(script: Script, source: SampleSource) -> Result<FakeRtspCamera, String> {
        let listener =
            TcpListener::bind(("127.0.0.1", 0)).map_err(|error| format!("绑定失败: {error}"))?;
        Self::spawn(listener, script, source)
    }

    pub fn start_at(
        addr: SocketAddr,
        script: Script,
        source: SampleSource,
    ) -> Result<FakeRtspCamera, String> {
        let listener =
            TcpListener::bind(addr).map_err(|error| format!("绑定 {addr} 失败: {error}"))?;
        Self::spawn(listener, script, source)
    }

    fn spawn(
        listener: TcpListener,
        script: Script,
        source: SampleSource,
    ) -> Result<FakeRtspCamera, String> {
        let addr = listener
            .local_addr()
            .map_err(|error| format!("读取监听地址失败: {error}"))?;
        let counts = Arc::new(ServerCounts::default());
        let log = RequestLog::default();
        let stop = Arc::new(AtomicBool::new(false));
        let base_url = format!("rtsp://{addr}/");
        let sdp = build_sdp(&source, script);
        let shared = Shared {
            stop: Arc::clone(&stop),
            counts: Arc::clone(&counts),
            log: log.clone(),
            auth: AuthConfig::default(),
            script,
            source: Arc::new(source),
            base_url,
            sdp,
        };
        let worker = std::thread::Builder::new()
            .name("fake-rtsp-camera".into())
            .spawn(move || serve(shared, listener))
            .map_err(|error| format!("假相机线程启动失败: {error}"))?;
        Ok(FakeRtspCamera {
            addr,
            counts,
            log,
            stop,
            worker: Some(worker),
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn counts(&self) -> Arc<ServerCounts> {
        Arc::clone(&self.counts)
    }

    pub fn log_snapshot(&self) -> Vec<String> {
        self.log.snapshot()
    }

    pub fn url(&self, username: &str, password: &str) -> String {
        format!("rtsp://{username}:{password}@{}/", self.addr)
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for FakeRtspCamera {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn build_sdp(source: &SampleSource, script: Script) -> String {
    let mut sdp = format!(
        "v=0\r\no=- 20261208 1 IN IP4 127.0.0.1\r\ns=AM Fake Camera\r\nc=IN IP4 127.0.0.1\r\nt=0 0\r\nm=video 0 RTP/AVP 96\r\na=control:streamid=0\r\na=rtpmap:96 H264/90000\r\na=fmtp:96 packetization-mode=1;profile-level-id={};sprop-parameter-sets={}\r\n",
        source.profile_level_id,
        source.sprop_parameter_sets()
    );
    if script == Script::OnlyNonVideoPackets {
        sdp.push_str("m=audio 0 RTP/AVP 8\r\na=control:streamid=1\r\na=rtpmap:8 PCMA/8000\r\n");
    }
    sdp
}

fn serve(shared: Shared, listener: TcpListener) {
    let _ = listener.set_nonblocking(true);
    while !shared.stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let ordinal = shared.counts.connections.fetch_add(1, Ordering::Relaxed) + 1;
                handle_connection(shared.clone(), stream, ordinal);
            }
            Err(ref error) if error.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(READ_POLL);
            }
            Err(_) => break,
        }
    }
}

fn handle_connection(shared: Shared, mut stream: TcpStream, ordinal: usize) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(READ_POLL));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let started = Instant::now();
    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut playing = false;
    let mut packer = RtpPacker::new(PAYLOAD_TYPE);
    let mut next_send = Instant::now();
    let mut stream_index = 0usize;
    let mut stale_once_used = false;
    let mut stale_slot = 0usize;
    let mut aus_local = 0usize;

    while !shared.stop.load(Ordering::Relaxed) && started.elapsed() < CONNECTION_TIMEOUT {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
            Err(ref error)
                if error.kind() == ErrorKind::WouldBlock || error.kind() == ErrorKind::TimedOut => {
            }
            Err(_) => break,
        }
        let mut connection_closed = false;
        while let Some(message) = next_message(&mut buffer) {
            let Incoming::Request(text) = message else {
                continue;
            };
            let outcome = respond(
                &shared,
                &text,
                ordinal,
                &mut stale_once_used,
                &mut stale_slot,
            );
            if let Some(reply) = outcome.reply {
                if stream.write_all(reply.as_bytes()).is_err() {
                    return;
                }
            }
            if outcome.start_play {
                playing = true;
                next_send = Instant::now();
            }
            if outcome.close {
                connection_closed = true;
                break;
            }
        }
        if connection_closed {
            break;
        }
        if playing && Instant::now() >= next_send {
            let (channel, packets) = match shared.script {
                Script::OnlyNonVideoPackets => {
                    let mut audio_packer = RtpPacker::new(AUDIO_PAYLOAD_TYPE);
                    (
                        AUDIO_CHANNEL,
                        audio_packer.pack_access_unit(&[vec![0xD5u8; 160]]),
                    )
                }
                Script::UndecodableVideo => {
                    // 探测期（前 UNDECODABLE_PROBE_AUS 个访问单元）发真实 IDR 帧
                    // 喂饱 find_stream_info；此后只发纯参数集访问单元——解包器
                    // 只投递切片包，此场景收敛由既有读包窗口保证（回归钉）。
                    let nalus = if aus_local < UNDECODABLE_PROBE_AUS {
                        shared.source.access_unit_with_parameter_sets(stream_index)
                    } else {
                        vec![
                            shared.source.parameter_sets.sps.clone(),
                            shared.source.parameter_sets.pps.clone(),
                        ]
                    };
                    stream_index = (stream_index + 1) % shared.source.len();
                    (DATA_CHANNEL, packer.pack_access_unit(&nalus))
                }
                _ => {
                    let nalus = shared.source.access_unit_with_parameter_sets(stream_index);
                    stream_index = (stream_index + 1) % shared.source.len();
                    (DATA_CHANNEL, packer.pack_access_unit(&nalus))
                }
            };
            for packet in packets {
                let wire = interleaved_frame(channel, &packet);
                if stream.write_all(&wire).is_err() {
                    return;
                }
            }
            shared
                .counts
                .access_units_sent
                .fetch_add(1, Ordering::Relaxed);
            aus_local += 1;
            next_send = Instant::now() + SEND_PACING;
            if shared.script == Script::ExpireAfterPlay && aus_local >= 60 {
                break;
            }
        }
    }
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

enum Incoming {
    Rtcp,
    Request(String),
}

fn next_message(buffer: &mut Vec<u8>) -> Option<Incoming> {
    if buffer.len() >= 4 && buffer[0] == b'$' {
        let length = u16::from_be_bytes([buffer[2], buffer[3]]) as usize;
        if buffer.len() < 4 + length {
            return None;
        }
        buffer.drain(..4 + length);
        return Some(Incoming::Rtcp);
    }
    let end = buffer.windows(4).position(|window| window == b"\r\n\r\n")?;
    let text = String::from_utf8_lossy(&buffer[..end + 4]).into_owned();
    buffer.drain(..end + 4);
    Some(Incoming::Request(text))
}

struct Outcome {
    reply: Option<String>,
    status: u16,
    start_play: bool,
    close: bool,
}

fn respond(
    shared: &Shared,
    text: &str,
    ordinal: usize,
    stale_once_used: &mut bool,
    stale_slot: &mut usize,
) -> Outcome {
    let mut method_text = "";
    let mut cseq = 0u32;
    let mut has_auth = false;
    let mut auth_value: Option<&str> = None;
    let mut interleaved = String::from("0-1");
    for (index, line) in text.lines().enumerate() {
        if index == 0 {
            method_text = line.split_whitespace().next().unwrap_or("");
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if key.eq_ignore_ascii_case("CSeq") {
            cseq = value.parse().unwrap_or(0);
        } else if key.eq_ignore_ascii_case("Authorization") {
            has_auth = true;
            auth_value = Some(value);
        } else if key.eq_ignore_ascii_case("Transport") {
            if let Some(pos) = value.find("interleaved=") {
                let part = value[pos + "interleaved=".len()..]
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim();
                if !part.is_empty() {
                    interleaved = part.to_owned();
                }
            }
        }
    }
    let method = Method::parse(method_text);
    record_request(&shared.counts, method, has_auth);
    let outcome = match shared.script {
        Script::DisconnectOnFirstRequest => Outcome {
            reply: None,
            status: 0,
            start_play: false,
            close: true,
        },
        Script::NtlmOnly => reject(cseq, 401, ntlm_challenge()),
        Script::Forbidden => reject(cseq, 403, String::new()),
        Script::HappyPath
        | Script::StaleOnce
        | Script::StaleAlways
        | Script::ExpireAfterPlay
        | Script::UndecodableVideo
        | Script::OnlyNonVideoPackets => {
            let verified = auth_value
                .map(|value| verify_digest(value, method_text, &shared.auth))
                .unwrap_or(false)
                && !(shared.script == Script::ExpireAfterPlay && ordinal > 1);
            let stale_first = match shared.script {
                Script::StaleOnce => method == Method::Describe && !*stale_once_used,
                Script::StaleAlways => true,
                _ => false,
            };
            if !has_auth {
                reject(cseq, 401, digest_challenge(&shared.auth.nonces[0], false))
            } else if stale_first {
                if shared.script == Script::StaleOnce {
                    *stale_once_used = true;
                }
                *stale_slot = (*stale_slot + 1) % shared.auth.nonces.len();
                reject(
                    cseq,
                    401,
                    digest_challenge(&shared.auth.nonces[*stale_slot], true),
                )
            } else if verified {
                accept(shared, method, cseq, &interleaved)
            } else {
                reject(cseq, 401, digest_challenge(&shared.auth.nonces[0], false))
            }
        }
    };
    let status_text = if outcome.status == 0 {
        "closed".to_string()
    } else {
        outcome.status.to_string()
    };
    shared.log.push(format!(
        "{method_text} cseq={cseq} auth={} -> {status_text}",
        u8::from(has_auth)
    ));
    match outcome.status {
        401 => shared.counts.responses_401.fetch_add(1, Ordering::Relaxed),
        403 => shared.counts.responses_403.fetch_add(1, Ordering::Relaxed),
        _ => 0,
    };
    outcome
}

fn record_request(counts: &ServerCounts, method: Method, has_auth: bool) {
    counts.requests.fetch_add(1, Ordering::Relaxed);
    if !has_auth {
        return;
    }
    counts.credentialed_total.fetch_add(1, Ordering::Relaxed);
    let slot = match method {
        Method::Options => &counts.credentialed_options,
        Method::Describe => &counts.credentialed_describe,
        Method::Setup => &counts.credentialed_setup,
        Method::Play => &counts.credentialed_play,
        Method::Teardown => &counts.credentialed_teardown,
        Method::GetParameter | Method::Other => &counts.credentialed_other,
    };
    slot.fetch_add(1, Ordering::Relaxed);
}

fn accept(shared: &Shared, method: Method, cseq: u32, interleaved: &str) -> Outcome {
    let session = format!("Session: {SESSION_ID}\r\n");
    let (headers, body, start_play, close) = match method {
        Method::Options => (
            "Public: OPTIONS, DESCRIBE, SETUP, PLAY, TEARDOWN, GET_PARAMETER\r\n".to_string(),
            String::new(),
            false,
            false,
        ),
        Method::Describe => (
            format!(
                "Content-Type: application/sdp\r\nContent-Base: {}\r\nContent-Length: {}\r\n",
                shared.base_url,
                shared.sdp.len()
            ),
            shared.sdp.clone(),
            false,
            false,
        ),
        Method::Setup => (
            format!("{session}Transport: RTP/AVP/TCP;unicast;interleaved={interleaved}\r\n"),
            String::new(),
            false,
            false,
        ),
        Method::Play => (session.clone(), String::new(), true, false),
        Method::Teardown => (session.clone(), String::new(), false, true),
        Method::GetParameter | Method::Other => (String::new(), String::new(), false, false),
    };
    let status = 200;
    Outcome {
        reply: Some(format!(
            "RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\n{headers}\r\n{body}"
        )),
        status,
        start_play,
        close,
    }
}

fn reject(cseq: u32, status: u16, authenticate: String) -> Outcome {
    let reason = match status {
        401 => "Unauthorized",
        403 => "Forbidden",
        _ => "Error",
    };
    let mut reply = format!("RTSP/1.0 {status} {reason}\r\nCSeq: {cseq}\r\n");
    if !authenticate.is_empty() {
        reply.push_str(&format!("WWW-Authenticate: {authenticate}\r\n"));
    }
    reply.push_str("Content-Length: 0\r\n\r\n");
    Outcome {
        reply: Some(reply),
        status,
        start_play: false,
        close: false,
    }
}
