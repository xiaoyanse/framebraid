# Project development workflow · 项目开发规范

Version 1.1 · 2026-12-03

## 事项与状态 / Tracking work

Use a repository Issue for each independently accepted outcome. Record its goal, acceptance criteria, dependencies and evidence. Track changing progress only in the private GitHub Project’s Status field. The team doing the work records responsibility when useful. Issue creation requires no personal assignee, and central intake leaves assignment to the team. Link the repository Issues for cross-repository work.

每项可独立验收的工作建一个 Issue，写明目标、验收条件、依赖和证据。Project 的 Status 是动态进度的唯一记录处。实际开发团队按需记录负责人，建单可以留空，无需指派个人，统一登记方把指派交给开发团队。跨仓工作关联各仓独立可验收的 Issue，各仓分别按自己的验收结果关账。

| Status | 进入条件                                   |
| ------ | ------------------------------------------ |
| 待核实 | 尚需确认现象、范围或复现条件               |
| 待决策 | 等待范围、方案或授权决定                   |
| 待排期 | 范围已明确，等待排期或认领                 |
| 进行中 | 已获实施授权并已开始                       |
| 等条件 | 已记录依赖与恢复条件                       |
| 已暂停 | 有明确暂停决定，记录恢复条件               |
| 待验收 | 实现已交付，仍有约定的验收项               |
| 已完成 | 验收条件满足，已记录结果和证据，关闭 Issue |

关闭重复、取消或过期事项时标明原因。重开时核对 Project 状态和验收条件。建 Issue、加看板、排期、认领或自动化标记均须遵循现行授权。

## 规格与设计 / Specifications and design

For a small change, use an Issue and a linked PR. For complex work, reuse the project’s existing specification first and link it from the Issue. Projects that already use OpenSpec follow their own OpenSpec process. Other projects record the design in their repository.

小改用 Issue 和关联 PR。复杂工作先复用并按需补充项目已有规格，再从 Issue 链接。已采用 OpenSpec 的项目遵守本仓 OpenSpec 流程，其余项目在本仓记录设计。

## 分支与验收 / Pull requests and acceptance

Create a scoped working branch. Link the Issue in the PR and record the change, validation commands/results and outstanding acceptance. Use closing keywords only if merging satisfies the entire Issue. Keep customer data and credentials out of public Issues, attachments, CI logs and PRs. Report customer-specific details in an appropriately restricted repository.

本地阶段保存、推工作分支、开 PR、更新 Project、合并和发布分别遵守仓库及用户授权。正常集成经 PR；要求保留祖先关系的仓采用 merge commit。每仓在贡献说明列实际验证命令、所需环境、合并权限和发布入口。以本次候选提交的验证为准；缺少硬件、模型或现场条件时记录缺项。有剩余验收用 Refs 引用，留 Issue 打开。需独立审批的标签、发布、部署和现场操作继续按原规则执行。

## 规范与迁移 / Adoption

Keep design decisions, applicable specifications, test evidence and release contracts under version control. The Issue links to them. A private Project does not change the visibility of its source Issue or PR.

已接管事项的动态进度只更新 Project 的 Status，Issue 保留范围、验收和证据，PR 记录变更与验证。迁移旧项时保留原编号、状态、已有责任信息、授权和证据链接，先检查重复项，再登记旧编号到 Issue 的映射。逐项对账后切换入口，未完成映射前继续执行原登记方式。历史已结项可保留原处。

新仓接入时在 CONTRIBUTING.md 链接本规范，写明默认分支、验证入口、公开范围、授权和项目例外。开通 Issues，核对 Project 写权限和可用检查，用一个真实事项验证从登记到验收关闭。共享规范由 PM 维护源统一更新，同版本正文保持一致；仓内差异写在贡献说明中。
