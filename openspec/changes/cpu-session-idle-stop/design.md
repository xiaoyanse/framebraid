# cpu-session-idle-stop 设计

## 1. 现状与证据锚点（2026-12-25，主干 6479c93）

| 项 | 现状 | 位置 |
| --- | --- | --- |
| 选择结构定义 | `am_backend_selection_t` 六字段（struct_size/candidate_count/candidates/allow_fallback/budget_ms/device），`device` 为 ABI 1.6 尾追先例 | `dual-dll-abi-types.md:656-667` |
| 选中加载导出 | `amv_model_load_selected` / `amv_model_load_memory_selected` | `dual-dll-abi.md:714-718` |
| FFI 解析 | `policy()` 用 `args::read(p, size_of::<am_backend_selection_t>())`，最小值=当前完整大小 | `vision-ffi/src/inference/selection.rs:77-78` |
| 前缀协商基建 | `args::read_versioned(pointer, previous)`：旧前缀只解释已发布旧大小，不读部分尾字段 | `sdk-support/src/args.rs:40-49`；先例 `camera-ffi/src/sources/api.rs:16`（64）、`probe/planning.rs:50`（32） |
| 会话装配 | `create()` 按 `target.backend` 分支建 EP；CPU 分支 `backend==0` | `vision/src/sdk/session.rs:8-114` |
| ort 绑定 | 2.0.0-rc.13；`with_config_entry(key,value)` 通用键入口可设 `session.force_spinning_stop` | `ort-2.0.0-rc.13/src/session/builder/mod.rs:180` |
| ABI 版本 | `abiMinor`=2、`AM_ABI_VERSION`=131074 | `sdk/abi/constants.json` |

## 2. 合同改动（先改 docs/design，再过生成器）

- `dual-dll-abi-types.md` 附录新增：
  ```c
  /* ABI 2.3（兼容新增）：模型加载选项（可演进结构，按指针引用；候选叶子结构不改） */
  typedef struct amv_load_options_s {
    uint32_t struct_size;      /* 显式初始化（sizeof），不可 0 */ /* explicit */
    uint32_t cpu_idle_stop;    /* 1=CPU 会话在最后一次 Run 返回时停转（session.force_spinning_stop）；
                                  0=默认自旋（现状） */ /* zero=default */
    uint32_t reserved;         /* 必须 0 */ /* zero=invalid */
  } amv_load_options_t;
  ```
- `am_backend_selection_t` 尾部追加（落在旧结构大小之外；写法仿 `device` 字段注释）：
  ```c
  const amv_load_options_t* options;   /* ABI 2.3 尾追加：NULL=全默认；CPU 会话收尾停转选项。
                                          对最终建成的 ORT CPU 会话生效（含回退到 CPU）；
                                          非 CPU 候选、RKNN 与原生 OpenVINO 忽略不报错。
                                          旧消费者按 struct_size 不传，行为零变化 */
  ```
- `dual-dll-abi.md`：头部版本记录追加「ABI 2.3」段（仿 ABI 2.2 段写法：版本号迁移、新增面、既有语义零变更声明）；§3.2 选中加载两签名处补选项语义段（仿 §2.4「受管认证守卫字段」段的协商规则写法）。
- `sdk/abi/constants.json`：`abiMinor` 2→3、`AM_ABI_VERSION` 131074→131075。

## 3. 解析与校验（vision-ffi）

- `policy()` 解析切换为 `args::read_versioned(p, 旧结构大小)`：2.2 及更早消费者按旧 `struct_size` 传入时只解释旧前缀、`options` 按无提供处理（NULL 语义），不得拒绝；当前大小消费者读到完整结构。`struct_size` 低于已声明旧前缀 → `AM_ERR_SDK_STRUCT_SIZE_INVALID`（`args::read_size` 既有行为）。
- `options` 非空时逐字段校验：`options->reserved != 0` 或 `options->cpu_idle_stop > 1` → `AM_ERR_SDK_INVALID_ARGUMENT`；`cpu_idle_stop==1` 记入策略透传到会话装配。
- 校验在进入选择尝试前同步完成（配置错误不消耗候选预算、不产生 attempt 记录）。

## 4. 会话装配（vision）

- `create()` 增加 `cpu_idle_stop` 透传参数（默认 false）；仅 `target.backend == 0`（CPU）分支在 `Session::builder` 上追加 `with_config_entry("session.force_spinning_stop", "1")`；非 CPU 分支与 RKNN/原生 OpenVINO 引擎路径不接触该键、不报错。
- 回退到 CPU：候选循环按目标逐个调 `create`，CPU 目标自然命中应用点——回退情形无需额外接线。
- 参考层 `Model::load_selected` 等既有入口默认不传该选项（默认行为零变化）；选项仅经 FFI 选择入口由宿主显式提供。

## 5. 运行库版本适用性（风险点，待主线程决定）

风险：`session.force_spinning_stop` 是较新的 ORT 会话配置键；旧运行库对未知会话配置键**静默忽略**，SDK 会「声称启用而实际没停」。仓内文档无 ORT 最低支持版本成文条款（RKNN 有明确最低版本：运行库 1.4.0/驱动 0.8.2；ORT 只有装载预检「旧 API 即拒」与部署实况记录：x86_64 wheel 1.24.1、Jetson GPU wheel 1.24.0、ARM64 CPU 候选 1.27.0、设备记录 1.23.0）。

处理建议两案（实施批择一，主线程裁决）：
- **甲案（推荐，零新增面）**：文档声明适用范围——按实施批实测的上游 ORT 版本写明「该选项自 ORT x.y.z 起生效」，更低版本上行为为「忽略（等同默认）」，不支持不报错；与既有「运行库相关行为按已部署版本如实登记」口径一致。
- **乙案（探测）**：装载期或加载期查询运行库版本（ORT API 版本符号已可获取），低于门槛时该选项按「不支持」路径处理并经诊断报告如实注明。代价：引入版本比较分支与测试面。

## 6. 测试与验收设计

- 布局与前缀协商：旧 `struct_size`（2.2 大小）加载成功且行为与 NULL 等同；当前大小全零等同 NULL；`check-bindings`/布局基线登记新结构。
- C ABI 集成（真装配，样本/模型按既有测试口径）：`cpu_idle_stop=1` 后逐轮空窗 CPU 时间归零、输出与关闭态逐位相同；非 CPU 候选传入该选项加载成功且行为不变；`reserved=1`、`cpu_idle_stop=2` 分别拒绝（`sdk.invalidArgument`）；`struct_size` 过小拒绝（`sdk.structSizeInvalid`）；候选列表含非 CPU→CPU 回退时选项仍生效。
- Python/C# 绑定调用测试：经生成后的绑定传选项加载并推理成功。
- 生成链：四生成器全部重跑＋`--check` 真实退出码留证；冻结链按既有机制登记一轮。

## 7. 风险与备选

- ort 绑定 `with_config_entry` 对未知键不做客户端校验，旧运行库静默忽略——见 §5。
- 计时类断言只作功能证据（逐轮归零/逐位相同），不设性能预算；不把测试机读数当计时门证据。
- 生效面只覆盖「最终建成 ORT CPU 会话」；池化编排（amv_pool）内的模型经同一装配点，随候选目标同样生效，无额外接线。
