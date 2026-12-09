# Linux x86_64 解码基线计时一次性 CI 取证（v0.10.0，2026-12-09）

> 决策依据（决策人 2026-12-09 原话）：「这个你是不是可以考虑使用 github 的 action 用 CI 来做一次性测试 我这边没有环境提供给你 注意 是一次性测试」。
>
> **环境声明：GitHub 托管运行器为共享虚拟机，本读数为一次性实测、按参考值口径登记，不冒充专用测量环境；判据未放宽。**

## 1. 取证对象与入口

- 受测提交：v0.10.0 底层提交 `7620eed18d7d2d5ddd75ab4bc2e358957fe9b50e`（两轮运行器均 `git rev-parse HEAD` 实读核对，输入 `ref=v0.10.0`）。
- 工作流 `.github/workflows/linux-x64-baseline-timing.yml`：仅 `workflow_dispatch` 手动触发、不入常规持续集成门禁；基线版随请求 #74 合并（合并提交 `539630a26ac6c98cd98e764d121d3427bae30088`），修正版随请求 #75 合并（合并提交 `96a2df64b9c9990d0b81f1b11f2a451a6c12b180`，三持续集成作业全过：ABI 1m22s、ubuntu 2m15s、windows 5m17s）。
- 共两次运行（首轮＋修正后复跑各一次，此后不再触发）；证据分别留档 `.local/evidence/issue44-ci-timing-20261209/` 与 `.local/evidence/issue44-ci-timing-rerun-20261209/`（工件全量：逐脚本日志、逐脚本前后 `/proc/loadavg`、退出码清单、结果 JSON、环境实录）。

## 2. 首轮（run 48331262161，2026-12-09T15:02:28Z，作业 1m29s，failure）

- 成功段：检出 v0.10.0（HEAD=`7620eed…`）；两件 Linux x86_64 运行库发布件（解码档 `90f4f06f…`、ONNX CPU 档 `e882dc7d…`）从发布页下载并在运行器上 SHA-256 对表通过（与 v0.10.0 发版记录附件表登记值逐字节一致）；发布提交冷构建（与持续集成 Linux 作业同形命令）退出码 0；绑定装载与 MJPEG 两场景过（读数与复跑轮一致，见 §4）。
- 失败段与根因：六个引用抓图夹具的脚本（decode、capture_cadence、lanes、budget_4k、cadence、fault_observability）导入即失败——夹具模块 `scripts/sdk/test-camera-capture.py` 在类定义时即调 `fixture_image()`（`:39-40`），其 `:35` 经 `subprocess` 调 **ffmpeg 命令行工具**，运行器无此命令（逐份日志各恰好一处 `FileNotFoundError: 'ffmpeg'`）。属环境问题，非判据问题。
- 修正（请求 #75，+22/−2）：①夹具图改走仓内登记的远端模式 `AM_SDK_TEST_JPEG`（`test-camera-capture.py:32-34`；`sdk/README.md` 明载 64×48 红 JPEG 替代口径）——工作流用 cv2 预生成并设环境变量；②测量环境钉版对齐基线记录环境（依据 `.local/tests/x86-record-b1`、`x86-record-b2` 两轮 `00-env.txt` 登记：Python 3.11.2／numpy 1.24.2／cv2 4.6.0）——`setup-python` 钉 3.11、`numpy==1.24.2`、`opencv-python-headless==4.6.0.66`；③环境记录步加夹具图哈希一行。不改产品代码、不改基线脚本、不改门限。

## 3. 复跑（run 48334953347，2026-12-09，workflow_dispatch、默认 ref=v0.10.0）

运行器环境实录（`timing-env.txt`）：

| 项 | 读数 |
|---|---|
| 系统 | Linux runnervm5g69j 7.0.0-1020-azure，x86_64，glibc 2.43 |
| CPU | AMD EPYC 9V45 96-Core（运行器分配 4 核；与首轮 Xeon Platinum 8370C 不同型，共享池波动实例） |
| 内存 | 15 GiB（可用 14 GiB）＋3 GiB swap |
| 负载 | before `0.37 0.13 0.04`／after `1.68 0.71 0.26`（`/proc/loadavg`） |
| 软件栈 | Python 3.11.18、numpy 1.24.2、cv2 4.6.0、cargo/rustc 1.97.1 |
| 检出 | `ref=v0.10.0` → HEAD=`7620eed18d7d…`（全哈希实读） |

环境对齐实证：**decode 输入摘要断言通过**——运行器日志 `[input] fixture sha256 与 recorded.json 一致`，钉版环境把两档确定性 JPEG 的 SHA-256（`ba5d54b6…` 1440p、`b9ef4c5c…` 2160p）逐字节复现到与 `recorded.linux-x64.json` 登记值一致；夹具替代图（64×48 红 JPEG）SHA-256 `34d0533a…` 留档。

## 4. 复跑逐项读数（八脚本，退出码 `exit-codes.txt` 实录）

| # | 脚本 | 退出码 | 判定 |
|---|---|---|---|
| 1 | baseline_decode（解码基线，对照 `recorded.linux-x64.json`） | 1 | **超限**（cv 臂 1440p，见 §5） |
| 2 | baseline_capture_cadence（节拍基线，对照同记录） | 0 | 过 |
| 3 | baseline_lanes（多路线性度基线，对照同记录） | 0 | 过 |
| 4 | scenario_binding_load（绑定装载） | 0 | 过 |
| 5 | scenario_budget_4k（4K 帧预算） | 0 | 过 |
| 6 | scenario_cadence（节拍场景） | 0 | 过 |
| 7 | scenario_fault_observability（故障可观测） | 0 | 过 |
| 8 | scenario_mjpeg_stream（流与断流重连） | 0 | 过 |

逐项读数（结果 JSON 原文转录）：

- **capture_cadence**：目标 100ms，窗口 5s，GET 50 次／帧 50 帧（期望 50.0）；间隔 p50=100.0ms、p95=100.03ms；p50 偏差 0.0%；gets_ratio=1.0、frames_ratio=1.0。
- **lanes**：窗口 4s；总吞吐 1 路 50.2fps → 2 路 100.5fps（ratio2=2.00）→ 4 路 200.2fps（ratio4=3.99）；每路 50.0～50.2fps，线性度断言过。
- **binding_load**：camera 登记 104 符号解析 104、vision 登记 67 解析 67、缺符号 0；两库 ABI 读回 **131074＝C ABI 2.2**。
- **budget_4k**：帧预算 100,663,296B（96 MiB）；1440p 103,272B、2160p 189,328B 在预算内；6.27MB 超载样本被干净拒绝（`sdk.resourceExhausted`）。
- **cadence**：目标 100ms、窗口 3s；gets_ratio=1.033、frames_ratio=1.133，断言过。
- **fault_observability**：http_500 → RECONNECT_WAIT（fault=network、捕获错误码 506）→ 恢复 LIVE；bad_payload → RECONNECT_WAIT（network、509）→ 恢复 LIVE；代次序列正常。
- **mjpeg_stream**：订阅送达 2 帧（generation 1、LIVE）；断流重连 3 帧（generation 2、reconnected=true）。

## 5. decode 判定（照实登记，判据未放宽）

对照基线：`scripts/sdk/baselines/recorded.linux-x64.json`（2026-12-03 记录；1440p sdk 5.662ms／cv 8.188ms，2160p sdk 10.458ms／cv 16.887ms；容差 max(25%, 2ms)）。

| 档位 | 臂 | 实测 p50 | 基线 p50 | 漂移 | 判定 |
|---|---|---|---|---|---|
| 1440p | sdk | 容差内（值未落盘，见注） | 5.662ms | 区间 [−2.0, +2.0]ms 内 | 过 |
| 1440p | cv | **12.49ms** | 8.188ms | **+4.302ms** | **超限**（容差 2.047ms） |
| 2160p | — | 未执行 | sdk 10.458／cv 16.887ms | — | 断言在 1440p cv 臂中止，脚本按首个违例档终止 |

注：脚本先断言 sdk 臂、后断言 cv 臂，全部通过后才打印该档读数——本轮中止于 1440p cv 臂断言，故 sdk-1440 只能登记「容差内」（实测值未落盘，区间由断言上界反推：|p50−5.662| ≤ 2.0ms），2160p 未及测量。属脚本设计的取证粒度，不作补测（一次性口径，不再触发）。

定性：输入摘要已逐字节复现（§3），测量条件与记录环境可比；超限出现在 **OpenCV `cv2.imdecode` 对照臂**（+52.5%），SDK 抓图解码臂容差内。共享虚拟机的 CPU／内存带宽与记录容器（x86-record-b 系列，WSL2 容器）不可比，属**测量环境差异**，不是产品回归；SDK 臂过容差与节拍／多路两条基线断言全过（§4 第 2、3 项）相互印证。判据与门限未动。

## 6. 结论清单

**已取证**：v0.10.0 Linux x86_64 库在标准 Ubuntu 运行器（glibc 2.43）上——发布件哈希逐字节对表、发布提交冷构建、104/67 符号装载＋ABI 131074、4K 帧预算与干净拒绝、节拍基线（偏差 0.0%）、多路线性度（ratio 3.99/4）、故障分类与恢复、MJPEG 断流重连，全部退出码 0；decode 输入摘要复现、SDK 臂容差内；八脚本逐项退出码在案。

**未取证**：decode 1440p SDK 臂精确值（断言粒度所限，仅有容差内区间）与 2160p 两臂数值（断言中止未及）——一次性口径不再补测；共享虚拟机不构成安静计时环境，计时读数一律按参考值口径。

## 7. 登记落位

1. `docs/RELEASE_STATUS.md` 两处句末追加——随本记录同批落位。
2. 议题 #44 关闭评论——随本记录落位后发布，议题随之关闭。
3. 本记录落位 `docs/verification/`——随本登记批提交。
