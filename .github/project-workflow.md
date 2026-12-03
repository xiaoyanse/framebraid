# Project development workflow · 项目开发规范

Version 1.0 · 2026-12-03

## 事项与状态 / Tracking work

Use a repository Issue for each independently accepted outcome. Record the goal, owner, acceptance criteria, dependencies and evidence. Use a private Project to track status across repositories. A cross-repository delivery has one accountable owner and linked Issues for independently deliverable work.

每项可独立验收的工作建一个 Issue。写明目标、负责人、验收条件、依赖和证据。Project 的 Status 记录进度，可按仓库、负责人或状态查看。跨仓交付指定一个总负责人；各仓的修复、发布基线和下游接入分别关联，不以一仓合并替其他仓销号。

| Status | 进入条件                                   |
| ------ | ------------------------------------------ |
| 待核实 | 尚需确认现象、范围或复现条件               |
| 待决策 | 等待范围、方案或授权决定                   |
| 待排期 | 范围已明确，等待排期或认领                 |
| 进行中 | 已获实施授权，有负责人且已开始             |
| 等条件 | 已记录依赖、恢复条件与跟进人               |
| 已暂停 | 有明确暂停决定，记录恢复条件               |
| 待验收 | 实现已交付，仍有约定的验收项               |
| 已完成 | 验收条件满足，已记录结果和证据，关闭 Issue |

关闭重复、取消或过期事项时标明原因。重开时检查负责人和状态。建 Issue、加看板、排期、认领或自动化标记均须遵循现行授权。

## 分支与验收 / Pull requests and acceptance

Create a scoped working branch. Link the Issue in the PR and record the change, validation commands/results and outstanding acceptance. Use closing keywords only if merging satisfies the entire Issue. Keep customer data and credentials out of public Issues, attachments, CI logs and PRs. Report customer-specific details in an appropriately restricted repository.

本地阶段保存、推工作分支、开 PR、更新 Project、合并和发布分别遵守仓库及用户授权。正常集成经 PR；要求保留祖先关系的仓采用 merge commit。每仓在贡献说明列实际验证命令、所需环境、合并权限和发布入口。以本次候选提交的验证为准；缺少硬件、模型或现场条件时记录缺项。有剩余验收用 Refs 引用，留 Issue 打开。需独立审批的标签、发布、部署和现场操作继续按原规则执行。

## 规范与迁移 / Adoption

Keep design decisions, OpenSpec artifacts, test evidence and release contracts under version control. The Issue links to them. A private Project does not change the visibility of its source Issue or PR.

已接管事项的进度只更新 GitHub。迁移旧项时保留原编号、状态、负责人、授权和证据链接；登记旧编号到 Issue 的映射，先检查重复项。逐项对账后切换入口，未完成映射前继续执行原登记方式。历史已结项可保留原处。

新仓接入时在 CONTRIBUTING.md 链接本规范，写明默认分支、验证入口、公开范围、授权和项目例外。开通 Issues，核对 Project 写权限和可用检查，用一个真实事项验证从认领到关闭。共享规范由 PM 维护源统一更新，同版本正文保持一致；仓内差异写在贡献说明中。
