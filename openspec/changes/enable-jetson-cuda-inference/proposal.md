## Why

跨平台交付把「Jetson 的 CUDA 推理与硬解、RK3588 的 NPU 推理」标为另行立项（跨平台交付 change 的任务清单）；决策人确认 #42 立项（2026-12-06），一期只放开 Linux aarch64 上 onnxruntime 的 CUDA 执行提供器：补齐硬件探测、给出可信的可用性判据与失败映射、登记匹配 JetPack 6.2 的运行库来源并实测读数。JetPack 6.2 家族（L4T R36.4.3 / CUDA 12.6.11）下官方 PyPI GPU wheel（CUDA ≥12.8 基线）不满足官方矩阵，现实来源是 jetson-ai-lab 的 jp6/cu126 索引（ORT GPU 1.24.0 级）。调研记录见议题 #42 评论。Refs #42。

## What Changes

- 补齐 Linux aarch64 的显式硬件探测（`devices.rs` 的探测遍历现只实现 Windows x64）：装载 `libcuda.so.1`，填既有 `framebraid.inference-devices/1` 报告的现有字段，报告 schema 不变。
- `cuda_available` 的 Linux 判据：`libcuda.so.1` 在场、GPU 包提供器在场、`libcudnn.so.9` 可发现；不满足时给人话错误。
- 运行库取得登记：jetson-ai-lab jp6/cu126 索引的 ORT GPU aarch64 wheel（SHA-256 钉住），不随包再分发；依赖库不捆绑、用设备系统库；CPU 线与 GPU 线同在 ORT 1.24 API 线（补丁号差异列设备验证核对项）。
- 失败模式映射：装载自检断言 CUDA EP 在提供器列表内，取错件（CPU 包遮蔽、CUDA/cuDNN 版本错配）给人话错误。
- 能力位不变（GPU 帧直传、级联、驻留在 Jetson 不开放）；设备选择器按 CUDA 设备名匹配在 Linux 可用。
- 一期不做：CUDA Graph、零拷贝帧输入、硬解（二期可行性专题另行立项）。
- 无 ABI 变更；平台文档、运行库材料登记与验证记录随批。

## Capabilities

### New Capabilities

- `jetson-cuda-inference`: Linux aarch64（Jetson）上 CUDA 执行提供器的探测、判据、失败映射与验证口径。

## Impact

影响 `crates/vision/src/sdk/runtime/devices.rs`（探测遍历补 Linux 实现）、`crates/vision/src/backend.rs`（`cuda_available` Linux 判据）、硬件报告语义的文档层说明（Linux 补充，schema 不变）、`docs/SUPPORT.md` 支持矩阵、运行库材料登记（`sdk/third-party/`）、验证记录与交付状态页。Windows x64 零行为变化；CUDA 预载族仍为 Windows 专属（Jetson 依赖 OS 装载器解析系统库）。
