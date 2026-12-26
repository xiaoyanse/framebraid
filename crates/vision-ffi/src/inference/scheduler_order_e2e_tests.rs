//! #156 完成顺序回归门（ignore 显式跑）：真实 ORT＋默认推理线程数，闸门作业
//! 经像素视图 release_owner 回调阻塞占位（busy 持位），期间混槽提交 6 个张量
//! 作业，放行后断言完成通知槽序严格 [1,2,1,2,1,2]（完成序==派发序）。
//! env：AM_SDK_ORT_DIR、AM_SDK_TEST_FIXTURES（tensor-samples/image.onnx）、
//! FB_SCHED_ORDER_ROUNDS（轮数，默认 1000）。竞态为扫描中段可用性翻转（#156
//! 第一阶段定案），无法确定性复现，按统计判据高轮次＋CPU 负载跑。
use super::exports::*;
use super::notify::amv_result_notify_callback_set;
use super::tensor_exports::amv_infer_tensors_async;
use crate::domain;
use am_sdk_support::{abi::*, context};
use std::{
    ffi::{c_char, c_void, CString},
    ptr,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Condvar, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

fn init_ctx() -> usize {
    let names = [CString::new(super::test_ort_dir()).unwrap()];
    let pointers: Vec<*const c_char> = names.iter().map(|d| d.as_ptr()).collect();
    let params = amv_init_params_t {
        abi_version: AM_ABI_VERSION,
        runtime_dirs_utf8: pointers.as_ptr(),
        runtime_dir_count: 1,
        ..Default::default()
    };
    unsafe { context::initialize_vision(domain(), &params) }.expect("vision ctx")
}

struct CtxGuard {
    ctx: usize,
    models: Vec<usize>,
}

impl Drop for CtxGuard {
    fn drop(&mut self) {
        for key in self.models.iter().rev() {
            let _ = domain().close(*key, 5000);
            let _ = domain().destroy(*key);
        }
        let _ = domain().close(self.ctx, 5000);
        let _ = domain().destroy(self.ctx);
    }
}

fn load_raw(ctx: usize) -> usize {
    let cpath = CString::new(super::test_fixture("tensor-samples", "image.onnx")).unwrap();
    let desc = am_model_desc_t {
        struct_size: std::mem::size_of::<am_model_desc_t>() as u32,
        path_utf8: cpath.as_ptr(),
        load_mode: AM_LOAD_RAW,
        ..Default::default()
    };
    let mut key = std::ptr::null_mut();
    assert_eq!(unsafe { amv_model_load(ctx as _, &desc, &mut key) }, 0);
    key as usize
}

type TraceSlot = (Mutex<Vec<(u64, u32)>>, Condvar);

fn trace_slot() -> &'static TraceSlot {
    static TRACE: OnceLock<TraceSlot> = OnceLock::new();
    TRACE.get_or_init(|| (Mutex::new(Vec::new()), Condvar::new()))
}

extern "C" fn record(_model: *mut amv_model_t, rid: u64, terminal: u32, _user: *mut c_void) {
    let (lock, wake) = trace_slot();
    let mut trace = lock.lock().unwrap();
    trace.push((rid, terminal));
    wake.notify_all();
}

static GATE_ENTERED: AtomicBool = AtomicBool::new(false);
static GATE_OPEN: AtomicBool = AtomicBool::new(false);
static GATE_RELEASES: AtomicUsize = AtomicUsize::new(0);
static PIXEL_BUF: [u8; 2 * 2 * 3] = [128u8; 2 * 2 * 3];

extern "C" fn gate_release(_owner: *mut c_void) {
    let release = GATE_RELEASES.fetch_add(1, Ordering::AcqRel) + 1;
    if release == 1 {
        GATE_ENTERED.store(true, Ordering::Release);
        while !GATE_OPEN.load(Ordering::Acquire) {
            std::hint::spin_loop();
        }
    }
}

extern "C" fn gate_retain(_owner: *mut c_void) {}

fn gate_submit(model: usize) -> u64 {
    let mut view = am_frame_view_t {
        struct_size: std::mem::size_of::<am_frame_view_t>() as u32,
        width: 2,
        height: 2,
        format: AM_PF_RGB8 as u32,
        plane_count: 1,
        planes: [PIXEL_BUF.as_ptr(), ptr::null(), ptr::null(), ptr::null()],
        strides: [(2 * 3) as u32, 0, 0, 0],
        plane_size_bytes: [(2 * 2 * 3) as u64, 0, 0, 0],
        ..Default::default()
    };
    let pixel = am_pixel_view_t {
        struct_size: std::mem::size_of::<am_pixel_view_t>() as u32,
        magic: AM_PIXEL_VIEW_MAGIC,
        owner_handle: ptr::from_ref(&GATE_RELEASES).cast_mut().cast::<c_void>(),
        retain_owner: Some(gate_retain),
        release_owner: Some(gate_release),
        view: &mut view,
        assoc: ptr::null(),
    };
    let image = am_image_input_t {
        struct_size: std::mem::size_of::<am_image_input_t>() as u32,
        kind: AM_IMG_PIXEL_VIEW,
        view: &pixel,
        flags: AM_INPUT_BORROW_RETAINED,
        ..Default::default()
    };
    let preprocess = am_raw_preprocess_t {
        struct_size: std::mem::size_of::<am_raw_preprocess_t>() as u32,
        resize: AM_RESIZE_STRETCH,
        target_w: 2,
        target_h: 2,
        fill_value: 114.0,
        color_order: AM_COLOR_RGB,
        ..Default::default()
    };
    let params = am_infer_params_t {
        confidence_threshold: 0.25,
        raw_preprocess: &preprocess,
        ..Default::default()
    };
    let mut rid = 0u64;
    let rc = unsafe { amv_infer_image_async(model as _, &image, &params, &mut rid) };
    assert_eq!(rc, 0, "gate submit rc={rc}");
    assert_ne!(rid, 0);
    while !GATE_ENTERED.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1));
    }
    rid
}

fn submit_tensor(model: usize, slot: u64) -> u64 {
    let data = [0.5f32; 12];
    let shape = [1i64, 3, 2, 2];
    let name = CString::new("images").unwrap();
    let input = am_tensor_in_t {
        name: name.as_ptr(),
        dtype: AM_DTYPE_F32 as u32,
        shape: shape.as_ptr(),
        shape_len: shape.len() as u32,
        data: data.as_ptr() as *const c_void,
        data_size: (data.len() * 4) as u64,
        flags: AM_TENSOR_CONTIGUOUS,
        assoc: ptr::null(),
    };
    let params = am_infer_params_t {
        confidence_threshold: 0.25,
        slot_key: slot,
        ..Default::default()
    };
    let mut rid = 0u64;
    let rc = unsafe { amv_infer_tensors_async(model as _, 1, &input, &params, &mut rid) };
    assert_eq!(rc, 0, "submit slot={slot} rc={rc}");
    assert_ne!(rid, 0);
    rid
}

fn wait_terminal(count: usize, round: usize) -> Vec<(u64, u32)> {
    let (lock, wake) = trace_slot();
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut trace = lock.lock().unwrap();
    while trace.len() < count {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(
            !remaining.is_zero(),
            "round {round}: timeout, trace {trace:?}"
        );
        trace = wake
            .wait_timeout(trace, remaining)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
    assert_eq!(trace.len(), count, "round {round}: trace {trace:?}");
    std::mem::take(&mut *trace)
}

#[test]
#[ignore = "需真实 CPU ORT 运行库与 batch-image 夹具（AM_SDK_ORT_DIR + AM_SDK_TEST_FIXTURES）"]
fn fair_gate_dispatch_completes_strictly_alternate() {
    let rounds: usize = std::env::var("FB_SCHED_ORDER_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    let ctx = init_ctx();
    let model = load_raw(ctx);
    let mut guard = CtxGuard {
        ctx,
        models: vec![model],
    };
    let _ = &mut guard;
    let policy = am_realtime_policy_t {
        struct_size: std::mem::size_of::<am_realtime_policy_t>() as u32,
        max_inflight: 8,
        slot_count: 3,
        fair_round_robin: 1,
        ..Default::default()
    };
    assert_eq!(unsafe { amv_set_realtime_policy(model as _, &policy) }, 0);
    assert_eq!(
        unsafe { amv_result_notify_callback_set(model as _, Some(record), ptr::null_mut()) },
        0
    );
    for round in 0..rounds {
        GATE_OPEN.store(false, Ordering::Release);
        GATE_ENTERED.store(false, Ordering::Release);
        GATE_RELEASES.store(0, Ordering::Release);
        let gate = gate_submit(model);
        let ids = [1u64, 1, 1, 2, 2, 2]
            .iter()
            .map(|&slot| submit_tensor(model, slot))
            .collect::<Vec<_>>();
        GATE_OPEN.store(true, Ordering::Release);
        let trace = wait_terminal(1 + ids.len(), round);
        assert!(
            trace.iter().all(|&(_, t)| t == AM_REQ_DONE as u32),
            "round {round}: {trace:?}"
        );
        assert_eq!(trace[0].0, gate, "round {round}: gate must complete first");
        let mut actual: Vec<u64> = Vec::new();
        for (rid, _) in trace.iter().skip(1) {
            let index = ids.iter().position(|&id| id == *rid).expect("unknown rid");
            actual.push([1u64, 1, 1, 2, 2, 2][index]);
        }
        assert_eq!(
            actual,
            vec![1u64, 2, 1, 2, 1, 2],
            "round {round}: trace {trace:?}"
        );
        for rid in [gate].into_iter().chain(ids) {
            let mut out: *mut amv_result_t = ptr::null_mut();
            assert_eq!(
                unsafe { amv_result_fetch(ctx as _, rid, &mut out) },
                0,
                "round {round} fetch rid={rid}"
            );
            assert_eq!(unsafe { amv_result_ack(ctx as _, rid) }, 0);
            unsafe { amv_result_release(out) };
        }
    }
}
