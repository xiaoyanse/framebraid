# Tasks

> 本 change 等级：L2（无 ABI 变更，动平台行为与探测；无数据库迁移）。门禁要件：关键路径单测、真实装配集成验证（设备实测）、代码取证（真实退出码）。
>
> 前置条件：验证设备被占用、原验证基线已失效——占用协调在实施进入验证环节前办理，不阻塞前期开发；实测前先重建设备基线。

## 1. 硬件探测与判据

- [ ] `crates/vision/src/sdk/runtime/devices.rs` 补 Linux aarch64 探测遍历（装载 `libcuda.so.1`、cuInit/cuDeviceGetCount 枚举），填既有 `framebraid.inference-devices/1` 现有字段；单测先红后绿。
- [ ] `crates/vision/src/backend.rs` 的 `cuda_available` Linux 判据（libcuda.so.1 在场＋GPU 包提供器在场＋libcudnn.so.9 可发现）；不满足给人话错误；单测先红后绿。
- [ ] 装载自检断言 CUDA EP 在提供器列表内；CPU 包遮蔽、版本错配映射为人话错误（沿用 `vision.*` 键，不足再兼容新增）。
- [ ] GPU 能力位平台门：`GpuPipeline::available()` 非 Windows 恒为不可用（不依赖运行时 D3D11 判定）；单测先红后绿（Linux 构建上两个 GPU 能力位不置位、GPU 帧输入与级联入口返回不支持、Windows 读数不变）。

## 2. 运行库取得与登记

- [ ] 登记 jetson-ai-lab jp6/cu126 索引 ORT GPU aarch64 wheel 来源与 SHA-256（不随包再分发、依赖设备系统库的口径写进材料登记）；登记条目含许可条款与获取渠道风险栏位（渠道唯一性、索引稳定性）。
- [ ] CPU 线与 GPU 线 ORT 版本一致性核对，结论登记验证记录（补丁号差异与每进程单 ORT 合同的影响如实写）。

## 3. 文档与记录

- [ ] 硬件报告语义补 Linux 说明（schema 不变）；`docs/SUPPORT.md` 支持矩阵新增 Linux aarch64 CUDA 推理行（实测后填状态）；CHANGELOG Unreleased；`docs/RELEASE_STATUS.md` 验证登记。（2026-12-07 注：合同文档层语义补充——`dual-dll-abi.md` 硬件报告段 Linux aarch64 说明与 §3.1 CUDA 行平台注记——已随 RKNN 合同批统一落地；本项其余内容随 Jetson 代码批次执行，保持开放）

## 4. 验证（设备实测，前置条件满足后执行）

- [ ] 重建设备基线并固定协议：记录 nvpmodel 模式与 `jetson_clocks` 状态；依赖复核先行：`ldd`/`ldconfig -p` 确认 `libcuda.so.1` 与 `libcudnn.so.9` 在系统装载域可见并记录版本（cuDNN 在场与版本核对是判据前置）；同模型 CPU EP 对 CUDA EP 时延对照与正确性容差对照（结构化结果对照）。
- [ ] MET-2 目标卡执行：主目标（CUDA EP 有效交付与时延改善测量）＋保护指标（CPU 线结果/身份/返回码/所有权零变化）；不能测到可重复收益只登记实际差异。
- [ ] 失败模式实测：CPU 包遮蔽、版本错配各取一例读数。
- [ ] 既有路径回归：明文、FILE、CPU 推理用例全绿且读数不变；Windows x64 与 Linux x86_64 零变化对照。
