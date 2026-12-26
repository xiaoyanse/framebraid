# 完成通知顺序保证与调度竞态修复验证记录（2026-12-26）

缺陷议题 #156，规格包 `openspec/changes/guarantee-result-notification-order/`（请求 #158，合并提交 `056147b`）；本批为其实施与验证。

## 根因与证据

- 根因（插桩时间线定案）：派发扫描在域锁内经 `available()` 无锁读模型级 `busy` 与 `state.running`，执行线程在 `execute()` 尾部于域锁外清除它们；执行完成落在一次扫描迭代中途时，同一次扫描前后可用性判定不一致，`position()` 选中非队头作业，公平轮转的从头交替被打破。完成登记先于清标记、通知线程单线程先进先出，「通知顺序＝执行完成顺序」本就成立，被破坏的是派发顺序。
- 修复前证据：未插桩 v0.13.0 发布版默认两线程＋4 核负载 117 轮 3 败（约 2.6%）；轻量打点版两轮各 150 轮 3 败与 2 败，失败轮时间线显示同一扫描前后 `available()` 判定不一致（打点重则被观测者效应掩蔽，取证采用先复现再逐点减打点的接力）。

## 修复与验证

- **修复三处**（均在域锁内、`wake.notify_all` 在清除之后）：单帧执行尾部、原生批执行尾部、`abort_job` 路径的 `busy`／`state.running`／`inflight` 清除收进域锁，使派发扫描对模型可用性的视图原子。
- **Rust 回归门**：新增 `scheduler_order_e2e_tests::fair_gate_dispatch_completes_strictly_alternate`（闸门占位＋两执行线程＋混槽排队，断言从头交替），先红后绿——红在未修复代码上取得（修复落盘前第 4 轮复现 [1,2,1,1,2,2]），修复后 1000 轮＋4 核负载绿；已加入 `vision-tier1.txt`（三台检查机都跑，第一档 10→11 条，两平台干跑 5 段 11 条核过）。
- **Python 检查脚本**：撤销 #157 的子进程单线程装配，恢复默认线程数下两臂强顺序断言；无负载 100 轮＋4 核负载 200 轮零失败（修复前默认线程约 4/120，约 3.3%）。
- **合同**：`docs/design/dual-dll-abi.md` §3.7 新增「同一模型内完成通知按执行完成顺序送达」（行为收紧、兼容新增，不改 ABI 版本与签名语义；范围限同一模型内已完成执行的请求）。
- **指纹登记**：`sdk-source-revisions.json` 四条 reason 保留原文并正确续写（含 prior approved SHA-256），条目数与 `previousSha256` 未动；check-boundary 0；cargo fmt --check 0；clippy（`am-vision-ffi`，all-features，lib＋tests）0。

## 已知项

- `abort_job` 无 engine 的退化分支清除仍在锁外——内部错误路径，不参与派发扫描竞态，留维护批收口。
- `execution.rs` 行数属历史超限，待维护批按职责拆分，本批不动结构。

## 未验项

- 检查机三台（windows-latest、ubuntu-latest、ubuntu-24.04-arm）首次实跑以本请求检查为准；发版后按规格包 tasks.md 第 8 项通知下游新承诺。
