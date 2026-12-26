# FrameBraid 双 SDK 接入说明

开发版 C# 支持 `ContinuousJpeg` 拉取连续快照、`SubmitEncodedBatch` 提交 JPEG/PNG 批次，以及双库 `GetStats()` 和 `GetLimits()`。先释放订阅再关闭源。对批次逐项检查 RequestId，非零项逐个取回并确认，零值项读取 RejectCode。

### C# 版本查询（开发版绑定）

初始化前分别调用 `SdkVersion.Camera()` 和 `SdkVersion.Vision()`。返回值中的 `PackageVersion`、`AbiMajor`、`AbiMinor`、`BuildTarget`、`RuntimeNotes` 是托管快照，无需释放。装载失败捕获 `SdkLoadException`，检查 `LibraryName` 和 `InnerException`。原生状态失败捕获 `SdkException`。版本相同仍需核对能力、依赖和制品哈希。

### RK3588 · development builds / 开发版

Development builds include the RKNN backend. Android arm64 `libam_vision.so` passed synthetic FP16 and INT8 cases. Linux ARM64 passed stub tests only. Linux RK3588 hardware remains unverified. Windows DLLs do not support RKNN. Supply the runtime separately pending distribution clearance. / 开发版已接通 RK3588 原生推理。Android arm64 的 `libam_vision.so` 已验证 FP16、INT8 合成模型，Linux ARM64 仅通过 RKNN 替身测试，Linux RK3588 实机待验。Windows DLL 不支持 RKNN。运行库待授权，未随包。

Use the matching [Rockchip Toolkit2](https://github.com/airockchip/rknn-toolkit2) to convert a trusted model for RK3588. Supply a directory containing `librknnrt.so` in `runtime_dirs_utf8`, then request `AM_BACKEND_RKNN` with `strict=1` and pass the RKNN file or bytes. No ORT is needed in a native-only directory. Use float32 tensors, NCHW for images. Check `execution.actual` and probe hardware after loading. A backend list cannot convert RKNN bytes to ONNX.

使用与设备兼容的 Toolkit2 转换模型。按 runtime_dirs、AM_SDK_RKNN_DIR、可执行文件旁 vendor/rknpu/android-arm64 或 linux-arm64 查找库，进程固定首次成功加载的路径。最低运行库 1.4.0，可读驱动最低 0.8.2，推荐 0.9.8 以上。最低要求不保证模型兼容，实测新版模型需单独提供 2.5.0。纯 RKNN 目录可独立初始化，含 ORT 时仍执行原初始化。模型档案要求名称和静态形状匹配，RAW 输出保持运行库查询布局并转 float32。模型与驱动均不随包。记录错误时检查 amv_get_last_error，涉及硬件版本请先调用 amv_probe_inference_hardware。

安全像素输入：优先使用Python `owner.pixels().infer(model, asynchronous=True)` 或C# `owner.Pixels().Submit(model)`；门面在调用期间锁定拥有者并保持GC根。异步默认复制，提交返回后可归还共享借用，结果仍须wait/fetch/ack。`copy_planes/CopyPlanes`是额外复制；Python RgbBuffer复制构造，C#原构造仍pin用户数组，`RgbBuffer.Copy`才隔离原数组写入。旧裸视图需调用方保护。见[验证](../docs/verification/sdk-r4-owned-pixels-20261027.md)。

Python Model.notifications/C# TryTakeNotification每模型最多保留256条提示，满时丢旧。notifications_dropped/NotificationsDropped只计语言缓冲丢失；通知不保证完整，请保留提交ID并查询/fetch/ack结果。同一模型内，异步推理的完成通知按执行完成顺序送达（合同§3.7；被替换与未执行即收口的请求不在该承诺内）。注销保留已入队提示，原生屏障完成前固定回调拥有者。

自动线程预算（#80）  首次初始化默认并行度为 max(1,min(总预算−1,4))，后续 0 继承；默认 intra_threads 在剩余预算至少 2 时为 2，否则为 1。单个默认 CPU 模型在预算 2～5 时可容纳一个通知线程。单线程、显式占满及多模型或后端额外开销仍受总预算限制。

Automatic thread sizing (#80) uses max(1,min(total−1,4)) workers on first initialization. Later zero values inherit the executor. Default intra-op threads are two if at least two slots remain, otherwise one. A single default CPU model leaves room for one notification thread at budgets of two or more. Explicit settings and additional models or providers remain subject to the total cap.

绑定参数对齐（v0.3.2）：Python 与 C# 绑定统一透传 init 线程参数（`infer_threads`/`total_thread_budget`/`domain_infer_slots`/`feature_flags`，0/缺省=SDK 自适应）、模型加载 `intra_threads`（0=SDK 默认，从 total_thread_budget 记账）、推理 `confidence` 阈值、抓图 `deadline_ms`（0=SDK 默认）、帧订阅 PULL 队列参数（`queue_max_items`/`queue_max_bytes`；PUSH 待回调封装开放，当前绑定层拒绝）、`open_source` 的 `stream`（`"main"`/`"sub"` 子码流，缺省按协议取默认）；C# `abi_version` 与像素视图 magic 引用生成常量 `AbiConstants`（随 `generate-csharp-types.py` 同步，勿手改）。

Rust辅助`am_camera::media::h264::session::H264Hub`未发布调整：每实例16个当前源，超过返回`DenyReason::TooManySources`；穷举match需补分支。停止但未退出时继续NotReady且不新开线程，旧订阅Drop绑定原Core。此辅助公开Rust API与C ABI额度分开，不自动合并多个Hub或强杀用户resolver，见[验证](../docs/verification/sdk-r3-rust-hub-20261027.md)。

本地未发布域索引：每库4096句柄/4096 Buffer上限不变，首次登记按固定容量预留；Windows x64索引与隔离区引用槽共229376字节，另计Entry/token/服务体和原生内存，空闲容量到域卸载才回收。首次内存不足资源拒绝，不发布对象；此基础存储与Context载荷预算分列，不是RSS上限。C ABI/绑定不变，见[记录](../docs/verification/sdk-r3-domain-registry-20261027.md)。

本地未发布R3：内部Context服务登记使用16个内联槽（Windows x64为512字节），按需关闭钩子对象为8个弱引用槽（本体136字节，不含Arc头）。固定基础存储与控制载荷预算分列，不是零分配或RSS上限。直接操作`Context.services`/`CloseHooks`的Rust源码调用方须按匹配提交重编译并使用新登记方法；C布局、导出及绑定不变。见[验证](../docs/verification/sdk-r3-context-services-20261027.md)。

## Admission statistics and metadata / 准入统计与元数据

未发布修复：独立解码submit的真实入队/预算拒绝纳入Context累计计数，参数错误不作背压，reset不清历史；混合来源的accepted不代表唯一帧数。订阅对象、最大队列引用槽与缩放预设容量占控制额度，直到最后对象引用释放；载荷另计，低控制预算可明确拒绝。见[验证及剩余差异](../docs/verification/sdk-r3-budget-audit-20261027.md)。当前统计查询只实现NULL/`context`；旧对象scope合同差异仍待R4核齐，不将其冒充已支持。C ABI and external buffer ownership are unchanged.

## ISAPI interval-cache reclamation / 频率缓存回收

未发布内部修复：最后一个同源同频率连续取图订阅排空时回收该频率缓存，其他频率仍运行，已交给调用方的图片继续按`amc_image_release`释放。验证见[记录](../docs/verification/sdk-r3-capture-cache-20261027.md)，复现工具`test-camera-capture-cache.py`只使用本地Digest HTTP合成图。This fixes stale interval-cache pressure without changing ABI, endpoint rules or conservative HTTP reservations.

## Local pressure verification / 本地压力验证

新增开发工具`test-camera-pressure.py`和`test-inference-pressure.py`分别验证同源慢消费者和CPU结果/通知/共享帧隔离，命令及目标卡见[记录](../docs/verification/sdk-r3-pressure-isolation-20261027.md)。结果总配额在Context内共享；若需隔离未取结果的消费者，应使用各自Context并遵守全域预算。活共享槽不能被超时强抢，满池明确拒绝；另一池仍独立受总映射预算约束。These developer checks do not promise unlimited isolation, hardware capacity or soak acceptance.

## Local recovery verification / 本地恢复验证

Windows开发环境可运行`scripts/sdk/test-camera-recovery.py`，显式提供`--dll-dir`、`--runtime-dir`（FFmpeg）、`--mediamtx`和新的仓内`--work-dir`。默认20次故障、100次源启停及5次预热，随机回环端口、自产H.264和仅本轮合成认证，不使用相机地址；输出逐次结果与所拥有进程退出记录，拒绝覆盖旧测试目录。`test-inference-recovery-ownership.py`另需CPU ORT与合成Tensor/Batch模型目录。完整命令及范围见[验证](../docs/verification/sdk-r3-c-recovery-20261027.md)。These are local developer checks, not a hardware/soak support promise; no production interface changes.

## Local Rust H264Hub bounds / 本地Rust辅助分发约束

未发布修复：`am_camera::media::h264::session::H264Hub`的每订阅队列最多36项、8 MiB载荷（`fanout::CLIENT_QUEUE_MAX_BYTES`），GOP预滚最多35包并保留配置的字节上限。长GOP或种子超限时只先给配置，等待下一关键帧；持续视频分发不因此降采样。读取`ResyncRequired`时应重建消费端参考链，再从新关键帧继续。单包超8 MiB收到`Closed(1009, "media.packetTooLarge")`，持续不消费可收到1011；终态之后不再有新配置/包/叠层。叠层低优先级，仅保留最新一项，过载时先让位视频。订阅句柄可带类型读取会话终态：`H264Subscription::terminal()` 返回 `Option<DenyReason>`（认证被拒 `AuthFailed`；主码流非 H.264 `CodecNotSupported(编码名)`；未终态与正常停流 `None`）。终态先登记、后投递关闭消息——收到 `Closed(1008, …)` 后读取必已非空。仅 401 等价类计终态：403 不判终态、按既有退避重试（本入口保持 `None`；403 计终态的开关在 C 接口 `auth_guard`）；订阅建立前发生的认证终态不经本入口暴露（`subscribe()` 持续返回未就绪、每次订阅重新尝试，既有行为）。

This Rust helper has bounded payload and item retention, keyframe-safe resynchronization and irreversible close. It is separate from C source/subscription APIs and their Context budgets; an 8-MiB logical queue ceiling is not a process-RSS bound. Callers retain responsibility for overall source/session deployment and any messages they hold externally. See [verification](../docs/verification/sdk-r3-rust-fanout-20261027.md). No C ABI, published binaries or platform support changes.

## Local ordered model selection / 本地有序选择

有序推理后端选择（v0.2.0 起随包，ABI 1.1 r9），使用时检查`AMV_CAP_ORDERED_SELECTION`。路径和内存均可选择；最多3个(backend, device_id)候选，CPU=0、OpenVINO CPU=1、CUDA=2。`allow_fallback=false`只尝试首项；没有列CPU就不会回退CPU；`budget_ms`为1～5000软预算，不能强杀原生Session构造。运行库仍由调用方初始化，不自动替换CPU/GPU版ORT。

设备定向选择器（ABI 1.6 兼容新增，随 sdk-v08 落地、随 v0.8.0 发布，当前 v0.7.2 公开包不含）：多 GPU 机器上默认后端跟随设备枚举序（跨重启可能漂移），可用 `am_device_selector_t`（描述子串+实例序号）在 `am_backend_selection_t.device` 与 `am_decoder_config_t.device` 显式定向；完整用法、C 示例、DML 部署约束与 OpenVINO 现状见下文[设备定向（Device Selector）](#设备定向device-selector--设备定向选择器)节。

```python
with VisionContext(dll_path, [ort_directory]) as ctx:
    with ctx.load_model_selected(model_path, [(2, 0), (0, 0)],
                                 profile="pose-yolo26-e2e-coco17-v1") as model:
        print(model.get_selection_report())
```

加载失败的`SdkError.attempt_id`或C# `out attemptId`非0时，可读context尝试报告；只保留最近开始的一次，已覆盖返回resultExpired。成功模型有独立缓存，Run计数仅代表core执行/输出，不代表业务已消费。旧入口返回legacy_model而不虚构新诊断。C查询采用容量+required含NUL模式，详见ABI §3.2和`inference-selection-v1.schema.json`；查询不触发驱动/ORT操作。C#完整示例见`examples/Selection.cs`，调用示例以CPU版ORT作strict负向控制。

Python方法`load_model_memory_selected`与C# `LoadModelMemorySelected`复制接受的模型字节；原数据可在加载返回后回收。结果拥有其设备/回退字符串，模型关闭后仍可读到结果release。多模型诊断计control额度，资源不足明确拒绝，不增默认额度。加速实机/故障恢复/长跑尚未验收，见[阶段记录](../docs/verification/sdk-h5-ordered-selection-20261026.md)。

## 设备定向（Device Selector）/ 设备定向选择器

设备定向选择器（ABI 1.6 兼容新增，`AM_ABI_VERSION` 65542；随 sdk-v08 落地、随 v0.8.0 发布，当前 v0.7.2 公开包不含——调用前先按本节能力协商检查）。合同见设计文档 §3.5b 与 types §3.1。

**为什么需要**：多 GPU 机器（独显+核显/同型号多实例）上默认后端策略跟随设备枚举序，而 DXGI/CUDA 枚举序本身跨机器、跨重启漂移，不构成可解释的默认。定向键=**适配器描述子串+实例序号**：`am_device_selector_t` 的 `match_utf8` 为大小写不敏感子串（如 "arc 140t"/"rtx 5060"），`instance` 取同子串第 N 个匹配（0 起）消歧同型号多实例（如 Arc 核显双实例双 LUID）；跨重启稳定的定向以「厂商名+型号」子串为准，裸厂商名（"arc"）在多实例机器配 `instance` 消歧。匹配域排除软件适配器（WARP/软件渲染器）。子串+实例序号不依赖 DXGI 枚举序与 LUID（前者漂移、后者跨重启变化）。

**挂载点**：推理侧 `am_backend_selection_t.device`（随 `amv_model_load_selected`/`amv_model_load_memory_selected` 消费）；解码侧 `am_decoder_config_t.device`（`amc_decoder_create` 消费，定向 D3D11VA 硬解适配器）。不传（NULL 或 `match_bytes=0`）不定向，行为与旧版完全一致。

**匹配语义**：CUDA 候选=子串匹配 CUDA 设备名；DirectML/OpenVINO 候选=DXGI 适配器 Description；硬解=DXGI 适配器 Description。**CUDA 候选既有 `device_id` 继续有效，selector 与 device_id 同给时 selector 优先**（子串跨重启稳定、device_id 跟随 CUDA 枚举序；冲突时以 selector 命中为准）——新代码建议 selector。

**错误与回退语义**：子串零命中或 `instance` 越界=`sdk.invalidArgument` 同步拒绝（配置错误，不静默换卡、不回退其他适配器）；`struct_size` 非法=`sdk.structSizeInvalid`，`reserved≠0`=`sdk.invalidArgument`，match 无 NUL 终结=`sdk.utf8Invalid`。错误在消费点（init 的 selection 校验段/decoder create）同步返回，不产生部分初始化状态。**定向与回退正交**：selector 定「用哪个适配器」，回退链定「该后端不可用时换哪条路径」——定向核显后硬解失败仍按 `hw_policy`（PREFER_HW）回退软解；推理候选链中已定向候选失败后，下一候选不再受该 selector 影响。

**能力协商（完整用法）**：①加载后先核 `amv_get_abi_version` ≥1.6（旧 DLL 按次版本规则拒绝 1.6 初始化，缺新符号由加载期符号解析失败表达）；②`amv_query_capability(ctx, &out)` 检查 `out.feature_bits & AMV_CAP_DEVICE_SELECTOR`（bit12）——置位才可用本节能力，未置位按旧版行为（不传 selector）；③解码定向以 `amc_decoder_create` 的实际返回为准，零命中同码 `sdk.invalidArgument` 同步拒绝。能力查询与实际支持一致，未验证状态如实报告，不把能力位当验收。

C 示例（match:"Arc" 定向核显 DML 推理；解码侧同构——`am_decoder_config_t.device = &sel` 指向同一结构）：

```c
am_device_selector_t sel; memset(&sel, 0, sizeof sel);
sel.struct_size = sizeof sel;
sel.match_utf8  = "Arc";          /* 大小写不敏感子串；"arc 140t" 更精确 */
sel.match_bytes = 4;              /* 含 NUL 字节数 */
sel.instance    = 0;              /* 同子串首个匹配（双 Arc 实例按序消歧） */

am_backend_candidate_t cands[1] = { { AM_BACKEND_DIRECTML, 0 } };
am_backend_selection_t sel_cfg; memset(&sel_cfg, 0, sizeof sel_cfg);
sel_cfg.struct_size     = sizeof sel_cfg;
sel_cfg.candidate_count = 1;
sel_cfg.candidates      = cands;
sel_cfg.allow_fallback  = 0;      /* strict；回退链与定向正交（见上） */
sel_cfg.budget_ms       = 1500;   /* 1..5000，单次加载尝试的软预算 */
sel_cfg.device          = &sel;   /* 不定向=NULL，行为与旧版一致 */

amv_model_t* m = NULL; uint64_t attempt = 0;
int rc = amv_model_load_selected(ctx, &md, &sel_cfg, &m, &attempt);
if (rc != AM_OK) { /* rc=3 sdk.invalidArgument：零命中/越界=配置错误，检查子串拼写 */ }
```

**部署约束（DML 运行库形态，重要）**：

- 每进程单一兼容 ORT 运行库（B14 单一 ORT 合同）。**DML 包（PyPI `onnxruntime-directml` wheel，实测 1.24.4）与 CPU/CUDA 线 ORT 同进程互斥**：DML 会话已初始化后，同进程再以 CUDA 线 ORT 目录加载（legacy `amv_model_load` 与 selection 入口均实证）返回 `vision.backendConflict`（rc 1026）——SDK 显式拒绝而非静默混载，反向顺序对称；被拒后 DML 会话继续推理不受影响。
- 因此 **DML 形态按专用进程部署**：该进程 vision `runtime_dirs` 只传 DML 包目录，`AM_SDK_ORT_DIR` 与进程 PATH 也不挂 CUDA 线 ORT 目录；CUDA 与 DML 需求分进程承载。CUDA 线与 CPU 线沿用既有形态不变。
- DML 依赖检查按合同支持系统回退：运行库目录缺 DirectML.dll 时检查系统 DirectML 可见性（实测 System32 DirectML 1.15.6 可用，SDK 优先使用包内自带副本）。

**OpenVINO 现状（如实登记）**：原生引擎（backend=4，E1）GPU 定向已交付（2026-11-15 sdk-ovgpu）——selector 定向经 DXGI 存在性校验后在引擎装载期按 OV 自身设备域解析（可用性检查+FULL_DEVICE_NAME 身份核对+厂商把关，见合同 §3.5b 定向粒度条），运行库无 GPU 插件或定向适配器不可达=候选失败（stage=`gpu_device`）按回退链处理，不静默编译 CPU、不跨厂商换卡；**GPU 会话需要含 GPU 插件的运行库目录**（本仓验证载体=ORT OpenVINO EP 包线 `.local/runtimes/ort-ov-124-final`，OpenVINO 2025.0.0，元素类型序数由 SDK 按运行库版本自动适配；仅 CPU 插件目录如 vcpkg 闭包仍只能 CPU 编译）。不传 selector 的 backend=4 行为与既往完全一致（CPU）。OV EP 线（backend=1）当前 provider 运行库加载失败（Error 127），selector→OV-GPU 代码路径在位但暂无法端到端验证。

验证状态（诚实边界）：定向实现经真机端到端验证——Intel Arc 140T 核显上 DML 定向推理（4 路）与 D3D11VA 定向硬解（4 路）并发表跑 10 分钟稳定，零命中同步拒绝双侧实证；OV 原生 GPU 定向（selector "arc"→OV GPU 编译+真实推理+同进程 GPU/CPU 统计对拍，与 CUDA 线 ORT 同进程共存无互斥——OV 原生不经 ORT 进程域）已验；不可达定向（DXGI 命中独显而 OV GPU 域仅核显）按候选失败回退、strict 拒绝，已验。性能分列、互斥实证与采样口径见[交付状态](../docs/RELEASE_STATUS.md)。未测边界如实登记：真实模型（YOLO 级）核显/独显算力分列未测；4 解码器并发创建个别 rc8 未定位（多路并解语义不受影响）；OV 原生 GPU 数值与 CPU 存在隐式 FP16 级漂移（插件官方默认行为，详见交付状态）。

## CPU 会话收尾停转选项（ABI 2.3）/ CPU idle-spin stop option

间歇负载场景下，CPU 会话线程池在每段推理（最后一个 Run 返回）后有一段有界收尾自旋。`am_backend_selection_t.options`（ABI 2.3 尾部追加，`amv_load_options_t`：`struct_size`/`cpu_idle_stop`/`reserved`）为选中加载两入口提供按会话的停转选项：`cpu_idle_stop=1` 时最终建成的 ONNX Runtime CPU 会话设置 `session.force_spinning_stop=1`——最后一个 Run 返回即停转内部线程池，含从其它候选回退到 CPU 的情形；非 CPU 候选（OpenVINO EP/CUDA/DirectML）、RKNN 与原生 OpenVINO 引擎忽略该选项且不报错。默认（`options=NULL` 或 `cpu_idle_stop=0`）与旧结构大小（32 字节）调用方行为零变化。校验在候选尝试前同步完成：`reserved` 非 0 或 `cpu_idle_stop` 非 0/1 返回 `sdk.invalidArgument`，`options.struct_size` 低于 12 返回 `sdk.structSizeInvalid`，且不产生尝试记录。运行库适用性：不做版本探测，按上游引入版本声明——该会话配置键自上游 ONNX Runtime 1.12 起提供，本仓装载预检要求 1.24 线及以上，受支持运行库均不低于引入版本，选项全部生效。

With intermittent workloads the CPU session thread pools spin briefly after each inference segment (post last-Run). `am_backend_selection_t.options` (ABI 2.3 tail append; `amv_load_options_t`: `struct_size`/`cpu_idle_stop`/`reserved`) gives the two selected-load entries a per-session stop: `cpu_idle_stop=1` makes the finally-built ONNX Runtime CPU session set `session.force_spinning_stop=1` — pools stop spinning when the last Run returns, including fallback-to-CPU outcomes; non-CPU candidates, RKNN and the native OpenVINO engine ignore it without error. Defaults (`options=NULL` or `cpu_idle_stop=0`) and old-struct-size (32-byte) callers behave exactly as before. Validation completes synchronously before any candidate attempt. Runtime applicability: no version probing — the session config key exists since upstream ONNX Runtime 1.12 and the load precheck requires the 1.24 line or newer, so it is effective on every supported runtime.

```c
amv_load_options_t opts; memset(&opts, 0, sizeof opts);
opts.struct_size   = sizeof opts;   /* 12 */
opts.cpu_idle_stop = 1;             /* 最后一次 Run 返回时停转；0=默认自旋 */

am_backend_candidate_t cands[2] = { { AM_BACKEND_CUDA, 0 }, { AM_BACKEND_CPU, 0 } };
am_backend_selection_t sel_cfg; memset(&sel_cfg, 0, sizeof sel_cfg);
sel_cfg.struct_size     = sizeof sel_cfg;   /* 40；ABI 2.2 的 32 照常可用 */
sel_cfg.candidate_count = 2;
sel_cfg.candidates      = cands;
sel_cfg.allow_fallback  = 1;
sel_cfg.budget_ms       = 1500;   /* 1..5000，单次加载尝试的软预算 */
sel_cfg.options         = &opts;    /* NULL=全默认（现状行为） */

amv_model_t* m = NULL; uint64_t attempt = 0;
int rc = amv_model_load_selected(ctx, &md, &sel_cfg, &m, &attempt);
```

## GPU 帧直传部署侧启用（CUDA 输入路径）

图像推理支持 GPU 帧直传输入（合同 [§3.3a](../docs/design/dual-dll-abi.md)）：`am_image_input_t.kind=AM_IMG_GPU_FRAME` + 尾部 `am_gpu_frame_ref_t`，帧保持 D3D11 纹理形态直达推理会话——NV12 采样→resize/letterbox/normalize 的预处理在 GPU 完成（CUDA kernel），经 IOBinding 直达 CUDA EP 输入张量，全程零 CPU 回读。前处理语义与像素路径同档案同规则（detect 系 letterbox；classify 档案短边缩放+center crop，非方形输入与像素路径采同一中心窗口）；直传管线（上下文/纹理注册/输入张量分配）随会话定向的 CUDA 设备 ordinal 建立（多 GPU 并发路径已接线、未经双卡实测，单卡 ordinal 0 全链验证）。

**何时选直传**：模型会话为 CUDA 后端，且源帧已是同进程 D3D11 纹理——典型是相机 D3D11VA 硬解订阅（合同 §2.6a `frame_kind=1`，经 `amc_gpu_frame_desc`/`amc_gpu_frame_texture` 组装帧引用）或宿主自产纹理。源帧在 CPU 内存时直传不适用：为直传先把像素上传成纹理反而多一次复制，走像素路径（`AM_IMG_PIXEL_VIEW`/encoded）即可。收益定性：CPU 像素路径的预处理段（三后端实测同值）约占帧延迟一半，直传后该段几乎全额收回，端到端同环对照达数倍级；剩余瓶颈转移到推理执行本身。不支持直传的会话（非 CUDA EP、互操作不可用）显式返回 `notSupported` 不静默降级，是否回退像素路径由宿主决策——像素路径永远可用，构成自然回退。

**启用步骤**：

1. **能力协商**：`amv_query_capability` 检查 `feature_bits & AMV_CAP_GPU_FRAME_INPUT`（bit10）。能力位为双条件（编译编入 + 当前运行库 CUDA 互操作入口可用）；查询本身不触发 CUDA 初始化。
2. **纹理要求**：同进程 D3D11 NV12 纹理（`d3d_format=103`）。借用语义：同步调用借用至返回，异步调用借用至请求接受（GPU 预处理在接受段同步完成，纹理不跨异步生命周期）；借用期内宿主不得归还或释放帧。
3. **组装帧引用**：`am_gpu_frame_ref_t` 清零后填 `struct_size`、`width`/`height`、`d3d_format=103`、`subresource`、`texture`（主交付物，同进程纹理指针）；`shared_nt_handle` 可选、不可得填 0；`flags`/`reserved` 置 0；`assoc` 可选关联帧身份。相机硬解订阅经 `amc_gpu_frame_desc` + `amc_gpu_frame_texture` 组装；宿主自建纹理直接填指针。
4. **构造输入并提交**：`am_image_input_t.kind=AM_IMG_GPU_FRAME` + 尾部 `gpu` 指向帧引用，经 `amv_infer_image_sync`/`_async` 提交；结果 release/ack 语义与像素路径一致。完整调用序：`amv_init → amv_query_capability → amv_model_load_selected（CUDA 定向，见上文[设备定向（Device Selector）](#设备定向device-selector--设备定向选择器)节）→ amv_infer_image_*（GPU_FRAME）→ amv_result_release/amv_result_ack`。参考调用序见 `POC/core-performance/baseline/src/bin/realmodel-gpu-direct.rs`。

```c
am_gpu_frame_ref_t ref; memset(&ref, 0, sizeof ref);
ref.struct_size = sizeof ref;
ref.width = 640;  ref.height = 640;
ref.d3d_format = 103;             /* DXGI_FORMAT_NV12 */
ref.subresource  = 0;
ref.texture      = tex;           /* 同进程 D3D11 纹理指针；借用期内有效 */

am_image_input_t input; memset(&input, 0, sizeof input);
input.struct_size = sizeof input;
input.kind = AM_IMG_GPU_FRAME;
input.gpu  = &ref;

am_infer_params_t params; memset(&params, 0, sizeof params);
params.struct_size = sizeof params;
params.confidence_threshold = 0.25f;   /* 对齐档案默认；0=不过滤直通 */

amv_result_t* result = NULL; uint64_t id = 0;
int rc = amv_infer_image_sync(model, &input, &params, &result, &id);
/* 同步返回后借用即结束，纹理可归还或复用 */
```

**知悉项**：

- **部署前置环境变量（宿主接入必读）**：CUDA 直传依赖 `AM_SDK_CUDA_DIR` 或 `AM_SDK_ORT_DIR` 显式指向 CUDA 线运行库目录（cudart/nvcuda 解析；v0.8.3 起 CUDA 依赖全家桶——cudnn/cublas/cufft 等——也从该目录预载）。**缺设时能力探测静默返回不可用且结果进程级缓存**（OnceLock，同进程后续补设不再生效）——宿主必须在**首次能力查询或会话创建之前**完成设置，否则易误判"GPU 不可用"且无错误提示（消费方接入实证反馈在档）。DML/CPU 分进程形态下的目录隔离要求见 §7A。
- **色彩域固定 BT.601**：直传 CUDA kernel 固定 BT.601 limited 采样；像素路径可显式传 `color_matrix`（如 BT.709）。检测数稳定、top 置信度存在微漂移（实测在档）；绝对精度敏感场景（阈值边缘目标）应知悉此固定域差异。
- **subresource 口径（2026-11-20 澄清）**：`am_gpu_frame_ref_t.subresource` 为纹理数组**扁平 slice 索引**（0..ArraySize-1），NV12 的 Y/UV 平面含于 slice 内由 SDK 内部处理——消费方不做任何平面复合索引换算。ffmpeg D3D11VA 形态下 `AVFrame.data[1]` 的原值即此口径，透传即正确。
- **显存预算**：较像素路径约 +95MiB/路量级（纹理驻留 + 互操作管线 + 设备张量常驻），多路部署按此量级预留显存余量。
- **动态批模型规划批形态前先跑符号维探针**：输出声明为全符号维（如 `[-1,-1,-1]`）的模型，在 FFI 面物理批形态（离线批/攒批窗口）恒 `resourceExhausted`——模型侧输出声明约束，非直传合同约束。探针用法（`--probe-offline` 三面探针）见 `.local/evidence/sdk-bench-gpu-20261116/gpu-direct-arm.md`。
- 直传臂实测证据与诚实边界（单会话串行形态、纹理驻留形态、多路走多会话/池形态）见上报告；多路部署的攒批窗口批形状指导值（GPU 直传批 4/CPU 像素批 2）见下文自适应攒批与推理池段。
- **pull 截止与重连重试语义**：`amc_frame_pull` 单次等待受队列 `wait_deadline_ms` 上限约束（默认 5000ms，`amc_set_queue_policy` 只可收紧）；流源断线重连按退避阶梯 1s/2s/4s…30s 封顶推进，重连累计超过等待上限（默认 5s）时该次 pull 以 `sdk.deadlineExceeded` 返回属合同设计（等待窗先到期，非源失败或链路终止），消费方应继续重试 pull 直至重连完成恢复出包。

## Intel GPU 帧直传部署侧启用（OpenVINO remote 输入路径，ABI 1.8）

CUDA 路径之外，图像推理的 GPU 帧输入另支持 OpenVINO 原生 GPU 会话的 remote 直传（合同 [§3.3a](../docs/design/dual-dll-abi.md) ABI 1.8）：`AM_IMG_GPU_FRAME` 帧提交到 OV GPU 会话时，SDK 经 OV remote context（VA_SHARED/VA_SURFACE）把 D3D11 NV12 纹理零拷贝接入 OV preprocess 图（NV12 双平面→RGB→letterbox（pad 方形画布统一缩放）→/255），推理在 Intel GPU 完成，全程零 host 上传（搬运审计 `gpu_inputs` 计数同式、`input_copies_per_frame=0`）。

**何时选此路径**：模型会话为 `AM_BACKEND_OPENVINO_NATIVE`（backend=4）且定向到 Intel GPU（selector 如 `arc`），源帧已是同进程 D3D11 NV12 纹理。NVIDIA 独显环境走上文 CUDA 路径；源帧在 CPU 内存时走像素路径。

**启用步骤**：

1. **运行库**：OV 运行库须含 GPU 插件（`openvino_intel_gpu_plugin.dll`）——随 `amv_init` 的 `runtime_dirs` 提供或经 `AM_SDK_OPENVINO_DIR` 显式指定；仅 CPU 插件的运行库下 OV GPU 定向加载失败（`gpu_device` 候选失败）、remote 探测为否。已验运行库：OpenVINO 2025.0.0（ort-ov-124-final 同源）；remote 属性键与其余 2025.x/2026.x 线为头文件级核对。
2. **能力协商**：`amv_query_capability` 检查 bit10。ABI 1.8 起置位条件为"任一互操作入口可用"（CUDA 运行库或 OV remote）；实际可用性在接受时按会话后端校验。
3. **会话定向**：`amv_model_load_selected` 用 `AM_BACKEND_OPENVINO_NATIVE` 候选 + 设备 selector（如 `match_utf8="arc"` strict）定向 Intel GPU——`amv_model_get_info` 的 `execution.device_utf8` 应为 `OpenVINO:GPU`。
4. **帧引用与提交**：与 CUDA 路径同构（`am_gpu_frame_ref_t` + `AM_IMG_GPU_FRAME`）；纹理适配器厂商须与会话推理设备一致（§3.5b 厂商核对词把关，不一致显式 `notSupported` 且错误详情含设备域快照，不静默换卡）。

**三条路径限定（ABI 1.8，实现注记）**：

- **classify 档案**：OV remote 路径不支持 center crop 前处理（OV preprocess C API 无裁剪算子）——classify 档案的 GPU 帧输入在 OV 会话显式 `notSupported`；宿主改用像素路径或 CUDA 会话。"与像素路径同式"的 center crop 语义在 CUDA 路径有效。
- **单帧尺寸流**：同一 OV 会话首版限单帧尺寸流（同模型二次 preprocess 构建在 OV 2025.0.0 运行库实测失败）；帧尺寸变化的素材用多会话（与"每会话固定输入尺寸"既有指导一致）。
- **档案形态**：双输入亲和（词汇类）档案在 OV remote 路径显式拒绝（单图像输入通道）；像素路径不受影响。

**数值口径**：GPU 域色彩转换（OV 直传 NV12→RGB）按引擎互操作的 BT.601 系，与像素路径 BT.709 limited 存在已知色域差（CUDA 线既有现象同类）；跨域对拍容差按合同容差分级用 GPU 域统计档（top conf Δ≤5e-2、配对 IoU≥0.5）。同模型多帧尺寸、classify center crop、双输入亲和三处显式拒绝错误详情均经 `amv_get_last_error` 携带会话后端与设备域快照，可编程判定回退。

真机验证（Arc 140T，OV 2025.0.0）：身份零漂移（bus=5/zidane=3，三轮 60s 定时窗）、remote 对 CPU 像素臂对拍（配对 IoU≥0.99、top conf Δ≤0.0015，门 5e-2）、D3 冻结参考对照（IoU=1.000/Δconf=0.0000 编码臂）、回退矩阵三档（无 GPU 插件运行库/厂商不一致纹理/CPU 会话）与性能三臂量化见[交付状态](../docs/RELEASE_STATUS.md)与 `.local/evidence/sdk-intel-direct-ic-20261119/`。

原生硬件探测与直接解码自动策略见[硬件接入](../docs/design/native-hardware.md)。原Rust CPU构造和1.0 C ABI布局未改变；本地新构建的直接C解码器已执行既有PREFER_HW策略（0），SOFTWARE_ONLY为1，旧公开CPU制品不会自动升级。RTSP策略与源报告已接线，完整设备/耐压与验收仍在H2实施中。

Rust `runtime::query` 不再隐式探测 CUDA；需判定设备时显式 `devices::probe`，再将 `CudaSnapshot::from_probe` 传入 `query_snapshot`。

Rust `runtime::query` no longer probes CUDA implicitly; call `devices::probe` explicitly and pass `CudaSnapshot::from_probe` to `query_snapshot` when device visibility is needed.

C# 可在结果存活时调用 `result.CopyPose()`、`CopyDetect()`、`CopyClassify()`、`CopySegment()` 和 `CopyObb()` 复制结构化结果；复制数组可修改且不会更改原生结果，旧 `BorrowView()` 仍是借用。分割掩膜单次复制上限 64 MiB；结果关闭后不能再调用复制方法。

C# `result.CopyPose()`, `CopyDetect()`, `CopyClassify()`, `CopySegment()` and `CopyObb()` copy structured results while the result is alive; returned arrays are independent and mutable. `BorrowView()` remains borrowed. Segment masks have a 64 MiB cumulative copy budget; copying after close is rejected.

Python 另提供 `copy_detect()`、`copy_classify()`、`copy_segment()`、`copy_obb()`，输出结构、限制和当前验证见[记录](../docs/verification/sdk-r4-python-structured-copy-20261027.md)。结果需在调用时存活，返回值随后独立；分割掩膜会产生额外字节复制。

Python also provides `copy_detect()`, `copy_classify()`, `copy_segment()`, and `copy_obb()`. The result must remain alive during the call; returned values are independent. Masks are copied. See the linked local validation for limits and scope.

Python Pose 结果可在结果存活时调用 `result.copy_pose()` 取得独立 `(bounds, confidence, keypoints)` 元组；随后可释放结果并继续读取复制值。原 `result.view` 为借用，释放后不可用（v0.2.0 起随包）。

For local unreleased Python builds, `result.copy_pose()` copies pose boxes and keypoints while the result is alive. The copied tuple survives release; `result.view` remains a borrowed low-level view (shipped since v0.2.0).

自适应攒批（v0.2.0 起随包）：`amv_model_configure_batching(model, &options)` 显式启用（`AM_BATCHING_ENABLE`，max_batch_items 2..64 或 0 取动态上限，max_wait_ms 0..5000，0 为即入即发：凑得满立即成批，凑不满不等待、按窗口截止语义逐项执行），传 NULL 关闭；仅动态批量轴模型、仅 AUTO 语义生效，固定批量轴返回 `vision.batchUnsupported`，不填伪样本。凑满/窗口截止/关闭排空触发单一物理批次，逐项 request_id/取消/TTL 不变；等待项计入既有队列与等待者上限。`amv_model_get_batching` 查询生效配置与累计计数（formed_batches/batched_items/timeout_batches/rejected_items，关闭清零）。合成数据单测与生成器同步已验，真实模型组批实测待验；绑定由生成链同步。图像输入项（含 GPU 帧直传入口）自批 C 起与张量项同等参与攒批（合同 §3.5 图像项攒批条）：CPU 图像与 GPU 帧按执行入口分窗不混批；GPU 帧在接受段同步完成预处理（纹理借用窗口在提交调用内闭合，合同 §3.3a 原语义），窗口挂起期持有的是设备输入缓冲而非纹理引用——异步 GPU 帧提交调用因此含一次 GPU 预处理（约毫秒级）耗时。容量注记：max_batch_items 避开 8（cuDNN 对 N=8 组合的已知次优，实测 1.16x vs 1.36x，R1.4）；GPU 帧窗口挂起最多缓存 max_batch_items 份 [1,3,H,W] 设备输入（640 档约 4.9MB/份）至 max_wait_ms。**部署内存规划**：CUDA 后端攒批的进程稳态足迹随批形状预热一次性抬升——实测 world 级双输入模型池化形态稳态约 2.9-3.0GB（批单位每 +1 约 +200-300MB；小模型远低），系统空闲内存低于稳态水位时页面压力使批执行延迟劣化直至无法凑批，部署时按目标 max_batch_items 预留（批 G 判别实验与 300s 稳态曲线实证，非泄漏）。逐项 decode 参数（confidence_threshold/max_det 等）随各请求逐项生效。**吞吐优先配置指导（批 I 实证，ORT 1.26/CUDA 12 口径；ORT 1.31/CUDA 13 于驱动 621.14 复测复现）**：CUDA 后端下批形状稳定比单批等待更重要——窗口截止批（N<max_batch_items）与凑满批交替会让 cuDNN 反复重规划，实测 6 路×批 4×wait=40ms 形态吞吐比全凑满低约 45%（约 1/3 批为截止触发、批均 N=2.0），甚至低于不攒批的逐项执行；max_wait_ms 应取"凑满一批的到达时间尺度"而非帧周期（8 路 25fps×批 4 实测 40ms 即 100% 凑满定形，非整倍/低负载形态实测需 120ms 才恢复 99.9% 凑满），定形后 p99 帧龄同步占优。max_wait_ms=0 即入即发：单帧提交形态等于逐项执行（形状恒定无重规划但无批收益，实测吞吐为定形批的 ~78%），仅适合低负载延迟敏感场景。ORT 1.31/CUDA 13 复测（621.14 驱动）两臂形态一致：8 路 w40=57.9 items/s 纯凑满（1868 批零截止）、6 路陷阱=34.8 items/s（约 1/2 批截止、批均 N=3.0，交替形态同构；交替惩罚幅度存在驱动敏感性——同口径病理驱动下为 27.2）。**多 Model 预算包络与分通道批形状（sdk-b1 实证，同机同口径）**：同 ctx 多个 Model 实例各自攒批窗口共享 64MiB 预处理预算包络（host/device 混记总账，`amv_set_limits` 只能收紧）——**GPU 帧直传通道执行份额为零（设备侧组装），双 Model 批 4 实测 194.8 items/s（8 路@25fps 实质满额 97.4%，rejected=0）**；CPU 像素通道执行份额 24B/px，多 Model 高批形状份额叠加会触发准入拒绝——B1 起执行错峰槽将"拒绝形态"变为"零拒绝可用"但吞吐无增益（批 4=56.5≈单 Model 水平），**CPU 通道多 Model 最优为批 2（97.7 items/s，双 Model 各 4 路分组）**。分通道批形状指导值（GPU 直传批 4/CPU 像素批 2）即下文推理池 desc 的 batching 传值依据。

**多 Model 编排主推：推理池编排 API（ABI 1.4 兼容新增，`AM_ABI_VERSION` 65540；随 sdk-p1 落地，尚未随公开版本发布——调用前先核 `amv_get_abi_version` ≥1.4，旧 DLL 缺新符号由加载期符号解析失败表达）**：一次调用创建 k 个分片 Model 实例（内部 load k 份独立实例+逐片攒批配置+预建 lane→shard 连续分组映射），把上文双 Model 实测形态固化为内建 API。提交路径零新增——借出句柄即普通 `amv_model_t`，现有 infer 家族原样使用；池内 Model 与手工 load 的 Model 行为语义全同（错峰执行槽、GPU 直传零执行份额旁路等预算语义内建继承）。

- **`amv_pool_create(ctx, &desc, &out_pool)`**：`am_pool_desc_t` 全字段显式（先清零再填 `struct_size`）——`model`/`model_memory` 恰一非 NULL（k 片共用同一源描述，池内 load k 份独立实例；内存源 bytes 借用至 create 返回，逐片复制）；`shards` 2..=8（k=1 直接 `amv_model_load`，不设单片池）；`lanes` ≥ shards 且被 shards 整除（仅参与映射计算，不占 SDK 资源）；`batching` 逐片统一攒批配置（批形状按通道传指导值：GPU 帧直传批 4/CPU 像素批 2，见上文包络段；NULL=逐片不攒批）；`reserved`=0。校验按序短路，槽位预检先行——k 与 ctx 已登记模型合计超 `max_models` 返回 `sdk.resourceExhausted`（先于逐片 load）；任一分片 load/configure 失败原子回滚（已接管分片全部排空释放，不留半池），load 族错误原样透传，不支持攒批的模型形态返回 `vision.batchUnsupported` 整池失败。
- **`amv_pool_lane_model(pool, lane, &out_model)`**：lane i → shard ⌊i×k/lanes⌋ 连续分组（shards=2/lanes=8 时 lane 0..3→shard 0、lane 4..7→shard 1）；lane 越界返回 `sdk.invalidArgument`。返回**借用句柄**——所有权归池、借用不增引用计数；句柄即普通 `amv_model_t`，infer 家族/`amv_model_get_info`/`amv_model_get_batching`/`amv_set_realtime_policy` 原样使用；**禁对借出句柄直调 `amv_model_close`**（直关按 `sdk.handleInvalid` 拒绝，排空关闭仅经 `amv_pool_close`）；线程安全只读查询（任意线程并发）。
- **`amv_pool_close(pool, timeout_ms, &out_state)`**：两阶段——先逐片排空（复用 model close 语义，在途请求各自到达终态后逐片释放，片间顺序无关），`timeout_ms` 内未完成返回 `AM_LIFECYCLE_CLOSING`（资源保留），经 `amv_object_query_state` 轮询至 `AM_LIFECYCLE_CLOSED` 后 `amv_object_destroy`；重复 close 幂等返回 AM_OK。池为 ctx 子对象，ctx shutdown 时未显式关闭的池按父子顺序级联关闭；CLOSED 后全部借出句柄失效，后续使用返回 `sdk.handleClosed`。

8 路 GPU 帧直传、双分片、批 4 的 desc 示例（C）：

```c
am_model_desc_t md; memset(&md, 0, sizeof md);
md.struct_size = sizeof md;
md.path_utf8  = "model.onnx";        /* k 片共用同一源描述 */
md.load_mode  = AM_LOAD_PROFILE;
md.profile_id = "detect-yolo-world-batch-v1";
am_batching_options_t bo; memset(&bo, 0, sizeof bo);
bo.struct_size     = sizeof bo;
bo.abi_minor       = 4;              /* AM_ABI_VERSION 次版本；未来次版本被拒 */
bo.max_batch_items = 4;              /* CPU 像素通道部署此处传 2 */
bo.max_wait_ms     = 40;             /* 取凑满一批的到达时间尺度（见攒批段） */
bo.flags           = AM_BATCHING_ENABLE;
am_pool_desc_t pd; memset(&pd, 0, sizeof pd);
pd.struct_size = sizeof pd;
pd.model    = &md;
pd.shards   = 2;
pd.lanes    = 8;                     /* lane 0..3→shard 0、lane 4..7→shard 1 */
pd.batching = &bo;
amv_pool_t* pool = NULL;
amv_pool_create(ctx, &pd, &pool);
for (uint32_t lane = 0; lane < pd.lanes; ++lane) {
    amv_model_t* m = NULL;
    amv_pool_lane_model(pool, lane, &m);  /* 借用句柄；禁直调 amv_model_close */
    /* 按 lane 提交：现有 infer 家族原样使用（GPU 帧直传/CPU 像素、sync/async） */
}
am_lifecycle_state_t st;
if (amv_pool_close(pool, 5000, &st) == AM_LIFECYCLE_CLOSING) {
    while (amv_object_query_state(pool, &st) == AM_OK && st != AM_LIFECYCLE_CLOSED) { /* 轮询 */ }
}
amv_object_destroy(pool);            /* 仅 CLOSED 可调；排空后借出句柄已失效 */
```

当前源码还提供推理池语言封装。Python 使用 `VisionContext.create_inference_pool`，在池上下文中调用 `pool.infer_pixel(lane, owner.pixels(), ...)`。C# 使用 `VisionContext.CreateInferencePool`，可通过 `owner.Pixels().Submit(pool, lane, ...)` 提交，或直接调用池的编码图像入口。两者均由池封装管理分片的关闭和销毁。异步请求仍通过 Vision Context 等待、读取和确认。

验证状态（诚实边界）：编排 API 语义经真装配 e2e 验证——GPU 直传 8 路双分片全流程（创建→逐 lane 取句柄→路由正确性→逐片身份→攒批窗口活跃→关闭排空守恒）与 CPU 像素批 2 臂均绿，全部真装配门（含两门池编排 e2e，共 15 门）同进程串行全绿；API 形态长窗验证闭合（受控复跑进程级采样：池进程稳态 Priv 净增 <8MB/11min≪500MB 判据线+通道 8h 长稳背书；凌晨系统级内存事件归因为复合外部负载、池路径净健康，归因报告 `.local/evidence/sdk-p1-20261113/p16-attribution-report.md`）。desc 完整字段与校验域见设计文档 §3.5a/§3.4a。**历史说明（退出期 detach 挂死，v0.7.2 已根治）**：v0.7.1 及之前版本的宿主进程退出阶段可能在池分片会话的 DLL 卸载（detach）路径上挂死（非池路径干净退出）——根因为 GPU 纹理注册缓存的 atexit 清理运行在 DllMain 上下文持 loader lock，v0.7.2 删除 atexit 登记改为末位会话释放时显式清理（根因分析与验证见 CHANGELOG 0.7.2）。v0.7.2 及之后版本无需退出规避操作；v0.7.1 及之前版本的规避指引（退出前显式 `amv_pool_close` 排空、挂点强杀不损数据完整性）见当版 RELEASE-NOTES。

**高级用法：手工双 Model 分组（池 API 之前的编排形态，仍受支持）**：不使用推理池时由接入方自行 load k 个 Model 实例并做连续分组绑定（SDK 无单例限制），逐个 `amv_model_configure_batching` 按通道选批形状（GPU 直传批 4/CPU 像素批 2），关闭时逐模型自行排空 close。预算语义与池形态一致——池内分片即普通 Model，与手工 Model 在同一 ctx 64MiB 包络内统一核算，两形态并存无额外编排语义。

旧 `amv_query_backends` 现只读本 context 的显式 CUDA probe 缓存；需要设备判定时先调用 `amv_probe_inference_hardware`。hw_detected=0 需结合 note 区分未知和已确认无设备。

`amv_query_backends` now reads the context probe cache. Call `amv_probe_inference_hardware` first when device visibility is required; inspect note to distinguish unknown from confirmed absence.

硬解 selection 可返回 backend_support；compiled / codec_configured 为 null 时表示未检查，不等于不支持或实际硬解成功。Rust 手写 SelectionReport 字面量需增加该字段。

Hardware selection may include backend_support; null means unchecked, not unsupported or verified decoding. Rust SelectionReport struct literals require the new field.

硬解自动选择的 JSON 原因可能由通用解码错误细化为 Inventory 分类；调用方应允许未知原因及缺失项。无设备时选择报告不提供完整编译清单。

Hardware selection can report more specific Inventory reasons; clients must tolerate unknown reasons and absent fields. No-device selection is not a complete backend build inventory.

Rust调用方可用`CpuDecoder::create_with_policy`获得初始化选择与拥有的原因报告，仍须在送包/收帧后核实实际后端。直接DLL在创建/reset时选择硬件，初始化选中但未出帧时get_info后端NULL；真实出帧后返回ffmpeg-d3d11va/dxva2/cpu。硬件运行失败先过CPU预算，递增代次并等待关键帧；仅首次输出前单启动画面允许保留原输入重试一次，显式reset才重试硬件。见[直接入口验证](../docs/verification/sdk-r2-direct-auto-20261026.md)。初始化1.5秒为原生调用间软预算，不强杀驱动；不保证GPU启动或每帧比CPU更快。

底层Rust回读可选择作用域预算复制或单缓冲复用，复用时许可须持有到清缓存/销毁；输出Vec独立。C ABI像素复制入口由SDK自动管理暂存Charge，调用方无需自行管理；CPU恢复预留可转交外部帧且仍核持帧上限。见[回读与转换缓存记录](../docs/verification/sdk-r2-readback-cache-20261026.md)。

本地未发布R5优化可及时释放未执行且已取消/替换的排队输入；正在读取的输入及含有效项的原生批次仍须等实际结束，不能把cancel当作可立即释放调用方缓冲。见[优先项验证与限制](../docs/verification/sdk-r5-priority-20261026.md)，旧发布包能力不因此改变。

本说明面向使用 SDK 的开发者。交付物是两个 DLL（`am_camera.dll` 与 `am_vision.dll`）及配套头文件与绑定，通过 C ABI 供 C/C++、C#、Python 调用；仓库内的 Rust 源码公开仅供参考、不建议直接作为依赖使用（2026-12-02 定位），文中「Rust 调用方/Rust 高级调用/Rust 直依赖」段落是给阅读源码的人看的参考资料，不属于交付合同。使用运行包不需要 Rust、FFmpeg 命令行或 AM-RT 业务服务。已发布版本及其真实验证范围见[交付状态](../docs/RELEASE_STATUS.md)；源码构建及运行见 [快速接入](../docs/GETTING_STARTED.zh-CN.md)。

## 1. 先分清两种包

本地ABI 1.1新增`amc_probe_decode_hardware(ctx, codec, budget_ms)`及`amc_get_decode_hardware_report(object, buffer, capacity, required)`。先查ABI再用新增符号；新DLL接受1.0初始化，旧DLL不接受1.1。新Python高层绑定须配新DLL；C#保留核心1.0初始化，新硬件方法检查1.1。旧公开v0.1.0包取对应tag绑定，不把当前main绑定拷进旧包。

Python `CameraContext.probe_decode_hardware()`返回dict，`get_decode_hardware_report()`仅复制缓存；C#对应`ProbeDecodeHardware`/`GetDecodeHardwareReport`返回UTF8 JSON字符串。探测报告selected仅表示初始化，actual_backend为空且stream_verified=false；独立decoder真实输出后再据快照确认。快照支持context和独立decoder、关闭后保留最后结果，r7接受RTSP source句柄；source关闭返回closed且无实际活动值。JSON最低字段约束、预算、线程与所有权见[ABI 1.1合同](../docs/design/dual-dll-abi.md)，实测见[验证](../docs/verification/sdk-r2-abi11-hardware-20261026.md)。

探测是同步耗时操作，宿主应放普通工作线程，不在UI线程或SDK回调内执行；SDK回调内直接拒绝探测重入。预算只在原生调用间检查，不能强杀驱动。纯快照查询不做驱动/会话工作。

| 内容 | 当前独立源码仓库 | 拟交付 Windows x64 运行包 |
| --- | --- | --- |
| 根目录 | `Cargo.toml`、`Cargo.lock`、`crates/` | `bin/`、`lib/`、`runtime/`、`licenses/` |
| 头文件 | `sdk/include/` | `sdk/include/` |
| Python/C# 封装 | `sdk/bindings/` | `sdk/bindings/` |
| 示例 | `sdk/examples/` | `sdk/examples/` |
| 模型档案 | `crates/vision/resources/profiles.json` | `sdk/profiles.json` |
| 用途 | 参考、审计与自行维护的副本（非交付形态） | 交付形态：直接接入已有 DLL |

**当前源码仓库保留 `sdk/`，不要照搬旧平铺源码包的相对路径。** 下文 `SDK_ROOT` 指向包含 `include/bindings/examples` 的那一层，当前仓库为 `仓库根/sdk`。源码不附运行库和模型权重，独立构建后仍须提供相应依赖。若自行构建 DLL，将 `DLL_DIR` 和 `LIB_DIR` 指向 Cargo 的实际输出目录即可，不需要先制作运行包。

先按实际解压位置设置变量。以下目录是部署示例，请替换为自己的路径（v0.2.0 起 Windows 包为单树布局：`sdk/` 内含 DLL 与 include/bindings，**不带导入库与运行库**——运行库目录自备；v0.1.0 预览包的四目录布局见[预编译包指南](../docs/USE_PREBUILT.md)附录）：

```powershell
$PKG_ROOT = 'C:\AMRT-SDK\windows-x64'
$SDK_ROOT = Join-Path $PKG_ROOT 'sdk'
$DLL_DIR  = $SDK_ROOT   # 双 DLL 直接位于 sdk/ 下
$FFMPEG_DIR = 'D:\runtimes\ffmpeg'      # 自备，不放包内
$ORT_DIR    = 'D:\runtimes\onnxruntime' # 自备，不放包内
$WORK = 'C:\AMRT-SDK\my-app'
New-Item -ItemType Directory -Path $WORK -Force | Out-Null
```

## 2. 运行环境与首版范围

### FILE 本地文件源（v0.4.0 起随包）

低层 `am_source_desc_t.kind = AM_SRC_FILE`（4），`url_utf8` 为 UTF-8 文件路径，可带 `file://` 前缀；不存在或不可读返回 `camera.urlInvalid`，详情包含路径和原因。`creds`、`provider` 必须为 NULL，`stream_kind_utf8` 仅允许 NULL 或空字符串。首版验收口径为 MP4 的 H.264/H.265，须配置 FFmpeg 运行库；C# 可使用 `OpenFile`，Python 高层 OpenSource 仅支持 RTSP/ISAPI，FILE 使用低层接口。

文件默认按最快速度读取，订阅队列满时背压；EOF 状态为 `AM_SRC_EOF`（7），队列仍可按序排空，PULL 排空后返回 `AM_ERR_CAMERA_STREAM_ENDED`（517）。调用方仍须显式关闭源。阶段 2（seek/时长/倍速/循环）已随 v0.5.0 交付，用法见下节。

订阅启动后可调用 `amc_source_seek(source, 1500.0, AM_SEEK_EXACT, &position_ms)`；跳转会清空旧队列并发出 RESYNC。容器时长经 `amc_source_get_duration` 查询；时长尚未就绪时返回 `sdk.tryAgain`。倍速通过 `amc_source_set_rate` 设置，正无穷恢复最快速度；`amc_source_set_loop` 控制循环。详见 ABI 合同。

- Windows x64、x64 调用进程。C# 编译指定 `x64`，Python 使用 64 位版本。
- 需要兼容的 Microsoft Visual C++ 2015–2022 Redistributable x64。已有兼容版本无需重装；缺失时使用 [Microsoft 官方安装入口](https://aka.ms/vs/17/release/vc_redist.x64.exe)，核实安装程序签名。不要复制其他电脑的 System32 DLL。
- 运行库与模型权重不随包交付（CPU 推理依赖同样自备，见上表）；CUDA、OpenVINO 的 provider、插件、驱动不随包。查询到硬件不代表相应推理后端已可用，不把编译通过视为 GPU 执行验收。
- 相机支持 RTSP H.264/H.265/MJPEG 和 ISAPI 抓图；独立解码器接收完整 H.264/H.265 Annex B AU。任意网络分片、长度前缀包需调用方先装配/转换，不能直接当完整 AU 提交。
- Java、Linux、macOS、Android/iOS 及硬件解码不是本 Windows x64 CPU 包的运行承诺。源码可移植设计与各平台实际交付分别核验。

运行库必须按角色**显式传入绝对目录**，不靠开发机全局 PATH 兜底：

| SDK | 初始化参数 | 运行库 |
| --- | --- | --- |
| camera | `runtime_dirs_utf8 = [FFMPEG_DIR]` | `avcodec-63`、`avformat-63`、`avutil-61`、`swresample-7`、`swscale-10` 对应 DLL |
| vision | `runtime_dirs_utf8 = [ORT_DIR]` | 自备 `onnxruntime.dll`（CPU 线；版本矩阵见 [SUPPORT](../docs/SUPPORT.md)） |

运行库组件自带的依赖要放在运行库目录里。Windows 上 SDK 装载运行库组件时，依赖先从被装载库所在目录找，再找程序目录与系统目录，不查 PATH——编码档里 `avcodec-63.dll` 依赖的 `libx264-165.dll` 就是这样被找到的。v0.8.6 及更早的版本装载时不带这组搜索标志，编码档运行库目录须放进 PATH 或与程序放同一目录才能装载。

SDK DLL 搜索与上述运行库目录是两件事。Python 用 SDK DLL 绝对路径；C# 的 P/Invoke 将 SDK DLL 放到程序目录或仅为当前进程设置 DLL 搜索 PATH；C/C++ 可将两 DLL 放在 EXE 旁。FFmpeg 与 ORT 目录仍由初始化参数传入，不要将它们混成一个目录或随意换成其他版本。运行库档案的许可边界（纯解码/推理用 LGPL minimal 档案即可、编码推流需要 GPL 构建、各自分发义务）见[运行库许可选择指引](../docs/RUNTIME-LICENSING.md)。

**无 ORT 的例外：** 双 SDK 编入共享帧功能，并显式启用 `AM_INIT_SHARED_FRAMES` 时，vision 可以在不传任何运行库目录的情况下只执行共享池 attach/borrow/return。它不能加载模型或执行推理。只要传了运行库目录，就按该目录严格初始化，错误不静默降级。相机 FFmpeg 在需要解码或取流时检查，不能把仅创建相机上下文成功当成 FFmpeg 已可用。

### Linux 与安卓

Linux 与安卓使用同一份 SDK 代码，库文件名为 `libam_camera.so` / `libam_vision.so`；FFmpeg 等运行库组件名见 [ABI 合同 §11](../docs/design/dual-dll-abi.md)。运行库目录的传法与 Windows 相同：经初始化参数 `runtime_dirs_utf8` 显式传入**绝对目录**，宿主不需要修改 PATH。运行库分解码档与编码档两档（构建见 [FFmpeg 运行库构建](runtime/ffmpeg-build/README.md)）；许可边界与分发义务见[运行库许可选择指引](../docs/RUNTIME-LICENSING.md)。

编码、存档写、推流三个入口（`amc_encoder_create` / `amc_archive_open` / `amc_stream_open`）2026-12-03 起已放开到 Linux 与安卓，Windows x64 返回码与行为不变。给解码档运行库时三个入口返回 `sdk.notSupported`，并经 `amc_get_last_error` 说明缺什么：缺编码器时详情为「FFmpeg encoder is not available in the loaded runtime: libx264. Deploy the encode runtime through runtime_dirs_utf8.」，缺封装器时为「FFmpeg muxer is not available in the loaded runtime: flv」或「… mp4. …」。`amc_frame_encode_gpu` 在非 Windows x64 平台先返回 `sdk.notSupported`，不访问纹理指针。读回录像只要解码档：SDK 写出的 MP4 经文件源加编码流订阅读回，解码档运行库就够了（2026-12-03 实测：Windows x64、Linux ARM64 真机、Linux x86_64 容器三处读回读数与编码档逐项一致；安卓未单独测）——只做离线录像分析的机器部署解码档即可，录像可以是在带编码档的机器上写的。各平台验证状态以[交付状态](../docs/RELEASE_STATUS.md)为准。

**随版交付形态（自 v0.9.0 起）。** Linux x86_64 与 Linux ARM64 随版发布 SDK 归档（`FrameBraid-SDK-<平台>-<版本>.tar.gz`，包内 `sdk/` 目录与 Windows 包同构）与分开部署的运行库档包：FFmpeg 解码档、FFmpeg 编码档、ONNX Runtime CPU 档各平台各一件，档内带该档许可文本与构建记录；运行库目录传法不变，仍是初始化参数显式传入目标上的绝对目录。本版 Linux 能力边界：软解、CPU 推理、Jetson CUDA 推理（首批设备验证范围，2026-12-08）；GPU 帧输入、GPU NV12 级联入口与硬件解码按平台门恒否返回 `sdk.notSupported`。安卓 arm64 v0.9.0 不随版发布；本段写平台能力与交付边界，各平台验证状态以[交付状态](../docs/RELEASE_STATUS.md)为准。

- 在支持 CPU 核热插拔离线的设备上部署 `libonnxruntime.so`（linux-aarch64）时，装载随包 1.24.1 运行库前应核对 `/sys/devices/system/cpu/present` 与 `online` 一致；不一致会在运行库静态初始化内中止（上游已在 1.27.0+ 修复，PR #28344）。自行构建运行库的接入方注意：同一代码路径存在无边界检查的逐核向量写入，若构建未启用 libstdc++ 断言，此类设备上可能表现为静默内存腐坏。

- When deploying `libonnxruntime.so` (linux-aarch64) on devices where CPU cores can be hotplugged offline, verify `/sys/devices/system/cpu/present` equals `online` before loading the bundled 1.24.1 runtime; a mismatch causes an abort inside the runtime's static initialization (upstream fixed in 1.27.0+, PR #28344). Integrators who build their own runtime should note the same code path performs an unchecked per-core vector write and can corrupt memory on such devices if libstdc++ assertions are disabled.

### Linux aarch64 CUDA 推理（开发完成；设备验证第一批已执行）

Linux aarch64（Jetson，JetPack 6.2 家族）的 CUDA 推理后端已实现，开发完成；设备验证第一批已于 2026-12-08 在 Jetson Orin Nano（L4T R36.4.7 / JetPack 6）执行——探测、严格 CUDA 定向、CPU 包遮蔽、平台门与入口返回码已验，cuDNN 错配臂未复现、MET-2 对照未测，已验范围与未验项见[交付状态](../docs/RELEASE_STATUS.md)。接入要点：

- **运行库自备**：ORT GPU 运行库由接入方自备，来源与哈希见[第三方材料登记](third-party/README.md)；**不随包再分发**。运行库目录经 `runtime_dirs_utf8` 显式传入（与 CPU 线同一路径合同；每进程单 ORT——GPU 包与 CPU 包同进程混装不受支持）。
- **系统库要求**：CUDA 12.6 家族（驱动库 `libcuda.so.1` 在装载域可见）＋ cuDNN 9（`libcudnn.so.9` 以系统装载器解析域为准，GPU 包同目录为补充）。判据前置：`ldconfig -p | grep -E 'libcuda\.so\.1|libcudnn\.so\.9'`。
- **平台门**：GPU 帧直传与 GPU 级联的帧合同是 D3D11 纹理，现只支持 Windows——Linux 构建上两个 GPU 能力位恒不置位，GPU 帧输入与级联入口返回 `notSupported`；Jetson 上走像素路径即可（预处理语义与 Windows 像素路径同档案同规则）。
- **失败时的人话错误**：严格 CUDA 定向的两种失败均返回 `vision.backendStrictUnavailable`、不崩溃、不静默回落——取错件（误装 CPU 包，提供器列表无 CUDA EP）在 `compiled_provider` 阶段报错；依赖错配（如 cuDNN 大版本不符，装载器以 `version 'libcudnn.so.9' not found` 拒载提供器）在提供器装载阶段（`provider_registration`）报错（2026-12-09 Orin Nano 设备实测；原推演的会话提交阶段 `model_session` 以实测为准）。允许回退时回退 CPU 并在 `fallback_reason` 如实标注、不冒充 CUDA；运行库缺失 `vision.gpuRuntimeMissing`/`vision.runtimeMissing`；cuDNN 完全缺失的报错阶段保留文档口径（`model_session`，未实测）；CPU 包遮蔽臂已于 2026-12-08 设备实测：严格定向按 `vision.backendStrictUnavailable` 上报、不静默回落（读数见[验证记录](../docs/verification/jetson-cudnn-met2-20261209.md)）。
- **设备定向与探测**：CUDA 设备名匹配在 Linux 可用（选择器匹配域为 CUDA/DXGI 设备名，CUDA 名平台通用）；显式硬件探测 `amv_probe_inference_hardware` 在 Linux aarch64 可用（装载 `libcuda.so.1` 枚举设备，字段与 Windows 同义、schema 不变），探测不可用时如实报告（`stopped` 携带失败原因，不冒充空结果）。

### 2.1 运行时版本与构建身份

在初始化运行库之前即可调用 `amc_get_version_info` / `amv_get_version_info`。
输出先清零并设置 `struct_size = sizeof(am_version_info_t)`；字符串由 SDK 持有，调用方不释放，
若要在卸载 DLL 后保存，应先复制。现有结构和 ABI 1.0 不变：

| 字段 | 当前本地修复后的行为 |
| --- | --- |
| `package_version_utf8` | 来自构建该 crate 的 Cargo 包版本，不再固定追加 `-development`；开发期未升包版本的提交通过 notes 区分 |
| `build_target_utf8` | Cargo 实际 target triple，例如 `x86_64-pc-windows-msvc`；不代表其他目标已运行验收 |
| `runtime_notes_utf8` | 构建时 `source_commit`、`source_state`、`profile`、`support_shared_frames` 与 `runtimes=on-demand`；诊断键值非新的机器兼容协议 |

`source_state` 只核对 `Cargo.toml`、`Cargo.lock`、`crates/`、`src/` 的源码输入，
分为 clean/dirty/unknown；不代表整个文档工作区干净。提交为完整 Git SHA；
无自身 Git 元数据或无法核实时明确 unknown，不借用外层宿主仓库提交。
此身份是编译时快照，不在 DLL 运行时执行 Git，也不含本机源码路径或凭据。
`support_shared_frames` 仅说明公共支撑层的编译特性；每库实际能力与启用状态仍须查询，不能由它推断。

Runtime version diagnostics use the Cargo package version, actual target and build-time source
identity. Source archives without their own Git metadata report unknown identity. Returned
strings remain SDK-owned until module unload. A target triple does not imply platform acceptance.

下游应核对实际加载的 DLL 绝对路径、对应制品 SHA-256、匹配的头文件/绑定，再做 ABI 与能力
协商。提交号加 dirty 标记不是修改后源码的精确摘要，不能取代制品清单；旧版已发布 DLL
仍保留旧行为，本地修复不会自动更新下载包或宿主程序。

**DLL 文件属性（v0.8.6 起）**：两个 DLL 带 Windows 文件属性（右键→属性→详细信息）——文件版本与产品版本取自包版本并补足四段（如 `0.8.7.0`），文件描述为 `FrameBraid Media SDK` / `FrameBraid Vision SDK`，产品名称 `FrameBraid SDK`，版权取自仓根 `NOTICE`，原始文件名为实际文件名；不写公司名。属性在链接期嵌入，仅供人工识别手上是哪一版；程序判断兼容性仍以 `amc_get_version_info` / `amv_get_version_info` 与能力查询为准。v0.8.5 及更早发布版的 DLL 没有文件属性。构建两个 DLL 需要 Windows SDK 自带的资源编译器 `rc.exe`，缺失时构建直接失败、不产出无属性的 DLL。

## 3. 模型由调用方提供

权重不包含在交付包中。调用方负责取得模型及其使用授权，按 `profiles.json` 的模型家族、导出参数、输入输出和前处理匹配后再加载。首版五类档案为：

| 类型 | 固定档案 ID |
| --- | --- |
| Pose | `pose-yolo26-e2e-coco17-v1` |
| Detect | `detect-yolo11n-nms-v1` |
| Classify | `classify-yolo11n-prob-v1` |
| Segment | `segment-yolo11n-nms-v1` |
| OBB | `obb-yolo11n-nms-v1` |

这不是“任何版本 YOLO 自动兼容”的承诺。档案加载执行相应前后处理；自定义网络通过 RAW 命名张量入口接入，图像 RAW 模式须显式指定前处理。分类概率、分割掩膜、OBB 角度等不能按普通矩形框解释，结构和几何约定以公开头文件及设计说明为准。

**参考输出对照验收**：五档案的冻结参考输出与参考图随源入库于 `crates/vision/resources/reference/`（参考 JSON schemaVersion 1+来源/许可登记 `reference/images/NOTICE.md`，合同容差表见 `docs/design/dual-dll-abi.md` §4.2）。接入方验收自备权重时，用 `scripts/sdk/reference-check.py` 把自己的 SDK 输出 JSON 对照同档案参考 JSON，按容差逐项判定 PASS/FAIL；覆盖 conf/iou/max_det 后容差不适用（须自备参考）。

`examples/inference.py`、`Inference.cs`、`inference.c`、`inference.cpp` 是固定 `1×3×2×2 FLOAT Identity` 合成输入示例，**不能把任意 YOLO 权重作为其模型参数直接运行**。若运行这些示例，须自备符合此精确形状的 Identity ONNX；接真实 YOLO 使用下面的档案加载流程。

## 4. Python：直接用自己的图片和 Pose 模型

Python 封装仅用标准库 ctypes，不要求额外安装 onnxruntime Python 包。复制整个 `bindings/python`，不要只复制 `safe_sdk.py`；它依赖同目录的 `amrt_sdk.py` 与 `load_diagnostics.py`。

在 `$WORK/run_pose.py` 保存以下内容。参数依次是接口目录、DLL 目录、ORT 目录、模型路径和 JPEG 图片路径：

```python
import sys
from pathlib import Path
sdk, dlls, ort, weights, image = map(Path, sys.argv[1:])
sys.path.insert(0, str(sdk / 'bindings/python'))
from safe_sdk import VisionContext

with VisionContext(dlls / 'am_vision.dll', [ort]) as vision:
    with vision.load_model(weights, 'pose-yolo26-e2e-coco17-v1') as model:
        request_id, result = model.infer_encoded(image.read_bytes())
        with result:
            try:
                print('result task:', result.view.task)
                # 在 result 存活期间读取 result.view.pose；长期保存先复制结果。
            finally:
                vision.ack(request_id)
```

```powershell
python "$WORK/run_pose.py" "$SDK_ROOT" "$DLL_DIR" "$ORT_DIR" 'C:\Models\pose.onnx' 'C:\Images\input.jpg'
```

PNG 输入调用 `infer_encoded(data, png=True)`。异步入口传 `asynchronous=True` 获得请求 ID，随后 `vision.wait(id) → vision.fetch(id) → vision.ack(id)`，取得的每一个结果仍须单独关闭。同步超时可能返回仍在运行的请求 ID，不要直接丢弃它。

相机示例入口：

```powershell
# 调用方先安全注入 AM_SDK_SOURCE_URL、AM_SDK_USERNAME、AM_SDK_PASSWORD；不要把密码写进URL或脚本。
python "$SDK_ROOT/examples/camera.py" --dll-dir "$DLL_DIR" --runtime-dir "$FFMPEG_DIR"
# 需要 RTSP 解码帧时显式选择：
python "$SDK_ROOT/examples/camera.py" --dll-dir "$DLL_DIR" --runtime-dir "$FFMPEG_DIR" --rtsp
```

该示例默认单次 ISAPI 抓图，`--rtsp` 拉取一张解码帧验证链路，不是持续播放器。连续抓图、编码包订阅、直接 AU 解码等完整接口在 `amrt_sdk.py`；主要拥有权封装在 `safe_sdk.py`。SDK 不持久化凭据，地址中不得嵌入用户名密码。

## 5. C#：编译封装并接入真实模型

使用 `bindings/csharp/*.cs` 全部文件。无 NuGet 依赖；可用 .NET Framework 的 x64 C# 编译器，也可纳入自己的 .NET 项目。P/Invoke 是 Cdecl，字符串由封装转 UTF-8。

**Linux 与 Android 候选包。** 从匹配版本候选的 `sdk/bindings/csharp/` 将全部 `*.cs` 纳入调用方项目，由项目生成程序集。绑定以 `am_camera`、`am_vision` 为 P/Invoke 词干，由 .NET 解析为 `libam_camera.so`、`libam_vision.so`。Linux 选与进程架构一致的候选，将两个 SDK 库复制到应用输出目录，或在首次 P/Invoke 前由应用为绑定程序集注册解析器并用绝对路径装载。Android ARM64 将 ZIP 的 `jniLibs/arm64-v8a/` 两库作为 Android 原生库输入；在 .NET for Android 项目中把它们登记为 `AndroidNativeLibrary`、ABI 为 `arm64-v8a`，确认构建的 APK 包含 `lib/arm64-v8a/` 下两库。FFmpeg 与 ORT 从各自档包部署，按初始化参数提供目标上的绝对运行库目录。Android 的 APK 装载与 C# 设备实跑待验。

**Linux and Android candidates.** Compile all `*.cs` files from the matching package's `sdk/bindings/csharp/` into your application or binding assembly. .NET resolves the P/Invoke stems `am_camera` and `am_vision` to `libam_camera.so` and `libam_vision.so`. On Linux, match the process architecture and copy both SDK libraries to the application output directory, or register an application-owned resolver for the binding assembly before its first P/Invoke and load from absolute paths. On Android ARM64, import the two libraries from `jniLibs/arm64-v8a/` as `AndroidNativeLibrary` items for `arm64-v8a` in the .NET for Android project, and check that the resulting APK includes them under `lib/arm64-v8a/`. Deploy FFmpeg and ORT from their separate runtime archives and pass their absolute on-target directories at initialization. APK loading and C# execution on Android devices are pending.

真实模型的调用主线如下；`weights`、`jpeg`、`ortDir` 为调用方已有绝对路径：

```csharp
using (AmrtSdk.VisionContext vision = new AmrtSdk.VisionContext(new string[] { ortDir }, false))
using (AmrtSdk.Model model = vision.LoadModel(weights, "pose-yolo26-e2e-coco17-v1", 0, true)) {
    ulong request;
    using (AmrtSdk.InferenceResult result = model.InferEncoded(System.IO.File.ReadAllBytes(jpeg), false, out request, null)) {
        try {
            AmrtSdk.amv_result_t view = result.BorrowView();
            System.Console.WriteLine("result task: " + view.task);
        } finally { vision.Acknowledge(request); }
    }
}
```

将上述逻辑放入自己的 `Program.cs` 的 `Main`，然后编译；`/out` 的目录须已存在：

```powershell
$sources = (Get-ChildItem "$SDK_ROOT/bindings/csharp/*.cs").FullName
$csc = Join-Path $env:WINDIR 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
& $csc /nologo /platform:x64 /warnaserror "/out:$WORK/MySdkApp.exe" $sources "$WORK/Program.cs"
$env:PATH = "$DLL_DIR;" + $env:PATH
& "$WORK/MySdkApp.exe"
```

PATH 改动只作用于当前 PowerShell 和子进程；也可将 SDK DLL 部署在自己的 EXE 目录。不要安装进 System32。`using` 按子资源在前、父资源在后退出，`BorrowView/BorrowPixel` 返回的指针只在拥有者存活期间有效；长期保存用复制接口。

## 6. C / C++17：公开头、链接方式和真实调用顺序

C 入口为 `include/am_camera.h`、`include/am_vision.h`，公共结构为 `am_sdk_types.h`。Windows C/C++ 接入现行包**无附带导入库**：动态装载（`LoadLibraryEx`/`GetProcAddress`）或从 DLL 自生成导入库（`lib /def: /machine:x64`），运行时仍需相应 DLL。C++ 可直接调用同一 C ABI，也可参考 `examples/inference.cpp` 的 RAII 封装；没有另一个 C++ 编译器专属 ABI。

在 x64 Native Tools 命令环境中，以实际路径设置 `SDK_ROOT`、`LIB_DIR`（你自生成导入库的目录，如 `%WORK%\lib`——现行包不附带，先用 `lib /def:am_vision.def /machine:x64` 从 DLL 生成）、`WORK`。编译已有示例的命令为：

```bat
cl /nologo /utf-8 /W4 /WX /I "%SDK_ROOT%\include" "%SDK_ROOT%\examples\inference.c" /Fe:"%WORK%\inference_c.exe" /Fo:"%WORK%\inference_c.obj" /link /LIBPATH:"%LIB_DIR%" am_vision.dll.lib
cl /nologo /utf-8 /std:c++17 /EHsc /W4 /WX /I "%SDK_ROOT%\include" "%SDK_ROOT%\examples\inference.cpp" /Fe:"%WORK%\inference_cpp.exe" /Fo:"%WORK%\inference_cpp.obj" /link /LIBPATH:"%LIB_DIR%" am_camera.dll.lib am_vision.dll.lib
```

Linux 与安卓的编译、链接与运行方式见 `examples/README.md` 的「Linux 与安卓」一节；`shared_frame.c` 与 `inference.cpp` 是共享帧示例，只在 Windows x64 可运行，其他平台按合同以不支持退出。安卓上随包的两个库默认带不可卸载标记：`dlclose` 只递减引用计数、不真正卸载，一个进程里装载一次即可，需要彻底重置时重启进程（原因见合同的「模块寿命的平台补充——安卓」）。

这两个示例仅供前述 Identity 模型。实际业务改用 `amv_model_desc_t.load_mode = AM_LOAD_PROFILE`、对应 `profile_id` 和模型路径；输入构造 `am_image_input_t`，选择 JPEG/PNG/像素视图后调用 `amv_infer_image_sync` 或 `_async`。

完整顺序：`amv_init → amv_model_load → infer → result_fetch（异步）→ result_ack → result_release → model_close → object_destroy → shutdown → object_destroy`。所有带 `struct_size` 的入参先清零并填写 `sizeof`，`abi_version=AM_ABI_VERSION`；可演进结构按指针传递，字符串为 UTF-8，不能用当前 ANSI 代码页代替。

如果程序用静态导入库，DLL 装载失败可能发生在 `main` 之前；要由自己的 UI 接管此类提示，应使用系统动态装载及函数查找，检查 `LoadLibraryEx/GetProcAddress` 与 `GetLastError`。Windows 126 且机器无 Visual Studio 安装时，优先核对 Microsoft Visual C++ 2015–2022 Redistributable x64 是否已装（[官方安装入口](https://aka.ms/vs/17/release/vc_redist.x64.exe)），不要复制其他电脑的 System32 DLL。SDK 未加载时不能调用 SDK 自己的错误接口。

## 7. 生命周期、错误及恢复

- **分配与释放配对：** 结果、帧、图像、编码包、请求快照由相应 SDK release；不要用调用方 `free/delete` 释放。`ack` 释放缓存责任，不代替已取得结果的 release。
- **关闭顺序：** 先停止提交，再释放外持结果/共享借用和注销回调，关闭订阅/模型/源，最后关闭上下文。`CLOSING` 或超时保留句柄，排空后重试；只有 `CLOSED` 才 destroy，不强杀原生线程、不带在途回调卸载 DLL。
- **共享帧：** 发布、借用、归还使用 publication ID，并携带真实或明确合成的源/帧/代次身份；未知时间不能伪装成真实设备时间。活读者不被超时强回收。异步默认复制与显式保留借用是不同内存策略。
- **依赖常驻：** ORT/FFmpeg 底层库允许常驻进程，不承诺逐次彻底卸载它们；SDK 自有句柄/线程/回调仍须排空。同进程不可任意切换不兼容 ORT 路径，必要时重启宿主。
- **无认证的相机源也要带凭据：** `amc_source_open` 的 `desc.creds == NULL` 表示"稍后分步注入凭据"——源停在 `AM_SRC_WAITING_CREDENTIALS`，不发起任何网络连接，也不报错；对没有用户名密码的 RTSP 地址，须传一个用户名与密码均为空字符串的凭据结构，源才会开始连接。Python 高层 `open_source(url, rtsp=True)` 默认不带凭据，须显式写 `username=""`（2026-12-03 实测：不传时源一直不出帧，`amc_source_get_status` 显示等待凭据）。
- **凭据提供方重试锁定：** 认证被拒后，provider 回调返回内容与被拒凭据相同（即使版本号更高）的凭据不会触发重试——源停留 `AM_SRC_AUTH_WAITING`，源句柄最近失败详情为 `camera.credentialUnchanged`。轮换密码时确保 fetch 返回的内容确实变化；或显式调用 `amc_credentials_invalidate` / `amc_credentials_set(_provider)` 表达重试意图（清除锁定后相同内容可恢复一次，再被拒则重新锁定）。

| 出错位置 | 获取方式 | 处理重点 |
| --- | --- | --- |
| SDK 还未加载 | Python `SdkLoadError.__cause__ / system_code`；C# `SdkLoadException.InnerException`；C/C++ 系统装载错误 | 先查 DLL 路径、文件、x64 位数及传递依赖；Windows 126 不能单凭代码确定缺哪一库；126 且机器无 Visual Studio 安装时优先核 VC++ 2015–2022 x64 Redistributable |
| 初始化失败 | `am?_get_init_error`；Python/C# 已封装详情 | 缺 ORT、格式或版本不兼容、显式运行库目录不正确分别处理；返回 `vision.runtimeLoadFailed`（1028）时按序核目录与文件在场、x64 位数、依赖完整性（Windows 126/127 且机器无 Visual Studio 时优先核 VC++ x64 Redistributable）、ORT 版本线。首次真实装载尝试失败的详情经 `amv_get_init_error` 携带：message 为「状态名: 详情」，Windows 详情含系统错误码、尝试路径，缺 VC 组件时点名缺件并附官方安装入口；消息超 255 字节时以「…」截尾（路径最先被裁）；重试路径的详情读法相同，装载槽已消耗的后续初始化只回状态名 |
| 对象操作失败 | `am?_get_last_error`；语言异常的 SDK 码、详情和来源 | 不仅显示数字状态；相机异步连接还需查询源状态/事件 |
| 相机源故障分型 | `amc_source_get_status` 的 `state`、`fault_class` 与 `amc_get_last_error` 文案 | 网络类失败报 `AM_FAULT_NETWORK`，沿用既有状态码族（自 ABI 2.0 起不存在传输安全类别）。每次重连失败都更新源句柄最近一次失败详情，后续失败覆盖前次；恢复 `LIVE` 后仍保留最近失败，直到新错误写入。`reuse=1` 的真实源级故障广播至仍打开的别名；关闭别名不接收后续广播 |
| 同步与异步请求失败分类 | 相机 `amc_get_last_error` 与 `amc_request_query`；推理 `amv_get_last_error` 与 `amv_request_query` | 两种入口使用同一错误分类映射；单次请求失败只更新发起句柄，不污染共享源别名。异步成功为 `AM_FAULT_NONE`，终态按 `request_id` 不可变并保留至 TTL；对象级失败快照每次失败更新，后续成功不清除。先复制请求错误详情再 release 快照。PR #30 证据见[验证记录](../docs/verification/pr30-async-snapshot-20261204.md) |

Python SDK 异常有 `code/message/source/retryable/fault_class`；C# 有 `Status/Detail/SourceKey`。初始化严格失败后，纠正环境并在无登记上下文的屏障下显式调用 `amv_backend_retry`，不要无限重复初始化或静默换后端。共享帧专用模式不受“必须安装 ORT”要求约束。

- `amc_probe_streams` 单候选同步调用的预算从 ABI/API 入口起算。SDK 准备、全进程探测队列、线程派发及原生打开共享同一截止，进入原生前重查剩余时间；同步调用等待已开始的原生打开退出并完成清理，截止耗尽时返回候选状态 `AM_PROBE_TIMEOUT`。PR #24 本地最终候选 `386a38e9` 按指定 Windows x64 合成回环独立验收：输入预算 `1200 ms`，调用到返回的验收上限 `1350 ms`。该上限仅适用于指定回环，硬实时性及其他平台不在验收范围内。预算、截止与中断行为以 [ABI §2.4](../docs/design/dual-dll-abi.md#24-视频源b04-认证流程--b12-源身份--b13-状态机与故障分型) 为准，候选身份、实测与待验项见[验证状态](../docs/RELEASE_STATUS.md#pr-25-单候选同步探测预算)。

### 加密接入已移除（ABI 2.0）/ Encrypted input removed (ABI 2.0)

相机接入侧的加密功能已移除（自 ABI 2.0 起）：`rtsps://` 与 `https://` 地址、ISAPI HTTPS 端点不再被接受，打开或抓拍返回 `camera.urlInvalid`——请改用明文地址（`rtsp://` / `http://`，ISAPI 用 HTTP 端点）。头文件、绑定与两个 DLL 必须同批更换，并核对 `am?_get_abi_version()` 返回 131072；新旧版本库混搭在初始化时返回 `sdk.abiUnsupported`。完整迁移步骤见 [ABI 迁移指南](../docs/MIGRATION.md)。

(English) Encrypted camera input was removed as of ABI 2.0: `rtsps://` and `https://` URLs and ISAPI HTTPS endpoints are rejected — opening or capturing returns `camera.urlInvalid`; switch to plaintext addresses (`rtsp://` / `http://`, HTTP endpoint for ISAPI). Replace the headers, bindings and the two DLLs together and verify `am?_get_abi_version()` returns 131072; mixed old/new library pairings fail initialization with `sdk.abiUnsupported`. Full migration steps: [ABI migration guide](../docs/MIGRATION.md).

### 受管 RTSP 认证守卫（ABI 2.2，随 v0.10.0 提供）/ Managed RTSP authentication guard (ABI 2.2, shipped in v0.10.0)

受管 RTSP 认证守卫防相机锁号（随 v0.10.0 提供；C ABI 2.2 兼容新增，`AM_ABI_VERSION` 131074；合同见 [§2.2/§2.4](../docs/design/dual-dll-abi.md)，迁移见 [ABI 迁移指南](../docs/MIGRATION.md)）。选择加入：源描述 `am_source_desc_t.auth_guard` 与探测请求 `am_probe_request_t.auth_guard`（均尾部 `uint64_t`）——结构清零填 `struct_size` 后置值，合法取值 `0=AM_AUTH_GUARD_OFF`（默认，行为与现状完全一致）、`1=AM_AUTH_GUARD_STRICT`、标志位 `2=AM_AUTH_GUARD_FORBIDDEN_FINAL`（只可与 STRICT 组合，合法组合值 0/1/3，单独 2 按无效参数拒绝）；按旧版结构大小（源描述 64、探测请求 32）声明的调用方一律按关闭态处理，新库不得拒绝——旧结构大小不必改。

STRICT 终态判定与事件消费：STRICT 下源在打开（源订阅与流探测两入口）失败时按结构化返回码终态判定（HTTP 401＋本次确已注入非空凭据＋同步重试预算耗尽；中断/停止、超时/网络类与空凭据不进入终态），锁存该凭据代——该代不再发起任何连接；随 AUTH_WAITING 状态事件发出 `AM_EVENT_AUTH_REJECTED`（fault=AUTH，reason=`camera.credentialsRejectedFinal`）。宿主收到该事件即停用该凭据代；机器判别用事件枚举值，不解析错误文本。恢复＝显式提交新凭据：`amc_credentials_set`/`amc_credentials_set_provider`（或 `amc_credentials_invalidate`）清锁存并构成新凭据代；同凭据重提交也算一代、给恰一次重试（再 401 再锁）；迟到的认证失败上报不会吞掉刚重提交的凭据（订阅、抓取、MJPEG 流三处同口径）；提供方重取内容不变走既有 `camera.credentialUnchanged` 空转防护，不触发重连。

403 口径与适用范围：403 默认不锁存（独立子类经 `camera.authForbidden` 可观测上报＋既有有限退避），`FORBIDDEN_FINAL` 标志开启时 403 同口径计入终态。`auth_guard` 非 0 只对 RTSP 流源有效；FILE／ISAPI／MJPEG 等范围外源类型与解析后非 RTSP 地址的 DEVICE_REF 传非 0 一律返回 `sdk.invalidArgument`（不静默忽略——宿主须明确知道保护未生效）；探测请求守卫非 0 且候选含非 RTSP 地址时整次请求拒绝。锁存期内同上下文同地址且凭据内容相同的探测请求一律返回认证失败（`AM_PROBE_AUTH_FAILED`），不论该请求自身的守卫取值。

撤兜底条件：宿主现按「错误文本含 401」判认证终态的兜底，在本能力的等强度验收记录（STRICT 下错误密码单轮 open 带凭据发送总数实测钉值 1、终态后零新增发送；读数见[验证记录](../docs/verification/managed-rtsp-auth-guard-20261209.md)）支撑下撤除，撤后以 `AM_EVENT_AUTH_REJECTED` 为机器判别。Rust 直依赖调用方：`open_input` 一族与打开失败分类已改带类别枚举的结构化错误（401/403 分立，`Display` 文案不变、现有调用方零改动）——此为过渡期便利，Rust 源码不是兼容合同、不承诺 Rust API 长期稳定，DLL 线切换时迁到 C ABI。本节能力随 v0.10.0 提供；验证状态与各平台实测/未测以[交付状态](../docs/RELEASE_STATUS.md)为准。

(English) The managed RTSP authentication guard prevents camera lock-outs (shipped in v0.10.0; C ABI 2.2 compatible addition, `AM_ABI_VERSION` 131074). Opt in via the tail-appended `uint64_t auth_guard` on `am_source_desc_t` and `am_probe_request_t`: zero-fill and set `struct_size`, then `0=AM_AUTH_GUARD_OFF` (default, behavior identical to today), `1=AM_AUTH_GUARD_STRICT`, or the flag bit `2=AM_AUTH_GUARD_FORBIDDEN_FINAL` (STRICT-only combination; valid values 0/1/3, a bare 2 is rejected as invalid argument). Callers declaring the old struct sizes (64/32) are always treated as OFF — the new library must not reject them, so old struct sizes need no change. Under STRICT, an open failure (source subscription and stream probe entries alike) is judged from structured return codes (HTTP 401 + non-empty credentials actually injected this round + the synchronous retry budget exhausted; interrupts, timeouts/network errors and empty credentials never enter the terminal state): the credential generation is latched and no further connections are made for it, and `AM_EVENT_AUTH_REJECTED` is emitted with the AUTH_WAITING state event (fault=AUTH, reason=`camera.credentialsRejectedFinal`). On receiving the event, disable that credential generation; machine discrimination uses the enum value, never error text. Recovery means submitting new credentials explicitly: `amc_credentials_set`/`amc_credentials_set_provider` (or `amc_credentials_invalidate`) clear the latch and form a new generation; resubmitting the same content also counts as a new generation and grants exactly one retry; a late authentication-failure report never swallows credentials resubmitted just before it (the same guarantee across the subscription, capture and MJPEG-stream paths). A provider returning unchanged content follows the existing `camera.credentialUnchanged` no-op guard and does not reconnect. 403 is not latched by default (observable via `camera.authForbidden` with the existing bounded backoff); with `FORBIDDEN_FINAL` set, 403 counts toward the terminal state. Non-zero `auth_guard` is valid only for RTSP stream sources — FILE/ISAPI/MJPEG and DEVICE_REF entries that resolve to non-RTSP addresses return `sdk.invalidArgument`; a probe request with a non-zero guard and any non-RTSP candidate fails as a whole. While a latch is held, a probe request with the same context, address and credential content always returns authentication failure (`AM_PROBE_AUTH_FAILED`), regardless of that request's own guard value. Hosts currently matching "401" in error text as the terminal-auth signal may drop that fallback on the strength-parity record (measured credentialed-send total of 1 for a wrong-password single open under STRICT, zero additions after the terminal state; readings in the [verification record](../docs/verification/managed-rtsp-auth-guard-20261209.md)) and use the event as the machine signal instead. For direct Rust consumers, the `open_input` family and the open-failure classification now carry structured category enums (401/403 separate; `Display` texts unchanged, existing callers unaffected) — a transitional convenience only; the Rust sources are not a compatibility contract, and consumers should move to the C ABI when switching to the DLL line. This section describes content shipped in v0.10.0; verification status and per-platform measurements follow [RELEASE_STATUS](../docs/RELEASE_STATUS.md).

## 7A. v0.3 扩展能力接入（E1 / M5 / S5）

v0.3.0 起公开的三组扩展入口。合同语义以 [ABI 设计](../docs/design/dual-dll-abi.md)为准，本节只给接入要点。三组入口均为 C ABI 导出：Python 高层 `safe_sdk` 暂未封装（可经 `amrt_sdk.py` 函数表调用），C# 经 P/Invoke，C/C++ 走上文动态装载/自生成导入库路径。

### E1：OpenVINO 原生引擎（`AM_BACKEND_OPENVINO_NATIVE=4`）

第五推理路径：OpenVINO C API 直连（`openvino_c.dll`），不经 ORT 的 OpenVINO EP。与 `AM_BACKEND_OPENVINO=1`（ORT 会话 + OpenVINO EP，provider 桥接受 Intel provider 运行库符号缺失限制）是两条不同路径：4 = 原生引擎、无 ORT 参与。

- **前置运行库（v0.3.2 起与 runtime_dirs 打通）**：运行库目录随 vision `amv_init` 的 `runtime_dirs` 提供——目录内须含 `openvino_c.dll` 及其依赖闭包（openvino 主库/插件、ONNX 前端等；Python wheel `site-packages/openvino/libs/` 即满足，wheel 闭包无需 vcpkg 版的 libprotobuf/abseil 传递依赖文件）。**GPU 定向会话需闭包含 GPU 插件**（`openvino_intel_gpu_plugin.dll`，如 ORT OpenVINO EP 包线 ort-ov-124-final/OpenVINO wheel；GPU 插件可达性以运行库发现机制为准——核显在无注册 OpenCL ICD 时经 Windows 驱动店发现实测可用）。进程环境变量 `AM_SDK_OPENVINO_DIR` 为显式操作员覆盖，优先于 `runtime_dirs`（不设即用 runtime_dirs）。定位不到、缺文件或符号缺失都按候选失败进入 selection 报告；`onnxruntime.dll` 与 `openvino_c.dll` 可在不同目录并存，ORT 路径不受影响。
- **版本线**：单一绑定覆盖 2025.x/2026.x 两线（C API 符号集/结构布局逐项核对一致，无需版本分路径）；实测矩阵 2026.2.1（wheel）/ 2026.1.0（vcpkg，逐符号核签 28 个 FFI 符号 + 真实对拍）/ 2025.3.0（wheel）/ 2025.0.0（ORT OpenVINO EP 包线 ort-ov-124-final，含 GPU 插件；元素类型序数为 2025.0.x 旧表，SDK 按运行库 buildNumber 自动选线适配）四线装载+编译+推理+对拍全过（2025.0.0 线另过 GPU 定向编译推理），登记以[交付状态](../docs/RELEASE_STATUS.md)为准。候选失败详情（`amv_get_last_error`）携带定位原因（渠道+路径）、检测到的运行库版本与期望版本线（反馈 P0-1/P1-6；GPU 定向失败附 OV 设备域快照），不再需要对照文档倒推。
- **参数**：经有序选择 `amv_model_load_selected` 候选 `(4, 0)`（backend=4、device_id=0），或旧入口 backend 策略 requested=4 + strict/回退语义。设备：不传 selector 固定 CPU（默认零变化）；随 `am_backend_selection_t.device` 传 selector 即 GPU 定向（DXGI 存在性校验+OV 设备域解析，语义与粒度边界见上方设备定向节与合同 §3.5b）。
- **错误处理**：strict 候选失败返回 `vision.backendStrictUnavailable`，selection 报告含逐候选尝试阶段与错误（如 stage=runtime）；允许回退时回退 ORT CPU，回退原因进 selection 报告，不静默降级。回退矩阵（目录缺失 / 环境未设 / strict 拒绝）已实测。
- **已知限制**：不支持该枚举值的旧绑定收到 `sdk.invalidArgument`。GPU 帧直传为后续增强，首版原生引擎走 CPU 输入（GPU 帧输入能力位对两引擎统一按实际可载置位）。CPU+单加速后端约束保持；同进程多套 OpenVINO 副本或预载冲突不在承诺内。

### M5：模型热切换（`amv_model_swap`）

单调用内完成"新模型就绪 + 槽位切换"，无两步窗口。既有"load 新句柄 + close 旧句柄"两步路径语义不变，可与 swap 并存；五引擎统一（ModelEngine 抽象），无 per-engine 分支。

- **参数**：`amv_model_swap(ctx, &swap_desc, &new_desc, &out_model, &out_old_model_id)`。`am_model_swap_desc_t`：`slot_key` 槽位寻址（0=全局单槽，即既有 load 使用的槽）；`flags` 目前仅支持 `AM_SWAP_DETACH=1`，未知位或 `reserved≠0` 返回 `sdk.invalidArgument`。`new_desc` 为路径模型描述（`am_model_desc_t`：load_mode / profile_id / backend / intra_threads / path_utf8），内存模型不走 swap。输出：`out_model`=新模型句柄，`out_old_model_id`=旧模型 ID（非 DETACH 时用于后续 close）。
- **在途请求与所有权**：swap 前已提交的请求由旧模型完成、结果不丢（执行器持旧模型引用自然续命）；swap 后新请求即时路由新模型。槽位身份延续（消费方句柄/订阅不换），新模型身份独立（B14）；旧模型的 selection 查询置 legacy_model（既有语义复用）。
- **错误处理**：新模型加载失败或槽位不存在时，槽位保持原模型不变，错误码与 load 一致。旧模型释放两条路径：默认（`AM_SWAP_DETACH=0`）由调用方持 `out_old_model_id` 后续 `amv_model_close`（常规排空语义）；`AM_SWAP_DETACH=1` 时由 swap 调用内对旧模型零超时排空，**排空未完成返回 `sdk.tryAgain`**（v0.3.1 修复"DETACH 排空假成功"后的合同），调用方可重试或持旧 ID 显式补关，避免线程配额与原生会话滞留到 context 销毁。
- **已知限制**：`slot_key≠0` 当前返回 `sdk.handleInvalid`（按槽寻址未实现，合同保留字段语义）。Python/C# 高层封装未覆盖，经 `amrt_sdk.py` 函数表或 P/Invoke 调用。

### S5：编码与推流（encoder / archive / stream）

像素帧（RGBA8）→ H.264 编码（libx264 CPU 软编；NVENC 硬编为后续增强）。三组入口：`amc_encoder_create/encode/receive/drain/close`（裸编码器，输出 `am_encoded_packet_t` 引用计数包）、`amc_archive_open/write/close`（MP4 存档，close 冲刷 trailer 保证文件可播放）、`amc_stream_open/write/close`（RTMP 推流，flv/rtmp muxer）。存档/推流会话内部各持一个编码器；预算按编码器+会话元数据计费（§6 语义）；编码会话生命周期与解码器同族（三段式 close）。

- **前置运行库**：需要含 libx264 的 GPL 构建 FFmpeg（v0.3.0 起随包分发；许可边界与分发义务见[运行库许可选择指引](../docs/RUNTIME-LICENSING.md)）。LGPL minimal 构建缺 libx264 时三个入口的 create/open 返回 `sdk.notSupported`，不静默降级；解码/取图/推理路径不受影响。运行库目录仍经 `amc_init` 的 `runtime_dirs` 传入，与解码共用同一 FFmpeg 目录。
- **参数**：`am_encoder_config_t`（宽高界 16..8192，越界 `sdk.invalidArgument`；`bitrate_kbps` 0=默认 2500；`gop_size` 0=默认 60；`fps_num/fps_den` 时间基；`queue_max_items/queue_max_bytes` 输出包队列）。存档 `segment_frames>0` 时按帧数分段多文件，路径模板须含 `%d`（缺失 `sdk.invalidArgument`）。输入像素视图限定 RGBA8（其他格式 `camera.pixelFormatUnsupported`），宽高必须与创建配置一致，不一致 `sdk.invalidArgument`——底层按配置行数读取，不做隐式缩放。固定帧率合同：输出包 PTS/DTS 贯通编码器时基（1/fps）并填充 time_base；当前公开入口无输入时间参数，输入 PTS 直通属后续合同演进。
- **错误处理**：`receive` 无包且未排干 → `sdk.tryAgain`（同解码器语义）；drain 后再 encode → `sdk.drained`。输出队列满不丢包：移交失败的包暂存，下一次 encode/receive 释放空间后自动补投，可重试取回同一包。RTMP 连接/重连受总预算（15s）约束，单段截止不越预算终点；网络 IO（握手/写入/关闭 flush）经 avio_open2 安装与 fmt 同源的中断回调——单段 5s 截止与停止信号均可中断阻塞段（对端黑洞/停读不再无限占住调用线程），退避等待同样可被停止信号唤醒；预算耗尽或取消返回 `camera.timeout`；断线按既有退避（1s×2ⁿ 封顶 30s）重试。MP4 finish 错误如实上抛，不误报保存成功。
- **推流状态导出（ABI 1.7，v0.8.x RTMP 环节）**：`amc_stream_get_status` 只读快照 `am_stream_status_t`——连接状态（最近一次 open/write 成功=CONNECTED；write 因连接失败返回错误后=DISCONNECTED）、累计重连尝试（含 open 阶段退避重试，成功首连不计）、累计推送编码包载荷字节、最近一次实际等待的退避档（1s×2ⁿ 封顶 30s；从未退避=0）、最近一次失败的稳定错误码（成功不清除，会话内保持）。观察值以调用边界为准：write（含重连）进行中并发查询返回 `sdk.tryAgain`（可重试非错误，同并发 write 语义）。不调用该导出行为与 1.6 完全一致。
- **回环验证拓扑（真机门）**：`.local/tools/mediamtx-h2/rtmp-gate.yml`（MediaMTX 仅 RTMP 监听 127.0.0.1:11935，`paths: all_others`；MediaMTX v1.21.3 不支持命令行覆盖且 MTX_* 环境变量无法定义 paths，RTMP 验证必须显式配置文件）。门 `rtmp_loopback_gate_pushes_valid_stream_and_exports_status`（ignore 清单制度，`run-camera-gates.ps1` 批 RTMP）：SDK x264 推流 → ffprobe 断言 h264/尺寸/flv + ffmpeg 2 秒接收窗口 → 杀服务端触发断线重连臂（write 预算耗尽 `camera.timeout`、并发 get_status 观察 tryAgain、状态字段全导出）→ 重启服务端续推。实测口径：本机 FFmpeg 运行库对拒连端口的失败暴露最迟为单段中断 5s（服务端在线时发布路径在数据流动约 1-2s 后 available，早于此的读取按 no-stream 拒绝属服务端正常行为）。多路门 `rtmp_multi_lane_gate_pushes_concurrent_streams`（同批调度；路数 `AM_SDK_RTMP_GATE_LANES`，默认 4、范围 2..=8）：单 ctx N 路并发会话对同实例不同路径 `live/lane{N}`，每路互不相同编码尺寸为串流断言载体——逐路 ffprobe（h264+本路宽高+flv+单视频流）+并行 2s 接收窗口+逐路状态导出（CONNECTED/字节独立累计/零重连）。实测 4/6/8 路全绿（8 路为门尺寸表容量而非系统上限：MediaMTX 默认会话无上限、SDK 每路 256B 控制元数据 8 路仅占 64KiB 池 2KiB），互不串流端到端实证。网络 IO 可中断性门（`run-camera-gates.ps1` 批 F05，am-camera 侧三臂，纯本地 TCP 黑洞不依赖 MediaMTX）：握手黑洞 15s 预算内有界 Timeout、tcp:// 载波写背压 5s 单段截止报 Io、open 段停止信号 <2s 返回；未修复基线（ee84099）同形黑洞握手挂起不归——可证伪对照见 `.local/evidence/sdk-fixc-20261116/`。
- **已知限制**：原为 Windows x64 限定；2026-12-03 起三入口在 Windows x64、Linux 与安卓放开，非 Windows x64 平台给解码档运行库时返回 `sdk.notSupported`（见上文「Linux 与安卓」节）。RTMP 已按回环真机门验证（单路断线重连臂+多路并发推流+网络 IO 黑洞可中断性三臂；MediaMTX v1.21.3 回环拓扑，见[交付状态](../docs/RELEASE_STATUS.md)；跨机/公网 RTMP 服务端、rtmps/rtmpt URL 前缀、小时级长稳与 >8 路并发仍按交付状态如实登记——黑洞写背压臂以 tcp:// 为载波（同 URLContext 中断层）未另造 RTMP 服务端背压形态；FFI 前缀校验仍限 `rtmp://`）。能力位不含编码位，运行库是否含 libx264 以实际 create/open 调用结果为准。Python/C# 高层封装未覆盖，经 `amrt_sdk.py` 函数表或 P/Invoke 调用。

## 8. 从源码构建与材料

### RTSP配置与转换预算（本地R3，未发布）

C入口在配置复制/包framing分配前预留工作区；成功后载荷容量和Reader保留配置继续计费，临时余量归还。原生错误时先销毁Reader缓冲再归还许可，拉取/外持的包不因Reader关闭失效。HTTP探测先预留既有4 MiB抓图包络，RTSP探测采用相同Reader；候选资源不足仍报Pending，可在释放占用或新建预算合适的Context后显式重试。公共set_limits不能通过恢复旧值提高已下调的限额。

Rust高级调用新增`Reader::open_with_budget`、`read_packet_with_budget`与`retained_buffer_bytes`；预算闭包在SDK相关分配前调用，调用方必须保留许可覆盖Reader配置、错误后缓冲及返回包实际容量。成功后可按实际保留容量拆分额度；不能在闭包返回时自动退账。原`open/read_packet`兼容保留调用方自行管理的行为。FFmpeg/网络库内部内存、allocator开销不在此回调硬限内；未消除既有包转换复制。

推理通知注册时先按完整条目（含许可）为固定队列槽预留控制字节；存储占一个控制项，活通知另外占项和关闭屏障，不重复计存储字节。空闲槽继续占字节、运行期不扩容，排队加忙回调不超过槽数；注销/停止且回调排空后释放缓冲。至少需一个存储项及一个活通知项；额度不足可在注册时明确resourceExhausted，初次失败不残留通知线程，预算拒绝新注册时原通知已排空、回调为未注册。通知丢弃不改变结果查询或请求终态。C头、布局、能力位、Python/C#签名未变，无需换ABI冻结代次。

媒体源事件也先为固定队列预付控制存储，再登记活事件项；空闲槽不提前退账，运行期不扩容。最多64项且受Context剩余控制预算限制，存储本身占一项。满载只丢待处理旧提示，不能抢占忙回调；只有忙项时丢新提示，丢弃不影响权威源状态或视频数据。注销/停止待回调排空后释放。小额度注册可明确resourceExhausted，首次失败不残留事件线程；预算拒绝新注册时原回调已排空、处于未注册状态。

源码 manifest 声明 Rust 最低 1.90；本轮已验证范围见 [当前验证状态](../docs/RELEASE_STATUS.md)，未来运行包工具链以其 build-record.json 为准，不代表逐个复验所有工具链版本。源码开发者需要兼容 Rust 与 Windows x64 MSVC 工具，在仓库根目录执行：

```powershell
cargo build --release --locked -p am-camera-ffi -p am-vision-ffi --features am-camera-ffi/shared-frames,am-vision-ffi/shared-frames
```

默认输出在 `target/release/`；设置 `CARGO_TARGET_DIR` 后以该目录为准。自行构建的产物属于自行维护的副本，不是交付物；宿主若自行静态链入源码，同进程只采用静态宿主或双 DLL 消费形态之一，不要把两种域重复装配。源码包与 Windows 包的来源版本、文件清单分别按各包 manifest 核对。

`licenses/`、第三方声明、对应源码及构建材料属于运行包材料，部署/再分发时保持与实际运行库对应。模型权重和现场凭据不随 SDK 包提供。内部构建日志、环境清单、测试数据库和现场数据不是接入所需文件；验收与发布审批仍以单独归档的证据和负责人决定为准，本说明不代替未执行平台/硬件测试。

本地r7新增`amc_source_set_decode_policy(source, policy)`；Python `Source.set_decode_policy(software_only=True)` / `Source.get_decode_hardware_report()`，C# `CameraSource.SetDecodePolicy(true)` / `GetDecodeHardwareReport()`。调用顺序：打开源→在单拥有者且未订阅像素时设置→订阅；SOFTWARE_ONLY=1不探测硬件，默认PREFER_HW=0不是“最快后端”。多拥有者或首次像素订阅后变更拒绝，可用reuse=0新开独占源；push尚无回调也冻结。相同值幂等，不触发刷新。

查询返回requested_policy/effective_policy、初始化selection、实际actual_backend、last_failure/last_status、decode_generation；仅有真实帧才stream_verified。像素失败后新关键帧恢复CPU，不重放旧RTSP包，不改变压缩配置代次；无像素消费者不创建decoder。本地后续R3已将初始化/解码移入受既有额度限制的worker（见下节），不能据此保证任意驱动故障的关闭时延；详见[限制和量化](../docs/verification/sdk-r2-rtsp-hardware-20261026.md)。本机RGBA回读硬件慢于CPU，按宿主需求选择策略，不保证自动最快。

Local H5 core: bounded Rust model selection and explicit CUDA device discovery are implemented; CPU fallback/strict and native failure diagnostics tested. Explicit C inference device probes/cached reports are also available locally; C model-selection extensions, accelerated inference and recovery acceptance remain open. See [core verification](../docs/verification/sdk-h5-selection-core-20261026.md). Hardware-vs-CPU RGBA latency alone is not a defect; CPU offload and overall budgets require measurement. / H5核心阶段已保存，未发布；不等于整包完成。

### Local RTSP parameter reuse / 本地RTSP参数复用

Local RTSP pixel initialization/decode/readback now runs in one lazy bounded worker per source, sharing the existing decoder limit; compressed-only sources create none. Overflow restarts only the pixel reference chain. Native work must actually finish before source close can report Closed; do not launch replacement sessions repeatedly when a driver call is still pending. See [bounded execution validation](../docs/verification/sdk-r3-pixel-worker-20261026.md). / 像素处理移出读流线程，队列计入现有统计；通用Media threads字段未完整覆盖，0不代表无worker。采样上限合同不变；后续本地[节拍修复](../docs/verification/sdk-r2-cadence-20261026.md)只对限帧消费者在有更新待处理包时省略旧画面物化，保留参考链；0上限不额外合并。像素worker内部最多提前50ms准备并用短sleep等待真实deadline，不阻塞压缩读流、不承诺硬实时或最低FPS。H.264三组实际交付已改善，延迟代价及全编码矩阵分别登记。

Local RTSP parameter changes reuse the existing selected device and decoder permit at the next random-access picture; queried execution is cleared until a new frame succeeds. Retained frames remain valid. Budget pressure waits for a later random-access picture; native failure follows CPU recovery without replaying the failed RTSP packet. No new API or published asset is required by this internal change; see [validation](../docs/verification/sdk-r2-rtsp-reconfigure-20261026.md). / 本地参数重建复用不代表硬件整包或真实采样帧率问题已完成。

### Local inference device reports / 本地推理设备报告

Unpublished ABI1.1 r8 only: use bindings and DLL from the same source revision. C callers invoke `amv_probe_inference_hardware(ctx, 1500)` explicitly, then `amv_get_inference_hardware_report(ctx, buffer, 65536, &required)`; required includes NUL. Zero-capacity length lookup does not probe. Python: `VisionContext(..., shared_frames=True).probe_inference_hardware()` / `.get_inference_hardware_report()`; C#: `ProbeInferenceHardware()` / `GetInferenceHardwareReport()`. Close/dispose the context normally. Examples of exact raw calls and buffer/error handling are in `scripts/sdk/test-inference-hardware.py`.

设备报告可在无ORT的纯共享帧context查询，显卡被枚举不等于ORT/CUDA可用。常规查询不刷新驱动；缺失/失败读device_probe.stopped，不要当作零设备。observations为SDK域累计观察，非当前模型健康/全GPU节点证明；模型选择仍按原C接口或新增Rust策略，本阶段不扩旧运行库替换合同。默认64KiB控制预算内缓存16KiB、查询48KiB，两者各一项；其他控制对象或并发查询可能明确resourceExhausted，应归还控制对象/减少并发，不能无限重试。关闭态仅返回空快照。

有序选择的context尝试是加载时快照，Run只刷新模型缓存。Python/C#为关闭安全串行化同一资源操作；需边执行边查状态时选择异步推理。新查询不提供后台刷新或驱动测速。

新有序加载按各候选实际配置准入，不让列表内OpenVINO的最大线程预留阻断CPU；允许回退仍须列出CPU，strict仍拒绝。Rust源码高级调用可用`Model::load_selected_admitted`提供短小准入闭包，调用方持有的许可须覆盖整个模型寿命；普通load/load_selected兼容不变，C签名/布局/能力位不变。原生Run失败不自动重放，关闭旧模型再显式加载新身份；见[资源准入验证](../docs/verification/sdk-h5-resource-admission-20261027.md)。

## Standalone decoder configuration storage / 独立解码配置存储（本地R3，未发布）

独立解码器的extradata复制先占Context帧字节预算，参数缓存另计，原生重配置的Annex B序列化暂存先预留并持有至调用结束。重置构造期间新旧上下文重叠占用，低预算可明确返回resourceExhausted；构造或缓存更新准入/分配失败不提交新配置/缓存。`amc_decoder_reset(dec, NULL)`共享不可变配置，不另复制其extradata；各原生上下文自己的参数缓存仍分别计费。重置失败保留旧代次与外持帧，不承诺任意原生驱动故障均可无损回滚。FFmpeg/驱动内存、allocator开销不冒充SDK字节硬限。

Rust `visit_access_units` synchronously visits borrowed NAL slices without a list allocation; earlier visits may happen before an invalid tail is reported. Plan changes during visitation and commit only after success. The old Vec API and existing accepted input boundary remain; this is not full-pipeline zero-copy. See [verification](../docs/verification/sdk-r3-decoder-retained-20261027.md).

Local standalone-decoder input slots and the existing 256-entry timing table reserve control storage before allocation and keep idle capacity charged until context replacement/close frees it. Reset temporarily needs both old and new storage; insufficient control budget leaves old generations and frames intact. The default control ceiling remains 64 KiB, so independent maximum limits are not a promise that every maximum fits simultaneously. Smaller queue_max_items reduces input metadata. C ABI is unchanged; see [validation](../docs/verification/sdk-r3-decoder-metadata-20261027.md). / 输入/时间元数据先准入、固定容量及持续计费。

**Control-budget arithmetic for concurrent decoder creation（sdk-q1 定性，2026-11-15）**: each decoder reserves 13,408 B of the 64 KiB control budget (input slots + timing table), so **exactly 4 decoders fit** (4×13408=53,632 ≤ 65,536 < 5×13408=67,040) — a 5th concurrent `amc_decoder_create` returning `resourceExhausted`(8) is the designed contract behavior (the ceiling is contractually fixed), not a bug. The same overlap arises when one decoder is being destroyed while others are created (admission is microsecond-fast, release millisecond-slow — the create wins the budget race), or when an in-flight hardware probe holds its 32 KiB query share. Guidance: on a designed rc=8 during concurrent create, retry after the in-flight destroy/probe completes or serialize creation; the effective concurrent-decoder count under the default budget is 4 regardless of `max_decoders=8`. Diagnostic gate `decoder_concurrent_create_budget_boundaries` (ignore 套件) reproduces the boundary deterministically. / **解码器并发创建的控制预算算术**：每个解码器占用 64 KiB 控制预算中的 13,408 B——**恰好容 4 个**（第 5 个并发 create 返回 rc=8 属合同设计行为非 bug，上限为合同固定值）；销毁与创建同窗（准入微秒级先于释放毫秒级）与在途硬件探测占 32 KiB 查询份额是另两个常见重叠源。指引：并发创建遇设计性 rc=8 时等待在途销毁/探测完成后重试或串行化创建；默认预算下有效并发解码器数为 4（与 max_decoders=8 的标称差异源于预算而非个数硬限）。诊断门 `decoder_concurrent_create_budget_boundaries` 确定性复现边界。

Local RTSP pixel queues reserve their actual bounded reference slots once; the 128-entry receipt-time table evicts before insertion to prevent a transient 129th entry from doubling storage. Existing budgets, final association order and sampling policies are unchanged. This removes excess SDK container capacity, not native decoder memory or whole-process RSS; see [validation](../docs/verification/sdk-r3-rtsp-storage-20261027.md).

Local continuous ISAPI subscriptions prepay their reference slots and 120-entry FPS history, retaining idle storage credits until destruction. History evicts before insertion; rejected creation/registration does not retain a continuous-consumer slot. Low control budgets may reject start explicitly. Stop drains work; destroy/release frees the retained object storage, while externally held images keep their existing lifetime. [Verification](../docs/verification/sdk-r3-capture-storage-20261027.md).

Local inference executor storage now shares the existing 64 MiB global ceiling with in-flight preprocessing: fixed Job/worker-handle slots plus retained Context-index capacity. Index growth reserves old/new overlap before allocating and before publishing/replacing requests. Context/class limits remain separate; idle capacity stays charged until executor destruction. Context queue_bytes retains its logical data meaning, not total executor memory or RSS. Bounded stack snapshots and direct folds avoid temporary Vec lists. [Validation](../docs/verification/sdk-r3-executor-storage-20261027.md).

Local inference request tables also reserve backing capacity and growth overlap from Context control bytes. Undersized budgets can return resourceExhausted before publishing an ID or replacing a pending request. Idle capacity stays charged until the service is destroyed, but is reusable and does not count as an externally held buffer or control snapshot item. Reducing a policy does not revoke existing storage. Context queue_bytes still reports logical in-flight/results, not all control memory. [Validation](../docs/verification/sdk-r3-record-storage-20261027.md).

Local Media capture request/coalescing/cadence/consumer/subscription indexes and Flight bodies now reserve control bytes, including growth overlap and idle retained capacity. Request control-item limits remain in force. Pre-admission table failures return no ID; an already accepted asynchronous request may instead reach a failed terminal state if subsequent Flight/HTTP/cache work fails. Cache failure completes and retires the shared Flight, permitting later attempts. Closed subscriptions leave the active index without revoking their still-valid handles or held images. Lowering admission limits does not close existing sources. Metadata does not add external-buffer close barriers; queue_bytes remains logical data usage. [Validation](../docs/verification/sdk-r3-capture-tables-20261027.md).

Local ABI 1.1 r10: check `AMC_CAP_WORKER_BUDGET`, then use `amc_get_worker_budget(ctx, &limit)` / `amc_set_worker_budget(ctx, maximum)`. Default/ceiling 64 SDK workers per Context; only tighten, zero blocks new workers, and shrinking below live/reserved slots returns resourceExhausted without changing the old limit. Python: `camera.set_worker_budget(8)` / `get_worker_budget()`; C#: `SetWorkerBudget(8)` / `GetWorkerBudget()`. `examples/camera.py --worker-budget 8` configures before opening sources. A lazy pixel worker may enter resource wait after subscription admission while compressed delivery continues. Stats report SDK slots (including startup reservations), not caller/driver OS threads; peak preserves history across limit changes. Closing allows read-only query; mutations/Closed queries reject. Use matching local DLL/bindings, not public ABI 1.0 artifacts. [Evidence](../docs/verification/sdk-r3-media-workers-20261027.md).

### 模型输入的稳定性 / Model input stability

文件模型及其外部权重应在整个加载调用期间保持可信且不被修改或替换。SDK预检查按已打开文件句柄读取，检查阶段的SDK自有副本不超过256 MiB；ORT文件入口会重新按路径打开，SDK无法保证ORT看到相同文件或约束其内部读取。内存模型在同步加载返回前需保持字节有效且不可变，返回后调用方可释放或修改；不支持外部权重的限制保持不变。

Keep path models and external weights trusted and unchanged throughout loading. SDK preflight reads at most 256 MiB from an opened handle, but ORT reopens the path; the SDK cannot guarantee an identical file or cap ORT internal reads. Memory model bytes must remain valid and unchanged until synchronous loading returns; callers may release or modify them afterwards. External weights remain unsupported for memory models.
# 开放词汇模型的嵌入配对

输入维度和类型匹配不能证明文本嵌入空间与检测头配对。异源文本塔可能产生集中于 letterbox 填充带的假框，未归一化图像可能产生饱和假分；实测背景见 `docs/EXTENSION_CAPABILITIES.md`。模型制作者负责确认图像预处理和文本塔与检测头配套，SDK 当前不提供嵌入空间健康度探测。

运行期词表绑定走 `amv_vocab_bind`（合同 dual-dll-abi.md §4.1 开放词汇段）：文本塔独立加载为 `task=text-encoder` 档案模型，调用方用配对 tokenizer 预先化词（SDK 不内置 tokenizer）；绑定后检测模型图像入口推理自动注入嵌入（含 GPU 帧直传入口——嵌入快照按 CPU 内存绑定第二输入，每次注入一次 H2D，首版无设备侧缓存；CUDA 后端 + GPU 帧与 CPU 图像路径同词表同码），重复调用即换词表，结果按逻辑类目输出并附组内提示词命中明细（`vocab_hits`——组内跨提示词命中合并为单框保留最高分，明细保留原始命中词索引供业务过滤，同框不同类目各自独立输出不去重）。

### ROI 级联推理（C1，v0.6.0）

`amv_infer_cascade_sync` / `amv_infer_cascade_async`（`primary, secondary, image, cascade, params`）一次调用完成"全图一级检测 → ROI 生成 → 逐 ROI 裁剪放大 → 二级检测 → 坐标回映"。两级模型独立句柄（典型：一级防护服、二级手部），均须 detect 类档案；vocab 绑定模型可作二级。ROI 来源静态（归一化 xyxy 数组）与动态规则（类别过滤/外扩比例/最小尺寸）可并存，合计上限 16 超限按一级置信度截断。一级结果在 `detect` 主通道不变；二级框与来源明细（`hits`：来源一级框索引/静态=-1、实际 ROI）在 `amv_result_t.cascade`；`skipped_count>0` 表示有 ROI 未执行（二级句柄关闭=全跳过）。单 ROI 失败跳过不废整批；GPU 帧输入显式拒绝（ROI 裁剪需 CPU 像素）。Rust 直依赖调用形态见 `examples/vision_cascade_tracker.rs`。

### 跨帧目标跟踪（v0.6.0）

`amv_tracker_create` / `amv_tracker_update` / `amv_tracker_reset` / `amv_tracker_close`——与推理解耦的 SORT 级关联：update 接受任意来源 `am_detect_box_t` 数组（检测结果、级联二级框、外部检测器），返回带 `track_id`（单调递增不复用）+`age_frames`/`hits` 的框。恒速预测+确定性 IoU 贪心匹配；`confirm_hits` 显式设 1 时建档帧当帧输出（业务自带时序确认场景）；TTL 内消失重现保 ID；输出为喂入值透传不平滑。参数上限合同冻结（ttl ≤ 10000、confirm ≤ 1000、max_tracks 1..4096）；update 调用序即帧序（跳帧/乱序调用方保证）。

### 单帧图像导出（v0.6.0）

`amc_frame_encode(ctx, pixel_view, opts, out, capacity, out_size)`——宿主持有的任意像素视图编码为 JPEG/PNG 字节（取证/快照/调试）。无状态单次调用不占编码器句柄；全像素格式（NV12 内部矩阵换算）；容量不足时 `out_size` 填所需大小并返回 `sdk.limitOutOfRange`（不返回半份），按值重试一次即得；输出上限 32MiB。



### GPU 帧引用单帧导出（`amc_frame_encode_gpu`，C ABI 1.9）

`amc_frame_encode_gpu(ctx, gpu, opts, out, capacity, out_size)`——GPU 帧引用（`am_gpu_frame_ref_t`，D3D11 NV12 纹理）编码为 JPEG/PNG 字节，与 `amc_frame_encode` 并列：opts、两段式容量（容量不足 `out_size` 填所需大小并返回 `sdk.limitOutOfRange`，不返回半份）、输出上限 32MiB、无状态单次调用、不占编码器句柄均同语义；须在上下文运行中调用（否则 `sdk.handleClosed`），回调内重入被拒（`sdk.callbackContractViolation`）。输入校验：`d3d_format`=103、`texture` 非空、宽高非零且 ≤8192 且为偶数，否则返回 `sdk.invalidArgument`。借用语义与推理 GPU 帧输入相同（合同 §3.3a）：引用在租约借用期内消费、同步借用至返回，不跨租约持有，无异步入队形态；回读时另按纹理描述符核对尺寸/格式/subresource，与声明不符即拒。

当前实现将纹理 D3D11 staging 回读到宿主 NV12 后走既有导出链——含一次同步 GPU→CPU 回读，不是零拷贝；`am_gpu_frame_ref_t` 无色彩字段，按 BT.601 limited 处理；纹理到编码器输入的转换路径属 SDK 内部决策（合同 §2.12 只定行为不定路径），后续版本可能变化。公开头自 v0.8.4 起声明（`AM_ABI_VERSION` 65545，C ABI 1.9，am_camera 库），实现于 v0.8.4 定版之后落地，自 v0.8.6（2026-12-02）起可调用——v0.8.4 源码包与基于 v0.8.3 的维护版 v0.8.5 均不含；无专用能力位，ABI 版本号不足以判断可用性：按动态加载接入时以该符号可解析为准（如 `GetProcAddress` 非空）；NVENC 硬件编码仍为"后续"定位，本函数不提供。

### Rust 直依赖 IoBinding 保活提醒（v0.6.x 修复随记）

SDK 内部已修复：ORT IoBinding 对输出绑定的 MemoryInfo 按裸指针保留——自行组合 IoBinding 的 Rust 直依赖调用方若在 run/析构前释放该对象，会触发随机延迟段错误（SDK 修复见 CHANGELOG 01a819c）。自组绑定时让 MemoryInfo/Allocator 与 binding 同生命周期（字段声明序即 Drop 序）。

### 会话输入尺寸纪律（v0.6.x 研究发现随记）

同一模型会话内交替提交不同输入尺寸，每次形状切换后首次推理会触发推理引擎的执行计划重规划（实测 +30ms 量级惩罚）。**每会话固定一个输入尺寸；需要多档分辨率的部署用多个会话**（多会话完全消除该惩罚，实测验证）。

### GPU NV12 级联 / GPU NV12 cascade

ABI 1.5 通过 `AMV_CAP_GPU_CASCADE` 协商 GPU 输入。两级使用同一 Context 的 CUDA 设备 0 检测模型。默认逐 ROI，调用 `amv_model_configure_batching` 为二级模型启用攒批并将 max_batch_items 设为 4 后才合批。提交返回前纹理已复制到设备快照。遇到不支持或预处理队列满时，可使用相同画面的像素输入和 CPU 模型显式重试。设备后端缓存及工作区需另外留显存余量。默认 TF32 下合成回放曾出现低置信度首框切换。实景照片对拍使用显式 CUDA FP32，具体验证范围见交付状态。

四帧严格对拍可在装载两级 CUDA 模型时使用 `AM_BACKEND_STRICT_CUDA_FP32`，仅关闭对应会话的 TF32。
## 模型档案实例配置 / Model profile configuration

在 PROFILE 模式传内置 `profile_id`。将 JSON 配置放入 ONNX 元数据 `framebraid.profile_config.v1`，用 `framebraid.profile_config.sha256` 写入该 JSON 的原始 UTF-8 字节 SHA-256。例 `{"profileId":"detect-yolo11n-nms-v1","classCount":3,"classNames":["person","helmet","glove"],"inputSize":320,"confidence":0.6}`。模型须单文件并符合选定档案的输入输出。显式推理阈值优先，空参数使用实例默认值。检测及分类结果可读已有的类名字段，分割和旋转框按 `class_id` 索引同一类别表，Pose 保持单类 COCO-17。加载失败可从上下文读 `vision.profileUnsupported` 诊断。RAW 仍可显式加载。

Select the built-in `profile_id` in PROFILE mode. Store the JSON shown above as `framebraid.profile_config.v1` in the ONNX model metadata and its exact UTF-8 SHA-256 as `framebraid.profile_config.sha256`. Use a self-contained ONNX model with the selected profile's input and output contract. Explicit inference thresholds take precedence. A null parameter uses the model default. Detection and classification expose configured names through their existing result fields. Segment and OBB use `class_id` to index the same table, and Pose retains the single-class COCO-17 layout. On failure, read the context's `vision.profileUnsupported` diagnostic. RAW remains available as an explicit mode.
