//! 有界公平执行队列（6.2 队列下移）：池/Condvar 排队核心泛型化自 app-core 推理池，
//! 行为语义逐行保持一致。宿主与 DLL 共用此核心即可共享同一份并发/在途预算，
//! 防止宿主与 DLL 各排一层队形成双重积压（dual-dll-abi §6 末段）。
//! 无设备/进程/业务副作用；会话载体由宿主实现 FairSlot 注入。
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Condvar, Mutex,
    },
    time::{Duration, Instant},
};

/// 回收器扫描间隔（沿用原池常量）。
const REAP_INTERVAL: Duration = Duration::from_secs(60);

/// 两级公平类别：全局 4 拍轮转，防快任务饿死慢任务。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestClass {
    Interactive,
    Background,
}

/// 并发预算配置：宿主按自身常量注入（原 MAX_WORKERS/MAX_WAITING/MAX_BYTES/IDLE_EXIT）。
#[derive(Clone, Copy, Debug)]
pub struct ExecutorConfig {
    /// 最大并行会话数（同键会话互斥，异键共享该上限）
    pub max_parallel: usize,
    /// 等待队列深度上限（超出立即拒绝）
    pub max_waiting: usize,
    /// 在途用量上限（等待+执行期间合计，如图像字节数）
    pub max_usage: usize,
    /// 会话闲置多久后可被回收器收走
    pub idle_exit: Duration,
}

impl Default for ExecutorConfig {
    fn default() -> Self {
        Self {
            max_parallel: 2,
            max_waiting: 16,
            max_usage: usize::MAX,
            idle_exit: Duration::from_secs(300),
        }
    }
}

/// 执行槽最小接口：宿主自定义会话载体（进程/线程/句柄），执行器只看生命周期原语。
pub trait FairSlot: Send + Sync + 'static {
    fn is_busy(&self) -> bool;
    fn set_busy(&self, busy: bool);
    fn is_retired(&self) -> bool;
    fn set_retired(&self, retired: bool);
    /// 租约释放时刷新使用时刻（回收器依据）
    fn mark_used(&self);
    /// 距上次使用的时间
    fn idle_for(&self) -> Duration;
    /// 退役回收（幂等）：排干会话资源后返回
    fn evict(&self);
}

/// 排队票据：key=会话键；kind 参与两级公平轮转。
pub struct Ticket {
    pub id: u64,
    pub key: String,
    pub kind: RequestClass,
}

/// 池内状态：字段公开仅供宿主测试装配，运行期一律经 FairExecutor 访问。
/// max_parallel 为容量内联副本（available 纯函数判定需要），构造时取自配置。
pub struct PoolState<S: FairSlot> {
    pub slots: HashMap<String, Arc<S>>,
    pub waiting: VecDeque<Ticket>,
    pub usage: usize,
    pub turn: usize,
    pub version_turns: HashMap<String, usize>,
    pub closing: bool,
    pub max_parallel: usize,
}

impl<S: FairSlot> Default for PoolState<S> {
    fn default() -> Self {
        Self {
            slots: HashMap::new(),
            waiting: VecDeque::new(),
            usage: 0,
            turn: 0,
            version_turns: HashMap::new(),
            closing: false,
            max_parallel: ExecutorConfig::default().max_parallel,
        }
    }
}

/// 会话键可用性：已有键忙/退役即不可用；新键需有空位或存在空闲槽。
pub fn available<S: FairSlot>(p: &PoolState<S>, key: &str) -> bool {
    p.slots.get(key).map_or_else(
        || p.slots.len() < p.max_parallel || p.slots.values().any(|s| !s.is_busy()),
        |s| !s.is_busy() && !s.is_retired(),
    )
}

/// 公平轮转选队：全局 4 拍+每键 4 拍，同键缺本级时让位，空侧直接放行。
pub fn next<S: FairSlot>(p: &PoolState<S>) -> Option<usize> {
    let preferred = if p.turn == 0 {
        RequestClass::Interactive
    } else {
        RequestClass::Background
    };
    let eligible = |t: &Ticket| {
        if !available(p, &t.key) {
            return false;
        }
        let turn = p.version_turns.get(&t.key).copied().unwrap_or(0);
        let local = if turn == 0 {
            RequestClass::Interactive
        } else {
            RequestClass::Background
        };
        t.kind == local
            || !p
                .waiting
                .iter()
                .any(|other| other.key == t.key && other.kind == local)
    };
    p.waiting
        .iter()
        .position(|t| t.kind == preferred && eligible(t))
        .or_else(|| p.waiting.iter().position(eligible))
}

/// 准入失败分类；宿主映射为自身错误码（原 model.workerShuttingDown/capacityExceeded/workerTimeout/poolLockPoisoned）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquireError {
    ShuttingDown,
    CapacityExceeded,
    DeadlineExceeded,
    LockPoisoned,
}

struct Inner<S: FairSlot> {
    state: Mutex<PoolState<S>>,
    cv: Condvar,
    cfg: ExecutorConfig,
    serial: AtomicU64,
}

/// 在途用量守卫：入队即计费，Drop 时退账并撤销等待票据（未轮到即超时/关闭同理）。
pub struct UsageGuard<S: FairSlot> {
    cost: usize,
    ticket: u64,
    inner: Arc<Inner<S>>,
}

impl<S: FairSlot> std::fmt::Debug for UsageGuard<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UsageGuard")
            .field("cost", &self.cost)
            .field("ticket", &self.ticket)
            .finish_non_exhaustive()
    }
}

impl<S: FairSlot> Drop for UsageGuard<S> {
    fn drop(&mut self) {
        if let Ok(mut p) = self.inner.state.lock() {
            p.usage = p.usage.saturating_sub(self.cost);
            p.waiting.retain(|t| t.id != self.ticket);
        }
        self.inner.cv.notify_all();
    }
}

/// 会话租约：Drop 释放占用并刷新使用时刻；退役槽从池内移除。
pub struct Lease<S: FairSlot> {
    pub key: String,
    pub slot: Arc<S>,
    inner: Arc<Inner<S>>,
}

impl<S: FairSlot> std::fmt::Debug for Lease<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lease")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

impl<S: FairSlot> Drop for Lease<S> {
    fn drop(&mut self) {
        // 忙碌位须在池锁内清：等待线程在锁内查条件后才睡，锁外改标志会让
        // 处在「查完条件、尚未睡下」窗口的排头错过通知（丢唤醒）。
        if let Ok(mut p) = self.inner.state.lock() {
            self.slot.set_busy(false);
            self.slot.mark_used();
            if self.slot.is_retired()
                && p.slots
                    .get(&self.key)
                    .is_some_and(|s| Arc::ptr_eq(s, &self.slot))
            {
                p.slots.remove(&self.key);
            }
        } else {
            self.slot.set_busy(false);
            self.slot.mark_used();
        }
        self.inner.cv.notify_all();
    }
}

/// 有界公平执行器：克隆共享同一池状态。
pub struct FairExecutor<S: FairSlot> {
    inner: Arc<Inner<S>>,
}

impl<S: FairSlot> Clone for FairExecutor<S> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<S: FairSlot> FairExecutor<S> {
    pub fn new(cfg: ExecutorConfig) -> Self {
        let max_parallel = cfg.max_parallel;
        Self {
            inner: Arc::new(Inner {
                state: Mutex::new(PoolState {
                    max_parallel,
                    ..PoolState::default()
                }),
                cv: Condvar::new(),
                cfg,
                serial: AtomicU64::new(1),
            }),
        }
    }

    pub fn config(&self) -> ExecutorConfig {
        self.inner.cfg
    }

    /// 排队租借：入口做队列深度/用量预算门；轮到后惰性建槽并占用（make 在池锁内回调，
    /// 不得回头取本池锁）。守卫释放前在途用量持续占账。
    pub fn acquire(
        &self,
        key: &str,
        deadline: Instant,
        kind: RequestClass,
        usage: usize,
        make: impl FnOnce() -> Arc<S>,
    ) -> Result<(Lease<S>, UsageGuard<S>), AcquireError> {
        self.acquire_with_cold_budget(key, deadline, kind, usage, Duration::ZERO, make)
    }

    /// Recheck the caller's minimum cold-start time when this ticket wins.
    /// A warm slot needs no reserve. Insufficient time returns DeadlineExceeded
    /// without constructing a slot, evicting a session or consuming a turn.
    /// No caller-supplied admission callback runs under the pool lock.
    pub fn acquire_with_cold_budget(
        &self,
        key: &str,
        deadline: Instant,
        kind: RequestClass,
        usage: usize,
        minimum: Duration,
        make: impl FnOnce() -> Arc<S>,
    ) -> Result<(Lease<S>, UsageGuard<S>), AcquireError> {
        let id = self.inner.serial.fetch_add(1, Ordering::Relaxed);
        let mut p = match self.inner.state.lock() {
            Ok(p) => p,
            Err(poisoned) => {
                drop(poisoned.into_inner());
                return Err(AcquireError::LockPoisoned);
            }
        };
        if p.closing {
            return Err(AcquireError::ShuttingDown);
        }
        if p.waiting.len() >= self.inner.cfg.max_waiting
            || p.usage.saturating_add(usage) > self.inner.cfg.max_usage
        {
            return Err(AcquireError::CapacityExceeded);
        }
        p.usage += usage;
        p.waiting.push_back(Ticket {
            id,
            key: key.to_owned(),
            kind,
        });
        let live_keys = p
            .slots
            .keys()
            .chain(p.waiting.iter().map(|t| &t.key))
            .cloned()
            .collect::<std::collections::HashSet<_>>();
        p.version_turns.retain(|key, _| live_keys.contains(key));
        let guard = UsageGuard {
            cost: usage,
            ticket: id,
            inner: self.inner.clone(),
        };
        loop {
            if p.closing {
                drop(p);
                return Err(AcquireError::ShuttingDown);
            }
            if Instant::now() >= deadline {
                drop(p);
                return Err(AcquireError::DeadlineExceeded);
            }
            if next(&p).is_some_and(|i| p.waiting[i].id == id) {
                let cold = !p.slots.contains_key(key);
                if cold && deadline.saturating_duration_since(Instant::now()) < minimum {
                    // UsageGuard removes the ticket, refunds usage and wakes the queue.
                    drop(p);
                    return Err(AcquireError::DeadlineExceeded);
                }
                p.waiting.retain(|t| t.id != id);
                p.turn = (p.turn + 1) % 4;
                let local_turn = p.version_turns.entry(key.to_owned()).or_default();
                *local_turn = (*local_turn + 1) % 4;
                let evicted = if cold && p.slots.len() >= p.max_parallel {
                    let evict = p
                        .slots
                        .iter()
                        .filter(|(_, s)| !s.is_busy())
                        .max_by_key(|(_, s)| s.idle_for())
                        .map(|(k, _)| k.clone());
                    evict.and_then(|k| p.slots.remove(&k))
                } else {
                    None
                };
                let slot = p.slots.entry(key.to_owned()).or_insert_with(make).clone();
                slot.set_busy(true);
                // A release may have woken only waiters that saw this ticket
                // ahead of them. Hand off before potentially slow eviction.
                let handoff = !p.waiting.is_empty() && next(&p).is_some();
                drop(p);
                if handoff {
                    self.inner.cv.notify_all();
                }
                if let Some(old) = evicted {
                    old.evict();
                }
                return Ok((
                    Lease {
                        key: key.to_owned(),
                        slot,
                        inner: self.inner.clone(),
                    },
                    guard,
                ));
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            p = match self.inner.cv.wait_timeout(p, remaining) {
                Ok((guard, _)) => guard,
                Err(poisoned) => {
                    drop(poisoned.into_inner());
                    return Err(AcquireError::LockPoisoned);
                }
            };
        }
    }

    /// 启动闲置回收线程：非忙且闲置超时的会话先占位防新请求，再回收移除。
    pub fn start_reaper(&self) {
        let inner = self.inner.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(REAP_INTERVAL);
            let expired = if let Ok(p) = inner.state.lock() {
                let keys = p
                    .slots
                    .iter()
                    .filter(|(_, s)| !s.is_busy() && s.idle_for() >= inner.cfg.idle_exit)
                    .map(|(k, _)| k.clone())
                    .collect::<Vec<_>>();
                keys.into_iter()
                    .filter_map(|k| {
                        p.slots.get(&k).cloned().map(|slot| {
                            slot.set_busy(true);
                            slot.set_retired(true);
                            (k, slot)
                        })
                    })
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            for (key, slot) in expired {
                slot.evict();
                if let Ok(mut p) = inner.state.lock() {
                    if p.slots.get(&key).is_some_and(|s| Arc::ptr_eq(s, &slot)) {
                        p.slots.remove(&key);
                    }
                }
            }
            inner.cv.notify_all();
        });
    }

    /// 关闭屏障：拒绝新请求并排干全部会话（已租约的请求自行到达终态）。
    pub fn shutdown(&self) {
        let slots = self
            .inner
            .state
            .lock()
            .map(|mut p| {
                p.closing = true;
                p.slots.drain().map(|(_, s)| s).collect::<Vec<_>>()
            })
            .unwrap_or_default();
        self.inner.cv.notify_all();
        for slot in slots {
            slot.evict();
        }
    }

    /// 加锁读池状态；锁中毒返回 None（沿原 lock().is_ok_and 语义）。
    pub fn state<R>(&self, f: impl FnOnce(&PoolState<S>) -> R) -> Option<R> {
        self.inner.state.lock().ok().map(|p| f(&p))
    }
}

#[cfg(test)]
mod tests;
