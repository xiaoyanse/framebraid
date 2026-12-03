use super::{
    nal::{Framing, MAX_PACKET},
    tls_log::{TlsClassifyGuard, TlsLogClass},
    validate_url, IoError, TlsReason,
};
use crate::{
    credentials::Secret,
    media::{ffmpeg_lib::FfmpegApi, ffmpeg_sys::*},
};
use std::{
    cell::Cell,
    ffi::CString,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

pub struct StreamInfo {
    pub codec: u32,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub time_base_num: u32,
    pub time_base_den: u32,
    /// 全部编码统一为 Annex B 参数集；MJPEG 为空。
    pub extradata: Vec<u8>,
}
pub struct Packet {
    pub data: Vec<u8>,
    pub pts: i64,
    pub dts: i64,
    pub keyframe: bool,
}
struct Interrupt {
    stop: Arc<AtomicBool>,
    deadline: Cell<Instant>,
}
impl Interrupt {
    fn check(&self) -> Result<(), IoError> {
        self.remaining().map(|_| ())
    }

    fn remaining(&self) -> Result<Duration, IoError> {
        if self.stop.load(Ordering::Acquire) {
            return Err(IoError::Closed);
        }
        let remaining = self
            .deadline
            .get()
            .saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(IoError::Timeout);
        }
        Ok(remaining)
    }

    fn result(&self, rc: i32, tls: TlsLogClass) -> Result<(), IoError> {
        self.check()?;
        // 专指的返回码优先于进程全局日志；不回传可能含凭据的原生文本。
        match rc {
            0.. => Ok(()),
            -825242872 | -858797304 => Err(IoError::Auth),
            -110 | -10060 => Err(IoError::Timeout),
            _ => Err(match tls {
                TlsLogClass::Untrusted => IoError::Tls(TlsReason::UntrustedIssuer),
                TlsLogClass::HostnameMismatch => IoError::Tls(TlsReason::HostnameMismatch),
                TlsLogClass::Handshake => IoError::Tls(TlsReason::Handshake),
                TlsLogClass::None => IoError::Network,
            }),
        }
    }
}
unsafe extern "C" fn interrupt(ptr: *mut core::ffi::c_void) -> core::ffi::c_int {
    // SAFETY：Box 地址固定，FFmpeg 仅在 Reader 当前同步调用中访问。
    let state = unsafe { &*ptr.cast::<Interrupt>() };
    i32::from(state.stop.load(Ordering::Acquire) || Instant::now() >= state.deadline.get())
}
// FFmpeg 63 AVStream：公开前缀的 codecpar 后依次为 priv_data/time_base。
#[repr(C)]
struct StreamPrefix {
    av_class: *const core::ffi::c_void,
    index: i32,
    id: i32,
    codecpar: *mut AVCodecParameters,
    priv_data: *mut core::ffi::c_void,
    time_base: AVRational,
    start_time: i64,
    duration: i64,
}
pub struct Reader {
    api: Arc<FfmpegApi>,
    fmt: *mut AVFormatContext,
    packet: *mut AVPacket,
    interrupt: Box<Interrupt>,
    timeout: Duration,
    stream: i32,
    info: StreamInfo,
    framing: Framing,
    file: bool,
    duration_ms: i64,
    /// 文件模式首包标记（P1-8）：文件起点视为随机访问点，首包强制按关键帧
    /// 输出——Framing 据此在首包前置参数集，Gate 才能就绪（MP4 demux 的 KEY
    /// 标志不可靠且参数集在带外 extradata，与 RTSP 带内语义不同）。
    file_first: bool,
    _quiet: super::quiet::Guard,
}
// SAFETY：Reader 只在唯一所有者线程操作 FFmpeg；stop 为独立原子信号。
unsafe impl Send for Reader {}
impl Drop for Reader {
    fn drop(&mut self) {
        // SAFETY：指针来自本实例 api，关闭期间保留 interrupt 与运行库。
        unsafe {
            if !self.packet.is_null() {
                (self.api.av_packet_free)(&mut self.packet);
            }
            if !self.fmt.is_null() {
                (self.api.avformat_close_input)(&mut self.fmt);
            }
        }
    }
}
impl Reader {
    pub fn open(
        api: Arc<FfmpegApi>,
        url: &str,
        secret: &Secret,
        stop: Arc<AtomicBool>,
        timeout: Duration,
    ) -> Result<Self, IoError> {
        Self::open_with_budget(api, url, secret, stop, timeout, |_| Ok(()), false)
    }
    /// 在复制配置前预留SDK工作区；调用方须持有额度到Reader销毁，包括错误分支。
    /// 原生FFmpeg/网络库分配不计入此回调；旧open保持调用方管理预算的行为。
    pub fn open_with_budget(
        api: Arc<FfmpegApi>,
        url: &str,
        secret: &Secret,
        stop: Arc<AtomicBool>,
        timeout: Duration,
        mut reserve: impl FnMut(usize) -> Result<(), IoError>,
        file: bool,
    ) -> Result<Self, IoError> {
        // FILE 源（P1-8）：本地路径直传 avformat——跳过 RTSP 协议校验与凭据注入
        //（探测/选流/读包/预算对本地文件全部通用）。
        if !file {
            validate_url(url, false)?;
        }
        if timeout.is_zero()
            || url.len() > 16 * 1024
            || url.chars().any(char::is_control)
            || secret.username.len() + secret.password.len() > 8192
            || secret
                .username
                .chars()
                .chain(secret.password.chars())
                .any(char::is_control)
        {
            return Err(IoError::Invalid);
        }
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or(IoError::Invalid)?;
        let (address, rtsps) = if file {
            (CString::new(url).map_err(|_| IoError::Invalid)?, false)
        } else {
            let mut parsed = reqwest::Url::parse(url).map_err(|_| IoError::Invalid)?;
            parsed
                .set_username(&secret.username)
                .map_err(|_| IoError::Invalid)?;
            parsed
                .set_password(Some(&secret.password))
                .map_err(|_| IoError::Invalid)?;
            (
                CString::new(parsed.as_str()).map_err(|_| IoError::Invalid)?,
                parsed.scheme() == "rtsps",
            )
        };
        let quiet = super::quiet::Guard::new(api.clone())?;
        let mut reader = Self {
            api,
            fmt: std::ptr::null_mut(),
            packet: std::ptr::null_mut(),
            interrupt: Box::new(Interrupt {
                stop,
                deadline: Cell::new(deadline),
            }),
            timeout,
            stream: -1,
            info: StreamInfo {
                codec: 0,
                width: 0,
                height: 0,
                fps: -1.0,
                time_base_num: 0,
                time_base_den: 0,
                extradata: Vec::new(),
            },
            framing: Framing::new(1, &[])?,
            file,
            duration_ms: -1,
            file_first: file,
            _quiet: quiet,
        };
        reader.check()?;
        // SAFETY：原生指针全部由本实例运行库创建，失败也由 Drop 回收。
        unsafe {
            if (reader.api.avformat_network_init)() < 0 {
                return Err(IoError::Network);
            }
            reader.fmt = (reader.api.avformat_alloc_context)();
            if reader.fmt.is_null() {
                return Err(IoError::Resource);
            }
            (*reader.fmt).interrupt_callback = AVIOInterruptCB {
                callback: Some(interrupt),
                opaque: (&mut *reader.interrupt as *mut Interrupt).cast(),
            };
            let mut options = std::ptr::null_mut();
            for &(key, value) in super::open_options::open_options(file) {
                if (reader.api.av_dict_set)(&mut options, key.as_ptr(), value.as_ptr(), 0) < 0 {
                    (reader.api.av_dict_free)(&mut options);
                    return Err(IoError::Resource);
                }
            }
            if rtsps {
                // RTSP 的原生 timeout 会经 TLS 传给底层 TCP；默认 0 会使连接轮询
                // 来不及切换候选地址。此值也用于后续 socket I/O，保持完整的单次
                // 操作预算；打开阶段的剩余时间由 interrupt_callback 约束。
                let micros = timeout.as_micros().clamp(1, i32::MAX as u128);
                let value = format!("{micros}\0");
                if (reader.api.av_dict_set)(
                    &mut options,
                    c"timeout".as_ptr(),
                    value.as_ptr().cast(),
                    0,
                ) < 0
                {
                    (reader.api.av_dict_free)(&mut options);
                    return Err(IoError::Resource);
                }
            }
            let opened: Result<_, IoError> = (|| {
                let window = if rtsps {
                    let window = TlsClassifyGuard::install(reader.api.clone(), || {
                        reader.interrupt.remaining()
                    })?;
                    reader.check()?;
                    window
                } else {
                    None
                };
                let rc = (reader.api.avformat_open_input)(
                    &mut reader.fmt,
                    address.as_ptr(),
                    std::ptr::null(),
                    (&mut options as *mut *mut AVDictionary).cast(),
                );
                let tls = window
                    .as_ref()
                    .map_or(TlsLogClass::None, TlsClassifyGuard::class);
                Ok((rc, tls))
            })();
            (reader.api.av_dict_free)(&mut options);
            let (rc, tls) = opened?;
            reader.interrupt.result(rc, tls)?;
            reader.interrupt.result(
                (reader.api.avformat_find_stream_info)(reader.fmt, std::ptr::null_mut()),
                TlsLogClass::None,
            )?;
            let index = (reader.api.av_find_best_stream)(
                reader.fmt,
                AVMEDIA_TYPE_VIDEO,
                -1,
                -1,
                std::ptr::null_mut(),
                0,
            );
            if index < 0
                || index as u32 >= (*reader.fmt).nb_streams
                || (*reader.fmt).streams.is_null()
            {
                return Err(IoError::Unsupported);
            }
            let stream = *(*reader.fmt).streams.add(index as usize);
            if stream.is_null() || (*stream).codecpar.is_null() {
                return Err(IoError::Invalid);
            }
            let params = &*(*stream).codecpar;
            let name = (reader.api.avcodec_get_name)(params.codec_id);
            if name.is_null() {
                return Err(IoError::Unsupported);
            }
            // FFmpeg大版本可能删除枚举项，不能把旧版HEVC数值173当永久合同。
            let codec = match std::ffi::CStr::from_ptr(name).to_bytes() {
                b"h264" => 1,
                b"hevc" => 2,
                b"mjpeg" => 4,
                _ => return Err(IoError::Unsupported),
            };
            if params.width <= 0 || params.height <= 0 {
                return Err(IoError::Invalid);
            }
            let extra = if params.extradata_size > 0 {
                if params.extradata.is_null() || params.extradata_size as usize > MAX_PACKET {
                    return Err(IoError::Resource);
                }
                std::slice::from_raw_parts(params.extradata, params.extradata_size as usize)
            } else {
                &[]
            };
            reserve(extra.len().checked_mul(8).ok_or(IoError::Resource)?)?;
            reader.framing = Framing::new(codec, extra)?;
            let timebase = (*stream.cast::<StreamPrefix>()).time_base;
            if timebase.num <= 0 || timebase.den <= 0 {
                return Err(IoError::Unsupported);
            }
            let duration = (*stream.cast::<StreamPrefix>()).duration;
            if duration >= 0 {
                reader.duration_ms = duration
                    .saturating_mul(1000)
                    .saturating_mul(i64::from(timebase.num))
                    / i64::from(timebase.den);
            }
            let rate = (reader.api.av_guess_frame_rate)(reader.fmt, stream, std::ptr::null_mut());
            reader.info = StreamInfo {
                codec,
                // 负/零声明（恶意 SDP 头）按未知 0 处理，不得经 as u32 变成巨值
                //（L2 审计 2026-11-01：下游虽有再校验，探测/事件元数据不得短暂异常）。
                width: params.width.max(0) as u32,
                height: params.height.max(0) as u32,
                fps: if rate.num > 0 && rate.den > 0 {
                    f64::from(rate.num) / f64::from(rate.den)
                } else {
                    -1.0
                },
                // 时基同理：非正值（含 AVRational 未知 0/0）按 0 交下游校验拒绝。
                time_base_num: timebase.num.max(0) as u32,
                time_base_den: timebase.den.max(0) as u32,
                extradata: reader.framing.parameters.clone(),
            };
            reader.stream = index;
            reader.packet = (reader.api.av_packet_alloc)();
            if reader.packet.is_null() {
                return Err(IoError::Resource);
            }
        }
        reader.check()?;
        Ok(reader)
    }
    pub fn info(&self) -> &StreamInfo {
        &self.info
    }
    pub fn duration_ms(&self) -> i64 {
        self.duration_ms
    }
    /// 文件模式按时间戳定位关键帧；流模式和无法定位的容器返回 Unsupported。
    pub fn seek(&mut self, target_ms: i64, backward: bool) -> Result<(), IoError> {
        if !self.file || self.info.time_base_num == 0 || self.info.time_base_den == 0 {
            return Err(IoError::Unsupported);
        }
        let target = target_ms.max(0);
        let target = if self.duration_ms >= 0 {
            target.min(self.duration_ms)
        } else {
            target
        };
        let ts = target.saturating_mul(i64::from(self.info.time_base_den))
            / (i64::from(self.info.time_base_num) * 1000);
        self.interrupt.deadline.set(
            Instant::now()
                .checked_add(self.timeout)
                .ok_or(IoError::Invalid)?,
        );
        self.check()?;
        // avformat_seek_file uses the timestamp bounds for direction; its backward flag is ignored.
        // SAFETY: the format context belongs exclusively to this reader.
        let rc = unsafe {
            (self.api.avformat_seek_file)(
                self.fmt,
                self.stream,
                if backward { i64::MIN } else { ts },
                ts,
                if backward { ts } else { i64::MAX },
                0,
            )
        };
        if rc != 0 {
            return Err(IoError::Unsupported);
        }
        unsafe {
            (self.api.avformat_flush)(self.fmt);
        }
        self.file_first = true;
        Ok(())
    }
    /// 当前SDK配置Vec的保留容量；不含原生库、allocator和协议对象开销。
    pub fn retained_buffer_bytes(&self) -> usize {
        self.info
            .extradata
            .capacity()
            .saturating_add(self.framing.parameters.capacity())
    }
    pub fn read_packet(&mut self) -> Result<Option<Packet>, IoError> {
        self.read_packet_with_budget(|_| Ok(()))
    }
    /// 每个视频包在framing分配前预留；成功后仍须覆盖输出容量和Reader保留配置。
    /// 失败也可能保留更新后的配置，额度不能先于Reader释放。
    pub fn read_packet_with_budget(
        &mut self,
        mut reserve: impl FnMut(usize) -> Result<(), IoError>,
    ) -> Result<Option<Packet>, IoError> {
        self.interrupt.deadline.set(
            Instant::now()
                .checked_add(self.timeout)
                .ok_or(IoError::Invalid)?,
        );
        loop {
            self.check()?;
            // SAFETY：packet 为有效独占 AVPacket，每个分支在再次读取前 unref。
            let rc = unsafe { (self.api.av_read_frame)(self.fmt, self.packet) };
            if rc == AVERROR_EOF {
                unsafe {
                    (self.api.av_packet_unref)(self.packet);
                }
                return Ok(None);
            }
            if rc == AVERROR_EAGAIN {
                unsafe {
                    (self.api.av_packet_unref)(self.packet);
                }
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            if let Err(error) = self.interrupt.result(rc, TlsLogClass::None) {
                unsafe {
                    (self.api.av_packet_unref)(self.packet);
                }
                return Err(error);
            }
            let result = unsafe {
                let packet = &*self.packet;
                if packet.stream_index != self.stream {
                    None
                } else if packet.size <= 0 || packet.data.is_null() {
                    Some(Err(IoError::Invalid))
                } else if packet.size as usize > MAX_PACKET {
                    Some(Err(IoError::Resource))
                } else {
                    let bytes = std::slice::from_raw_parts(packet.data, packet.size as usize);
                    let mut keyframe = packet.flags & AV_PKT_FLAG_KEY != 0;
                    if self.file_first {
                        keyframe = true;
                        self.file_first = false;
                    }
                    let converted = self
                        .framing
                        .workspace_bytes(bytes, self.info.codec, self.info.extradata.capacity())
                        .and_then(&mut reserve)
                        .and_then(|()| self.framing.packet(bytes, keyframe, self.info.codec));
                    if self.info.extradata != self.framing.parameters {
                        self.info.extradata.clone_from(&self.framing.parameters);
                    }
                    Some(converted.map(|data| Packet {
                        data,
                        pts: packet.pts,
                        dts: packet.dts,
                        keyframe,
                    }))
                }
            };
            unsafe {
                (self.api.av_packet_unref)(self.packet);
            }
            if let Some(result) = result {
                self.check()?;
                return result.map(Some);
            }
        }
    }
    fn check(&self) -> Result<(), IoError> {
        self.interrupt.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_prioritizes_interrupt_and_specific_codes_over_tls_logs() {
        let now = Instant::now();
        let state = Interrupt {
            stop: Arc::new(AtomicBool::new(true)),
            deadline: Cell::new(now),
        };
        let tls = TlsLogClass::Untrusted;
        assert_eq!(state.result(0, tls), Err(IoError::Closed));
        state.stop.store(false, Ordering::Release);
        assert_eq!(state.result(-825242872, tls), Err(IoError::Timeout));
        state.deadline.set(now + Duration::from_secs(30));

        for (rc, class, expected) in [
            (0, tls, Ok(())),
            (1, tls, Ok(())),
            (-825242872, tls, Err(IoError::Auth)),
            (-858797304, tls, Err(IoError::Auth)),
            (-110, tls, Err(IoError::Timeout)),
            (-10060, tls, Err(IoError::Timeout)),
            (-1, tls, Err(IoError::Tls(TlsReason::UntrustedIssuer))),
            (
                -1,
                TlsLogClass::HostnameMismatch,
                Err(IoError::Tls(TlsReason::HostnameMismatch)),
            ),
            (
                -1,
                TlsLogClass::Handshake,
                Err(IoError::Tls(TlsReason::Handshake)),
            ),
            (-1, TlsLogClass::None, Err(IoError::Network)),
        ] {
            assert_eq!(state.result(rc, class), expected, "{rc} / {class:?}");
        }
    }
}
