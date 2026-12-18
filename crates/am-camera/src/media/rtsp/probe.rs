use super::{AtomicBool, Duration, Instant, OpenCategory, OpenError, Ordering, IO_DEADLINE};
use std::sync::{atomic::AtomicUsize, mpsc, Arc};

static ACTIVE: AtomicUsize = AtomicUsize::new(0);

struct Slot(&'static AtomicUsize);
impl Slot {
    fn acquire(count: &'static AtomicUsize) -> Result<Self, OpenError> {
        count
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < 32).then_some(n + 1)
            })
            .map(|_| Self(count))
            .map_err(|_| OpenError::resource("RTSP 预连接已达并发上限"))
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub(super) fn cancelled() -> OpenError {
    OpenError::new(OpenCategory::Cancelled, "RTSP 操作已取消")
}
pub(super) fn check_stop(stop: *const AtomicBool) -> Result<(), OpenError> {
    // SAFETY：仅调用线程读取，沿用 interrupt_cb 的存活约定，后台线程不捕获此指针。
    if !stop.is_null() && unsafe { (*stop).load(Ordering::Acquire) } {
        Err(cancelled())
    } else {
        Ok(())
    }
}

pub(super) fn remaining(deadline: Instant) -> Result<Duration, OpenError> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| OpenError::new(OpenCategory::Timeout, "RTSP 预连接超时"))
}

pub(super) fn run(
    stop: *const AtomicBool,
    task: impl FnOnce(Instant, &AtomicBool) -> Result<(), OpenError> + Send + 'static,
) -> Result<(), OpenError> {
    check_stop(stop)?;
    let deadline = Instant::now() + IO_DEADLINE;
    let slot = Slot::acquire(&ACTIVE)?;
    let (tx, rx) = mpsc::sync_channel(1);
    let abandoned = Arc::new(AtomicBool::new(false));
    let worker = abandoned.clone();
    std::thread::Builder::new()
        .name("rtsp-probe".into())
        .spawn(move || {
            let _slot = slot;
            if !worker.load(Ordering::Acquire) && remaining(deadline).is_ok() {
                let _ = tx.send(task(deadline, &worker));
            }
        })
        .map_err(|_| OpenError::resource("无法启动 RTSP 预连接线程"))?;
    let result = loop {
        let wait = match check_stop(stop).and_then(|_| remaining(deadline)) {
            Ok(left) => left.min(Duration::from_millis(50)),
            Err(e) => break Err(e),
        };
        let reply = rx.recv_timeout(wait);
        if let Err(e) = check_stop(stop).and_then(|_| remaining(deadline)) {
            break Err(e);
        }
        match reply {
            Ok(result) => break result,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break Err(OpenError::resource("RTSP 预连接线程异常退出")),
        }
    };
    abandoned.store(true, Ordering::Release);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stopped_before_open() {
        let stop = AtomicBool::new(true);
        assert_eq!(
            super::super::open_input("rtsp://localhost/test", &stop)
                .err()
                .unwrap()
                .category(),
            OpenCategory::Cancelled
        );
    }
    #[test]
    fn cancel_does_not_join_blocked_worker() {
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let (release, blocked) = mpsc::channel();
        let (done, exit) = mpsc::channel();
        let result = run(&*stop, move |_, abandoned| {
            signal.store(true, Ordering::Release);
            blocked.recv_timeout(Duration::from_secs(3)).unwrap();
            done.send(abandoned.load(Ordering::Acquire)).unwrap();
            Ok(())
        });
        assert_eq!(result.unwrap_err().category(), OpenCategory::Cancelled);
        release.send(()).unwrap();
        assert!(exit.recv_timeout(Duration::from_secs(2)).unwrap());
    }
    #[test]
    fn slot_lasts_until_worker_exit() {
        static COUNT: AtomicUsize = AtomicUsize::new(31);
        let slot = Slot::acquire(&COUNT).unwrap();
        assert!(Slot::acquire(&COUNT).is_err());
        drop(slot);
        assert_eq!(COUNT.load(Ordering::Relaxed), 31);
        assert_eq!(
            remaining(Instant::now()).unwrap_err().category(),
            OpenCategory::Timeout
        );
    }
}
