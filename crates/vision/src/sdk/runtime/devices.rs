//! 显式设备探测；CUDA ordinal独立于视频DXGI索引，不读取宿主配置。
use serde::Serialize;
use std::{
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};
static PROBE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub enum DeviceProbeFailure {
    Busy,
    InvalidBudget,
    UnsupportedPlatform,
    BudgetExhausted,
    SystemLibrary(u32),
    MissingSymbol(&'static str),
    Driver {
        operation: &'static str,
        code: i32,
    },
    /// 驱动库按 soname 装载失败（dlopen libcuda.so.1 不命中），如实报告不冒充空结果。
    LibraryOpen,
}
#[derive(Clone, Debug, Serialize)]
pub struct CudaDevice {
    pub ordinal: u32,
    pub name: String,
    pub uuid: Option<String>,
}
/// RK3588 NPU 子报告（合同可选成员 npu，ABI 2.1）：版本/核数可读则报、
/// 不可读如实标未知（成员缺省=不可用，不以 null 冒充已检出）。
#[derive(Clone, Debug, Serialize)]
pub struct NpuDeviceReport {
    pub vendor: &'static str,
    pub runtime_version: Option<String>,
    pub driver_version: Option<String>,
    pub core_count: Option<u32>,
}
/// RK3588 NPU devfreq 节点（存在性判据）：矩阵第六行 hw 臂与探测 npu 组装共用。
pub const NPU_DEVFREQ_NODE: &str = "/sys/class/devfreq/fdab0000.npu";
/// 文件级 NPU 存在性（不装载驱动、不改状态）；非 Linux/安卓平台恒否。
pub fn npu_node_present() -> bool {
    cfg!(any(target_os = "linux", target_os = "android")) && Path::new(NPU_DEVFREQ_NODE).exists()
}
fn detect_npu() -> Option<NpuDeviceReport> {
    if !npu_node_present() {
        return None;
    }
    Some(NpuDeviceReport {
        vendor: "rockchip",
        runtime_version: crate::engine::rknn::VERSIONS.get().map(|v| v.0.clone()),
        driver_version: crate::engine::rknn::VERSIONS
            .get()
            .and_then(|v| v.1.clone())
            .or_else(|| {
                std::fs::read_to_string("/sys/kernel/debug/rknpu/version")
                    .ok()
                    .map(|v| v.trim().to_owned())
                    .filter(|v| !v.is_empty())
            }),
        core_count: None,
    })
}
#[derive(Clone, Debug, Serialize)]
pub struct DeviceProbeReport {
    pub schema: &'static str,
    pub cpu_logical_parallelism: usize,
    pub cuda_driver_present: bool,
    pub cuda_initialized: bool,
    pub cuda_driver_version: Option<i32>,
    pub cuda_visible_count: Option<u32>,
    pub cuda_devices: Vec<CudaDevice>,
    pub limit_reached: bool,
    pub stopped: Option<DeviceProbeFailure>,
    pub elapsed_ms: u64,
    pub soft_budget_exceeded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub npu: Option<NpuDeviceReport>,
}
/// 最多16个设备，预算在原生调用之间检查，不强杀驱动；不创建ORT模型或GPU上下文。
pub fn probe(budget: Duration) -> std::result::Result<DeviceProbeReport, DeviceProbeFailure> {
    if budget.is_zero() || budget > Duration::from_secs(5) {
        return Err(DeviceProbeFailure::InvalidBudget);
    }
    let _guard = PROBE.try_lock().map_err(|_| DeviceProbeFailure::Busy)?;
    let start = Instant::now();
    let mut report = DeviceProbeReport {
        schema: "framebraid.inference-devices/1",
        cpu_logical_parallelism: std::thread::available_parallelism().map_or(1, |v| v.get()),
        cuda_driver_present: false,
        cuda_initialized: false,
        cuda_driver_version: None,
        cuda_visible_count: None,
        cuda_devices: Vec::new(),
        limit_reached: false,
        stopped: None,
        elapsed_ms: 0,
        soft_budget_exceeded: false,
        npu: detect_npu(),
    };
    report.stopped = walk(&mut report, start, budget).err();
    report.elapsed_ms = start.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
    report.soft_budget_exceeded = start.elapsed() > budget;
    Ok(report)
}
#[cfg(not(any(
    all(windows, target_pointer_width = "64"),
    all(target_os = "linux", target_arch = "aarch64"),
)))]
fn walk(
    _: &mut DeviceProbeReport,
    _: Instant,
    _: Duration,
) -> std::result::Result<(), DeviceProbeFailure> {
    Err(DeviceProbeFailure::UnsupportedPlatform)
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn walk(
    report: &mut DeviceProbeReport,
    start: Instant,
    budget: Duration,
) -> std::result::Result<(), DeviceProbeFailure> {
    use std::ffi::{c_char, c_void};
    // libcuda.so.1 经系统装载器解析域装载（JetPack 由 ldconfig 暴露候选，
    // 与 backend.rs 的固定路径文件级快速判据互补）；候选名同 driver_sys 既有约定。
    let check = || {
        if start.elapsed() >= budget {
            Err(DeviceProbeFailure::BudgetExhausted)
        } else {
            Ok(())
        }
    };
    check()?;
    // 句柄进程存活期内保活：cuInit 已触达驱动，随函数返回 dlclose 会使符号失效
    // （与 gpu/driver_sys、gpu/cuda_sys 的 forget 保活同策略）。
    let library: &'static libloading::Library = Box::leak(Box::new(
        unsafe { libloading::Library::new("libcuda.so.1") }
            .map_err(|_| DeviceProbeFailure::LibraryOpen)?,
    ));
    report.cuda_driver_present = true;
    let symbol = |name: &[u8],
                  label: &'static str|
     -> std::result::Result<*mut c_void, DeviceProbeFailure> {
        unsafe { library.get(name) }
            .map(|sym| *sym)
            .map_err(|_| DeviceProbeFailure::MissingSymbol(label))
    };
    let init: unsafe extern "C" fn(u32) -> i32 =
        unsafe { std::mem::transmute(symbol(b"cuInit", "cuInit")?) };
    let count: unsafe extern "C" fn(*mut i32) -> i32 =
        unsafe { std::mem::transmute(symbol(b"cuDeviceGetCount", "cuDeviceGetCount")?) };
    let get: unsafe extern "C" fn(*mut i32, i32) -> i32 =
        unsafe { std::mem::transmute(symbol(b"cuDeviceGet", "cuDeviceGet")?) };
    let name: unsafe extern "C" fn(*mut c_char, i32, i32) -> i32 =
        unsafe { std::mem::transmute(symbol(b"cuDeviceGetName", "cuDeviceGetName")?) };
    let version: unsafe extern "C" fn(*mut i32) -> i32 =
        unsafe { std::mem::transmute(symbol(b"cuDriverGetVersion", "cuDriverGetVersion")?) };
    let uuid = unsafe { library.get::<*mut c_void>(b"cuDeviceGetUuid_v2") }
        .ok()
        .map(|sym| *sym);
    let status = |operation, code| {
        if code == 0 {
            Ok(())
        } else {
            Err(DeviceProbeFailure::Driver { operation, code })
        }
    };
    check()?;
    status("cuInit", unsafe { init(0) })?;
    report.cuda_initialized = true;
    let mut value = 0;
    check()?;
    status("cuDriverGetVersion", unsafe { version(&mut value) })?;
    report.cuda_driver_version = Some(value);
    check()?;
    status("cuDeviceGetCount", unsafe { count(&mut value) })?;
    let total = u32::try_from(value).map_err(|_| DeviceProbeFailure::Driver {
        operation: "cuDeviceGetCount.invalidCount",
        code: value,
    })?;
    report.cuda_visible_count = Some(total);
    report.limit_reached = total > 16;
    for ordinal in 0..total.min(16) {
        let mut device = 0;
        let mut label = [0u8; 256];
        check()?;
        status("cuDeviceGet", unsafe { get(&mut device, ordinal as i32) })?;
        check()?;
        status("cuDeviceGetName", unsafe {
            name(label.as_mut_ptr().cast(), label.len() as i32, device)
        })?;
        let end = label.iter().position(|b| *b == 0).unwrap_or(label.len());
        let mut row = CudaDevice {
            ordinal,
            name: String::from_utf8_lossy(&label[..end]).into_owned(),
            uuid: None,
        };
        if let Some(get_uuid) = uuid {
            let get_uuid: unsafe extern "C" fn(*mut u8, i32) -> i32 =
                unsafe { std::mem::transmute(get_uuid) };
            let mut bytes = [0u8; 16];
            check()?;
            if unsafe { get_uuid(bytes.as_mut_ptr(), device) } == 0 {
                row.uuid = Some(bytes.iter().map(|b| format!("{b:02x}")).collect());
            }
        }
        report.cuda_devices.push(row);
    }
    Ok(())
}

#[cfg(all(windows, target_pointer_width = "64"))]
fn walk(
    report: &mut DeviceProbeReport,
    start: Instant,
    budget: Duration,
) -> std::result::Result<(), DeviceProbeFailure> {
    use std::{
        ffi::{c_char, c_void, CStr},
        ptr,
    };
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemDirectoryW(out: *mut u16, size: u32) -> u32;
        fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }
    struct Library(*mut c_void);
    impl Drop for Library {
        fn drop(&mut self) {
            unsafe {
                FreeLibrary(self.0);
            }
        }
    }
    let check = || {
        if start.elapsed() >= budget {
            Err(DeviceProbeFailure::BudgetExhausted)
        } else {
            Ok(())
        }
    };
    check()?;
    let mut path = [0u16; 32768];
    let n = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), path.len() as u32) } as usize;
    if n == 0 || n + 12 >= path.len() {
        return Err(DeviceProbeFailure::SystemLibrary(unsafe { GetLastError() }));
    }
    let mut path = path[..n].to_vec();
    path.extend("\\nvcuda.dll\0".encode_utf16());
    check()?;
    let module = unsafe { LoadLibraryExW(path.as_ptr(), ptr::null_mut(), 0x800) };
    if module.is_null() {
        return Err(DeviceProbeFailure::SystemLibrary(unsafe { GetLastError() }));
    }
    let library = Library(module);
    report.cuda_driver_present = true;
    let symbol = |name: &'static CStr, label| {
        let value = unsafe { GetProcAddress(library.0, name.as_ptr()) };
        if value.is_null() {
            Err(DeviceProbeFailure::MissingSymbol(label))
        } else {
            Ok(value)
        }
    };
    let init: unsafe extern "system" fn(u32) -> i32 =
        unsafe { std::mem::transmute(symbol(c"cuInit", "cuInit")?) };
    let count: unsafe extern "system" fn(*mut i32) -> i32 =
        unsafe { std::mem::transmute(symbol(c"cuDeviceGetCount", "cuDeviceGetCount")?) };
    let get: unsafe extern "system" fn(*mut i32, i32) -> i32 =
        unsafe { std::mem::transmute(symbol(c"cuDeviceGet", "cuDeviceGet")?) };
    let name: unsafe extern "system" fn(*mut c_char, i32, i32) -> i32 =
        unsafe { std::mem::transmute(symbol(c"cuDeviceGetName", "cuDeviceGetName")?) };
    let version: unsafe extern "system" fn(*mut i32) -> i32 =
        unsafe { std::mem::transmute(symbol(c"cuDriverGetVersion", "cuDriverGetVersion")?) };
    let status = |operation, code| {
        if code == 0 {
            Ok(())
        } else {
            Err(DeviceProbeFailure::Driver { operation, code })
        }
    };
    check()?;
    status("cuInit", unsafe { init(0) })?;
    report.cuda_initialized = true;
    let mut value = 0;
    check()?;
    status("cuDriverGetVersion", unsafe { version(&mut value) })?;
    report.cuda_driver_version = Some(value);
    check()?;
    status("cuDeviceGetCount", unsafe { count(&mut value) })?;
    let total = u32::try_from(value).map_err(|_| DeviceProbeFailure::Driver {
        operation: "cuDeviceGetCount.invalidCount",
        code: value,
    })?;
    report.cuda_visible_count = Some(total);
    report.limit_reached = total > 16;
    let uuid = unsafe { GetProcAddress(library.0, c"cuDeviceGetUuid_v2".as_ptr()) };
    for ordinal in 0..total.min(16) {
        let mut device = 0;
        let mut label = [0u8; 256];
        check()?;
        status("cuDeviceGet", unsafe { get(&mut device, ordinal as i32) })?;
        check()?;
        status("cuDeviceGetName", unsafe {
            name(label.as_mut_ptr().cast(), label.len() as i32, device)
        })?;
        let end = label.iter().position(|b| *b == 0).unwrap_or(label.len());
        let mut row = CudaDevice {
            ordinal,
            name: String::from_utf8_lossy(&label[..end]).into_owned(),
            uuid: None,
        };
        if !uuid.is_null() {
            let get_uuid: unsafe extern "system" fn(*mut u8, i32) -> i32 =
                unsafe { std::mem::transmute(uuid) };
            let mut bytes = [0u8; 16];
            check()?;
            if unsafe { get_uuid(bytes.as_mut_ptr(), device) } == 0 {
                row.uuid = Some(bytes.iter().map(|b| format!("{b:02x}")).collect());
            }
        }
        report.cuda_devices.push(row);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_budget_and_singleflight_precede_driver_calls() {
        assert!(matches!(
            probe(Duration::ZERO),
            Err(DeviceProbeFailure::InvalidBudget)
        ));
        let _busy = PROBE.lock().unwrap();
        assert!(matches!(
            probe(Duration::from_secs(1)),
            Err(DeviceProbeFailure::Busy)
        ));
    }
    #[test]
    #[ignore = "显式本机驱动探测，不冒充ORT/CUDA模型运行验收"]
    fn native_device_inventory_is_bounded_and_owned() {
        let report = probe(Duration::from_secs(2)).unwrap();
        assert!(report.cpu_logical_parallelism > 0);
        assert!(report.cuda_devices.len() <= 16);
        assert!(report.cuda_devices.iter().all(|d| d.name.len() <= 768));
        println!(
            "inference-device-probe {}",
            serde_json::to_string(&report).unwrap()
        );
    }

    // 待设备：Jetson 真机正向用例（需要 libcuda.so.1 与真 GPU；先红后绿的
    // 探测臂在设备上呈现——改造前 Linux aarch64 返回 UnsupportedPlatform）。
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    #[ignore = "待设备：Jetson 真机 CUDA 驱动枚举，不在容器/宿主冒充实测"]
    fn aarch64_probe_enumerates_jetson_cuda_devices() {
        let report = probe(Duration::from_secs(2)).unwrap();
        assert!(
            report.cuda_driver_present,
            "libcuda.so.1 装载失败：{report:?}"
        );
        assert!(report.cuda_initialized);
        assert!(report.cuda_driver_version.unwrap_or(0) >= 12000);
        assert!(
            report.cuda_visible_count.unwrap_or(0) >= 1,
            "设备上应有可见 CUDA 设备"
        );
        assert!(report.stopped.is_none());
        assert!(report.cuda_devices.len() <= 16);
        println!(
            "jetson-device-probe {}",
            serde_json::to_string(&report).unwrap()
        );
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    fn aarch64_probe_reports_missing_driver_honestly() {
        // 无 libcuda 的 aarch64 Linux：报告停在 LibraryOpen，不冒充零设备。
        let report = probe(Duration::from_secs(1)).unwrap();
        if report.cuda_driver_present {
            return;
        }
        assert_eq!(report.stopped, Some(DeviceProbeFailure::LibraryOpen));
        assert_eq!(report.cuda_visible_count, None);
    }
}
