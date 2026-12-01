# 执行池丢唤醒修复验证记录（2026-12-02）

来源：AM-RT 宿主线交接单（BL-010；AM-RT 仓 `docs/handoffs/video-sdk-executor-lost-wakeup-2026-12-02.md`，根因记录 `docs/verification/verification-capacity-stall-root-cause-2026-12-01.md`）。缺陷在 `crates/vision/src/executor.rs` 的 `Lease::drop`；v0.8.3、v0.8.4 与主干的该文件相同，三处都受影响。发布去向：维护版 v0.8.5（基于 v0.8.3，不含 0.8.4），主干同一修复随后续版本。

## 结论

- **机制**：等待线程在池锁内查「轮到我了吗」（`available()` 读槽的 busy 位），没轮到就 `cv.wait_timeout`。原 `Lease::drop` 在池锁外 `set_busy(false)` 再 `notify_all()`。使用方先释放 `UsageGuard`（出账并 `notify_all`）后释放 `Lease` 时，第一次通知惊醒全部等待线程，排头见名额仍忙、让位睡回；几微秒后的第二次通知若落在排头「已查过条件、尚未睡下」的窗口就丢失，其余线程按公平规则让位，整条队列睡到排头票据截止。
- **修法**：`Lease::drop` 改为在池锁内清忙碌位、刷新使用时刻、摘除退役槽，解锁后再 `notify_all`；锁中毒时回退为锁外清忙碌位。锁序「池锁 → 名额 `last_used`」与回收器同序。
- **影响面**：仅 Rust `am-vision` crate 的执行池。公开接口、C ABI、布局、生成物零变化（`freeze-abi --check` 冻结 11 工件零漂移）。本仓 DLL 侧不引用执行池（全仓检索 `FairExecutor`/`FairSlot` 只命中 executor.rs 自身与 lib.rs 再导出）。

## 回归用例与读数

用例 `executor::tests::guard_first_release_never_strands_head_waiter`（定版时位于 executor.rs 测试模块；主干自 2026-12-02 起迁至 `executor/tests.rs`，用例名不变，见[后续记录](sdk-executor-followup-20261202.md)）：8 线程抢同一键、先守卫后租约释放、持租约 2 毫秒、截止 2 秒、总时长 4 秒；断言等满截止次数为 0、放行次数大于 500。行为计数型，不是计时基准。

| 轮次 | 退出码 | 等满截止 | 放行 |
| --- | --- | --- | --- |
| 修前 1～5 | 101（断言失败） | 8 / 13 / 7 / 8 / 6 | 77 / 17 / 42 / 60 / 72 |
| 修后 1～7（5 轮常规 + 删诊断行后 2 轮） | 0 | 0 | 下限断言通过 |
| 修后诊断读数 1～3 | 0 | 0 | 1610 / 1603 / 1588 |
| PM 复跑 | 0 | 0 | 下限断言通过 |

修后诊断读数来自带临时 `eprintln!` 的同一用例（`--nocapture`）；诊断行测完即删，交付 diff 不含打印语句。

## 门禁（重定向后单独取码，主干工作区）

| 门 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo test -p am-vision --lib` | 0，138 通过 / 0 失败 / 25 忽略（忽略项为环境门真机夹具） |
| `node scripts/sdk/freeze-abi.mjs --check` | 0，frozen 11 |
| `node scripts/sdk/check-boundary.mjs` | 1，预存且与本修复无关：`crates/camera-ffi/Cargo.toml` 自 0b8b0c5（2026-11-22，image 开发依赖增 png 特性）后未登记 `sdk-source-revisions.json`，工作区对该文件零改动；另行登记 |

## 使用方注意事项

- `Lease::drop` 现在会取池锁。调用方不得在 `state()` 闭包里释放租约（标准库互斥锁不可重入）；释放租约时不要持有池锁持有路径可能等待的锁——持锁路径只调用 `FairSlot` 原语与 `make` 回调。
- 释放次序（先守卫或先租约）不再影响正确性。
- 宿主侧只读核对（AM-RT `crates/app-core/src`）：`infer_budgeted_inner` 作用域末尾先守卫后租约，函数尾不持宿主锁；`evict` 在 `retire()` 返回后显式 `drop(lease)`；显卡会话池只有一条线程取名额；各处 `state()` 闭包内均不释放租约。
- 独立复核（静态，未锚定 PM 结论）：丢唤醒机制与修法均成立；全部持池锁路径无锁序环，`Lease::drop` 新增阻塞的上界是持锁者在 `make` 回调内的耗时（宿主两条路径毫秒级以内）；无致命/警告级问题。建议级三项登记：①回归用例属概率型 soak，整机冻结超过 2 秒时可能误红，计时读数以安静机器为准；②退役槽摘除路径无新增回归（既有 `shutdown_rejects_new_and_evicts_slots` 松散覆盖）；③宿主侧 `acquire_without_evict` 持 `acquiring` 跨阻塞取名额属延迟耦合而非死锁，归 AM-RT 线备查。

## 未验与边界

- 整链验证（24 路修后实测）由 AM-RT 线用补丁标签执行，结果由其登记。
- 真机 ignored 套件未在本修复上复跑：改动不进 DLL，DLL 行为沿用 v0.8.3 发版记录。
- `executor.rs` 由 590 行增至 640 行，超过 500 行模块化信号线（修复前已超）。补丁保持最小改动，测试模块拆分登记为后续项。

## 证据位置

`.local/tests/executor-lost-wakeup-20261202-010113-510/`（红绿与门禁日志 21 份；`pm-verify/` 为 PM 复跑）。
