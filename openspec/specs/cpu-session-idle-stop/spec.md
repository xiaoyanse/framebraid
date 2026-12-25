# cpu-session-idle-stop Specification

## Purpose

CPU 会话收尾自旋可选停转：通过 ABI 2.3 兼容新增的可演进结构 `amv_load_options_t` 与 `am_backend_selection_t` 尾追 `options` 指针，让调用方可选择在最后一次推理返回时停转 ONNX Runtime CPU 会话线程池，消除间歇负载场景下推理段后的有界收尾自旋；默认行为零变化，选项只对最终建成的 CPU 会话生效，非 CPU 候选忽略且不报错。

## Requirements

### Requirement: 加载选项结构与合同演进

SDK SHALL 新增可演进结构 `amv_load_options_t`（`uint32_t struct_size; uint32_t cpu_idle_stop; uint32_t reserved;`）并在 `am_backend_selection_t` **尾部追加** `const amv_load_options_t* options`；ABI 次版本 SHALL 升至 2.3（`AM_ABI_VERSION` 131075），导出面 SHALL 零新增（选项经既有 `amv_model_load_selected` / `amv_model_load_memory_selected` 传入）。尾追字段 SHALL 落在旧结构大小之外。

#### Scenario: 旧消费者前缀协商

- **WHEN** 调用方按 ABI 2.2 时代的旧 `am_backend_selection_t` 大小声明 `struct_size` 并加载模型
- **THEN** 加载成功且行为与不传 `options` 完全一致；不得因缺少尾字段被拒绝

#### Scenario: 结构大小非法被拒

- **WHEN** `am_backend_selection_t.struct_size` 低于已声明旧前缀
- **THEN** 返回 `sdk.structSizeInvalid`

### Requirement: CPU 会话收尾停转语义

`cpu_idle_stop=1` SHALL 仅对最终建成的 ONNX Runtime CPU 会话生效：会话配置 `session.force_spinning_stop=1`，最后一个 Run 返回时停转内部线程池；从其它候选回退到 CPU 的情形 SHALL 同样生效。非 CPU 候选、RKNN 与原生 OpenVINO 引擎 SHALL 忽略该选项且不报错。线程数参数、通用加载入口、候选顺序与回退策略 SHALL 不变。

#### Scenario: 启用后逐轮空窗归零

- **WHEN** 以 `cpu_idle_stop=1` 加载 CPU 模型并间歇推理
- **THEN** 每轮推理段结束后的空窗 CPU 时间归零，且推理输出与关闭态逐位相同

#### Scenario: 非 CPU 候选忽略

- **WHEN** 候选列表仅含非 CPU 后端且传入 `cpu_idle_stop=1`
- **THEN** 加载与推理成功，行为与不传该选项一致，不产生错误

#### Scenario: 回退到 CPU 仍生效

- **WHEN** 候选列表为非 CPU 前置＋CPU、回退最终选中 CPU 且传入 `cpu_idle_stop=1`
- **THEN** 最终建成的 CPU 会话带停转配置，逐轮空窗 CPU 时间归零

### Requirement: 参数校验

`options` 为 NULL SHALL 等同全默认；`reserved` 非 0 或 `cpu_idle_stop` 非 0/1 SHALL 返回 `sdk.invalidArgument`；校验 SHALL 在进入选择尝试前同步完成，不消耗候选预算。

#### Scenario: 非法取值拒绝

- **WHEN** `options->reserved=1` 或 `options->cpu_idle_stop=2`
- **THEN** 返回 `sdk.invalidArgument`，无候选尝试记录

#### Scenario: NULL 与全默认等价

- **WHEN** `options=NULL` 与 `options` 全零两种加载
- **THEN** 行为完全一致（现状自旋语义）

### Requirement: 默认行为零变化

不传选项（或传默认）时 SHALL 不设置 `session.force_spinning_stop`，既有会话自旋行为、参考层模型默认行为、上游运行库 SHALL 零改动；不新增独立导出函数。

#### Scenario: 默认路径不受影响

- **WHEN** 以既有方式（无选项）加载 CPU 模型
- **THEN** 会话配置与升级前一致，推理结果逐位相同

### Requirement: 生成链与文档同步

合同先行 SHALL 落 `docs/design/dual-dll-abi.md` 与 `-types.md`；四个生成器 SHALL 全部重跑且一致性检查通过；CHANGELOG Unreleased、迁移说明（无需迁移）、中英文 README、`sdk/INTEGRATION.md`、`docs/SUPPORT.md` 逐项核对、`docs/RELEASE_STATUS.md` 与 `docs/verification/` 验证记录 SHALL 同步。运行库版本适用性 SHALL 如实登记（不把静默忽略宣称成已生效）。

#### Scenario: 生成物零漂移

- **WHEN** 合同与常量改毕后重跑四生成器并 `--check`
- **THEN** C 头、Rust ABI 常量、Python 绑定、C# 类型全部一致，退出码全 0

#### Scenario: 版本适用性登记

- **WHEN** 运行库版本低于配置键引入版本
- **THEN** 文档写明该选项按「忽略（等同默认）」处理，不宣称停转生效
