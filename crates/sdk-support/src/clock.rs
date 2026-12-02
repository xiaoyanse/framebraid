/// 两库/跨进程使用同机单调时钟的原始时基（Windows 为 QPC，其余为系统单调时钟），不减进程启动点。
pub fn monotonic_ms() -> i64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Performance::{
            QueryPerformanceCounter, QueryPerformanceFrequency,
        };
        let mut counter = 0i64;
        let mut frequency = 0i64;
        // Win32写入两个本地整数，无调用方指针参与。
        unsafe {
            QueryPerformanceCounter(&mut counter);
            QueryPerformanceFrequency(&mut frequency);
        }
        if frequency <= 0 {
            return i64::MIN;
        }
        ((counter as i128 * 1000) / frequency as i128) as i64
    }
    #[cfg(not(windows))]
    {
        let mut now = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // 系统调用只写入调用方传入的 timespec。
        let failed = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) } != 0;
        if failed {
            return i64::MIN;
        }
        ((now.tv_sec as i128 * 1000) + (now.tv_nsec as i128 / 1_000_000)) as i64
    }
}
