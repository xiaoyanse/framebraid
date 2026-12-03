//! avformat 输出封装：MP4 存档与 FLV/RTMP 推流共用同一 muxer 封装。
use super::encode::{EncodeError, Encoder, EncoderSettings};
use super::ffmpeg_lib::FfmpegApi;
use super::ffmpeg_sys::*;
use super::rtsp::{interrupt_cb, InterruptState};
use std::ffi::{c_int, CStr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// 输出格式：MP4 存档或 FLV 推流（RTMP 承载）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuxFormat {
    Mp4,
    Flv,
}

impl MuxFormat {
    fn name(self) -> &'static CStr {
        match self {
            Self::Mp4 => c"mp4",
            Self::Flv => c"flv",
        }
    }
}

/// 封装失败分类：Io 表示底层连接可重建（推流重连语义），其余为终态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuxError {
    Encode(EncodeError),
    Config(&'static str),
    Library(&'static str),
    Ffmpeg(c_int),
    Io(c_int),
    /// 连接/重连总预算耗尽或停止信号取消（推流专用；不再无限放大阻塞）。
    Timeout,
}

impl From<EncodeError> for MuxError {
    fn from(value: EncodeError) -> Self {
        Self::Encode(value)
    }
}

/// FFmpeg 找不到指定名字的输出格式时回此码。
const AVERROR_EINVAL: c_int = -22;

/// 幂等网络初始化（RTMP 需要）。
fn network_init(api: &FfmpegApi) {
    static NETWORK: OnceLock<()> = OnceLock::new();
    NETWORK.get_or_init(|| {
        // SAFETY：幂等初始化。
        unsafe { (api.avformat_network_init)() };
    });
}

/// 重连退避：1s×2^n 封顶 30s。
pub fn backoff_delay_ms(attempt: u32) -> u64 {
    (1000u64 << attempt.min(5)).min(30_000)
}

/// 推流最大重连次数（超过后会话报错，合同语义）。
pub const STREAM_MAX_RETRIES: u32 = 5;

/// 推流单段 IO（连接/写头/写帧/关闭 flush）中断等待，与解码侧 IO_DEADLINE 对齐。
/// 经 avio_open2 安装到网络 URLContext（avio_open 不传 callback，网络 IO 不可中断）。
pub const STREAM_IO_DEADLINE: Duration = Duration::from_secs(5);

/// 推流连接/重连总预算（含退避等待）：超过返回 Timeout，宿主不再被长时间阻塞。
pub const STREAM_CONNECT_BUDGET_MS: u64 = 15_000;

pub struct Muxer {
    api: Arc<FfmpegApi>,
    fmt: *mut AVFormatContext,
    stream: *mut AVStream,
    enc: Encoder,
    stream_tb: AVRational,
    connected: bool,
    finished: bool,
    /// 本封装器实例累计写入的编码包载荷字节（不含容器/协议开销；观测值）。
    bytes_written: u64,
    /// 推流连接的中断状态盒（opaque 指向其内容；随 Muxer 存活到 fmt 释放）。
    _interrupt: Option<Box<InterruptState>>,
}

// SAFETY：FFmpeg 上下文只在 &mut self 方法内访问。
unsafe impl Send for Muxer {}

impl Muxer {
    /// 阶段一（无 IO）：输出上下文 + 视频流 + 编码器参数拷贝。
    pub fn create(
        api: Arc<FfmpegApi>,
        settings: EncoderSettings,
        format: MuxFormat,
    ) -> Result<Self, MuxError> {
        let settings = settings.normalized().map_err(MuxError::Config)?;
        network_init(&api);
        let mut fmt: *mut AVFormatContext = std::ptr::null_mut();
        // SAFETY：fmt 归本对象所有；格式名与目标仅作输出格式解析。
        let rc = unsafe {
            (api.avformat_alloc_output_context2)(
                &mut fmt,
                std::ptr::null(),
                format.name().as_ptr(),
                std::ptr::null(),
            )
        };
        if rc == AVERROR_EINVAL {
            return Err(MuxError::Library("media.ffmpegMuxerMissing"));
        }
        if rc < 0 || fmt.is_null() {
            return Err(MuxError::Ffmpeg(rc));
        }
        let global_header =
            unsafe { (*(*fmt).oformat.cast::<AVOutputFormat>()).flags & AVFMT_GLOBALHEADER != 0 };
        let enc = Encoder::new(api.clone(), settings, global_header).map_err(|error| unsafe {
            (api.avformat_free_context)(fmt);
            MuxError::Encode(error)
        })?;
        // SAFETY：流归 fmt 所有；codec 指针来自运行库注册表。
        let stream = unsafe { (api.avformat_new_stream)(fmt, enc.raw_codec()) };
        if stream.is_null() {
            unsafe { (api.avformat_free_context)(fmt) };
            return Err(MuxError::Ffmpeg(12));
        }
        unsafe {
            let rc = (api.avcodec_parameters_from_context)((*stream).codecpar, enc.raw_ctx());
            if rc < 0 {
                (api.avformat_free_context)(fmt);
                return Err(MuxError::Ffmpeg(rc));
            }
        }
        Ok(Self {
            api,
            fmt,
            stream,
            enc,
            stream_tb: AVRational { num: 0, den: 0 },
            connected: false,
            finished: false,
            bytes_written: 0,
            _interrupt: None,
        })
    }

    /// 阶段二：打开文件并写头。
    pub fn connect_file(&mut self, path: &CStr) -> Result<(), MuxError> {
        self.connect(path, None)
    }

    /// 阶段二：连接网络端点并写头（RTMP 握手发生在此步）。
    /// 单段 IO 受 deadline 中断（拒连/黑洞等失败在 5s 内暴露，不无限占住调用线程），
    /// 且经 avio_open2 把同一回调装进网络 URLContext——握手/写入/关闭 flush 均可中断；
    /// `budget_end` 为连接总预算终点：单段截止取 min(起算+5s, 预算终点)，不超预算占线程。
    /// 连接错误保持 Io 类交由上层在总预算内退避重连；仅停止信号归一 Timeout。
    pub fn connect_stream(
        &mut self,
        url: &CStr,
        stop: Option<&AtomicBool>,
        budget_end: Option<Instant>,
    ) -> Result<(), MuxError> {
        let stop_ptr = stop.map_or(std::ptr::null(), std::ptr::from_ref);
        let interrupt = Box::new(InterruptState {
            deadline: std::cell::Cell::new(Instant::now() + STREAM_IO_DEADLINE),
            stop: stop_ptr,
        });
        // SAFETY：fmt 有效；opaque 指向随 Muxer 存活的 Box 内容（地址稳定）。
        unsafe {
            (*self.fmt).interrupt_callback = AVIOInterruptCB {
                callback: Some(interrupt_cb),
                opaque: std::ptr::from_ref(interrupt.as_ref())
                    .cast_mut()
                    .cast::<core::ffi::c_void>(),
            };
        }
        self._interrupt = Some(interrupt);
        self.refresh_io_deadline(budget_end);
        let result = self.connect(url, budget_end);
        let stopped = stop.is_some_and(|flag| flag.load(Ordering::Relaxed));
        if result.is_err() && stopped {
            return Err(MuxError::Timeout);
        }
        result
    }

    /// 单段 IO 截止刷新：连接段受总预算终点约束，其余段独立起算 5s。
    /// 无中断状态（存档文件路径）为空操作。
    fn refresh_io_deadline(&self, budget_end: Option<Instant>) {
        if let Some(state) = self._interrupt.as_ref() {
            let mut deadline = Instant::now() + STREAM_IO_DEADLINE;
            if let Some(end) = budget_end {
                deadline = deadline.min(end);
            }
            state.deadline.set(deadline);
        }
    }

    fn connect(&mut self, target: &CStr, budget_end: Option<Instant>) -> Result<(), MuxError> {
        if self.connected {
            return Err(MuxError::Config("camera.muxAlreadyConnected"));
        }
        let streaming = self._interrupt.is_some();
        unsafe {
            // 推流时与 fmt 的 interrupt_callback 同源（connect_stream 已安装）；
            // 存档文件无中断状态，传 NULL 保持 avio_open 既有语义。
            let int_cb = if streaming {
                &raw const (*self.fmt).interrupt_callback
            } else {
                std::ptr::null()
            };
            let rc = (self.api.avio_open2)(
                &raw mut (*self.fmt).pb,
                target.as_ptr(),
                AVIO_FLAG_WRITE,
                int_cb,
                std::ptr::null_mut(),
            );
            if rc < 0 {
                return Err(MuxError::Io(rc));
            }
            self.refresh_io_deadline(budget_end);
            let rc = (self.api.avformat_write_header)(self.fmt, std::ptr::null_mut());
            if rc < 0 {
                (self.api.avio_closep)(&raw mut (*self.fmt).pb);
                return Err(if self.is_network() {
                    MuxError::Io(rc)
                } else {
                    MuxError::Ffmpeg(rc)
                });
            }
            self.stream_tb = (*self.stream).time_base;
            self.connected = true;
        }
        Ok(())
    }

    fn is_network(&self) -> bool {
        let name = unsafe { (*(*self.fmt).oformat.cast::<AVOutputFormat>()).name };
        unsafe { std::ffi::CStr::from_ptr(name) }.to_bytes() == b"flv"
    }

    /// 编码一帧并写入封装器。
    ///
    /// # Safety
    /// `rgba` 须指向 `stride*(height-1) + width*4` 字节可读内存。
    pub unsafe fn write(&mut self, rgba: *const u8, stride: usize) -> Result<(), MuxError> {
        if !self.connected || self.finished {
            return Err(MuxError::Config("camera.muxNotConnected"));
        }
        let packets = unsafe { self.enc.encode_rgba(rgba, stride) }?;
        let enc_tb = self.enc.time_base();
        // 写帧段独立起算截止：对端停读（背压/黑洞）时 send 在预算内暴露，不无限阻塞。
        self.refresh_io_deadline(None);
        for packet in packets {
            if packet.data.is_empty() {
                continue;
            }
            // SAFETY：packet 归本次循环所有；data 借用 Vec，write_frame 内部按需拷贝。
            let mut pkt = unsafe { (self.api.av_packet_alloc)() };
            if pkt.is_null() {
                return Err(MuxError::Ffmpeg(12));
            }
            unsafe {
                (*pkt).data = packet.data.as_ptr() as *mut u8;
                (*pkt).size = packet.data.len() as c_int;
                (*pkt).pts = packet.pts;
                (*pkt).dts = packet.dts;
                (*pkt).duration = 1;
                if packet.keyframe {
                    (*pkt).flags |= AV_PKT_FLAG_KEY;
                }
                (*pkt).stream_index = (*self.stream).index;
                (self.api.av_packet_rescale_ts)(pkt, enc_tb, self.stream_tb);
                let rc = (self.api.av_interleaved_write_frame)(self.fmt, pkt);
                (self.api.av_packet_free)(&mut pkt);
                if rc < 0 {
                    return Err(if self.is_network() {
                        MuxError::Io(rc)
                    } else {
                        MuxError::Ffmpeg(rc)
                    });
                }
                self.bytes_written = self.bytes_written.wrapping_add(packet.data.len() as u64);
            }
        }
        Ok(())
    }

    /// 本实例累计写入的编码包载荷字节（重连换新实例后从零起算，跨代累计由上层折叠）。
    pub fn bytes_written(&self) -> u64 {
        self.bytes_written
    }

    /// 写 trailer 并关闭目标（存档文件此后可播放）。
    pub fn finish(&mut self) -> Result<(), MuxError> {
        if !self.connected || self.finished {
            return Err(MuxError::Config("camera.muxNotConnected"));
        }
        self.finished = true;
        unsafe {
            self.refresh_io_deadline(None);
            let rc = (self.api.av_write_trailer)(self.fmt);
            self.refresh_io_deadline(None);
            let closed = (self.api.avio_closep)(&raw mut (*self.fmt).pb);
            if rc < 0 {
                return Err(MuxError::Ffmpeg(rc));
            }
            if closed < 0 {
                return Err(MuxError::Io(closed));
            }
        }
        Ok(())
    }

    /// 关闭但不写 trailer（断线丢弃/推流会话终止）。
    /// 不刷新截止：已到期的截止或停止信号让 close flush 立即中断退出——
    /// 终止路径要快，不再给死连接新的阻塞窗口。
    pub fn abort(&mut self) {
        if self.finished {
            return;
        }
        self.finished = true;
        unsafe {
            if !(*self.fmt).pb.is_null() {
                (self.api.avio_closep)(&raw mut (*self.fmt).pb);
            }
        }
    }
}

impl Drop for Muxer {
    fn drop(&mut self) {
        if !self.finished {
            self.abort();
        }
        unsafe { (self.api.avformat_free_context)(self.fmt) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_and_caps_at_thirty_seconds() {
        assert_eq!(backoff_delay_ms(0), 1_000);
        assert_eq!(backoff_delay_ms(1), 2_000);
        assert_eq!(backoff_delay_ms(2), 4_000);
        assert_eq!(backoff_delay_ms(3), 8_000);
        assert_eq!(backoff_delay_ms(4), 16_000);
        assert_eq!(backoff_delay_ms(5), 30_000);
        assert_eq!(backoff_delay_ms(6), 30_000);
        assert_eq!(backoff_delay_ms(u32::MAX), 30_000);
    }

    fn stream_settings() -> EncoderSettings {
        EncoderSettings {
            width: 320,
            height: 240,
            bitrate_kbps: 1500,
            gop_size: 10,
            fps_num: 30,
            fps_den: 1,
        }
    }

    #[test]
    #[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）；CI无运行库环境跳过"]
    fn muxer_context_creation_for_mp4_and_rtmp_flv() {
        let dir = std::env::var("AM_RT_FFMPEG_DIR").expect("AM_RT_FFMPEG_DIR 未设置");
        let api = Arc::new(
            crate::media::ffmpeg_lib::FfmpegApi::load_from(std::path::Path::new(&dir))
                .expect("运行库装载失败"),
        );
        for format in [MuxFormat::Mp4, MuxFormat::Flv] {
            let mut muxer = Muxer::create(api.clone(), stream_settings(), format)
                .expect("muxer 上下文创建（无 IO 阶段）");
            assert_eq!(unsafe { (*muxer.stream).index }, 0);
            let par = unsafe { (*muxer.stream).codecpar };
            assert_eq!(unsafe { (*par).width }, 320);
            assert_eq!(unsafe { (*par).height }, 240);
            assert_eq!(unsafe { (*par).format }, AV_PIX_FMT_YUV420P);
            assert_ne!(unsafe { (*par).codec_id }, 0, "codec_id 应为 H264 非 NONE");
            assert!(
                unsafe { (*par).extradata_size } > 0,
                "GLOBAL_HEADER 格式下参数集应进 extradata"
            );
            let error = unsafe { muxer.write(std::ptr::null(), 0) }.unwrap_err();
            assert_eq!(error, MuxError::Config("camera.muxNotConnected"));
            assert_eq!(
                muxer.finish().unwrap_err(),
                MuxError::Config("camera.muxNotConnected")
            );
        }
    }
}
