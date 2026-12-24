use crate::engine::ov_remote::OvRemoteFrame;
use crate::engine::ModelEngine;
use crate::{profiles, Error, Result};
use ort::{
    memory::Allocator,
    session::Session,
    value::{DynTensor, TensorElementType, ValueType},
};
use std::path::Path;

mod source;

const RKNN_UNAVAILABLE_DETAIL: &str = "rknn requires an RKNN model on Linux or Android ARM64";
#[derive(Default)]
struct LoadOptions<'a> {
    legacy: bool,
    cuda_fp32: bool,
    dirs: Option<&'a [String]>,
}

#[derive(Clone, Debug)]
pub struct TensorInfo {
    pub name: String,
    pub dtype: u32,
    pub shape: Vec<i64>,
}

/// 以八字节对齐的拥有者保存五种数值类型，避免跨语言未对齐数组被当作Rust切片。
pub struct TensorData {
    pub info: TensorInfo,
    words: Vec<u64>,
    len: usize,
}
impl TensorData {
    pub fn new(info: TensorInfo, bytes: &[u8]) -> Result<Self> {
        let expected = byte_count(info.dtype, &info.shape)?;
        if expected != bytes.len() {
            return Err(Error("vision.inputBytesMismatch".into()));
        }
        let mut data = Self::zeroed(info)?;
        // 拥有者按u64对齐，复制长度已按shape和dtype核对。
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), data.words.as_mut_ptr().cast(), expected);
        }
        Ok(data)
    }
    pub(super) fn zeroed(info: TensorInfo) -> Result<Self> {
        let len = byte_count(info.dtype, &info.shape)?;
        Ok(Self {
            info,
            words: vec![0; len.div_ceil(8)],
            len,
        })
    }
    pub(super) fn bytes_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.words.as_mut_ptr().cast(), self.len) }
    }
    pub fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.words.as_ptr().cast(), self.len) }
    }
    pub fn floats(&self) -> Result<&[f32]> {
        if self.info.dtype != 0 {
            return Err(Error("vision.dtypeMismatch".into()));
        }
        Ok(unsafe { std::slice::from_raw_parts(self.words.as_ptr().cast(), self.len / 4) })
    }
    pub(super) fn floats_mut(&mut self) -> Result<&mut [f32]> {
        if self.info.dtype != 0 {
            return Err(Error("vision.dtypeMismatch".into()));
        }
        if !self.len.is_multiple_of(4) || byte_count(self.info.dtype, &self.info.shape)? != self.len
        {
            return Err(Error("vision.inputBytesMismatch".into()));
        }
        // words独占、全初始化且八字节对齐；只暴露私有有效长度，不访问尾部填充。
        Ok(unsafe { std::slice::from_raw_parts_mut(self.words.as_mut_ptr().cast(), self.len / 4) })
    }
}
pub fn byte_count(dtype: u32, shape: &[i64]) -> Result<usize> {
    let width = match dtype {
        0 | 3 => 4,
        1 => 2,
        2 => 8,
        4 => 1,
        _ => return Err(Error("vision.tensorTypeUnsupported".into())),
    };
    if shape.len() > 8 || shape.iter().any(|d| *d <= 0) {
        return Err(Error("vision.inputShapeMismatch".into()));
    }
    shape
        .iter()
        .try_fold(width, |n: usize, d| n.checked_mul(*d as usize))
        .ok_or_else(|| Error("vision.inputBytesMismatch".into()))
}

/// 设备驻留输出张量（ABI 1.9 §3.6a）：ORT OrtValue 引用计数句柄
/// （Arc 共享——SessionOutputs 按值迭代移出，底层随句柄存活）+ 元数据
/// （dtype/shape/字节长度在 result 上仍有效，data 由 readout 按需回读）。
/// Send/Sync 由 ort `unsafe impl Value` 背书；release 前可多次 readout，
/// readout 不改变驻留状态。
pub struct DeviceTensor {
    pub info: TensorInfo,
    /// 张量所在 CUDA 设备 ordinal（readout 前置 set_device/同步用）。
    pub ordinal: u32,
    value: ort::value::DynValue,
}

impl DeviceTensor {
    /// 元数据字节数（readout 容量协议所需值；dtype/shape 复核同口径）。
    pub fn byte_len(&self) -> Result<usize> {
        byte_count(self.info.dtype, &self.info.shape)
    }

    /// 设备地址（device_filter 计数 kernel 入参；张量生命周期内有效）。
    pub fn device_ptr(&self) -> Result<u64> {
        let tensor = self
            .value
            .downcast_ref::<ort::value::DynTensorValueType>()
            .map_err(|_| Error("vision.ioUnsupported".into()))?;
        Ok(tensor.data_ptr() as u64)
    }

    /// 同步整张量 DtoH readout（§3.6a：把驻留张量拷进调用方缓冲；容量
    /// 不足的合同级拒绝（sdk.limitOutOfRange 两段式）在 FFI 出口按元数据
    /// 判定，此处做同式防御复核）。前置设备级同步排干 ORT EP 内部 stream
    /// （输出就绪仅在其 stream 上 ordered，跨流消费须先排干）。
    pub fn readout(&self, out: &mut [u8]) -> Result<usize> {
        let len = self.byte_len()?;
        if out.len() < len {
            return Err(Error("sdk.limitOutOfRange".into()));
        }
        let ptr = self.device_ptr()? as *const std::ffi::c_void;
        let runtime = crate::gpu::cuda_sys::CudaApi::load()
            .map_err(|e| Error(format!("cudart不可用|{e}")))?;
        runtime.check(
            unsafe { (runtime.set_device)(self.ordinal.min(i32::MAX as u32) as i32) },
            "readout设备激活",
        )?;
        runtime.check(
            unsafe { (runtime.device_synchronize)() },
            "readout前置设备同步",
        )?;
        runtime.check(
            unsafe { (runtime.memcpy_dtoh)(out.as_mut_ptr().cast(), ptr, len, 2) },
            "驻留readout拷贝",
        )?;
        Ok(len)
    }
}
/// 接受前只校验小型元数据，不等待正在运行的会话或读取张量内容。
pub fn validate_input_infos(expected: &[TensorInfo], inputs: &[TensorInfo]) -> Result<()> {
    validate_infos(expected, inputs.iter())
}
fn validate_infos<'a>(
    expected: &[TensorInfo],
    inputs: impl ExactSizeIterator<Item = &'a TensorInfo> + Clone,
) -> Result<()> {
    if inputs.len() != expected.len() {
        return Err(Error("vision.inputNameUnknown".into()));
    }
    for spec in expected {
        let mut matches = inputs.clone().filter(|v| v.name == spec.name);
        let actual = matches
            .next()
            .ok_or_else(|| Error("vision.inputNameUnknown".into()))?;
        if matches.next().is_some() {
            return Err(Error("vision.inputNameUnknown".into()));
        }
        if actual.dtype != spec.dtype {
            let dtype = |d| match d {
                0 => "float32",
                1 => "float16",
                2 => "int64",
                3 => "int32",
                4 => "uint8",
                _ => "unknown",
            };
            return Err(Error(format!(
                "vision.dtypeMismatch|input={},expected={},actual={}",
                spec.name,
                dtype(spec.dtype),
                dtype(actual.dtype)
            )));
        }
        if actual.shape.len() != spec.shape.len() {
            return Err(Error(format!(
                "vision.inputShapeMismatch|input={},expected_rank={},actual_rank={}",
                spec.name,
                spec.shape.len(),
                actual.shape.len()
            )));
        }
        for (dim, (&a, &e)) in actual.shape.iter().zip(&spec.shape).enumerate() {
            if a <= 0 || (e >= 0 && a != e) {
                return Err(Error(format!(
                    "vision.inputShapeMismatch|input={},dim={dim},expected={e},actual={a}",
                    spec.name
                )));
            }
            if e < 0 && a > 8192 {
                return Err(Error("vision.dynamicRangeExceeded".into()));
            }
        }
    }
    Ok(())
}
pub(super) fn validate_input_data(expected: &[TensorInfo], inputs: &[TensorData]) -> Result<()> {
    validate_infos(expected, inputs.iter().map(|v| &v.info))?;
    for value in inputs {
        // Rust调用方也可改公开元数据；不能按新shape分配后按旧长度复制。
        if byte_count(value.info.dtype, &value.info.shape)? != value.bytes().len() {
            return Err(Error("vision.inputBytesMismatch".into()));
        }
    }
    Ok(())
}
fn validate_input_data_refs(expected: &[TensorInfo], inputs: &[&TensorData]) -> Result<()> {
    validate_infos(expected, inputs.iter().map(|v| &v.info))?;
    for value in inputs {
        if byte_count(value.info.dtype, &value.info.shape)? != value.bytes().len() {
            return Err(Error("vision.inputBytesMismatch".into()));
        }
    }
    Ok(())
}
pub(crate) fn element(dtype: u32) -> Result<TensorElementType> {
    match dtype {
        0 => Ok(TensorElementType::Float32),
        1 => Ok(TensorElementType::Float16),
        2 => Ok(TensorElementType::Int64),
        3 => Ok(TensorElementType::Int32),
        4 => Ok(TensorElementType::Uint8),
        _ => Err(Error("vision.tensorTypeUnsupported".into())),
    }
}
fn info(name: &str, value: &ValueType) -> Result<TensorInfo> {
    if name.len() > 4096 || name.contains('\0') {
        return Err(Error("vision.ioUnsupported".into()));
    }
    let ValueType::Tensor { ty, shape, .. } = value else {
        return Err(Error("vision.ioUnsupported".into()));
    };
    let dtype = (0..5)
        .find(|d| element(*d).ok() == Some(*ty))
        .ok_or_else(|| Error("vision.tensorTypeUnsupported".into()))?;
    if shape.len() > 8 {
        return Err(Error("vision.ioUnsupported".into()));
    }
    Ok(TensorInfo {
        name: name.into(),
        dtype,
        shape: shape.to_vec(),
    })
}
#[derive(Clone, Copy)]
pub enum ModelSource<'a> {
    Path(&'a Path),
    Memory(&'a [u8]),
}
pub struct Model {
    engine: ModelEngine,
    pub inputs: Vec<TensorInfo>,
    pub outputs: Vec<TensorInfo>,
    pub profile: Option<&'static profiles::Profile>,
    pub configuration: Option<std::sync::Arc<profiles::Configuration>>,
    pub actual_backend: u32,
    /// 实际执行设备标签（am_backend_actual_t.device_utf8 语义）：CUDA:{ordinal}/
    /// DML[{:dxgi}]/OpenVINO:{CPU|GPU}/CPU——定向命中后反映解析结果（§3.5b）。
    pub device_label: String,
    /// CUDA 会话的设备 ordinal（F03：GPU 直传管线/输入张量按此接线；非 CUDA
    /// 后端恒 0 不参与任何判定）。与 device_label 的 "CUDA:{ordinal}" 同源
    /// （selection.selected），数值供程序化消费免解析字符串。
    pub cuda_ordinal: u32,
    pub fallback: bool,
    pub(super) batch: u32,
    selection: super::selection::BackendSelectionReport,
}
impl Model {
    pub fn effective_profile(&self) -> Option<&profiles::Profile> {
        self.configuration
            .as_deref()
            .map(|config| &config.profile)
            .or(self.profile)
    }

    pub fn load(
        source: ModelSource<'_>,
        profile: Option<&str>,
        backend: u32,
        strict: bool,
        threads: usize,
    ) -> Result<Self> {
        Self::load_with_precision(source, profile, backend, strict, threads, false, None)
    }

    /// Disable TF32 for this CUDA session only when explicitly requested.
    pub fn load_with_precision(
        source: ModelSource<'_>,
        profile: Option<&str>,
        backend: u32,
        strict: bool,
        threads: usize,
        cuda_fp32: bool,
        dirs: Option<&[String]>,
    ) -> Result<Self> {
        if cuda_fp32 && (backend != 2 || !strict) {
            return Err(Error("sdk.invalidArgument".into()));
        }
        use super::selection::{BackendSelectionPolicy, BackendTarget};
        let mut priority = vec![BackendTarget {
            backend,
            device_id: 0,
        }];
        if backend != 0 && !strict {
            priority.push(BackendTarget {
                backend: 0,
                device_id: 0,
            });
        }
        let policy = BackendSelectionPolicy {
            priority,
            allow_fallback: !strict,
            budget_ms: 1500,
            device: None,
            cpu_idle_stop: false,
        };
        Self::load_selected_inner(
            source,
            profile,
            &policy,
            threads,
            LoadOptions {
                legacy: true,
                cuda_fp32,
                dirs,
            },
            |_| Ok(()),
        )
        .map_err(|failure| failure.error)
    }
    pub fn load_selected(
        source: ModelSource<'_>,
        profile: Option<&str>,
        policy: &super::selection::BackendSelectionPolicy,
        threads: usize,
    ) -> super::selection::SelectionResult<Self> {
        Self::load_selected_inner(
            source,
            profile,
            policy,
            threads,
            LoadOptions::default(),
            |_| Ok(()),
        )
    }
    /// 每候选原生构造前准入；函数必须短小，不得迁移仍在执行的旧会话。
    /// 调用方持有的预留须覆盖返回模型的整个寿命；准入函数本身不拥有许可。
    pub fn load_selected_admitted(
        source: ModelSource<'_>,
        profile: Option<&str>,
        policy: &super::selection::BackendSelectionPolicy,
        threads: usize,
        dirs: &[String],
        admit: impl FnMut(super::selection::BackendTarget) -> Result<()>,
    ) -> super::selection::SelectionResult<Self> {
        Self::load_selected_inner(
            source,
            profile,
            policy,
            threads,
            LoadOptions {
                dirs: Some(dirs),
                ..Default::default()
            },
            admit,
        )
    }
    pub fn selection_report(&self) -> &super::selection::BackendSelectionReport {
        &self.selection
    }
    fn load_selected_inner(
        source: ModelSource<'_>,
        profile: Option<&str>,
        policy: &super::selection::BackendSelectionPolicy,
        threads: usize,
        LoadOptions {
            legacy,
            cuda_fp32,
            dirs,
        }: LoadOptions<'_>,
        mut admit: impl FnMut(super::selection::BackendTarget) -> Result<()>,
    ) -> super::selection::SelectionResult<Self> {
        use super::selection::{
            self, BackendSelectionError, BackendSelectionPolicy, BackendSelectionReport,
        };
        policy.validate().map_err(|error| BackendSelectionError {
            error,
            report: Box::new(BackendSelectionReport::default()),
        })?;
        let mut selection = selection::report(policy, legacy);
        let result = (|| -> Result<Self> {
            if threads == 0 {
                return Err(Error("sdk.invalidArgument".into()));
            }
            // 定向解析（§3.5b）：按候选匹配域枚举并重写候选 device_id；零命中/实例
            // 越界在此同步拒绝，不进入任何候选的原生构造（不产生部分初始化）。
            let (cuda_names, dxgi) = match policy.device.as_ref() {
                None => (Vec::new(), Vec::new()),
                Some(_) => {
                    let need_cuda = policy.priority.iter().any(|t| t.backend == 2);
                    let need_dxgi = policy
                        .priority
                        .iter()
                        .any(|t| t.backend == 1 || t.backend == 3 || t.backend == 4);
                    (
                        need_cuda
                            .then(super::device::cuda_device_names)
                            .unwrap_or_default(),
                        if need_dxgi {
                            super::device::dxgi_adapters()?
                        } else {
                            Vec::new()
                        },
                    )
                }
            };
            let resolved = super::device::resolve_targets(
                &policy.priority,
                policy.device.as_ref(),
                &cuda_names,
                &dxgi,
            )?;
            selection.candidates = resolved.targets.clone();
            let ov_gpu = resolved.ov_ep_gpu;
            let ov_native_vendor = resolved.ov_native_vendor;
            let effective = BackendSelectionPolicy {
                priority: resolved.targets,
                ..policy.clone()
            };
            if !super::runtime::rknn_supported()
                && effective.priority.iter().all(|target| target.backend == 5)
            {
                super::runtime::note_rknn_failure(RKNN_UNAVAILABLE_DETAIL);
                selection.attempts.push(selection::BackendAttempt {
                    target: effective.priority[0],
                    stage: "engine",
                    error: Some("sdk.notSupported".into()),
                    native_code: None,
                    elapsed_us: 0,
                });
                return Err(Error("sdk.notSupported".into()));
            }
            let p = profile.map(profiles::find).transpose()?;
            let bytes = source::read(source)?;
            let native = bytes.starts_with(b"RKNN");
            let has_rknn = effective.priority.iter().any(|t| t.backend == 5);
            let rknn_only = effective.priority.iter().all(|t| t.backend == 5);
            let configuration = if let Some(base) = p.filter(|_| !native && !rknn_only) {
                super::onnx::profile_configuration(&bytes)?
                    .map(|(json, digest)| profiles::Configuration::parse(base, json, digest))
                    .transpose()?
                    .map(std::sync::Arc::new)
            } else {
                None
            };
            let source = if configuration.is_some() {
                ModelSource::Memory(&bytes)
            } else {
                source
            };
            if !native && !rknn_only {
                super::onnx::validate_external(
                    &bytes,
                    match source {
                        ModelSource::Path(path) => Some(path),
                        _ => None,
                    },
                )
                .map_err(|error| {
                    if configuration.is_some() && error.0 == "vision.externalDataUnsupported" {
                        profiles::configuration::rejected("externalWeightsUnsupported")
                    } else {
                        error
                    }
                })?;
            }
            let engine = selection::choose(&effective, legacy, &mut selection, |target| {
                super::runtime::clear_rknn_failure();
                if target.backend == 5 && (!native || !super::runtime::rknn_supported()) {
                    super::runtime::note_rknn_failure(RKNN_UNAVAILABLE_DETAIL);
                    return Err(selection::AttemptError::key("sdk.notSupported", "engine"));
                }
                if target.backend != 5 && native {
                    return Err(if has_rknn {
                        selection::AttemptError::key("sdk.notSupported", "engine")
                    } else {
                        selection::AttemptError::key("vision.formatIncompatible", "model_session")
                    });
                }
                if target.backend != 5 && super::runtime::rknn_supported() && has_rknn {
                    if let Some(dirs) = dirs {
                        let lib = dirs
                            .iter()
                            .map(|d| Path::new(d).join(super::runtime::library_name()))
                            .find(|p| p.is_file())
                            .ok_or_else(|| {
                                selection::AttemptError::key("vision.runtimeMissing", "engine")
                            })?;
                        super::runtime::initialize(&lib).map_err(|error| {
                            selection::AttemptError {
                                error,
                                stage: "engine",
                                native_code: None,
                            }
                        })?;
                    }
                }
                admit(target).map_err(|error| selection::AttemptError {
                    error,
                    stage: "resource_admission",
                    native_code: None,
                })?;
                Ok(match target.backend {
                    // OV 原生：selector 在场即 GPU 定向（§3.5b：DXGI 已校验，厂商
                    // 核对词随行）；不在场保持 E1 首版 CPU 现状（零变化）。
                    4 => {
                        if let Some(config) = &configuration {
                            super::onnx::validate_profile_ports(&bytes, &config.profile).map_err(
                                |error| selection::AttemptError {
                                    error,
                                    stage: "model_session",
                                    native_code: None,
                                },
                            )?;
                        }
                        let engine = crate::engine::openvino::create(
                            &bytes,
                            match (ov_native_vendor, policy.device.as_ref()) {
                                (vendor, Some(selector)) => {
                                    crate::engine::openvino::CompileDevice::Gpu { selector, vendor }
                                }
                                (_, None) => crate::engine::openvino::CompileDevice::Cpu,
                            },
                        )
                        .map_err(|failure| selection::AttemptError {
                            error: failure.error,
                            stage: failure.stage,
                            native_code: failure.native_code,
                        })?;
                        if let Some(config) = &configuration {
                            if !matches_profile_io(
                                &engine.inputs,
                                &engine.outputs,
                                &config.profile,
                                true,
                            ) {
                                return Err(selection::AttemptError::key(
                                    "vision.backendStrictUnavailable",
                                    "model_session",
                                ));
                            }
                        }
                        ModelEngine::Ov(std::sync::Arc::new(engine))
                    }
                    5 => {
                        use crate::engine::rknn;
                        let engine = rknn::Engine::create(&bytes, dirs.unwrap_or_default())
                            .map_err(|detail| {
                                super::runtime::note_rknn_failure(detail);
                                selection::AttemptError::key(
                                    if detail == rknn::MISSING {
                                        "vision.runtimeMissing"
                                    } else {
                                        "vision.modelLoadFailed"
                                    },
                                    "engine",
                                )
                            })?;
                        ModelEngine::Rknn(Box::new(engine))
                    }
                    _ => ModelEngine::Ort(super::session::create(
                        source,
                        &bytes,
                        target,
                        threads,
                        cuda_fp32,
                        ov_gpu,
                        policy.cpu_idle_stop,
                    )?),
                })
            })?;
            // E1 原生引擎不经 ORT 会话路径；编译成功在此登记观察位（矩阵第五行）。
            if matches!(&engine, ModelEngine::Ov(_)) {
                super::runtime::loaded(4);
            }
            let actual_backend = selection.selected.map_or(0, |target| target.backend);
            let device_label = match selection.selected {
                Some(target) => match target.backend {
                    1 => (if ov_gpu {
                        "OpenVINO:GPU"
                    } else {
                        "OpenVINO:CPU"
                    })
                    .to_owned(),
                    2 => format!("CUDA:{}", target.device_id),
                    3 if target.device_id != 0 => format!("DML:{}", target.device_id),
                    3 => "DML".to_owned(),
                    // E1 引擎实际编译设备（GPU 定向命中=OpenVINO:GPU，否则 CPU 现状）。
                    4 if matches!(&engine, ModelEngine::Ov(ov) if ov.is_gpu()) => {
                        "OpenVINO:GPU".to_owned()
                    }
                    5 => "RKNN:0".to_owned(),
                    4 => "OpenVINO:CPU".to_owned(),
                    _ => "CPU".to_owned(),
                },
                None => "CPU".to_owned(),
            };
            // CUDA 定向 ordinal（F03）：GPU 直传按会话实际设备接线（非 CUDA 恒 0）。
            let cuda_ordinal = match selection.selected {
                Some(target) if target.backend == 2 => target.device_id,
                _ => 0,
            };
            let (inputs, outputs, batch) = match &engine {
                ModelEngine::Ort(session) => ort_io_and_batch(session, configuration.is_some())?,
                ModelEngine::Rknn(engine) => (engine.inputs.clone(), engine.outputs.clone(), 0),
                ModelEngine::Ov(engine) => (engine.inputs.clone(), engine.outputs.clone(), 0),
            };
            if let Some(profile) = configuration.as_deref().map(|config| &config.profile).or(p) {
                if !matches_profile_io(&inputs, &outputs, profile, configuration.is_some()) {
                    return Err(if configuration.is_some() {
                        profiles::configuration::rejected("tensorContractMismatch")
                    } else {
                        Error("vision.formatIncompatible".into())
                    });
                }
            }
            if actual_backend == 5 {
                super::runtime::loaded(5);
            }
            selection.model_accepted = true;
            Ok(Self {
                engine,
                inputs,
                outputs,
                profile: p,
                configuration,
                actual_backend,
                device_label,
                cuda_ordinal,
                fallback: selection.attempts.len() > 1,
                batch,
                selection: selection.clone(),
            })
        })();
        result.map_err(|error| BackendSelectionError {
            error,
            report: Box::new(selection),
        })
    }
    /// 原生 ORT 会话引用（GPU 管线预处理与 IOBinding 用）。
    pub fn ort_session(&self) -> &Session {
        match &self.engine {
            ModelEngine::Ort(session) => session,
            // GPU 直传入口由 is_cuda() 门控；OpenVINO 引擎不持 ORT 会话。
            ModelEngine::Ov(_) | ModelEngine::Rknn(_) => panic!("ort_session 仅在 ORT 后端可用"),
        }
    }

    /// 实际后端是否 CUDA（GPU 帧直传的前提；非 CUDA 显式报不支持）。
    pub fn is_cuda(&self) -> bool {
        self.actual_backend == 2
    }

    /// 实际后端是否 OV 原生 GPU 会话（GPU 帧直传 OV remote 臂的前提）。
    pub fn is_openvino_gpu(&self) -> bool {
        matches!(&self.engine, ModelEngine::Ov(engine) if engine.is_gpu())
    }

    /// OV remote 直传面可用性（能力位同源探测，进程级缓存；不触发推理编译）。
    pub fn ov_remote_available() -> bool {
        crate::engine::openvino::remote_available()
    }

    /// 同上的实例面便捷形态（FFI 分派点随会话读取）。
    pub fn ov_remote_available_static(&self) -> bool {
        Self::ov_remote_available()
    }

    /// OV GPU 域枚举快照（拒绝路径诊断详情用；非 OV 会话 None）。
    pub fn ov_gpu_domain_snapshot(&self) -> Option<String> {
        match &self.engine {
            ModelEngine::Ov(engine) => engine.gpu_domain_snapshot(),
            ModelEngine::Ort(_) | ModelEngine::Rknn(_) => None,
        }
    }

    /// GPU 帧 OV remote 接受段处理（§3.3a：纹理借用窗口随返回闭合）。
    /// 调用方持会话锁；center_crop 为 classify 几何（remote 臂显式拒绝）。
    pub fn capture_ov_remote(
        &self,
        width: u32,
        height: u32,
        subresource: u32,
        texture: *mut std::ffi::c_void,
        input_hw: (u32, u32),
        center_crop: bool,
    ) -> Result<(OvRemoteFrame, super::ImageTransform)> {
        let engine = match &self.engine {
            ModelEngine::Ov(engine) => engine,
            ModelEngine::Ort(_) | ModelEngine::Rknn(_) => {
                return Err(Error("sdk.notSupported|ov remote 仅 OV 会话可用".into()))
            }
        };
        crate::engine::ov_remote::capture(
            engine,
            width,
            height,
            subresource,
            texture,
            input_hw,
            center_crop,
        )
    }

    /// OV remote 帧执行（调度线程串行消费；输出规格=会话输出，F06 预算口径）。
    pub fn run_ov_remote(
        &mut self,
        frame: &OvRemoteFrame,
        output_budget: usize,
    ) -> Result<Vec<TensorData>> {
        let engine = match &self.engine {
            ModelEngine::Ov(engine) => engine,
            ModelEngine::Ort(_) | ModelEngine::Rknn(_) => {
                return Err(Error(
                    "vision.inferenceFailed|ov remote 仅 OV 会话可用".into(),
                ))
            }
        };
        let outputs = crate::engine::ov_remote::infer(engine, frame, output_budget)?;
        Self::observe_ok(&mut self.selection);
        Ok(outputs)
    }

    /// 图像输入的 (高, 宽) 目标尺寸（GPU 预处理/组装路径用）：模型实际维具体时
    /// 取之；符号维（批 D 的 world 形态——height/width 动态）回落到档案声明
    /// （档案钉死的 letterbox 目标即 SDK 恒喂的尺寸）。非 rank4/全动态无档案
    /// 返回 None，调用方按既有拒绝链处理。
    pub fn input_hw(&self) -> Option<(u32, u32)> {
        let shape = &self.inputs.first()?.shape;
        if shape.len() != 4 {
            return None;
        }
        let (h, w) = (shape[2], shape[3]);
        if h > 0 && w > 0 {
            return Some((h as u32, w as u32));
        }
        let profile = self.effective_profile()?;
        let shape = &profile.input.shape;
        let (h, w) = (shape[2], shape[3]);
        (h > 0 && w > 0).then_some((h as u32, w as u32))
    }

    pub fn validate_inputs(&self, inputs: &[TensorData]) -> Result<()> {
        validate_input_data(&self.inputs, inputs)?;
        super::batch::validate_count(
            self.batch,
            &inputs.iter().map(|v| v.info.clone()).collect::<Vec<_>>(),
        )
    }
    fn validate_input_refs(&self, inputs: &[&TensorData]) -> Result<()> {
        validate_input_data_refs(&self.inputs, inputs)?;
        super::batch::validate_count(
            self.batch,
            &inputs.iter().map(|v| v.info.clone()).collect::<Vec<_>>(),
        )
    }
    pub fn run(&mut self, inputs: &[TensorData], output_budget: usize) -> Result<Vec<TensorData>> {
        let refs = inputs.iter().collect::<Vec<_>>();
        self.run_ref(&refs, output_budget)
    }
    /// 引用态输入执行（A1 词汇注入路径）：图像张量借用、嵌入张量拥有，
    /// 组成引用切片免大张量复制；run 语义与此完全一致。
    pub fn run_ref(
        &mut self,
        inputs: &[&TensorData],
        output_budget: usize,
    ) -> Result<Vec<TensorData>> {
        if matches!(&self.engine, ModelEngine::Ov(_)) {
            return self.run_openvino_ref(inputs, output_budget);
        }
        self.validate_input_refs(inputs)?;
        if let ModelEngine::Rknn(engine) = &mut self.engine {
            let mut native = None;
            let result = engine.infer(inputs, output_budget, &mut native);
            match native {
                Some(0) => Self::observe_ok(&mut self.selection),
                Some(code) => {
                    self.selection.native_failures =
                        self.selection.native_failures.saturating_add(1);
                    self.selection.last_native_run_succeeded = Some(false);
                    self.selection.last_native_error_code = Some(code);
                }
                None => {}
            }
            if result.is_ok() {
                self.selection.delivered_runs = self.selection.delivered_runs.saturating_add(1);
            }
            return result;
        }
        let values = inputs
            .iter()
            .map(|v| {
                let mut tensor = DynTensor::new(
                    &Allocator::default(),
                    element(v.info.dtype)?,
                    v.info.shape.clone(),
                )
                .map_err(|_| Error("vision.inferenceFailed".into()))?;
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        v.bytes().as_ptr(),
                        tensor.data_ptr_mut().cast(),
                        v.bytes().len(),
                    );
                }
                Ok((v.info.name.as_str(), tensor.into_dyn()))
            })
            .collect::<Result<Vec<_>>>()?;
        let session = match &mut self.engine {
            ModelEngine::Ort(session) => session,
            ModelEngine::Ov(_) | ModelEngine::Rknn(_) => unreachable!("run 仅在 Ort 分支进入"),
        };
        let result = match session.run(values) {
            Ok(result) => {
                Self::observe_ok(&mut self.selection);
                result
            }
            Err(error) => {
                Self::observe_err(&mut self.selection, &error);
                return Err(Error("vision.inferenceFailed".into()));
            }
        };
        // 输出批轴须与本次实际输入首轴一致（M2b 提取重构时误改为与声明 batch 相等，
        // 动态轴模型（native_batch=1）N>1 合批输出 [N,..] 被整批拒——R5 攒批自彼时
        // 起损坏，批 C 复原为与输入首轴对照（原 R5 语义））。
        let expected = inputs.first().and_then(|v| v.info.shape.first().copied());
        Self::extract_outputs(
            self.batch,
            expected,
            &mut self.selection,
            result,
            output_budget,
        )
    }

    /// OV 引擎的引用输入路径：首版经临时副本（语义正确性优先；ORT 主路径零复制，
    /// OV 路径的免拷贝直传列后续增强——与 GPU 帧直传增强同批）。
    fn run_openvino_ref(
        &mut self,
        inputs: &[&TensorData],
        output_budget: usize,
    ) -> Result<Vec<TensorData>> {
        let owned = inputs
            .iter()
            .map(|v| TensorData::new(v.info.clone(), v.bytes()))
            .collect::<Result<Vec<_>>>()?;
        self.run_openvino(&owned, output_budget)
    }

    /// OpenVINO 路径：校验 → 引擎推理 → 批检查 → 观察计数，语义对齐 ORT run。
    fn run_openvino(
        &mut self,
        inputs: &[TensorData],
        output_budget: usize,
    ) -> Result<Vec<TensorData>> {
        self.validate_inputs(inputs)?;
        let engine = match &self.engine {
            ModelEngine::Ov(engine) => engine,
            ModelEngine::Ort(_) | ModelEngine::Rknn(_) => {
                unreachable!("run_openvino 仅在 Ov 分支进入")
            }
        };
        let outputs = match engine.infer(inputs, output_budget) {
            Ok(outputs) => outputs,
            Err(failure) => {
                if failure.native_ok {
                    Self::observe_ok(&mut self.selection);
                }
                if let Some(code) = failure.native_code {
                    self.selection.native_failures =
                        self.selection.native_failures.saturating_add(1);
                    self.selection.last_native_run_succeeded = Some(false);
                    self.selection.last_native_error_code = Some(code);
                }
                return Err(failure.error);
            }
        };
        Self::observe_ok(&mut self.selection);
        if self.batch != 0
            && outputs.iter().any(|v| {
                v.info
                    .shape
                    .first()
                    .is_none_or(|b| *b != i64::from(self.batch))
            })
        {
            return Err(Error("vision.batchUnsupported".into()));
        }
        self.selection.delivered_runs = self.selection.delivered_runs.saturating_add(1);
        Ok(outputs)
    }

    /// GPU 直传推理（M2b §3.3a）：输入已绑定为 CUDA device tensor（预处理在
    /// GPU 完成），经 IOBinding 执行；输出提取与 CPU 路径一致（回读结果张量
    /// 是业务消费必需，不计入输入搬运）。输入形状按 self.inputs 校验。
    pub fn run_gpu(
        &mut self,
        input: &crate::gpu::iobinding::InferenceInput,
        output_budget: usize,
    ) -> Result<Vec<TensorData>> {
        let ModelEngine::Ort(session) = &mut self.engine else {
            return Err(Error("vision.ioUnsupported".into()));
        };
        let result = match session.run_binding(&input.binding) {
            Ok(result) => {
                Self::observe_ok(&mut self.selection);
                result
            }
            Err(error) => {
                Self::observe_err(&mut self.selection, &error);
                return Err(Error(format!("vision.inferenceFailed|gpu|{error}")));
            }
        };
        Self::extract_outputs(
            self.batch,
            Some(input.batch_len() as i64),
            &mut self.selection,
            result,
            output_budget,
        )
    }

    /// GPU 驻留推理（ABI 1.9 §3.6a）：输入的输出绑定须已在 capture 段构造
    /// 为 CUDA 设备目标（`InferenceInput::new_batch(resident=true)`——绑定
    /// 一次成型，执行段不重绑）；run 后输出 OrtValue 留设备侧——按值迭代
    /// 从 SessionOutputs 移出引用计数句柄（Arc 共享，host 侧零复制）；CPU
    /// 可访问校验与 TensorData 复制在本形态不执行（驻留 result 的
    /// raw_outputs.data 为 NULL，消费走 amv_result_device_readout）。五类
    /// 结构化出口不解码（合同语义，由 FFI 层以交付元数据组装）。
    pub fn run_gpu_resident(
        &mut self,
        input: &mut crate::gpu::iobinding::InferenceInput,
    ) -> Result<Vec<DeviceTensor>> {
        let ModelEngine::Ort(session) = &mut self.engine else {
            return Err(Error("vision.ioUnsupported".into()));
        };
        if !input.outputs_resident() {
            return Err(Error(
                "vision.ioUnsupported|binding 非 CUDA 输出绑定".into(),
            ));
        }
        let result = match session.run_binding(&input.binding) {
            Ok(result) => {
                Self::observe_ok(&mut self.selection);
                result
            }
            Err(error) => {
                Self::observe_err(&mut self.selection, &error);
                return Err(Error(format!(
                    "vision.inferenceFailed|gpu-resident|{error}"
                )));
            }
        };
        let mut output = Vec::new();
        for (name, value) in result {
            let spec = info(name, value.dtype())?;
            output.push(DeviceTensor {
                info: spec,
                ordinal: self.cuda_ordinal,
                value,
            });
        }
        if self.batch != 0
            && output.iter().any(|v| {
                v.info
                    .shape
                    .first()
                    .is_none_or(|b| *b != i64::from(self.batch))
            })
        {
            return Err(Error("vision.batchUnsupported".into()));
        }
        self.selection.delivered_runs = self.selection.delivered_runs.saturating_add(1);
        Ok(output)
    }

    fn observe_ok(selection: &mut super::selection::BackendSelectionReport) {
        selection.native_runs = selection.native_runs.saturating_add(1);
        selection.last_native_run_succeeded = Some(true);
        // 原生执行观察独立于后续输出预算和交付成功。
        super::runtime::executed(selection.selected.map_or(0, |target| target.backend));
    }

    fn observe_err(selection: &mut super::selection::BackendSelectionReport, error: &ort::Error) {
        selection.native_failures = selection.native_failures.saturating_add(1);
        selection.last_native_run_succeeded = Some(false);
        let code: ort::sys::OrtErrorCode = error.code().into();
        selection.last_native_error_code = Some(code as i32);
    }

    /// `expected`：本次实际输入的首轴（含动态批 N）。输出首轴须与之对照——
    /// 固定轴模型 N==batch，动态轴模型 N 为合批项数；None（异常无首轴）跳过对照。
    fn extract_outputs(
        batch: u32,
        expected: Option<i64>,
        selection: &mut super::selection::BackendSelectionReport,
        result: ort::session::SessionOutputs<'_>,
        output_budget: usize,
    ) -> Result<Vec<TensorData>> {
        let mut remaining = output_budget;
        let mut output = Vec::new();
        for (name, value) in result.iter() {
            let spec = info(name, value.dtype())?;
            let bytes = byte_count(spec.dtype, &spec.shape)?;
            let allocated = bytes
                .checked_next_multiple_of(8)
                .ok_or_else(|| Error("sdk.resourceExhausted".into()))?;
            remaining = remaining
                .checked_sub(allocated)
                .ok_or_else(|| Error("sdk.resourceExhausted".into()))?;
            let tensor = value
                .downcast_ref::<ort::value::DynTensorValueType>()
                .map_err(|_| Error("vision.ioUnsupported".into()))?;
            if !tensor.memory_info().is_cpu_accessible() {
                return Err(Error("vision.ioUnsupported".into()));
            }
            let raw = unsafe { std::slice::from_raw_parts(tensor.data_ptr().cast(), bytes) };
            output.push(TensorData::new(spec, raw)?);
        }
        if batch != 0
            && expected.is_some()
            && output
                .iter()
                .any(|v| v.info.shape.first() != expected.as_ref())
        {
            return Err(Error("vision.batchUnsupported".into()));
        }
        selection.delivered_runs = selection.delivered_runs.saturating_add(1);
        Ok(output)
    }
}

/// ORT 候选的 IO 规格提取：先拒绝超出SDK合同的数量，再复制名称与形状；原生会话内存另计。
fn matches_profile_io(
    inputs: &[TensorInfo],
    outputs: &[TensorInfo],
    profile: &profiles::Profile,
    configured: bool,
) -> bool {
    let matches = |actual: &[TensorInfo], expected: &[profiles::TensorSpec], allow_i64| {
        actual.len() == expected.len()
            && expected.iter().all(|spec| {
                actual.iter().any(|port| {
                    port.name == spec.name
                        && (port.dtype == 0 || (allow_i64 && port.dtype == 2))
                        && port.shape.len() == spec.shape.len()
                        && port
                            .shape
                            .iter()
                            .copied()
                            .zip(&spec.shape)
                            .all(|(dim, size)| {
                                if configured {
                                    dim == *size as i64
                                } else if *size == 0 {
                                    // Existing dynamic profiles also allow a fixed single frame.
                                    dim < 0 || dim == 1
                                } else {
                                    dim == *size as i64 || dim < 0
                                }
                            })
                })
            })
    };
    matches(
        inputs,
        &profile.inputs,
        profile.task == profiles::Task::TextEncoder,
    ) && matches(outputs, &profile.outputs, false)
}

fn ort_io_and_batch(
    session: &Session,
    configured: bool,
) -> Result<(Vec<TensorInfo>, Vec<TensorInfo>, u32)> {
    let io_error = |error| {
        if configured {
            profiles::configuration::rejected("tensorContractMismatch")
        } else {
            error
        }
    };
    if session.inputs().is_empty()
        || session.outputs().is_empty()
        || session.inputs().len() > 32
        || session.outputs().len() > 32
    {
        return Err(io_error(Error("vision.ioUnsupported".into())));
    }
    let inputs = session
        .inputs()
        .iter()
        .map(|v| info(v.name(), v.dtype()).map_err(io_error))
        .collect::<Result<Vec<_>>>()?;
    let outputs = session
        .outputs()
        .iter()
        .map(|v| info(v.name(), v.dtype()).map_err(io_error))
        .collect::<Result<Vec<_>>>()?;
    let batch = super::batch::from_session(session, &inputs, &outputs)?;
    Ok((inputs, outputs, batch))
}

#[cfg(test)]
mod tensor_tests {
    use super::*;
    #[test]
    fn numerical_shape_and_byte_contract_precedes_native_copy() {
        let spec = TensorInfo {
            name: "x".into(),
            dtype: 0,
            shape: vec![-1],
        };
        let mut tensor = TensorData::new(
            TensorInfo {
                shape: vec![65],
                ..spec.clone()
            },
            &[0; 260],
        )
        .unwrap();
        assert!(
            validate_input_data(std::slice::from_ref(&spec), std::slice::from_ref(&tensor)).is_ok()
        );
        tensor.info.shape[0] = 1;
        assert_eq!(
            validate_input_data(std::slice::from_ref(&spec), &[tensor])
                .unwrap_err()
                .0,
            "vision.inputBytesMismatch"
        );
        assert_eq!(byte_count(2, &[]).unwrap(), 8);
        assert!(byte_count(0, &[i64::MAX, i64::MAX]).is_err());
        assert!(byte_count(0, &[0]).is_err());
    }
}

#[cfg(test)]
mod rknn_gate_tests {
    use super::*;
    use crate::sdk::selection::{BackendSelectionPolicy, BackendTarget};
    fn policy(backend: u32) -> BackendSelectionPolicy {
        policy_of(&[backend], false)
    }
    fn policy_of(backends: &[u32], allow_fallback: bool) -> BackendSelectionPolicy {
        BackendSelectionPolicy {
            priority: backends
                .iter()
                .map(|backend| BackendTarget {
                    backend: *backend,
                    device_id: 0,
                })
                .collect(),
            allow_fallback,
            budget_ms: 1500,
            device: None,
            cpu_idle_stop: false,
        }
    }
    #[test]
    fn rknn_candidate_is_deterministically_rejected_with_not_supported() {
        // ABI 2.1 过渡口径：引擎批次未落地，选 backend=5 确定性拒绝，错误键
        // sdk.notSupported（FFI error() 映射为 AM_ERR_SDK_NOT_SUPPORTED=6），
        // 不落入 ORT 通配臂、不产生任何原生装载。
        let failure = Model::load_selected(ModelSource::Memory(&[]), None, &policy(5), 2)
            .map(|_| ())
            .unwrap_err();
        assert_eq!(failure.error.0, "sdk.notSupported");
        let attempts = &failure.report.attempts;
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0].stage, "engine");
        assert!(attempts[0].error.as_deref() == Some("sdk.notSupported"));
    }
    #[test]
    fn existing_backend_failure_does_not_report_not_supported() {
        // 负向：既有后端（OV 原生缺运行库）保持 backendStrictUnavailable，不误返 6。
        let failure = Model::load_selected(ModelSource::Memory(&[]), None, &policy(4), 2)
            .map(|_| ())
            .unwrap_err();
        assert_eq!(failure.error.0, "vision.backendStrictUnavailable");
        assert_ne!(failure.error.0, "sdk.notSupported");
    }
    #[test]
    #[cfg(not(all(
        target_arch = "aarch64",
        any(target_os = "linux", target_os = "android")
    )))]
    fn rknn_only_candidates_reject_before_model_parsing() {
        // 仅 RKNN 候选在任何模型解析之前确定性拒绝：本质不是 ONNX 的字节（伪造
        // .rknn 头）也必须得 sdk.notSupported，而不是模型解析的 modelLoadFailed。
        let bytes: &[u8] = b"RKNN\x00\x01not-onnx-at-all";
        for allow_fallback in [false, true] {
            let failure = Model::load_selected(
                ModelSource::Memory(bytes),
                None,
                &policy_of(&[5], allow_fallback),
                2,
            )
            .map(|_| ())
            .unwrap_err();
            assert_eq!(failure.error.0, "sdk.notSupported");
            assert_eq!(failure.report.attempts.len(), 1);
            assert_eq!(failure.report.attempts[0].target.backend, 5);
            assert_eq!(failure.report.attempts[0].stage, "engine");
            assert_eq!(
                failure.report.attempts[0].error.as_deref(),
                Some("sdk.notSupported")
            );
            assert!(failure.report.selected.is_none());
            assert!(!failure.report.model_accepted);
        }
    }
    #[test]
    fn rknn_candidate_falls_through_to_next_candidate_when_fallback_allowed() {
        // [rknn, cpu]、allow_fallback=1：RKNN 失败（sdk.notSupported/engine）记入
        // attempts 后转下一候选；无 ORT 环境下 CPU 臂在 runtime 段如实失败，
        // 候选推进本身即断言面（选中 CPU 的语义由 selection 单测与真机门覆盖）。
        let failure =
            Model::load_selected(ModelSource::Memory(&[]), None, &policy_of(&[5, 0], true), 2)
                .map(|_| ())
                .unwrap_err();
        let attempts = &failure.report.attempts;
        assert_eq!(attempts.len(), 2);
        assert_eq!(attempts[0].target.backend, 5);
        assert_eq!(attempts[0].stage, "engine");
        assert_eq!(attempts[0].error.as_deref(), Some("sdk.notSupported"));
        assert_eq!(attempts[1].target.backend, 0);
        assert_ne!(failure.error.0, "sdk.notSupported");
        assert!(failure.report.selected.is_none());
    }
    #[test]
    fn rknn_with_fallback_denied_stops_at_first_candidate() {
        // allow_fallback=0：RKNN 失败即停，仍得 sdk.notSupported（FFI 映射 6）。
        let failure = Model::load_selected(
            ModelSource::Memory(&[]),
            None,
            &policy_of(&[5, 0], false),
            2,
        )
        .map(|_| ())
        .unwrap_err();
        assert_eq!(failure.error.0, "sdk.notSupported");
        assert_eq!(failure.report.attempts.len(), 1);
        assert_eq!(failure.report.attempts[0].stage, "engine");
    }
    #[test]
    fn legacy_single_backend_rknn_returns_not_supported() {
        // 旧式单后端入口 requested=5 不适用有序列表回退：严格与非严格同得 6。
        for strict in [false, true] {
            let error = Model::load(ModelSource::Memory(&[]), None, 5, strict, 2)
                .map(|_| ())
                .unwrap_err();
            assert_eq!(error.0, "sdk.notSupported");
        }
    }
}

#[cfg(test)]
mod validation_tests;
