use crate::{
    abi::*,
    args,
    handles::{Domain, Managed},
    Result,
};
use std::{
    any::Any,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadBudget {
    pub parallel: u32,
    pub total: u32,
    pub slots: u64,
}
impl ThreadBudget {
    fn default_parallel(total: u32) -> u32 {
        total.saturating_sub(1).clamp(1, 4)
    }

    /// Leave one slot for a result notification thread when possible.
    /// Intra-op includes the calling worker, so two consumes one extra slot.
    pub fn default_intra(self) -> u32 {
        if self.total.saturating_sub(self.parallel) >= 2 {
            2
        } else {
            1
        }
    }
}
pub use crate::services::CloseHooks;
pub struct Context {
    pub limits: Mutex<am_limits_t>,
    pub queues: Mutex<[am_queue_policy_t; 6]>,
    pub flags: u64,
    pub runtime_dirs: Vec<String>,
    pub buffers: AtomicUsize,
    pub thread_budget: Option<ThreadBudget>,
    pub services: Mutex<crate::services::Services>,
    #[cfg(all(windows, target_arch = "x86_64", feature = "shared-frames"))]
    pub shared: Mutex<crate::shared::Ledger>,
    #[cfg(all(windows, target_arch = "x86_64", feature = "shared-frames"))]
    pub shared_waiters: Arc<AtomicUsize>,
}
impl Managed for Context {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn is_context(&self) -> bool {
        true
    }
    fn request_close(&self) {
        let hooks = self
            .services
            .lock()
            .ok()
            .and_then(|s| s.get(&std::any::TypeId::of::<CloseHooks>()).cloned())
            .and_then(|s| s.downcast::<CloseHooks>().ok());
        if let Some(hooks) = hooks {
            hooks.request_close();
        }
    }
    fn drained(&self) -> bool {
        self.buffers.load(Ordering::Acquire) == 0
    }
}
pub fn shared_state(domain: &Domain, flags: u64) -> u32 {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        AM_SFP_PLATFORM_UNSUPPORTED as u32
    } else if !domain.shared_compiled
        || !cfg!(feature = "shared-frames")
        || !crate::SHARED_IMPLEMENTED
    {
        AM_SFP_NOT_COMPILED as u32
    } else if flags & AM_INIT_SHARED_FRAMES as u64 != 0 {
        AM_SFP_ENABLED as u32
    } else {
        AM_SFP_DISABLED as u32
    }
}
fn flags_valid(domain: &Domain, flags: u64) -> Result<()> {
    if flags & !(AM_INIT_SHARED_FRAMES as u64) != 0 {
        crate::common::init_note(format!(
            "feature_flags=0x{:x} has undefined bits: only AM_INIT_SHARED_FRAMES=0x1 is defined",
            flags
        ));
        return Err(AM_ERR_SDK_INVALID_ARGUMENT);
    }
    if flags != 0 && shared_state(domain, flags) != AM_SFP_ENABLED as u32 {
        return Err(AM_ERR_SDK_NOT_SUPPORTED);
    }
    Ok(())
}
fn version_valid(version: u32) -> Result<()> {
    if version >> 16 != AM_ABI_VERSION >> 16 || version > AM_ABI_VERSION {
        crate::common::init_note(format!(
            "abi_version=0x{:08x} out of range: accepted 0x{:08x}..0x{:08x} (same ABI major)",
            version,
            (AM_ABI_VERSION >> 16) << 16,
            AM_ABI_VERSION
        ));
        Err(AM_ERR_SDK_ABI_UNSUPPORTED)
    } else {
        Ok(())
    }
}

/// # Safety
/// params须遵循公开init结构及size约定，所有输入只借用到返回。
pub unsafe fn initialize_camera(
    domain: &Domain,
    params: *const amc_init_params_t,
) -> Result<usize> {
    crate::common::clear_init_note();
    let prefix = std::mem::offset_of!(amc_init_params_t, feature_flags);
    let mut p = unsafe { args::read(params, prefix) }?;
    if (p.struct_size as usize) < prefix + 8 {
        p.feature_flags = 0;
    }
    version_valid(p.abi_version)?;
    flags_valid(domain, p.feature_flags)?;
    if p.reserved.iter().any(|v| *v != 0) {
        crate::common::init_note("reserved must be all zero".to_string());
        return Err(AM_ERR_SDK_INVALID_ARGUMENT);
    }
    let directories =
        unsafe { args::runtime_directories(p.runtime_dirs_utf8, p.runtime_dir_count) }?;
    let admission = domain.admit_context()?;
    let dirs = directories.copy_owned()?;
    admission.commit(Arc::new(Context {
        limits: Mutex::new(default_limits(false)),
        queues: Mutex::new(crate::queues::defaults()),
        flags: p.feature_flags,
        runtime_dirs: dirs,
        buffers: AtomicUsize::new(0),
        thread_budget: None,
        services: Mutex::default(),
        #[cfg(all(windows, target_arch = "x86_64", feature = "shared-frames"))]
        shared: Mutex::default(),
        #[cfg(all(windows, target_arch = "x86_64", feature = "shared-frames"))]
        shared_waiters: Arc::new(AtomicUsize::new(0)),
    }))
}

/// # Safety
/// params须遵循公开init结构及size约定，指针数组保持到返回。
pub unsafe fn initialize_vision(
    domain: &Domain,
    params: *const amv_init_params_t,
) -> Result<usize> {
    crate::common::clear_init_note();
    let prefix = std::mem::offset_of!(amv_init_params_t, feature_flags);
    let mut p = unsafe { args::read(params, prefix) }?;
    if (p.struct_size as usize) < prefix + 8 {
        p.feature_flags = 0;
    }
    version_valid(p.abi_version)?;
    flags_valid(domain, p.feature_flags)?;
    if p.reserved.iter().any(|v| *v != 0) {
        crate::common::init_note("reserved must be all zero".to_string());
        return Err(AM_ERR_SDK_INVALID_ARGUMENT);
    }
    let directories =
        unsafe { args::runtime_directories(p.runtime_dirs_utf8, p.runtime_dir_count) }?;
    let admission = domain.admit_context()?;
    let dirs = directories.copy_owned()?;
    let mut existing = domain
        .thread_config
        .lock()
        .map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?;
    let machine = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1);
    let total = if p.total_thread_budget == 0 {
        existing.map(|b| b.total).unwrap_or(machine)
    } else {
        p.total_thread_budget
    };
    let parallel = if p.infer_threads == 0 {
        existing
            .map(|b| b.parallel)
            .unwrap_or_else(|| ThreadBudget::default_parallel(total))
    } else {
        p.infer_threads
    };
    let slots = if p.domain_infer_slots == 0 {
        existing.map(|b| b.slots).unwrap_or(SDK_DOMAIN_INFER_SLOTS)
    } else {
        p.domain_infer_slots
    };
    // 逐字段报「字段名/传入值/合法区间」（P1-3/P1-6），经 amv_get_init_error 下发。
    if total == 0 || total > machine {
        crate::common::init_note(format!(
            "total_thread_budget={} out of range: valid 1..={} (0=auto: machine logical cores)",
            p.total_thread_budget, machine
        ));
        return Err(AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
    }
    let parallel_cap = total.min(4);
    if parallel == 0 || parallel > parallel_cap {
        crate::common::init_note(format!(
            "infer_threads={} out of range: valid 1..={} (0=auto; cap=min(total_thread_budget,4))",
            p.infer_threads, parallel_cap
        ));
        return Err(AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
    }
    if slots == 0 || slots > SDK_DOMAIN_INFER_SLOTS {
        crate::common::init_note(format!(
            "domain_infer_slots={} out of range: valid 1..={} (0=auto/inherit the existing executor)",
            p.domain_infer_slots, SDK_DOMAIN_INFER_SLOTS
        ));
        return Err(AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
    }
    let budget = ThreadBudget {
        parallel,
        total,
        slots,
    };
    if existing.is_some_and(|value| value != budget) {
        crate::common::init_note(
            "thread configuration differs from the in-process executor singleton; pass 0 to inherit"
                .to_string(),
        );
        return Err(AM_ERR_SDK_INVALID_ARGUMENT);
    }
    let mut limits = default_limits(true);
    limits.infer_parallelism = parallel;
    let key = admission.commit(Arc::new(Context {
        limits: Mutex::new(limits),
        queues: Mutex::new(crate::queues::defaults()),
        flags: p.feature_flags,
        runtime_dirs: dirs,
        buffers: AtomicUsize::new(0),
        thread_budget: Some(budget),
        services: Mutex::default(),
        #[cfg(all(windows, target_arch = "x86_64", feature = "shared-frames"))]
        shared: Mutex::default(),
        #[cfg(all(windows, target_arch = "x86_64", feature = "shared-frames"))]
        shared_waiters: Arc::new(AtomicUsize::new(0)),
    }))?;
    *existing = Some(budget);
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn abi_same_major_versions_up_to_current_accepted_others_rejected() {
        assert_eq!(version_valid(0x0002_0000), Ok(()));
        assert_eq!(version_valid(AM_ABI_VERSION), Ok(()));
        assert_eq!(
            version_valid(AM_ABI_VERSION + 1),
            Err(AM_ERR_SDK_ABI_UNSUPPORTED)
        );
        assert_eq!(version_valid(0x0001_0000), Err(AM_ERR_SDK_ABI_UNSUPPORTED));
        assert_eq!(version_valid(0x0001_0009), Err(AM_ERR_SDK_ABI_UNSUPPORTED));
        assert_eq!(version_valid(0), Err(AM_ERR_SDK_ABI_UNSUPPORTED));
    }
    #[test]
    fn old_or_partial_feature_field_is_ignored_and_contexts_are_bounded() {
        let domain = Domain::new(false);
        let params = amc_init_params_t {
            struct_size: (std::mem::offset_of!(amc_init_params_t, feature_flags) + 4) as u32,
            abi_version: AM_ABI_VERSION,
            feature_flags: 1,
            ..Default::default()
        };
        let mut keys = Vec::new();
        for _ in 0..SDK_MAX_CONTEXTS {
            keys.push(unsafe { initialize_camera(&domain, &params) }.unwrap());
        }
        assert_eq!(
            unsafe { initialize_camera(&domain, &params) }.unwrap_err(),
            AM_ERR_SDK_RESOURCE_EXHAUSTED
        );
        for key in keys {
            domain.close(key, 0).unwrap();
            domain.destroy(key).unwrap();
        }
        let full = amc_init_params_t {
            abi_version: AM_ABI_VERSION,
            feature_flags: 2,
            ..Default::default()
        };
        assert_eq!(
            unsafe { initialize_camera(&domain, &full) }.unwrap_err(),
            AM_ERR_SDK_INVALID_ARGUMENT
        );
    }
    #[test]
    fn defaults_reserve_a_callback_without_oversubscription() {
        for (total, parallel, intra) in [
            (1, 1, 1),
            (2, 1, 1),
            (3, 2, 1),
            (4, 3, 1),
            (5, 4, 1),
            (6, 4, 2),
            (8, 4, 2),
            (16, 4, 2),
        ] {
            let budget = ThreadBudget {
                total,
                parallel: ThreadBudget::default_parallel(total),
                slots: 1,
            };
            assert_eq!((budget.parallel, budget.default_intra()), (parallel, intra));
            assert!(parallel + intra - 1 + u32::from(total > 1) <= total);
        }
    }

    #[test]
    fn vision_configuration_is_singleton_and_must_not_silently_change() {
        let domain = Domain::new(true);
        let first = amv_init_params_t {
            abi_version: AM_ABI_VERSION,
            domain_infer_slots: 2,
            ..Default::default()
        };
        let key = unsafe { initialize_vision(&domain, &first) }.unwrap();
        let changed = amv_init_params_t {
            domain_infer_slots: 3,
            ..first
        };
        assert_eq!(
            unsafe { initialize_vision(&domain, &changed) }.unwrap_err(),
            AM_ERR_SDK_INVALID_ARGUMENT
        );
        let inherited = amv_init_params_t {
            domain_infer_slots: 0,
            ..first
        };
        let second = unsafe { initialize_vision(&domain, &inherited) }.unwrap();
        domain.close(second, 0).unwrap();
        domain.destroy(second).unwrap();
        domain.close(key, 0).unwrap();
        domain.destroy(key).unwrap();
    }
}

#[cfg(test)]
mod admission_tests {
    use super::*;
    #[test]
    fn invalid_directories_are_checked_before_a_pending_slot_is_taken() {
        let domain = Domain::new(false);
        let admissions: Vec<_> = (0..SDK_MAX_CONTEXTS)
            .map(|_| domain.admit_context().unwrap())
            .collect();
        let pointer = c"relative".as_ptr();
        let params = amc_init_params_t {
            abi_version: AM_ABI_VERSION,
            runtime_dirs_utf8: &pointer,
            runtime_dir_count: 1,
            ..Default::default()
        };
        assert_eq!(
            unsafe { initialize_camera(&domain, &params) },
            Err(AM_ERR_SDK_INVALID_ARGUMENT)
        );
        drop(admissions);
        assert!(domain.idle_for_unload());
        println!(
            "runtime_directory_plan_inline_bytes={} context_admission_inline_bytes={}",
            std::mem::size_of::<args::RuntimeDirectories<'static>>(),
            std::mem::size_of::<crate::handles::ContextAdmission<'static>>()
        );
    }
    #[test]
    fn invalid_vision_budget_returns_admission_and_does_not_commit_configuration() {
        let domain = Domain::new(true);
        let params = amv_init_params_t {
            abi_version: AM_ABI_VERSION,
            total_thread_budget: u32::MAX,
            ..Default::default()
        };
        assert_eq!(
            unsafe { initialize_vision(&domain, &params) },
            Err(AM_ERR_SDK_LIMIT_OUT_OF_RANGE)
        );
        assert_eq!(*domain.thread_config.lock().unwrap(), None);
        assert!(domain.idle_for_unload());
        let params = amv_init_params_t {
            total_thread_budget: 1,
            infer_threads: 1,
            domain_infer_slots: 1,
            ..params
        };
        let key = unsafe { initialize_vision(&domain, &params) }.unwrap();
        assert_eq!(
            *domain.thread_config.lock().unwrap(),
            Some(ThreadBudget {
                parallel: 1,
                total: 1,
                slots: 1
            })
        );
        domain.close(key, 0).unwrap();
        domain.destroy(key).unwrap();
        assert!(domain.idle_for_unload());
    }

    #[test]
    fn init_failure_details_report_field_value_and_bounds() {
        // INIT_ERROR 为进程单槽：init_error/get_init_error 全部串行在本测试内验证。
        fn message_of(code: i32) -> String {
            crate::common::init_error(code);
            let mut out = am_init_error_t::default();
            unsafe { crate::common::get_init_error(&mut out) }.unwrap();
            // 写入方保证以 NUL 结尾；按 C 字符串读取，不依赖字符类型的符号性。
            unsafe { std::ffi::CStr::from_ptr(out.message.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        }
        let domain = Domain::new(true);
        let params = amv_init_params_t {
            abi_version: AM_ABI_VERSION,
            total_thread_budget: 1,
            infer_threads: 2,
            ..Default::default()
        };
        let code = unsafe { initialize_vision(&domain, &params) }.unwrap_err();
        assert_eq!(code, AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
        let message = message_of(code);
        assert!(message.starts_with("sdk.limitOutOfRange: "), "{message}");
        assert!(message.contains("infer_threads=2"), "{message}");
        assert!(message.contains("valid 1..=1"), "{message}");

        let params = amv_init_params_t {
            abi_version: AM_ABI_VERSION,
            total_thread_budget: u32::MAX,
            ..Default::default()
        };
        let code = unsafe { initialize_vision(&domain, &params) }.unwrap_err();
        let message = message_of(code);
        assert!(
            message.contains("total_thread_budget=4294967295"),
            "{message}"
        );
        assert!(message.contains("machine logical cores"), "{message}");

        let camera = Domain::new(false);
        let params = amc_init_params_t {
            abi_version: AM_ABI_VERSION,
            runtime_dir_count: SDK_MAX_RUNTIME_DIRECTORIES as u32 + 1,
            ..Default::default()
        };
        let code = unsafe { initialize_camera(&camera, &params) }.unwrap_err();
        assert_eq!(code, AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
        let message = message_of(code);
        assert!(message.contains("runtime_dir_count=17"), "{message}");
        assert!(message.contains("valid 0..=16"), "{message}");

        // 无详情时保持纯状态名；成功 init 清空暂存备注，不串扰后续失败详情。
        let domain = Domain::new(true);
        let params = amv_init_params_t {
            abi_version: AM_ABI_VERSION,
            domain_infer_slots: 2,
            ..Default::default()
        };
        let key = unsafe { initialize_vision(&domain, &params) }.unwrap();
        let bare = message_of(AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
        assert_eq!(bare, "sdk.limitOutOfRange");
        domain.close(key, 0).unwrap();
        domain.destroy(key).unwrap();
    }
}
