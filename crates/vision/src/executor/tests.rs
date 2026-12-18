//! 执行池单测：公平轮转、预算门、租约释放与关闭/回收语义。
use super::*;
use std::sync::atomic::AtomicBool;

struct Dummy {
    busy: AtomicBool,
    retired: AtomicBool,
    last_used: Mutex<Instant>,
}
impl Dummy {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            busy: AtomicBool::new(false),
            retired: AtomicBool::new(false),
            last_used: Mutex::new(Instant::now()),
        })
    }
}
impl FairSlot for Dummy {
    fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }
    fn set_busy(&self, busy: bool) {
        self.busy.store(busy, Ordering::Release);
    }
    fn is_retired(&self) -> bool {
        self.retired.load(Ordering::Acquire)
    }
    fn set_retired(&self, retired: bool) {
        self.retired.store(retired, Ordering::Release);
    }
    fn mark_used(&self) {
        if let Ok(mut used) = self.last_used.lock() {
            *used = Instant::now();
        }
    }
    fn idle_for(&self) -> Duration {
        self.last_used
            .lock()
            .map(|t| t.elapsed())
            .unwrap_or_default()
    }
    fn evict(&self) {
        self.set_retired(true);
    }
}

fn executor(parallel: usize, waiting: usize, usage: usize) -> FairExecutor<Dummy> {
    FairExecutor::new(ExecutorConfig {
        max_parallel: parallel,
        max_waiting: waiting,
        max_usage: usage,
        idle_exit: Duration::from_secs(300),
    })
}
fn soon(millis: u64) -> Instant {
    Instant::now() + Duration::from_millis(millis)
}

/// 迁移自 app-core：公平轮转与空侧放行断言原样。
#[test]
fn fair_turn_and_empty_side_yields() {
    let mut p = PoolState::<Dummy>::default();
    p.waiting.push_back(Ticket {
        id: 1,
        key: "a".into(),
        kind: RequestClass::Interactive,
    });
    p.waiting.push_back(Ticket {
        id: 2,
        key: "b".into(),
        kind: RequestClass::Background,
    });
    assert_eq!(next(&p), Some(0));
    for turn in 1..4 {
        p.turn = turn;
        assert_eq!(next(&p), Some(1));
    }
    p.waiting.pop_front();
    p.turn = 0;
    assert_eq!(next(&p), Some(0));
}

/// 迁移自 app-core：快键不得侵占慢键的交互拍。
#[test]
fn fast_key_cannot_consume_slow_keys_interactive_turn() {
    let mut p = PoolState::<Dummy> {
        turn: 1,
        ..PoolState::default()
    };
    p.waiting.push_back(Ticket {
        id: 1,
        key: "slow".into(),
        kind: RequestClass::Interactive,
    });
    p.waiting.push_back(Ticket {
        id: 2,
        key: "slow".into(),
        kind: RequestClass::Background,
    });
    for turn in [2, 3, 0, 1, 2, 3, 0, 1] {
        p.turn = turn;
        assert_eq!(next(&p), Some(0));
    }
    p.version_turns.insert("slow".into(), 1);
    assert_eq!(next(&p), Some(1));
}

/// 迁移自 app-core：在途键忙则同键不可入、异键可入。
#[test]
fn busy_key_unavailable_but_other_key_admissible() {
    let busy_slot = Dummy::new();
    busy_slot.set_busy(true);
    let mut p = PoolState::<Dummy>::default();
    p.slots.insert("old".into(), busy_slot);
    p.waiting.push_back(Ticket {
        id: 9,
        key: "new".into(),
        kind: RequestClass::Interactive,
    });
    assert!(available(&p, "new"));
    assert_eq!(next(&p), Some(0));
    assert!(!available(&p, "old"));
}

/// 满队列立即拒绝（未接受，无守卫）。
#[test]
fn queue_full_rejects_immediately() {
    let pool = executor(1, 0, usize::MAX);
    let err = pool
        .acquire("a", soon(200), RequestClass::Interactive, 0, Dummy::new)
        .unwrap_err();
    assert_eq!(err, AcquireError::CapacityExceeded);
}

/// 在途用量超上限立即拒绝；守卫释放后退账可再入。
#[test]
fn usage_budget_blocks_until_guard_released() {
    let pool = executor(1, 16, 100);
    let (lease, guard) = pool
        .acquire("a", soon(1000), RequestClass::Interactive, 60, Dummy::new)
        .unwrap();
    assert_eq!(
        pool.acquire("a", soon(200), RequestClass::Background, 50, Dummy::new)
            .unwrap_err(),
        AcquireError::CapacityExceeded
    );
    drop(lease);
    drop(guard);
    assert!(pool
        .acquire("a", soon(1000), RequestClass::Interactive, 100, Dummy::new)
        .is_ok());
}

/// 唯一槽被占时，等待者到期返回 DeadlineExceeded；释放后可复用同会话。
#[test]
fn deadline_exceeded_while_slot_busy_and_reuse_after_release() {
    let pool = executor(1, 16, usize::MAX);
    let (lease, guard) = pool
        .acquire("a", soon(1000), RequestClass::Interactive, 0, Dummy::new)
        .unwrap();
    assert_eq!(
        pool.acquire("b", soon(150), RequestClass::Background, 0, Dummy::new)
            .unwrap_err(),
        AcquireError::DeadlineExceeded
    );
    let slot = lease.slot.clone();
    drop(lease);
    drop(guard);
    let (again, again_guard) = pool
        .acquire("a", soon(1000), RequestClass::Interactive, 0, Dummy::new)
        .unwrap();
    // 同键复用池内既有会话，不重复建槽
    assert!(Arc::ptr_eq(&slot, &again.slot));
    drop(again);
    drop(again_guard);
}

/// 关闭屏障：shutdown 后新请求拒绝、既有会话被回收。
#[test]
fn shutdown_rejects_new_and_evicts_slots() {
    let pool = executor(2, 16, usize::MAX);
    let (lease, guard) = pool
        .acquire("a", soon(1000), RequestClass::Interactive, 0, Dummy::new)
        .unwrap();
    let slot = lease.slot.clone();
    drop(lease);
    drop(guard);
    pool.shutdown();
    assert!(slot.is_retired());
    assert_eq!(
        pool.acquire("a", soon(200), RequestClass::Interactive, 0, Dummy::new)
            .unwrap_err(),
        AcquireError::ShuttingDown
    );
}

/// 回归（丢唤醒）：同键多线程排队、先守卫后租约释放（宿主次序），修前反复等满截止，修后零次。
#[test]
fn guard_first_release_never_strands_head_waiter() {
    let pool = executor(2, 16, usize::MAX);
    let deadline_hits = Arc::new(AtomicU64::new(0));
    let grants = Arc::new(AtomicU64::new(0));
    let stop = Instant::now() + Duration::from_secs(4);
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let pool = pool.clone();
            let deadline_hits = Arc::clone(&deadline_hits);
            let grants = Arc::clone(&grants);
            std::thread::spawn(move || {
                while Instant::now() < stop {
                    let deadline = Instant::now() + Duration::from_secs(2);
                    match pool.acquire("hot", deadline, RequestClass::Background, 1, Dummy::new) {
                        Ok((lease, guard)) => {
                            grants.fetch_add(1, Ordering::Relaxed);
                            std::thread::sleep(Duration::from_millis(2));
                            drop(guard);
                            drop(lease);
                        }
                        Err(AcquireError::DeadlineExceeded) => {
                            deadline_hits.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(error) => panic!("{error:?}"),
                    }
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    let (hits, grants) = (
        deadline_hits.load(Ordering::Relaxed),
        grants.load(Ordering::Relaxed),
    );
    assert_eq!(
        hits, 0,
        "有等待线程睡到截止：丢唤醒（等满截止 {hits} 次，放行 {grants} 次）"
    );
    assert!(grants > 500, "放行次数远低于节奏：{grants}");
}

/// 回归：租约在途时槽被退役，归还后旧槽从池内摘除，同键再入重建未退役新槽。
#[test]
fn lease_drop_removes_retired_slot_and_next_acquire_rebuilds() {
    let pool = executor(2, 16, usize::MAX);
    let (lease, guard) = pool
        .acquire("a", soon(1000), RequestClass::Interactive, 0, Dummy::new)
        .unwrap();
    let old = lease.slot.clone();
    old.set_retired(true);
    drop(lease);
    drop(guard);
    assert!(!old.is_busy(), "归还后旧槽应不再忙碌");
    let old_slot_removed = pool.state(|p| !p.slots.contains_key("a"));
    assert_eq!(old_slot_removed, Some(true), "退役旧槽归还后应从池内摘除");
    let (next_lease, next_guard) = pool
        .acquire("a", soon(1000), RequestClass::Interactive, 0, Dummy::new)
        .unwrap();
    assert!(
        !Arc::ptr_eq(&old, &next_lease.slot),
        "同键再入应拿到重建的新槽"
    );
    assert!(!next_lease.slot.is_retired(), "重建的新槽不应带退役标记");
    drop(next_lease);
    drop(next_guard);
}

/// 回归：租约在途时同键槽已被替换，归还旧租约不得误摘映射到同键的替换槽。
#[test]
fn lease_drop_spares_replacement_slot_mapped_to_same_key() {
    let pool = executor(2, 16, usize::MAX);
    let (lease, guard) = pool
        .acquire("a", soon(1000), RequestClass::Interactive, 0, Dummy::new)
        .unwrap();
    let old = lease.slot.clone();
    old.set_retired(true);
    let replacement = Dummy::new();
    {
        let mut p = pool.inner.state.lock().unwrap();
        p.slots.insert("a".into(), replacement.clone());
    }
    drop(lease);
    drop(guard);
    assert!(!old.is_busy(), "归还后旧槽应不再忙碌");
    let kept_replacement = pool.state(|p| {
        p.slots
            .get("a")
            .is_some_and(|s| Arc::ptr_eq(s, &replacement))
    });
    assert_eq!(
        kept_replacement,
        Some(true),
        "归还旧租约不得误摘映射到同键的替换槽"
    );
}

/// 回归：池锁中毒时归还租约走锁外回退——不 panic、清忙位并刷新使用时刻。
#[test]
fn lease_drop_clears_busy_when_pool_lock_poisoned() {
    let pool = executor(2, 16, usize::MAX);
    let (lease, guard) = pool
        .acquire("a", soon(1000), RequestClass::Interactive, 0, Dummy::new)
        .unwrap();
    let slot = lease.slot.clone();
    let poisoner = {
        let pool = pool.clone();
        std::thread::spawn(move || {
            let _held = pool.inner.state.lock().unwrap();
            panic!("poison pool lock");
        })
    };
    assert!(poisoner.join().is_err(), "毒化线程应在持锁状态下 panic");
    let before_drop = Instant::now();
    drop(lease);
    drop(guard);
    assert!(!slot.is_busy(), "锁中毒回退路径应清除忙碌位");
    assert_eq!(
        pool.state(|p| p.slots.len()),
        None,
        "池锁中毒后 state 应返回 None"
    );
    assert!(
        *slot.last_used.lock().unwrap() >= before_drop,
        "锁中毒回退路径应刷新使用时刻"
    );
}

#[test]
fn acquiring_one_free_slot_wakes_the_next_ticket_before_release() {
    let pool = executor(2, 4, 16);
    // Model the queue under the pool lock. The background waiter sleeps
    // while both slots are busy. No release notification can rescue it.
    {
        let mut p = pool.inner.state.lock().unwrap();
        for key in ["a", "b"] {
            let slot = Dummy::new();
            slot.set_busy(true);
            p.slots.insert(key.into(), slot);
        }
    }
    let other = pool.clone();
    let waiter = std::thread::spawn(move || {
        other.acquire("d", soon(3000), RequestClass::Background, 1, Dummy::new)
    });
    let limit = soon(2000);
    loop {
        let p = pool.inner.state.lock().unwrap();
        if !p.waiting.is_empty() {
            for slot in p.slots.values() {
                slot.set_busy(false);
            }
            break;
        }
        drop(p);
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    // Interactive wins turn zero, leaving another available slot.
    let first = pool
        .acquire("c", soon(2000), RequestClass::Interactive, 1, Dummy::new)
        .unwrap();
    let second = waiter.join().unwrap().unwrap();
    assert_eq!(pool.inner.state.lock().unwrap().usage, 2);
    drop((first, second));
    assert_eq!(pool.inner.state.lock().unwrap().usage, 0);
}

#[test]
fn cold_rejection_refunds_usage_without_consuming_turns_or_evicting() {
    let pool = executor(2, 2, 2);
    let class = RequestClass::Interactive;
    let (a, ga) = pool.acquire("a", soon(2000), class, 1, Dummy::new).unwrap();
    let (b, gb) = pool.acquire("b", soon(2000), class, 1, Dummy::new).unwrap();
    let warm = a.slot.clone();
    let busy = b.slot.clone();
    drop((a, ga));
    let turn = pool.inner.state.lock().unwrap().turn;
    for _ in 0..8 {
        assert_eq!(
            pool.acquire_with_cold_budget(
                "c",
                soon(1000),
                class,
                1,
                Duration::from_secs(5),
                || panic!("cold factory")
            )
            .unwrap_err(),
            AcquireError::DeadlineExceeded
        );
        let p = pool.inner.state.lock().unwrap();
        assert_eq!(p.usage, 1);
        assert!(p.waiting.is_empty());
        assert_eq!(p.turn, turn);
        assert!(!p.version_turns.contains_key("c"));
        assert!(!warm.is_retired());
    }
    let hot = pool
        .acquire_with_cold_budget("a", soon(1000), class, 1, Duration::MAX, || {
            panic!("warm factory")
        })
        .unwrap();
    assert!(Arc::ptr_eq(&warm, &hot.0.slot));
    drop(hot);
    *busy.last_used.lock().unwrap() = Instant::now() - Duration::from_secs(30);
    let replacement = pool
        .acquire_with_cold_budget(
            "c",
            soon(2000),
            class,
            1,
            Duration::from_millis(1),
            Dummy::new,
        )
        .unwrap();
    assert!(warm.is_retired());
    assert!(!busy.is_retired());
    drop((replacement, b, gb));
    *busy.last_used.lock().unwrap() = Instant::now() - Duration::from_secs(30);
    let _last = pool.acquire("d", soon(2000), class, 2, Dummy::new).unwrap();
    assert!(busy.is_retired());
}

#[test]
fn queued_cold_ticket_rechecks_time_after_waiting() {
    let pool = executor(1, 2, 2);
    let class = RequestClass::Background;
    let active = pool.acquire("a", soon(1000), class, 1, Dummy::new).unwrap();
    let original = active.0.slot.clone();
    let other = pool.clone();
    let deadline = soon(3000);
    let worker = std::thread::spawn(move || {
        other.acquire_with_cold_budget(
            "b",
            deadline,
            class,
            1,
            Duration::from_millis(2800),
            Dummy::new,
        )
    });
    while pool.inner.state.lock().unwrap().waiting.is_empty() {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    std::thread::sleep(Duration::from_millis(220));
    drop(active);
    assert_eq!(
        worker.join().unwrap().unwrap_err(),
        AcquireError::DeadlineExceeded
    );
    assert!(!original.is_retired());
    let p = pool.inner.state.lock().unwrap();
    assert_eq!(p.usage, 0);
    assert!(p.waiting.is_empty());
}
