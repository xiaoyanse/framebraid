//! RTSP 拉流底座（P08 1.1 技术门矩阵② + 2.1 持续拉流）：
//! 打开（TCP 传输 + 5s 网络超时）→ 单帧软解 → RGBA；持续拉流线程复用 open/probe/read 工具。
//! 硬解路径经 hardware_hwaccel 探测后由管线层装配，此处管拉流+解码+取帧链路。
mod probe;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::ffmpeg_lib::{api, FfmpegApi};
use super::ffmpeg_sys::*;
use crate::media::rtsp_error::open_error_from_rc;

pub use crate::media::rtsp_error::{OpenCategory, OpenError};

/// RGBA 解码帧（原 app-core media::hardware_hwaccel 定义，随拉流域迁入本 crate；
/// app-core 侧经 hardware_hwaccel 模块 re-export 保持既有路径）。
/// 解码产物：RGBA8 像素（驾驶舱/推理统一落点）。
#[derive(Clone, Debug)]
pub struct RgbaFrame {
    pub width: i32,
    pub height: i32,
    pub data: Vec<u8>,
}

/// 常驻包守卫（原 app-core media::decoder 定义）：av_packet_alloc 由 FFmpeg 按真实
/// 布局分配并清零——栈上构造手抄 AVPacket 缺尾部字段（opaque_ref 等），
/// send_packet 内部按真实大小读取会解引用栈垃圾（已实证段错误根因）。
pub struct PacketGuard(pub *mut AVPacket);
impl Drop for PacketGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            if let Ok(lib) = api() {
                // SAFETY：指针来自 packet_alloc 且未二次释放。
                unsafe { (lib.av_packet_free)(&mut self.0) };
            }
        }
    }
}

/// 解码器低延迟装配（原 app-core media::decoder 定义，RTSP 源 open2 前调用）：
/// LOW_DELAY 标志 + 单线程无帧级并行；thread_type 布局未抄入 ffmpeg_sys，
/// 经 AVClass 选项系统写入。
// 原为 app-core 内部函数（pub(crate) 不触发该 lint）：ctx 由内部受控调用点
// （decode_first_frame/decoder 装配）传入并拥有，随 crate 迁出放宽可见性不改语义
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn apply_low_latency(lib: &FfmpegApi, ctx: *mut AVCodecContext) -> Result<(), String> {
    let type_key = CString::new("thread_type").map_err(|_| "选项键非法".to_string())?;
    // SAFETY：ctx 来自 alloc_context3（av_class 在布局首位）；位域与选项写入后立即读回。
    unsafe {
        (*ctx).flags |= AV_CODEC_FLAG_LOW_DELAY;
        (*ctx).thread_count = 1;
        let rc = (lib.av_opt_set_int)(
            ctx.cast::<core::ffi::c_void>(),
            type_key.as_ptr(),
            0, // AV_THREAD_TYPE_NONE
            0,
        );
        if rc != 0 {
            return Err(format!("thread_type 设置失败: {}", lib.errstr(rc)));
        }
        if (*ctx).flags & AV_CODEC_FLAG_LOW_DELAY == 0 || (*ctx).thread_count != 1 {
            return Err("解码器低延迟参数读回不一致".into());
        }
    }
    Ok(())
}

/// 单段 IO（握手/探测/读帧）最长等待：超时经 interrupt 回调中断。
const IO_DEADLINE: Duration = Duration::from_secs(5);

/// 首帧解码独立总预算：持续收包却解不出完整帧时兜底（3×IO_DEADLINE）。
pub(crate) const FIRST_FRAME_BUDGET: Duration = Duration::from_secs(3 * IO_DEADLINE.as_secs());

/// 中断状态：deadline 限单段等待；stop 由租约释放触发立即中断阻塞 IO。
/// 存 Box（内容地址稳定），opaque 指针在 InputGuard 移动后仍有效。
pub(crate) struct InterruptState {
    pub(crate) deadline: std::cell::Cell<Instant>,
    pub(crate) stop: *const AtomicBool,
}

// SAFETY：stop 指向拉流线程持有的 SourceEntry.stop，生命周期覆盖 InputGuard。
unsafe impl Send for InterruptState {}

/// FFmpeg 中断回调：stop 置位或超 deadline 返回非 0。
pub(crate) unsafe extern "C" fn interrupt_cb(opaque: *mut core::ffi::c_void) -> core::ffi::c_int {
    // SAFETY：opaque 指向 InputGuard 持有的 Box<InterruptState>，仅 IO 同步调用期间触发。
    let state = unsafe { &*(opaque.cast::<InterruptState>()) };
    if !state.stop.is_null() && unsafe { (*state.stop).load(Ordering::Relaxed) } {
        return 1;
    }
    if Instant::now() >= state.deadline.get() {
        return 1;
    }
    0
}

/// 网络初始化幂等（首次调用方触发）。
fn network_init(lib: &super::ffmpeg_lib::FfmpegApi) {
    static NETWORK: OnceLock<()> = OnceLock::new();
    NETWORK.get_or_init(|| {
        // SAFETY：幂等初始化。
        unsafe { (lib.avformat_network_init)() };
    });
}

/// 视频流定位结果（codecpar 读数）。
pub struct VideoStream {
    pub stream_index: i32,
    pub width: i32,
    pub height: i32,
    pub codec_id: i32,
    /// 全局头（SDP sprop 参数集等）：持续解码器初始化必需（2.2）。
    pub extradata: Vec<u8>,
    /// 流帧率（2.3 预算表数据点）；探测失败为 None。
    pub fps: Option<f64>,
}

/// 读出的压缩包（data 为拷贝，FFmpeg packet 复用前已 unref）。
pub struct RawPacket {
    pub pts: i64,
    pub dts: i64,
    pub keyframe: bool,
    pub data: Vec<u8>,
}

/// 打开的输入源：RAII 关闭输入并释放常驻 packet。
pub struct InputGuard {
    fmt: *mut AVFormatContext,
    pkt: *mut AVPacket,
    interrupt: std::boxed::Box<InterruptState>,
    opened: bool,
    video_deadline: Option<Instant>,
}

impl InputGuard {
    /// 仅流信息探测使用独立窗口，读包窗口由目标视频进度控制。
    fn refresh_deadline(&self) {
        self.interrupt.deadline.set(Instant::now() + IO_DEADLINE);
    }

    /// 打开参数读回快照（flags/probesize/max_analyze_duration/max_delay，测试与排障证据）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn open_option_state(&self) -> (i32, i64, i64, i32) {
        // SAFETY：fmt 来自 open 成功路径。
        unsafe {
            (
                (*self.fmt).flags,
                (*self.fmt).probesize,
                (*self.fmt).max_analyze_duration,
                (*self.fmt).max_delay,
            )
        }
    }
}

struct OptionsGuard(*mut AVDictionary, &'static FfmpegApi);

impl Drop for OptionsGuard {
    fn drop(&mut self) {
        // SAFETY：字典槽始终指向 FFmpeg 留给调用方的未消费选项，允许 NULL。
        unsafe { (self.1.av_dict_free)(&mut self.0) }
    }
}

impl Drop for InputGuard {
    fn drop(&mut self) {
        if !self.pkt.is_null() {
            if let Ok(lib) = api() {
                // SAFETY：指针来自 packet_alloc 且未二次释放。
                unsafe { (lib.av_packet_free)(&mut self.pkt) };
            }
        }
        if !self.fmt.is_null() {
            if let Ok(lib) = api() {
                // SAFETY：Drop 完成后才释放 interrupt。未打开的上下文只释放分配。
                unsafe {
                    if self.opened {
                        (lib.avformat_close_input)(&mut self.fmt)
                    } else {
                        (lib.avformat_free_context)(self.fmt)
                    }
                }
            }
        }
    }
}

/// RTSP host:port 预解析：TcpStream 5s 探测（仅远程主机）。
/// FFmpeg Windows 构建的 tcp timeout 选项在 connect 阶段误报 ETIMEDOUT（实测），
/// connect 快速失败由 Rust 侧承担，FFmpeg 侧用 interrupt 回调管握手与读超时；
/// localhost 豁免探测：单会话 listen 源（测试用）会被探测连接占掉 accept。
fn probe_tcp_reachable(url: &str, stop: *const AtomicBool) -> Result<(), OpenError> {
    let Some(rest) = url.strip_prefix("rtsp://") else {
        return Ok(()); // 本地文件等非 RTSP 源不探测
    };
    let authority = rest.split('/').next().unwrap_or(rest);
    // 容错 URL 内嵌凭据（契约禁止，但探测不应因此 panic）
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !authority.ends_with(']') => (
            host.to_string(),
            port.parse::<u16>()
                .map_err(|_| OpenError::invalid("端口非法"))?,
        ),
        _ => (authority.to_string(), 554),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost")
        || host.starts_with("127.")
        || host.eq_ignore_ascii_case("::1")
    {
        return Ok(());
    }
    let host = host.to_owned();
    probe::run(stop, move |deadline, abandoned| {
        use std::net::ToSocketAddrs;
        let mut addresses = (host, port)
            .to_socket_addrs()
            .map_err(|e| OpenError::network(format!("主机解析失败: {e}")))?;
        let Some(address) = addresses.next() else {
            return Err(OpenError::network("主机无可用地址"));
        };
        if abandoned.load(Ordering::Acquire) {
            return Err(probe::cancelled());
        }
        let remaining = probe::remaining(deadline)?;
        std::net::TcpStream::connect_timeout(&address, remaining)
            .map_err(|e| OpenError::from_io("TCP 预连接失败", &e))?;
        Ok(())
    })
}

/// RTSP 源判定（打开选项与生效校验共用同一分源口径）。
fn is_rtsp_url(url: &str) -> bool {
    url.starts_with("rtsp://")
}

/// RTSP 源低延迟打开参数全集（复刻参考 read_frames input_params，子进程/进程内同源）：
/// fmt 层（fflags/probesize/analyzeduration/max_delay）+ rtsp 私有（transport/reorder_queue_size）。
/// 生效位置：fmt 级选项由 avformat_open_input 消费后写 fmt_ctx 字段；
/// reorder_queue_size 是 rtsp demuxer 私有选项，仅 RTSP 源消费。
/// 本地文件源不带本清单（nobuffer 使探测读掉的包不可回放，文件丢首包），
/// 文件源选项复用 sdk_io::open_options 单源的 FILE 清单。
const OPEN_OPTIONS: [(&str, &str); 6] = [
    ("rtsp_transport", "tcp"),
    ("fflags", "nobuffer"),
    ("probesize", "32"),
    ("analyzeduration", "0"),
    ("max_delay", "0"),
    ("reorder_queue_size", "0"),
];

/// 打开参数生效验证（按源分表）：RTSP 源验 fmt 层四项 + 专属项 dict 消费；
/// 文件源验 nobuffer 未置位且其余项读回等于 FILE 清单值（漂移即失败，fail fast）。
fn verify_open_options(
    lib: &super::ffmpeg_lib::FfmpegApi,
    fmt_ctx: *mut AVFormatContext,
    dict: *mut AVDictionary,
    url: &str,
) -> Result<(), OpenError> {
    // SAFETY：fmt_ctx 来自 open 成功路径；dict 释放前只读。
    let (flags, probesize, analyzed, max_delay) = unsafe {
        (
            (*fmt_ctx).flags,
            (*fmt_ctx).probesize,
            (*fmt_ctx).max_analyze_duration,
            (*fmt_ctx).max_delay,
        )
    };
    let is_rtsp = is_rtsp_url(url);
    if is_rtsp {
        if flags & AVFMT_FLAG_NOBUFFER == 0 {
            return Err(OpenError::unsupported("低延迟选项未生效: fflags=nobuffer"));
        }
        if probesize <= 0 || probesize > 32 {
            return Err(OpenError::unsupported_value(
                "低延迟选项未生效: probesize=",
                probesize,
            ));
        }
        if analyzed > 0 {
            return Err(OpenError::unsupported_value(
                "低延迟选项未生效: analyzeduration=",
                analyzed,
            ));
        }
        if max_delay != 0 {
            return Err(OpenError::unsupported_value(
                "低延迟选项未生效: max_delay=",
                max_delay,
            ));
        }
        // rtsp 专属项：RTSP 源必须被 demuxer 消费（留在 dict = 未生效）
        for key in ["rtsp_transport", "reorder_queue_size"] {
            let key_c = CString::new(key).map_err(|_| OpenError::invalid("选项键非法"))?;
            // SAFETY：dict 为本函数创建的有效字典；返回项指向 dict 内部存储。
            let leftover = unsafe { (lib.av_dict_get)(dict, key_c.as_ptr(), std::ptr::null(), 0) };
            if !leftover.is_null() {
                return Err(OpenError::unsupported_value(
                    "低延迟选项未被 RTSP 源消费: ",
                    key,
                ));
            }
        }
    } else {
        if flags & AVFMT_FLAG_NOBUFFER != 0 {
            return Err(OpenError::unsupported(
                "文件源不应带低延迟选项: fflags=nobuffer",
            ));
        }
        for (key, value) in super::sdk_io::open_options::open_options(true) {
            let name = key.to_str().map_err(|_| OpenError::invalid("选项键非法"))?;
            let want: i64 = match name {
                "probesize" | "analyzeduration" | "max_delay" => value
                    .to_str()
                    .map_err(|_| OpenError::invalid("选项值非法"))?
                    .parse()
                    .map_err(|_| OpenError::invalid(format!("文件源清单值非法: {name}")))?,
                _ => continue,
            };
            let read_back = match name {
                "probesize" => probesize,
                "analyzeduration" => analyzed,
                _ => i64::from(max_delay),
            };
            if read_back != want {
                return Err(OpenError::unsupported(format!(
                    "文件源打开选项漂移: {name}={read_back} 应为 {want}"
                )));
            }
        }
    }
    Ok(())
}

/// 打开 RTSP/文件源：TCP 传输 + 低延迟参数全集 + interrupt 中断（deadline/stop）。
/// `stop` 指向租约释放标志（可为 null：一次性调用无停机需求）。
pub fn open_input(url: &str, stop: *const AtomicBool) -> Result<InputGuard, OpenError> {
    probe::check_stop(stop)?;
    // 方案段白名单：加密/HTTP 形态在入口拒绝，不交给 FFmpeg；单字母段是盘符写法。
    if let Some((scheme, _)) = url.split_once("://") {
        if scheme.len() > 1 && !scheme.eq_ignore_ascii_case("rtsp") {
            return Err(OpenError::unsupported(
                "不支持的源地址方案：只接受 rtsp:// 与本地文件路径",
            ));
        }
    }
    let lib = api().map_err(|c| OpenError::unsupported(c.to_string()))?;
    network_init(lib);
    probe_tcp_reachable(url, stop)?;
    let url_c = CString::new(url).map_err(|_| OpenError::invalid("URL 含非法字节"))?;
    // interrupt 状态在 alloc 前建好（opaque 指向 Box 内容，移动安全）
    let interrupt = std::boxed::Box::new(InterruptState {
        deadline: std::cell::Cell::new(Instant::now() + IO_DEADLINE),
        stop,
    });
    // SAFETY：dict 空初始；set 仅写入选项键值。
    let mut dict = OptionsGuard(std::ptr::null_mut(), lib);
    if is_rtsp_url(url) {
        for (key, value) in OPEN_OPTIONS {
            let key = CString::new(key).map_err(|_| OpenError::invalid("选项键非法"))?;
            let value = CString::new(value).map_err(|_| OpenError::invalid("选项值非法"))?;
            // SAFETY：dict 指针有效，键值 NUL 结尾。
            let rc = unsafe { (lib.av_dict_set)(&mut dict.0, key.as_ptr(), value.as_ptr(), 0) };
            if rc != 0 {
                return Err(OpenError::resource_value(
                    "设置打开选项失败: ",
                    lib.errstr(rc),
                ));
            }
        }
    } else {
        for &(key, value) in super::sdk_io::open_options::open_options(true) {
            // SAFETY：dict 指针有效，键值为 CStr（NUL 结尾）。
            let rc = unsafe { (lib.av_dict_set)(&mut dict.0, key.as_ptr(), value.as_ptr(), 0) };
            if rc != 0 {
                return Err(OpenError::resource_value(
                    "设置打开选项失败: ",
                    lib.errstr(rc),
                ));
            }
        }
    }
    // SAFETY：分配成功后立即由 InputGuard 接管。
    let fmt_ctx = unsafe { (lib.avformat_alloc_context)() };
    if fmt_ctx.is_null() {
        return Err(OpenError::resource("avformat_alloc_context 失败"));
    }
    // SAFETY：fmt_ctx 有效；opaque 指向本函数 Box（内容地址稳定）。
    unsafe {
        (*fmt_ctx).interrupt_callback = AVIOInterruptCB {
            callback: Some(interrupt_cb),
            opaque: std::ptr::from_ref(interrupt.as_ref())
                .cast_mut()
                .cast::<core::ffi::c_void>(),
        };
    }
    let mut input = InputGuard {
        fmt: fmt_ctx,
        pkt: std::ptr::null_mut(),
        interrupt,
        opened: false,
        video_deadline: None,
    };
    // SAFETY：直接传递守卫中的槽，失败时 FFmpeg 释放并置空，避免保留旧指针。
    let rc = unsafe {
        (lib.avformat_open_input)(
            &mut input.fmt,
            url_c.as_ptr(),
            std::ptr::null(),
            std::ptr::from_mut(&mut dict.0).cast::<*mut core::ffi::c_void>(),
        )
    };
    if rc != 0 || input.fmt.is_null() {
        return Err(open_error_from_rc(
            rc,
            format!("打开输入失败: {}", lib.errstr(rc)),
            stop,
        ));
    }
    input.opened = true;
    verify_open_options(lib, input.fmt, dict.0, url)?;
    // SAFETY：分配结果直接交由 input 释放。
    input.pkt = unsafe { (lib.av_packet_alloc)() };
    if input.pkt.is_null() {
        return Err(OpenError::resource("av_packet_alloc 失败"));
    }
    Ok(input)
}

impl InputGuard {
    /// 探测流信息并定位最佳视频流。
    pub fn probe_video(&self) -> Result<VideoStream, String> {
        let lib = api().map_err(|c| c.to_string())?;
        self.refresh_deadline();
        // 仅回退探测期间扩展预算，完成后恢复低延迟参数。
        // SAFETY：fmt 由本守卫独占，探测同步执行。
        let (old_size, old_duration) = unsafe {
            let old = ((*self.fmt).probesize, (*self.fmt).max_analyze_duration);
            (*self.fmt).probesize = 262_144;
            (*self.fmt).max_analyze_duration = 500_000;
            old
        };
        let rc = unsafe { (lib.avformat_find_stream_info)(self.fmt, std::ptr::null_mut()) };
        unsafe {
            (*self.fmt).probesize = old_size;
            (*self.fmt).max_analyze_duration = old_duration;
        }
        if rc != 0 {
            return Err(format!("流信息探测失败: {}", lib.errstr(rc)));
        }
        // SAFETY：fmt 有效；返回流序号或负错误码。
        let stream_index = unsafe {
            (lib.av_find_best_stream)(
                self.fmt,
                AVMEDIA_TYPE_VIDEO,
                -1,
                -1,
                std::ptr::null_mut(),
                0,
            )
        };
        if stream_index < 0 {
            return Err(format!("无视频流: {}", lib.errstr(stream_index)));
        }
        // SAFETY：stream_index 经 find_best_stream 校验在界内。
        let stream = unsafe { *(*self.fmt).streams.add(stream_index as usize) };
        if stream.is_null() {
            return Err("视频流指针无效".into());
        }
        // SAFETY：stream 由 avformat 管理，codecpar 在布局前部。
        let codecpar = unsafe { (*stream).codecpar };
        if codecpar.is_null() {
            return Err("流参数缺失".into());
        }
        // SAFETY：codecpar 有效；读取字段在已抄前缀内。
        let par = unsafe { &*codecpar };
        let extradata = if !par.extradata.is_null() && par.extradata_size > 0 {
            // SAFETY：extradata 指向 size 字节有效内存。
            unsafe {
                std::slice::from_raw_parts(par.extradata, par.extradata_size as usize).to_vec()
            }
        } else {
            Vec::new()
        };
        // fps 走 av_guess_frame_rate 官方 API（avg 优先回退 r_frame_rate）：
        // 手抄 AVStream 布局到该字段无法按 vendor 头文件核对（本地无 include），ABI 安全优先
        let rate = unsafe { (lib.av_guess_frame_rate)(self.fmt, stream, std::ptr::null_mut()) };
        let fps = (rate.den > 0 && rate.num >= 0).then(|| rate.num as f64 / rate.den as f64);
        Ok(VideoStream {
            stream_index,
            width: par.width,
            height: par.height,
            codec_id: par.codec_id,
            extradata,
            fps,
        })
    }

    /// 头直读全部视频流（批 1.3 编码探测）：SDP 源 open 后即可读 codecpar，
    /// 不触发 find_stream_info 全流分析（ffprobe 读流头语义）；非 SDP 源返回空由调用方回退。
    pub fn probe_streams_header(&self) -> Vec<VideoStream> {
        let Ok(lib) = api() else {
            return Vec::new();
        };
        // SAFETY：fmt 来自 open 成功路径；count 在 streams 数组界内。
        let count = unsafe { (*self.fmt).nb_streams } as usize;
        let streams = unsafe { (*self.fmt).streams };
        let mut out = Vec::new();
        for index in 0..count {
            // SAFETY：index < nb_streams。
            let stream = unsafe { *streams.add(index) };
            if stream.is_null() {
                continue;
            }
            // SAFETY：stream 由 avformat 管理，codecpar 在布局前部。
            let codecpar = unsafe { (*stream).codecpar };
            if codecpar.is_null() {
                continue;
            }
            // SAFETY：codecpar 有效；codec_type/codec_id/尺寸在已抄前缀内。
            let par = unsafe { &*codecpar };
            if par.codec_type != AVMEDIA_TYPE_VIDEO {
                continue;
            }
            let extradata = if !par.extradata.is_null() && par.extradata_size > 0 {
                // SAFETY：extradata 指向 size 字节有效内存。
                unsafe {
                    std::slice::from_raw_parts(par.extradata, par.extradata_size as usize).to_vec()
                }
            } else {
                Vec::new()
            };
            // SAFETY：stream 来自 streams 数组；帧率官方 API 读取。
            let rate = unsafe { (lib.av_guess_frame_rate)(self.fmt, stream, std::ptr::null_mut()) };
            let fps = (rate.den > 0 && rate.num >= 0).then(|| rate.num as f64 / rate.den as f64);
            out.push(VideoStream {
                stream_index: unsafe { (*stream).index },
                width: par.width,
                height: par.height,
                codec_id: par.codec_id,
                extradata,
                fps,
            });
        }
        out
    }

    /// 读下一个视频包；非视频流包跳过返回 None；EOF/网络错误返回 Err。
    pub fn read_video_packet(&mut self, stream_index: i32) -> Result<Option<RawPacket>, String> {
        self.read_typed(stream_index, None)
            .map_err(|e| e.to_string())
    }

    /// 设定本次读包截止：单次读窗口与首帧总预算（budget）取更早者。
    /// budget 为 None 时保持常驻读包既有语义（只看窗口）。
    fn begin_video_read(&mut self, now: Instant, budget: Option<Instant>) -> Result<(), OpenError> {
        let window = *self.video_deadline.get_or_insert_with(|| now + IO_DEADLINE);
        let deadline = budget.map_or(window, |budget| window.min(budget));
        self.interrupt.deadline.set(deadline);
        check_video_wait(&self.interrupt, now)
    }

    fn read_typed(
        &mut self,
        stream_index: i32,
        budget: Option<Instant>,
    ) -> Result<Option<RawPacket>, OpenError> {
        let lib = api().map_err(|c| OpenError::other(c.to_string()))?;
        self.begin_video_read(Instant::now(), budget)?;
        // SAFETY：fmt/pkt 有效。
        let rc = unsafe { (lib.av_read_frame)(self.fmt, self.pkt) };
        if let Err(e) = check_video_wait(&self.interrupt, Instant::now()) {
            if rc == 0 {
                // SAFETY：超时或取消与成功读包竞态时仍须归还该包。
                unsafe { (lib.av_packet_unref)(self.pkt) };
            }
            return Err(e);
        }
        if rc != 0 {
            return Err(open_error_from_rc(
                rc,
                format!("读包失败: {}", lib.errstr(rc)),
                self.interrupt.stop,
            ));
        }
        // SAFETY：pkt 已由 read_frame 填充。
        let pkt = unsafe { &*self.pkt };
        if pkt.stream_index != stream_index {
            // SAFETY：包复用前重置。
            unsafe { (lib.av_packet_unref)(self.pkt) };
            return Ok(None);
        }
        let keyframe = pkt.flags & AV_PKT_FLAG_KEY != 0;
        let size = pkt.size.max(0) as usize;
        let data = if size > 0 && !pkt.data.is_null() {
            // SAFETY：data 指向 size 字节有效内存；拷贝后立即 unref 复用包。
            let bytes = unsafe { std::slice::from_raw_parts(pkt.data, size) }.to_vec();
            bytes
        } else {
            Vec::new()
        };
        let raw = RawPacket {
            pts: pkt.pts,
            dts: pkt.dts,
            keyframe,
            data,
        };
        // SAFETY：包复用前重置（data 已拷贝）。
        unsafe { (lib.av_packet_unref)(self.pkt) };
        if !raw.data.is_empty() {
            self.video_deadline = None;
        }
        Ok(Some(raw))
    }
}

/// 打开 RTSP/文件源并解码首个视频帧为 RGBA。
pub fn decode_first_frame(url: &str) -> Result<RgbaFrame, OpenError> {
    let lib = api().map_err(|c| OpenError::unsupported(c.to_string()))?;
    let mut input = open_input(url, std::ptr::null())?;
    let video = input.probe_video().map_err(OpenError::other)?;
    // SAFETY：内建解码器按 codec_id 查找。
    let codec = unsafe { (lib.avcodec_find_decoder)(video.codec_id) };
    if codec.is_null() {
        return Err(OpenError::unsupported_value(
            "解码器缺失 codec_id=",
            video.codec_id,
        ));
    }
    // SAFETY：probe 保证 codecpar 有效；fmt 布局前缀已核对。
    let stream = unsafe { *(*input.fmt).streams.add(video.stream_index as usize) };
    let codecpar = unsafe { (*stream).codecpar };
    struct CtxGuard(*mut AVCodecContext);
    impl Drop for CtxGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                let Ok(lib) = api() else { return };
                // SAFETY：指针来自 alloc_context3 且未二次释放。
                unsafe { (lib.avcodec_free_context)(&mut self.0) };
            }
        }
    }
    let ctx = CtxGuard(
        // SAFETY：codec 有效。
        unsafe { (lib.avcodec_alloc_context3)(codec) },
    );
    if ctx.0.is_null() {
        return Err(OpenError::resource("alloc_context3 失败"));
    }
    // SAFETY：ctx/codecpar 均有效；参数拷贝由 FFmpeg 完成。
    let rc = unsafe { (lib.avcodec_parameters_to_context)(ctx.0, codecpar) };
    if rc != 0 {
        return Err(OpenError::resource(format!(
            "参数拷贝失败: {}",
            lib.errstr(rc)
        )));
    }
    if url.starts_with("rtsp") {
        apply_low_latency(lib, ctx.0).map_err(OpenError::other)?;
    }
    // SAFETY：ctx 有效。
    let rc = unsafe { (lib.avcodec_open2)(ctx.0, codec, std::ptr::null_mut()) };
    if rc != 0 {
        return Err(OpenError::unsupported(format!(
            "open2 失败: {}",
            lib.errstr(rc)
        )));
    }
    struct FrameGuard(*mut AVFrame);
    impl Drop for FrameGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                let Ok(lib) = api() else { return };
                // SAFETY：指针来自 frame_alloc 且未二次释放。
                unsafe { (lib.av_frame_free)(&mut self.0) };
            }
        }
    }
    let frame = FrameGuard(
        // SAFETY：由 guard 释放。
        unsafe { (lib.av_frame_alloc)() },
    );
    if frame.0.is_null() {
        return Err(OpenError::resource("av_frame_alloc 失败"));
    }
    // 常驻包（复用 decoder 同法）：av_packet_alloc 按真实布局清零，
    // 栈上构造手抄包缺尾部字段（opaque_ref 等）会解引用栈垃圾（2.2 已实证段错误根因）
    let pkt = PacketGuard(
        // SAFETY：由 guard 释放；alloc 清零尾部字段。
        unsafe { (lib.av_packet_alloc)() },
    );
    if pkt.0.is_null() {
        return Err(OpenError::resource("av_packet_alloc 失败"));
    }
    // 读包循环：直到解出首帧；总预算兜底持续收包却解不出帧的无限占用
    let first_frame_deadline = Instant::now() + FIRST_FRAME_BUDGET;
    loop {
        let raw = match input.read_typed(video.stream_index, Some(first_frame_deadline))? {
            Some(raw) => raw,
            None => continue,
        };
        if raw.data.is_empty() {
            continue; // 空包防御：NULL 包语义是 flush，不误触发
        }
        // SAFETY：pkt 来自 packet_alloc（真实布局+尾部字段清零）；data 在 send 同步期间存活。
        unsafe {
            (lib.av_packet_unref)(pkt.0);
            (*pkt.0).pts = raw.pts;
            (*pkt.0).dts = raw.dts;
            (*pkt.0).data = raw.data.as_ptr() as *mut u8;
            (*pkt.0).size = raw.data.len() as i32;
            (*pkt.0).stream_index = 0;
        }
        // SAFETY：ctx/pkt 有效。
        let rc = unsafe { (lib.avcodec_send_packet)(ctx.0, pkt.0) };
        // SAFETY：send 已完成（buf=NULL 路径 FFmpeg 已拷贝数据），复用前重置。
        unsafe { (lib.av_packet_unref)(pkt.0) };
        if rc != 0 && rc != AVERROR_EAGAIN {
            return Err(OpenError::other(format!(
                "send_packet 失败: {}",
                lib.errstr(rc)
            )));
        }
        // SAFETY：frame 有效。
        let rc = unsafe { (lib.avcodec_receive_frame)(ctx.0, frame.0) };
        if rc == AVERROR_EAGAIN {
            continue;
        }
        if rc != 0 {
            return Err(OpenError::other(format!(
                "receive_frame 失败: {}",
                lib.errstr(rc)
            )));
        }
        // 首帧：转 RGBA 返回
        // SAFETY：frame 已由 receive_frame 填充。
        let raw_frame = unsafe { &*frame.0 };
        let (w, h, fmt) = (raw_frame.width, raw_frame.height, raw_frame.format);
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        let sws = unsafe {
            (lib.sws_get_context)(
                w,
                h,
                fmt,
                w,
                h,
                AV_PIX_FMT_RGBA,
                2,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if sws.is_null() {
            return Err(OpenError::resource("sws_getContext 失败"));
        }
        let mut dst_ptr = rgba.as_mut_ptr();
        let dst_stride = [w * 4; 8];
        // SAFETY：源平面来自解码帧，目标缓冲长度匹配。
        let scaled = unsafe {
            (lib.sws_scale)(
                sws,
                raw_frame.data.as_ptr().cast::<*const u8>(),
                raw_frame.linesize.as_ptr(),
                0,
                h,
                std::ptr::from_mut(&mut dst_ptr),
                dst_stride.as_ptr(),
            )
        };
        // SAFETY：转换完成后释放 sws 上下文。
        unsafe { (lib.sws_free_context)(sws) };
        if scaled != h {
            return Err(OpenError::other(format!(
                "sws_scale 仅转换 {scaled}/{h} 行"
            )));
        }
        if Instant::now() >= first_frame_deadline {
            return Err(OpenError::new(OpenCategory::Timeout, "首帧解码总预算超时"));
        }
        return Ok(RgbaFrame {
            width: w,
            height: h,
            data: rgba,
        });
    }
}

fn check_video_wait(state: &InterruptState, now: Instant) -> Result<(), OpenError> {
    probe::check_stop(state.stop)?;
    if now >= state.deadline.get() {
        return Err(OpenError::new(OpenCategory::Timeout, "读视频包超时"));
    }
    Ok(())
}

#[cfg(test)]
mod deadline_tests {
    use super::*;

    fn guard(start: Instant) -> InputGuard {
        InputGuard {
            fmt: std::ptr::null_mut(),
            pkt: std::ptr::null_mut(),
            opened: false,
            video_deadline: None,
            interrupt: Box::new(InterruptState {
                stop: std::ptr::null(),
                deadline: std::cell::Cell::new(start),
            }),
        }
    }

    #[test]
    fn skipped_packets_never_extend_video_deadline() {
        let start = Instant::now();
        let mut input = guard(start);
        for step in 0..100 {
            input
                .begin_video_read(start + Duration::from_millis(50 * step), None)
                .unwrap();
            assert_eq!(input.interrupt.deadline.get(), start + IO_DEADLINE);
        }
        assert_eq!(
            input
                .begin_video_read(start + IO_DEADLINE, None)
                .unwrap_err()
                .category(),
            OpenCategory::Timeout
        );
    }

    #[test]
    fn budget_takes_earlier_of_window_and_budget() {
        let start = Instant::now();
        let budget = start + FIRST_FRAME_BUDGET;
        let mut input = guard(start);
        // 预算未到时沿用单次读窗口（更早者）
        input.begin_video_read(start, Some(budget)).unwrap();
        assert_eq!(input.interrupt.deadline.get(), start + IO_DEADLINE);
        // 预算先到时以预算为截止
        input.video_deadline = None;
        input
            .begin_video_read(budget - Duration::from_secs(2), Some(budget))
            .unwrap();
        assert_eq!(input.interrupt.deadline.get(), budget);
    }

    #[test]
    fn budget_expiration_returns_timeout() {
        let start = Instant::now();
        let budget = start + FIRST_FRAME_BUDGET;
        let mut input = guard(start);
        let error = input.begin_video_read(budget, Some(budget)).unwrap_err();
        assert_eq!(error.category(), OpenCategory::Timeout);
    }

    /// 场景一病根的机制等价：每轮收到非空视频包都会重置窗口（EAGAIN 继续），
    /// 但截止永远不越过总预算——窗口任意续期也逃不出预算。
    #[test]
    fn window_resets_never_extend_past_budget() {
        let start = Instant::now();
        let budget = start + FIRST_FRAME_BUDGET;
        let mut input = guard(start);
        for step in 0..5u32 {
            input.video_deadline = None;
            let now = start + Duration::from_secs(3) * step;
            input.begin_video_read(now, Some(budget)).unwrap();
            let expected = (now + IO_DEADLINE).min(budget);
            assert_eq!(input.interrupt.deadline.get(), expected);
            assert!(input.interrupt.deadline.get() <= budget);
        }
    }
}
