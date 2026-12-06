# 模型档案实例配置本机验证

Issue #9 / PR #29。Windows x64，CPU ONNX Runtime 1.24.1，单路同步，模型 intra threads 1。对照构建为 `68338b71e56dfdb50b67f6a2d6ea958bb1b32aed`，功能构建为 `546c7d4945e3c0e5bf0d0cb4587e1808ab8b6405`。两次 Release 均通过，ABI 1.9 的头文件、布局、绑定和冻结基线一致。

| 证据 | 实测 |
| --- | --- |
| 合成模型，经 C ABI | 320 输入的 Detect、Classify、Segment、OBB、Pose 均成功。三类检测有两个有效命中，默认阈值 0.6 保留一个，显式 0 保留两个。两实例的名字分别保持，相应结果在关闭模型之后仍可读。分割生成非空掩膜，Pose 交付 17 个关键点。 |
| 拒绝及 RAW | 错关键点、错类数与实际 I/O、错摘要、额外字段、类别名数量不匹配、非法边长六例均返回 1003，空句柄，诊断来源为 `vision.profile.config`。带错摘要的模型显式 RAW 张量执行通过。 |
| 冻结档案 | 两个版本使用同一已钉死的 Pose 权重，ONNX 原始输出为 `[1,300,57]`，实际字节相同。五类既有固定参考输出回归通过。 |
| 受影响单测与静态检查 | Rust Vision 核心 154 项、FFI 86 项通过，48 项条件性忽略。全仓 Clippy、三生成器、ABI 冻结、来源边界和文档门禁通过。 |

## MET-2 同路径保护读数

同一合成固定检测模型、图片、CPU 运行库及相同请求参数。每轮预热 20 次，采集 100 次同步成功并读取结果，包含调用及结果释放。两轮 A/A 后交替 A/B 共三组。采样前宿主 CPU 读数为 11%–19%，在单编译链空闲窗口采集。

| 区段 | P50（ms） | P95（ms） |
| --- | --- | --- |
| A/A 基线 | 8.74、8.75 | 9.82、9.34 |
| A/B 基线 | 8.65、8.69、8.70 | 9.42、9.43、9.23 |
| A/B 本次候选 | 8.61、8.75、8.78 | 9.43、9.71、9.41 |

八轮每轮均交付 100 个有效结果，失败 0，边界坐标、类别号、置信度和空类名逐项一致。每轮墙钟约 0.87–0.88 秒，进程 CPU 约 0.86–0.88 秒。P95 差异落在本轮 A/A 绝对波动内，未触发预定回归调查条件。实际性能收益、GPU、其他平台及设备长期运行未验。

复建合成输入使用 `python -B scripts/sdk/test-profile-configuration.py --generate --fixtures <本地目录>`，然后对 Release 指定 `--fixtures`、`--dll-dir`、`--runtime-dir`。本机逐次样本、构建摘要、真实命令和退出码在原工作树 `.local/evidence/pr29/`。（2026-12-06 注：原工作树已回收，证据已按原相对布局迁至本仓忽略目录 `.local/archive/worktrees-20261206/pr29/evidence/pr29/`。）

## 评审返修

Windows x64 Release 的返修实测提交为 `e813ee4c7606979fde7882e12b644a5ad56ad3d8`，DLL 自报源码 clean，ABI 1.9。冻结候选 `147ab858ef7af6ef777338d8fd8240b3e56115bf` 的边界断言退出 1，返修候选退出 0。使用上面的复建命令生成反例，并在执行时追加 `--edges`。

- 有效配置及摘要的 DOUBLE 输入模型经路径及内存以 PROFILE 加载，旧候选返回 1007，返修后返回 1003、空句柄、`vision.profile.config / tensorContractMismatch`。ORT CPU 的 RAW 和无配置固定档案仍返回 1007。OpenVINO Native CPU 对该配置反例由 1025 改为 1003，RAW 与旧固定档案仍返回 1025。
- `1.00000001`、`-1e-50`、`1.0000000000000000001`、`-1e-400` 原先被接受，返修后均返回 1003、空句柄、`vision.profile.config / confidenceRange`。0、1、默认阈值与显式 0.6 按预期交付检测结果。
- 五类合成模型、RAW 执行、冻结 Pose 字节对照、Release 构建、全仓 Clippy、Vision 两包测试、三生成器及 ABI 冻结、文档、来源指纹、许可材料与 OpenSpec 严格校验均退出 0。Vision 单测共 240 项通过，48 项条件性忽略。

同路径 MET-2 沿用原基线、固定检测模型、图像和 CPU ORT 1.24.1。八轮每轮预热 20 次，提交 100 个相同结果并退出 0。采样前宿主 CPU 为 8%–20%。

| 区段 | P50（ms） | P95（ms） |
| --- | --- | --- |
| A/A 基线 | 8.70、8.76 | 9.22、9.48 |
| A/B 基线 | 8.72、8.99、8.82 | 9.41、9.81、9.46 |
| A/B 返修候选 | 8.95、8.69、9.00 | 9.82、9.40、10.07 |

三组 P95 差异为约 +4.3%、−4.2%、+6.5%，未触发预定的回归调查条件。命令账本、DLL 与运行库摘要、全部样本和日志见原工作树 `.local/evidence/pr29-review-fix/`。（2026-12-06 注：原工作树已回收，证据已按原相对布局迁至本仓忽略目录 `.local/archive/worktrees-20261206/pr29/evidence/pr29-review-fix/`。）其余四份精确历史权重、GPU、非 Windows 平台及远端 CI 未验。

## OpenVINO Native 回退返修

独立复验发现，上轮返修对合法 F32 配置模型的 Native 编译端口失败返回了 1003，导致选择流程提前结束。冻结的 `e813ee4c7606979fde7882e12b644a5ad56ad3d8` Release DLL 在路径与内存入口均复现，回退断言退出 1。

实测修复提交为 `bd4ab2cb4b3b886c9334a6298e8e5fbf267c4157`。使用同一 Windows x64 随包运行库及上面的合成夹具，执行脚本时指定 `--native-fallback`：

| C ABI 检查 | 路径和内存入口 |
| --- | --- |
| 合法 F32 三类 Detect，Native 非严格 | 返回 0，发布句柄，报告 CPU 与回退原因。同步推理返回预期类别 1。 |
| 同一 F32 模型，Native 严格 | 返回 1025、空句柄，来源 `vision.backend.openvino-native`。 |
| 配置模型的 DOUBLE 输入或类别形状不符 | 返回 1003、空句柄，诊断 `vision.profile.config / tensorContractMismatch`。DOUBLE 覆盖严格与非严格。 |
| Native 严格的 DOUBLE RAW 和无配置固定档案 | 返回 1025、空句柄。ORT CPU 对照仍为 1007。 |

回退矩阵、五类合成模型、阈值边界、RAW 执行、冻结 Pose 字节对照及全套门禁均退出 0。全仓 Clippy 退出 0，Vision 两包共 240 项通过，48 项条件性忽略。证据见原工作树 `.local/evidence/pr29-fallback/`。（2026-12-06 注：原工作树已回收，证据已按原相对布局迁至本仓忽略目录 `.local/archive/worktrees-20261206/pr29/evidence/pr29-fallback/`。）

同路径 MET-2 仍采用固定检测与 CPU ORT 1.24.1，基线为 `68338b71e56dfdb50b67f6a2d6ea958bb1b32aed`。八轮均退出 0，每轮预热 20 次、记录 100 项有效结果，输出逐项相同。采样前宿主 CPU 为 8%–18%。A/A 基线 P95 为 10.06、9.63 ms。三组 A/B 的基线 P95 为 9.53、9.52、9.87 ms，返修 P95 为 9.54、9.51、10.22 ms，未触发预定的回归调查条件。新读数归 `bd4ab2cb4b3b886c9334a6298e8e5fbf267c4157`。Native 加载耗时、其他四份精确历史权重、GPU、非 Windows 平台、设备长期运行和远端 CI 未验。
