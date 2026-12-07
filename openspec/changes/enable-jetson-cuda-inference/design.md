# enable-jetson-cuda-inference 设计

门禁等级：L2（无 ABI 变更，动平台行为与探测；无数据库迁移）。要件：关键路径单测、真实装配集成验证（设备实测）、代码取证（真实退出码）。接缝与外部事实的结论已并入正文；调研记录见议题 #42 评论。行号锚点为 2026-12-07 主干快照，实施时以函数名为准复核。

## 硬件探测补 Linux aarch64

显式硬件探测的遍历目前只实现 Windows x64（`crates/vision/src/sdk/runtime/devices.rs` 的 `probe`，约 40–71 行；非 Windows 返回 UnsupportedPlatform），导致 CUDA 矩阵行 hw 判定在 Linux 恒 false（`runtime.rs` hw 臂，约 240 行），违反「查询与实际支持一致」合同。本 change 为 `devices::probe` 补 Linux aarch64 实现：装载 `libcuda.so.1`（仓内 `cuda_sys.rs:70-74` 已含 libcudart/libcuda 的 aarch64 候选名可参照），用 cuInit/cuDeviceGetCount 等既有符号解析路径枚举设备，填既有 `framebraid.inference-devices/1` schema 的现有字段（`devices.rs` 报告结构，约 25–38 行），报告 schema 不变。文件级探测的 aarch64 分支已有（`backend.rs` 的 `probe_gpu`，215 行起；aarch64 臂约 252–274 行），作为装载前的快速判据保留。

## cuda_available 的 Linux 判据

`cuda_available`（`backend.rs` 的 `cuda_available`，186 行起）Linux 判据定为三条同时满足：`libcuda.so.1` 在场（文件级）、GPU 包提供器在场（随核心库同目录检查，仿 `openvino_available` 样板，`backend.rs` 149 行起）、`libcudnn.so.9` 可发现（soname 大版本，JetPack 6.2 提供 cuDNN 9.3）——cuDNN 的判定域按裁决：系统装载器解析域（ldconfig 可见／`dlopen` 按 soname 命中）为准，运行库同目录为补充（与 CUDA 依赖不预载、按系统库解析的口径一致）。任一不满足时该后端按不可用处理，错误给人话（沿用既有 `vision.*` 键，不够再兼容新增）。

## 运行库取得与登记

登记 jetson-ai-lab `jp6/cu126` 索引的 ORT GPU aarch64 wheel（`onnxruntime_gpu-1.24.0-cp310-cp310-linux_aarch64.whl`，SHA-256 钉住）为 JetPack 6.2 家族的匹配来源（官方 PyPI GPU wheel 为 CUDA ≥12.8 基线，不满足 12.6 设备）。SDK 包**不随包再分发**该 wheel 与任何 NVIDIA 依赖——依赖库（cuDNN/cuBLAS/TensorRT）不捆绑、用设备系统库（JetPack 系统级提供），不触发 NVIDIA 再分发条款（捆绑条款因此不适用）。CPU 线与 GPU 线同在 ORT 1.24 API 线：CPU 线现用 1.24.1（`sdk/third-party/materials-lock.json`），GPU 线取 1.24.0（jetson-ai-lab 索引现有版本）；补丁号差异（1.24.1 对 1.24.0）对每进程单 ORT 合同与 API 兼容面的影响列设备验证时核对项，不在方案层预设结论。CUDA 依赖预载族 `preload_cuda_dependencies` 维持 Windows 专属（`crates/vision/src/lib.rs` 非 Windows 为空函数，约 194–195 行）——Jetson 依赖动态链接器按 soname 解析系统库，不新增 .so 预载族（按系统库口径裁定）。

## 失败模式映射

Jetson 上的头号失败模式是「取错件」：CPU 包遮蔽（providers 只剩 CPU）、官方 wheel 在 CUDA 12.6 设备崩溃（malloc corruption）、cuDNN 大版本不兼容。装载自检 SHALL 断言 CUDA EP 在提供器列表内（不能只看初始化成功）；自检失败映射到人话错误——沿用既有 `vision.*` 键，不够再兼容新增（错误键在实施时按既有命名风格定，不新增枚举值）。

## 能力位与设备选择器

能力位值域不变，但置位逻辑加平台门：GPU 帧直传与 GPU 级联两个能力位按裁决在源头按平台静态限定——平台门加在互操作管线的环境探测函数 `GpuPipeline::available()`（`crates/vision/src/gpu/pipeline.rs` 约 86–89 行）：非 Windows 恒为不可用。该函数全仓共三处消费，逐一列名：能力位组装（`crates/vision-ffi/src/lib.rs:74-79`，`amv_query_capability`——`available()` 为真则置 GPU 两能力位，否则看 OpenVINO remote、再否则 0）、级联入口检查（`crates/vision-ffi/src/inference/cascade.rs:163`）、GPU 帧输入路径（`crates/vision-ffi/src/inference/input.rs:475`）——门加在 `available()` 本身三处才一致，只改能力位组装处则级联与 GPU 帧输入两个入口仍会放行。不得依赖「Jetson 无 D3D11 自然不置位」的推断——`available()` 现只查 cudart 与驱动可载、不查 D3D11 互操作（经当前主干代码核实），Jetson 上按现逻辑会误置位。「设备驻留输出」是请求参数开关、不是能力位；`cuda_sys` 已支持 libcudart.so（Jetson 上 `run_gpu_resident` 的 CUDA 侧读出技术上可行，一期不承诺、不写入文档承诺面）。设备选择器（§3.5b）按 CUDA 设备名匹配在 Linux 可用（选择器匹配域为 CUDA/DXGI 设备名，CUDA 名平台通用）。

## 一期不做

CUDA Graph（多线程 Run 约束与首 Run 延迟）、零拷贝帧输入（Jetson 侧 V4L2→CUDA 链路无一手文档）、硬解。硬解作为二期可行性专题单独立项：Jetson 走 V4L2/NVDEC（`/dev/nvhost-nvdec`，apt ffmpeg 的 nvv4l2dec），与现有 D3D11 语义的帧合同不同；先实测软解 CPU 占用对比硬解拷出再决定做不做。

## 验证设计

前置条件：验证设备现被占用、原验证基线已失效——占用协调在实施进入验证环节前办理，不阻塞前期开发；实测前先重建设备基线。开工步骤：依赖复核先行——`ldd`/`ldconfig -p` 确认 `libcuda.so.1` 与 `libcudnn.so.9` 在系统装载域可见并记录版本，cuDNN 在场与版本核对是判据前置。协议：固定 nvpmodel 模式并记录（计划取 MAXN_SUPER）、`jetson_clocks` 固定时钟；同一模型 CPU EP 对 CUDA EP 的时延对照与正确性容差（结构化结果对照）；MET-2 目标卡（`docs/PERFORMANCE_ACCEPTANCE.md`）：主目标＝同一 ONNX 模型在 CUDA EP 的有效交付与墙钟时延相对 CPU EP 的改善测量，保护指标＝CPU 线既有结果、身份、返回码、所有权零变化；不能测到可重复收益时只登记实际差异。

## 合同变更清单

性质：无 ABI 变更。`AM_ABI_VERSION`（现值 131072）不变；无新导出、无枚举变化、无结构布局变化、能力位不变。改动全部在文档与登记层。逐条：

| # | 合同/文档位置 | 改动性质 | 内容 |
|---|---|---|---|
| 1 | `docs/design/dual-dll-abi.md` 第 143 行一带（device_probe 字段约束段；`framebraid.inference-devices/1` 只是代码与 JSON 输出里的内嵌子报告名，合同正文以 `framebraid.inference-hardware/1` 的 device_probe 子段承载） | 文档层语义补充 | 补 Linux aarch64 说明：探测在 Linux aarch64 可用（装载 `libcuda.so.1` 枚举设备），字段与 Windows 同义；探测不可用时如实报告的口径写明。schema 本身不变。 |
| 2 | `docs/design/dual-dll-abi.md` §3.1 后端矩阵段（第 677–699 行区） | 文档层语义补充 | CUDA 行（backend=2）的平台注记补 Linux aarch64：`hw_detected` 依赖显式探测（本 change 补齐）、`deps_present` 按 GPU 包提供器与系统库判据（libcuda.so.1＋libcudnn.so.9）；`provider_loadable`/`verified` 本进程真实观察语义不变。 |
| 3 | `docs/SUPPORT.md` 支持矩阵（第 27/35 行区） | 文档（L0） | 新增 Linux aarch64（Jetson）CUDA 推理行——状态实测后填（验证批次产出）。 |
| 4 | `sdk/third-party/` 运行库材料登记 | 文档/登记 | ORT GPU aarch64（jetson-ai-lab jp6/cu126 索引，1.24.0，SHA-256 钉住）来源与「不随包再分发、依赖设备系统库」口径登记；NVIDIA 再分发条款未触发的判断依据一并登记。 |
| 5 | `sdk/INTEGRATION.md` | 文档（L0） | Linux aarch64 CUDA 推理接入说明：运行库自备（来源指向材料登记）、系统库要求（CUDA 12.6 家族＋cuDNN 9）、失败时的人话错误清单。 |
| 6 | `CHANGELOG.md` Unreleased ＋ `docs/RELEASE_STATUS.md` | 文档 | 兼容新增条目（无 ABI 变更）与验证状态登记（三平台实测/未测如实）。 |
| 7 | 验证记录（`docs/verification/` 新文件） | 登记 | 设备实测读数：探测、判据、失败模式、CPU/CUDA 对照（MET-2）。 |

核对清单（AGENTS.md 必核项）：CHANGELOG、双语 README、`sdk/INTEGRATION.md`、示例、`docs/SUPPORT.md`、`docs/RELEASE_STATUS.md`——逐项核对，不适用项写明原因。
