# cpu-session-idle-stop 立项：CPU 会话收尾自旋可选停转（#129）

门禁等级：L2（公共 API 契约兼容新增：ABI 次版本 2.2→2.3、`am_backend_selection_t` 尾追指针字段＋新增可演进结构 `amv_load_options_t`；不动主链路、跨模块协议、DB schema、硬件协议；无运行库改动、导出面零新增）。客观硬触发「动公共 API 契约」→ 至少 L2。要件：布局与前缀协商检查、C ABI 真装配集成测试（关键路径单测先红后绿）、Python/C# 绑定调用测试、四生成器重跑与一致性检查、代码取证（真实退出码）。

## Why（取证结论，2026-12-25 本机实测）

CPU 会话在每段推理（最后一次 Run 返回）之后存在一段**有界的收尾自旋**：2 线程配置每次推理段后约 0.31 CPU 秒、4 线程约 0.88 CPU 秒。为会话配置 `session.force_spinning_stop=1` 后逐轮归零；开启前后 32 组输入输出逐位相同；长空窗（收尾结束之后）两种会话均为 0——即自旋只发生在推理段后的有界收尾窗口，不是持续后台线程。

间歇负载场景（同机复核池与推理 worker 共享 CPU）因此被收尾自旋侵占：议题报告的量级（6.85 秒空窗累计约 6.28 CPU 秒）在本机未复现，本 change 如实只解释**间歇负载下的收尾自旋部分**；长空窗不空转的结论使「全局后台线程泄漏」假设不成立，不为此扩大范围。

上游 ONNX Runtime 会话配置 `session.force_spinning_stop` 语义：在最后一个 Run 返回时停转内部线程池。默认（不设置）保持现状自旋行为。本仓 ort 绑定 2.0.0-rc.13 提供通用 `with_config_entry` 键值入口，可不经绑定升级直接设置该键。

## What Changes

- **ABI 2.3（兼容新增）**：`AM_ABI_VERSION` 131074→**131075**（`sdk/abi/constants.json` `abiMinor` 2→3，主版本不变）。新增可演进结构 `amv_load_options_t { uint32_t struct_size; uint32_t cpu_idle_stop; uint32_t reserved; }`（按仓规「候选是固定布局叶子，后续新增参数通过外层指针结构演进」，以指针引用）；`am_backend_selection_t` **尾部追加** `const amv_load_options_t* options`——尾追字段落在旧结构大小之外，旧消费者按 `struct_size` 不传，行为零变化（ABI 1.6 `device` 字段同款先例）。导出面零新增（经既有 `amv_model_load_selected` / `amv_model_load_memory_selected` 传入）。
- **生效面**：`cpu_idle_stop=1` 只对最终建成的 ONNX Runtime CPU 会话生效——含从其它候选回退到 CPU 的情形（选项在会话装配点按最终目标后端判定，CPU 目标即应用，回退到 CPU 自然命中）；非 CPU 候选（CUDA/DML/OpenVINO 及 RKNN、原生 OpenVINO 引擎）忽略该选项且不报错。线程数参数、通用加载入口、候选顺序与回退策略全部不变。默认（NULL 或全零）行为零变化。
- **校验**：`options` 为 NULL 等同全默认；`struct_size` 非法（低于已声明旧前缀）返回 `sdk.structSizeInvalid`；`reserved` 非 0 或 `cpu_idle_stop` 非 0/1 返回 `sdk.invalidArgument`。
- **不做**：参考层 PoseModel 默认行为不改；不改任何既有会话的默认选项；不修改上游运行库；不新增独立导出函数。
- **已知风险（待主线程决定，见 design §5）**：运行库版本过低不认识 `session.force_spinning_stop` 键时，运行库静默忽略，SDK 会「声称启用而实际没停」。

## Capabilities

### New Capabilities

- `cpu-session-idle-stop`: CPU 会话收尾自旋可选停转——`amv_load_options_t` 结构与选择结构尾追 `options` 指针、按最终后端生效、前缀协商与校验、默认行为零变化、绑定与生成链同步、运行库版本适用性声明。

## Impact

- `docs/design/dual-dll-abi.md`（版本记录 ABI 2.3 段；§3.2 选中加载两签名的选项语义段）与 `dual-dll-abi-types.md`（附录 `amv_load_options_t` 定义、`am_backend_selection_t` 尾追 `options` 行）——先改合同再过生成器，禁止手改生成物。
- `sdk/abi/constants.json`（abiMinor/AM_ABI_VERSION）；四个生成器全部重跑并 `--check`（C 头、Rust ABI 常量、Python 绑定、C# 类型）；布局基线登记新大小。
- `crates/vision-ffi`（selection 解析切换到旧前缀协商＋校验＋选项透传）、`crates/vision`（会话装配按目标后端应用配置键）——仅这些直接辅助，不动参考层模型默认行为。
- 文档：CHANGELOG Unreleased、迁移说明（无需迁移）、中英文 README、`sdk/INTEGRATION.md`、`docs/SUPPORT.md` 逐项核对、`docs/RELEASE_STATUS.md`、`docs/verification/` 验证记录。
- 零改动面：推流与相机域、既有错误码、候选顺序、预算、报告结构（`am_backend_selection_t` 既有字段零位移）。
