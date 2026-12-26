# Tasks

> 本 change 等级：L3（主链路＋合同：调度器实现与对外合同 §3.7 行为承诺；不动 ABI 版本、生成器、派发与公平轮转规则）。门禁要件：合同先行、先红后绿的确定性回归用例、关键集成点真装配测试、独立复核、验证记录、核心源码指纹登记。
>
> 机制已由插桩时间线定案（见 design.md「机制定案」）；修复设计＝把 `execute()` 尾部的 busy／running／inflight 清除放进域锁。

## 1. 合同修订

- [x] `docs/design/dual-dll-abi.md` §3.7 新增承诺：同一模型内，异步推理的完成通知按执行完成顺序送达；范围限定为同一模型内已完成执行的请求（被替换与未执行即收口的不在承诺内）；注明行为收紧（兼容新增），不改 ABI 版本与既有签名语义；受影响接入说明句同步（不改全文）。

## 2. 实现修复

- [x] `crates/vision-ffi/src/inference/scheduler/execution.rs`：把 `execute()` 尾部对 `busy`／`state.running`／`inflight` 的清除放进域锁，使派发扫描对模型可用性的视图原子；逐处审计关闭／取消／换代路径上域锁外的同族写入并一并收口或记录不改原因；不改派发扫描与公平轮转规则；改前过 check-boundary。

## 3. Rust 并发回归用例（先红后绿）

- [x] 闸门占位＋两执行线程＋混槽排队，断言从头交替；修前在缺陷构建红、修后绿；随 `crates/vision-ffi` 现有测试组织，不引入真机或长跑依赖。

## 4. Python 检查脚本恢复强断言并压力验证

- [x] `scripts/sdk/test-scheduler.py` 撤销 #157 的子进程单线程装配，恢复默认线程数下两臂强顺序断言；默认线程＋4 核负载 300 轮零失败（对照修复前默认线程约 2.6% 复现）。

## 5. CHANGELOG

- [x] `CHANGELOG.md` Unreleased 增加条目：属行为收紧的缺陷修复——完成通知顺序按执行完成顺序送达（同一模型内），注明影响面与兼容性（不改 ABI）。

## 6. 核心源码指纹登记

- [x] `sdk-source-revisions.json` 按既有做法登记评审基线、变更前后指纹与原因（不覆盖原始 `sdk-source-manifest.json`）；check-boundary 全绿。

## 7. 验证记录与状态页

- [x] `docs/verification/` 新增本项验证记录（机制定案、先红后绿证据、300 轮压力统计、检查机对账）；`docs/RELEASE_STATUS.md` 同步实际验证状态。完成于请求 #159，证据见 `docs/verification/notification-order-20261226.md`。

## 8. 发版后通知下游

- [x] 发版时在发布说明与下游通知中写明新增的完成通知顺序承诺（行为变化，下游可依赖），列入发布 checklist 通知项。（2026-12-26 完成：随 v0.13.1 发布，发布页正文已写明完成通知顺序承诺；下游通知已送达 AIeng 项目，另两家下游会话离线、待上线补发。）
