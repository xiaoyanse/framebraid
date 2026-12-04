use super::*;
use crate::{frames::Charge, sources::SharedSource};
use am_camera_core::media::sdk_io::{self, IoError};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Condvar,
};
static FRAME_IDS: AtomicU64 = AtomicU64::new(1);
#[cfg(test)]
mod tests;
pub struct Raw {
    pub encoded: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub meta: Box<am_frame_meta_t>,
    _charge: Charge,
}
pub struct Flight {
    result: Mutex<Option<CaptureResult<Arc<Raw>>>>,
    changed: Condvar,
    _charge: crate::frames::ControlCharge,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CaptureFailure {
    pub code: i32,
    pub fault_class: u32,
    pub message: &'static std::ffi::CStr,
}
impl CaptureFailure {
    pub(crate) fn new(code: i32, fault_class: u32) -> Self {
        let message = match code {
            AM_ERR_CAMERA_AUTH_FAILED | AM_ERR_CAMERA_AUTH_FINAL_FAILED => c"camera.authFailed",
            AM_ERR_CAMERA_TIMEOUT | AM_ERR_CAMERA_UNREACHABLE => c"camera.captureFailed",
            AM_ERR_SDK_RESOURCE_EXHAUSTED => c"sdk.resourceExhausted",
            AM_ERR_CAMERA_URL_INVALID | AM_ERR_CAMERA_CODEC_UNSUPPORTED => c"camera.badImageData",
            AM_ERR_SDK_HANDLE_CLOSED => c"sdk.handleClosed",
            _ => c"camera.captureFailed",
        };
        Self {
            code,
            fault_class,
            message,
        }
    }
    pub(crate) fn with_message(code: i32, fault_class: u32, message: &str) -> Self {
        Self {
            code,
            fault_class,
            message: am_sdk_support::diagnostics::intern(message),
        }
    }
    pub(crate) fn detail(self) -> am_sdk_support::diagnostics::Detail {
        am_sdk_support::diagnostics::Detail {
            message: self.message,
            source: c"camera.isapi",
            fault_class: self.fault_class,
        }
    }
}
impl From<i32> for CaptureFailure {
    fn from(code: i32) -> Self {
        let fault_class = match code {
            AM_ERR_SDK_RESOURCE_EXHAUSTED => AM_FAULT_RESOURCE as u32,
            AM_ERR_CAMERA_AUTH_FAILED | AM_ERR_CAMERA_AUTH_FINAL_FAILED => AM_FAULT_AUTH as u32,
            AM_ERR_CAMERA_TIMEOUT
            | AM_ERR_CAMERA_UNREACHABLE
            | AM_ERR_CAMERA_URL_INVALID
            | AM_ERR_CAMERA_CODEC_UNSUPPORTED => AM_FAULT_NETWORK as u32,
            _ => AM_FAULT_NONE as u32,
        };
        Self::new(code, fault_class)
    }
}
pub type CaptureResult<T> = std::result::Result<T, CaptureFailure>;
pub fn continuous(
    state: &Arc<state::State>,
    source: &Arc<SharedSource>,
    timeout: Duration,
    interval: u32,
) -> Result<Arc<Raw>> {
    let key = (source.source_id, interval);
    // 缓存仅服务同源同频的多订阅共享（consumers>1）；单订阅直取——缓存窗
    // 与订阅节拍相位叠时会令每拍命中旧帧（frame_id 重复被丢弃），GET 实际
    // 间隔翻倍（R2b，2026-10-29 下游实测）。
    let shared = lock(&state.consumers)?.get(&key).copied().unwrap_or(0) > 1;
    if shared {
        let recent = lock(&state.recent)?;
        let candidate = recent
            .iter()
            .filter(|((id, cadence), image)| {
                *id == source.source_id
                    && *cadence <= interval
                    && monotonic_ms().saturating_sub(image.meta.received_at_ms) < interval as i64
                    && image.meta.source_generation == source.generation.load(Ordering::Acquire)
                    && image.meta.config_generation
                        == source.config_generation.load(Ordering::Acquire)
            })
            .min_by_key(|((_, cadence), _)| *cadence);
        if let Some((_, image)) = candidate {
            return Ok(image.clone());
        }
    }
    // 单订阅传 freshness=None：acquire_for 内部同窗缓存会命中旧帧（frame_id
    // 重复被外层去重丢弃），令 GET 频率减半（R2b 真因，本地夹具 0.57x 复现）。
    let image = acquire_for(state, source, timeout, shared.then_some((key, interval)))?;
    if state.closed.load(Ordering::Acquire) || source.stop.load(Ordering::Acquire) {
        return Err(AM_ERR_SDK_HANDLE_CLOSED);
    }
    cache_recent(state, &source.state, key, &image)?;
    Ok(image)
}

fn cache_recent(
    state: &state::State,
    camera: &Arc<CameraState>,
    key: (u64, u32),
    image: &Arc<Raw>,
) -> Result<()> {
    // 与最后订阅回收同序；在途请求可返回给读者，但不能重建无主缓存。
    let consumers = lock(&state.consumers)?;
    if state.closed.load(Ordering::Acquire) || consumers.get(&key).copied().unwrap_or(0) == 0 {
        return Ok(());
    }
    let mut recent = lock(&state.recent)?;
    if recent
        .get(&key)
        .is_none_or(|old| old.meta.frame_id < image.meta.frame_id)
    {
        recent.try_insert(
            camera,
            key,
            image.clone(),
            am_sdk_support::abi::default_limits(false).max_capture_continuous as usize,
        )?;
    }
    Ok(())
}
pub fn error(error: IoError) -> i32 {
    match error {
        IoError::Invalid => AM_ERR_CAMERA_URL_INVALID,
        IoError::Timeout => AM_ERR_CAMERA_TIMEOUT,
        IoError::Auth => AM_ERR_CAMERA_AUTH_FAILED,
        IoError::Network => AM_ERR_CAMERA_UNREACHABLE,
        IoError::Unsupported => AM_ERR_CAMERA_CODEC_UNSUPPORTED,
        IoError::Resource => AM_ERR_SDK_RESOURCE_EXHAUSTED,
        IoError::Closed => AM_ERR_SDK_HANDLE_CLOSED,
        IoError::Tls(_) => AM_ERR_CAMERA_UNREACHABLE,
    }
}
pub fn fault_class(error: IoError) -> u32 {
    match error {
        IoError::Resource => AM_FAULT_RESOURCE as u32,
        IoError::Auth => AM_FAULT_AUTH as u32,
        IoError::Tls(_) => AM_FAULT_TLS as u32,
        // capture() 把无效/不支持的 HTTP 图像响应归到既有 badImageData 网络故障。
        IoError::Invalid | IoError::Timeout | IoError::Network | IoError::Unsupported => {
            AM_FAULT_NETWORK as u32
        }
        IoError::Closed => AM_FAULT_NONE as u32,
    }
}
pub fn acquire_detailed(
    state: &Arc<state::State>,
    source: &Arc<SharedSource>,
    timeout: Duration,
) -> CaptureResult<Arc<Raw>> {
    acquire_for_detailed(state, source, timeout, None)
}
fn acquire_for(
    state: &Arc<state::State>,
    source: &Arc<SharedSource>,
    timeout: Duration,
    freshness: Option<((u64, u32), u32)>,
) -> Result<Arc<Raw>> {
    acquire_for_detailed(state, source, timeout, freshness).map_err(|failure| failure.code)
}
fn acquire_for_detailed(
    state: &Arc<state::State>,
    source: &Arc<SharedSource>,
    timeout: Duration,
    freshness: Option<((u64, u32), u32)>,
) -> CaptureResult<Arc<Raw>> {
    if !source.isapi {
        return Err(AM_ERR_CAMERA_MODE_CONFLICT.into());
    }
    if source.stop.load(Ordering::Acquire) || state.closed.load(Ordering::Acquire) {
        return Err(AM_ERR_SDK_HANDLE_CLOSED.into());
    }
    let (flight, leader) = {
        let mut flights = lock(&state.flights)?;
        if let Some((key, interval)) = freshness {
            if let Some(image) = lock(&state.recent)?.get(&key) {
                if monotonic_ms().saturating_sub(image.meta.received_at_ms) < interval as i64
                    && image.meta.source_generation == source.generation.load(Ordering::Acquire)
                    && image.meta.config_generation
                        == source.config_generation.load(Ordering::Acquire)
                {
                    return Ok(image.clone());
                }
            }
        }
        match flights.get(&source.source_id) {
            Some(existing) => (existing.clone(), false),
            None => {
                flights.reserve(
                    &source.state,
                    1,
                    // 下调允许新增源的限额不撤销已打开源。
                    am_sdk_support::abi::default_limits(false).max_sources as usize,
                )?;
                let charge = source.state.metadata(std::mem::size_of::<Flight>())?;
                let f = Arc::new(Flight {
                    result: Mutex::default(),
                    changed: Condvar::new(),
                    _charge: charge,
                });
                flights.insert(source.source_id, f.clone());
                (f, true)
            }
        }
    };
    if leader {
        let result = capture(source, timeout).and_then(|image| {
            if let Some((key, _)) = freshness {
                if !source.stop.load(Ordering::Acquire) {
                    cache_recent(state, &source.state, key, &image)?;
                }
            }
            Ok(image)
        });
        finish(state, source.source_id, &flight, result)
    } else {
        let until = Instant::now() + timeout;
        let mut result = lock(&flight.result)?;
        loop {
            if let Some(value) = result.as_ref() {
                return value.clone();
            }
            if source.stop.load(Ordering::Acquire) || state.closed.load(Ordering::Acquire) {
                return Err(AM_ERR_SDK_HANDLE_CLOSED.into());
            }
            let remaining = until.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(AM_ERR_SDK_DEADLINE_EXCEEDED.into());
            }
            result = flight
                .changed
                .wait_timeout(result, remaining.min(Duration::from_millis(20)))
                .map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?
                .0;
        }
    }
}
fn finish(
    state: &state::State,
    source: u64,
    flight: &Arc<Flight>,
    result: CaptureResult<Arc<Raw>>,
) -> CaptureResult<Arc<Raw>> {
    *lock(&flight.result)? = Some(result.clone());
    flight.changed.notify_all();
    let mut flights = lock(&state.flights)?;
    if flights.get(&source).is_some_and(|f| Arc::ptr_eq(f, flight)) {
        flights.remove(&source);
    }
    result
}
fn capture(source: &Arc<SharedSource>, timeout: Duration) -> CaptureResult<Arc<Raw>> {
    let charge = source.state.charge(4 * 1024 * 1024, false)?;
    let (secret, credential, generation, configuration) = source.credential_snapshot()?;
    let image = sdk_io::capture(
        &source.url,
        &secret,
        timeout,
        4 * 1024 * 1024,
        16_777_216,
        false,
    )
    .map_err(|e| {
        let code = error(e);
        let fault_class = fault_class(e);
        if code == AM_ERR_CAMERA_AUTH_FAILED {
            source.report(
                AM_SRC_AUTH_WAITING as u32,
                AM_FAULT_AUTH as u32,
                c"camera.authFailed",
            );
        } else if let IoError::Tls(reason) = e {
            source.report(
                AM_SRC_RECONNECT_WAIT as u32,
                AM_FAULT_TLS as u32,
                c"camera.tlsFailed",
            );
            source.record_failure(
                code,
                am_sdk_support::diagnostics::Detail::dynamic(
                    reason.message(),
                    c"camera.isapi",
                    AM_FAULT_TLS as u32,
                ),
            );
        } else if code == AM_ERR_CAMERA_TIMEOUT || code == AM_ERR_CAMERA_UNREACHABLE {
            source.report(
                AM_SRC_RECONNECT_WAIT as u32,
                AM_FAULT_NETWORK as u32,
                c"camera.captureFailed",
            );
        } else if code == AM_ERR_CAMERA_URL_INVALID || code == AM_ERR_CAMERA_CODEC_UNSUPPORTED {
            // 坏数据（200 但内容非 JPEG/解码失败——guess_format 走 Unsupported，
            // R8 五形态实测曾停留 CONNECTING 且无 fault，监控盲区）：转
            // RECONNECT_WAIT + 传输故障，与断连同级可观测；下一拍成功即回 LIVE。
            source.report(
                AM_SRC_RECONNECT_WAIT as u32,
                AM_FAULT_NETWORK as u32,
                c"camera.badImageData",
            );
        }
        let message = match e {
            IoError::Tls(reason) => reason.message(),
            IoError::Auth => "camera.authFailed",
            IoError::Timeout | IoError::Network => "camera.captureFailed",
            IoError::Invalid | IoError::Unsupported => "camera.badImageData",
            IoError::Resource => "sdk.resourceExhausted",
            IoError::Closed => "sdk.handleClosed",
        };
        CaptureFailure::with_message(code, fault_class, message)
    })?;
    if source.stop.load(Ordering::Acquire) {
        return Err(AM_ERR_SDK_HANDLE_CLOSED.into());
    }
    if generation != source.generation.load(Ordering::Acquire)
        || configuration != source.config_generation.load(Ordering::Acquire)
        || credential != source.credential_version()
    {
        return Err(AM_ERR_SDK_GENERATION_MISMATCH.into());
    }
    let received = monotonic_ms();
    source.received(received);
    source
        .state
        .metrics
        .newest_received
        .store(received, Ordering::Release);
    source.state.metrics.accepted.fetch_add(1, Ordering::AcqRel);
    let id = FRAME_IDS.fetch_add(1, Ordering::AcqRel);
    let mut meta = Box::<am_frame_meta_t>::default();
    unsafe {
        args::write(
            &mut *meta,
            am_frame_meta_t {
                source_id: source.source_id,
                frame_id: crate::frames::next_frame_id()?,
                seq: id,
                source_generation: generation,
                config_generation: configuration,
                pts: i64::MIN,
                received_at_ms: received,
                captured_at_ms: i64::MIN,
                clock_mask: AM_CLK_RECEIVED,
                clock_quality: AM_CQ_LOCAL_RECEIPT as u32,
                transform: am_spatial_transform_t {
                    scale_x: 1.0,
                    scale_y: 1.0,
                    valid: 1,
                    ..Default::default()
                },
                ..Default::default()
            },
        )?;
    }
    Ok(Arc::new(Raw {
        encoded: image.encoded,
        width: image.width,
        height: image.height,
        meta,
        _charge: charge,
    }))
}
