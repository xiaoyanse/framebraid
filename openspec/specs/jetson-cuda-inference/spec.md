# jetson-cuda-inference Specification

## Purpose
Jetson 平台的 CUDA 推理与硬解接入：硬件探测、可用性判据与失败映射、匹配 JetPack 6.2 的 ORT GPU 运行库来源登记与实测读数（一期仅 Linux aarch64 的 CUDA 执行提供器）。

## Requirements

### Requirement: Linux aarch64 硬件探测与报告

SDK SHALL 在 Linux aarch64 上实现 CUDA 显式硬件探测（装载 `libcuda.so.1`，枚举设备），填入既有 `framebraid.inference-devices/1` 报告的现有字段；报告 schema SHALL 不变；探测不可用时 SHALL 如实报告（不冒充空结果）。

#### Scenario: Jetson 上探测到 CUDA 设备

- **WHEN** 在装有 JetPack 6.2 家族（CUDA 12.6）的 aarch64 设备上调用探测与硬件报告
- **THEN** 报告含探测到的 CUDA 设备数与驱动版本等既有字段，矩阵 CUDA 行的 hw 判定为真

#### Scenario: 探测不可用时如实报告

- **WHEN** 设备无 `libcuda.so.1` 或探测初始化失败
- **THEN** 报告如实标记探测未完成/不可用，不把空结果冒充为「无设备」的确定性结论

### Requirement: CUDA 可用性判据与失败映射

`cuda_available` 的 Linux 判据 SHALL 为三条同时满足：`libcuda.so.1` 在场、GPU 包提供器在场、`libcudnn.so.9` 可发现；不满足时 SHALL 给出人话错误（沿用既有 `vision.*` 键）。装载自检 SHALL 断言 CUDA 执行提供器在提供器列表内；取错件（CPU 包遮蔽、CUDA/cuDNN 版本错配）SHALL 映射为人话错误。

#### Scenario: 三判据齐备时 CUDA 后端可用

- **WHEN** 设备具备 `libcuda.so.1`、GPU 包提供器与 `libcudnn.so.9`
- **THEN** `cuda_available` 为真，CUDA 后端装载自检确认 CUDA EP 在提供器列表内

#### Scenario: 取错 CPU 包

- **WHEN** 运行库目录中的 wheel/包为 CPU 版（提供器列表只有 CPU）
- **THEN** 装载自检失败并给出人话错误（提示运行库为 CPU 版、不含 CUDA EP），不静默回落

#### Scenario: CUDA/cuDNN 版本错配

- **WHEN** 运行库构建基线（如 CUDA 12.8）高于设备系统库（CUDA 12.6）或 cuDNN 大版本不匹配
- **THEN** 装载失败映射为人话错误（提示版本错配与匹配来源），不产生未定义行为或崩溃

### Requirement: 运行库来源登记且不随包再分发

JetPack 6.2 家族匹配的 ORT GPU aarch64 来源（jetson-ai-lab jp6/cu126 索引，SHA-256 钉住）SHALL 登记进运行库材料；SDK 包 SHALL NOT 随包再分发该 wheel 与任何 NVIDIA 依赖；依赖库 SHALL 使用设备系统库。

#### Scenario: 材料登记完整

- **WHEN** 检查第三方材料登记
- **THEN** ORT GPU 来源、版本、SHA-256 与「不随包再分发、依赖设备系统库」的口径在案，NVIDIA 再分发条款未被触发

### Requirement: 保留范围与能力位不变

GPU 帧直传与 GPU 级联两个能力位 SHALL 按平台静态计算——非 Windows 平台（含 Jetson）SHALL 一律不置位（源头平台门加在 `GpuPipeline::available()`，不依赖运行时 D3D11 判定），对应入口 SHALL 返回不支持；明文接入、FILE 源与 CPU 推理行为 SHALL 零变化；Windows x64 行为 SHALL 零变化。

#### Scenario: 既有路径零变化

- **WHEN** 在移除加密后的主干上运行既有明文、FILE、CPU 推理用例（Windows 与 Linux x86_64）
- **THEN** 全部通过且读数不变；GPU 两能力位在 Jetson 报告中不置位
