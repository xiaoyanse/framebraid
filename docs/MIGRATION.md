# ABI 迁移指南 / ABI migration guide

[文档入口 / Documentation](README.md) · [ABI 合同 / ABI contract](design/dual-dll-abi.md) · [变更记录 / Changelog](../CHANGELOG.md)

本文按 ABI 演进步骤给出迁移说明：每段回答四问——变了什么 / 谁受影响 / 怎么迁 / 不迁会怎样。事实依据为 [CHANGELOG](../CHANGELOG.md) 各版本段与 [ABI 合同](design/dual-dll-abi.md)；发布状态以 [交付状态](RELEASE_STATUS.md) 为准。本文不改变任何合同语义。

This guide gives per-ABI-step migration notes: what changed / who is affected / how to migrate / what happens if you stay. Sources are the per-version CHANGELOG entries and the ABI contract; release status follows RELEASE_STATUS. Nothing here changes contract semantics.

## 版本协商通则 / Version negotiation rules

- `amc_get_abi_version` / `amv_get_abi_version` 返回 `(主版本<<16)|次版本`；主版本不符禁止 init（`sdk.abiUnsupported`）。
- 次版本为兼容新增：旧实现按 §1.1 次版本规则**拒绝更高次版本的 init 请求**；新实现接受更低次版本请求（v0.6.5 Python 绑定以 ABI 1.3 加载 ABI 1.4 双库并完成初始化，前向兼容实证）。
- 新导出仅对报告 ≥ 该次版本的实现可用：调用前先查 `amv_get_abi_version`；旧 DLL 缺新符号由加载期符号解析失败表达。
- 结构演进走尾部追加 + `struct_size` 协商：旧读者按已知前缀解释，不受尾部新字段影响。

## ABI 1.2 → 1.3（v0.6.0，`AM_ABI_VERSION` 65538→65539）

**变了什么 / What changed**：vision 侧新增 ROI 级联推理 `amv_infer_cascade_sync`/`amv_infer_cascade_async`（`amv_result_t` 尾部追加 `cascade` 明细字段）、跨帧目标跟踪四 API `amv_tracker_create`/`amv_tracker_update`/`amv_tracker_reset`/`amv_tracker_close`；camera 侧新增单帧 JPEG/PNG 导出 `amc_frame_encode`。全部为兼容新增（尾部追加/新导出），既有布局、枚举与语义零变更，三项均经接入方确认。

Vision adds ROI cascade inference (`amv_infer_cascade_sync/async`, with a tail-appended `cascade` field on `amv_result_t`), cross-frame tracking (`amv_tracker_*`, four exports), and camera adds single-frame JPEG/PNG export (`amc_frame_encode`). All compatible additions; no existing layout, enum value or semantic changed.

**谁受影响 / Who is affected**：仅使用新能力的调用方。既有调用方零改动——`amv_result_t` 读者按 `struct_size` 协商，旧结构大小照常解释；1.2 时代的 init 请求被 1.3 DLL 正常接受。

Only callers adopting the new APIs. Existing callers need no change: `amv_result_t` readers negotiate via `struct_size`, and init requests from 1.2-era callers are accepted by 1.3 DLLs.

**怎么迁 / How to migrate**：按需选用——级联需两级独立 detect 档案模型句柄（ROI 生成规则静态+动态可并存，上限 16；单 ROI 失败跳过不废整批，`skipped_count` 三态可观测）；跟踪器与推理解耦，update 接受任意来源框；`amc_frame_encode` 为无状态单次调用，容量不足按返回的所需大小重试一次即得。

Adopt as needed: cascade takes two independent detect-profile model handles (static+dynamic ROI rules, cap 16; per-ROI failure skips without failing the batch, observable via `skipped_count`); the tracker is inference-decoupled and accepts boxes from any source; `amc_frame_encode` is stateless — on insufficient capacity, retry once with the reported required size.

**同 ABI 线内的行为演进（无 ABI 变更）/ Behavioral evolution inside the 1.3 line (no ABI change)**：v0.6.4 起多 Model 共享 ctx 64MiB 预处理包络引入执行错峰槽——CPU 像素通道多 Model 批 3/4 由高拒绝变为零拒绝可用，GPU 帧直传双 Model 批 4 实测 194.8 items/s（8 路@25fps 实质满额）；分通道批形状指导值（GPU 直传批 4 / CPU 像素批 2）见 INTEGRATION。该演进不动 ABI，多 Model 部署按文档调参即可。

Since v0.6.4 the multi-model 64MiB ctx envelope uses a staggered execution slot: CPU-pixel multi-model batch 3/4 became zero-reject available, GPU-frame dual-model batch 4 measured 194.8 items/s. This changed no ABI — multi-model deployments retune per the INTEGRATION guidance (GPU-direct batch 4 / CPU-pixel batch 2).

**不迁会怎样 / If you don't migrate**：无影响。不使用级联/跟踪/导出即无感；旧 DLL 与新消费者、新 DLL 与旧消费者在 1.3 兼容规则内互不破坏。

Nothing breaks. Without cascade/tracking/export usage nothing is visible; old-DLL/new-consumer and new-DLL/old-consumer pairs stay compatible under the 1.3 rules.

## ABI 1.3 → 1.4（v0.7.0，`AM_ABI_VERSION` 65539→65540）

**变了什么 / What changed**：推理池编排容器三导出 `amv_pool_create`/`amv_pool_lane_model`/`amv_pool_close` + 新结构 `am_pool_desc_t`（合同 §3.5a/§3.4a）。一次调用加载 k 个分片 Model（shards 2..=8）并预建 lane→shard 连续分组映射；提交路径零新增（B 案裁决）——借出句柄即普通 `amv_model_t`，现有 infer 家族原样使用。本版无尾部追加，既有 `struct_size` 协商不受影响。

The inference pool orchestration container: `amv_pool_create`/`amv_pool_lane_model`/`amv_pool_close` plus `am_pool_desc_t` (contract §3.5a/§3.4a). One call loads k shard models (shards 2..=8) with a prebuilt lane→shard mapping; the submission path gains nothing (B-case ruling) — borrowed handles are ordinary `amv_model_t` used with the existing infer family. No tail append; existing struct_size negotiation unaffected.

**谁受影响 / Who is affected**：多 Model 编排用户（8 路级 GPU 直传双分片形态）与语言封装用户（Python `create_inference_pool` / C# `CreateInferencePool`）。手工多 Model 分组形态继续受支持，不受本版影响。

Multi-model orchestration users (8-lane GPU-direct dual-shard shape) and language-wrapper users. The manual multi-model grouping form remains supported.

**怎么迁 / How to migrate**：① 调用前查 `amv_get_abi_version() >= 1.4`——旧 DLL 按次版本规则**拒绝 1.4 init 语义**，且缺新符号在加载期即失败，不要对旧 DLL 直接调用三导出；② desc 全字段显式（先清零再填 `struct_size`），`shards`/`lanes` 域校验与槽位预检先于逐片 load，任一分片失败原子回滚不留半池；③ 借出句柄**禁止直调 `amv_model_close`**（`sdk.handleInvalid` 拒绝），排空关闭仅经 `amv_pool_close` 两阶段执行（超时返回 CLOSING，轮询至 CLOSED 后 destroy，重复 close 幂等）；④ 批形状按通道指导值经 `batching` 字段统一传（GPU 帧直传批 4 / CPU 像素批 2）。

Check `amv_get_abi_version() >= 1.4` first — old DLLs reject 1.4 initialization semantics per the minor-version rule and fail symbol resolution at load. Fill the desc explicitly (zero then `struct_size`); validation and the slot pre-check precede per-shard load, with atomic rollback on any shard failure. Never call `amv_model_close` on a borrowed handle (`sdk.handleInvalid`); drain only via two-stage `amv_pool_close` (timeout returns CLOSING; poll to CLOSED then destroy; repeat close is idempotent). Pass channel-guided batch shapes through `batching` (GPU-frame batch 4 / CPU-pixel batch 2).

**不迁会怎样 / If you don't migrate**：继续手工分组编排（行为语义与池内分片一致，同一 ctx 包络统一核算），功能无损；只是放弃池的一次调用建组、原子回滚与统一排空。旧绑定对 1.4+ DLL 前向兼容（v0.6.5 绑定实证）。

Keep manual grouping (semantics identical to pool shards under the same ctx envelope) — no functional loss; you only forgo one-call setup, atomic rollback and unified drain. Old bindings load 1.4+ DLLs forward-compatibly (verified with v0.6.5 bindings).

## ABI 1.4 → 1.5（v0.7.1，`AM_ABI_VERSION` 65540→65541；v0.7.2 质量批 ABI 不变）

**变了什么 / What changed**：① **显式可选**的 GPU NV12 级联输入——ROI 级联设备侧执行、源帧一次搬运，经能力位 `AMV_CAP_GPU_CASCADE` 协商；默认仍逐 ROI，二级模型攒批合批需显式 `amv_model_configure_batching` 且 `max_batch_items=4`。② 会话级严格 CUDA FP32 选项：模型后端策略 strict 取 `AM_BACKEND_STRICT_CUDA_FP32`（2），仅 CUDA 有效、禁止后端回退并为该会话关闭 TF32（与 CPU 对拍的低分歧路径；默认 TF32 下低置信度首选框存在分歧）。预算/取消/两阶段关闭语义保持。

① The **opt-in** GPU NV12 cascade input — device-side ROI cascade with one source copy, negotiated via `AMV_CAP_GPU_CASCADE`; default stays per-ROI, batch 4 requires explicit `amv_model_configure_batching`. ② A strict CUDA FP32 session option: `AM_BACKEND_STRICT_CUDA_FP32` (2) in the model backend policy — CUDA-only, forbids backend fallback and disables TF32 for that session (the low-divergence parity path vs CPU; the TF32 default diverges on low-confidence first-choice boxes). Budget/cancel/two-stage-close semantics preserved.

**谁受影响 / Who is affected**：GPU 帧输入 + 级联组合的用户（省源帧多次搬运），以及需要 CPU/CUDA 严格对拍或对低置信度分歧敏感的用户。

Users combining GPU-frame input with cascade (saving repeated source copies), and users needing strict CPU/CUDA parity or sensitive to low-confidence divergence.

**怎么迁 / How to migrate**：全部 opt-in，不迁零改动。采用级联 GPU 输入前先查能力位；遇不支持或预处理队列满，可用同画面的像素输入与 CPU 模型显式重试。对拍场景装载两级 CUDA 模型时用 strict=2 关闭对应会话 TF32；默认 TF32 部署无需变化。注意设备后端缓存与工作区需另留显存余量。

All opt-in — staying put requires no change. Capability-check before submitting GPU frames to cascade; on unsupported or full preprocessing queues, retry explicitly with pixel input and a CPU model. For parity, load both CUDA stages with strict=2 to disable TF32 for that session; default TF32 deployments need no change. Reserve extra device memory for backend caches/workspaces.

**不迁会怎样 / If you don't migrate**：行为与 1.4 一致（逐 ROI、TF32 默认），无兼容风险；仅放弃单次源帧搬运与严格对拍能力。

Behavior stays as in 1.4 (per-ROI, TF32 default) with no compatibility risk; you only forgo the single source copy and strict parity.

## ABI 1.5 → 1.6（v0.8.0，`AM_ABI_VERSION` 65542；合同 §3.5b）

**变了什么 / What changed**：设备定向选择器 `am_device_selector_t`（`AM_ABI_VERSION` 65541→65542 计划值）：`match_utf8` 大小写不敏感子串 + `instance` 实例序号（同子串第 N 个匹配，0 起）定向具体适配器——CUDA 候选匹配 CUDA 设备名，DML/OpenVINO 候选与硬解（`am_decoder_config_t.device`）匹配 DXGI 适配器 Description；匹配域排除软件适配器。selection 尾部追加选择器指针、decoder 配置定向、能力位 `AMV_CAP_DEVICE_SELECTOR`（bit12）。**默认零变化**：selector 为 NULL 或 `match_bytes=0` 时不定向，行为与 1.5 完全一致。

The device-targeted selector `am_device_selector_t` (planned `AM_ABI_VERSION` 65541→65542): case-insensitive substring `match_utf8` plus an `instance` ordinal target a specific adapter — CUDA candidates match CUDA device names; DML/OpenVINO candidates and hardware decode (`am_decoder_config_t.device`) match DXGI adapter Descriptions; software adapters (WARP) are excluded. Selection gains a tail-appended selector pointer, decoder config gains targeting, and `AMV_CAP_DEVICE_SELECTOR` (bit12) declares the capability. **Default is zero-change**: a NULL selector or `match_bytes=0` behaves exactly as 1.5.

**谁受影响 / Who is affected**：多 GPU 机器（独显+核显/同型号多实例）上依赖设备枚举序的部署——枚举序跨机器/跨重启漂移（DXGI index 0 在两次快照中分别为核显与独显的实证），不构成可解释的默认。

Deployments on multi-GPU machines relying on device enumeration order — the order drifts across machines/reboots (observed: DXGI index 0 resolved to the iGPU in one snapshot and the dGPU in another), which is not an explainable default.

**怎么迁 / How to migrate**：先查能力位与 ABI ≥1.6；跨重启稳定的定向键为"厂商名+型号子串"（如 `rtx 5060`/`arc 140t`），同型号多实例配 `instance` 消歧；selector 与 CUDA 既有 `device_id` 并存时 **selector 优先**；零命中或 `instance` 越界返回 `sdk.invalidArgument`（配置错误，不静默回退其他适配器）。定向与后端回退正交——定向核显后硬解失败仍按 PREFER_HW 回退软解。

Capability-check and require ABI ≥1.6; the reboot-stable key is a vendor+model substring (e.g. `rtx 5060`/`arc 140t`), with `instance` disambiguating same-model multiples; when both a selector and a CUDA `device_id` are given, the selector wins; zero hits or an out-of-range `instance` return `sdk.invalidArgument` (a configuration error — never a silent fallback to another adapter). Targeting is orthogonal to backend fallback chains.

**不迁会怎样 / If you don't migrate**：与 1.5 行为一致，跟随默认枚举序；在枚举序漂移的机器上可能落到非预期适配器，需自行以诊断报告核对实际后端设备。

Identical to 1.5 — you follow enumeration order, which may land on an unexpected adapter after drift; verify the actual backend device via diagnostics.

## ABI 1.6 → 1.7（随 v0.8.1/v0.8.2 发布，`AM_ABI_VERSION` 65543；合同主文件 §2.10+附录 §2.9）

**变了什么 / What changed**：推流状态导出 `amc_stream_get_status(stream, am_stream_status_t*)`（`AM_ABI_VERSION` 65542→65543）：只读快照结构 `am_stream_status_t`——连接状态（`AM_STREAM_CONNECTED`=0 常态 / `AM_STREAM_DISCONNECTED`）、累计重连尝试、累计推送编码包载荷字节、最近一次实际等待的退避档、最近一次失败稳定码。纯新增导出+新结构，既有签名/布局/错误码零变化；write（含重连）持锁期间并发查询返回 `sdk.tryAgain`（可重试）。

Stream status export `amc_stream_get_status` (`AM_ABI_VERSION` 65542→65543): a new read-only snapshot struct `am_stream_status_t` — connection state (`AM_STREAM_CONNECTED`=0 / `AM_STREAM_DISCONNECTED`), cumulative reconnect attempts, cumulative pushed payload bytes, the last backoff tier waited, and the last failure's stable code. Purely additive (new export + new struct); existing signatures, layouts and error codes are untouched. A query concurrent with an in-flight write/reconnect returns `sdk.tryAgain` (retryable).

**谁受影响 / Who is affected**：需要推流可观测（重连/字节/故障）的 RTMP 宿主；既有 amc_stream 调用方不受影响。

RTMP hosts wanting stream observability (reconnects/bytes/faults); existing amc_stream callers are unaffected.

**怎么迁 / How to migrate**：按需调用 `amc_stream_get_status`（struct_size=sizeof 初始化）；观察值以调用边界为准，`sdk.tryAgain` 时重试；错误码沿用 `amc_status_name` 既有映射。顺带行为修复（非 ABI）：重连预算耗尽路径此前不累计重连计数、单段中断线上暴露的连接失败被归一 Timeout 使重试环单发终止——修复后拒连类失败在 15s 总预算内走完整退避梯，预算越过仍归一 `camera.timeout`。

Call `amc_stream_get_status` as needed (init struct_size=sizeof); retry on `sdk.tryAgain`; error codes use the existing `amc_status_name` mapping. Companion behavior fix (not ABI): budget-exhausted reconnect paths previously skipped attempt accounting, and connection failures surfacing on the 5s single-segment deadline were normalized to Timeout (ending the retry loop after one attempt) — refusals now run the full backoff ladder inside the 15s budget, and budget overrun still normalizes to `camera.timeout`.

**不迁会怎样 / If you don't migrate**：与 1.6 行为完全一致（不调新导出零影响）。

Exactly 1.6 behavior (zero impact without the new export).

## ABI 1.7 → 1.8（随 v0.8.3 发布，`AM_ABI_VERSION` 65543→65544；合同 §3.3a）

**变了什么 / What changed**：无新导出、无结构变化、无错误码变化的兼容新增——①GPU 帧输入能力位 `AMV_CAP_GPU_FRAME_INPUT`（bit10）置位条件从"当前运行库 CUDA 互操作入口可用"扩展为"任一互操作入口可用"（CUDA 运行库可载，或 OV remote 面：`openvino_c` 可载且设备枚举域含 GPU；查询不触发 CUDA 初始化与推理编译，OV core 枚举进程级缓存）；②GPU 帧输入在 OpenVINO 原生 GPU 会话上开放（remote context 直传链，接受段完成纹理快照+厂商核对+帧尺寸会话缓存）；③搬运审计 OV 条款（`gpu_inputs` 计数同式、remote 臂 `input_copies_per_frame=0`、`input_cpu_fallbacks` 不适用）；④三条路径限定入合同（classify 档案 center crop / 单帧尺寸流 / 双输入亲和档案，OV remote 路径显式 `notSupported`，标注（ABI 1.8，实现注记））。types 附录 feature_bits 注释同步；生成链四件（C 头/Rust/Python/C#）随次版本重生成。

**No new exports, structs or error codes** — a compatible addition: (1) the GPU-frame-input capability bit (bit10) now sets when *any* interop entry is available (CUDA runtime loadable, or the OV remote face: `openvino_c` loadable with a GPU device in the enumeration domain); actual usability is still validated per session backend at accept time. (2) GPU-frame input is now accepted on OpenVINO-native GPU sessions (remote-context direct chain). (3) An OV audit clause (`gpu_inputs` counted the same way, zero `input_copies_per_frame` on the remote arm). (4) Three path limits documented in the contract (classify center crop / single-frame-size streams / dual-input affinity archives — explicit `notSupported` on the OV remote path).

**谁受影响 / Who is affected**：只查 bit10 做能力判断的调用方——在无 CUDA 但有 Intel GPU+OV GPU 插件的机器上，bit10 可能新置位（此前为 0）；按位提交 GPU 帧到 OV GPU 会话的行为从恒 `notSupported` 变为可用。既有调用方（CUDA 会话提交、像素路径、张量路径）行为零变化；1.7 init 请求被 1.8 DLL 正常接受。

Callers gating on bit10 may see it newly set on machines with Intel GPU + OV GPU plugin and no CUDA; submitting GPU frames to an OV GPU session changes from always-`notSupported` to usable. Existing callers (CUDA-session submissions, pixel path, tensor path) see zero behavior change; 1.7 init requests are accepted by 1.8 DLLs.

**怎么迁 / How to migrate**：不需要迁移即保持现状。采用 OV 直传：确认 OV 运行库含 GPU 插件（缺插件时 OV GPU 定向加载失败、bit10 回落 CUDA 条件）→ `amv_model_load_selected` 定向 OV GPU（selector 如 `arc`）→ 与 CUDA 路径同构组装 `am_gpu_frame_ref_t` 提交。三条限定（classify center crop/单帧尺寸/双输入亲和）遇 `notSupported` 时按错误详情回退像素路径（部署细节见 [INTEGRATION](../sdk/INTEGRATION.md#intel-gpu-帧直传部署侧启用openvino-remote-输入路径abi-18)）。

No migration is required to stay put. To adopt OV direct-pass: ensure the OV runtime ships the GPU plugin (without it, OV GPU targeting fails and bit10 falls back to the CUDA condition), target an OV GPU session via `amv_model_load_selected`, and assemble `am_gpu_frame_ref_t` exactly as on the CUDA path. On the three documented `notSupported` limits, fall back to the pixel path per the error detail.

**不迁会怎样 / If you don't migrate**：1.7 语义完全保留——旧调用方零感知；仅放弃 Intel GPU 会话的零拷贝直传能力（像素路径与 CUDA 直传不受影响）。

Full 1.7 semantics are preserved — existing callers are unaffected; you only forgo zero-copy direct input on Intel GPU sessions (pixel path and CUDA direct input are unaffected).

**容差分级 / Tolerance tiering**：GPU 域直传（CUDA 与 OV）对 CPU 参考按合同容差分级的 GPU 域统计档对拍（top conf Δ≤5e-2、配对 IoU≥0.5；OV 实测远优于档：Δ≤0.0015、IoU≥0.99）；位级口径（1e-3）仅在像素路径与 CPU 参考间适用。色彩域差异（直传 BT.601 系 vs 像素路径 BT.709 limited）见 INTEGRATION 知悉项。

## ABI 1.8 → 1.9（v0.8.4 定版、v0.8.6 起随 Windows 二进制提供，`AM_ABI_VERSION` 65544→65545；合同 §3.6a+§2.12）

**变了什么 / What changed**：①**设备驻留输出**（合同 §3.6a）：`am_infer_params_t` 尾部追加 `device_resident_outputs`（opt-in u32，**默认 0=全量读回，与 1.8 行为完全一致**；1=请求驻留，运行库不支持时显式 `notSupported`，不静默降级）与 `am_device_filter_t device_filter`（声明式筛选：enabled/class_id/min_confidence，无宿主回调；筛选只塑形交付、不改推理）；驻留结果 `amv_result_t.device_resident=1` + 不透明 `device_outputs_token`（张量数据指针 NULL、dtype/shape 元数据有效），新导出 `amv_result_device_readout` 两段式逐张量读出（容量协议同 `amc_frame_encode`：容量不足按所需大小重试，结果保留期内可重复读出，release 释放设备侧并失效 token）；独立 device 显存账本 `device_resident_budget_bytes`（默认 64MiB，与宿主结果包络分开核算，仅可下调，超限提交返回 `sdk.resourceExhausted`）+stats 驻留观测；无新能力位（参数 opt-in，非环境能力）；OV remote 臂无设备输出绑定路径，驻留请求显式 `notSupported`。②**计数语义两形态分列不可互换**：驻留+受支持 detect 头筛选下 `detect.count`=**筛选候选数**（NMS 前、几何剔除前，仅观测元数据——不用于最终检测、告警、跟踪或业务统计；未启用筛选时的零=占位，不是空帧信号；启用后零同样仅观测）；非驻留默认路径不变（解码去重最终实例），非驻留显式筛选对解码实例表套同一谓词（count=筛选后实例数）；空帧判定须待合同空帧门控前提全部成立。③**新导出 `amc_frame_encode_gpu`**（§2.12 GPU 帧编码输入面）：与 `amc_frame_encode` 同款 opts/两段式容量协议/32MiB 上限/无状态/任意线程语义，输入 `am_gpu_frame_ref_t` 于租约借用期内消费。④**UV 寻址 P1 修复（行为变化，ABI 不变）**：CUDA 直传 NV12 弃 k/k+1 双映射（把下一 slice 亮度当色度的伪 UV 色偏+ArraySize 尾 slice 越界），改经 D3D11 VideoProcessor BGRA 中转+RGB 域重采样内核（与 CPU 像素路径同域）；登记残差=VP 双线性色度 vs CPU 最近邻色度（合成硬色度边缘 ≤75/255，合同 §3.3a）；跨预处理域框漂预算按"每跨一域 ≈2px@640"实测重定（依据登记在档）。⑤subresource 扁平 slice 口径澄清（§2.6a，文档/头注释，行为不变）。⑥**`amc_frame_encode` 紧密/宽对齐 NV12 视图误拒修复（v0.8.6；缺陷修复，ABI 不变）**：v0.3.0 起校验层把交织 UV 平面按 bpp=2 建模、要求 `strides[1] ≥ 2×宽`，把 UV pitch=宽的合法布局（D3D11/ffmpeg 标准形态）误判为 `sdk.invalidArgument`，而编码内核本就按每行有效字节=宽正确读取——可用性缺陷，零误读风险；修复后紧密与 padded 布局输出逐字节一致，此前靠补 padding 绕过的调用方可直接传紧密视图。

① **Device-resident outputs** (contract §3.6a): `am_infer_params_t` gains a tail-appended `device_resident_outputs` (opt-in u32, **default 0 = full readback, identical to 1.8**; 1 = request residency, unsupported runtimes return explicit `notSupported` with no silent downgrade) plus `am_device_filter_t device_filter` (declarative enabled/class_id/min_confidence, no host callbacks; the filter shapes delivery only, never the inference). Resident results carry `amv_result_t.device_resident=1` with an opaque `device_outputs_token` (NULL tensor data pointers, valid dtype/shape metadata); the new export `amv_result_device_readout` reads out per tensor via the two-phase capacity protocol (same as `amc_frame_encode`: retry once with the required size; repeatable within the result lifetime; release frees the device side and invalidates the token). An independent device-memory ledger `device_resident_budget_bytes` (default 64 MiB, separate from the host result envelope, lower-only, over-limit submissions rejected with `sdk.resourceExhausted`) plus stats observability; no new capability bit (param opt-in, not an environment capability); the OV remote arm has no device output binding path and returns explicit `notSupported`. ② **Count semantics: the two forms are separate and not interchangeable** — resident + supported detect-head filter delivers `detect.count` = **filtered candidate count** (pre-NMS, pre-geometric-culling) as observation metadata only, never final detections/alerting/tracking/business statistics (zero with the filter disabled is a placeholder, not an empty-frame signal); the non-resident default path is unchanged (decoded, deduplicated final instances) and explicit non-resident filtering applies the same predicate to the decoded instance list (count = filtered instances). Empty-frame decisions must wait until all contract empty-frame gating preconditions hold. ③ **New export `amc_frame_encode_gpu`** (§2.12 GPU frame encode input face): same opts/two-phase capacity/32 MiB cap/stateless/any-thread semantics as `amc_frame_encode`, input `am_gpu_frame_ref_t` consumed within the lease borrow window. ④ **UV addressing P1 fix (behavior change, ABI unchanged)**: CUDA direct transfer drops the k/k+1 dual mapping (next-slice luma read as chroma — pseudo-UV color corruption plus out-of-bounds on tail slices) in favor of a D3D11 VideoProcessor BGRA transit with an RGB-domain resampling kernel (same domain as the CPU pixel path); the registered residual is VP bilinear vs CPU nearest-neighbor chroma (≤75/255 at synthetic hard chroma edges, contract §3.3a), and the cross-domain box-drift budget was re-anchored by measurement at ≈2px@640 per domain crossed (rationale on file). ⑤ subresource flat-slice semantics clarification (§2.6a, docs/header comments, no behavior change). ⑥ **`amc_frame_encode` tight-pitch NV12 rejection fixed (v0.8.6; defect fix, ABI unchanged)**: since v0.3.0 the validation gate modeled the interleaved UV plane with bpp=2 and required `strides[1] ≥ 2×width`, rejecting the legal UV-pitch-equals-width layout (the D3D11/ffmpeg standard form) with `sdk.invalidArgument`, while the encoder core already read the UV plane correctly at row-bytes = width — availability defect only, zero misread risk; tight and padded layouts now produce byte-identical output, and callers that padded strides to work around it can pass tight views directly.

**谁受影响 / Who is affected**：采用驻留输出或 GPU 帧编码的新调用方；CUDA 直传使用者（UV 修复自动生效，既有跨域对拍阈值需按重定依据核对）；既有调用方（像素路径、非驻留全量读回、既有编码入口）零改动——尾部追加经 `struct_size` 协商，1.8 init 请求被 1.9 DLL 正常接受。

New callers adopting residency or GPU frame encode; CUDA direct-transfer users (the UV fix takes effect automatically, existing cross-domain parity thresholds need re-checking against the re-anchored budget); existing callers (pixel path, non-resident full readback, existing encode entry) see zero change — tail append negotiates via `struct_size` and 1.8 init requests are accepted by 1.9 DLLs.

**怎么迁 / How to migrate**：不需要迁移即保持 1.8 现状（驻留默认关；UV 修复属缺陷修复，无需调用方动作）。采用驻留：①核对 `amv_get_abi_version` ≥1.9；②`am_infer_params_t` 清零填 `struct_size` 后置 `device_resident_outputs=1`，可选填 `am_device_filter_t`；③结果按 `device_resident`/`device_outputs_token` 判别，逐张量走 `amv_result_device_readout` 两段式读出（capacity 不足按所需大小重试）；④账本预算仅可下调（`amv_set_limits`），超限提交返回 `sdk.resourceExhausted`，按取用/确认节奏规划驻留占用；⑤驻留筛选计数仅作观测，业务决策走读出实例或非驻留路径，空帧门控前提未全成立前不得以筛选零作跳帧或业务判断。GPU 帧编码：`amc_frame_encode_gpu` 与像素编码同款两段式调用，纹理引用在租约借用期内有效。UV 修复后：既有跨预处理域对拍阈值按重定依据（每跨一域 ≈2px@640）核对，颜色正确性由 uv_truth 真值门承载。

No migration is needed to stay at 1.8 semantics (residency off by default; the UV fix is a defect fix requiring no caller action). To adopt residency: check `amv_get_abi_version` ≥1.9; zero-fill `am_infer_params_t`, set `struct_size`, then `device_resident_outputs=1` with an optional `am_device_filter_t`; branch on `device_resident`/`device_outputs_token` and read out per tensor via the two-phase `amv_result_device_readout` (retry with the required size on insufficient capacity); the ledger budget is lower-only via `amv_set_limits` and over-limit submissions return `sdk.resourceExhausted` — plan steady-state occupancy around fetch/ack cadence; treat resident filtered counts as observation only — business decisions go through read-out instances or the non-resident path, and a filtered zero never gates skipping or business calls until all empty-frame preconditions hold. GPU frame encode: `amc_frame_encode_gpu` uses the same two-phase call shape as the pixel encode, with the texture reference valid inside the lease borrow window. After the UV fix, re-check existing cross-domain parity thresholds against the re-anchored budget (≈2px@640 per domain crossed); color correctness is covered by the uv_truth gates.

**不迁会怎样 / If you don't migrate**：与 1.8 行为一致——驻留不用即无感（默认全量读回）；`amc_frame_encode_gpu` 不调即无影响；UV 修复对 CUDA 直传使用方自动生效（缺陷修复，无需迁移动作），但沿用旧跨域阈值的对拍可能在色度边缘出现框漂误判，应按重定依据核对；1.8 调用方与 1.9 DLL 在次版本兼容规则内互不破坏。

Staying put keeps 1.8 behavior — residency unused is invisible (full readback by default); `amc_frame_encode_gpu` unused has no impact; the UV fix applies automatically to CUDA direct-transfer users (defect fix, no migration action), though parity checks kept on the old cross-domain thresholds may misjudge box drift at chroma edges and should be re-checked against the re-anchored budget. 1.8 callers and 1.9 DLLs stay compatible under the minor-version rules.

**未验项与缺陷披露 / Unverified items and defect disclosures**：ABI 1.9 的接口随 v0.8.4（2026-11-21，仅源码版）定版，Windows 二进制自 v0.8.6（2026-12-02）起提供；`amc_frame_encode_gpu` 在 v0.8.4 只有公开头声明、自 v0.8.6 起有实现。发布状态以 [RELEASE_STATUS](RELEASE_STATUS.md) 为准。计数合同定稿验证：[sdk-abi19-u3b-count-contract-20261120](verification/sdk-abi19-u3b-count-contract-20261120.md)；UV 修复缺陷披露（影响边界自 v0.3.0 起 CUDA 直传每帧色保真+登记残差+跨域框漂预算重定依据）：[sdk-abi19-uvfix-20261120](verification/sdk-abi19-uvfix-20261120.md)。

The ABI 1.9 interface was finalized with v0.8.4 (2026-11-21, source-only); Windows binaries on ABI 1.9 ship from v0.8.6 (2026-12-02), and `amc_frame_encode_gpu` — declared without an implementation in v0.8.4 — is implemented from v0.8.6 on. Release status follows [RELEASE_STATUS](RELEASE_STATUS.md). Count-contract finalization verification: [sdk-abi19-u3b-count-contract-20261120](verification/sdk-abi19-u3b-count-contract-20261120.md); UV-fix defect disclosure (impact boundary spanning every CUDA-direct frame since v0.3.0, registered residual, and the re-anchored cross-domain box-drift budget rationale): [sdk-abi19-uvfix-20261120](verification/sdk-abi19-uvfix-20261120.md).

## v0.8.6 → v0.8.7（2026-12-03 修复版；C ABI 1.9 不变，`AM_ABI_VERSION` 65545 不变）

**变了什么 / What changed**：无 ABI、接口、布局或导出变化——三个 C 头文件自 v0.8.6 以来零改动。升级方式是直接替换两个 DLL，头文件与绑定的接口不变（Python 与 C# 绑定源码有更新：按平台取库名、装载可移植；Windows 上调用方的装载行为不变，无需改代码）。行为变化三处，均为缺陷修复、自首个公开快照起就在：①Windows 卸载泄漏修复——两个库的卸载钩子登记在不被调用的节里、从未执行，同一进程里反复装载、卸载两个库的宿主每轮泄漏句柄域表；装载一次常驻的用法不受影响。②Windows 上装载 FFmpeg 运行库组件时依赖改从运行库目录解析——`LoadLibraryExW` 先找被装载库所在目录，再找程序目录与系统目录，不再看 PATH 与当前目录；运行库放在独立目录、不改 PATH 的部署此前装不齐组件（解码、录像写、推流入口都受影响）；**这组搜索标志需要 Windows 8 / Server 2012 及以上**（Windows 7 须装 KB2533623）——在这两个版本上先确认系统版本或安装补丁再升级。③FILE 源读回不再丢首包——此前读回 SDK 写出的录像时首包（起头关键帧）丢失、下一包被错标成关键帧；依赖录像起头完整性的使用方（时间戳对齐、起头即解、逐包审计）自动受益。

**谁受影响 / Who is affected**：同一进程反复装卸两个库的 Windows 宿主（泄漏停止）；把运行库放独立目录且不改 PATH 的部署（装载恢复可用）；经 FILE 源读回 SDK 录像的使用方（首包恢复）。其余调用方零改动。

**怎么迁 / How to migrate**：替换两个 DLL 即完成；无参数、结构或枚举变化。仅 Windows 7 / Server 2008 R2 需先装 KB2533623（或升级系统）。

**不迁会怎样 / If you don't migrate**：留在 v0.8.6 即继续带着三处修复前的行为——反复装卸持续泄漏、独立目录部署的编码档运行库装不齐、FILE 读回缺首包。

## v0.8.6 → v0.8.7 (2026-12-03 fix release; C ABI 1.9 unchanged, `AM_ABI_VERSION` 65545)

What changed: no ABI, interface, layout or export change — the three C headers have zero changes since v0.8.6. Upgrade by replacing the two DLLs; the header and binding interfaces are unchanged (the Python and C# binding sources are updated — per-platform library names and portable loading; on Windows the loading behavior for callers is unchanged, no code changes needed). Three behavior changes, all defect fixes present since the first public snapshot: (1) the Windows unload-hook leak — the hooks were registered in a never-called section, so hosts that repeatedly load and unload the two libraries in one process leaked handle-domain tables every round; a load-once-resident host is unaffected. (2) FFmpeg runtime components resolve their dependencies from the runtime directory on Windows — `LoadLibraryExW` searches the loaded library's own directory first, then the application and system directories; PATH and the current directory are no longer consulted. Deployments keeping the runtime in its own directory without touching PATH previously could not load the encode-profile components (decode, archive write and stream push were affected); **these search flags require Windows 8 / Server 2012 or later** (Windows 7 with KB2533623) — check the OS level or install the hotfix before upgrading on those. (3) FILE-source read-back no longer drops the first packet — previously the first packet (the IDR that starts the recording) was lost and the next packet was mislabelled as a keyframe; consumers relying on the recording's beginning (timestamp alignment, decode-from-start, per-packet audits) benefit automatically.

Who is affected: Windows hosts that repeatedly load/unload the two libraries in one process (the leak stops); deployments keeping the runtime in its own directory without PATH changes (loading works again); consumers reading SDK recordings back through a FILE source (first packet restored). Everyone else: no changes.

How to migrate: replace the two DLLs; no parameter, structure or enum changes. Only on Windows 7 / Server 2008 R2, install KB2533623 (or upgrade) first.

If you don't migrate: staying on v0.8.6 keeps the pre-fix behavior of all three — repeated load/unload keeps leaking, an own-directory encode runtime fails to load, and FILE read-back misses the first packet.

## ABI 1.9 → 2.0（v0.9.0，2026-12-08 发布；`AM_ABI_VERSION` 65545→131072；不兼容变更）

**变了什么 / What changed**：C ABI 主版本 1→2——相机接入侧的加密功能整体移除。`rtsps://` 流、`https://` MJPEG 流与 ISAPI HTTPS 抓拍三种加密入口不再被接受，打开或抓拍返回既有 `camera.urlInvalid`；探测调用遇到加密候选整次返回 `AM_ERR_CAMERA_URL_INVALID`。故障类别 `AM_FAULT_TLS` 与探测状态 `AM_PROBE_TLS` 移除，数值 6 在两个枚举中保留不分配、不报告、不复用；配套的传输安全分类、固定脱敏文案与日志回调窗口合同一并移除。不再发布带加密的 FFmpeg 运行库档。导出名与两个 DLL 文件名不变。

The C ABI major version moves 1→2 — camera-side encrypted input is removed end to end. `rtsps://` streams, `https://` MJPEG streams and ISAPI HTTPS captures are no longer accepted: opening or capturing returns the existing `camera.urlInvalid`, and a probe call encountering an encrypted candidate fails the whole probe with `AM_ERR_CAMERA_URL_INVALID`. The fault class `AM_FAULT_TLS` and probe status `AM_PROBE_TLS` are removed — value 6 stays reserved in both enums (never allocated, never reported, never reused) — and the companion transport-security classification, fixed sanitized messages and the log-callback window contract are removed with them. No encrypted FFmpeg runtime profile ships anymore. Export names and the two DLL file names are unchanged.

**谁受影响 / Who is affected**：①用了加密地址（`rtsps://` 流、`https://` MJPEG 流、ISAPI HTTPS 端点）的调用方；②读了数值 6 或引用两个已删常量的调用方——C/C++ 侧编译失败，新头文件与绑定不再定义它们；③**全部调用方**——主版本变了，头文件、绑定与两个 DLL 必须同批更换，1.x 的初始化请求会被 2.0 的库拒绝。

(1) Callers using encrypted addresses (`rtsps://` streams, `https://` MJPEG streams, ISAPI HTTPS endpoints); (2) callers reading value 6 or referencing the two removed constants — C/C++ compilation fails, since the new headers and bindings no longer define them; (3) **every caller** — the major version changed, so headers, bindings and the two DLLs must be replaced together; 1.x init requests are rejected by 2.0 libraries.

**怎么迁 / How to migrate**：①同批更换头文件、绑定与两个 DLL，并核对 `am?_get_abi_version()` 返回 131072。v0.9.0 起实际返回 131073（2.1，见下节）。②加密地址改明文：`rtsps://…` → `rtsp://…`（默认端口 554）、`https://…` → `http://…`、ISAPI 改用设备 HTTP 端点。③删除依赖数值 6 与两个已删常量的代码；需要同时兼容 1.x 与 2.x 两个版本库的调用方，把 6 当「未知或保留值」容错——1.x 的库会报告它，2.0 不会。④SDK 没有跳过或放宽校验的替代入口；现场确实需要加密传输的，留在 1.x 线的最后一个发布版。

Replace the headers, bindings and the two DLLs together, and verify `am?_get_abi_version()` returns 131072. From v0.9.0 it actually returns 131073 (2.1, see the next section). Switch encrypted URLs to plaintext: `rtsps://…` → `rtsp://…` (default port 554), `https://…` → `http://…`, and use the device's HTTP endpoint for ISAPI. Remove code that depends on value 6 or the two removed constants; callers that must work with both 1.x and 2.x libraries treat 6 as an "unknown or reserved" value — 1.x libraries report it, 2.0 does not. The SDK provides no entry that skips or relaxes verification; deployments that genuinely need encrypted transport should stay on the last 1.x release.

**不迁会怎样 / If you don't migrate**：留在 1.x 的库照常工作，不强制升级。新旧混搭（新库配旧头文件或旧绑定、旧库配新头文件或新绑定）在初始化时返回 `sdk.abiUnsupported`，不会按错误布局执行；把加密地址交给 2.0 的库，按上文「变了什么」所述在入口被拒。

Staying on 1.x libraries keeps working — no forced upgrade. Mixed pairings (new library with old headers or bindings, or the reverse) fail initialization with `sdk.abiUnsupported` and never execute against a wrong layout; handing an encrypted address to a 2.0 library is rejected at the entry as described under "What changed" above.

**未验项 / Unverified items**：本段随 v0.9.0 交付（2026-12-08 发布），发布状态以 [RELEASE_STATUS](RELEASE_STATUS.md) 为准；Windows x64 本机、Linux x86_64 容器与 Linux ARM64 真机已实测——功能门清单 Windows 基线口径 37 门、容器 37 门（2026-12-07，受验提交 `ec8556e`）与真机 37 门（Jetson Orin Nano，主干快照 `5b78fb6`，2026-12-08 设备批）全绿，发布提交 `70ec88c` 上三平台 37 门复验全绿（2026-12-08），读数见 [RELEASE_STATUS](RELEASE_STATUS.md) v0.9.0 验证状态快照；安卓尚未实测（本版不随版发布，如实登记）；随包 Windows 运行库已按去除传输加密的配方重出并登记（2026-12-07，构建记录 `encode-20261207.json`）。

This section ships with v0.9.0 (published 2026-12-08); release status follows [RELEASE_STATUS](RELEASE_STATUS.md). Windows x64 (host), Linux x86_64 (container) and the Linux ARM64 device have been measured — the Windows baseline-profile 37-gate list and the container 37-gate list (2026-12-07, verified commit `ec8556e`) and the device 37-gate list (Jetson Orin Nano, mainline snapshot `5b78fb6`, 2026-12-08 device batch) are all green, the three-platform 37-gate re-verification on release commit `70ec88c` is all green (2026-12-08), readings in the v0.9.0 section of [RELEASE_STATUS](RELEASE_STATUS.md); Android is not yet measured (it does not ship in this version, recorded honestly); the Windows bundled runtime has been rebuilt with the transport-encryption-free recipe and registered (2026-12-07, build record `encode-20261207.json`).

## ABI 2.0 → 2.1（v0.9.0，2026-12-08 发布；`AM_ABI_VERSION` 131072→131073；兼容新增）

兼容范围：`am_backend_e` 尾追 `AM_BACKEND_RKNN=5`（目标平台域为 Linux aarch64 与 Android arm64 的 RK3588）、后端矩阵增第六行（Windows 上 hw=0、deps=0、note 报平台不支持）、推理硬件报告 device_probe 追加可选成员 `npu`——不使用新值的调用方行为与 2.0 完全一致，结构布局与导出面零变化。引擎实现进行中：当前构建对 backend=5 按候选失败处理——有序候选 `allow_fallback=1` 时转下一候选，`allow_fallback=0`、仅 RKNN 候选与旧式单后端入口确定性返回 `sdk.notSupported`；设备实测随引擎批次；运行库 `librknnrt.so` 分发闸未解除前不进任何发布候选包。发布状态以 [RELEASE_STATUS](RELEASE_STATUS.md) 为准。

## ABI 2.0 → 2.1 (v0.9.0, published 2026-12-08; `AM_ABI_VERSION` 131072→131073; compatible addition)

Compatibility scope: `AM_BACKEND_RKNN=5` appended to `am_backend_e` (target platform domain Linux aarch64 and Android arm64 / RK3588), a sixth backend-matrix row (on Windows hw=0, deps=0, the note reports the platform as unsupported), and an optional `npu` member in the device probe of the inference hardware report — callers not using the new values behave exactly as on 2.0; structure layouts and the export surface are unchanged. The engine implementation is in progress: current builds treat backend=5 as a candidate failure — ordered candidates with `allow_fallback=1` move to the next candidate, while `allow_fallback=0`, RKNN-only selections and the legacy single-backend entries deterministically return `sdk.notSupported`; device measurement follows the engine batch; the bundled `librknnrt.so` distribution gate stays closed — it enters no release candidate until cleared. Release status follows [RELEASE_STATUS](RELEASE_STATUS.md).

## ABI 2.1 → 2.2（v0.10.0，2026-12-09 发布；`AM_ABI_VERSION` 131073→131074；兼容新增）

**变了什么 / What changed**：camera 侧受管 RTSP 认证防锁号（OpenSpec `managed-rtsp-auth-guard`，Refs #52）——`am_source_desc_s` 与 `am_probe_request_s` 尾部追加 `uint64_t auth_guard`（源描述偏移 64、旧 64 字节→新 72；探测请求偏移 32、旧 32→新 40）；`am_auth_guard_e` 三值（`AM_AUTH_GUARD_OFF=0` 默认、`AM_AUTH_GUARD_STRICT=1`、`AM_AUTH_GUARD_FORBIDDEN_FINAL=2` 标志位，合法取值 0/1/3，单独 2 按无效参数拒绝）；`am_source_event_e` 尾追 `AM_EVENT_AUTH_REJECTED`；固定原因串 `camera.credentialsRejectedFinal` 与 `camera.authForbidden`。STRICT 下源订阅与流探测两入口打开失败按结构化返回码终态判定并锁存凭据代——该代不再发起连接，事件随 AUTH_WAITING 状态发出；恢复仅显式新凭据代（同凭据重提交亦构成新代、恰一次重试）。既有语义零变更：数值错误码不新增、`amc_*`/`amv_*` 导出面零新增、运行库相关合同零改动。发布状态以 [RELEASE_STATUS](RELEASE_STATUS.md) 为准。

The managed RTSP authentication guard on the camera side (OpenSpec `managed-rtsp-auth-guard`, #52): a tail-appended `uint64_t auth_guard` on `am_source_desc_s` and `am_probe_request_s` (source desc offset 64, old 64 bytes → new 72; probe request offset 32, old 32 → new 40); the three values of `am_auth_guard_e` (`AM_AUTH_GUARD_OFF=0` default, `AM_AUTH_GUARD_STRICT=1`, `AM_AUTH_GUARD_FORBIDDEN_FINAL=2` flag bit; valid values 0/1/3, a bare 2 is rejected as invalid argument); `AM_EVENT_AUTH_REJECTED` appended to `am_source_event_e`; the fixed reason strings `camera.credentialsRejectedFinal` and `camera.authForbidden`. Under STRICT, an open failure on either entry (source subscription and stream probe) is judged from structured return codes and latches the credential generation — no further connections for that generation, the event rides the AUTH_WAITING state; recovery is explicit new credential generations only (resubmitting the same content also forms a new generation with exactly one retry). Existing semantics are unchanged: no new numeric error codes, no new `amc_*`/`amv_*` exports, no runtime-related contract change. Release status follows [RELEASE_STATUS](RELEASE_STATUS.md).

**谁受影响 / Who is affected**：不启用守卫的调用方零影响——`auth_guard=0`（默认）行为与 2.1 完全一致；按旧版结构大小（源描述 struct_size=64、探测请求 32）声明的调用方一律按关闭态处理，新库不得因其未提供该字段而拒绝，旧结构大小不必改。2.1 的 init 请求被 2.2 DLL 正常接受。

Callers who do not enable the guard are unaffected — `auth_guard=0` (the default) behaves exactly as on 2.1; callers declaring the old struct sizes (source desc struct_size=64, probe request 32) are always treated as OFF and the new library must not reject them for not providing the field, so old struct sizes need no change. 2.1 init requests are accepted by 2.2 libraries.

**怎么迁 / How to migrate**：不需要迁移即保持现状（默认关闭）。采用 STRICT：①核对 `amc_get_abi_version` 报告 2.2；②`am_source_desc_t` 清零填 `struct_size`（新大小 72）后置 `auth_guard`（1；403 也需计入终态时置 3＝STRICT＋FORBIDDEN_FINAL）；③消费事件：收到 `AM_EVENT_AUTH_REJECTED`（按枚举值判别，不解析文本）即停用该凭据代；④恢复＝经 `amc_credentials_set`/`amc_credentials_set_provider` 显式提交新代（同凭据重提交亦可，构成一次重试机会），`amc_credentials_invalidate` 同样清锁存；⑤探测入口 `am_probe_request_t.auth_guard` 同构同义（守卫非 0 时候选含非 RTSP 地址整次拒绝；锁存期内同上下文同地址且凭据内容相同的探测请求一律返回认证失败）。原按错误文本判认证终态的宿主兜底，以等强度验收记录为依据撤除，撤后以事件为机器判别。Rust 直依赖调用方：`open_input` 一族已改带类别枚举的结构化错误（401/403 分立，`Display` 文案不变、现有调用方零改动）——过渡期便利，可渐进迁移，DLL 线切换时以 C ABI 为准。

No migration is needed to stay put (default off). To adopt STRICT: (1) verify `amc_get_abi_version` reports 2.2; (2) zero-fill `am_source_desc_t`, set `struct_size` (new size 72), then `auth_guard` (1; use 3 = STRICT + FORBIDDEN_FINAL when 403 should also count toward the terminal state); (3) consume the event — on `AM_EVENT_AUTH_REJECTED` (discriminated by enum value, never by text) disable that credential generation; (4) recover by explicitly submitting a new generation via `amc_credentials_set`/`amc_credentials_set_provider` (resubmitting the same content also works and grants one retry), `amc_credentials_invalidate` clears the latch too; (5) the probe entry `am_probe_request_t.auth_guard` is symmetric (a non-zero guard with any non-RTSP candidate fails the whole request; while a latch is held, a probe with the same context, address and credential content always returns authentication failure). Hosts matching error text as the terminal-auth signal may drop that fallback on the strength-parity acceptance record and use the event as the machine signal. For direct Rust consumers, the `open_input` family now carries structured category enums (401/403 separate; `Display` texts unchanged, existing callers unaffected) — a transitional convenience to migrate gradually; the C ABI is authoritative when switching to the DLL line.

**不迁会怎样 / If you don't migrate**：与 2.1 行为完全一致——守卫不用即无感，401 仍走既有 AUTH_WAITING 事件序列；相机锁号防线仍在宿主侧兜底（文本匹配或自行计数），SDK 不做终态锁存与零新增发送保证；旧结构大小的调用方与新库在次版本兼容规则内互不破坏。

Identical to 2.1 behavior — the unused guard is invisible and 401s keep following the existing AUTH_WAITING event sequence; the camera lock-out defense stays on the host side (text matching or own accounting) with no SDK terminal latch or zero-additional-send guarantee; old-struct-size callers and new libraries stay compatible under the minor-version rules.

## ABI 2.2 → 2.3（未发布；`AM_ABI_VERSION` 131074→131075；兼容新增）

**变了什么 / What changed**：vision 侧 CPU 会话收尾自旋可选停转（OpenSpec `cpu-session-idle-stop`，Refs #129）——`am_backend_selection_t` 尾部追加 `const amv_load_options_t* options`（偏移 32、旧 32 字节→新 40），新增可演进结构 `amv_load_options_t`（`struct_size`/`cpu_idle_stop`/`reserved`，12 字节）。`cpu_idle_stop=1` 时最终建成的 ONNX Runtime CPU 会话设置 `session.force_spinning_stop=1`（最后一个 Run 返回时停转内部线程池），含从其它候选回退到 CPU 的情形；非 CPU 候选（OpenVINO EP/CUDA/DirectML）、RKNN 与原生 OpenVINO 引擎忽略该选项且不报错。校验在候选尝试前同步完成：`reserved` 非 0 或 `cpu_idle_stop` 非 0/1 返回 `sdk.invalidArgument`，`options.struct_size` 低于 12 返回 `sdk.structSizeInvalid`，且不产生尝试记录。既有语义零变更：数值错误码不新增、`amc_*`/`amv_*` 导出面零新增、运行库相关合同零改动。

CPU-session idle-spin opt-out on the vision side (OpenSpec `cpu-session-idle-stop`, #129): a tail-appended `const amv_load_options_t* options` on `am_backend_selection_t` (offset 32, old 32 bytes → new 40) plus the new evolvable `amv_load_options_t` (`struct_size`/`cpu_idle_stop`/`reserved`, 12 bytes). With `cpu_idle_stop=1`, the finally-built ONNX Runtime CPU session sets `session.force_spinning_stop=1` (internal thread pools stop spinning when the last Run returns), including fallback-to-CPU outcomes; non-CPU candidates (OpenVINO EP/CUDA/DirectML), RKNN and the native OpenVINO engine ignore the option without error. Validation completes synchronously before any candidate attempt: a non-zero `reserved` or `cpu_idle_stop` outside 0/1 returns `sdk.invalidArgument`, an `options.struct_size` below 12 returns `sdk.structSizeInvalid`, and no attempt record is produced. Existing semantics are unchanged: no new numeric error codes, no new exports, no runtime-related contract change.

**谁受影响 / Who is affected**：不提供选项的调用方零影响——`options=NULL`、全零选项与按旧版结构大小（32 字节）声明的调用方行为与 2.2 完全一致，新库不得因未提供该字段而拒绝，旧结构大小不必改。2.2 的 init 请求被 2.3 DLL 正常接受。

Callers who do not provide the option are unaffected — `options=NULL`, all-zero options and callers declaring the old struct size (32 bytes) behave exactly as on 2.2, and the new library must not reject them for omitting the field, so old struct sizes need no change. 2.2 init requests are accepted by 2.3 libraries.

**怎么迁 / How to migrate**：不需要迁移即保持现状。采用停转：①核对 `amv_get_abi_version` 报告 2.3；②`amv_load_options_t` 清零后填 `struct_size=12`，需要停转置 `cpu_idle_stop=1`（默认自旋保持 0）；③`am_backend_selection_t` 清零填 `struct_size=40` 并把 `options` 指向该结构；④线程数参数、候选顺序与回退策略不变，选项只影响最终为 CPU 的 ORT 会话。运行库适用性：不做版本探测，按上游引入版本声明——`session.force_spinning_stop` 自上游 ONNX Runtime 1.12 起提供，本仓装载预检要求运行库 1.24 线及以上，受支持运行库均不低于上游引入版本，选项在全部受支持运行库上生效。

No migration is needed to stay put. To adopt the stop: (1) verify `amv_get_abi_version` reports 2.3; (2) zero-fill `amv_load_options_t` with `struct_size=12` and set `cpu_idle_stop=1` (keep 0 for the default spinning); (3) zero-fill `am_backend_selection_t` with `struct_size=40` and point `options` at that structure; (4) thread counts, candidate order and fallback policy are unchanged — the option only affects ORT sessions finally built for CPU. Runtime applicability: no version probing; applicability is declared from the upstream introduction — `session.force_spinning_stop` exists since upstream ONNX Runtime 1.12, this repository's load precheck requires the 1.24 line or newer, every supported runtime is at or above the upstream introduction version, and the option is effective on all supported runtimes.

**不迁会怎样 / If you don't migrate**：与 2.2 行为完全一致——选项不用即无感，CPU 会话保持默认自旋；旧结构大小的调用方与新库在次版本兼容规则内互不破坏。

Identical to 2.2 behavior — the unused option is invisible and CPU sessions keep the default spinning; old-struct-size callers and new libraries stay compatible under the minor-version rules.
