# Tasks

> 本 change 等级：L2（公共 API 契约兼容新增：ABI 2.2→2.3、选择结构尾追指针字段＋新增可演进结构；不动主链路、跨模块协议、DB schema、硬件协议，导出面零新增、运行库零改动）。门禁要件：合同先行过生成器与冻结检查、关键路径单测先红后绿、C ABI 真装配集成测试、Python/C# 绑定调用测试、布局与前缀协商检查、代码取证（真实退出码，禁管道吃码）。
>
> 每条可独立验收；批内先合同后实现再绑定，运行库版本适用性案（design §5 甲/乙）随批 1 裁决。

## 1. 合同与生成链（批 1）

- [x] `docs/design/dual-dll-abi.md` 版本记录追加 ABI 2.3 段＋§3.2 两签名选项语义段（含协商规则与适用范围）；`dual-dll-abi-types.md` 附录新增 `amv_load_options_t`、`am_backend_selection_t` 尾追 `options`（按 design §2 建议文字）。
- [x] `sdk/abi/constants.json` `abiMinor` 2→3、`AM_ABI_VERSION` 131074→131075；四生成器全部重跑＋`--check`（顺序与依赖按既有机制：Python 生成先于 C# 生成器、Rust 生成器依赖 rustfmt）；布局基线登记 `am_backend_selection_t` 新大小与 `amv_load_options_t`。
- [x] ABI 冻结链登记一轮（链式机制核对轮次后填）；OpenSpec 四件 `openspec validate cpu-session-idle-stop --strict` 通过。
- [x] 运行库版本适用性案裁决并写入合同（甲案：按实测上游版本声明适用范围；乙案：版本查询探测）。

## 2. 解析与会话装配（批 2，先红后绿）

- [x] `vision-ffi` `policy()` 切换 `args::read_versioned(p, 旧结构大小)`：旧前缀按 NULL 语义处理不拒绝；`options` 校验（`reserved` 非 0、`cpu_idle_stop` 非 0/1 → `sdk.invalidArgument`；`struct_size` 过小 → `sdk.structSizeInvalid`）在候选尝试前同步完成。单测：前缀协商、非法值、NULL 等价。
- [x] `vision` 会话装配 `create()` 增加选项透传，仅 CPU 目标分支设 `session.force_spinning_stop=1`（`with_config_entry`）；非 CPU、RKNN、原生 OpenVINO 路径不接触该键。单测：目标分支判定、默认路径零变化。
- [x] cargo fmt、clippy 受影响面零告警；`check-boundary` 并按要求重算指纹。

## 3. 集成测试与绑定（批 3）

- [x] C ABI 集成（真装配）：启用后逐轮空窗 CPU 时间归零、输出逐位相同；非 CPU 候选忽略不报错；`reserved=1`/`cpu_idle_stop=2` 拒绝；`struct_size` 过小拒绝；非 CPU→CPU 回退仍生效。每条独立可验收，真实退出码留证。
- [x] Python 与 C# 绑定调用测试：经生成绑定传选项加载并推理成功；旧结构大小（2.2 前缀）加载路径覆盖。
- [x] 全量对照：默认（无选项）加载读数与升级前一致（回归保护）。

## 4. 文档与登记（批 4）

- [x] CHANGELOG Unreleased（绑定实现提交）；`docs/MIGRATION.md` 增「无需迁移」说明；中英文 README 快速入口如涉及加载示例则同步；`sdk/INTEGRATION.md`（选项语义、适用范围、运行库版本声明）；`docs/SUPPORT.md` 逐项核对（不适用则记录理由）。
- [x] `docs/RELEASE_STATUS.md` 验证状态；`docs/verification/` 验证记录（取证结论、逐轮读数、逐位对照、生成链退出码）。
