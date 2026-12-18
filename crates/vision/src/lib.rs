//! 视觉推理与后处理核心；无设备、数据库、任务或报警副作用。
mod backend;
#[cfg(test)]
mod cuda_preload_tests;
mod decode;
mod engine;
pub mod gpu;
mod preprocess;
/// 源码SDK的五类档案和后处理；宿主原有PoseModel入口保持兼容。
pub mod profiles;

/// 有界公平执行队列（6.2 队列下移）：宿主与 DLL 共享的排队/预算核心。
pub mod executor;
pub mod sdk;
pub use executor::{AcquireError, ExecutorConfig, FairExecutor, FairSlot, RequestClass};

pub use am_vision_types::{
    ExecutionInfo, InferenceBackend, Keypoint, PoseDetection, PoseFrame, PoseModelInfo,
};
pub use backend::{
    backend_key, cuda_available, locate_gpu_runtime, locate_runtime, openvino_available,
    openvino_remote_available, parse_backend, probe_gpu, runtime_present, trt_available,
};
use ort::{
    session::Session,
    value::{TensorElementType, TensorRef, ValueType},
};
use std::{path::Path, sync::OnceLock, time::Instant};

#[cfg(windows)]
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Error(pub String);
pub type Result<T> = std::result::Result<T, Error>;

/// 测试专用进程级环境纪律：ORT 定位变量用例共用一把锁互斥，并把变量恢复到
/// 进程启动时的原始值（其他用例在此窗口首次触发装载会把失败永久缓存在进程里）。
#[cfg(test)]
pub(crate) mod test_env {
    use std::ffi::OsString;
    use std::sync::{Mutex, MutexGuard, OnceLock};

    static ENV_LOCK: Mutex<()> = Mutex::new(());
    static ORIGINAL_ORT_CPU: OnceLock<Option<OsString>> = OnceLock::new();
    static ORIGINAL_ORT_GPU: OnceLock<Option<OsString>> = OnceLock::new();

    pub(crate) fn env_lock() -> MutexGuard<'static, ()> {
        ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn restore_ort_env() {
        let cpu = ORIGINAL_ORT_CPU
            .get_or_init(|| std::env::var_os("AM_RT_ORT_LIBRARY"))
            .clone();
        let gpu = ORIGINAL_ORT_GPU
            .get_or_init(|| std::env::var_os("AM_RT_ORT_GPU_LIBRARY"))
            .clone();
        match &cpu {
            Some(dir) => std::env::set_var("AM_RT_ORT_LIBRARY", dir),
            None => std::env::remove_var("AM_RT_ORT_LIBRARY"),
        }
        match &gpu {
            Some(dir) => std::env::set_var("AM_RT_ORT_GPU_LIBRARY", dir),
            None => std::env::remove_var("AM_RT_ORT_GPU_LIBRARY"),
        }
    }
}

/// ort 运行库初始化按后端分线：CPU/OpenVINO 与 CUDA 各自独立目录同名 DLL，
/// worker 进程单后端存活，两条 OnceLock 在同进程内互不覆盖（池槽位互斥保证不混线）。
fn runtime_for(backend: InferenceBackend) -> Result<()> {
    static CPU: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    static GPU: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    // DirectML 用 CPU 线：directml wheel 是单目录包（onnxruntime.dll+DirectML.dll），
    // 无独立 GPU 目录语义，与 CPU 包互斥同线加载。
    let cell = match backend {
        InferenceBackend::Cuda => &GPU,
        _ => &CPU,
    };
    cell.get_or_init(|| {
        let path = backend::locate_for(backend);
        let Some(path) = path else {
            return Err(if matches!(backend, InferenceBackend::Cuda) {
                "vision.gpuRuntimeMissing".into()
            } else {
                "vision.runtimeMissing".into()
            });
        };
        if matches!(backend, InferenceBackend::Cuda) {
            preload_cuda_dependencies();
        }
        ort::init_from(path)
            .map_err(|_| "vision.runtimeLoadFailed".to_string())?
            .commit();
        Ok(())
    })
    .clone()
    .map_err(Error)
}

/// CUDA 依赖预载前缀族：枚举匹配不硬编码文件名（版本号随件集变）。
/// cudnn 用单前缀覆盖 9.x 模块化全家（cudnn64_9 及 ops/cnn/adv/graph/
/// heuristic/engines_*/ext 各子库，子库实际命名随 cuDNN 发行逐版不同）。
const CUDA_PRELOAD_PREFIXES: &[&str] = &[
    "cudart64_",
    "cublas64_",
    "cublasLt64_",
    "cufft64_",
    "nvblas64_",
    "nvrtc64_",
    "cudnn",
];

/// 非 Windows 目标没有预载调用方，保留给全平台运行的匹配测试。
#[cfg_attr(not(windows), allow(dead_code))]
fn is_cuda_dependency(file_name: &str) -> bool {
    let Some((stem, ext)) = file_name.rsplit_once('.') else {
        return false;
    };
    ext.eq_ignore_ascii_case("dll")
        && CUDA_PRELOAD_PREFIXES
            .iter()
            .any(|prefix| stem.starts_with(prefix))
}

/// 会话创建前从 CUDA 运行库目录（AM_SDK_CUDA_DIR→AM_SDK_ORT_DIR，
/// 同 CudaApi::load 解析链）预载依赖全家桶：把 ORT CUDA EP 的依赖装载
/// 从搜索序细节收拢为显式全路径加载。核心入口（runtime_for）与 SDK/FFI
/// 装载路径（sdk::runtime::initialize）共用本预载。幂等（同名模块已加载
/// 跳过）；族缺席或加载失败静默——预载是防御不是依赖，ORT 报精确的注册
/// 错误。按族存在性自限：无 CUDA 族的目录（CPU/OpenVINO 形态）自然空转。
#[cfg(windows)]
pub(crate) fn preload_cuda_dependencies() {
    let dirs: Vec<PathBuf> = ["AM_SDK_CUDA_DIR", "AM_SDK_ORT_DIR"]
        .iter()
        .filter_map(|key| std::env::var_os(key).map(PathBuf::from))
        .collect();
    preload_from_dirs(&dirs);
}

#[cfg(windows)]
fn preload_from_dirs(dirs: &[PathBuf]) {
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(is_cuda_dependency)
            })
            .collect();
        paths.sort();
        for path in paths {
            preload_module(&path);
        }
    }
}

#[cfg(windows)]
fn preload_module(path: &Path) {
    const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x8;
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    let module = name.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    unsafe {
        if !GetModuleHandleW(module.as_ptr()).is_null() {
            return;
        }
        let full = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect::<Vec<_>>();
        LoadLibraryExW(
            full.as_ptr(),
            std::ptr::null_mut(),
            LOAD_WITH_ALTERED_SEARCH_PATH,
        );
    }
}

#[cfg(not(windows))]
pub(crate) fn preload_cuda_dependencies() {}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
    fn LoadLibraryExW(
        path: *const u16,
        file: *mut std::ffi::c_void,
        flags: u32,
    ) -> *mut std::ffi::c_void;
}

pub struct PoseModel {
    session: Session,
    input: Vec<f32>,
    pub info: PoseModelInfo,
    /// 会话实际执行路径：请求的后端注册失败时回退 CPU 并记录原因。
    pub execution: ExecutionInfo,
}

impl PoseModel {
    /// 按后端加载模型：非 CPU 后端注册或会话构建失败自动回退 CPU 并标注；
    /// 回退后仍失败则返回 CPU 侧错误，保持既有合法性判定语义。
    pub fn load(path: &Path, backend: InferenceBackend) -> Result<Self> {
        runtime_for(backend)?;
        match backend {
            InferenceBackend::Cpu => Self::load_with(path, cpu_execution(), None),
            InferenceBackend::OpenVINO => {
                Self::load_or_fallback(path, "OpenVINO", openvino_execution(), openvino_ep())
            }
            InferenceBackend::DirectML => {
                Self::load_or_fallback(path, "DirectML", directml_execution(), directml_ep())
            }
            InferenceBackend::Cuda => {
                // 真逐级 TRT→CUDA→CPU：TRT 失败必须先试 CUDA，禁止跳级落 CPU（DEL-16）；
                // 缺 nvinfer 时探测直接跳过 TRT 级。各级按需懒构建，成功前不预付下级成本。
                let mut attempts: Vec<FallbackAttempt<'_, Self>> = Vec::new();
                if backend::trt_available() {
                    attempts.push((
                        "TensorRT",
                        Box::new(|| Self::load_with(path, trt_execution(), Some(trt_ep()))),
                    ));
                }
                attempts.push((
                    "CUDA",
                    Box::new(|| Self::load_with(path, cuda_execution(), Some(cuda_ep()))),
                ));
                let (mut model, reason) = gpu_fallback_chain(
                    attempts,
                    Box::new(|| Self::load_with(path, cpu_execution(), None)),
                )?;
                model.execution.fallback_reason = reason;
                Ok(model)
            }
        }
    }
    /// 单一非 CPU 后端构建：成功返回，失败回退 CPU 并记录原因。
    fn load_or_fallback(
        path: &Path,
        label: &str,
        execution: ExecutionInfo,
        provider: ort::ep::ExecutionProviderDispatch,
    ) -> Result<Self> {
        Self::load_with(path, execution, Some(provider)).or_else(|error| {
            let reason = format!("{label}: {error}");
            Self::load_with(path, cpu_execution(), None).map(|mut model| {
                model.execution.fallback_reason = Some(reason);
                model
            })
        })
    }
    fn load_with(
        path: &Path,
        execution: ExecutionInfo,
        provider: Option<ort::ep::ExecutionProviderDispatch>,
    ) -> Result<Self> {
        let mut builder = Session::builder()
            .and_then(|builder| Ok(builder.with_intra_threads(2)?))
            .map_err(|e| Error(format!("vision.modelLoadFailed|{e}")))?;
        if let Some(provider) = provider {
            builder = builder
                .with_execution_providers([provider])
                .map_err(|e| Error(format!("vision.modelLoadFailed|{e}")))?;
        }
        let session = builder
            .commit_from_file(path)
            .map_err(|e| Error(format!("vision.modelLoadFailed|{e}")))?;
        if session.inputs().len() != 1 || session.outputs().len() != 1 {
            return Err(Error("vision.ioUnsupported".into()));
        }
        let input = tensor_shape(session.inputs()[0].dtype())?;
        let output = tensor_shape(session.outputs()[0].dtype())?;
        let meta = session.metadata().map_err(|e| Error(e.to_string()))?;
        if input != [1, 3, 640, 640]
            || output != [1, 300, 57]
            || meta.custom("task").as_deref() != Some("pose")
            || meta.custom("end2end").as_deref() != Some("True")
            || meta.custom("kpt_shape").as_deref() != Some("[17, 3]")
        {
            return Err(Error("vision.formatIncompatible".into()));
        }
        let names = decode::KEYPOINT_NAMES
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>();
        let actual_names = meta
            .custom("kpt_names")
            .ok_or_else(|| Error("vision.keypointMetaMissing".into()))?;
        // The supplied Ultralytics model stores a Python-style dictionary in metadata.
        // Validate its canonical COCO keypoint sequence without executing metadata as code.
        let expected = format!(
            "{{0: [{}]}}",
            names
                .iter()
                .map(|name| format!("'{name}'"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        if actual_names != expected {
            return Err(Error("vision.keypointNamesMismatch".into()));
        }
        let info = PoseModelInfo {
            decoder: "yolo26-pose-end2end-coco17-v1".into(),
            input_name: session.inputs()[0].name().into(),
            input_shape: input,
            output_shape: output,
            keypoint_names: names,
        };
        drop(meta);
        Ok(Self {
            session,
            input: Vec::new(),
            info,
            execution,
        })
    }

    pub fn infer(&mut self, image: &[u8], confidence: f32) -> Result<PoseFrame> {
        if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
            return Err(Error("vision.confidenceRange".into()));
        }
        let mapping = preprocess::prepare(image, &mut self.input)?;
        // Run is synchronous and infer borrows the session exclusively.
        let tensor = TensorRef::from_array_view(([1usize, 3, 640, 640], self.input.as_slice()))
            .map_err(|e| Error(e.to_string()))?;
        let start = Instant::now();
        let output = self
            .session
            .run(ort::inputs![tensor])
            .map_err(|e| Error(format!("vision.inferenceFailed|{e}")))?;
        let (shape, values) = output[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| Error(e.to_string()))?;
        if shape.as_ref() != [1, 300, 57] {
            return Err(Error("vision.outputShapeMismatch".into()));
        }
        let detections = decode::decode(values, &mapping, confidence)?;
        Ok(PoseFrame {
            width: mapping.width,
            height: mapping.height,
            inference_ms: start.elapsed().as_millis() as u64,
            detections,
        })
    }
}

/// GPU 降级链核心：按序懒尝试各级，成功即用并带上此前失败原因；
/// 全败回退 CPU 并聚合原因。独立纯函数便于无 TRT/GPU 环境注入测试三分支（DEL-16）。
type FallbackAttempt<'a, T> = (&'static str, Box<dyn FnOnce() -> Result<T> + 'a>);
fn gpu_fallback_chain<'a, T>(
    attempts: Vec<FallbackAttempt<'a, T>>,
    cpu: Box<dyn FnOnce() -> Result<T> + 'a>,
) -> Result<(T, Option<String>)> {
    let mut failures: Vec<String> = Vec::new();
    for (label, attempt) in attempts {
        match attempt() {
            Ok(value) => {
                let reason = (!failures.is_empty()).then(|| failures.join("; "));
                return Ok((value, reason));
            }
            Err(error) => failures.push(format!("{label}: {error}")),
        }
    }
    let joined = failures.join("; ");
    match cpu() {
        Ok(value) => Ok((value, Some(joined))),
        // CPU 也失败：返回 CPU 错误并附 GPU 各级失败原因，保住诊断线索
        Err(error) => Err(Error(format!("{error}|gpuTried:{joined}"))),
    }
}

fn cpu_execution() -> ExecutionInfo {
    ExecutionInfo {
        backend: InferenceBackend::Cpu,
        device: "CPU".into(),
        fallback_reason: None,
    }
}

fn tensor_shape(value: &ValueType) -> Result<Vec<i64>> {
    match value {
        ValueType::Tensor {
            ty: TensorElementType::Float32,
            shape,
            ..
        } => Ok(shape.to_vec()),
        _ => Err(Error("vision.tensorTypeUnsupported".into())),
    }
}

/// R1 固定 OpenVINO CPU 设备：确定性优先，GPU/NPU 设备选择留给 R2 硬件探测。
fn openvino_ep() -> ort::ep::ExecutionProviderDispatch {
    ort::ep::OpenVINO::default()
        .with_device_type("CPU")
        .build()
        .error_on_failure()
}

/// CUDA EP：设备 0（多卡分派随 3.3 异构矩阵裁决）；注册失败进入回退链。
fn cuda_ep() -> ort::ep::ExecutionProviderDispatch {
    ort::ep::CUDA::default()
        .with_device_id(0)
        .build()
        .error_on_failure()
}

/// TensorRT EP：引擎缓存目录由 worker 环境变量传入（首编译自动，失效由 ORT 按引擎身份重建）。
fn trt_ep() -> ort::ep::ExecutionProviderDispatch {
    let mut trt = ort::ep::TensorRT::default().with_device_id(0);
    if let Ok(dir) = std::env::var("AM_RT_TRT_CACHE_DIR") {
        if !dir.trim().is_empty() {
            trt = trt.with_engine_cache(true).with_engine_cache_path(dir);
        }
    }
    trt.build().error_on_failure()
}

fn openvino_execution() -> ExecutionInfo {
    ExecutionInfo {
        backend: InferenceBackend::OpenVINO,
        device: "CPU".into(),
        fallback_reason: None,
    }
}
/// DirectML EP（E2）：运行库目录自含 DirectML.dll。error_on_failure（批 D，与
/// openvino_ep/cuda_ep/trt_ep 同构）：注册失败须让 load_with 报错，经
/// load_or_fallback 带标注回退 CPU——fail_silently 会静默落 CPU 会话并误标
/// DirectML（fallback_reason=None），绕过回退链「注册失败自动回退并标注」的设计承诺。
fn directml_ep() -> ort::ep::ExecutionProviderDispatch {
    ort::ep::DirectML::default().build().error_on_failure()
}

fn directml_execution() -> ExecutionInfo {
    ExecutionInfo {
        backend: InferenceBackend::DirectML,
        device: "DirectML".into(),
        fallback_reason: None,
    }
}

fn cuda_execution() -> ExecutionInfo {
    ExecutionInfo {
        backend: InferenceBackend::Cuda,
        device: "CUDA:0".into(),
        fallback_reason: None,
    }
}
fn trt_execution() -> ExecutionInfo {
    ExecutionInfo {
        backend: InferenceBackend::Cuda,
        device: "TensorRT:0".into(),
        fallback_reason: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_keys_roundtrip_and_reject_unknown() {
        for backend in [
            InferenceBackend::Cpu,
            InferenceBackend::OpenVINO,
            InferenceBackend::Cuda,
        ] {
            assert_eq!(parse_backend(backend_key(backend)).unwrap(), backend);
        }
        for value in ["", "auto", "OpenVINO", "Cuda", "gpu"] {
            assert!(parse_backend(value).is_err());
        }
    }

    #[test]
    fn openvino_probe_never_panics_without_runtime() {
        // 探测只做文件存在性检查；无运行库的机器返回 false 而非报错。
        let _ = openvino_available();
    }

    // 以下三分支覆盖 DEL-16：无 TRT/GPU 环境以注入验证降级链逻辑。

    #[test]
    fn cascade_uses_trt_directly_when_it_succeeds() {
        // TRT 成功：直接采用，不再构建 CUDA/CPU（闭包按引用捕获计数验证）
        let mut cpu_called = false;
        let (value, reason) = gpu_fallback_chain(
            vec![
                ("TensorRT", Box::new(|| Ok::<i32, Error>(1))),
                (
                    "CUDA",
                    Box::new(|| Err::<i32, Error>(Error("cudaBoom".into()))),
                ),
            ],
            Box::new(|| {
                cpu_called = true;
                Ok(2)
            }),
        )
        .unwrap();
        assert_eq!(value, 1);
        assert!(reason.is_none());
        assert!(!cpu_called);
    }

    #[test]
    fn cascade_falls_to_cuda_when_trt_fails() {
        // TRT 失败但 CUDA 可用：落 CUDA 不触发 CPU，回退原因记录 TRT 失败
        let mut cpu_called = false;
        let (value, reason) = gpu_fallback_chain(
            vec![
                (
                    "TensorRT",
                    Box::new(|| Err::<i32, Error>(Error("trtBoom".into()))),
                ),
                ("CUDA", Box::new(|| Ok::<i32, Error>(2))),
            ],
            Box::new(|| {
                cpu_called = true;
                Ok(3)
            }),
        )
        .unwrap();
        assert_eq!(value, 2);
        assert!(reason.unwrap().contains("trtBoom"));
        assert!(!cpu_called);
    }

    #[test]
    fn cascade_falls_to_cpu_when_trt_and_cuda_fail() {
        // TRT/CUDA 均失败：回退 CPU 并聚合两级失败原因
        let (value, reason) = gpu_fallback_chain(
            vec![
                (
                    "TensorRT",
                    Box::new(|| Err::<i32, Error>(Error("trtBoom".into()))),
                ),
                (
                    "CUDA",
                    Box::new(|| Err::<i32, Error>(Error("cudaBoom".into()))),
                ),
            ],
            Box::new(|| Ok::<i32, Error>(3)),
        )
        .unwrap();
        assert_eq!(value, 3);
        let reason = reason.unwrap();
        assert!(reason.contains("trtBoom") && reason.contains("cudaBoom"));
        // CPU 也失败：错误带 CPU 原因与 GPU 两级尝试记录
        let error = gpu_fallback_chain::<i32>(
            vec![("CUDA", Box::new(|| Err(Error("cudaBoom".into()))))],
            Box::new(|| Err(Error("cpuBoom".into()))),
        )
        .unwrap_err();
        assert!(
            error.0.contains("cpuBoom")
                && error.0.contains("gpuTried")
                && error.0.contains("cudaBoom")
        );
    }
}
