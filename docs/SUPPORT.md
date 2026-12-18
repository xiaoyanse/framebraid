# Support boundaries / 支持边界

开发版 Rust 参考源码提供 `am_camera::media::sdk_io::digest_authorization(method, uri, &secret, challenge, nc, cnonce)`，返回 `Result<String, IoError>`。使用 `am_camera::credentials::Secret`、实际 HTTP 方法、含查询串的请求目标和单条 Digest 挑战。支持 MD5、MD5-sess、SHA-256、SHA-256-sess，qop 为 auth 或缺省，不支持仅 auth-int。调用者按 nonce 从 1 递增 nc，传入随机 ASCII 令牌作为 cnonce。返回值只发给对应来源，不记录日志。函数不联网、不缓存、不重试。此接口供维护源码副本时参考，不新增 Rust 依赖兼容承诺。

开发版 Rust 参考实现的 RTSP 远程预连接最多 32 个并发探测，DNS 和 TCP 合计 5 秒。调用方每 50 ms 内检查一次停止标志，已进入系统调用的线程在退出前继续占用名额。读包等待在取得非空目标视频包后才开启新窗口。该限制不改变 C 接口的独立超时配置。

开发版 C# 支持 `ContinuousJpeg` 拉取连续快照、`SubmitEncodedBatch` 提交 JPEG/PNG 批次，以及双库 `GetStats()` 和 `GetLimits()`。本次仅封装拉取模式和编码图像批次，C# 仍覆盖部分 C 接口。

Development C# version queries were tested with Windows x64 v0.11.0 binaries. / 开发版 C# 双库版本读取已配 Windows x64 v0.11.0 双 DLL 实测。其他平台的托管调用未验，C ABI 未变。

Development builds include the RKNN backend. Android arm64 `libam_vision.so` passed synthetic FP16 and INT8 cases. Linux ARM64 passed stub tests only. Linux RK3588 hardware remains unverified. Windows DLLs do not support RKNN. Supply the runtime separately pending distribution clearance. / 开发版已接通 RK3588 原生推理。Android arm64 的 `libam_vision.so` 已验证 FP16、INT8 合成模型，Linux ARM64 仅通过 RKNN 替身测试，Linux RK3588 实机待验。Windows DLL 不支持 RKNN。运行库待授权，未随包。[验证记录](verification/rknn-20261218.md)。

> 2026-10-27用户裁决：完整硬件矩阵及固定4h/24h长跑已移出强制验收，不再作为R1～R5收口阻塞，也不改记为通过。保留已有原始证据；功能、失败回退、资源上限、所有权/取消/关闭定向回归及适用量化继续必验。硬件按实际设备和已声明范围记录实测/未测，不要求穷尽全部设备组合。历史“矩阵/长跑仍待”仅描述旧范围，不恢复已撤销门槛。

OwnedPixels protects frame/shared/RGB owners through synchronous calls and default-copy async submission; it is a language convenience layer, not a new native retain mode. Legacy raw views, external array writes, result raw views, real camera-frame hardware paths and five-family accuracy retain their separate caller obligations/validation. / 新门面不消除全部低层误用或替代硬件验收。

Local Python/C# notification buffers are bounded to 256 hints per model; overflow drops oldest and increments language-only loss counters. / 通知不是可靠事件账本，裸像素视图拥有者、五类模型/硬件及持续运行验收仍按R4/H2/H5待办处理。

Local auxiliary Rust H264Hub (shipped in v0.2.0): 16 current sources per instance; stopping work cannot be replaced until exit. Handle `DenyReason::TooManySources` in exhaustive matches. / 与C ABI Context额度分开，不是全进程线程保证，见[记录](verification/sdk-r3-rust-hub-20261027.md)。

Subscription handles expose the typed session terminal reason via `terminal()` (`AuthFailed` / `CodecNotSupported(<codec>)`; `None` before terminal state and on normal stop; guaranteed non-empty once `Closed(1008, …)` arrives). Only the HTTP 401 equivalence class is terminal — 403 keeps backoff retry (the 403-as-terminal switch is the C `auth_guard`); auth terminals arising before a subscription exists are not exposed here. / 订阅句柄经 `terminal()` 带类型读取会话终态（`AuthFailed`／`CodecNotSupported(编码名)`；未终态与正常停流为 `None`；收到 `Closed(1008, …)` 后必非空）。仅 401 等价类计终态：403 按退避重试不判终态（403 计终态开关在 C 接口 `auth_guard`）；订阅建立前发生的认证终态不经本入口暴露。

[Documentation / 文档入口](README.md)

Supported delivery scope (2026-12-02): the released DLLs, C headers, Python/C# bindings and checksum files; the published Rust sources are reference material, and direct source dependencies receive no compatibility commitment or support. Interface presence, tested behavior and release commitments are separate. No support SLA is promised. See [current local evidence](RELEASE_STATUS.md).

支持的交付范围（2026-12-02 定）：发布包中的 DLL、C 头文件、Python/C# 绑定与校验文件；公开的 Rust 源码是参考资料，直接当依赖使用没有兼容承诺、不在支持范围内。接口存在、实测通过与交付承诺分开，不承诺支持时限。

v0.6.0 adds C ABI 1.3 compatible surface (ROI cascade inference `amv_infer_cascade_sync/async` with per-ROI skip observability; cross-frame object tracking `amv_tracker_*` SORT-grade association with confirm/TTL semantics; single-frame JPEG/PNG export `amc_frame_encode`). All three are integrator-confirmed; a Rust direct-dependency example ships in `examples/vision_cascade_tracker.rs`. / v0.6.0 新增 C ABI 1.3 兼容面（ROI 级联推理含逐 ROI 跳过可观测；SORT 级跨帧目标跟踪含确认/TTL 语义；单帧 JPEG/PNG 导出）。三项均经接入方确认；随包附带 Rust 直依赖调用示例（examples/vision_cascade_tracker.rs）。

v0.5.0 adds C ABI 1.2 compatible surface (FILE-source seek/duration/rate/loop; open-vocabulary binding `amv_vocab_bind` with per-box hit details). Text-tokenizer pairing and embedding-space pairing remain caller responsibilities (A3 honesty boundary); vocab end-to-end on real dual-model weights is registered as pending, covered by synthetic tests this release. / v0.5.0 新增 C ABI 1.2 兼容面（FILE 源 seek/时长/倍速/循环；开放词汇绑定与逐框命中明细）。tokenizer 配对与嵌入空间配对责任仍在调用方（A3 诚实边界）；vocab 真机双模型端到端登记待验，本版以合成测试覆盖。

Local C ABI 1.1 r10 exposes a Media worker budget per Context (default/ceiling 64, tightening only, zero disables new SDK workers). Counts cover the eight C ABI worker kinds, excluding caller threads and unmanaged driver threads. Direct Rust SessionPool configuration remains a separate audit path. Python/C# helpers and Windows x64 loopback checks are [recorded](verification/sdk-r3-media-workers-20261027.md); no published-platform or soak guarantee is added. / 历史峰值不随收紧清零，不能拿旧峰值与新上限误判超额。

[v0.11.0 verification](verification/v0110-release-20261218.md) covers Windows x64 and Linux x64/ARM64 release binaries. Windows dependencies are supplied separately. Android arm64 was tested locally only. / 本版发布 Windows x64 和 Linux 双架构，Windows 运行库另备，Android 仅本地验证。

For the v0.10.0 release (published 2026-12-09), readings are registered in [RELEASE_STATUS](RELEASE_STATUS.md) (v0.10.0 section) and `docs/verification/` — the 37-gate list is green on Windows x64, in the Linux x86_64 container and on the Linux ARM64 device; artifact-level release-gate readings are registered in the same section. For the Windows x64 validation record of the earlier release (v0.8.7), see the [release validation record](verification/sdk-v087-release-20261203.md). It covers CPU, D3D11VA hardware decoding and the GPU inference paths (CUDA/DirectML), including the device-targeting selector and the OpenVINO remote direct-input path; the ABI 1.9 device-resident outputs and the GPU frame encode input carry their own real-machine records linked from that page. / v0.10.0（2026-12-09 发布）的读数登记在 [RELEASE_STATUS](RELEASE_STATUS.md) 的 v0.10.0 段与 `docs/verification/`——三十七门清单在 Windows x64、Linux x86_64 容器与 Linux ARM64 真机全绿；制品层发版门读数已登记在同段。更早版本 v0.8.7 的 Windows x64 验证记录的 CPU、D3D11VA 硬解与 GPU 推理路径（CUDA/DirectML）、设备定向选择器及 OpenVINO remote 直传路径验证范围见[验证记录](verification/sdk-v087-release-20261203.md)；ABI 1.9 设备驻留输出与 GPU 帧编码输入的真机记录自该页链接。

| Area / 方面 | Current scope / 当前范围 | Limits / 限制 |
| --- | --- | --- |
| Platform / 平台 | Windows x64; Linux x86_64, Linux ARM64 and Android arm64 code-enabled (encode, archive-write and streaming entries); from v0.9.0 (published 2026-12-08) the Linux x86_64 and Linux ARM64 binaries ship as release assets — software decode, CPU inference and CUDA inference on Jetson (first device-verification batch, 2026-12-08 scope); Android arm64 stays code-enabled and does not ship in v0.9.0 or v0.10.0 / Windows x64；Linux x86_64、Linux ARM64 与 Android arm64 代码已放开（编码、存档写、推流三入口）；自 v0.9.0（2026-12-08 发布）起 Linux x86_64 与 Linux ARM64 随版发布二进制——软解、CPU 推理与 Jetson CUDA 推理（首批设备验证范围，2026-12-08 口径）；安卓 arm64 保持代码已放开，v0.9.0 与 v0.10.0 不随版发布 | New-platform verification is tracked in [RELEASE_STATUS](RELEASE_STATUS.md) (the 37-gate list is green on Windows x64, on a Linux ARM64 device and in a Linux x86_64 container; Android arm64 is covered by a five-case C check plus the two stream arms measured on 2026-12-03, not by the full list); on Linux the GPU frame input, the GPU NV12 cascade entry and hardware decoding answer sdk.notSupported (platform gate constant-false); macOS/mobile and other architectures separately verified / 新平台验证状态以 [RELEASE_STATUS](RELEASE_STATUS.md) 为准（三十七门清单在 Windows x64、Linux ARM64 真机与 Linux x86_64 容器全绿；安卓 arm64 是 C 检查程序五用例加 2026-12-03 补测的推流两臂，不是整组）；Linux 的 GPU 帧输入、GPU NV12 级联入口与硬件解码返回 sdk.notSupported（平台门恒否）；macOS 等其他平台另验 |
| Build / 构建 | Two DLL targets are delivered; Rust sources are published for reference / 交付双 DLL 目标；Rust 源码公开仅供参考 | Local Windows Release candidate verified within recorded scope / 本地 Windows Release 已限定范围验证 |
| Languages / 语言 | Recorded C/C++17/C#/Python calls / 已记录实调 | Java not delivered / 不交付 Java |
| Media / 媒体 | ISAPI, RTSP H.264/H.265/MJPEG, standalone H.264/H.265 | Camera/FPS/recovery depend on workload and configuration / 相机、帧率、恢复依负载配置 |
| Local FILE / 本地文件 | MP4 H.264/H.265 initial scope, shipped since v0.4.0 / 首版口径 MP4 H.264/H.265，v0.4.0 起随包 | Seek (three modes), duration, rate and loop shipped in v0.5.0 (real-FFmpeg integration green) / seek 三档、时长、倍速与循环已随 v0.5.0 交付（真机 FFmpeg 集成全绿） |
| Direct decoder / 独立解码 | Complete Annex B AU / 完整 Annex B AU | Caller assembles fragments/converts packetization / 调用方装配分片与转换封装 |
| Vision / 推理 | Five fixed profile families and supported RAW tensor paths / 五类限定档案及支持的 RAW 张量 | Exact dtype/shape/export contracts; not all YOLO / 非全版本 YOLO |
| Acceleration / 加速 | CPU/OpenVINO/CUDA selection APIs; GPU-frame direct input on CUDA sessions and OpenVINO GPU sessions (ABI 1.8 remote chain, Intel Arc verified) / CPU/OpenVINO/CUDA 选择 API；CUDA 会话与 OpenVINO GPU 会话（ABI 1.8 remote 链，Intel Arc 已验）的 GPU 帧直传 | OV remote 路径限定：classify center crop / 单帧尺寸流 / 双输入亲和档案显式拒绝；已验范围与回退矩阵以当版验证记录为准 / OV remote limits: classify center-crop, single-frame-size streams and dual-input affinity archives explicitly rejected; verified scope and fallback matrix follow the release validation record |
| Linux aarch64 CUDA inference / Linux aarch64 CUDA 推理 | Development complete; first device verification executed 2026-12-08 on Jetson Orin Nano (L4T R36.4.7): CUDA device probe, strict-CUDA session placed on CUDA (`actual_backend=2`), CPU-package masking reported as `vision.backendStrictUnavailable`, capability bits stay unset with driver present, GPU-frame input and cascade entries return not-supported, ORT GPU wheel hash recomputed on host and device matches the registered value; ORT GPU runtime is integrator-supplied (source registered in third-party materials), device system libraries (CUDA 12.6 family + cuDNN 9) required / 开发完成；设备验证第一批已执行（2026-12-08，Jetson Orin Nano，L4T R36.4.7）：CUDA 设备探测、严格 CUDA 定向会话实际落 CUDA（`actual_backend=2`）、CPU 包遮蔽按 `vision.backendStrictUnavailable` 上报不静默回落、有驱动时两个 GPU 能力位不置位、GPU 帧输入与级联入口返回不支持、GPU 运行库 wheel 哈希主机与设备两侧复算与登记值一致；ORT GPU 运行库接入方自备（来源见第三方材料登记），须设备系统库（CUDA 12.6 家族＋cuDNN 9） | Open items: cuDNN-mismatch arm not reproduced (no incompatible part injectable), Orin NX (R36.4.3) not run, MET-2 timing/accuracy comparison not measured, Android untested / 未验与观察：cuDNN 错配臂未复现（无错配件可注入）、Orin NX（R36.4.3）未跑、MET-2 时延与正确性对照未测、安卓仍未测 |
| Shared frames / 共享帧 | Optional, trusted local processes / 可信本机进程可选能力 | No cross-machine bus, hostile-tenant isolation or universal zero-copy guarantee / 非跨机总线、租户隔离或全链路零拷贝保证 |
| Browser playback / 浏览器 | Host supplies transport/player / 宿主提供传输与播放器 | Native packets do not make a complete browser player / 原生包不等于播放器 |
| Business / 业务 | Host owns rules, alarms, PLC, persistence and UI | Not SDK capabilities / 不属于 SDK |

## Versions / 版本

运行库兼容矩阵以本文件为唯一口径，代码内版本常量注释须指向本矩阵；`RELEASE_STATUS.md` 每版登记已验运行库版本。

The runtime compatibility matrix in this document is authoritative; code comments on version constants must point here, and `RELEASE_STATUS.md` records the runtime versions verified for each release.

The v0.10.0 release uses C ABI 2.2 (`AM_ABI_VERSION` 131074): minor 2.2 adds the managed RTSP authentication guard as a compatible addition — `auth_guard` opt-in, default off (see [MIGRATION](MIGRATION.md)). The previous published release v0.9.0 uses C ABI 2.1 (`AM_ABI_VERSION` 131073): the major step to 2.0 removes encrypted camera input — headers, bindings and both DLLs must be replaced together (see [MIGRATION](MIGRATION.md)) — and minor 2.1 adds the RKNN backend contract as a compatible addition (`AM_BACKEND_RKNN=5`, sixth backend-matrix row, optional `npu` probe member; engine implementation in progress). The earlier published release v0.8.7 uses C ABI 1.9 (compatible additions since 1.8: device-resident outputs and the GPU frame encode input, both opt-in — callers not using them behave as on 1.8). Match DLLs, headers and bindings to the release, then query runtime capabilities. Before SDK 1.0, language wrapper APIs may evolve; the Rust API is not a compatibility contract. / v0.10.0 发布版使用 C ABI 2.2（`AM_ABI_VERSION` 131074）：次版本 2.2 兼容新增受管 RTSP 认证防锁号——`auth_guard` 选择加入、默认关闭（见 [MIGRATION](MIGRATION.md)）。前一已发布版 v0.9.0 使用 C ABI 2.1（`AM_ABI_VERSION` 131073）：主版本步进至 2.0 移除相机加密接入——头文件、绑定与两个 DLL 须同批更换（见 [MIGRATION](MIGRATION.md)）——次版本 2.1 兼容新增 RKNN 后端合同（`AM_BACKEND_RKNN=5`、后端矩阵第六行、硬件报告可选 `npu` 成员；引擎实现进行中）。更早已发布版 v0.8.7 使用 C ABI 1.9（自 1.8 起为兼容新增：设备驻留输出与 GPU 帧编码输入，均显式选择——不使用的行为与 1.8 一致）。按发布版本匹配 DLL、头文件及绑定，再查询运行时能力。SDK 1.0 前语言封装接口可能演进；Rust 接口不是兼容合同。

v0.9.0 (published 2026-12-08) uses C ABI 2.1. The v0.10.0 release (published 2026-12-09) adds the managed RTSP authentication guard as a C ABI 2.2 compatible addition: `auth_guard` opt-in (default off — zero behavior change unless enabled; STRICT terminal state reported via `AM_EVENT_AUTH_REJECTED`), valid only for RTSP stream sources; the three-platform gate list (Windows x64, the Linux x86_64 container and the Linux ARM64 device) passed on the verified commit (readings in [RELEASE_STATUS](RELEASE_STATUS.md)). / v0.9.0（2026-12-08 发布）使用 C ABI 2.1。v0.10.0（2026-12-09 发布）新增受管 RTSP 认证守卫（C ABI 2.2 兼容新增）：`auth_guard` 选择加入（默认关闭——不启用行为零变化；STRICT 终态经 `AM_EVENT_AUTH_REJECTED` 判别），只对 RTSP 流源有效；三平台门清单（Windows x64、Linux x86_64 容器、Linux ARM64 真机）已在受验提交上通过（读数见 [RELEASE_STATUS](RELEASE_STATUS.md)）。

## Resource and safety limits / 资源及安全边界

Finite local tests do not establish universal FPS, camera counts, lossless queues, end-to-end latency or 24×7 reliability. Configure budgets, observe diagnostics and validate your workload. Model confidence does not certify absence of danger; safety-rated stopping needs an independently designed safety system.

有限测试不保证通用 FPS、路数、无损队列、端到端延迟或 7×24 稳定性。设置预算、观测诊断并按负载验收。模型置信度不证明无危险，安全级停机须独立安全系统。

- On ARM64 Linux devices with offline CPU cores (`present` > `online` under `/sys/devices/system/cpu/`, common on Jetson low-power modes), the bundled ONNX Runtime CPU runtime 1.24.1 aborts during library load, before the SDK can return an error. Set the device to a power mode that keeps all cores online, or provide a runtime of 1.27.0 or newer via the runtime directory. Process-level affinity limits (`taskset`) and `OMP_NUM_THREADS` do not prevent the abort. Builds without hardened libstdc++ assertions (e.g. custom or GPU builds) may silently corrupt memory under the same topology instead of aborting.

- 在存在离线 CPU 核的 ARM64 Linux 设备上（`/sys/devices/system/cpu/` 下 `present` > `online`，Jetson 低功耗模式常见），随包的 ONNX Runtime CPU 运行库 1.24.1 会在库装载期中止，早于 SDK 能返回错误之前。请将设备切换到保持全部核在线的功耗模式，或通过运行库目录提供 1.27.0 及以上的运行库。进程级亲和限制（`taskset`）与 `OMP_NUM_THREADS` 均不能阻止中止；未启用 libstdc++ 硬化断言的构建（自建或 GPU 构建等）在同类拓扑下可能表现为静默内存越界写而非中止。

This is a capability statement, not an additional license restriction. / 本文为能力说明，不增加许可限制。

The opt-in GPU NV12 cascade (ABI 1.5) shipped in v0.7.1. See [the integration guide](../sdk/INTEGRATION.md#gpu-nv12-级联--gpu-nv12-cascade).
