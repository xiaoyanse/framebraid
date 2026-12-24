//! CPU 会话收尾停转选项（ABI 2.3，§3.2）真装配门：经 amv_model_load_selected/
//! amv_infer_tensors_sync 走导出函数全路径。#[ignore] 显式跑；env：AM_SDK_ORT_DIR
//! （CPU 运行库目录）、AM_SDK_IDLE_STOP_MODEL（RAW ONNX，静态 1×3×640×640）、
//! AM_SDK_IDLE_STOP_GPU_DIR（可选，非 CPU 臂专用进程）。空窗 CPU 量法与
//! docs/verification/sdk-abi19-g2-20261121.md 运行口径一致（同库同进程单线）。
use super::exports::{amv_model_get_info, amv_result_release};
use super::selected_exports::amv_model_load_selected;
use super::tensor_exports::amv_infer_tensors_sync;
use crate::domain;
use am_sdk_support::{abi::*, context};
use std::{
    ffi::{c_char, CStr, CString},
    ptr,
    sync::Mutex,
};

const INPUT_SHAPE: [i64; 4] = [1, 3, 640, 640];

static GATE: Mutex<()> = Mutex::new(());

/// 空窗 CPU 测量组：仅 `#[cfg(windows)]` 测试使用（Win32 进程时间计量），整组
/// 按平台门控，非 Windows 目标不编译。
#[cfg(windows)]
mod idle_clock {
    use std::{ffi::CStr, time::Duration};

    /// 启用档逐轮空窗 CPU 增量上限（秒）。依据：#129 取证（report-129-evidence.md 十一）
    /// 2 线程启用档逐轮全 0.000、默认档约 0.31——两档间留判别裕量。
    pub(super) const IDLE_STOP_BUDGET_SECONDS: f64 = 0.05;
    /// 阳性对照下限（秒）：默认会话逐轮最大读数必须超过此值，否则本环境无法证明
    /// （默认会话本来就不自旋时禁止冒充验证通过）。
    pub(super) const IDLE_SPIN_FLOOR_SECONDS: f64 = 0.05;
    /// 空窗时长（探针同款）。
    const IDLE_WINDOW: Duration = Duration::from_secs(3);
    /// 每轮推理段次数（探针同款：10 次连续 Run 触发收尾自旋）。
    const RUNS_PER_ROUND: usize = 10;
    pub(super) const ROUNDS: usize = 3;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(
            process: isize,
            creation: *mut [u32; 2],
            exit: *mut [u32; 2],
            kernel: *mut [u32; 2],
            user: *mut [u32; 2],
        ) -> i32;
    }

    fn process_cpu_seconds() -> f64 {
        unsafe {
            let (mut creation, mut exit, mut kernel, mut user) =
                ([0u32; 2], [0u32; 2], [0u32; 2], [0u32; 2]);
            assert_ne!(
                GetProcessTimes(
                    GetCurrentProcess(),
                    &mut creation,
                    &mut exit,
                    &mut kernel,
                    &mut user
                ),
                0
            );
            let ticks = ((kernel[1] as u64) << 32 | kernel[0] as u64)
                + ((user[1] as u64) << 32 | user[0] as u64);
            ticks as f64 / 1e7
        }
    }

    pub(super) fn idle_rounds(model: usize, input_name: &CStr, rounds: usize) -> Vec<f64> {
        let mut readings = Vec::with_capacity(rounds);
        for round in 0..rounds {
            for step in 0..RUNS_PER_ROUND {
                let seed = (round * RUNS_PER_ROUND + step) as u64 + 1;
                let _ = super::run_and_snapshot(model, input_name, seed);
            }
            let before = process_cpu_seconds();
            std::thread::sleep(IDLE_WINDOW);
            let delta = process_cpu_seconds() - before;
            readings.push(delta);
            eprintln!("IDLE_STOP_ROUND {round}: {delta:.3}");
        }
        readings
    }
}

fn synthetic_input(seed: u64) -> Vec<f32> {
    let mut state = seed | 1;
    (0..INPUT_SHAPE[1..].iter().product::<i64>() as usize)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 33) as f32 / u32::MAX as f32) * 2.0 - 1.0
        })
        .collect()
}

fn init_ctx(dir: &str) -> usize {
    let names = [CString::new(dir).unwrap()];
    let pointers: Vec<*const c_char> = names.iter().map(|d| d.as_ptr()).collect();
    let params = amv_init_params_t {
        abi_version: AM_ABI_VERSION,
        runtime_dirs_utf8: pointers.as_ptr(),
        runtime_dir_count: 1,
        infer_threads: 2,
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

/// 经 amv_model_load_selected 加载；selection_size 支持旧前缀（32）取证臂。
fn load_with_options(
    ctx: usize,
    model_path: &CStr,
    candidates: &[am_backend_candidate_t],
    allow_fallback: u32,
    options: Option<&amv_load_options_t>,
    selection_size: u32,
) -> (i32, usize, u64) {
    let desc = am_model_desc_t {
        struct_size: std::mem::size_of::<am_model_desc_t>() as u32,
        path_utf8: model_path.as_ptr(),
        load_mode: AM_LOAD_RAW,
        profile_id: ptr::null(),
        backend: ptr::null(),
        intra_threads: 2,
    };
    let selection = am_backend_selection_t {
        struct_size: selection_size,
        candidate_count: candidates.len() as u32,
        candidates: candidates.as_ptr(),
        allow_fallback,
        budget_ms: 5000,
        device: ptr::null(),
        options: options.map_or(ptr::null(), |o| o as *const _),
    };
    let mut out = ptr::null_mut();
    let mut id = 0u64;
    let rc = unsafe { amv_model_load_selected(ctx as _, &desc, &selection, &mut out, &mut id) };
    (rc, out as usize, id)
}

fn current_options(cpu_idle_stop: u32) -> amv_load_options_t {
    amv_load_options_t {
        struct_size: std::mem::size_of::<amv_load_options_t>() as u32,
        cpu_idle_stop,
        reserved: 0,
    }
}

/// 单次张量推理并提取全部 raw_outputs 的逐字节快照。
fn run_and_snapshot(model: usize, name: &CStr, seed: u64) -> Vec<(String, Vec<u8>)> {
    let input = synthetic_input(seed);
    let shape = INPUT_SHAPE;
    let tensor = am_tensor_in_t {
        name: name.as_ptr(),
        dtype: AM_DTYPE_F32 as u32,
        shape: shape.as_ptr(),
        shape_len: shape.len() as u32,
        data: input.as_ptr().cast(),
        data_size: (input.len() * std::mem::size_of::<f32>()) as u64,
        flags: AM_TENSOR_CONTIGUOUS,
        assoc: ptr::null(),
    };
    let params = am_infer_params_t::default();
    let mut out = ptr::null_mut();
    let mut id = 0u64;
    let rc = unsafe { amv_infer_tensors_sync(model as _, 1, &tensor, &params, &mut out, &mut id) };
    assert_eq!(rc, 0, "张量推理 seed={seed}");
    assert!(!out.is_null());
    let result = unsafe { &*out };
    assert_eq!(result.task, AM_TASK_GENERIC, "RAW 模型走 generic 出口");
    let snapshot = (0..result.raw_output_count)
        .map(|i| {
            let tensor_out = unsafe { *result.raw_outputs.add(i as usize) };
            let tensor_name = unsafe { CStr::from_ptr(tensor_out.name) }
                .to_str()
                .unwrap()
                .to_owned();
            let bytes = unsafe {
                std::slice::from_raw_parts(
                    tensor_out.data.cast::<u8>(),
                    tensor_out.data_size as usize,
                )
            }
            .to_vec();
            (tensor_name, bytes)
        })
        .collect();
    assert_eq!(unsafe { amv_result_release(out) }, 0);
    snapshot
}

fn model_input_name(model: usize) -> CString {
    let mut info = am_model_info_t::default();
    assert_eq!(unsafe { amv_model_get_info(model as _, &mut info) }, 0);
    assert_eq!(info.input_count, 1);
    let io = unsafe { *info.inputs };
    let name = unsafe { CStr::from_ptr(io.name) }.to_str().unwrap();
    CString::new(name).unwrap()
}

fn env_var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("缺少环境变量 {name}"))
}

/// 逐轮空窗 CPU：启用档逐轮低于预算；同测试带阳性对照（默认档必须明显自旋，
/// 否则判本环境无法证明）。输出逐位相同：≥16 组合成输入两会话 raw_outputs 全等。
#[test]
#[cfg(windows)]
#[ignore = "真装配门：需 AM_SDK_ORT_DIR 与 AM_SDK_IDLE_STOP_MODEL，独立显式跑"]
fn cpu_idle_stop_zeroes_idle_window_with_positive_control() {
    let _gate = GATE.lock().unwrap_or_else(|error| error.into_inner());
    let ort_dir = env_var("AM_SDK_ORT_DIR");
    let model_path = CString::new(env_var("AM_SDK_IDLE_STOP_MODEL")).unwrap();
    let ctx = init_ctx(&ort_dir);
    let mut guard = CtxGuard {
        ctx,
        models: vec![],
    };

    let candidates = [am_backend_candidate_t {
        backend: 0,
        device_id: 0,
    }];
    let (_, default_model, default_id) =
        load_with_options(ctx, &model_path, &candidates, 0, None, 40);
    assert_ne!(default_model, 0, "默认加载");
    assert_ne!(default_id, 0);
    guard.models.push(default_model);
    let (_, stopped_model, _) = load_with_options(
        ctx,
        &model_path,
        &candidates,
        0,
        Some(&current_options(1)),
        40,
    );
    assert_ne!(stopped_model, 0, "启用档加载");
    guard.models.push(stopped_model);
    let input_name = model_input_name(stopped_model);
    assert_eq!(
        model_input_name(default_model),
        input_name,
        "两份加载同一模型"
    );

    // 输出逐位相同（≥16 组不同合成输入，全部 raw_outputs 按位比较）。
    for seed in 1..=16u64 {
        let baseline = run_and_snapshot(default_model, &input_name, seed);
        let stopped = run_and_snapshot(stopped_model, &input_name, seed);
        assert_eq!(baseline, stopped, "seed={seed} 输出逐位不同");
    }

    let default_rounds = idle_clock::idle_rounds(default_model, &input_name, idle_clock::ROUNDS);
    let stopped_rounds = idle_clock::idle_rounds(stopped_model, &input_name, idle_clock::ROUNDS);
    let default_peak = default_rounds.iter().cloned().fold(0.0, f64::max);
    assert!(
        default_peak > idle_clock::IDLE_SPIN_FLOOR_SECONDS,
        "阳性对照失败：默认会话逐轮最大空窗 CPU {default_peak:.3}s 未超过 \
         {}s——本环境无法证明（默认会话不自旋）",
        idle_clock::IDLE_SPIN_FLOOR_SECONDS
    );
    for (round, reading) in stopped_rounds.iter().enumerate() {
        assert!(
            reading < &idle_clock::IDLE_STOP_BUDGET_SECONDS,
            "启用档第 {round} 轮空窗 CPU {reading:.3}s 超预算 {}s",
            idle_clock::IDLE_STOP_BUDGET_SECONDS
        );
    }
}

/// 校验失败路径：reserved=1 / cpu_idle_stop=2 / options.struct_size 过小在候选
/// 尝试前同步拒绝，返回对应错误码且 out_attempt_id 保持 0（不产生尝试记录）。
#[test]
#[ignore = "真装配门：需 AM_SDK_ORT_DIR 与 AM_SDK_IDLE_STOP_MODEL"]
fn load_options_validation_errors_rejected_before_attempts() {
    let _gate = GATE.lock().unwrap_or_else(|error| error.into_inner());
    let ort_dir = env_var("AM_SDK_ORT_DIR");
    let model_path = CString::new(env_var("AM_SDK_IDLE_STOP_MODEL")).unwrap();
    let ctx = init_ctx(&ort_dir);
    let mut guard = CtxGuard {
        ctx,
        models: vec![],
    };
    let candidates = [am_backend_candidate_t {
        backend: 0,
        device_id: 0,
    }];
    let reserved = amv_load_options_t {
        struct_size: 12,
        cpu_idle_stop: 0,
        reserved: 1,
    };
    let out_of_range = amv_load_options_t {
        struct_size: 12,
        cpu_idle_stop: 2,
        reserved: 0,
    };
    let short = amv_load_options_t {
        struct_size: 8,
        cpu_idle_stop: 1,
        reserved: 0,
    };
    for (options, expected) in [
        (&reserved, AM_ERR_SDK_INVALID_ARGUMENT),
        (&out_of_range, AM_ERR_SDK_INVALID_ARGUMENT),
        (&short, AM_ERR_SDK_STRUCT_SIZE_INVALID),
    ] {
        let (rc, model, id) =
            load_with_options(ctx, &model_path, &candidates, 0, Some(options), 40);
        assert_eq!(rc, expected, "options 校验错误码");
        assert_eq!(model, 0, "拒绝时不得产出模型");
        assert_eq!(id, 0, "校验失败不产生尝试记录");
    }
    guard.models.clear();
}

/// 旧结构大小（ABI 2.2 的 32 字节前缀）照常加载：旧大小之外的 options 残影
/// 不被解释，行为与不提供选项完全一致。
#[test]
#[ignore = "真装配门：需 AM_SDK_ORT_DIR 与 AM_SDK_IDLE_STOP_MODEL"]
fn old_prefix_selection_loads_and_matches_default_behavior() {
    let _gate = GATE.lock().unwrap_or_else(|error| error.into_inner());
    let ort_dir = env_var("AM_SDK_ORT_DIR");
    let model_path = CString::new(env_var("AM_SDK_IDLE_STOP_MODEL")).unwrap();
    let ctx = init_ctx(&ort_dir);
    let mut guard = CtxGuard {
        ctx,
        models: vec![],
    };
    let candidates = [am_backend_candidate_t {
        backend: 0,
        device_id: 0,
    }];
    let enabled = current_options(1);
    let (rc, old_prefix_model, id) =
        load_with_options(ctx, &model_path, &candidates, 0, Some(&enabled), 32);
    assert_eq!(rc, 0, "旧前缀照常加载");
    assert_ne!(id, 0);
    guard.models.push(old_prefix_model);
    let (_, baseline_model, _) = load_with_options(ctx, &model_path, &candidates, 0, None, 40);
    guard.models.push(baseline_model);
    let input_name = model_input_name(old_prefix_model);
    for seed in 1..=4u64 {
        assert_eq!(
            run_and_snapshot(baseline_model, &input_name, seed),
            run_and_snapshot(old_prefix_model, &input_name, seed),
            "旧前缀行为与不提供选项完全一致 seed={seed}"
        );
    }
    guard.models.clear();
}

/// 回退到 CPU：首项为不可用加速后端＋CPU、allow_fallback=1，最终建成的 CPU
/// 会话带停转（逐轮空窗 CPU 低于预算即证明选项在回退命中目标上生效）。
#[test]
#[cfg(windows)]
#[ignore = "真装配门：需 AM_SDK_ORT_DIR 与 AM_SDK_IDLE_STOP_MODEL，独立显式跑"]
fn fallback_to_cpu_session_applies_idle_stop() {
    let _gate = GATE.lock().unwrap_or_else(|error| error.into_inner());
    let ort_dir = env_var("AM_SDK_ORT_DIR");
    let model_path = CString::new(env_var("AM_SDK_IDLE_STOP_MODEL")).unwrap();
    let ctx = init_ctx(&ort_dir);
    let mut guard = CtxGuard {
        ctx,
        models: vec![],
    };
    let candidates = [
        am_backend_candidate_t {
            backend: 2,
            device_id: 0,
        },
        am_backend_candidate_t {
            backend: 0,
            device_id: 0,
        },
    ];
    let (rc, model, id) = load_with_options(
        ctx,
        &model_path,
        &candidates,
        1,
        Some(&current_options(1)),
        40,
    );
    assert_eq!(rc, 0, "回退加载成功");
    assert_ne!(id, 0);
    guard.models.push(model);
    let mut info = am_model_info_t::default();
    assert_eq!(unsafe { amv_model_get_info(model as _, &mut info) }, 0);
    assert_eq!(
        info.execution.actual, 0,
        "最终建成会话必须落在 CPU（首项 CUDA 缺失回退）"
    );
    let input_name = model_input_name(model);
    let readings = idle_clock::idle_rounds(model, &input_name, 2);
    for (round, reading) in readings.iter().enumerate() {
        assert!(
            reading < &idle_clock::IDLE_STOP_BUDGET_SECONDS,
            "回退 CPU 会话第 {round} 轮空窗 CPU {reading:.3}s 超预算"
        );
    }
}

/// 非 CPU 候选带选项：加载成功且选项被忽略（本机 iGPU DirectML 档或 NVIDIA
/// CUDA 档，按 AM_SDK_IDLE_STOP_GPU_BACKEND 选 3/2）。独立进程跑（CPU/GPU
/// 运行库不同进程混载禁令）。
#[test]
#[ignore = "非 CPU 臂：需 AM_SDK_IDLE_STOP_GPU_DIR（DML 或 GPU 档运行库）与 AM_SDK_IDLE_STOP_MODEL 专用进程显式跑"]
fn non_cpu_candidate_loads_with_option_ignored() {
    let _gate = GATE.lock().unwrap_or_else(|error| error.into_inner());
    let ort_dir = env_var("AM_SDK_IDLE_STOP_GPU_DIR");
    let model_path = CString::new(env_var("AM_SDK_IDLE_STOP_MODEL")).unwrap();
    // 非 CPU 后端按运行库档选择：DML=3（默认）、CUDA=2，候选与实际后端随档断言。
    let backend = std::env::var("AM_SDK_IDLE_STOP_GPU_BACKEND")
        .map(|v| v.parse::<u32>().expect("AM_SDK_IDLE_STOP_GPU_BACKEND 数值"))
        .unwrap_or(3);
    let ctx = init_ctx(&ort_dir);
    let mut guard = CtxGuard {
        ctx,
        models: vec![],
    };
    let candidates = [am_backend_candidate_t {
        backend,
        device_id: 0,
    }];
    let (rc, model, id) = load_with_options(
        ctx,
        &model_path,
        &candidates,
        0,
        Some(&current_options(1)),
        40,
    );
    assert_eq!(rc, 0, "非 CPU 候选带选项加载成功（忽略不报错）");
    assert_ne!(id, 0);
    guard.models.push(model);
    let mut info = am_model_info_t::default();
    assert_eq!(unsafe { amv_model_get_info(model as _, &mut info) }, 0);
    assert_eq!(info.execution.actual, backend, "实际后端与候选一致");
    let input_name = model_input_name(model);
    let snapshot = run_and_snapshot(model, &input_name, 1);
    assert!(!snapshot.is_empty());
    guard.models.clear();
}
