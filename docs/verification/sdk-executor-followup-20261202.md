# 执行池测试拆分与租约释放回归补齐验证记录（2026-12-02）

来源：决策人 2026-12-02 裁定的两个后续项——执行池测试模块拆分、退役槽摘除路径补回归。实现提交 `2479c5f`（含来源修订登记）；本文与变更记录随其后一笔提交。改动性质：仅测试。`crates/vision/src/executor.rs` 的实现段逐行未动，公开接口、C ABI、布局、生成物、制品零变化（`freeze-abi --check` 冻结 11 工件零漂移）。

## 结论

- 拆分成立：内联测试模块原样迁出到 `executor/tests.rs`，executor.rs 由 640 行降到 398 行；用例名与路径 `executor::tests::*` 不变。
- 三条回归用例逐条经变异证伪：改坏所守护的那一行即红，还原即绿。
- 门禁全绿（真实退出码）：fmt、clippy、`cargo test -p am-vision --lib` 141 通过 / 0 失败 / 25 忽略，以及来源指纹、文档覆盖、零值语义、ABI 冻结、绑定覆盖、许可清单六项静态检查。

## 改动

| 文件 | 变化 |
| --- | --- |
| `crates/vision/src/executor.rs` | 640 → 398 行。唯一改动是删去内联测试模块、改为 `#[cfg(test)] mod tests;`；实现段（第 1～396 行）与改动前逐行一致 |
| `crates/vision/src/executor/tests.rs`（新建，327 行） | 原 8 条用例、`Dummy` 夹具与两个辅助函数原样迁出（与原文逐行比对，仅 rustfmt 把一处 `match` 头并回一行）；新增 3 条回归用例 |
| `sdk-source-revisions.json` | `executor.rs` 指纹更新并在原因后追加本次修订；`executor/tests.rs` 以 `previousSha256: null` 新登记 |

## 新增回归用例

| 用例 | 守护的路径 | 断言要点 | 变异证伪 |
| --- | --- | --- | --- |
| `lease_drop_removes_retired_slot_and_next_acquire_rebuilds` | `Lease::drop` 里的退役槽摘除 | 租约在途时槽被标记退役，归还后旧槽不忙、池内不再有该键；同键再入拿到未退役的新槽 | 删去 `p.slots.remove(&self.key);` → 红（退出码 101，断言「退役旧槽归还后应从池内摘除」不成立）；还原 → 绿 |
| `lease_drop_spares_replacement_slot_mapped_to_same_key` | 摘除前的同槽核对（`Arc::ptr_eq`） | 池内同键已换成另一槽时，归还旧租约不误摘新槽 | 改成退役即无条件摘除 → 红；还原 → 绿 |
| `lease_drop_clears_busy_when_pool_lock_poisoned` | 池锁中毒时的锁外回退 | 归还不 panic、清忙位、刷新使用时刻；中毒后 `state()` 返回 None | 删去 else 回退分支 → 红（断言「锁中毒回退路径应清除忙碌位」不成立）；还原 → 绿 |

第三条用例的「刷新使用时刻」以归还前记下的时刻点比较，不依赖时间余量。变异只存在于证伪过程，交付改动中无残留（实现段与改动前逐行一致）。

## 门禁读数（重定向后单独取码）

| 门 | 实施侧 | 主会话复跑 |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | 0 |
| `cargo clippy -p am-vision --all-targets -- -D warnings` | 0 | 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 未跑 | 0 |
| `cargo test -p am-vision --lib` | 0：141 通过 / 0 失败 / 25 忽略 | 0：141 / 0 / 25 |
| 三条新用例（过滤器连跑） | — | 3 轮均 0 |
| `guard_first_release_never_strands_head_waiter` | 连跑 5 轮均 0 | 连跑 3 轮均 0 |
| `check-boundary` | — | 0（313 受控源 / 13 豁免） |
| `check-doc-coverage` / `check-zero-semantics` / `freeze-abi --check` / `check-bindings --check` | — | 0 / 0 / 0（frozen 11）/ 0 |
| `collect-rust-licenses.py --check` | — | 0（149 包） |

主会话复跑前先确认机器安静（无其它会话的编译在跑）；丢唤醒用例属计时敏感类，读数以安静机器为准。

## 文档同步核对

CHANGELOG Unreleased 已记。双语 README、`sdk/INTEGRATION.md`、示例、`docs/SUPPORT.md` 不适用（无公开能力变化）。[执行池修复记录](sdk-executor-lost-wakeup-20261202.md)里的用例名不变，位置改为 `executor/tests.rs`，已在该记录补一句指引。

## 未验与边界

- 工作区其余测试（相机库等）未复跑：改动只在 am-vision 的测试代码。
- 真机 ignored 套件未跑：与改动无关。
- 维护版 v0.8.5 不含本批（基于 v0.8.3）。

## 证据位置

`.local/evidence/sdk-v085-release-20261202/executor-followup/`（本地，不入库）：实施侧 `fmt-check.log`、`clippy.log`、`test-lib.log`、`test-list.log`、`mutation-{a,b,c}-{red,green}.log`、`wake-run-{1..5}.log`；主会话侧 `pm-fmt.log`、`pm-clippy.log`、`pm-clippy-workspace.log`、`pm-test-lib.log`、`pm-lease-x{1..3}.log`、`pm-wake-x{1..3}.log`、`pm-rerun.txt`、`pm-boundary.txt`、`pm-{doccov,zero,freeze,bindings,licenses}.txt`、`pm-ledger-diff.json`。
