use super::{error, lock, scheduler, state::State};
use am_sdk_support::{abi::*, args, context::Context, handles::Managed, Result};
use am_vision_core::sdk::{Model, ModelSource, TensorInfo};
use std::{
    any::Any,
    ffi::CString,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, RwLock,
    },
};

static MODEL_ID: AtomicU64 = AtomicU64::new(1);
pub struct ModelHandle {
    pub session: Mutex<Option<Model>>,
    pub selection: Mutex<Option<Arc<super::selection::Cached>>>,
    pub info: Info,
    pub state: Arc<State>,
    pub inflight: AtomicUsize,
    pub stopping: AtomicBool,
    pub busy: AtomicBool,
    pub policy: Mutex<am_realtime_policy_t>,
    pub permit: Mutex<Option<scheduler::ModelPermit>>,
    pub notify: Arc<super::notify::Notify>,
    /// 开放词汇词表快照（A1，§4.1）：bind 原子换代（写锁换 Arc），推理读锁快照——
    /// 在途请求用旧嵌入完成，新请求用新嵌入。
    pub vocab: RwLock<Arc<Option<am_vision_core::sdk::VocabEmbedding>>>,
    /// 池借出标记（§3.5a）：0=调用方所有；非 0=所属池句柄键——amv_model_close
    /// 据此拒绝直关借出分片，排空关闭仅经 amv_pool_close。
    pub pool: AtomicUsize,
    /// 会话 CUDA ordinal 的无锁镜像（F03）：级联快照路径不得取 session 锁
    ///（GPU 级联测试形态在持有 session 锁下提交——内存记账冻结会话），GPU
    /// 管线定向经此读取；加载时从 Model::cuda_ordinal 定值，运行期不变。
    pub cuda_ordinal: AtomicU32,
}
impl Managed for ModelHandle {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn request_close(&self) {
        self.stopping.store(true, Ordering::Release);
        self.notify.stop();
        if let Ok(mut records) = self.state.records.lock() {
            for r in records.values_mut() {
                if r.model == self.info.key.load(Ordering::Acquire) {
                    r.canceled = true;
                    r.result = None;
                }
            }
        }
        scheduler::wake();
    }
    fn drained(&self) -> bool {
        self.inflight.load(Ordering::Acquire) == 0 && self.notify.drained()
    }
    fn close_resources(&self) {
        self.notify.join();
        // 攒批登记随模型收尾回收；仍在窗的兜底项按关闭语义逐项收口。
        scheduler::batching_release(self);
        if let Ok(mut slots) = self.state.swap_slots.lock() {
            if slots.get(&0) == Some(&self.info.key.load(Ordering::Acquire)) {
                slots.remove(&0);
            }
        }
        if let Ok(mut cache) = self.selection.lock() {
            cache.take();
        }
        if let Ok(mut session) = self.session.lock() {
            session.take();
        }
        // 先释放ORT会话，再归还线程配额并停止最后一组工作线程。
        if let Ok(mut permit) = self.permit.lock() {
            permit.take();
        }
    }
}
impl Drop for ModelHandle {
    fn drop(&mut self) {
        self.state.models.fetch_sub(1, Ordering::AcqRel);
    }
}
pub struct Io {
    name: CString,
    shape: Vec<i64>,
    min: Vec<i64>,
    max: Vec<i64>,
}
pub struct Info {
    pub key: AtomicUsize,
    pub uid: u64,
    pub profile: CString,
    pub profile_configuration: Option<Arc<am_vision_core::profiles::Configuration>>,
    pub mode: u32,
    pub actual: u32,
    pub device: CString,
    pub fallback_reason: Option<CString>,
    pub native_batch: u32,
    input_owners: Vec<Io>,
    output_owners: Vec<Io>,
    pub inputs: Vec<am_io_spec_t>,
    pub input_specs: Vec<TensorInfo>,
    pub outputs: Vec<am_io_spec_t>,
}
// 所有指针只指向本拥有者的堆缓冲；构造后不移动缓冲、不改元数据。
unsafe impl Send for Info {}
unsafe impl Sync for Info {}
mod metadata;
use metadata::{clone_specs, ios};
impl Info {
    pub fn value(&self) -> am_model_info_t {
        let _ = (&self.input_owners, &self.output_owners);
        am_model_info_t {
            identity: am_model_identity_t {
                model_uid: self.uid,
                model_version: 1,
                profile_id: self.profile.as_ptr(),
            },
            load_mode: self.mode,
            input_count: self.inputs.len() as u32,
            output_count: self.outputs.len() as u32,
            inputs: self.inputs.as_ptr(),
            outputs: self.outputs.as_ptr(),
            native_batch: self.native_batch,
            execution: self.execution(),
            ..Default::default()
        }
    }
}
impl Info {
    pub fn execution(&self) -> am_backend_actual_t {
        am_backend_actual_t {
            actual: self.actual,
            device_utf8: self.device.as_ptr(),
            subgraph_cpu_nodes: if self.actual == 0 { 0 } else { -1 },
            fallback_reason_utf8: self
                .fallback_reason
                .as_ref()
                .map_or(std::ptr::null(), |s| s.as_ptr()),
        }
    }
}
impl ModelHandle {
    pub fn refresh_selection(&self, model: &Model) {
        if let Ok(cache) = self.selection.lock() {
            if let Some(cache) = cache.as_ref() {
                cache.refresh(model.selection_report());
            }
        }
    }
}
pub unsafe fn load(
    ctx: usize,
    mode: u32,
    profile: *const std::ffi::c_char,
    backend: *const am_backend_policy_t,
    threads: u32,
    source: ModelSource<'_>,
) -> Result<usize> {
    unsafe { load_inner(ctx, mode, profile, backend, threads, source, LoadKind::Bind) }
}
pub unsafe fn load_selected(
    ctx: usize,
    mode: u32,
    profile: *const std::ffi::c_char,
    threads: u32,
    source: ModelSource<'_>,
    policy: &am_vision_core::sdk::selection::BackendSelectionPolicy,
    attempt: &super::selection::Attempt,
) -> Result<usize> {
    unsafe {
        load_inner(
            ctx,
            mode,
            profile,
            std::ptr::null(),
            threads,
            source,
            LoadKind::Selected(policy, attempt),
        )
    }
}
pub(super) unsafe fn load_for_swap(
    ctx: usize,
    mode: u32,
    profile: *const std::ffi::c_char,
    backend: *const am_backend_policy_t,
    threads: u32,
    source: ModelSource<'_>,
) -> Result<usize> {
    unsafe { load_inner(ctx, mode, profile, backend, threads, source, LoadKind::Swap) }
}
/// 池分片加载（§3.5a）：资源记账仍挂 ctx，登记父级为池句柄（级联关闭/销毁
/// 子先父后），不占用 swap 槽位。
pub(super) unsafe fn load_shard(
    ctx: usize,
    pool: usize,
    mode: u32,
    profile: *const std::ffi::c_char,
    backend: *const am_backend_policy_t,
    threads: u32,
    source: ModelSource<'_>,
) -> Result<usize> {
    unsafe {
        load_inner(
            ctx,
            mode,
            profile,
            backend,
            threads,
            source,
            LoadKind::Pool(pool),
        )
    }
}

enum LoadKind<'a> {
    Bind,
    Swap,
    Pool(usize),
    Selected(
        &'a am_vision_core::sdk::selection::BackendSelectionPolicy,
        &'a super::selection::Attempt,
    ),
}

fn load_error(ctx: usize, failure: am_vision_core::Error) -> i32 {
    let detail = failure
        .0
        .strip_prefix("vision.profileUnsupported|profileConfig.");
    if let Some(detail) = detail {
        am_sdk_support::diagnostics::record(
            crate::domain(),
            ctx,
            AM_ERR_VISION_PROFILE_UNSUPPORTED,
            am_sdk_support::diagnostics::Detail {
                message: super::intern_detail(detail),
                source: c"vision.profile.config",
                fault_class: AM_FAULT_NONE as u32,
            },
        );
    }
    error(failure)
}

unsafe fn load_inner(
    ctx: usize,
    mode: u32,
    profile: *const std::ffi::c_char,
    backend: *const am_backend_policy_t,
    threads: u32,
    source: ModelSource<'_>,
    kind: LoadKind<'_>,
) -> Result<usize> {
    let (selected, bind_slot, parent) = match kind {
        LoadKind::Selected(policy, attempt) => (Some((policy, attempt)), false, ctx),
        LoadKind::Bind => (None, true, ctx),
        LoadKind::Swap => (None, false, ctx),
        LoadKind::Pool(parent) => (None, false, parent),
    };
    am_sdk_support::callbacks::reject_reentry()?;
    let active = crate::domain().active(ctx)?;
    let context = active.data::<Context>()?;
    if mode > AM_LOAD_RAW {
        return Err(AM_ERR_SDK_INVALID_ARGUMENT);
    }
    let profile = if mode == AM_LOAD_PROFILE {
        if profile.is_null() {
            return Err(AM_ERR_VISION_PROFILE_REQUIRED);
        }
        Some(unsafe { args::string(profile) }?)
    } else {
        None
    };
    let policy = if backend.is_null() {
        am_backend_policy_t::default()
    } else {
        unsafe { args::read(backend, std::mem::size_of::<am_backend_policy_t>()) }?
    };
    let cuda_fp32 = policy.strict == AM_BACKEND_STRICT_CUDA_FP32;
    if policy.requested > 5
        || policy.strict > AM_BACKEND_STRICT_CUDA_FP32
        || (cuda_fp32 && policy.requested != AM_BACKEND_CUDA as u32)
    {
        return Err(AM_ERR_SDK_INVALID_ARGUMENT);
    }
    let has_rknn = selected.as_ref().map_or(policy.requested == 5, |(p, _)| {
        p.priority.iter().any(|t| t.backend == 5)
    });
    if !(has_rknn && am_vision_core::sdk::runtime::rknn_supported()) {
        let runtime = context
            .runtime_dirs
            .iter()
            .map(|p| Path::new(p).join(am_vision_core::sdk::runtime::library_name()))
            .find(|p| p.is_file())
            .ok_or(AM_ERR_VISION_RUNTIME_MISSING)?;
        am_vision_core::sdk::initialize(&runtime).map_err(error)?;
    }
    // E1：每次模型加载重扫 runtime_dirs（首次登记优先），并清零上次 OV 失败详情。
    am_vision_core::sdk::runtime::note_openvino_dirs(&context.runtime_dirs);
    am_vision_core::sdk::runtime::clear_openvino_load_failure();
    // RKNN 候选失败详情同口径清零，保证 last_error 详情只反映本次加载。
    am_vision_core::sdk::runtime::clear_rknn_failure();
    let state = State::get(ctx)?;
    let limits = *lock(&context.limits)?;
    let budget = context.thread_budget.ok_or(AM_ERR_SDK_INTERNAL_ERROR)?;
    let threads = if threads == 0 {
        budget.default_intra()
    } else {
        threads
    };
    if threads == 0 || threads > budget.total {
        // 参数类失败附字段与合法区间（P1-6）；经对象级 last_error 通道下发。
        am_sdk_support::diagnostics::record(
            crate::domain(),
            ctx,
            AM_ERR_SDK_LIMIT_OUT_OF_RANGE,
            am_sdk_support::diagnostics::Detail {
                message:
                    c"intra_threads out of range: valid 1..=total_thread_budget (0=SDK default)",
                source: c"vision.model.load",
                fault_class: 0,
            },
        );
        return Err(AM_ERR_SDK_LIMIT_OUT_OF_RANGE);
    }
    let old = state.models.fetch_add(1, Ordering::AcqRel);
    if old >= limits.max_models as usize {
        state.models.fetch_sub(1, Ordering::AcqRel);
        return Err(AM_ERR_SDK_RESOURCE_EXHAUSTED);
    }
    let extra = threads as usize - 1
        + if selected.is_none() && policy.requested == AM_BACKEND_OPENVINO as u32 {
            threads as usize
        } else {
            0
        };
    let mut permit = match scheduler::reserve_model(budget, extra) {
        Ok(p) => p,
        Err(e) => {
            state.models.fetch_sub(1, Ordering::AcqRel);
            return Err(e);
        }
    };
    let model = if let Some((selected_policy, attempt)) = selected {
        match Model::load_selected_admitted(
            source,
            profile.as_deref(),
            selected_policy,
            threads as usize,
            &context.runtime_dirs,
            |target| {
                let extra = threads as usize - 1
                    + if target.backend == AM_BACKEND_OPENVINO as u32 {
                        threads as usize
                    } else {
                        0
                    };
                permit.set_extra(extra).map_err(|code| {
                    am_vision_core::Error(if code == AM_ERR_SDK_RESOURCE_EXHAUSTED {
                        "sdk.resourceExhausted".into()
                    } else {
                        "sdk.internalError".into()
                    })
                })
            },
        ) {
            Ok(model) => attempt.record(model.selection_report()).map(|()| model),
            Err(failure) => attempt
                .record(&failure.report)
                .and_then(|()| Err(load_error(ctx, failure.error))),
        }
    } else {
        Model::load_with_precision(
            source,
            profile.as_deref(),
            policy.requested,
            policy.strict != 0,
            threads as usize,
            cuda_fp32,
            Some(&context.runtime_dirs),
        )
        .map_err(|failure| load_error(ctx, failure))
    };
    let model = match model {
        Ok(m) => m,
        Err(e) => {
            state.models.fetch_sub(1, Ordering::AcqRel);
            drop(permit);
            // P0-1/P1-6：原生引擎候选失败详情（检测版本/期望线）进 ctx 的 last_error，
            // 接入方不看源码即可定位；详情仅在本次加载真实走过 OV 路径时存在。
            if e == AM_ERR_VISION_BACKEND_STRICT_UNAVAILABLE {
                if let Some(detail) = am_vision_core::sdk::runtime::openvino_load_failure() {
                    am_sdk_support::diagnostics::record(
                        crate::domain(),
                        ctx,
                        e,
                        am_sdk_support::diagnostics::Detail {
                            message: super::intern_detail(&detail),
                            source: c"vision.backend.openvino-native",
                            fault_class: AM_FAULT_NONE as u32,
                        },
                    );
                }
            } else {
                if let Some(detail) = am_vision_core::sdk::runtime::rknn_failure() {
                    am_sdk_support::diagnostics::record(
                        crate::domain(),
                        ctx,
                        e,
                        am_sdk_support::diagnostics::Detail {
                            message: super::intern_detail(&detail),
                            source: c"vision.backend.rknn",
                            fault_class: AM_FAULT_NONE as u32,
                        },
                    );
                }
            }
            return Err(e);
        }
    };
    let info_result = (|| {
        let selection = selected.map(|(_, a)| a.model_cache(&state)).transpose()?;
        let (input_owners, inputs) = ios(&model.inputs, model.native_batch())?;
        let (output_owners, outputs) = ios(&model.outputs, model.native_batch())?;
        Ok((
            Info {
                key: AtomicUsize::new(0),
                uid: MODEL_ID.fetch_add(1, Ordering::Relaxed),
                profile: CString::new(profile.unwrap_or_default())
                    .map_err(|_| AM_ERR_SDK_INVALID_ARGUMENT)?,
                profile_configuration: model.configuration.clone(),
                mode,
                actual: model.actual_backend,
                // 设备标签由核心层 selection 结果回填（CUDA:{ordinal}/DML[:{dxgi}]/
                // OpenVINO:{CPU|GPU}）——v0.8 修正 DML 误写 "CPU" 与 E1 缺标签。
                device: CString::new(model.device_label.clone())
                    .map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?,
                fallback_reason: if model.fallback {
                    Some(
                        CString::new(if selected.is_some() {
                            model
                                .selection_report()
                                .attempts
                                .iter()
                                .find_map(|v| v.error.as_deref())
                                .unwrap_or("vision.backendStrictUnavailable")
                        } else {
                            "vision.backendStrictUnavailable"
                        })
                        .map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?,
                    )
                } else {
                    None
                },
                native_batch: model.native_batch(),
                input_owners,
                output_owners,
                inputs,
                input_specs: clone_specs(&model.inputs)?,
                outputs,
            },
            selection,
        ))
    })();
    let (info, selection) = match info_result {
        Ok(v) => v,
        Err(e) => {
            // 元数据构造失败也先结束原生会话，再归还模型与线程额度。
            drop(model);
            state.models.fetch_sub(1, Ordering::AcqRel);
            drop(permit);
            return Err(e);
        }
    };
    // F03：ordinal 无锁镜像先取（model 即将 move 进 session 锁）。
    let cuda_ordinal = model.cuda_ordinal;
    let handle = Arc::new(ModelHandle {
        session: Mutex::new(Some(model)),
        selection: Mutex::new(selection),
        info,
        state: state.clone(),
        inflight: AtomicUsize::new(0),
        stopping: AtomicBool::new(false),
        busy: AtomicBool::new(false),
        policy: Mutex::new(am_realtime_policy_t {
            max_inflight: limits.realtime_max_inflight,
            replace_oldest: 1,
            slot_count: 1,
            fair_round_robin: 1,
            ..Default::default()
        }),
        permit: Mutex::new(Some(permit)),
        notify: Arc::default(),
        vocab: RwLock::new(Arc::new(None)),
        pool: AtomicUsize::new(0),
        cuda_ordinal: AtomicU32::new(cuda_ordinal),
    });
    let key = crate::domain().insert(parent, handle.clone())?;
    handle.info.key.store(key, Ordering::Release);
    if bind_slot {
        if let Ok(mut slots) = state.swap_slots.lock() {
            slots.insert(0, key);
        }
    }
    Ok(key)
}
#[cfg(test)]
impl Info {
    pub(crate) fn stub() -> Info {
        Info {
            key: AtomicUsize::new(0),
            uid: MODEL_ID.fetch_add(1, Ordering::Relaxed),
            profile: CString::new("swap-stub").unwrap(),
            profile_configuration: None,
            mode: AM_LOAD_RAW,
            actual: 0,
            device: CString::new("CPU").unwrap(),
            fallback_reason: None,
            native_batch: 1,
            input_owners: Vec::new(),
            output_owners: Vec::new(),
            inputs: Vec::new(),
            input_specs: Vec::new(),
            outputs: Vec::new(),
        }
    }
}
