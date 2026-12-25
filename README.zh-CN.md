# FrameBraid SDK

[v0.13.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.13.0) · 2026-12-25 · [Verification / 验证](docs/RELEASE_STATUS.md) · C ABI 2.3 · [Release notes / 发布说明](sdk/RELEASE-NOTES.md).

v0.12.0 C# 支持 `ContinuousJpeg` 拉取连续快照、`SubmitEncodedBatch` 提交 JPEG/PNG 批次，以及双库 `GetStats()` 和 `GetLimits()`。见[示例](sdk/examples/README.md)。

v0.12.0 C# 绑定支持在初始化前调用 `SdkVersion.Camera()` 和 `SdkVersion.Vision()`，见[接入说明](sdk/INTEGRATION.md)。v0.11.0 包内的绑定尚无这两个方法。

开发版已接通 RK3588 原生推理。Android arm64 的 `libam_vision.so` 已验证 FP16、INT8 合成模型，Linux ARM64 仅通过 RKNN 替身测试，Linux RK3588 实机待验。Windows DLL 不支持 RKNN。运行库待授权，未随包。[验证记录](docs/verification/rknn-20261218.md)。

![FrameBraid SDK — Media SDK 与 Vision SDK](assets/brand/framebraid-banner.webp)

[English](README.md) · [文档入口](docs/README.md) · [快速接入](docs/GETTING_STARTED.zh-CN.md) · [后续路线图](docs/ROADMAP.md)

[![CI](https://github.com/xiaoyanse/framebraid/actions/workflows/ci.yml/badge.svg)](https://github.com/xiaoyanse/framebraid/actions/workflows/ci.yml) [![Release](https://img.shields.io/github/v/release/xiaoyanse/framebraid)](https://github.com/xiaoyanse/framebraid/releases) [![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)

**可复用的相机接入、视频处理与 ONNX 推理基础组件。**

FrameBraid 以两个 DLL 交付，通过 C ABI 供 C、C++、C#、Python 接入；仓库内的 Rust 源码公开仅供参考。一个仓库管理两个组件：

| 组件 | 用途 |
| --- | --- |
| **FrameBraid Media SDK** | ISAPI 图像、RTSP 编码流、解码帧、独立解码及像素转换 |
| **FrameBraid Vision SDK** | ONNX 执行、有界异步处理、原始张量、模型档案后处理、推理池多 Model 编排及设备定向（适配器子串选择器） |

**上版记录：v0.10.0 已发布（2026-12-09；https://github.com/xiaoyanse/framebraid/releases/tag/v0.10.0）。**[发布页](https://github.com/xiaoyanse/framebraid/releases)。v0.10.0 为 **C ABI 2.2**（`AM_ABI_VERSION` 131074）：次版本 2.1→2.2 兼容新增受管 RTSP 认证防锁号（`auth_guard` 选择加入、默认关闭——STRICT 终态锁存与 `AM_EVENT_AUTH_REJECTED` 事件；按旧结构大小声明的调用方零改动），另含既有凭据竞态修复与两项不涉 C ABI 的 Rust 便利层新增（结构化打开错误、订阅句柄带类型终态读取）——见[发布说明](sdk/RELEASE-NOTES.md)。前一已发布版 v0.9.0（2026-12-08 发布，https://github.com/xiaoyanse/framebraid/releases/tag/v0.9.0）为 **C ABI 2.1**（`AM_ABI_VERSION` 131073）：主版本步进 1.9→2.0 移除相机加密接入（`rtsps://` 流、HTTPS MJPEG、ISAPI HTTPS——入口被拒，见[迁移指南](docs/MIGRATION.md)），次版本 2.1 兼容新增 RKNN 后端合同（`AM_BACKEND_RKNN=5`、后端矩阵第六行、硬件报告可选 `npu` 成员——引擎实现进行中、设备未实测）；本版发布 Windows x64、Linux x86_64 与 Linux ARM64 二进制（安卓不随本版），Windows 宿主须装 Microsoft Visual C++ 2015–2022 运行库 x64——见[发布说明](sdk/RELEASE-NOTES.md)。前一已发布版 v0.8.7 为 **C ABI 1.9**（兼容新增：**1.9 设备驻留输出（含声明式交付筛选）与 GPU 帧编码输入 `amc_frame_encode_gpu`**——均显式选择，不使用的行为与 1.8 完全一致，见[迁移指南](docs/MIGRATION.md)；1.9 接口由仅源码版的 v0.8.4 声明，v0.8.6 是首个带 Windows 二进制的 1.9 发布版；1.4 推理池编排 API——一次调用加载 k 个分片 Model 并预建 lane→shard 映射，8 路 GPU 直传双分片实测 194.8 items/s≈8×25fps 需求的 97%；1.5 显式选择的 GPU NV12 级联输入——源帧一次搬运、ROI 批 4 可选、会话级 CUDA FP32 对拍选项，默认逐 ROI；**1.6 设备定向选择器**——按适配器描述子串定向推理与硬解到指定 GPU（Intel 核显 DirectML 端到端已验：4 路 D3D11VA 硬解+4 路 DML 推理并发 10 分钟窗口稳定），不传该字段行为与之前完全一致；1.7 RTMP 推流状态导出 `amc_stream_get_status`——RTMP 会话只读快照（连接/重连计数/推送字节/退避档/最近失败），首个回环真机服务端门（MediaMTX）验证通过；**1.8 OpenVINO GPU 会话的 GPU 帧直传**（OV remote 链）——Intel Arc 实测（身份零漂移、对拍 CPU 像素臂、回退矩阵、双口径性能量化），三条路径限定（classify center crop/单帧尺寸流/双输入亲和档案）在 OV remote 路径显式拒绝——部署前提为 OV 运行库含 GPU 插件）。v0.8.6 另修复 `amc_frame_encode` 误拒紧密/宽对齐 NV12 视图（v0.3.0 起的误报 `invalidArgument`），带上 Rust `am-vision` crate 的执行池丢唤醒修复（基于 v0.8.3 的维护版 v0.8.5 交付的是同一修复，该版不含 0.8.4 改动），并是首个 DLL 带 Windows 文件属性的发布版。v0.8.7 为 Windows 修复版：修复从未执行的卸载钩子（同一进程里反复装载、卸载两个库的宿主每轮泄漏）、让 FFmpeg 运行库组件的依赖从运行库目录解析（不再要求改 PATH；需 Windows 8 / Server 2012 及以上）、文件源读回不再丢首包——C ABI、导出与布局不变；本版只发布 Windows x64 二进制，见[发布说明](sdk/RELEASE-NOTES.md)与[验证记录](docs/verification/sdk-v087-release-20261203.md)。v0.8.3 另含 vision CUDA 依赖预载（内部稳健化——GPU 推理入口不再依赖 DLL 搜索序）与五档案冻结参考输出及消费方对照器（`scripts/sdk/reference-check.py`）。v0.7.2 质量批：池退出挂死根治（严格对拍失败模式 0xC0000409 一并消除）、多会话冷启动已验证、相机门 harness 重建（20 门全绿）。另含攒批注册表 TOCTOU 竞态修复与 Python/C# 推理池封装。已验证范围为 **Windows x64 CPU 与硬解探测**——GPU 数字为发布机研究测量（RTX 5060、CUDA ORT），见[接入指南](sdk/INTEGRATION.md)；编码、存档写与推流三个入口在 Linux 与安卓为代码已放开（各平台验证状态见[交付状态](docs/RELEASE_STATUS.md)）；macOS/iOS 二进制及正式 GPU 推理验收另行推进。前版 v0.9.0（2026-12-08 发布）为 C ABI **2.1**；v0.10.0 新增 C ABI **2.2** 兼容新增——受管 RTSP 认证守卫（`auth_guard` 选择加入、默认关闭，不启用行为零变化），验证状态见[交付状态](docs/RELEASE_STATUS.md)；1.9→2.0 加密接入移除与 2.1→2.2 守卫采用的迁移见[迁移指南](docs/MIGRATION.md)。


## 分发包形态

交付物与受支持的使用方式是 DLL 包，源码公开仅供参考（2026-12-02 定位）：

- **Release 资产——交付形态。** 已发布 tag 的 GitHub Release 携带裸 DLL、Windows x64 SDK zip、源码包、`SHA256SUMS.txt` 与 `build-record.json`——见[发布页](https://github.com/xiaoyanse/framebraid/releases)与[预编译包指南](docs/USE_PREBUILT.md)。DLL、头文件与绑定取同一发布版。自 v0.9.0 起，发布页同时携带 Linux x86_64 与 Linux ARM64 的 SDK 归档（`tar.gz`，包内 `sdk/` 目录与 Windows 包同构）及分档运行库档包——FFmpeg 解码档、FFmpeg 编码档与 ONNX Runtime CPU 档；能力边界见[支持边界](docs/SUPPORT.md)。
- **源码——仅供参考。** 仓库与各发布版的源码包 `FrameBraid-SDK-source-<ver>.zip`（对应 tag 提交的 git archive）公开供参考、供自行维护的副本取用。不建议把 crate 直接当 Cargo 依赖使用——这种用法没有兼容承诺，也不在支持范围内；需要源码的团队把所用发布版复制进自己仓库、自行维护该副本。构建方法见[源码构建](#源码构建)。
- **registry——规划中未启用。** B 案 token 保护静态托管已预授、挂触发条件（第二消费方/跨机 CI），见[路线图](docs/ROADMAP.md) 2026-11-15 条目。

## 目录

- [分发包形态](#分发包形态)
- [适用场景](#适用场景)
- [Media SDK](#media-sdk)
- [Vision SDK](#vision-sdk)
- [实测亮点](#实测亮点)
- [源码构建](#源码构建)
- [语言接入](#语言接入)
- [所有权、并发与故障](#所有权并发与故障)
- [验证与边界](#验证与边界)
- [测试观察](#测试观察)
- [贡献与反馈](#贡献与反馈)
- [许可](#许可)

## 实测亮点

以下数据均来自发布机可复现实测（Windows 11 x64、Intel Arc 140T + RTX 5060、CPU 版 ONNX Runtime），范围与原始记录见[交付状态](docs/RELEASE_STATUS.md)。

| 领域 | 实测结果 |
| --- | --- |
| Rust 回归 | 528 项测试通过；clippy/fmt 零告警；指纹闸门 291 文件 |
| ROI 级联（下游实测） | 小目标全图直检 0.167→ROI 放大 0.461、检出框 7→15（靠区域放大而非整图提分辨率） |
| 开放词汇端到端 | 绑定→自动注入→组内合并→命中明细→换词全断言过（真实 ORT 合成双模型） |
| FILE seek（真机 FFmpeg） | 三档 seek/EOF 复活/循环重放/EXACT 过滤集成全绿 |
| 硬解矩阵 | H.264/H.265 360p～4K（含 Main10）全部 D3D11VA 实测通过并含软件对照 |
| 关键帧重同步 | 丢弃 GOP 前缀后在下一个 IDR 精确恢复，双策略一致 |
| RTSP 故障处理 | 断流恢复、在途关闭、有界排空 4/4 用例通过 |
| NV12 转换（1080p） | 8.8 → 6.8 ms/帧（−23%），输出逐位一致（穷举对拍） |
| 采样节拍 | 30 fps 输入有效交付 ≈ 29.5 fps（节拍修复前约 16） |
| 张量直写 | 640×640 前处理每次省 4.9 MB 临时分配 |
| 共享帧池 | 借用 P50 ≈ 22 µs、归还 ≈ 25 µs、发布 ≈ 1 ms（1080p） |
| 显式复制（1080p） | C# P50 ≈ 1 ms；Python ≈ 2.5～3.8 ms |
| 自适应攒批 | 真实 ORT 六场景通过；默认关闭 |
| 推理池（8 路 GPU 直传，研究测量） | 194.8 items/s≈8×25fps 需求的 97%，零拒绝（双分片、批 4、RTX 5060+CUDA ORT） |
| 包级验证 | 四语言示例从干净解压包真实运行通过 |

负结论同样如实保留：CPU RGBA 回读交付合同下，硬解在本机 GPU 上未降低进程 CPU 时间（1/2/4 路一致）——选型前请查阅[交付状态](docs/RELEASE_STATUS.md)。

## 适用场景

- 为桌面应用或既有 Python 服务增加相机接入。
- 单次或连续 ISAPI 抓图。
- 接收 RTSP 包/帧，或解码已由其他系统获取的 H.264/H.265 数据。
- 通过一套原生接口跨语言运行兼容的 ONNX 模型。
- 组合采集与推理，可在可信本地进程间共享帧。

设备配置、凭据存储、业务规则、持久化、报警与 UI 由宿主负责。本 SDK 不是完整的监控产品、浏览器播放器、视频编辑器或安全认证控制系统。

## Media SDK

- RTSP H.264/H.265/MJPEG 接入；编码包与解码帧订阅。
- 本地 FILE 源（v0.5.0）：MP4 H.264/H.265 播放，EOF 与队列排空；**seek（关键帧前/后与 EXACT 三档）、时长、倍速与循环**——EOF 终态下 seek 可复活回放。
- 独立 H.264/H.265 解码，输入须为**完整 Annex B 访问单元**；任意网络分片不是完整帧输入。
- ISAPI HTTP Digest 抓图与有界连续采集；实际节拍取决于相机与网络。
- **单帧 JPEG/PNG 导出**（v0.6.0）：`amc_frame_encode` 把宿主持有的任意像素视图编码为取证字节——无状态单次调用、全格式、容量不足报所需大小。
- 拉取/回调接口、有界队列、元数据、缩放、像素转换与重连控制。
- 显式硬件解码探测与自动后端选择（D3D11VA 优先、映射可用时 DXVA2、有界 CPU 回退）；每 Context 工作线程额度与活槽/峰值统计。硬件回读不保证比 CPU 更快，以实测合同为准。
- Rust 高级 RTSP 入口 `Reader::open_with_budget`/`read_packet_with_budget` 可在 SDK 配置/包转换分配前预留工作区；`am_camera::media::codec::visit_access_units` 无需分配 NAL 列表即可检视 Annex B NAL 单元（仅在整体成功后提交调用方状态）。
- 显式端点流探测。Rust `CameraEndpoint` 生成免凭据 ISAPI/主/子流地址；该辅助不是独立的 C ABI 设备管理接口。
- 显式运行库目录与调用方注入凭据；不持久化凭据。

请核对运行时能力与合同。H.265 解码能力不代表浏览器可播 H.265。

## Vision SDK

- ONNX Runtime 集成、图像预处理与结构化结果。
- 五类**受约束模型档案**：Pose、Detect、Classify、Segment、OBB。
- **开放词汇绑定**（v0.5.0）：`amv_vocab_bind` 把文本塔嵌入表绑定到双输入检测模型；运行期换词表原子生效，图像入口自动注入缓存嵌入，逐框命中明细（条目/提示词索引）支持业务过滤。tokenizer 配对归调用方。
- **ROI 级联推理**（v0.6.0）：`amv_infer_cascade_sync/async` 一次调用完成全图一级检测→ROI 生成（静态+动态规则）→逐 ROI 裁剪放大→二级检测→坐标回映。两级模型独立句柄；单 ROI 失败跳过不废整批；`skipped_count` 可观测；vocab 模型可作二级。
- **跨帧目标跟踪**（v0.6.0）：`amv_tracker_*`——与推理解耦的 SORT 级关联；确定性匹配、ID 单调不复用、确认/TTL 语义、输出透传不平滑。任意来源框可喂（检测结果、级联二级框、外部检测器）。
- 支持 dtype/shape 合同内自定义模型的原始命名张量输入/输出。
- 同步、异步与批量接口，状态、通知、确认与释放。
- **自适应攒批**（v0.2.0）：显式启用、有界、默认关闭；将动态批量轴模型 AUTO 语义下兼容项聚合为单次物理批次。固定批量轴模型明确拒绝，不填伪样本。图像项（含 GPU 帧直传入口——其预处理按 §3.3a 在提交调用内同步完成）与张量项同等参与；CPU 图像与 GPU 帧分窗攒批（组装域不同），GPU 组装在设备侧完成（零 CPU 回读）。
- CPU/OpenVINO/CUDA 选择：显式设备探测、允许列表、strict/fallback 策略与分层执行诊断。CPU 已在本仓验证；其他后端需另配依赖并验收。
- 跨语言安全像素输入：Python `owner.pixels().infer(...)` / C# `owner.Pixels().Submit(...)` 提交期间保持拥有者存活并加锁；异步输入默认复制，显式保留除外。
- Python/C# 模型通知缓冲有界（256 条、满时丢最旧）；丢弃后凭请求 ID 仍可查询结果。
- 可选共享帧，构建期编入并显式初始化启用。
- **设备驻留输出**（ABI 1.9 预览候选；默认关闭）：`device_resident_outputs` 显式启用后输出驻留设备内存，经不透明 token 逐张量两段式读出（`amv_result_device_readout`）、声明式设备筛选与独立设备显存账本支撑；0 保持全量读回路径不变（合同 §3.6a）。

本 SDK 不支持任意 YOLO 版本/导出。请对照[模型档案目录](crates/vision/resources/profiles.json)。模型权重及其许可另行获取。

## 源码构建

下载的 Windows 包即交付形态，直接按[预编译包指南](docs/USE_PREBUILT.md)使用，无需编译。源码构建面向阅读参考源码的开发者和自行维护副本的团队；自行构建的副本由构建方自行维护。

Windows x64：Rust 1.90+、x64 MSVC 构建工具与 Windows SDK（其自带的资源编译器 `rc.exe` 用于嵌入 DLL 文件属性）；首次构建拉取锁定的 Cargo 依赖。Node.js/Python 仅用于维护工具或 Python 示例，预编译 DLL 加载不需要。

在仓库根目录执行，构建输出保持在检出目录外：

```powershell
$env:CARGO_TARGET_DIR = (Join-Path $PWD '.local/build/current')
cargo build --workspace --locked
cargo build --release --locked -p am-camera-ffi -p am-vision-ffi --features am-camera-ffi/shared-frames,am-vision-ffi/shared-frames
```

Release 命令在 `.local/build/current/release` 输出 `am_camera.dll`、`am_vision.dll` 及导入库。两个 DLL 带 Windows 文件属性——文件版本与产品版本取自包版本，描述、产品名称与版权（取自 `NOTICE`）——仅供人工识别安装的是哪一版；兼容性判断仍走版本接口。v0.8.5 及更早发布版的 DLL 没有文件属性。历史文件名、`amc_*`/`amv_*` 符号与 crate 名保持兼容；不依赖原宿主应用。

FFmpeg 与 ONNX Runtime 动态加载；初始化时传入兼容的绝对运行库目录。构建成功不代表运行库可用。真实图像调用与依赖排障见[快速接入](docs/GETTING_STARTED.zh-CN.md)。

## 语言接入

| 语言 | 入口 |
| --- | --- |
| Rust | 非受支持的入口：crate 未发布，直接以源码为依赖没有兼容承诺、不在支持范围内（见[支持边界](docs/SUPPORT.md)） |
| C / C++ | [Media 头文件](sdk/include/am_camera.h)、[Vision 头文件](sdk/include/am_vision.h)、[示例](sdk/examples/README.md) |
| C# | [绑定](sdk/bindings/csharp)、SafeHandle 辅助与示例 |
| Python | [绑定](sdk/bindings/python)、标准库 `ctypes` 与上下文管理器 |

仓库 [`examples/`](examples/) 下的 Rust 专属硬件/性能示例直接使用源码，属给源码读者的参考材料；四语言接入示例在 [`sdk/examples/`](sdk/examples/)。

同一进程选择静态 Rust 消费或 DLL 消费之一，不混用两个运行域。Java 封装、macOS/iOS 二进制与 GPU 推理验收不在首发 Windows 承诺内；Linux 与安卓为代码已放开，见[接入说明](sdk/INTEGRATION.md)与[交付状态](docs/RELEASE_STATUS.md)。

## 所有权、并发与故障

- SDK 分配经所属 SDK 释放，不用调用方 `free`/`delete`。
- 请求确认释放缓存责任，不释放已获取的结果句柄。
- 异步请求按各自 ID 查询：成功为 `AM_FAULT_NONE`，失败快照携带既有故障映射并保持不可变直至该请求过期；后续请求不会覆盖或继承其他请求的故障。
- 回调保持简短、保留包装引用、遵守重入限制。
- 队列/预算有界：处理拒绝、背压、过期帧与重连代次。不承诺无限 FPS、无限相机或无损交付。
- 关联视频与结果时保持帧身份/时间戳。展示用的预测不是新推理结果。
- 关闭 Context/卸载 SDK DLL 前排空子对象、回调与在途工作。底层 FFmpeg/ORT 可能常驻进程。

见[接入说明](sdk/INTEGRATION.md)与[ABI 合同](docs/design/dual-dll-abi.md)。

## 验证与边界

v0.6.3 Windows x64 发布通过 **508 项 workspace Rust 测试**（代码与 v0.6.2 一致——纯文档版）、生成器链零漂移与来源指纹边界检查（**285 文件**）。干净包验证覆盖 C/C++17/C#/Python 四语言示例；级联与开放词汇 e2e 门在真实 ORT 上以合成双模型全断言过（坐标回映手算值）；FILE seek 集成在真机 FFmpeg 上全绿。硬解矩阵（H.264/H.265，360p～4K 含 Main10）D3D11VA 实测通过并含软件对照；RTSP 故障矩阵（断流恢复、在途关闭）通过。0.6.1～0.6.2 新增：攒批/图像攒批、真实权重开放词汇与 GPU 管线真机门（FFI 批 e2e、设备侧组装对拍、真实文本塔词汇管线、词汇 GPU/CPU 对拍、m2b-repro 稳定性）。v0.6.3 新增攒批吞吐优先配置指导（`max_wait_ms` 取凑满时间尺度、非整除路数陷阱、`max_wait_ms=0` 逐项语义），并在 621.14 驱动+ORT 1.31/CUDA 13 下复测（8 路 100% 凑满 57.9 items/s；6 路陷阱交替形态复现、吞吐为定形 60%）。v0.6.4 新增多 Model ctx 预算分配（执行错峰槽+份额精估）：CPU 像素通道双 Model 批 3/4 解锁零拒绝（吞吐 56.5/20.1，CPU 通道最优仍批 2=97.7）；**GPU 帧直传双 Model 批 4=194.8 items/s 零拒绝（8 路 200 需求的 97.4% 实质满额，开发机 GPU/ORT 1.31/CUDA 13/驱动 621.14 实测）**，多 Model 分通道编排指导见 INTEGRATION。现场流与长时验收如实登记未验。见[交付状态](docs/RELEASE_STATUS.md)与 [v0.6.4 发布页](https://github.com/xiaoyanse/framebraid/releases/tag/v0.6.4)。

源码检出不含运行库、权重、凭据、业务库与宿主 UI。Windows 包附带匹配的 CPU 运行库及其源码/许可材料。提取清单为历史来源记录，不是持续更新的发布清单；核心文件保持指纹核查。

持续集成之外另有独立集成检查：在 GitHub 托管的 Windows/Ubuntu 检查机上按精确测试名运行既有被忽略用例（首跑 2026-12-25，两台各 59 条通过），触发于指向主干的请求、每晚定时与手动；目前不是合入前必过项，升格条件是连续 5 次每晚定时运行零偶发失败。自 2026-12-26 起，Windows 作业还在检查内按发布口径构建双 DLL，并按入库清单（`scripts/sdk/ci-gates/python-tier1.txt`）运行 47 条 DLL 级 Python 集成脚本。做法与本地等价复现见 `scripts/sdk/ci-gates/README.md`。

自 v0.9.0 起，Linux x86_64 与 Linux ARM64 随版发布二进制，覆盖软解、CPU 推理与 Jetson CUDA 推理（首批设备验证范围，2026-12-08）；Linux 的 GPU 帧输入、GPU NV12 级联入口与硬件解码返回 `sdk.notSupported`（平台门恒否）；安卓二进制不随 v0.9.0 发布。

见[支持边界](docs/SUPPORT.md)、[当前验证状态](docs/RELEASE_STATUS.md)与[发布清单](docs/RELEASE_CHECKLIST.md)。历史计划不替代实际证据。

v0.8.4（ABI 1.9 预览候选，2026-11-21 发布、仅源码版）：设备驻留输出实现与 GPU 帧编码导出已过 G.2 双径向后兼容实证门（2026-11-21）与全量工作区门禁（fmt/clippy/workspace/boundary/freeze/doc-coverage/zero-semantics），三项非阻塞遗留已如实登记。其中 2026-11-21 那轮门禁的 clippy、boundary、doc-coverage 三项事后查明为假绿（退出码经管道取错），已于 2026-12-02 在主干补齐，v0.8.4 标签本身不改写——见[交付状态](docs/RELEASE_STATUS.md) v0.8.4 段④⑤。当前验证状态见[交付状态](docs/RELEASE_STATUS.md)；ABI 1.8→1.9 迁移说明见[迁移指南](docs/MIGRATION.md)。ABI 1.9 的 Windows 二进制自 v0.8.6（2026-12-02）起提供，`amc_frame_encode_gpu` 的实现也在该版。

## 测试观察

![历史 SDK 重载稳定性](assets/benchmarks/reload-stability.png)

| 记录项 | 结果 | 范围 |
| --- | --- | --- |
| FrameBraid Rust 测试 | 384 通过；20 项环境门槛忽略 | v0.2.0 候选，Windows x64 Release |
| DLL/脚本验证组 | 干净包四语言 + 攒批实测链 | v0.2.0 包，CPU 与语言调用 |
| DLL 重载循环 | 30 次；全程 157 进程句柄 | 历史提取前 SDK |
| 预热后进程私有内存净增长 | 25 循环 0.69 MiB | 历史提取前 SDK |
| 队列压力/保留拥有者 | 37 接受、14 拒绝；37 保留/37 释放 | 历史合成 CPU 测试 |

历史数据不代表当前 Release 性能；单次硬件/二进制身份不全。不由此推导 FPS 或推理延迟结论。见[数据、队列图与方法](docs/BENCHMARKS.md)。

当前本机测量请用[可复现性能工具](docs/PERFORMANCE.md)。性能验收按 [MET-2](docs/PERFORMANCE_ACCEPTANCE.md)：CPU 卸载、有效交付、延迟与恢复分目标管理，历史判定见[复核记录](docs/verification/sdk-metrics-review-20261026.md)。

## 贡献与反馈

阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。勿张贴凭据、私有流地址或客户图像。安全反馈按 [SECURITY.md](SECURITY.md) 处理。变更见 [CHANGELOG.md](CHANGELOG.md)。

## 许可

Copyright 2026 [xiaoyanse](https://github.com/xiaoyanse)。

原始 SDK 代码采用 [Apache-2.0](LICENSE)，允许在遵守条款前提下商用与闭源使用。FFmpeg、ONNX Runtime、模型及其他依赖保留各自许可。见 [NOTICE](NOTICE) 与[第三方材料](sdk/third-party/README.md)。FFmpeg 运行库的 LGPL minimal 与 GPL 编码（libx264）构建如何选择、各自分发义务是什么，见[运行库许可选择指引](docs/RUNTIME-LICENSING.md)。

GPU NV12 级联（ABI 1.5，显式可选）已随 v0.7.1 发布，启用方法与验证范围见[接入说明](sdk/INTEGRATION.md#gpu-nv12-级联--gpu-nv12-cascade)。
