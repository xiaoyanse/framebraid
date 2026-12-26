use super::super::results::{CascadeData, ResidentPayload};
use super::*;
use am_vision_core::profiles::{self, ImageMapping, Options, TensorView};
use am_vision_core::sdk::{self, cascade, pixels::Pixels};
use std::{ffi::CString, time::Duration};
pub(super) fn worker(engine: Arc<Engine>) {
    loop {
        storage::purge_contexts(&engine);
        let mut pruned_later;
        let job = {
            let mut data = match engine.data.lock() {
                Ok(d) => d,
                Err(_) => return,
            };
            if engine.stop.load(Ordering::Acquire) {
                return;
            }
            // 攒批窗口触发（凑满/截止/关闭排空）在选队前搬入执行队列；
            // 剪除项的收口延迟到域锁外（finish 锁序与正常执行完成一致）。
            let outcome = batching::tick(std::time::Instant::now());
            for job in outcome.jobs {
                data.queue.push_back(job);
            }
            pruned_later = outcome.pruned;
            let available = |job: &Job| {
                job.model.data::<ModelHandle>().is_ok_and(|m| {
                    !m.busy.load(Ordering::Acquire)
                        && m.state.running.load(Ordering::Acquire) < job.parallel
                })
            };
            let chosen = data
                .queue
                .iter()
                .position(|j| {
                    available(j)
                        && j.model.data::<ModelHandle>().is_ok_and(|m| {
                            m.policy.lock().is_ok_and(|p| p.fair_round_robin == 0)
                                || data.last
                                    != Some((m.info.key.load(Ordering::Acquire), j.params.slot_key))
                        })
                })
                .or_else(|| data.queue.iter().position(available));
            if let Some(index) = chosen {
                let Some(job) = data.queue.remove(index) else {
                    continue;
                };
                if let Ok(m) = job.model.data::<ModelHandle>() {
                    m.busy.store(true, Ordering::Release);
                    m.state.running.fetch_add(1, Ordering::AcqRel);
                    data.last = Some((m.info.key.load(Ordering::Acquire), job.params.slot_key));
                }
                Some((job, false))
            } else {
                let mut contended = false;
                // 普通高频提交不查records；取消/替换/关闭才触发额外扫描。
                let retired = data
                    .retirement_pending
                    .then(|| {
                        data.queue.iter().position(|job| match retired::check(job) {
                            Some(value) => value,
                            None => {
                                contended = true;
                                false
                            }
                        })
                    })
                    .flatten();
                if let Some(index) = retired {
                    data.queue.remove(index).map(|job| (job, true))
                } else {
                    if !contended {
                        data.retirement_pending = false;
                    }
                    // records仅try_lock，避免与准入的records→域锁形成锁序反转。
                    // 攒批开窗截止时间缩短睡眠，保证窗口及时触发。
                    let delay = if contended {
                        1
                    } else {
                        batching::next_deadline()
                            .and_then(|d| {
                                d.checked_duration_since(std::time::Instant::now())
                                    .map(|remaining| remaining.as_millis() as u64)
                            })
                            .map(|ms| ms.min(50))
                            .unwrap_or(50)
                    };
                    let _ = engine.wake.wait_timeout(data, Duration::from_millis(delay));
                    None
                }
            }
        };
        batching::finish_pruned(std::mem::take(&mut pruned_later));
        if let Some((job, retired)) = job {
            if retired {
                retired::release(job);
            } else {
                execute(job, &engine);
            }
            engine.wake.notify_all();
        }
    }
}
fn execute(job: Job, engine: &Engine) {
    let Job {
        model: entry,
        input,
        id,
        params,
        mut _admissions,
        exec_charges,
        parallel: _,
    } = job;
    // B1.2 执行错峰：非零执行份额批持槽至执行完成（补账在槽内完成，挂起
    // 份额照常先行入账）；零份额批不进互斥窗口。批 E 分期计费的补账与
    // 失败收口（逐项回执+在途归还，不静默绕过护栏、不留部分入账）在
    // exec_stage::enter 内聚拢；Err=已整笔收口。
    let _exec_slot =
        match super::exec_stage::enter(&entry, &input, id, &mut _admissions, &exec_charges) {
            Err(_) => return,
            Ok(slot) => slot,
        };
    let mut input = match input {
        Payload::Single(input) => input,
        Payload::Native {
            inputs,
            ids,
            params: per_item,
        } => {
            native_execution::execute(entry, engine, inputs, ids, per_item, _admissions);
            return;
        }
    };
    let Ok(model) = entry.data::<ModelHandle>() else {
        return;
    };
    let state = &model.state;
    let canceled = lock(&state.records)
        .map(|mut records| {
            records.get_mut(&id).is_none_or(|r| {
                if r.canceled || r.state >= AM_REQ_DONE as u32 {
                    true
                } else {
                    r.state = AM_REQ_RUNNING as u32;
                    r.started = am_sdk_support::clock::monotonic_ms();
                    false
                }
            })
        })
        .unwrap_or(true);
    let result = if canceled || model.stopping.load(Ordering::Acquire) {
        Err(AM_ERR_SDK_HANDLE_CLOSED)
    } else {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(model, &mut input, id, params)
        }))
        .unwrap_or(Err(AM_ERR_SDK_INTERNAL_ERROR))
    };
    // 终态前释放输入保留引用，取消意图不提前释放仍在运行的平面。
    drop(input);
    drop(_admissions);
    finish(model, id, result);
    // busy/running/inflight 清除必须在域锁内：派发扫描（worker 持域锁）对
    // busy/running 无锁读，域锁外清除会让一次扫描中段翻转可用性视图，公平
    // 轮转选中非队头作业（#156 完成顺序偶发偏离的根因）。
    {
        let _data = engine
            .data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        model.inflight.fetch_sub(1, Ordering::AcqRel);
        state.running.fetch_sub(1, Ordering::AcqRel);
        model.busy.store(false, Ordering::Release);
    }
    state.changed.notify_all();
}

pub(super) fn finish(model: &ModelHandle, id: u64, result: Result<Arc<ResultBuffer>>) {
    let state = &model.state;
    let mut terminal = None;
    if let Ok(mut records) = state.records.lock() {
        if let Some(r) = records.get_mut(&id) {
            if r.state < AM_REQ_DONE as u32 {
                let now = am_sdk_support::clock::monotonic_ms();
                r.finished = now;
                if r.state == AM_REQ_RUNNING as u32 {
                    state.metrics.executed.fetch_add(1, Ordering::AcqRel);
                    state.metrics.exec_ms.fetch_add(
                        now.saturating_sub(r.started).max(0) as u64,
                        Ordering::AcqRel,
                    );
                    state.metrics.queue_wait.fetch_add(
                        r.started.saturating_sub(r.created).max(0) as u64,
                        Ordering::AcqRel,
                    );
                }
                let ttl = state
                    .context()
                    .ok()
                    .and_then(|c| {
                        c.data::<Context>().ok().and_then(|c| {
                            c.queues
                                .lock()
                                .ok()
                                .map(|q| q[AM_Q_RESULTS as usize].ttl_ms)
                        })
                    })
                    .unwrap_or(0);
                r.expires = now + ttl as i64;
                if r.canceled || model.stopping.load(Ordering::Acquire) {
                    r.state = AM_REQ_CANCELED as u32;
                } else {
                    match result {
                        Ok(output) => {
                            r.state = AM_REQ_DONE as u32;
                            r.result = Some(output);
                        }
                        Err(code) => {
                            r.state = AM_REQ_FAILED as u32;
                            r.code = code;
                            r.fault_class = super::super::state::request_fault_class(code);
                            state.metrics.failed.fetch_add(1, Ordering::AcqRel);
                        }
                    }
                }
                terminal = Some(r.state);
            }
        }
    }
    if let Some(terminal) = terminal {
        model.notify.enqueue(model, id, terminal);
    }
    state.changed.notify_all();
}
fn run_gpu(
    model: &ModelHandle,
    session: &mut am_vision_core::sdk::Model,
    frame: &mut super::super::input::GpuFrame,
    id: u64,
    params: am_infer_params_t,
    assoc: Option<am_frame_assoc_t>,
) -> Result<Arc<ResultBuffer>> {
    // 接受段（capture）已同步完成互操作搬运与预处理（批 C 落实 §3.3a"GPU
    // 预处理在接受段同步完成"）；此处消费设备侧产物。CUDA 臂=ORT 设备张量
    // 绑定（词汇注入经 CPU 内存第二输入）；OV 臂=remote 双平面张量（接受段
    // 已拒绝双输入亲和档案，无注入面）。
    let (binding, transform): (
        Option<&mut am_vision_core::gpu::iobinding::InferenceInput>,
        am_vision_core::sdk::ImageTransform,
    ) = match frame {
        super::super::input::GpuFrame::Cuda { binding, transform } => (Some(binding), *transform),
        super::super::input::GpuFrame::Ov { frame } => (None, frame.transform),
    };
    // 批 B 词汇注入（GPU 直传）：快照/组装复用 vocab_injection 共享段，嵌入
    // 张量按 CPU 内存绑定第二输入（H2D 每次注入由 ORT 异步搬运、run 前
    // synchronize_inputs 收口，首版无设备侧缓存）；未绑定双输入档案报
    // vocabNotBound 与 CPU 路径同码，单输入模型零影响。
    let injected = vocab_injection(model, session)?;
    let vocab_layout = injected.as_ref().map(|(_, l)| l);
    if let (Some(binding), Some((vocab, _))) = (binding, injected.as_ref()) {
        binding.bind_vocab(vocab).map_err(error)?;
        // ORT 绑定输入到 CUDA EP 的搬运是异步排队的（OrtSynchronizeBoundInputs
        // 的存在即为此）：images 为 device 张量无搬运，vocab 是 CPU 内存绑定
        // 有 H2D——run 前显式同步，否则 EP 执行流与搬运流时序不确定。
        binding.binding.synchronize_inputs().map_err(|e| {
            error(am_vision_core::Error(format!(
                "vision.inferenceFailed|vocab输入同步|{e}"
            )))
        })?;
    }
    let ctx = model.state.context()?;
    let context = ctx.data::<Context>()?;
    let limits = *lock(&context.limits)?;
    let mapping = am_vision_core::sdk::ImageTransform {
        width: transform.width,
        height: transform.height,
        dst_w: transform.dst_w,
        dst_h: transform.dst_h,
        scale_x: transform.scale_x,
        scale_y: transform.scale_y,
        crop_x: 0,
        crop_y: 0,
        left: transform.left,
        top: transform.top,
    };
    // 设备驻留形态分派（§3.6a ABI 1.9）：device_resident_outputs=1 时输出
    // 重绑 CUDA 后免回读交付（OV 臂已在 capture 段显式拒绝；非 GPU 帧/张量/
    // 级联入口在 submit 段拒绝）。
    if params.device_resident_outputs != 0 {
        return run_gpu_resident(model, session, frame, id, params, assoc, &limits, &mapping);
    }
    let queue_bytes = lock(&context.queues)?[AM_Q_RESULTS as usize].max_bytes;
    let available = limits
        .result_budget_bytes
        .min(queue_bytes)
        .saturating_sub(model.state.usage.bytes.load(Ordering::Acquire) as u64)
        as usize;
    // 批 D：亲和头档案单帧输出估计（vocab 布局驱动）替代符号维输出的全预算
    // 口径（outputs_bytes 对符号维形状积溢出回落 available）。
    let raw_bytes = session
        .profile
        .zip(vocab_layout)
        .and_then(|(p, l)| am_vision_core::sdk::vocab::affinity_row_bytes(p, l))
        .unwrap_or_else(|| outputs_bytes(&session.outputs, available));
    let max_det = if params.max_det == 0 {
        300
    } else {
        params.max_det as usize
    };
    let mask_bytes = if session
        .profile
        .is_some_and(|p| p.task == profiles::Task::Segment)
    {
        (mapping.width as usize).div_ceil(8) * mapping.height as usize * max_det
    } else {
        0
    };
    let reserve = raw_bytes
        .saturating_add(mask_bytes)
        .saturating_add(512 * 1024)
        .min(available);
    if reserve == 0 || raw_bytes > reserve {
        return Err(AM_ERR_SDK_RESOURCE_EXHAUSTED);
    }
    let charge = model.state.charge(reserve)?;
    let start = am_sdk_support::clock::monotonic_ms();
    // 执行臂分派：CUDA=run_gpu（ORT IoBinding）；OV remote=按帧绑定双平面
    // 张量推理（预处理图融合在编译产物内）。输出两臂同构（Vec<TensorData>）。
    let executed = match frame {
        super::super::input::GpuFrame::Cuda { binding, .. } => session.run_gpu(binding, reserve),
        super::super::input::GpuFrame::Ov { frame } => session
            .run_ov_remote(frame, reserve)
            .inspect_err(|e| record_remote_exec_detail(model, &e.0)),
    };
    model.refresh_selection(session);
    let raw = executed.map_err(error)?;
    let prediction = decode_prediction(
        session,
        &raw,
        &mapping,
        params,
        max_det,
        reserve,
        raw_bytes,
        vocab_layout,
    )?;
    let mut prediction = prediction;
    // device_filter 交付过滤（§3.6a 非驻留语义：对解码去重后的实例应用同谓词；
    // 驻留形态的候选计数另见 device_filter_count——两形态计数不可互换比较）。
    if params.device_filter.enabled != 0 {
        apply_host_filter(&mut prediction, params.device_filter);
    }
    let end = am_sdk_support::clock::monotonic_ms();
    ResultBuffer::build(
        model,
        id,
        assoc,
        Some(mapping),
        raw,
        prediction,
        None,
        start,
        end,
        charge,
    )
}

/// 驻留形态执行（§3.6a ABI 1.9）：设备显存独立账本进账（预算按"=0 未
/// 设置→默认 64MiB"归一，超限 sdk.resourceExhausted 与结果包络超限同式）
/// → host 结构账小额预留（驻留数据字节不落 host 结果账）→ run_gpu_resident
/// （输出重绑 CUDA+引用计数句柄移出，零回读）→ device_filter 启用时 GPU
/// 侧阈值计数（内部只回读 4 字节计数张量）→ 驻留 ResultBuffer 组装（五类
/// 不解码，count 仅交付元数据）。
#[allow(clippy::too_many_arguments)]
fn run_gpu_resident(
    model: &ModelHandle,
    session: &mut am_vision_core::sdk::Model,
    frame: &mut super::super::input::GpuFrame,
    id: u64,
    params: am_infer_params_t,
    assoc: Option<am_frame_assoc_t>,
    limits: &am_limits_t,
    mapping: &am_vision_core::sdk::ImageTransform,
) -> Result<Arc<ResultBuffer>> {
    let binding = match frame {
        super::super::input::GpuFrame::Cuda { binding, .. } => binding,
        // OV 臂已在 capture 段显式拒绝；此处防御性兜底同码（不静默降级）。
        super::super::input::GpuFrame::Ov { .. } => return Err(AM_ERR_SDK_NOT_SUPPORTED),
    };
    let budget = match limits.device_resident_budget_bytes {
        0 => 67_108_864, // =0 未设置→默认 64MiB（am_limits 默认同值，§3.6a）
        value => value as usize,
    };
    let ctx_entry = model.state.context()?;
    let context = ctx_entry.data::<Context>()?;
    let queue_bytes = lock(&context.queues)?[AM_Q_RESULTS as usize].max_bytes;
    let available = limits
        .result_budget_bytes
        .min(queue_bytes)
        .saturating_sub(model.state.usage.bytes.load(Ordering::Acquire) as u64)
        as usize;
    if available < 4096 {
        return Err(AM_ERR_SDK_RESOURCE_EXHAUSTED);
    }
    let charge = model.state.charge((512 * 1024).min(available))?;
    let start = am_sdk_support::clock::monotonic_ms();
    let tensors = session.run_gpu_resident(binding).map_err(error)?;
    // 设备驻留字节按运行期实际张量进账（输出声明可含动态维，预估不可靠——
    // 与 host 路径 extract_outputs"执行期逐张量扣费、超额拒绝"同式：进账
    // 失败即整笔拒绝，产出的设备张量随 Drop 释放；CAS 保证账本不超限）。
    let resident_bytes = tensors
        .iter()
        .map(|t| t.byte_len().map_err(error))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .fold(0usize, |n, b| n.saturating_add(b));
    if resident_bytes == 0 {
        return Err(AM_ERR_VISION_IO_UNSUPPORTED);
    }
    // 进账先行：失败路径 device_charge Drop 自动出账（早期 return 同理）。
    let device_charge =
        super::super::state::charge_device_resident(&model.state.usage, resident_bytes, budget)?;
    // device_filter 计数（§3.6a：档案适用性已在 submit 段拒绝非 detect 头；
    // 零目标帧只发生 4 字节计数张量回读，输出本体零回读）。
    let detected_count = if params.device_filter.enabled != 0 {
        let mut filter = params.device_filter;
        if filter.min_confidence == 0.0 {
            filter.min_confidence = params.confidence_threshold;
        }
        device_filter_count(session, &tensors, filter)?
    } else {
        0
    };
    let end = am_sdk_support::clock::monotonic_ms();
    let task = resident_task_code(session);
    ResultBuffer::build_resident(
        model,
        id,
        assoc,
        Some(*mapping),
        ResidentPayload {
            tensors,
            detected_count,
            task,
            charge: device_charge,
        },
        start,
        end,
        charge,
    )
}

/// 驻留结果的档案任务码（五类出口不解码，task 仍按档案任务回填供调用方
/// 分型；RAW/无档案=GENERIC）。
fn resident_task_code(session: &am_vision_core::sdk::Model) -> u32 {
    session
        .profile
        .map_or(AM_TASK_GENERIC as u32, |p| match p.task {
            profiles::Task::Pose => AM_TASK_POSE as u32,
            profiles::Task::Detect => AM_TASK_DETECT as u32,
            profiles::Task::Classify => AM_TASK_CLASSIFY as u32,
            profiles::Task::Segment => AM_TASK_SEGMENT as u32,
            profiles::Task::Obb => AM_TASK_OBB as u32,
            _ => AM_TASK_GENERIC as u32,
        })
}

/// GPU 侧筛选计数（§3.6a device_filter 驻留形态）：检测头张量按档案 B1
/// 布局声明做阈值过滤计数——kernel 谓词与宿主解码器首段逐字对齐（严格
/// 大于 argmax + `best <= conf 跳过`），计数为 NMS 前候选数（驻留不解码，
/// 合同 §3.6a 筛选候选计数——仅观测，非最终检出，空帧门控另需合同前提）。
fn device_filter_count(
    session: &am_vision_core::sdk::Model,
    tensors: &[am_vision_core::sdk::DeviceTensor],
    filter: am_device_filter_t,
) -> Result<u32> {
    let profile = session
        .effective_profile()
        .ok_or(AM_ERR_SDK_INVALID_ARGUMENT)?;
    let classes = profile.classes.ok_or(AM_ERR_SDK_INVALID_ARGUMENT)? as u32;
    let head = tensors.first().ok_or(AM_ERR_VISION_IO_UNSUPPORTED)?;
    if head.info.dtype != 0 {
        return Err(AM_ERR_VISION_IO_UNSUPPORTED);
    }
    let shape = &head.info.shape;
    let rows = 4 + classes;
    let (anchors, transposed) = match profile.postprocess.layout {
        profiles::Layout::Transposed => (shape.last().copied().unwrap_or(0) as u32, true),
        profiles::Layout::RowMajor => (
            shape.get(shape.len().wrapping_sub(2)).copied().unwrap_or(0) as u32,
            false,
        ),
    };
    let elements = (head.byte_len().map_err(error)? / 4) as u32;
    if anchors == 0 || rows.checked_mul(anchors) != Some(elements) {
        return Err(AM_ERR_VISION_OUTPUT_SHAPE_MISMATCH);
    }
    am_vision_core::gpu::filter::count_head(
        head.device_ptr().map_err(error)?,
        anchors,
        rows,
        classes,
        transposed,
        filter.class_id,
        filter.min_confidence,
        session.cuda_ordinal,
    )
    .map_err(error)
}

/// device_filter 非驻留交付过滤（§3.6a"回读交付时应用"）：对解码后 detect
/// 实例做同式过滤（class 命中 + conf 严格大于，谓词与 GPU kernel 一致）。
/// 计数口径注记：非驻留为 NMS 后实例数，驻留为 NMS 前候选数——驻留不执行
/// 实例级解码（合同结构性差异，INTEGRATION 说明随 U3-C 文档批）。
pub(super) fn apply_host_filter(
    prediction: &mut Option<profiles::Prediction>,
    filter: am_device_filter_t,
) {
    if let Some(p) = prediction.as_mut() {
        if let profiles::Output::Detect(ref mut list) = p.output {
            let class = filter.class_id;
            let min = filter.min_confidence;
            list.retain(|d| (class < 0 || d.class_id == class as u32) && d.confidence > min);
        }
    }
}

/// OV remote 执行段失败的诊断详情（绑定/推理/回读错误的 |detail 尾巴）。
fn record_remote_exec_detail(model: &ModelHandle, detail: &str) {
    let detail = detail.split('|').nth(1).unwrap_or(detail);
    if detail.is_empty() {
        return;
    }
    am_sdk_support::diagnostics::record(
        crate::domain(),
        model.info.key.load(Ordering::Acquire),
        AM_ERR_VISION_INFERENCE_FAILED,
        am_sdk_support::diagnostics::Detail {
            message: super::super::intern_detail(&format!("OV remote 执行段失败：{detail}")),
            source: c"vision.infer.gpu-frame",
            fault_class: AM_FAULT_NONE as u32,
        },
    );
}

/// GPU/批量共用的独立解码入口（批 C 起亦为原生批逐项解码所复用）。
#[allow(clippy::too_many_arguments)]
pub(super) fn decode_prediction(
    session: &am_vision_core::sdk::Model,
    raw: &[am_vision_core::sdk::TensorData],
    mapping: &am_vision_core::sdk::ImageTransform,
    params: am_infer_params_t,
    max_det: usize,
    reserve: usize,
    raw_bytes: usize,
    vocab: Option<&profiles::VocabLayout>,
) -> Result<Option<profiles::Prediction>> {
    // GPU/批量共用的独立解码入口：批 B 起随 GPU 注入透传词汇布局（亲和
    // 解码走通）；无词汇上下文时亲和头档案在 decode 内明确拒绝（affinity&&
    // vocab 缺失 → profileUnsupported），与注入层的 vocabNotBound 分工一致。
    decode_profile(
        session, raw, mapping, params, max_det, reserve, raw_bytes, vocab,
    )
}

/// PROFILE 解码共享段（图像主路径、级联 C1 两级与批 C 原生批逐项共用）：
/// 形状重组→TensorView→profiles::decode（vocab 布局透传）；RAW 会话返回 None。
#[allow(clippy::too_many_arguments)]
pub(super) fn decode_profile(
    session: &am_vision_core::sdk::Model,
    raw: &[am_vision_core::sdk::TensorData],
    mapping: &am_vision_core::sdk::ImageTransform,
    params: am_infer_params_t,
    max_det: usize,
    reserve: usize,
    raw_bytes: usize,
    vocab: Option<&profiles::VocabLayout>,
) -> Result<Option<profiles::Prediction>> {
    let Some(profile) = session.effective_profile() else {
        return Ok(None);
    };
    let shapes = raw
        .iter()
        .map(|r| r.info.shape.iter().map(|d| *d as usize).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let tensors = raw
        .iter()
        .zip(&shapes)
        .map(|(r, s)| {
            Ok(TensorView {
                name: &r.info.name,
                shape: s,
                values: r.floats().map_err(error)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(
        profiles::decode_profile(
            profile,
            &tensors,
            ImageMapping {
                width: mapping.width,
                height: mapping.height,
                scale: mapping.scale_x,
                left: mapping.left,
                top: mapping.top,
            },
            Options {
                confidence: params.confidence_threshold,
                nms_iou: if params.nms_iou_threshold == 0.0 {
                    0.7
                } else {
                    params.nms_iou_threshold
                },
                max_detections: max_det,
                mask_budget_bytes: reserve.saturating_sub(raw_bytes + 512 * 1024),
                ..Options::default()
            },
            vocab,
            session.configuration.is_some(),
        )
        .map_err(error)?,
    ))
}

/// 会话输出字节量合计（形状积×dtype 宽度；形状异常按 fallback 饱和）。
pub(super) fn outputs_bytes(outputs: &[sdk::TensorInfo], fallback: usize) -> usize {
    outputs
        .iter()
        .try_fold(0usize, |n, s| {
            let count = s.shape.iter().try_fold(1usize, |a, d| {
                usize::try_from(*d).ok().and_then(|v| a.checked_mul(v))
            });
            count
                .and_then(|v| {
                    v.checked_mul(match s.dtype {
                        1 => 2,
                        2 => 8,
                        4 => 1,
                        _ => 4,
                    })
                })
                .and_then(|v| n.checked_add(v))
        })
        .unwrap_or(fallback)
}

/// A1 词汇注入共享段（§4.1）：PROFILE 双输入 detect 档案（YOLO-World 头形态）
/// 的第二输入由词表嵌入快照自动填充——在途请求快照后执行，换代不影响已开始
/// 推理；未绑定时按合同拒绝（vocabNotBound）；单输入/RAW 模型返回 None。
pub(super) fn vocab_injection(
    handle: &ModelHandle,
    session: &am_vision_core::sdk::Model,
) -> Result<Option<(sdk::TensorData, profiles::VocabLayout)>> {
    if !session
        .profile
        .is_some_and(|p| p.inputs.len() > 1 && p.classes.is_none())
    {
        return Ok(None);
    }
    let snapshot = handle
        .vocab
        .read()
        .map_err(|_| AM_ERR_SDK_INTERNAL_ERROR)?
        .clone();
    let Some(vocab) = snapshot.as_ref() else {
        return Err(AM_ERR_VISION_VOCAB_NOT_BOUND);
    };
    let tensor = vocab.injection_tensor(&session.inputs[1]).map_err(error)?;
    let layout = vocab.layout();
    Ok(Some((tensor, layout)))
}

fn run(
    model: &ModelHandle,
    input: &mut Input,
    id: u64,
    params: am_infer_params_t,
) -> Result<Arc<ResultBuffer>> {
    let ctx = model.state.context()?;
    let context = ctx.data::<Context>()?;
    let limits = *lock(&context.limits)?;
    // ROI 级联分派（C1 §4.1）：双会话锁须按句柄键序获取，在一级会话锁前分流。
    if let super::super::submission::Input::Cascade(..) = input {
        return run_cascade(model, input, id, params, context, limits);
    }
    let mut session = lock(&model.session)?;
    let session = session.as_mut().ok_or(AM_ERR_SDK_HANDLE_CLOSED)?;
    // GPU 帧直传分派（M2b §3.3a）：显式输入不静默降级——非 CUDA 后端或管线
    // 不可用在接受段 capture 已拒 notSupported（像素路径永远可用）；执行侧
    // 消费接受段预处理产物（设备张量绑定，纹理借用已在接受时闭合）。
    if let super::super::submission::Input::Image(image) = input {
        if let Some(frame) = image.gpu.as_mut() {
            return run_gpu(model, session, frame, id, params, image.assoc);
        }
    }
    let prepared = input.prepare(
        &session.inputs[0].name,
        limits.preprocess_budget_bytes as usize,
    )?;
    // 张量没有原图变换；业务档案在输入平面归一化，绝不伪造回原图的变换。
    let mapping = prepared.transform();
    let m = mapping.unwrap_or_else(|| {
        let shape = &session.inputs[0].shape;
        // L1 防御（审计 2026-11-01）：PROFILE 档案输入恒为 NCHW rank4（档案校验），
        // 异常 shape 不下标越界——按未知尺寸 0 走既有拒绝链。
        let (width, height) =
            if session.profile.is_some() && shape.len() == 4 && shape[2] > 0 && shape[3] > 0 {
                (shape[3] as u32, shape[2] as u32)
            } else {
                (0, 0)
            };
        am_vision_core::sdk::ImageTransform {
            width,
            height,
            dst_w: width,
            dst_h: height,
            scale_x: 1.0,
            scale_y: 1.0,
            crop_x: 0,
            crop_y: 0,
            left: 0,
            top: 0,
        }
    });
    // A1 词汇注入（§4.1）：注入段与级联二级共用 vocab_injection；引用切片组装
    // 免图像张量复制（run_ref 语义与 run 一致）。批 D 起先于结果预留——亲和头
    // 档案的单帧输出估计由 vocab 布局驱动（替代符号维输出的全预算口径）。
    let injected = vocab_injection(model, session)?;
    let vocab_layout = injected.as_ref().map(|(_, l)| l);
    let queue_bytes = lock(&context.queues)?[AM_Q_RESULTS as usize].max_bytes;
    let available = limits
        .result_budget_bytes
        .min(queue_bytes)
        .saturating_sub(model.state.usage.bytes.load(Ordering::Acquire) as u64)
        as usize;
    let raw_bytes = session
        .profile
        .zip(vocab_layout)
        .and_then(|(p, l)| am_vision_core::sdk::vocab::affinity_row_bytes(p, l))
        .unwrap_or_else(|| outputs_bytes(&session.outputs, available));
    let max_det = if params.max_det == 0 {
        300
    } else {
        params.max_det as usize
    };
    let mask_bytes = if session
        .profile
        .is_some_and(|p| p.task == profiles::Task::Segment)
    {
        (m.width as usize).div_ceil(8) * m.height as usize * max_det
    } else {
        0
    };
    let reserve = raw_bytes
        .saturating_add(mask_bytes)
        .saturating_add(512 * 1024)
        .min(available);
    if reserve == 0 || raw_bytes > reserve {
        return Err(AM_ERR_SDK_RESOURCE_EXHAUSTED);
    }
    let charge = model.state.charge(reserve)?;
    let start = am_sdk_support::clock::monotonic_ms();
    let mut infer_inputs: Vec<&am_vision_core::sdk::TensorData> =
        prepared.tensors().iter().collect();
    if let Some((tensor, _)) = injected.as_ref() {
        infer_inputs.push(tensor);
    }
    let output = session.run_ref(&infer_inputs, reserve);
    model.refresh_selection(session);
    let raw = output.map_err(error)?;
    let mut prediction = decode_profile(
        session,
        &raw,
        &m,
        params,
        max_det,
        reserve,
        raw_bytes,
        vocab_layout,
    )?;
    // device_filter 交付过滤（§3.6a 非驻留语义：对解码去重后的实例应用同谓词）。
    if params.device_filter.enabled != 0 {
        apply_host_filter(&mut prediction, params.device_filter);
    }
    let end = am_sdk_support::clock::monotonic_ms();
    ResultBuffer::build(
        model,
        id,
        input.assoc(),
        mapping,
        raw,
        prediction,
        None,
        start,
        end,
        charge,
    )
}

/// ROI 子图（裁剪产物）：打包格式保序拷贝，逐像素路径统一转 RGB8。
struct RoiImage {
    data: Vec<u8>,
    width: u32,
    height: u32,
    format: u32,
}

impl RoiImage {
    fn as_pixels(&self) -> Pixels<'_> {
        let bpp = if self.format == AM_PF_RGBA8 as u32 {
            4
        } else {
            3
        };
        Pixels {
            width: self.width,
            height: self.height,
            format: self.format,
            planes: vec![&self.data],
            strides: vec![self.width as usize * bpp],
            color_matrix: 0,
            color_range: 0,
        }
    }
}

/// ROI 归一化矩形裁剪：打包 RGB/BGR/RGBA 平面按行偏移直接拷贝（保留原格式，
/// 通道序交由 Pixels::rgb 处理）；NV12/其它逐像素经 Pixels::rgb 转 RGB8
/// （正确性优先）。ROI 已 clamp 非退化，像素矩形恒非空。
fn crop_roi(pixels: &Pixels<'_>, roi: [f32; 4]) -> RoiImage {
    let [x0, y0, sub_w, sub_h] =
        gpu_cascade::roi_pixels(roi, pixels.width, pixels.height).map(|v| v as usize);
    let y1 = y0 + sub_h;
    match pixels.format as i32 {
        AM_PF_RGB8 | AM_PF_BGR8 | AM_PF_RGBA8 => {
            let bpp = if pixels.format == AM_PF_RGBA8 as u32 {
                4
            } else {
                3
            };
            let stride = pixels.strides[0];
            let mut data = Vec::with_capacity(sub_w * sub_h * bpp);
            for y in y0..y1 {
                let row = y * stride + x0 * bpp;
                data.extend_from_slice(&pixels.planes[0][row..row + sub_w * bpp]);
            }
            RoiImage {
                data,
                width: sub_w as u32,
                height: sub_h as u32,
                format: pixels.format,
            }
        }
        _ => {
            let mut data = Vec::with_capacity(sub_w * sub_h * 3);
            for y in y0..y1 {
                for x in x0..x0 + sub_w {
                    let rgb = pixels.rgb(x, y);
                    data.extend_from_slice(&[rgb[0] as u8, rgb[1] as u8, rgb[2] as u8]);
                }
            }
            RoiImage {
                data,
                width: sub_w as u32,
                height: sub_h as u32,
                format: AM_PF_RGB8 as u32,
            }
        }
    }
}

/// ROI 级联执行（C1，§4.1）：一级完整推理（图像主路径同款 prepare→注入→
/// run_ref→decode）→ROI 生成→原图取像素一次→逐 ROI 裁剪放大（二级档案
/// letterbox）→二级推理解码→坐标回映原图归一化平面。失败语义：一级失败=
/// 整请求失败；二级会话锁失败/句柄关闭/词表未绑=ROI 全跳过（cascade 空、
/// 请求成功）；单 ROI 推理/解码失败跳过该 ROI。双会话锁按句柄键升序获取，
/// 防对向级联（A→B 与 B→A 并发）互锁；同句柄兼任两级已在计划期拒绝。
mod gpu_cascade;

fn run_cascade(
    model: &ModelHandle,
    input: &Input,
    id: u64,
    params: am_infer_params_t,
    context: &Context,
    limits: am_limits_t,
) -> Result<Arc<ResultBuffer>> {
    let super::super::submission::Input::Cascade(image, job) = input else {
        return Err(AM_ERR_SDK_INTERNAL_ERROR);
    };
    let secondary_handle = job.secondary.data::<ModelHandle>().ok();
    let pkey = model.info.key.load(Ordering::Acquire);
    let secondary_first =
        secondary_handle.is_some_and(|h| h.info.key.load(Ordering::Acquire) < pkey);
    let mut secondary_guard = secondary_first
        .then(|| secondary_handle.and_then(|h| lock(&h.session).ok()))
        .flatten();
    let mut primary_lock = lock(&model.session)?;
    if !secondary_first {
        secondary_guard = secondary_handle.and_then(|h| lock(&h.session).ok());
    }
    let session = primary_lock.as_mut().ok_or(AM_ERR_SDK_HANDLE_CLOSED)?;
    let gpu = image.cascade_gpu.as_ref();
    if gpu.is_some() && gpu_cascade::should_stop(model, secondary_handle, id)? {
        return Err(AM_ERR_SDK_HANDLE_CLOSED);
    }
    let gpu_primary = gpu
        .map(|snapshot| {
            let (w, h) = snapshot.dimensions();
            snapshot
                .bind_regions(
                    session.ort_session(),
                    &session.inputs[0].name,
                    image.preprocess.width,
                    &[[0, 0, w, h]],
                    false,
                )
                .map_err(|_| AM_ERR_VISION_INFERENCE_FAILED)
        })
        .transpose()?;
    let cpu_primary = if gpu.is_none() {
        Some(image.prepare(
            &session.inputs[0].name,
            limits.preprocess_budget_bytes as usize,
        )?)
    } else {
        None
    };
    let mapping = gpu_primary
        .as_ref()
        .map(|(_, maps)| maps[0])
        .or_else(|| cpu_primary.as_ref().map(|(_, map)| *map))
        .ok_or(AM_ERR_SDK_INTERNAL_ERROR)?;
    let queue_bytes = lock(&context.queues)?[AM_Q_RESULTS as usize].max_bytes;
    let available = limits
        .result_budget_bytes
        .min(queue_bytes)
        .saturating_sub(model.state.usage.bytes.load(Ordering::Acquire) as u64)
        as usize;
    let injected = vocab_injection(model, session)?;
    let vocab_layout = injected.as_ref().map(|(_, l)| l);
    let raw_bytes = gpu_cascade::output_bytes(session, vocab_layout, available);
    let secondary_bytes = secondary_guard
        .as_ref()
        .and_then(|g| g.as_ref())
        .map(|s| outputs_bytes(&s.outputs, available))
        .unwrap_or(0);
    let reserve = raw_bytes
        .saturating_add(secondary_bytes.saturating_mul(cascade::MAX_ROIS))
        .saturating_add(512 * 1024)
        .min(available);
    if reserve == 0 || raw_bytes > reserve {
        return Err(AM_ERR_SDK_RESOURCE_EXHAUSTED);
    }
    let charge = model.state.charge(reserve)?;
    let max_det = if params.max_det == 0 {
        300
    } else {
        params.max_det as usize
    };
    let start = am_sdk_support::clock::monotonic_ms();
    let output = if let Some((mut binding, _)) = gpu_primary {
        gpu_cascade::bind_vocab(&mut binding, injected.as_ref().map(|(tensor, _)| tensor))?;
        session.run_gpu(&binding, reserve)
    } else {
        let (prepared_tensor, _) = cpu_primary.as_ref().ok_or(AM_ERR_SDK_INTERNAL_ERROR)?;
        let mut infer_inputs = vec![prepared_tensor];
        if let Some((tensor, _)) = injected.as_ref() {
            infer_inputs.push(tensor);
        }
        session.run_ref(&infer_inputs, reserve)
    };
    model.refresh_selection(session);
    let raw = output.map_err(error)?;
    let prediction = decode_profile(
        session,
        &raw,
        &mapping,
        params,
        max_det,
        reserve,
        raw_bytes,
        vocab_layout,
    )?;
    // ROI 生成（C1）：一级框 + 规则/静态合并；一级无检出时仅静态 ROI 生效。
    let primary_boxes: Vec<cascade::PrimaryBox> = prediction
        .as_ref()
        .and_then(|p| match &p.output {
            profiles::Output::Detect(v) => Some(
                v.iter()
                    .map(|d| cascade::PrimaryBox {
                        bounds: d.bounds,
                        confidence: d.confidence,
                        class_id: d.class_id,
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .unwrap_or_default();
    let rois = cascade::generate_rois(&primary_boxes, &job.spec.rules, &job.spec.static_rois);
    let mut secondary_session = secondary_guard.as_mut().and_then(|g| g.as_mut());
    if gpu.is_some() && gpu_cascade::should_stop(model, secondary_handle, id)? {
        return Err(AM_ERR_SDK_HANDLE_CLOSED);
    }
    let secondary_vocab = match (secondary_handle, secondary_session.as_deref_mut()) {
        (Some(h), Some(s)) => vocab_injection(h, s).ok().flatten(),
        _ => None,
    };
    // 二级阈值：请求 0 时已在解析处落定继承 params；NMS/max_det 沿用一级参数，
    // decode 逐 ROI 独立调用即 NMS 逐 ROI 独立。
    let mut secondary_params = params;
    secondary_params.confidence_threshold = job.spec.secondary_confidence;
    let secondary_name = secondary_session.as_ref().map(|s| s.inputs[0].name.clone());
    let labels: Vec<CString> = secondary_vocab
        .as_ref()
        .and_then(|(_, l)| {
            l.entries
                .iter()
                .map(|(label, _)| CString::new(label.as_str()).ok())
                .collect::<Option<Vec<_>>>()
        })
        .unwrap_or_else(|| {
            secondary_handle
                .and_then(|h| h.info.profile_configuration.as_ref())
                .map_or_else(Vec::new, |config| config.labels.clone())
        });
    let cascade_data = match (secondary_session, secondary_name.as_deref(), gpu) {
        (Some(s), Some(name), Some(snapshot)) => gpu_cascade::run_secondary(
            model,
            secondary_handle,
            id,
            snapshot,
            s,
            name,
            &rois,
            job.gpu_group.unwrap_or(1),
            job.secondary_preprocess.width,
            secondary_params,
            max_det,
            reserve,
            secondary_vocab.as_ref(),
            labels,
        )?,
        (Some(s), Some(name), None) => {
            let vocab = secondary_vocab.as_ref();
            let (boxes, hits, skipped) = image
                .with_pixels(|pixels| {
                    let mut boxes: Vec<am_detect_box_t> = Vec::new();
                    let mut hits: Vec<am_cascade_hit_t> = Vec::new();
                    let mut skipped = 0usize;
                    for (roi, primary_index) in rois {
                        // 单 ROI 失败（前处理/推理/解码）跳过该 ROI，不废整批。
                        let sub = crop_roi(pixels, roi);
                        let Ok((tensor, roi_mapping)) = sdk::prepare(
                            &sub.as_pixels(),
                            name,
                            job.secondary_preprocess,
                            limits.preprocess_budget_bytes as usize,
                        ) else {
                            skipped += 1;
                            continue;
                        };
                        let mut infer_inputs: Vec<&sdk::TensorData> = vec![&tensor];
                        if let Some((vocab_tensor, _)) = vocab {
                            infer_inputs.push(vocab_tensor);
                        }
                        let Ok(raw) = s.run_ref(&infer_inputs, reserve) else {
                            skipped += 1;
                            continue;
                        };
                        if let Some(h) = secondary_handle {
                            h.refresh_selection(s);
                        }
                        let Ok(Some(prediction)) = decode_profile(
                            s,
                            &raw,
                            &roi_mapping,
                            secondary_params,
                            max_det,
                            reserve,
                            secondary_bytes,
                            vocab.map(|(_, l)| l),
                        ) else {
                            skipped += 1;
                            continue;
                        };
                        let detections = match prediction.output {
                            profiles::Output::Detect(v) => v,
                            _ => {
                                skipped += 1;
                                continue;
                            }
                        };
                        for d in detections {
                            boxes.push(am_detect_box_t {
                                bounds: cascade::map_box_to_original(d.bounds, roi),
                                confidence: d.confidence,
                                class_id: d.class_id as i32,
                                class_name_utf8: labels
                                    .get(d.class_id as usize)
                                    .map_or(std::ptr::null(), |l| l.as_ptr()),
                            });
                            hits.push(am_cascade_hit_t { primary_index, roi });
                        }
                    }
                    (boxes, hits, skipped)
                })
                .unwrap_or_default();
            CascadeData {
                boxes,
                hits,
                labels,
                skipped,
            }
        }
        _ => CascadeData {
            boxes: Vec::new(),
            hits: Vec::new(),
            labels,
            // 二级会话不可用（句柄关闭/锁失败/词表未绑）=ROI 全跳过（三态可观测）。
            skipped: rois.len(),
        },
    };
    let end = am_sdk_support::clock::monotonic_ms();
    ResultBuffer::build(
        model,
        id,
        image.assoc,
        Some(mapping),
        raw,
        prediction,
        Some(cascade_data),
        start,
        end,
        charge,
    )
}
