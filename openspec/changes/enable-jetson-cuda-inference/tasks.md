# Tasks

原 #42 结论保留。以下两项的新版 CPU/CUDA 同机验证与回归证据归 [#106](https://github.com/xiaoyanse/framebraid/issues/106)，不将通用发版回归等同于加速路径等价性。

> 本 change 等级：L2（无 ABI 变更，动平台行为与探测；无数据库迁移）。门禁要件：关键路径单测、真实装配集成验证（设备实测）、代码取证（真实退出码）。
>
> 前置条件：验证设备被占用、原验证基线已失效——占用协调在实施进入验证环节前办理，不阻塞前期开发；实测前先重建设备基线。

## 1. 硬件探测与判据

- [x] `crates/vision/src/sdk/runtime/devices.rs` 补 Linux aarch64 探测遍历（装载 `libcuda.so.1`、cuInit/cuDeviceGetCount 枚举），填既有 `framebraid.inference-devices/1` 现有字段；单测先红后绿。（2026-12-08 Orin Nano 设备读数：探测枚举 CUDA 设备、驱动 12060、可见 1 台；证据 `.local/tests/tb15-jetson-device-20261208-072432/pulled/p3logs/t-a1-probe-enumerate.log`）
- [x] `crates/vision/src/backend.rs` 的 `cuda_available` Linux 判据（libcuda.so.1 在场＋GPU 包提供器在场＋libcudnn.so.9 可发现）；不满足给人话错误；单测先红后绿。（单测先红后绿；设备正读数以三判据分项取证替代——函数级布尔因测试边界限制未取）
- [x] 装载自检断言 CUDA EP 在提供器列表内；CPU 包遮蔽、版本错配映射为人话错误（沿用 `vision.*` 键，不足再兼容新增）。（CPU 包遮蔽设备臂已验：严格报 `vision.backendStrictUnavailable`、不静默回落；cuDNN 错配臂未复现——设备 cuDNN 与 GPU 包兼容、无错配件可注入，如实未验）
- [x] GPU 能力位平台门：`GpuPipeline::available()` 非 Windows 恒为不可用（不依赖运行时 D3D11 判定）；单测先红后绿（Linux 构建上两个 GPU 能力位不置位、GPU 帧输入与级联入口返回不支持、Windows 读数不变）。（设备读数：有 CUDA 驱动时两个 GPU 能力位不置位；GPU 帧输入入口与两 CUDA 会话级联入口均返回不支持 6）

## 2. 运行库取得与登记

- [x] 登记 jetson-ai-lab jp6/cu126 索引 ORT GPU aarch64 wheel 来源与 SHA-256（不随包再分发、依赖设备系统库的口径写进材料登记）；登记条目含许可条款与获取渠道风险栏位（渠道唯一性、索引稳定性）。（登记在 `sdk/third-party/README.md`；SHA-256 主机与设备两侧复算均为登记值 `d980b934…0950`，登记值首次实测闭环）
- [x] CPU 线与 GPU 线 ORT 版本一致性核对，结论登记验证记录（补丁号差异与每进程单 ORT 合同的影响如实写）。（读数已取——GPU 包严格 CUDA 定向通过（actual=CUDA）、CPU 包下严格 CUDA 定向按设计上报不可用；同一输入的 CPU 与 CUDA 输出数值对照未做，书面结论未落档）（2026-12-09 Orin NX 批：GPU wheel 1.24.0 与发布 CPU wheel 1.24.1 的补丁号差异、同字节库跨机对照读数已登记（`docs/verification/jetson-orinx-20261209.md`）；该设备 CPU 库初始化中止（设备条件红，该记录 §7），CPU 与 CUDA 数值对照仍未做——保持开放）（2026-12-09 第二批（Orin Nano）：同设备同批 CPU wheel 1.24.1 与 GPU wheel 1.24.0 各自建会话推理正常、同输入结构化输出对照一致（检测集合全匹配、坐标差 ≤0.2px），补丁号差异在本设备无行为差异表现（`docs/verification/jetson-cudnn-met2-20261209.md` §3）） 2026-12-18 补验见 [#106 四平台复验](../../../docs/verification/v012-platforms.md)。

## 3. 文档与记录

- [x] 硬件报告语义补 Linux 说明（schema 不变）；`docs/SUPPORT.md` 支持矩阵新增 Linux aarch64 CUDA 推理行（实测后填状态）；CHANGELOG Unreleased；`docs/RELEASE_STATUS.md` 验证登记。（2026-12-07 注：合同文档层语义补充——`dual-dll-abi.md` 硬件报告段 Linux aarch64 说明与 §3.1 CUDA 行平台注记——已随 RKNN 合同批统一落地；本项其余内容随 Jetson 代码批次执行，保持开放）（2026-12-08 设备批随批更新：`docs/RELEASE_STATUS.md` Jetson 节与跨平台表、CHANGELOG Unreleased、`docs/SUPPORT.md` 行、`sdk/INTEGRATION.md` 节——本项其余内容已随该批完成）

## 4. 验证（设备实测，前置条件满足后执行）

- [x] 重建设备基线并固定协议：记录 nvpmodel 模式与 `jetson_clocks` 状态；依赖复核先行：`ldd`/`ldconfig -p` 确认 `libcuda.so.1` 与 `libcudnn.so.9` 在系统装载域可见并记录版本（cuDNN 在场与版本核对是判据前置）；同模型 CPU EP 对 CUDA EP 时延对照与正确性容差对照（结构化结果对照）。（2026-12-09 Orin NX 批：设备基线已重建——nvpmodel=15W、present=0-5/online=0-3、cuDNN 9.3.0.75、CUDA 12.7、`libcuda.so.1` 三路在场已记（`docs/verification/jetson-orinx-20261209.md` §1）；`jetson_clocks` 状态未记、CPU EP 对 CUDA EP 时延与正确性对照未做——保持开放）（2026-12-09 第二批（Orin Nano）：jetson_clocks=inactive 已记、同模型 CPU/CUDA 时延对照（CUDA p50 84.0–97.1ms 对 CPU 318.1–320.8ms，三轮方向一致）与结构化正确性对照（检测集合 18＝18 全匹配、坐标差 ≤0.2px）已做（`docs/verification/jetson-cudnn-met2-20261209.md` §1、§3））
- [x] MET-2 目标卡执行：主目标（CUDA EP 有效交付与时延改善测量）＋保护指标（CPU 线结果/身份/返回码/所有权零变化）；不能测到可重复收益只登记实际差异。（2026-12-09 Orin Nano 批：目标卡测前立（rounds.json identity 在案），CUDA 三轮 p50/p95 均优于 CPU（约 3.1–3.8x、方向一致），登记为带负载参考读数；保护指标满足（CPU 三轮 p50 极差 <1%、返回码 0、指纹逐位稳定）；证据 `.local/evidence/issue42-batchB-20261209/`）
- [x] 失败模式实测：CPU 包遮蔽、版本错配各取一例读数。（CPU 包遮蔽一例已取（2026-12-08）；版本错配未复现——设备 cuDNN 与 GPU 包兼容、无错配件可注入，如实登记）（2026-12-09 Orin NX 批：CPU 包遮蔽第二台设备读数已取——发布件 CPU 运行库初始化中止，按设备条件红登记（`docs/verification/jetson-orinx-20261209.md` §7）；版本错配仍未复现）（2026-12-09 第二批（Orin Nano）：**版本错配一例已取**——注入 cuDNN 8.9.4.25（Jetson 公共池 deb，专用目录解包不装系统）经 LD_LIBRARY_PATH 先于系统 cuDNN 9.20 被发现：三判据探测照设计放行（判据只判可发现不判版本）；严格 CUDA 定向 rc=1025 `vision.backendStrictUnavailable`（stage=provider_registration，无崩溃、不静默）；allow_fallback=1 回退 CPU 并如实标注（`docs/verification/jetson-cudnn-met2-20261209.md` §2）。附带发现：INTEGRATION.md 写的失败阶段 model_session 与实测 provider_registration 不一致，文档措辞已按实测修正）
- [x] 既有路径回归：明文、FILE、CPU 推理用例全绿且读数不变；Windows x64 与 Linux x86_64 零变化对照。（2026-12-09 Orin NX 批：设备侧非忽略全量 am-vision、am-vision-ffi 全绿；Windows x64 与 Linux x86_64 零变化对照归发版门证据线，本项保持开放） 2026-12-18 补验见 [#106 四平台复验](../../../docs/verification/v012-platforms.md)。
