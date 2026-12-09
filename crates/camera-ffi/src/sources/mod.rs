use crate::{
    domain,
    frames::{camera_state, CameraState},
    status,
};
use am_camera_core::credentials::Secret;
use am_sdk_support::{
    abi::*,
    args,
    handles::{Entry, Managed},
    Result,
};
use std::{
    any::Any,
    ffi::{c_void, CStr},
    mem::size_of,
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering},
        Arc, Condvar, Mutex, Weak,
    },
};
pub(crate) mod api;
pub(crate) mod auth_guard;
#[cfg(test)]
mod auth_guard_e2e_cases;
#[cfg(test)]
mod auth_guard_e2e_tests;
#[cfg(test)]
mod auth_guard_tests;
mod credentials;
#[cfg(test)]
mod credentials_tests;
mod events;
pub(crate) mod hardware;
mod snapshot;
#[cfg(test)]
mod tests;
use credentials::{Credentials, Provider};

pub struct Source {
    pub shared: Arc<SharedSource>,
    pub key: AtomicUsize,
    closing: AtomicBool,
    closed: AtomicBool,
    events: Arc<events::Events>,
}
pub struct SharedSource {
    pub state: Arc<CameraState>,
    pub url: String,
    pub isapi: bool,
    pub mjpeg: bool,
    /// FILE 源（P1-8 阶段 1）：无重连/凭据，EOF 终态，队列满背压不丢帧。
    pub file: bool,
    pub source_id: u64,
    pub generation: AtomicU32,
    pub config_generation: AtomicU32,
    pub stop: Arc<AtomicBool>,
    pub reconnect: Mutex<am_reconnect_policy_t>,
    pub stream: Mutex<Option<Arc<crate::subscriptions::Hub>>>,
    pub state_code: AtomicU32,
    pub fault: AtomicU32,
    pub reconnect_attempts: AtomicU32,
    pub last_frame: AtomicI64,
    pub(crate) decode: Mutex<hardware::DecodeState>,
    pub guard: auth_guard::Guard,
    owners: AtomicUsize,
    credentials: Arc<Credentials>,
    sources: Mutex<crate::captures::tables::Table<usize, Weak<Source>>>,
    myself: Weak<SharedSource>,
}
impl SharedSource {
    pub fn runtime_unavailable(&self, code: i32) {
        if let Ok((_, detail)) = am_sdk_support::diagnostics::snapshot(domain(), self.state.ctx_key)
        {
            if let Ok(sources) = self.sources.lock() {
                for source in sources.values().filter_map(Weak::upgrade) {
                    domain().record_error_detail(source.key.load(Ordering::Acquire), code, detail);
                }
            }
        }
    }
    pub fn secret(&self) -> Result<Secret> {
        self.credentials.secret()
    }
    /// 源工作线程把当前失败写入全部句柄键的对象级错误快照（合同 §2.4
    /// last_error 写入方扩展）：同步入口作用域内经线程局部随本次失败落盘，
    /// 后台工作线程无作用域时直接更新。
    pub fn record_failure(&self, code: i32, detail: am_sdk_support::diagnostics::Detail) {
        if let Ok(sources) = self.sources.lock() {
            for source in sources
                .values()
                .filter_map(Weak::upgrade)
                .filter(|source| !source.closing.load(Ordering::Acquire))
            {
                am_sdk_support::diagnostics::record(
                    domain(),
                    source.key.load(Ordering::Acquire),
                    code,
                    detail,
                );
            }
        }
    }
    /// A failure caused by one API request belongs to the initiating source handle only.
    pub fn record_handle_failure(
        &self,
        key: usize,
        code: i32,
        detail: am_sdk_support::diagnostics::Detail,
    ) {
        am_sdk_support::diagnostics::record(domain(), key, code, detail);
    }
    pub fn credential_version(&self) -> u32 {
        self.credentials.version()
    }
    /// FILE 源是否已进入 EOF 终态（P1-8）：订阅排空判定用。
    pub fn file_ended(&self) -> bool {
        self.file && self.state_code.load(Ordering::Acquire) == AM_SRC_EOF as u32
    }
    pub fn credential_snapshot(&self) -> Result<(Secret, u32, u32, u32)> {
        let generation = self.generation.load(Ordering::Acquire);
        let configuration = self.config_generation.load(Ordering::Acquire);
        let (secret, version) = self.credentials.snapshot()?;
        if generation != self.generation.load(Ordering::Acquire)
            || configuration != self.config_generation.load(Ordering::Acquire)
        {
            return Err(AM_ERR_SDK_GENERATION_MISMATCH);
        }
        Ok((secret, version, generation, configuration))
    }
    pub fn report(&self, state: u32, fault: u32, reason: &'static CStr) {
        self.report_state(state, fault, reason, None);
    }
    /// 认证等待上报绑定失败尝试的凭据代；宿主已重提交新代时消费步空操作。
    pub fn report_auth_waiting(&self, fault: u32, reason: &'static CStr, expected: Option<u32>) {
        self.report_state(AM_SRC_AUTH_WAITING as u32, fault, reason, expected);
    }
    fn report_state(&self, state: u32, fault: u32, reason: &'static CStr, expected: Option<u32>) {
        if self.stop.load(Ordering::Acquire) {
            return;
        }
        let changed = self.state_code.swap(state, Ordering::AcqRel) != state;
        let fault_changed = self.fault.swap(fault, Ordering::AcqRel) != fault;
        if changed || fault_changed {
            self.event(
                AM_EVENT_STATE_CHANGED,
                AM_EVENT_SCOPE_ALL_CONSUMERS,
                0,
                fault,
                reason,
            );
            if state == AM_SRC_AUTH_WAITING as u32 {
                self.event(
                    AM_EVENT_AUTH_WAITING,
                    AM_EVENT_SCOPE_ALL_CONSUMERS,
                    0,
                    fault,
                    reason,
                );
                if self.credentials.auth_failed(expected) {
                    let _ = self.changed();
                }
            }
        }
    }
    pub fn received(&self, at: i64) {
        self.last_frame.fetch_max(at, Ordering::AcqRel);
        self.state
            .metrics
            .newest_received
            .fetch_max(at, Ordering::AcqRel);
        self.report(AM_SRC_LIVE as u32, AM_FAULT_NONE as u32, c"camera.live");
    }
    pub fn event(&self, kind: i32, scope: i32, affected: usize, fault: u32, reason: &'static CStr) {
        let sources = self.source_snapshot();
        for source in sources.iter() {
            if !source.closing.load(Ordering::Acquire) {
                source.events.push(
                    kind,
                    scope,
                    affected,
                    fault,
                    self.generation.load(Ordering::Acquire),
                    reason,
                );
            }
        }
    }
    fn source_snapshot(&self) -> snapshot::Snapshot<Source> {
        let mut snapshot = snapshot::Snapshot::default();
        if let Ok(mut sources) = self.sources.lock() {
            sources.retain(|_, source| source.strong_count() > 0);
            for source in sources.values().filter_map(Weak::upgrade) {
                snapshot.push(source);
            }
        }
        snapshot
    }
    pub fn credentials_ready(&self) {
        if self.stop.load(Ordering::Acquire) || self.secret().is_err() {
            return;
        }
        self.report(
            AM_SRC_CONNECTING as u32,
            AM_FAULT_NONE as u32,
            c"camera.connecting",
        );
        if !self.isapi {
            if let Ok(hub) = self.stream.lock() {
                if let Some(hub) = hub.as_ref() {
                    hub.credentials_changed();
                }
            }
            if let Some(owner) = self.myself.upgrade() {
                if let Err(code) = crate::subscriptions::start(&owner) {
                    self.report(
                        AM_SRC_RECONNECT_WAIT as u32,
                        AM_FAULT_RESOURCE as u32,
                        if code == AM_ERR_SDK_RESOURCE_EXHAUSTED {
                            c"camera.resourceExhausted"
                        } else {
                            c"camera.connectionStartFailed"
                        },
                    );
                }
            }
        }
    }
    fn changed(&self) -> Result<()> {
        let invalidation = crate::probe::invalidate(self.state.ctx_key);
        // reuse=1 的所有句柄属于同一权限域；轮换使旧流与旧帧代次失效。
        self.generation.fetch_add(1, Ordering::AcqRel);
        self.event(
            AM_EVENT_GENERATION_CHANGED,
            AM_EVENT_SCOPE_ALL_CONSUMERS,
            0,
            AM_FAULT_AUTH as u32,
            c"camera.credentialsChanged",
        );
        if let Ok(hub) = self.stream.lock() {
            if let Some(hub) = hub.as_ref() {
                hub.credentials_changed();
            }
        }
        invalidation
    }
    fn stopped(&self) -> bool {
        self.credentials.stopped()
            && self
                .stream
                .lock()
                .map(|hub| hub.as_ref().is_none_or(|hub| hub.is_stopped()))
                .unwrap_or(false)
    }
}
impl Managed for Source {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn request_close(&self) {
        if self.closing.swap(true, Ordering::AcqRel) {
            return;
        }
        self.events.stop();
        if self.shared.owners.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.shared.stop.store(true, Ordering::Release);
            self.shared
                .state_code
                .store(AM_SRC_CLOSING as u32, Ordering::Release);
            self.shared.credentials.stop();
            if let Ok(hub) = self.shared.stream.lock() {
                if let Some(hub) = hub.as_ref() {
                    hub.stop();
                }
            }
        }
    }
    fn drained(&self) -> bool {
        self.events.stopped()
            && (self.shared.owners.load(Ordering::Acquire) > 0 || self.shared.stopped())
    }
    fn close_resources(&self) {
        self.events.join();
        if self.shared.owners.load(Ordering::Acquire) == 0 {
            self.shared.credentials.join();
            if let Ok(mut hub) = self.shared.stream.lock() {
                hub.take();
            }
            self.shared
                .state_code
                .store(AM_SRC_CLOSED as u32, Ordering::Release);
        }
        self.closed.store(true, Ordering::Release);
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        // 登记失败或提前返回也必须归还已领取的共享所有权。
        self.request_close();
    }
}
#[derive(Default)]
struct Registry {
    sources: Vec<Weak<Source>>,
    shared: Vec<Weak<SharedSource>>,
}
static REGISTRY: am_sdk_support::unload::UnloadCell<Mutex<Registry>> =
    am_sdk_support::unload::UnloadCell::new();
#[cfg(all(windows, not(test)))]
pub fn unload_ready() -> bool {
    REGISTRY.get().is_none_or(|registry| {
        registry.try_lock().is_ok_and(|values| {
            values
                .sources
                .iter()
                .all(|source| source.strong_count() == 0)
                && values
                    .shared
                    .iter()
                    .all(|source| source.strong_count() == 0)
        })
    })
}
#[cfg(all(windows, not(test)))]
pub unsafe fn unload_static() {
    let _ = unsafe {
        REGISTRY.clear_if(|registry| {
            registry.try_lock().is_ok_and(|values| {
                values
                    .sources
                    .iter()
                    .all(|source| source.strong_count() == 0)
                    && values
                        .shared
                        .iter()
                        .all(|source| source.strong_count() == 0)
            })
        })
    };
}
// 全域基础登记独立于Context载荷额度；发布句柄前一次预留原域硬上限。
fn reserve_registry<T>(rows: &mut Vec<Weak<T>>) -> Result<()> {
    let maximum = SDK_MAX_REGISTERED_HANDLES as usize;
    if rows.len() >= maximum {
        return Err(AM_ERR_SDK_RESOURCE_EXHAUSTED);
    }
    if rows.capacity() == 0 {
        rows.try_reserve_exact(maximum)
            .map_err(|_| AM_ERR_SDK_RESOURCE_EXHAUSTED)?;
    }
    if rows.capacity() != maximum {
        return Err(AM_ERR_SDK_RESOURCE_EXHAUSTED);
    }
    Ok(())
}
fn registry() -> &'static Mutex<Registry> {
    REGISTRY.get_or_init(Mutex::default)
}
pub fn queue_usage(ctx_key: usize) -> (u64, u64) {
    let mut shared = registry()
        .lock()
        .map(|registry| registry.shared_snapshot(ctx_key))
        .unwrap_or_default();
    // registry 与 Hub 的锁分开；完整快照后排序去重，不改变当次成员。
    let mut total = (0, 0);
    shared.for_each_unique(
        |source| source.source_id,
        |source| {
            let usage = source
                .stream
                .lock()
                .ok()
                .and_then(|hub| hub.as_ref().map(|hub| hub.queue_usage()))
                .unwrap_or_default();
            total.0 += usage.0;
            total.1 += usage.1;
        },
    );
    total
}
impl Registry {
    fn shared_snapshot(&self, ctx_key: usize) -> snapshot::Snapshot<SharedSource> {
        let mut snapshot = snapshot::Snapshot::default();
        for source in self.sources.iter().filter_map(Weak::upgrade) {
            if source.shared.state.ctx_key == ctx_key {
                snapshot.push(source.shared.clone());
            }
        }
        snapshot
    }
}

pub fn get(key: usize) -> Result<Arc<Entry>> {
    let entry = domain().get(key)?;
    entry.data::<Source>()?;
    Ok(entry)
}
static SOURCE_ID: AtomicU64 = AtomicU64::new(1 << 48);
fn make_shared(
    state: Arc<CameraState>,
    url: String,
    isapi: bool,
    mjpeg: bool,
    file: bool,
    guard: auth_guard::Mode,
) -> Result<Arc<SharedSource>> {
    let source_id = SOURCE_ID
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
        .map_err(|_| AM_ERR_SDK_RESOURCE_EXHAUSTED)?;
    Ok(Arc::new_cyclic(|myself| SharedSource {
        state: state.clone(),
        url,
        isapi,
        mjpeg,
        file,
        source_id,
        generation: AtomicU32::new(1),
        config_generation: AtomicU32::new(1),
        stop: Arc::new(AtomicBool::new(false)),
        reconnect: Mutex::new(am_reconnect_policy_t {
            initial_backoff_ms: 1000,
            max_backoff_ms: 30000,
            jitter_ms: 500,
            max_attempts: 0,
            ..Default::default()
        }),
        stream: Mutex::default(),
        state_code: AtomicU32::new(AM_SRC_WAITING_CREDENTIALS as u32),
        fault: AtomicU32::new(AM_FAULT_NONE as u32),
        reconnect_attempts: AtomicU32::new(0),
        last_frame: AtomicI64::new(0),
        decode: Mutex::default(),
        guard: auth_guard::Guard::new(guard),
        owners: AtomicUsize::new(1),
        credentials: Arc::new(Credentials::new(state.metrics.threads.clone())),
        sources: Mutex::default(),
        myself: myself.clone(),
    }))
}
#[cfg(test)]
pub(crate) fn isolated_test_source(state: Arc<CameraState>) -> Arc<SharedSource> {
    make_shared(
        state,
        String::new(),
        false,
        false,
        false,
        auth_guard::Mode::Off,
    )
    .unwrap()
}
