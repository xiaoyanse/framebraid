# Documentation / 文档入口

[English README](../README.md) · [中文 README](../README.zh-CN.md)

| Need / 需求 | Document / 文档 |
| --- | --- |
| Build and run / 构建运行 | [English](GETTING_STARTED.md) · [中文](GETTING_STARTED.zh-CN.md) |
| Prebuilt Windows package / Windows 预编译包 | [Prebuilt integration / 接入](USE_PREBUILT.md) |
| Local artifacts and host upgrades / 目录与宿主升级 | [Local layout / 两仓维护](LOCAL_LAYOUT.md) |
| Source ownership / 源码维护源 | [Maintenance boundary / 维护边界](SOURCE_MAINTENANCE.md) |
| Full lifecycle and language integration / 完整生命周期及接入 | [Integration / 接入说明](../sdk/INTEGRATION.md) |
| Runnable examples / 可运行示例 | [Examples / 示例](../sdk/examples/README.md) |
| Platform/feature limits / 平台与能力限制 | [Support / 支持边界](SUPPORT.md) |
| Runtime environment variables / 运行时环境变量 | [Registry / 登记表](ENVVARS.md) — all `AM_RT_*`/`AM_SDK_*` variables; new variables must register here first |
| Implementation goals and tasks / 实施目标与任务 | [SDK OpenSpec](../openspec/README.md) |
| Future priorities / 后续优化路线 | [Roadmap / 分阶段路线图](ROADMAP.md) — prioritized priorities, reference material and existing entries pending reconciliation / 优先方向、参考依据及待对账旧条目 |
| Current validation / 当前验证 | [Local Release status / 本地 Release 状态](RELEASE_STATUS.md) |
| ABI upgrade notes / ABI 版本迁移 | [Migration guide / 迁移指南](MIGRATION.md) — per-step migration notes / 逐版本迁移说明 |
| Charts and numeric observations / 图表及数值观察 | [Test observations / 测试资料](BENCHMARKS.md) |
| Goals and acceptance / 指标与验收目标 | [MET-2](PERFORMANCE_ACCEPTANCE.md) · [历史评价复核](verification/sdk-metrics-review-20261026.md) — resource offload, useful delivery and scenario goals / 主目标与保护指标分开 |
| Reproducible SDK performance tools / 可复现基准工具 | [Performance measurement / 性能测量](PERFORMANCE.md) — local tools, boundaries and current limitations / 本地工具、计时边界与未验项 |
| Visual identity / 视觉标识 | [Selected logo and banner / 已选 Logo 与横幅](../assets/brand/README.md) |
| Future publication / 后续发布 | [Release checklist / 发布清单](RELEASE_CHECKLIST.md) |
| Contribute/security / 贡献与安全 | [Contributing](../CONTRIBUTING.md) · [Project workflow / 项目开发管理](../.github/project-workflow.md) · [Security](../SECURITY.md) |
| Licensing/materials / 许可材料 | [NOTICE](../NOTICE) · [Third-party materials](../sdk/third-party/README.md) · [Runtime licensing / 运行库许可选择](RUNTIME-LICENSING.md) |

## Reference contracts / 接口参考

- [Media C API](../sdk/include/am_camera.h), [Vision C API](../sdk/include/am_vision.h), [shared types](../sdk/include/am_sdk_types.h).
- [ABI design](design/dual-dll-abi.md) and [type contracts](design/dual-dll-abi-types.md).
- Current C ABI in this source tree is **2.2** ([v0.11.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.11.0), published 2026-12-18; `AM_ABI_VERSION` 131074 — minor 2.2 compatible addition: the managed RTSP authentication guard, `auth_guard` on the source-description and probe-request structs, opt-in and default off — see [MIGRATION.md](MIGRATION.md)). The previous published release v0.9.0 is ABI 2.1 (`AM_ABI_VERSION` 131073): major 2 — encrypted camera input removed, see [MIGRATION.md](MIGRATION.md); minor 2.1 compatible additions: `AM_BACKEND_RKNN=5` backend value, backend-matrix sixth row, and optional `npu` member in the inference hardware report — contract landed, engine implementation in progress, not field-tested. The earlier published release v0.8.7 ships ABI 1.9 (`AM_ABI_VERSION` 65545; Windows binaries since v0.8.6). Compatible additions over 1.0: capabilities/hardware probing, shared frames, FILE source seek/rate/loop, open-vocabulary binding, ROI cascade, tracking, frame export; 1.4 inference pool orchestration, 1.5 opt-in GPU NV12 cascade input with session-level FP32 option, 1.6 device-targeting selector, 1.7 stream status export, 1.8 GPU-frame direct input on OpenVINO GPU sessions, 1.9 device-resident outputs and GPU frame encode input. Freeze history: [ABI 1.1 extension](design/dual-sdk-abi-freeze-v1.1.md) and [probe/report verification](verification/sdk-r2-abi11-hardware-20261026.md).
- [Delivery boundaries](design/dual-dll-sdk.md).
- [Native hardware discovery / 原生硬件发现](design/native-hardware.md) — local Rust work, separate from frozen C ABI and public CPU assets.
- [Shared frames](design/dual-sdk-shared-frames.md) and [layout](design/dual-sdk-shared-layout-v1.md).
- [Model profiles](../crates/vision/resources/profiles.json).

Design documents preserve earlier technical decisions, host-project paths, review states and future plans. They are not evidence that every described feature has been accepted. Use exported interfaces and implementation for actual capabilities, and validation records for tested scope. Report contradictions rather than treating planned features as implemented.

设计文档保留历史决策、宿主路径、评审状态和后续规划，不证明其描述都已经验收，也不要求安装原业务项目。实际能力核接口与实现，实测范围核验证记录，冲突登记复查。

## Layout and provenance / 目录与来源

The source checkout uses `sdk/include`, `sdk/bindings` and `sdk/examples`. Older flat archives are a different layout. Set `SDK_ROOT` to the actual directory containing these three folders.

当前源码仓库保留 `sdk/` 层级，旧平铺包不混用路径。

`sdk-source-manifest.json` records the original extraction, not a continuously regenerated release manifest. Documentation can evolve without rewriting provenance. Updating core fingerprints requires an explicit source-baseline review. Future releases need separate source commits and artifact checksums.

来源清单记录历史提取；文档演进不回写历史。核心指纹升级须审来源基线，正式发布另建版本与制品清单。

Local unpublished r7: [RTSP hardware verification](verification/sdk-r2-rtsp-hardware-20261026.md) covers shared policy, actual D3D11VA and CPU/MJPEG controls. Hardware availability is separate from speed; reader isolation, full hardware/pressure/soak acceptance and H5 remain open. Published v0.1.0 is unchanged. / 本地候选与旧公开CPU制品区分，H2整体未关闭。

Bounded Rust model selection and explicit CUDA device discovery shipped since v0.2.0 (incl. ordered path/memory C selection and Python/C# helpers with per-model/per-attempt reports); accelerated-inference and runtime-recovery acceptance remain open. See [core verification](verification/sdk-h5-selection-core-20261026.md). Hardware-vs-CPU RGBA latency alone is not a defect; CPU offload and overall budgets require measurement. / 有界模型选择与显式 CUDA 设备发现已随 v0.2.0 发布（含有序路径/内存 C 选择与 Python/C# 助手、逐模型/逐尝试报告）；加速推理与运行期恢复验收仍开放。

H5.0b本地探测报告与原生/语言回归详见[验证](verification/sdk-h5-inference-report-20261026.md)；新模型C策略、加速执行与恢复仍未完成。

Local R3 standalone decoder configuration/cache ownership, compatible Rust NAL visitation and validation: [record](verification/sdk-r3-decoder-retained-20261027.md). / 解码配置预算与零列表分配机制，整包审计和长跑未关闭。

R3预算核查统一映射与未关闭项：[全路径矩阵](verification/sdk-r3-budget-matrix-20261027.md)。已修子项不代替请求表/执行器元数据、线程观测或持续运行验收。
