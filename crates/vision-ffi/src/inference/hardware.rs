//! 显式驱动探测与独立有界快照；查询不接触原生驱动或会话。
use super::{
    error, lock,
    state::{ControlCharge, State},
};
use am_sdk_support::{abi::*, args, context::Context, status, Result};
use am_vision_core::sdk::runtime::{self, devices};
use std::{
    any::TypeId,
    ffi::c_char,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

const CACHE_RESERVATION: usize = 16 * 1024;
// 序列化直接借用缓存，仅分配32KiB定容输出；不重复预留不存在的JSON Value副本。
const QUERY_RESERVATION: usize = 32 * 1024;
const MAX_REPORT: usize = 64 * 1024;
struct Cached {
    report: devices::DeviceProbeReport,
    completed_at_ms: i64,
    _charge: ControlCharge,
}
#[derive(Default)]
struct Slot {
    busy: AtomicBool,
    value: Mutex<Option<Arc<Cached>>>,
}
struct ProbeGuard<'a>(&'a AtomicBool);
impl Drop for ProbeGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
fn slot(context: &Context) -> Result<Arc<Slot>> {
    let mut services = lock(&context.services)?;
    services
        .get_or_insert_with(TypeId::of::<Slot>(), || Arc::new(Slot::default()))?
        .downcast()
        .map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)
}
/// 不创建服务或访问驱动；探测中缓存已撤销，返回未知。
pub(super) fn cached_cuda(context: &Context) -> Result<runtime::CudaSnapshot> {
    let slot = {
        let services = lock(&context.services)?;
        services.get(&TypeId::of::<Slot>()).cloned()
    };
    let Some(slot) = slot else {
        return Ok(runtime::CudaSnapshot::Unprobed);
    };
    let slot = slot
        .downcast::<Slot>()
        .map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?;
    cuda_from_slot(&slot)
}
fn cuda_from_slot(slot: &Slot) -> Result<runtime::CudaSnapshot> {
    if slot.busy.load(Ordering::Acquire) {
        return Ok(runtime::CudaSnapshot::Unprobed);
    }
    let cached = lock(&slot.value)?;
    if slot.busy.load(Ordering::Acquire) {
        return Ok(runtime::CudaSnapshot::Unprobed);
    }
    Ok(cuda_from_report(cached.as_ref().map(|value| &value.report)))
}
fn cuda_from_report(report: Option<&devices::DeviceProbeReport>) -> runtime::CudaSnapshot {
    match report {
        None => runtime::CudaSnapshot::Unprobed,
        Some(value) => runtime::CudaSnapshot::from_probe(value),
    }
}
#[no_mangle]
pub unsafe extern "C" fn amv_probe_inference_hardware(
    ctx: *mut amv_context_t,
    budget_ms: u32,
) -> i32 {
    status(crate::domain(), ctx as usize, || {
        am_sdk_support::callbacks::reject_reentry()?;
        if budget_ms == 0 || budget_ms > 5000 {
            return Err(AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
        }
        let active = crate::domain().active(ctx as usize)?;
        let context = active.data::<Context>()?;
        let slot = slot(context)?;
        if slot.busy.swap(true, Ordering::AcqRel) {
            return Err(AM_ERR_SDK_TRY_AGAIN);
        }
        let _guard = ProbeGuard(&slot.busy);
        lock(&slot.value)?.take();
        let state = State::get(ctx as usize)?;
        // SDK内部缓存计入控制预算，但不能伪装成调用方未归还的外部租约。
        let charge = state.cached_control(CACHE_RESERVATION)?;
        let report =
            devices::probe(Duration::from_millis(budget_ms as u64)).map_err(|e| match e {
                devices::DeviceProbeFailure::Busy => AM_ERR_SDK_TRY_AGAIN,
                _ => AM_ERR_SDK_INVALID_ARGUMENT,
            })?;
        *lock(&slot.value)? = Some(Arc::new(Cached {
            report,
            completed_at_ms: am_sdk_support::clock::monotonic_ms(),
            _charge: charge,
        }));
        Ok(())
    })
}
pub(super) unsafe fn copy_report(
    bytes: &[u8],
    buffer: *mut c_char,
    capacity: u64,
    required: *mut u64,
) -> Result<()> {
    args::pointer(required)?;
    if capacity > 0 {
        args::pointer(buffer)?;
        let start = buffer as usize;
        let end = start
            .checked_add(usize::try_from(capacity).map_err(|_| AM_ERR_SDK_INVALID_ARGUMENT)?)
            .ok_or(AM_ERR_SDK_INVALID_ARGUMENT)?;
        let count = required as usize;
        let count_end = count.checked_add(8).ok_or(AM_ERR_SDK_INVALID_ARGUMENT)?;
        if start < count_end && count < end {
            return Err(AM_ERR_SDK_INVALID_ARGUMENT);
        }
    }
    if bytes.len() >= MAX_REPORT {
        return Err(AM_ERR_SDK_RESOURCE_EXHAUSTED);
    }
    unsafe {
        required.write(bytes.len() as u64 + 1);
    }
    if capacity == 0 {
        return Ok(());
    }
    unsafe {
        buffer.write(0);
    }
    if capacity <= bytes.len() as u64 {
        return Err(AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.cast(), bytes.len());
        buffer.add(bytes.len()).write(0);
    }
    Ok(())
}
#[no_mangle]
pub unsafe extern "C" fn amv_get_inference_hardware_report(
    ctx: *mut amv_context_t,
    buffer: *mut c_char,
    capacity: u64,
    required: *mut u64,
) -> i32 {
    status(crate::domain(), ctx as usize, || {
        let entry = crate::domain().get(ctx as usize)?;
        entry.data::<Context>()?;
        let read = match entry.readable() {
            Ok(value) => Some(value),
            Err(AM_ERR_SDK_HANDLE_CLOSED) => None,
            Err(code) => return Err(code),
        };
        let lifecycle = entry.state.load(Ordering::Acquire);
        if lifecycle != AM_LIFECYCLE_RUNNING as u32 {
            let bytes = if lifecycle == AM_LIFECYCLE_CLOSED as u32 {
                br#"{"schema":"framebraid.inference-hardware/1","state":"closed","completed_at_ms":null,"device_probe":null,"observations":null,"runtime_initialized":null}"#.as_slice()
            } else {
                br#"{"schema":"framebraid.inference-hardware/1","state":"closing","completed_at_ms":null,"device_probe":null,"observations":null,"runtime_initialized":null}"#.as_slice()
            };
            return unsafe { copy_report(bytes, buffer, capacity, required) };
        }
        let _read = read.ok_or(AM_ERR_SDK_HANDLE_CLOSED)?;
        let context = entry.data::<Context>()?;
        let state = State::get(ctx as usize)?;
        let _temporary = state.cached_control(QUERY_RESERVATION)?;
        let cache = lock(&slot(context)?.value)?.clone();
        let observations = runtime::observations().map_err(error)?;
        #[derive(serde::Serialize)]
        struct Report<'a> {
            schema: &'static str,
            state: &'static str,
            completed_at_ms: Option<i64>,
            device_probe: Option<&'a devices::DeviceProbeReport>,
            observations: runtime::BackendObservations,
            runtime_initialized: bool,
        }
        let value = Report {
            schema: "framebraid.inference-hardware/1",
            state: if cache.is_some() {
                "probe_complete"
            } else {
                "not_probed"
            },
            completed_at_ms: cache.as_ref().map(|c| c.completed_at_ms),
            device_probe: cache.as_ref().map(|c| &c.report),
            observations,
            runtime_initialized: runtime::initialized(),
        };
        let mut bytes = BoundedJson(Vec::with_capacity(32 * 1024));
        serde_json::to_writer(&mut bytes, &value).map_err(|_| AM_ERR_SDK_RESOURCE_EXHAUSTED)?;
        let bytes = bytes.0;
        unsafe { copy_report(&bytes, buffer, capacity, required) }
    })
}

// 输出有界且不构建JSON Value副本，避免探测缓存与查询暂存突破默认64KiB控制预算。
struct BoundedJson(Vec<u8>);
impl std::io::Write for BoundedJson {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.0.capacity() - self.0.len() {
            return Err(std::io::Error::other("bounded inference report"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn hardware_report_copy_protocol_gates_capacity_overlap_and_nulls() {
        let params = amv_init_params_t {
            struct_size: std::mem::size_of::<amv_init_params_t>() as u32,
            abi_version: AM_ABI_VERSION,
            infer_threads: 2,
            ..Default::default()
        };
        // 并行测试共享进程域的上下文准入上限；名额被占满时等待其它测试释放
        let mut admitted = None;
        for _ in 0..600 {
            match unsafe { am_sdk_support::context::initialize_vision(crate::domain(), &params) } {
                Ok(key) => {
                    admitted = Some(key);
                    break;
                }
                Err(AM_ERR_SDK_RESOURCE_EXHAUSTED) => {
                    std::thread::sleep(std::time::Duration::from_millis(5))
                }
                Err(other) => panic!("vision ctx init: {other}"),
            }
        }
        let ctx = admitted.expect("vision ctx admission never freed");
        let report = |buffer: *mut std::ffi::c_char, capacity: u64, required: *mut u64| unsafe {
            amv_get_inference_hardware_report(ctx as *mut amv_context_t, buffer, capacity, required)
        };
        // capacity=0：仅查询所需长度，buffer允许为空
        let mut needed: u64 = 0;
        assert_eq!(report(std::ptr::null_mut(), 0, &mut needed), AM_ERR_SDK_OK);
        assert!(needed > 1, "not_probed报告也必须给出所需长度");
        // 容量正好：完整JSON + NUL 结尾
        let mut buffer = vec![0u8; needed as usize];
        let mut again: u64 = 0;
        assert_eq!(
            report(buffer.as_mut_ptr().cast(), needed, &mut again),
            AM_ERR_SDK_OK
        );
        assert_eq!(again, needed);
        let text = &buffer[..needed as usize - 1];
        assert!(text.starts_with(b"{\"schema\":\"framebraid.inference-hardware/1\""));
        assert_eq!(buffer[needed as usize - 1], 0, "必须NUL结尾");
        // 容量不足：LIMIT_OUT_OF_RANGE，不交付半份报告
        let mut small = vec![0u8; needed as usize - 1];
        assert_eq!(
            report(small.as_mut_ptr().cast(), needed - 1, &mut again),
            AM_ERR_SDK_LIMIT_OUT_OF_RANGE
        );
        // 有容量但buffer为空：NULL_ARGUMENT
        assert_eq!(
            report(std::ptr::null_mut(), needed, &mut again),
            AM_ERR_SDK_NULL_ARGUMENT
        );
        // required与buffer重叠：INVALID_ARGUMENT（栈上对齐槽，指针合法仅因重叠被拒）
        let mut overlap = [0u64; 128];
        assert!(needed as usize <= overlap.len() * 8);
        let required_inside = unsafe { overlap.as_mut_ptr().add(1).cast::<u64>() };
        assert_eq!(
            report(overlap.as_mut_ptr().cast(), needed, required_inside),
            AM_ERR_SDK_INVALID_ARGUMENT
        );
        // required为空：NULL_ARGUMENT
        assert_eq!(
            report(buffer.as_mut_ptr().cast(), needed, std::ptr::null_mut()),
            AM_ERR_SDK_NULL_ARGUMENT
        );
        crate::domain().close(ctx, 5000).unwrap();
        crate::domain().destroy(ctx).unwrap();
    }
    #[test]
    fn probing_matrix_does_not_wait_for_cache_lock() {
        let slot = Arc::new(Slot::default());
        slot.busy.store(true, Ordering::Release);
        let guard = slot.value.lock().unwrap();
        let other = slot.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || tx.send(cuda_from_slot(&other)).unwrap());
        let result = rx.recv_timeout(Duration::from_secs(1));
        drop(guard);
        worker.join().unwrap();
        assert_eq!(result.unwrap().unwrap(), runtime::CudaSnapshot::Unprobed);
    }
    #[test]
    fn absent_failure_and_unprobed_are_distinct() {
        let mut report = devices::DeviceProbeReport {
            schema: "test",
            cpu_logical_parallelism: 1,
            cuda_driver_present: false,
            cuda_initialized: false,
            cuda_driver_version: None,
            cuda_visible_count: None,
            cuda_devices: Vec::new(),
            limit_reached: false,
            stopped: None,
            elapsed_ms: 0,
            soft_budget_exceeded: false,
            npu: None,
        };
        assert_eq!(cuda_from_report(None), runtime::CudaSnapshot::Unprobed);
        assert_eq!(
            cuda_from_report(Some(&report)),
            runtime::CudaSnapshot::Failed
        );
        report.cuda_driver_present = true;
        report.cuda_initialized = true;
        report.cuda_visible_count = Some(0);
        assert_eq!(
            cuda_from_report(Some(&report)),
            runtime::CudaSnapshot::Absent
        );
        report.cuda_visible_count = Some(1);
        assert_eq!(
            cuda_from_report(Some(&report)),
            runtime::CudaSnapshot::Present
        );
    }
    #[test]
    fn serializer_capacity_is_fixed_and_worst_driver_names_fit() {
        let mut bounded = BoundedJson(Vec::with_capacity(32 * 1024));
        let devices: Vec<_> = (0..16)
            .map(|ordinal| devices::CudaDevice {
                ordinal,
                name: "\u{1}".repeat(256),
                uuid: Some("0".repeat(32)),
            })
            .collect();
        serde_json::to_writer(&mut bounded, &devices).unwrap();
        assert!(bounded.0.len() > 24 * 1024 && bounded.0.len() < 32 * 1024 - 2048);
        let rest = bounded.0.capacity() - bounded.0.len();
        bounded.write_all(&vec![0; rest]).unwrap();
        assert!(bounded.write_all(&[0]).is_err());
        assert_eq!(bounded.0.capacity(), 32 * 1024);
    }
}

#[cfg(test)]
#[test]
fn fixed_foundation_layout_snapshot() {
    println!("r3_vision_hardware_foundation slot={} cached={} cache_reservation={} query_reservation={} arc_header_bytes=16",std::mem::size_of::<Slot>(),std::mem::size_of::<Cached>(),CACHE_RESERVATION,QUERY_RESERVATION);
}
