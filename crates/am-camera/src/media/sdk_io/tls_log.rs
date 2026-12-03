//! TLS 失败类别捕获窗口：install → open → drop 卸载，输出只有类别枚举，
//! 不保留、不透传任何日志文本（原生日志可能含带凭据 URL，见 IoError 合同）。
//!
//! 合同事实与限制（接线段与合同文档引用）：
//! - av_log 回调是进程全局原子指针（libavutil/log.c），自定义回调无视级别
//!   （级别过滤在默认回调内部，实测 level=48 仍收到 level=56 日志）。
//! - FFmpeg 没有 av_log_get_callback，读不到宿主回调，因此不做「保存并恢复
//!   宿主回调」；采用所有权登记：登记为真时 Drop 才置回同实例默认回调。
//!   运行库无 `av_log_default_callback` 符号时跳过整个窗口。对宿主
//!   的两点影响（合同事实，接线段原样进合同文档）：其一，宿主在窗口之前已
//!   安装的 av_log 回调同样会被替换且不恢复——窗口结束恢复为 FFmpeg 默认
//!   回调，不是宿主的回调；其二，宿主在本窗口内自行装回调会被本设施卸载。
//!   窗口是一次有界的 open 调用，宿主在另线程同时操作全局日志回调本身已是
//!   竞态。
//! - 窗口期间进程内所有 av_log 输出（含宿主自己的）进入本回调，只分类、
//!   不转发，不进默认日志；窗口结束后日志恢复默认回调输出。
//! - DLL 卸载安全：回调只在本窗口生命周期内安装；窗口以 RAII 持有进程级
//!   串行锁，open 返回（成功/失败/早退）即 Drop 卸载，SDK 代码卸载后指针
//!   不悬垂。
//! - 回调体不 panic、不堆分配、不重入日志：av_log_format_line 仅格式化，
//!   是 FFmpeg 文档为自定义回调提供的配套 API，不会回到 av_log。
//! - va_list 以指针透传（Win64 为 char*，SysV/AArch64 按不可见引用传参，
//!   均指针大小）；Rust 侧不构造 va_list，只原样转交 av_log_format_line。
//! - TLS 握手失败日志发生在 open 阶段（avformat_open_input/avio_open2 内，
//!   取证 .local/tests/issue14-probe 实测）；find_stream_info 不重复握手。
//! - 调用点覆盖：仅 `sdk_io::Reader` 的 `rtsps://` 打开路径，包括经该 Reader
//!   打开的探测和流源初次连接/重连。串行锁是进程级的。窗口期间任何
//!   未装窗口的 FFmpeg 使用者（含 media/rtsp.rs 通道与宿主自己）产生的 TLS
//!   失败行也会进入当前窗口的捕获——进程全局回调的归因局限，窗口有界
//!   （一次 open，连接预算上限）予以缓解。
//! - 重入禁令：同一线程嵌套 install 是接线错误（进程级 Mutex 不可重入 =
//!   死锁）。线程局部 HELD 标志（无析构、const 初始化）使命中时立即返回
//!   `None`（本窗口未安装），任何构建都不挂起、不 panic；回调体只格式化+
//!   分类+写原子，不存在回到 install 的路径；接线约定窗口只在一次有界 open
//!   的调用帧内使用，任何早退靠 RAII 卸载。
//! - 双重失败（CA 不受信且主机名不符）证书链检查先行，GnuTLS 只报不受信，
//!   分类为 Untrusted 是正确结果；识别不出的后端（OpenSSL/mbedTLS 等）归
//!   None，调用方归 Network，不硬归类。
use core::ffi::{c_char, c_int, c_void};
use std::sync::{
    atomic::{AtomicU8, AtomicUsize, Ordering},
    Arc, Mutex, MutexGuard, OnceLock, TryLockError,
};
use std::time::Duration;

use core::cell::Cell;

use crate::media::ffmpeg_lib::FfmpegApi;

use super::IoError;

/// 打开窗口内捕获到的 TLS 失败类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsLogClass {
    Untrusted,
    HostnameMismatch,
    Handshake,
    None,
}

const CAPTURE_NONE: u8 = 0;
const CAPTURE_UNTRUSTED: u8 = 1;
const CAPTURE_HOSTNAME: u8 = 2;
const CAPTURE_HANDSHAKE: u8 = 3;

const GNU_TLS_UNTRUSTED: &str = "Peer certificate failed verification";
const GNU_TLS_HOSTNAME: &str = "The certificate's owner does not match hostname";
const SCHANNEL_UNTRUSTED: &str = "Creating security context failed (0x80090325)";
const SCHANNEL_HOSTNAME: &str = "SNI or certificate check failed";
const SCHANNEL_HANDSHAKE: &str = "Creating security context failed (0x";

/// 后端识别表：字面量常量匹配，不解析 hex、不格式化回传。
pub fn classify_line(text: &str) -> Option<TlsLogClass> {
    if text.contains(GNU_TLS_UNTRUSTED) || text.contains(SCHANNEL_UNTRUSTED) {
        Some(TlsLogClass::Untrusted)
    } else if text.contains(GNU_TLS_HOSTNAME) || text.contains(SCHANNEL_HOSTNAME) {
        Some(TlsLogClass::HostnameMismatch)
    } else if text.contains(SCHANNEL_HANDSHAKE) {
        // 未实测：Schannel 证书过期码 CERT_E_EXPIRED 未建表，自然落到 Handshake
        Some(TlsLogClass::Handshake)
    } else {
        None
    }
}

type LogCallbackFn = unsafe extern "C" fn(*mut c_void, c_int, *const c_char, *mut c_void);
type SetCallbackFn = unsafe extern "C" fn(Option<LogCallbackFn>);
type FormatLineFn = unsafe extern "C" fn(
    *mut c_void,
    c_int,
    *const c_char,
    *mut c_void,
    *mut c_char,
    c_int,
    *mut c_int,
);

const LINE_BUF: usize = 1024;

static CAPTURED: AtomicU8 = AtomicU8::new(CAPTURE_NONE);
static FORMATTER: AtomicUsize = AtomicUsize::new(0);

struct Slot {
    installed: bool,
}

fn slot() -> &'static Mutex<Slot> {
    static SLOT: OnceLock<Mutex<Slot>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(Slot { installed: false }))
}

thread_local! {
    // 本线程是否已持窗口：同线程嵌套 install 会撞进程级不可重入 Mutex 死锁，
    // 线程局部标志无析构、const 初始化，见真即返回未安装，不挂起不 panic。
    static HELD: Cell<bool> = const { Cell::new(false) };
}

/// 进程级串行窗口：持锁期间只包住一次有界的打开调用；多源并发打开在此排队，
/// 不在帧路径上。持锁期间不调用任何可能回到 SDK 的东西，无锁序反转。
struct CallbackWindow {
    set_callback: SetCallbackFn,
    default_callback: LogCallbackFn,
    _slot: MutexGuard<'static, Slot>,
}

impl CallbackWindow {
    fn acquire(
        set_callback: SetCallbackFn,
        formatter: FormatLineFn,
        default_callback: Option<LogCallbackFn>,
        remaining: impl Fn() -> Result<Duration, IoError>,
    ) -> Result<Option<Self>, IoError> {
        let Some(default_callback) = default_callback else {
            return Ok(None);
        };
        if HELD.with(Cell::get) {
            // 同线程嵌套 install 是接线错误：进程级 Mutex 不可重入，直接 lock
            // 会死锁。检测在取串行锁之前，任何构建都立即返回未安装，不挂起。
            return Ok(None);
        }
        // 毒化接管安全论证：毒化只能由持锁线程 panic 造成，而 panic 展开时
        // CallbackWindow 的 Drop 仍会执行（卸回调、installed 与 HELD 标志复位），
        // 且本函数取锁后到返回前没有 panic 点；等后来者读到毒化锁时，窗口
        // 状态已被前一个持有者清干净，into_inner 接管后看到的是一致状态。
        let mut slot = loop {
            let budget = remaining()?;
            match slot().try_lock() {
                Ok(slot) => break slot,
                Err(TryLockError::Poisoned(error)) => break error.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    // 关闭使用原子信号，没有可供窗口等待者订阅的通知。
                    std::thread::sleep(budget.min(Duration::from_millis(10)));
                }
            }
        };
        remaining()?;
        CAPTURED.store(CAPTURE_NONE, Ordering::Release);
        FORMATTER.store(formatter as usize, Ordering::Release);
        // SAFETY：函数指针来自仍被调用方 Arc<FfmpegApi> 持有的运行库；卸载在 Drop 成对执行。
        unsafe {
            set_callback(Some(tls_log_callback));
        }
        slot.installed = true;
        HELD.with(|held| held.set(true));
        Ok(Some(Self {
            set_callback,
            default_callback,
            _slot: slot,
        }))
    }

    fn class(&self) -> TlsLogClass {
        match CAPTURED.load(Ordering::Acquire) {
            CAPTURE_UNTRUSTED => TlsLogClass::Untrusted,
            CAPTURE_HOSTNAME => TlsLogClass::HostnameMismatch,
            CAPTURE_HANDSHAKE => TlsLogClass::Handshake,
            _ => TlsLogClass::None,
        }
    }
}

impl Drop for CallbackWindow {
    fn drop(&mut self) {
        FORMATTER.store(0, Ordering::Release);
        // 所有权登记只保证「SDK 未装过不碰全局回调」；若窗口前宿主已有回调，
        // 本窗口曾替换它且 Drop 只恢复 FFmpeg 默认回调，不恢复宿主回调（无 getter）。
        if self._slot.installed {
            // SAFETY：恢复仍装载的同实例默认回调；NULL 会关闭日志输出。
            unsafe {
                (self.set_callback)(Some(self.default_callback));
            }
            self._slot.installed = false;
        }
        HELD.with(|held| held.set(false));
    }
}

/// 打开窗口内的 TLS 类别捕获：install → 调用方做 avformat_open_input →
/// drop 时卸载。排队期间检查调用方的截止时间与取消；同线程已持窗口时返回
/// `None`（本窗口未安装，调用方按无分类窗口继续打开，不挂起）。
pub(super) struct TlsClassifyGuard {
    window: CallbackWindow,
    _api: Arc<FfmpegApi>,
}

impl TlsClassifyGuard {
    pub fn install(
        api: Arc<FfmpegApi>,
        remaining: impl Fn() -> Result<Duration, IoError>,
    ) -> Result<Option<Self>, IoError> {
        let window = CallbackWindow::acquire(
            api.av_log_set_callback,
            api.av_log_format_line,
            api.av_log_default_callback,
            remaining,
        )?;
        Ok(window.map(|window| Self { window, _api: api }))
    }

    /// 本次窗口捕获到的类别；多行命中取第一行（首个因果事件）。
    pub fn class(&self) -> TlsLogClass {
        self.window.class()
    }
}

unsafe extern "C" fn tls_log_callback(
    ptr: *mut c_void,
    level: c_int,
    fmt: *const c_char,
    vl: *mut c_void,
) {
    #[cfg(test)]
    test_lines_seen().fetch_add(1, Ordering::Relaxed);
    if fmt.is_null() {
        return;
    }
    let formatter = FORMATTER.load(Ordering::Acquire);
    if formatter == 0 {
        return;
    }
    // SAFETY：FORMATTER 只在窗口内置为仍装载的 av_log_format_line；usize 与函数指针同宽。
    let format: FormatLineFn = unsafe { core::mem::transmute(formatter) };
    let mut buf = [0 as c_char; LINE_BUF];
    let mut prefix: c_int = 1;
    // SAFETY：buf 长度与 line_size 约定一致，av_log_format_line 只写 NUL 结尾内容。
    unsafe {
        format(
            ptr,
            level,
            fmt,
            vl,
            buf.as_mut_ptr(),
            buf.len() as c_int,
            &mut prefix,
        )
    };
    let len = buf.iter().position(|&byte| byte == 0).unwrap_or(LINE_BUF);
    // SAFETY：len 不超过 buf 长度；c_char 与 u8 同布局。
    let bytes = unsafe { core::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), len) };
    capture_bytes(bytes);
}

fn capture_bytes(bytes: &[u8]) {
    if let Ok(text) = core::str::from_utf8(bytes) {
        if let Some(class) = classify_line(text) {
            let code = match class {
                TlsLogClass::Untrusted => CAPTURE_UNTRUSTED,
                TlsLogClass::HostnameMismatch => CAPTURE_HOSTNAME,
                TlsLogClass::Handshake => CAPTURE_HANDSHAKE,
                TlsLogClass::None => CAPTURE_NONE,
            };
            if code != CAPTURE_NONE {
                let _ = CAPTURED.compare_exchange(
                    CAPTURE_NONE,
                    code,
                    Ordering::AcqRel,
                    Ordering::Relaxed,
                );
            }
        }
    }
}

#[cfg(test)]
fn test_lines_seen() -> &'static std::sync::atomic::AtomicU64 {
    static LINES_SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    &LINES_SEEN
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn test_lock() -> std::sync::MutexGuard<'static, ()> {
        // 容毒读取与 acquire 同一论证：用例断言 panic 时守卫展开已复位状态。
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    static FAKE_CB: AtomicUsize = AtomicUsize::new(0);
    static DEFAULT_LINES: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn fake_set_callback(callback: Option<LogCallbackFn>) {
        FAKE_CB.store(callback.map_or(0, |f| f as usize), Ordering::Release);
    }

    unsafe extern "C" fn fake_default_callback(
        _ptr: *mut c_void,
        _level: c_int,
        _fmt: *const c_char,
        _vl: *mut c_void,
    ) {
        DEFAULT_LINES.fetch_add(1, Ordering::Relaxed);
    }

    fn acquire_fake(format: FormatLineFn) -> Option<CallbackWindow> {
        CallbackWindow::acquire(
            fake_set_callback,
            format,
            Some(fake_default_callback),
            || Ok(Duration::from_secs(5)),
        )
        .unwrap()
    }

    fn assert_default_logging_restored() {
        let installed = FAKE_CB.load(Ordering::Acquire);
        assert_eq!(installed, fake_default_callback as LogCallbackFn as usize);
        let before = DEFAULT_LINES.load(Ordering::Relaxed);
        // The pointer was just verified to be the fake default with this signature.
        let callback = unsafe { core::mem::transmute::<usize, LogCallbackFn>(installed) };
        unsafe {
            callback(
                std::ptr::null_mut(),
                16,
                c"test".as_ptr(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(DEFAULT_LINES.load(Ordering::Relaxed), before + 1);
    }

    unsafe extern "C" fn fake_format_untrusted(
        _ptr: *mut c_void,
        _level: c_int,
        _fmt: *const c_char,
        _vl: *mut c_void,
        line: *mut c_char,
        line_size: c_int,
        _prefix: *mut c_int,
    ) {
        write_fake_line(
            line,
            line_size,
            b"[tls @ fake] Peer certificate failed verification\n",
        );
    }

    unsafe extern "C" fn fake_format_hostname(
        _ptr: *mut c_void,
        _level: c_int,
        _fmt: *const c_char,
        _vl: *mut c_void,
        line: *mut c_char,
        line_size: c_int,
        _prefix: *mut c_int,
    ) {
        write_fake_line(
            line,
            line_size,
            b"[tls @ fake] The certificate's owner does not match hostname host\n",
        );
    }

    unsafe extern "C" fn fake_format_invalid_utf8(
        _ptr: *mut c_void,
        _level: c_int,
        _fmt: *const c_char,
        _vl: *mut c_void,
        line: *mut c_char,
        line_size: c_int,
        _prefix: *mut c_int,
    ) {
        write_fake_line(line, line_size, &[0xFF, 0xFE, 0x41, 0x0A]);
    }

    // SAFETY：line/line_size 是回调约定的输出缓冲；写入不超过 line_size。
    unsafe fn write_fake_line(line: *mut c_char, line_size: c_int, text: &[u8]) {
        let size = line_size as usize;
        let dst = core::slice::from_raw_parts_mut(line.cast::<u8>(), size);
        let n = size.saturating_sub(1).min(text.len());
        dst[..n].copy_from_slice(&text[..n]);
        dst[n] = 0;
    }

    #[test]
    fn classify_line_table_positive_and_negative() {
        assert_eq!(
            classify_line("[tls] Peer certificate failed verification"),
            Some(TlsLogClass::Untrusted)
        );
        assert_eq!(
            classify_line("[tls] The certificate's owner does not match hostname localhost"),
            Some(TlsLogClass::HostnameMismatch)
        );
        assert_eq!(
            classify_line("[tls] Creating security context failed (0x80090325)"),
            Some(TlsLogClass::Untrusted)
        );
        assert_eq!(
            classify_line("[tls] SNI or certificate check failed"),
            Some(TlsLogClass::HostnameMismatch)
        );
        assert_eq!(
            classify_line("[tls] Creating security context failed (0x80090331)"),
            Some(TlsLogClass::Handshake)
        );
        for unrelated in [
            "[tcp] Connection to tcp://x failed: Connection refused",
            "[rtsp] Server returned 5xx Server Error reply",
            "",
            "[tls] Handshake res with 1247 bytes of data: 0x80090325",
        ] {
            assert_eq!(classify_line(unrelated), None, "{unrelated:?}");
        }
    }

    #[test]
    fn install_drop_pairs_registration() {
        let _lock = test_lock();
        {
            let window = acquire_fake(fake_format_untrusted).expect("acquire");
            assert_eq!(
                FAKE_CB.load(Ordering::Acquire),
                tls_log_callback as LogCallbackFn as usize
            );
            assert!(window._slot.installed);
        }
        assert_default_logging_restored();
        assert!(
            !slot()
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .installed
        );
    }

    #[test]
    fn early_failure_restores_default_logging() {
        let _lock = test_lock();
        fn early_path(open: impl FnOnce() -> Result<(), ()>) -> Result<TlsLogClass, ()> {
            let window = acquire_fake(fake_format_untrusted).expect("acquire");
            open()?;
            Ok(window.class())
        }
        assert_eq!(early_path(|| Err(())), Err(()));
        assert_default_logging_restored();
        assert!(
            !slot()
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .installed
        );
    }

    #[test]
    fn missing_default_callback_keeps_existing_callback() {
        let _lock = test_lock();
        unsafe { fake_set_callback(Some(fake_default_callback)) };
        assert!(
            CallbackWindow::acquire(fake_set_callback, fake_format_untrusted, None, || {
                Ok(Duration::from_secs(5))
            })
            .unwrap()
            .is_none()
        );
        assert_default_logging_restored();
    }

    #[test]
    fn two_windows_serialize_on_process_mutex() {
        let _lock = test_lock();
        let holder = acquire_fake(fake_format_untrusted).expect("holder acquire");
        let (tx, rx) = std::sync::mpsc::channel();
        let waiter = std::thread::spawn(move || {
            let window = acquire_fake(fake_format_untrusted).expect("waiter acquire");
            tx.send(window.class()).expect("send after acquire");
        });
        assert!(
            rx.recv_timeout(std::time::Duration::from_millis(400))
                .is_err(),
            "第二个窗口在持锁期间不应拿到串行锁"
        );
        assert_eq!(holder.class(), TlsLogClass::None);
        drop(holder);
        assert_eq!(
            rx.recv_timeout(std::time::Duration::from_secs(5))
                .expect("等待方应拿到锁"),
            TlsLogClass::None
        );
        waiter.join().expect("waiter thread");
        assert_default_logging_restored();
    }

    #[test]
    fn queued_window_checks_budget_and_cancellation_without_replacing_holder() {
        use std::sync::atomic::AtomicBool;
        use std::time::Instant;

        let _lock = test_lock();
        let holder = acquire_fake(fake_format_untrusted).expect("holder");
        let cancelled = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let (queued, waiting) = std::sync::mpsc::channel();
            let cancelled = &cancelled;
            let waiter = scope.spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(5);
                let signalled = Cell::new(false);
                CallbackWindow::acquire(
                    fake_set_callback,
                    fake_format_hostname,
                    Some(fake_default_callback),
                    || {
                        if !signalled.replace(true) {
                            queued.send(()).unwrap();
                        }
                        if cancelled.load(Ordering::Acquire) {
                            return Err(IoError::Closed);
                        }
                        let budget = deadline.saturating_duration_since(Instant::now());
                        if budget.is_zero() {
                            return Err(IoError::Timeout);
                        }
                        Ok(budget)
                    },
                )
                .err()
            });
            waiting.recv_timeout(Duration::from_secs(2)).unwrap();
            cancelled.store(true, Ordering::Release);
            assert_eq!(waiter.join().unwrap(), Some(IoError::Closed));
        });
        let result = std::thread::spawn(|| {
            let deadline = Instant::now() + Duration::from_millis(30);
            CallbackWindow::acquire(
                fake_set_callback,
                fake_format_hostname,
                Some(fake_default_callback),
                || {
                    let budget = deadline.saturating_duration_since(Instant::now());
                    if budget.is_zero() {
                        Err(IoError::Timeout)
                    } else {
                        Ok(budget)
                    }
                },
            )
            .err()
        });
        assert_eq!(result.join().unwrap(), Some(IoError::Timeout));
        assert_eq!(
            FORMATTER.load(Ordering::Acquire),
            fake_format_untrusted as FormatLineFn as usize
        );
        drop(holder);
        assert_default_logging_restored();
    }

    #[test]
    fn nested_install_on_same_thread_returns_none_without_hanging() {
        let _lock = test_lock();
        let window = acquire_fake(fake_format_untrusted).expect("first acquire");
        let started = std::time::Instant::now();
        let nested = acquire_fake(fake_format_untrusted);
        assert!(
            started.elapsed() < std::time::Duration::from_millis(100),
            "嵌套 install 必须立即返回未安装，不得挂起"
        );
        assert!(nested.is_none(), "嵌套 install 必须返回未安装");
        assert!(window._slot.installed, "外层窗口必须仍然持有");
        drop(window);
        let again = acquire_fake(fake_format_untrusted);
        assert!(again.is_some(), "外层 Drop 后同线程应能正常装上");
    }

    #[test]
    fn callback_pipeline_captures_first_class_and_resets_window() {
        let _lock = test_lock();
        CAPTURED.store(CAPTURE_HANDSHAKE, Ordering::Release);
        let window = acquire_fake(fake_format_untrusted).expect("acquire");
        assert_eq!(
            window.class(),
            TlsLogClass::None,
            "install 必须重置上次窗口的残留"
        );
        unsafe {
            tls_log_callback(
                std::ptr::null_mut(),
                16,
                c"x".as_ptr(),
                std::ptr::null_mut(),
            );
            tls_log_callback(
                std::ptr::null_mut(),
                16,
                c"x".as_ptr(),
                std::ptr::null_mut(),
            );
        }
        assert_eq!(window.class(), TlsLogClass::Untrusted);
        drop(window);
        let window = acquire_fake(fake_format_hostname).expect("acquire hostname");
        unsafe {
            tls_log_callback(
                std::ptr::null_mut(),
                16,
                c"x".as_ptr(),
                std::ptr::null_mut(),
            );
        }
        assert_eq!(window.class(), TlsLogClass::HostnameMismatch);
    }

    #[test]
    fn callback_survives_malformed_input() {
        let _lock = test_lock();
        let before = CAPTURED.load(Ordering::Acquire);
        unsafe {
            tls_log_callback(
                std::ptr::null_mut(),
                16,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
        }
        assert_eq!(CAPTURED.load(Ordering::Acquire), before);
        {
            let window = acquire_fake(fake_format_invalid_utf8).expect("acquire invalid utf8");
            unsafe {
                tls_log_callback(
                    std::ptr::null_mut(),
                    16,
                    c"x".as_ptr(),
                    std::ptr::null_mut(),
                );
            }
            assert_eq!(
                window.class(),
                TlsLogClass::None,
                "非法 UTF-8 不捕获不 panic"
            );
        }
    }

    #[test]
    #[ignore = "真实装载冒烟：需 AM_RT_FFMPEG_DIR 指向 ffmpeg-s5-encode/install/bin"]
    fn real_runtime_callback_smoke() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("AM_RT_FFMPEG_DIR").expect("AM_RT_FFMPEG_DIR 未设置"),
        );
        let api = Arc::new(FfmpegApi::load_from_detailed(&dir).expect("运行库装载失败"));
        let _ = unsafe { (api.avformat_network_init)() };
        let before = test_lines_seen().load(Ordering::Acquire);
        let guard = TlsClassifyGuard::install(api.clone(), || Ok(Duration::from_secs(5)))
            .unwrap()
            .expect("install window");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            let mut stream = stream;
            let _ = std::io::Write::write_all(&mut stream, b"NOT-TLS\r\n\r\n");
            std::thread::sleep(std::time::Duration::from_millis(1500));
            drop(stream);
        });
        let failed = open_tls(&api, port);
        server.join().expect("server thread");
        assert!(failed, "tls:// 对垃圾服务端应失败");
        assert!(
            test_lines_seen().load(Ordering::Acquire) > before,
            "回调未收到任何日志行：安装未生效"
        );
        let class = guard.class();
        assert_ne!(class, TlsLogClass::None, "TLS 握手失败行未被识别表捕获");
        drop(guard);
        let frozen = test_lines_seen().load(Ordering::Acquire);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind 2");
        let port = listener.local_addr().expect("addr 2").port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept 2");
            let _ = std::io::Write::write_all(&mut stream, b"NOT-TLS\r\n\r\n");
        });
        let failed_after = open_tls(&api, port);
        server.join().expect("server thread 2");
        assert!(failed_after, "卸载后 tls:// 对垃圾服务端仍应失败");
        assert_eq!(
            test_lines_seen().load(Ordering::Acquire),
            frozen,
            "卸载后回调不应再收到任何日志行"
        );
    }

    fn open_tls(api: &FfmpegApi, port: u16) -> bool {
        let url = std::ffi::CString::new(format!("tls://127.0.0.1:{port}")).expect("url");
        let mut dict: *mut crate::media::ffmpeg_sys::AVDictionary = std::ptr::null_mut();
        assert_eq!(
            unsafe { (api.av_dict_set)(&mut dict, c"timeout".as_ptr(), c"8000000".as_ptr(), 0,) },
            0
        );
        assert_eq!(
            unsafe { (api.av_dict_set)(&mut dict, c"rw_timeout".as_ptr(), c"8000000".as_ptr(), 0) },
            0
        );
        let mut io: *mut c_void = std::ptr::null_mut();
        let rc = unsafe { (api.avio_open2)(&mut io, url.as_ptr(), 1, std::ptr::null(), &mut dict) };
        if !io.is_null() {
            unsafe {
                (api.avio_closep)(&mut io);
            }
        }
        unsafe {
            (api.av_dict_free)(&mut dict);
        }
        rc != 0
    }
}
