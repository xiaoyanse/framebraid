# Tasks

> 本 change 等级：L1（配置/工具类：检查工作流、测试装配与文档；不动业务代码、公开接口、ABI、运行库二进制、生成物与既有快速检查标准）。门禁要件：每批「改前/改后在检查环境实际运行的用例数」对照留证、工作流真实运行证据（退出码直取）、连续 5 次定时运行稳定后才升合入前必过、中英文文档与 CONTRIBUTING 同步。
>
> 每批独立验收、独立升格；批内任何用例迁不动（许可、平台、超时）就近登记原因并留在原执行渠道，不算完成。

## 1. 第一批：Rust 被忽略用例（只差运行库/样本/模型）

- [x] 盘点 131 条 `#[ignore]` 用例，逐条归类：a) 只差 FFmpeg/ORT CPU 运行库；b) 只差样本（可合成替代）；c) 只差模型（可合成/轻量模型替代）；d) 需 GPU/真机（`AM_RT_ORT_GPU_LIBRARY` 等，留设备）；e) 依赖本机照片夹具（`FB_ROI_PHOTOS`/`FB_AI_PHOTOS`）。产出归类清单（用例名→类别→处置）。（2026-12-25 完成：实施期复核实际总数 136 条＝相机侧 72＋推理侧 64；相机侧 a49/d11/f8/g4，推理侧 a17/c9/d27/e2/f7/g1/待定1；归类清单见集成检查清单头注与 `scripts/sdk/ci-gates/README.md`）
- [x] 检查装配：集成检查工作流内下载 FFmpeg（LGPL 共享档）与 ONNX Runtime CPU 档公开构建，哈希核对后经既有环境变量装载；来源/版本/许可/哈希登记进许可登记文件。（2026-12-25 完成：`.github/workflows/ci-integration.yml`＋`fetch-ci-runtime-ffmpeg.py`/`fetch-ci-runtime-ort.py`，登记统一进 `docs/RUNTIME-LICENSING.md`；FFmpeg 取公开构建项目不可变快照标签，ORT 取 PyPI 官方轮子 1.24.4）
- [x] 样本与模型的合成生成步落地到检查工作流（检查机现场产出、不落仓、不提交）；a/b/c 类用例解除忽略或由检查注入环境变量，断言零改动。（2026-12-25 完成：`generate-camera-samples.py`/`prepare-tier1-fixtures.py` 检查机现场生成；按精确测试名注入环境变量实跑，源码与忽略标记零改动）
- [x] 改前/改后对照：记录装配前检查环境实际运行的用例数与装配后新增运行数（跳过→实跑），留证入验证记录；定向复跑被解除用例确认绿。（2026-12-25 完成：改前 59 条在检查环境实跑 0 条；改后 Windows 与 Ubuntu 各实跑 59 条（推理 10＋相机解码 42＋编码 7），证据见 [集成检查运行记录](https://github.com/xiaoyanse/framebraid/actions/runs/51780078205) 与验证记录 `docs/verification/ci-migration-batch1-20261225.md`）
- [ ] 第一批升格：连续 5 次定时运行零偶发失败后设为合入前必过，登记升格日期与运行记录。
  - 定时运行计数 0/5（2026-12-25），从下一次每晚定时开始计。

## 2. 第二批：DLL 级 Python 集成脚本

- [x] 盘点 `scripts/sdk/` 的 63 个 `test-*.py` 与 2 个 `check-*.py`，按「检查内可出正式版 DLL 且不需要 GPU/真机」分类；产出脚本清单（脚本→可迁/留设备→依赖项）。（2026-12-26 完成：实施期复核实际 66 个脚本；可迁 47 条入 `scripts/sdk/ci-gates/python-tier1.txt`（7 段）＋2 条待定段，分类与依赖见清单头注与 `scripts/sdk/ci-gates/README.md`；其余留设备或需服务编排等渠道）
- [x] 集成检查内按发布口径构建 `am_capture`/`am_vision` 正式版 DLL（shared-frames 口径），脚本经既有装载入口指向检查内 DLL 运行；可迁脚本进入集成检查。（2026-12-26 完成：`ci-integration.yml` Windows 作业新增三步——检查内出发布版双 DLL、`prepare-python-fixtures.py` 生成夹具与配方、`run-python-gates.py` 跑清单；Linux 作业本批不跑；经请求 #143 合入，合并提交 `ce15c35`）
- [ ] 改前/改后对照（检查环境实跑脚本数），留证；连续 5 次定时稳定后升为合入前必过并登记。
  - 改前/改后对照已完成：改前检查环境实跑 0 条 → 改后 Windows 作业实跑 47 条（首跑 43 过、四处红修正后全绿），证据见验证记录 `docs/verification/ci-migration-batch2-20261226.md`；升格未完成：定时运行计数 0/5（2026-12-26），从每晚定时开始计。

## 3. 第三批：平台扩展

- [x] Linux ARM64 免费检查机：编译通过 + CPU 用例（FFmpeg/ORT CPU 同批一装配）跑通；改前（0）/改后（实跑数）对照留证。（2026-12-26 已合入：矩阵第三台 ubuntu-24.04-arm 首跑全绿——五份 Rust 门清单 72 条＋ORT/OpenVINO/FFmpeg 取件与夹具生成，合并提交 `d2c8270`，证据见 `docs/verification/ci-arm64-runner-20261226.md`；Python 门 Linux 四步与 MediaMTX 取件按架构限定跳过，ARM64 上 Python 门为第二小步。）
- [x] Android arm64 交叉编译检查任务通过；不做设备端运行，登记口径。（2026-12-26 已合入：check 级 `cargo check --workspace --target aarch64-linux-android --locked`，不引 NDK、不链接、只查默认特性，检查内证据非发布门，合并提交 `a3ca014`，证据见 `docs/verification/ci-android-check-20261226.md`。）
- [ ] 稳定性轮次与升格同判据（连续 5 次定时零偶发）。当前计数 1/5：首次定时集成运行全绿（运行 [51938458494](https://github.com/xiaoyanse/framebraid/actions/runs/51938458494)，2026-12-26T11:03:17Z；较原定 04:23 UTC 延迟约 6.5 小时属平台调度延迟，按实跑时刻起算）。请求检查中记录一条调度顺序偶发红（`test-scheduler.py` 完成顺序断言，同轮其他请求同条绿，仅重跑失败作业一次即绿）；已定位为多执行线程下完成登记顺序的偶发对换，登记为议题 #156，检查脚本已固定单推理线程消除偶发，强断言不变，不重复计数。

## 4. 触发分层与文档

- [x] 集成检查工作流触发固化：合入主干前（PR 指向主干）+ 每晚定时各一次；现有 `ci.yml` 步骤与标准逐项不动（diff 对照留证）。（2026-12-26 完成：`ci-integration.yml` 的 `on:` 为 `pull_request`(main)＋`schedule` 每日 04:23 UTC＋`workflow_dispatch`；`ci.yml` 末次改动 `cef39ad` 早于本 change 开工，全程零触碰、零差异）
- [x] 文档同步：`CONTRIBUTING.md`（检查结构与本地等价跑法）、双语 README 检查说明段、`docs/RELEASE_STATUS.md` 验证口径（自动检查覆盖范围与设备/计时留渠口径）；中英文一致核对。（2026-12-26 完成：CONTRIBUTING 集成检查段与双语 README 检查说明段补 Python 脚本门一句并中英文一致核对；RELEASE_STATUS 增第一批与第二批两条记录；验证记录见 `docs/verification/ci-migration-batch1-20261225.md` 与 `docs/verification/ci-migration-batch2-20261226.md`）
