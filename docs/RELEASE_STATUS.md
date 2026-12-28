# Release status / 交付状态

2026-12-28 · [v0.13.2](https://github.com/xiaoyanse/framebraid/releases/tag/v0.13.2) 已发布（2026-12-28T18:40:01Z 发布，[发布跟踪 #203](https://github.com/xiaoyanse/framebraid/issues/203)，C ABI 2.3 不变）：纳入 #178 档案样本哈希重冻（四类推理档案的样本校验哈希重新冻结，合同 §4.2 换版记录留档旧值，重冻后随源码包的测试夹具可按哈希配对，对运行时行为无影响）与 #164 合同 §5.4 澄清（模型销毁的重试语义）；分发范围沿用 v0.13.1：14 件附件，安卓不随版，运行库配方未变。真硬件解码的设备段本版未测。附注标签对象 `c1c39acf2f7d61a4022f91ae6b105f13d8a07f6d`，受验提交 `eba474ef6b6f86a47f010b6257a401fd72a500f3`（合并请求 #206，含定版提交 9c012eb）。首次按发布清单「发版门主路径」发布：三平台门禁经发版候选工作流在托管检查机完成（Windows x64 38 过 1 跳 0 失败，Linux x64 与 ARM64 各 39 过 0 失败；两道计时门按 CI 参考记录判定（解码基线门为配对判定）），14 件哈希三平台对表一致，两次作废／暂缓的候选如实登记；发版补充检查（请求 #209）八项：通过 7、环境无法证明 1、失败 0。结论见[验证记录](verification/v0132-release-20261228.md)。

2026-12-28 · 发版门主路径切换为发版候选工作流（议题 #173）：三平台构建、打包 14 件附件并逐件核哈希、三平台逐门检查（含两道计时门按托管检查机参考记录判定）与汇总总结论均可在托管检查机完成；CI 只做到汇总为止，不打标签、不改发布页、不通知下游。发布件归属口径：日常检查在检查机上构建的库不是发布件，发版候选工作流打包产出的件才是发布件，「发布件＝受验件」由哈希等式保证。计时参考记录与验证记录见 [ci-timing-reference-records-20261228](verification/ci-timing-reference-records-20261228.md)；本地开发机发版门（`recorded*.json` 系）保持不变，作备用路径。三平台全量演练通过（[运行 52183123901](https://github.com/xiaoyanse/framebraid/actions/runs/52183123901) 与[主干回归 52184836971](https://github.com/xiaoyanse/framebraid/actions/runs/52184836971)，八作业全绿；Windows x64 通过 38、跳过 1、失败 0，Linux x64 与 Linux ARM64 各通过 39、跳过 0、失败 0）。


2026-12-27 · 解码性能基线专项复验完成（受测对象 v0.13.1 发布件；[验证记录](verification/decode-baseline-162-20261227.md)，议题 #162 已关闭）：三平台 SDK 解码臂无回退，判据未放宽、基线记录未改；OpenCV 对照臂在 Actions 共享运行器偏慢记为已知限制（测量环境与记录环境不可比，与 SDK 版本无关）。此前 v0.13.1 段「解码性能基线复验本版单次暂停、不顺延（专项复验另立议题 #162 跟踪）」由此收口。

2026-12-26 · [v0.13.1](https://github.com/xiaoyanse/framebraid/releases/tag/v0.13.1) 已发布（2026-12-26T14:27:05Z，[发布跟踪 #161](https://github.com/xiaoyanse/framebraid/issues/161)，C ABI 2.3 不变）：纳入 #156 调度竞态修复（同一模型内完成通知按执行完成顺序送达，合同 §3.7 行为收紧、兼容新增）；分发范围沿用 v0.13.0：14 件附件，安卓不随版，运行库配方未变。解码性能基线复验本版单次暂停、不顺延（专项复验另立议题 #162 跟踪）。附注标签对象 `238909addc3f642108c211f4d5b02f11c37c8c43`，受验提交 `29ae08f54e9ef839831440bfb5bf71879ca19085`（合并请求 #163）。三平台发布门均在定版检出独立克隆上通过（Windows x64 clippy 零告警、测试 765 过；Linux x64 执行的 36 门全过；Linux ARM64 设备 36 门全过），附件草稿与正式两轮回验 14/14，回验结论见[验证记录](verification/v0131-release-20261226.md)。

2026-12-26 · 议题 #156 完成通知顺序竞态已修、已随 v0.13.1 发布：合同 §3.7 新增「同一模型内完成通知按执行完成顺序送达」（行为收紧、兼容新增、不改 ABI）；调度器三处清除收进域锁，Rust 回归门先红后绿并加入 vision-tier1（10→11 条），Python 门恢复默认线程强断言（100＋200 轮零失败）。详见[验证记录](verification/notification-order-20261226.md)。

2026-12-26 · #130 测试迁入自动检查第三批（平台扩展）与流媒体回环已合入（#149、#150、#151、#152、#153、#154）：流媒体回环 7 条 Python 门全部接入（Windows 57 条 / Linux 51 条，检查机两平台对账零失败；托管 Windows 检查机无真实硬解，重配门在该机实证恢复 CPU 路径，硬解真实出帧留本地渠道）；集成矩阵加入 ubuntu-24.04-arm 首跑全绿（五份 Rust 门清单 72 条＋取件夹具，Python 门与 MediaMTX 取件按架构限定跳过、为第二小步）；新增安卓 aarch64-linux-android 编译检查作业（check 级、不引 NDK，检查内证据非发布门）；FFmpeg 取件补 Linux ARM64 两档。升格未完成：定时运行计数 1/5——首次定时集成运行全绿（运行 [51938458494](https://github.com/xiaoyanse/framebraid/actions/runs/51938458494)，2026-12-26T11:03:17Z，较原定时刻延迟属平台调度；升格条件：连续 5 次定时运行零偶发失败）；请求检查中记录一条调度顺序偶发红（test-scheduler 完成顺序断言，重跑失败作业一次即绿），已定位为多执行线程下完成登记顺序的偶发对换（议题 #156），检查脚本已固定单推理线程消除偶发、强断言不变。详见[验证记录](verification/ci-migration-batch3-20261226.md)、[batch4](verification/ci-migration-batch4-20261226.md)、[batch5](verification/ci-migration-batch5-20261226.md)、[安卓](verification/ci-android-check-20261226.md)、[ARM64](verification/ci-arm64-runner-20261226.md)。
2026-12-26 · #130 测试迁入自动检查第二批已合入（#142、#143）：推理侧第二档 Windows 与 Ubuntu 检查机各 9/9（清单 9 条，合成模型与夹具现场生成；1 条核数不足移出留本地）；Python 脚本门 Windows 作业实跑 47 条全绿（7 段清单，检查内按发布口径出双 DLL，Linux 作业本批不跑）。累计集成检查实跑 Rust 被忽略用例 68 条＋Python 脚本 47 条；本批尚未升格为合入前必过（升格条件：连续 5 次每晚定时运行零偶发失败），详见[验证记录](verification/ci-migration-batch2-20261226.md)。

2026-12-25 · [v0.13.0](https://github.com/xiaoyanse/framebraid/issues/139) · C ABI 2.3（`AM_ABI_VERSION` 131075）。纳入 #127（RTSP 首帧解码独立总预算）、#128（Triangle 缩放零权重抽头剔除）和 #129（CPU 会话收尾自旋可选停转，新增 `amv_load_options_t` 与选择结构尾追 `options`，默认行为零变化）。分发范围沿用 v0.12.1：双 DLL、C 头文件、Python/C# 绑定与校验清单共 14 件（Windows x64 六件、Linux x64 与 Linux ARM64 各四件），安卓不随版，运行库配方未变。按负责人 2026-12-25 决定，Windows 和 Linux x64 解码性能复验本版继续暂停；此为单次决定，不更新阈值与基线记录，不顺延到后续版本。已于 2026-12-25 正式发布（发布页 https://github.com/xiaoyanse/framebraid/releases/tag/v0.13.0 ；标签对象 `0b4d08fbcac5c284d0693daf0e5fc16a0155bed1`、底层提交 `71de1c5296d420d1ac43632b7a9808bb5655be56`）：三平台 37/37，14 件附件草稿态与正式态两轮回验通过，详见[验证记录](verification/v0130-release-20261226.md)。

2026-12-25 · #130 测试迁入自动检查第一批已合入（#137）：独立集成检查工作流首跑通过，Windows 与 Ubuntu 两台检查机各实跑 59 条（推理 10、相机解码 42、编码 7），被忽略用例账目对齐；本批尚未升格为合入前必过（升格条件：连续 5 次每晚定时运行零偶发失败），详见[验证记录](verification/ci-migration-batch1-20261225.md)。

2026-12-25 · #129 CPU 会话收尾自旋可选停转（C ABI 2.3，`AM_ABI_VERSION` 131074→131075，未发布）：`am_backend_selection_t` 尾追 `options`（新增 `amv_load_options_t`），`cpu_idle_stop=1` 只对最终建成的 ORT CPU 会话生效（含回退到 CPU），默认行为零变化。四生成器与十项一致性检查、`check-boundary`、冻结链 r24 登记、`cargo fmt`/`clippy`/工作区测试/发布构建全部通过（退出码见[验证记录](verification/idle-stop-20261225.md)）。真装配集成门（CPU 档运行库＋姿态模型）：启用档逐轮空窗 CPU 0.000/0.000/0.000 秒，默认档阳性对照 0.344/0.344/0.359 秒；≥16 组合成输入输出逐位相同；旧结构 32 字节前缀照常加载；三项非法值同步拒绝且尝试 ID 保持 0；回退到 CPU 档 0.031/0.000 秒；DirectML 与 CUDA 两档非 CPU 臂带选项加载成功（选项忽略）。Python/C# 绑定经生成绑定真加载覆盖新结构与旧前缀路径。

2026-12-25 · #128 Triangle 缩放权重剔除每个输出点两端恰为零的抽头，缩放循环与取整转换不变。逐位对拍（19 组固定尺寸 + 40 组固定种子随机尺寸）与既有 image crate 一致性测试通过；本机 release 配对基准（同进程新旧交错各 512 次取中位，机器与其他会话共享，绝对值仅供参考）：1920×1080→640 由 3514 降至 3077 微秒（约 -12.4%），1280×720→640 无收益（+2.9%）。仅 Rust 参考源码内部优化，输出逐位一致，C ABI、语言绑定、DLL 接入步骤与支持范围不变；DLL 线不经过该路径，整链收益按真实模型另行验收（见议题 #128）。主线程独立复跑：1920×1080 3444→3012 微秒（−12.5%），1280×720 2147→2152 微秒（−0.2%，噪声内）。

2026-12-25 · #127 Rust RTSP 首帧解码新增独立总预算 15 秒（读包窗口与预算取更早、EAGAIN 不延长、像素转换后复核期限）。am-camera 库内 141 项单测通过（新增预算期限语义 4 项：窗口/预算取更早、预算到期 Timeout、窗口重置不越过预算）；回环假相机 9 项冒烟通过（新增 2 项：持续收包解不出完整帧按 Timeout 收敛、仅非视频流包在窗口内 Timeout 回归）。仅参考源码行为变化，C ABI、语言绑定、DLL 接入步骤与支持范围不变；已知边界：回环假相机的 RTP 解包器只投递切片包，「持续收包且恒 EAGAIN」的端到端形态在该夹具上不可构造，预算语义由 read_typed 边界单元测试闭环（见议题 #127）。

2026-12-19 · [v0.12.1](https://github.com/xiaoyanse/framebraid/releases/tag/v0.12.1) · C ABI 2.2。纳入 #122 和 #123。沿用上版分发范围，[定向验证记录](https://github.com/xiaoyanse/framebraid/issues/125)。按负责人决定继续暂停 Windows 和 Linux x64 解码性能复验，不更新基线或判为通过。

2026-12-19 · #123 Digest 定向测试 15 项通过，包含独立计算的四组 PUT 向量。另以 Windows FFmpeg 解码档运行 #122 的 7 项回环 RTSP 测试，覆盖 Digest 首帧、认证拒绝、过期挑战和提前断开。两项均不修改 C ABI、语言绑定或公开交付范围，双 DLL 接入示例和中英文快速入口沿用原版。

2026-12-19 · #122 Rust RTSP 定向回归通过，覆盖预停机、阻塞期间取消、探测名额和持续跳包的 5 秒截止。am-camera 单元测试 136 项通过、28 项忽略。未对原生分配失败逐点注入。仅涉及参考源码，C ABI、绑定、DLL 接入步骤和示例不变。

2026-12-18 · [v0.12.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.12.0) · C ABI 2.2 · [验证与放行范围](verification/v0120-release-20261218.md)。Windows、Linux x64 解码基线超限，本版暂停复验。

2026-12-18 · #104 新 Windows 编码档以 FFmpeg 303510f9d1 和 x264 c24e06c2 两份原始源码构建。[记录](../sdk/third-party/windows-encode-source.json)覆盖六 DLL、构建工具、配方及导入表。独立三包复验后，配开发版双 DLL 通过生命周期、CPU 推理、解码、编码、解码档拒绝编码、MP4 回读、缺依赖诊断和回环推流。旧档混配被拒绝。历史编码档未获补证。公开支持范围及 C ABI 不变，外部接入文档和示例无需因本地配方改动调整。

2026-12-18 · [开发期四平台复验](verification/v012-platforms.md) 记录 #106 Jetson CPU / CUDA 对照、#112 冲突修复、#113 和 #115 断言修正。未发布新版本。

2026-12-18 · #108 开发版 C# 绑定新增两项版本查询，配 Windows x64 v0.11.0 两库分别读取到 ABI 2.2、相同包版本和目标。48 个结构及 328 个字段布局核对通过，CPU Identity 与共享帧通过。见[版本查询合同](design/dual-dll-abi-csharp.md)。

2026-12-18 · #108 后续开发绑定配同版双库通过 55 个结构、414 个字段核对、回环连续快照、关闭顺序、保留图像及 Split 批次两项接收一项拒绝检查。

[v0.11.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.11.0) · 2026-12-18 · [Verification / 验证](verification/v0110-release-20261218.md) · C ABI 2.2 · [Release notes / 发布说明](../sdk/RELEASE-NOTES.md).

当前公开版本为 **v0.11.0**。14 件附件两轮回下载一致。Windows 和 Linux 双库已发布，Android 仅本地验证。以下按各次验证时点记录。

2026-12-18 · [v0.12.0 技术审计](verification/v012-audit.md) 复测 v0.11.0 原件，未生成新版本。

2026-12-18 · #104 [Windows 三个本地测试包](../sdk/runtime/README.md) 从锁定材料重建、回验、分开解压后配合公开的 v0.11.0 双 DLL 通过生命周期、解码、CPU 推理、编码、MP4 存档回读、推流、解码档拒绝编码和推流、依赖诊断九组测试。混入其他解码构建时拒绝。编码档对应源码材料尚未闭合，三个包均未公开。仅新增本地工具，公开接口、README 接入步骤、示例与支持范围不变。

2026-12-18 · #39 帧预算原子操作与合并后 Windows 双 DLL 已复测，计时有波动，未发布。[验证记录](verification/frame-budget-20261218.md)。

2026-12-18 · #31 / #97 MJPEG 断线取帧时序与策略锁复验通过，Windows Release 双 DLL 定向通过，未发布。[复现及读数](verification/mjpeg-reconnect-20261218.md)。

2026-12-18 · #77 Linux ARM64 ORT CPU 1.27.0 候选在 Orin NX 和 Nano 六核在线时均通过整套验证。四核在线有裸推理和 CPU 回退记录，未复跑整套。未发布。[验证记录](verification/ort-arm64-20261218.md)。

2026-12-18 · #94 解码门更正后 Orin NX 两轮和 Orin Nano 一轮均 37/37，Windows 双 DLL 定向通过。[复测记录](verification/decode-gate-20261218.md)。

2026-12-18 · #41 开发版已接通 RK3588 原生推理。Android arm64 的 `libam_vision.so` 已验证 FP16、INT8 合成模型，Linux ARM64 仅通过 RKNN 替身测试，Linux RK3588 实机待验。Windows DLL 不支持 RKNN。运行库待授权，未随包。[读数及限制](verification/rknn-20261218.md)。未定版。

- 2026-12-18 #41 #42 #77 · 早期记录 [ARM64 验证](verification/arm64-resume-20261218.md)。Android CPU Identity 与分目录能力查询通过，NPU 模型未验。Jetson 系统 GStreamer 30/30 帧与软解相同，系统 FFmpeg 硬解缺帧，未接入 SDK。ORT 1.27.0 仅复验六核在线 NX，草稿 #82 保留。

- 2026-12-18 #80 · Windows Release Python 调用 test-notification-budget.py，使用总预算模拟。默认 2/4/5 从拒绝变为通知送达、取回姿态、确认与注销成功，8 保持送达。预算 1、显式 4+0 或 3+1 占满仍拒绝额外线程。非物理四核设备验收。support/vision/vision-ffi 30/176/94 通过，忽略 0/29/23。冻结 r23 仅生成头注释变化，r22 原字节保留，ABI 2.2 无签名/布局改动。未发布。

- 2026-12-18 #84 · Windows 执行池 14 项通过。仅新键在获租前比较剩余时间，不足返回 DeadlineExceeded，退票退账且不推进轮次。原 acquire 采用零下限。已核对 DLL 显式加载模型，提交推理不按键淘汰，不新增回调或 ABI。未发布。

- 2026-12-18 #86 #87 · [Windows Release 对照](verification/vision-preprocess-20261218.md)，CPU 姿态与 Python DLL 回归通过。追加 CUDA 逐帧结果对照通过，未测 CUDA 加速比，未发布。

- 2026-12-18 #85 · Windows 双槽用例修复前 DeadlineExceeded，修复后首租约未归还时第二票已获租。am-vision 172、am-vision-ffi 94 通过（分别忽略 26、23）。DLL 独立调度在入队及释放时通知，无同类票据路径。格式、Clippy、生成、冻结及边界检查通过。未发布。

- 2026-12-18 #83 · Windows 本地。补充实测 av_strerror 及 RTSP 日志带括注文案，修订后 131+166 项及 8 项回环通过。首批 am-camera 130、am-camera-ffi 166 通过（常规分别忽略 28、41）。显式 FFmpeg 回环 8 项及独立夹具 1 项通过，C ABI 鉴权守卫 16 项通过，含换代恢复、403、停流。并行首轮 MJPEG 重连超时，双线程全套与单项另跑三次通过，原因未定。DLL 抓图按原生返回码分类，无需文本兜底。无 ABI、绑定、接入或支持范围变化。未做现场验收，未发布。

主干历史于 2026-12-06 做过作者身份规范化改写：此前记录引用的提交哈希已按映射更新，改写前页面显示的旧哈希对应关系见登记议题 [#45](https://github.com/xiaoyanse/framebraid/issues/45)。

预览版 `v0.8.8-preview.1` 已撤回（2026-12-06），内容并入 v0.9.0；v0.9.0 已发布（2026-12-08），对外支持扩展到 Windows x64、Linux x86_64 与 Linux ARM64；安卓不随本版。撤回前的预览记录见 [CHANGELOG](../CHANGELOG.md#088-preview1--2026-12-05) 与 [SDK 发布说明](../sdk/RELEASE-NOTES.md)。下列各正式版本的验证记录继续适用。

**v0.9.0**（2026-12-08 发布；发布页 https://github.com/xiaoyanse/framebraid/releases/tag/v0.9.0 ；标签对象 `47d5e240c3a38d941a48f9aa6d3a90d2fcd592ae`、底层提交 `70ec88cba45145d608f860278c4e091f9798ddf6`）：C ABI **2.1**（`AM_ABI_VERSION` 131073；主版本 1.9→2.0 为不兼容变更——相机加密接入整体移除，迁移见 [ABI 迁移指南](MIGRATION.md)；次版本 2.0→2.1 兼容新增 RKNN 后端合同，引擎实现进行中）。平台范围（2026-12-08 决策）：Windows x64、Linux x86_64 与 Linux ARM64 随版发布二进制，安卓不随本版。版本四点一致：crate 版本、CHANGELOG 定版段、tag、build-record 均为 0.9.0（发布批闭环）。验证读数见下文「v0.9.0 验证状态快照」。

**v0.10.0**（2026-12-09 发布；发布页 https://github.com/xiaoyanse/framebraid/releases/tag/v0.10.0 ；标签对象 `edfb5787663e684fad31e2945c78b654d9ecf8aa`、底层提交 `7620eed18d7d2d5ddd75ab4bc2e358957fe9b50e`）：C ABI **2.2**（`AM_ABI_VERSION` 131074；次版本 2.1→2.2 兼容新增——受管 RTSP 认证防锁号，迁移见 [ABI 迁移指南](MIGRATION.md)）。平台范围（2026-12-09 决策）：Windows x64、Linux x86_64 与 Linux ARM64 随版发布二进制，安卓不随本版；RK3588 NPU 推理运行库不随包（合同与源码保留，发布说明如实写）。版本四点一致：crate 版本、CHANGELOG 定版段、tag、build-record 均为 0.10.0（发布批闭环；定版批预核原文与制品层发版门读数见下文「v0.10.0 验证状态快照」）。发布后 14 件附件自发布页下载回算与组包实测逐件一致。验证读数见下文「v0.10.0 验证状态快照」。

上一公开版本：**v0.10.0**（2026-12-09，发布页 https://github.com/xiaoyanse/framebraid/releases/tag/v0.10.0 ，Windows x64＋Linux x86_64＋Linux ARM64：受管 RTSP 认证防锁号（C ABI 2.2 兼容新增，默认关闭）、凭据竞态修复、Rust 结构化打开错误与订阅终态读数、安卓不随本版；验证见下文「v0.10.0 验证状态快照」）。前版 **v0.9.0**（2026-12-08，发布页 https://github.com/xiaoyanse/framebraid/releases/tag/v0.9.0 ，Windows x64＋Linux x86_64＋Linux ARM64：相机加密接入移除（C ABI 2.0）、RKNN 合同（2.1）、Jetson CUDA 一期、Linux 两平台随版；验证见下文「v0.9.0 验证状态快照」）。前版 **v0.8.7**（2026-12-03，[发布页](https://github.com/xiaoyanse/framebraid/releases/tag/v0.8.7)，**Windows 修复版**：三处修复、C ABI **1.9 不变**；发布附件六件齐全并已逐件下载回验；验证见下文「v0.8.7 验证状态快照」）。前版 **v0.8.6**（2026-12-02，[发布页](https://github.com/xiaoyanse/framebraid/releases/tag/v0.8.6)，**主干线正式版**：v0.8.4 之后第一个附 Windows 二进制的发布版，C ABI **1.9**（65545，接口与 v0.8.4 声明的一致、其后未增未改）——在 v0.8.4 内容之上有 `amc_frame_encode_gpu` 实现（v0.8.4 只有公开头声明）、`amc_frame_encode` 紧密/宽对齐 NV12 视图误拒修复、执行池丢唤醒修复（与维护版 v0.8.5 同一修复）和两个 DLL 的 Windows 文件属性；二进制附件六件齐全并已下载回验（发版补记见下文 v0.8.6 快照）；验证见下文「v0.8.6 验证状态快照」。维护版 [v0.8.5](https://github.com/xiaoyanse/framebraid/releases/tag/v0.8.5)（2026-12-02，**基于 v0.8.3**：仅含执行池 `Lease::drop` 丢唤醒修复与回归用例，**不含 0.8.4 改动**，C ABI **1.8 不变**，二进制附件六件齐全并已下载回验；验证见下文「v0.8.5 验证状态快照」）。主干线前版 **v0.8.4**（2026-11-21；**仅源码版**：发布页未附二进制附件，2026-12-01 决策人裁定不回补，需要二进制请取 v0.8.6，或 C ABI 1.8 的 v0.8.3 与基于它的维护版 v0.8.5，详见下方"二进制附件状态登记"；C ABI 1.8→**1.9 兼容新增**（65545）：**设备驻留输出（§3.6a：opt-in 驻留+两段式 readout+声明式筛选+独立 device 显存账本+计数语义两形态分列）+GPU 帧编码导出 `amc_frame_encode_gpu`+UV 寻址 P1 修复+subresource 扁平 slice 口径澄清**——G.2 ABI 1.8 向后兼容门双径过门（真机径+AM-RT 1.8 消费形态回执互补）；MJPEG 测试域稳定性修复两条（test-only）；全量门禁七门绿（其中 clippy、boundary、doc-coverage 三项后经勘误为当时假绿，见下方 v0.8.4 快照④⑤）。定版提交链：UV 修复 `c75e92b`/合并 `88ddf40` · U3-A `b160f11` · U3-B+文档批 `2fd836e` · 合并 `3d9a014`。前版 [v0.8.3](https://github.com/xiaoyanse/framebraid/releases/tag/v0.8.3)（2026-11-19，C ABI 1.7→**1.8 兼容新增**（65544）：**Intel 侧 GPU 帧直传（OV remote 链）+vision CUDA 依赖预载+五资产档案冻结参考输出**——OV remote 直传真机收口（30s×3 长窗 7144 帧身份零漂移+回退矩阵三档+三臂量化双口径+三条路径限定入合同）；CUDA 依赖预载双挂点（内部稳健化，公开接口/ABI/行为零变化）；参考输出经独立参考实现交叉确认。前版 [v0.8.2](https://github.com/xiaoyanse/framebraid/releases/tag/v0.8.2)（2026-11-16，C ABI **1.7 不变**（65543）：**深度审计修复版**——5 项 P1（DML 严格选择真实性/GPU 分类 center crop 内核化/CUDA ordinal 全链接线/bind_vocab 越界写复核/RTMP 网络 IO 可中断）+9 项 P2（OV 预算时序与端口释放/首轮重连计数/同色彩对照臂/冻结摘要硬验/像素变换独立冻结/单物理批断言/boundary 完备性 297→303 等）+legacy PoseModel 同修，全部 RED→GREEN 实证；workspace 555/0。前版 [v0.8.1](https://github.com/xiaoyanse/framebraid/releases/tag/v0.8.1)（ABI 1.6→1.7 兼容新增：RTMP 状态导出+OV GPU 定向+prepare 3×）。历史版本 [v0.8.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.8.0)（设备定向选择器，ABI 1.6）、[v0.7.2](https://github.com/xiaoyanse/framebraid/releases/tag/v0.7.2)（质量收尾批，ABI 1.5）、[v0.7.1](https://github.com/xiaoyanse/framebraid/releases/tag/v0.7.1)（GPU NV12 级联 opt-in+池封装，ABI 1.5）、[v0.7.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.7.0)（推理池编排 API，ABI 1.4）、[v0.6.5](https://github.com/xiaoyanse/framebraid/releases/tag/v0.6.5)、[v0.6.4](https://github.com/xiaoyanse/framebraid/releases/tag/v0.6.4)、[v0.6.3](https://github.com/xiaoyanse/framebraid/releases/tag/v0.6.3)、[v0.6.2](https://github.com/xiaoyanse/framebraid/releases/tag/v0.6.2)、[v0.6.1](https://github.com/xiaoyanse/framebraid/releases/tag/v0.6.1)、[v0.6.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.6.0)、[v0.4.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.4.0)、[v0.3.2](https://github.com/xiaoyanse/framebraid/releases/tag/v0.3.2)、[v0.3.1](https://github.com/xiaoyanse/framebraid/releases/tag/v0.3.1)、[v0.1.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.1.0)。
当前本地源码与发布版一致时以 Git 提交核对；领先时以本页登记。发布流程见 [发布清单](RELEASE_CHECKLIST.md)，逐项验证证据见 [verification 目录](verification/)（按主题命名，含过程记录）。

## v0.10.0 验证状态快照（2026-12-09 发布）

主干在 v0.9.0（C ABI 2.1）之后新增受管 RTSP 认证防锁号（C ABI 2.2 兼容新增，`AM_ABI_VERSION` 131074；OpenSpec change `managed-rtsp-auth-guard`，Refs #52）：`auth_guard` 选择加入（默认关闭、不启用行为零变化）、`AM_EVENT_AUTH_REJECTED` 与固定原因串 `camera.credentialsRejectedFinal`/`camera.authForbidden`、凭据代终态锁存与恢复、Rust 侧结构化打开错误（过渡期便利）。**状态：三平台（Windows x64、Linux x86_64、Linux ARM64）在受验提交 `3e32a73` 上验证通过（2026-12-09）**——合同与生成链（批 1，`4ccf811`）、SDK 接线（批 2a `d73f36d`、批 2b `c2f55f8` 及单测修正 `d275c1d`，2026-12-08）与竞态修复（`3e32a73`）已随请求 #67 合并主干（合并提交 `f1fbb47`），议题 #68 后半的订阅终态入口（实现 `71d8a83`、登记 `c8eefb8`）在其上叠加；v0.10.0 自 `c8eefb8` 定版（2026-12-09），2026-12-09 发布（标签对象 `edfb5787663e684fad31e2945c78b654d9ecf8aa`、底层提交 `7620eed18d7d2d5ddd75ab4bc2e358957fe9b50e`）。

已做的验证（命令、退出码与逐条读数见[验证记录](verification/managed-rtsp-auth-guard-20261209.md)）：

- 静态门与单测（合成回环假相机不依赖运行库部分）：受影响 crate 的 check、clippy、fmt、`check-boundary` 等真实退出码 0；假相机单元用例 8 条全过；冒烟对表 7 条全过（接真实解码档运行库）；`am-camera` 全量非忽略单测 114 通过。
- 16 条端到端用例（合成回环，经 C ABI 入口 `amc_source_open`/`amc_credentials_set`/`amc_probe_streams`/事件回调）复跑全绿（2026-12-09，真实运行库、单线程、退出码 0、全程 64 秒）——覆盖 STRICT 终态判定、凭据代锁存与旧代丢弃、终态后零新增发送（等强度钉值：STRICT 下错误密码单轮 open 带凭据发送总数实测＝1）、403 双口径（默认不锁存／FORBIDDEN_FINAL 计入终态，后者修正测试传参后首次真实执行）、恢复口径（新代恰一次重试）、探测拦截（锁存期内同凭据探测返回 `AM_PROBE_AUTH_FAILED`，不重发）与 #54 空转防护回归（两口径）。此前的拆解臂失败经排障线定位为测试夹具强引用钉住上下文——**非产品缺陷，v0.9.0 不受影响、不需要补丁**，随批修正（详见[验证记录](verification/managed-rtsp-auth-guard-20261209.md) §7）。
- 竞态修复（`3e32a73`，2026-12-09）：认证失败上报只消费失败那次尝试所用的凭据代——**既有竞态**（自首个公开快照即存在，主干与已发布 v0.9.0 均带），宿主在状态可见与消费之间的微秒级窗口内重提交凭据会被迟到的失败上报静默吞掉、须再提交一次（不锁号、不新增发送）。本变更端到端用例 13 首次把该窗口写成可断言用例并在 Linux 慢机器上暴露；确定性红测试先红后绿，修复后 Linux 容器端到端 5 轮各 16/16＋用例 13 单跑 20 轮、Windows 3 轮各 16/16＋20 轮全过（[验证记录](verification/managed-rtsp-auth-guard-20261209.md) §8）。
- **Windows x64 终版**（受验提交 `3e32a73`）：发布构建 0、库内提交戳各 1、静态十门 10/10、clippy 0、工作区测试 19 套件 721 过／0 败／118 ignored、37 门 37/37 首跑全绿、版本门 0 且 ABI 读回 131074、基线场景 8/8（baseline-decode 首跑计时漂移→安静复跑 0）、端到端 3 轮各 16/16、守卫单测 14／凭据单测 10／抓取 10／MJPEG 4／假相机 8；ignored 套件＝final 配方 45 个独一名＋supp-E 补跑 2 门＋Jetson 专用臂 1 门不在 Windows 跑＝上一版「49 门」口径。读数与 DLL SHA-256 见证据 `.local/evidence/managed-auth-guard-20261209/windows-3e32a73/`（`index.md`）与[验证记录](verification/managed-rtsp-auth-guard-20261209.md) §9。
- **Linux x86_64 终版**（容器，受验提交 `3e32a73`）：37 门 37/37（`65-baseline-decode` 首跑与第 2 次满载越限、第 3 次负载 29% 安静窗复跑 0）；`libam_camera.so` `bbdb09a6…`、`libam_vision.so` `4d77eebb…`；导出 104／67；工作区测试 19 套件 603 过／0 败；端到端 5 轮各 16/16（用例 13 五轮全过）；容器内 `check-boundary` 0、C 头与 Python 生成器 `--check` 0；Rust ABI 生成器 `--check` 在 Linux 报「布局基线仅允许 Windows x64 编译器生成」为既有环境限制（该生成器仅在 Windows x64 作业执行），非本变更引入，如实登记。读数见证据 `.local/evidence/managed-auth-guard-20261209/linux-x64-3e32a73/`（`README.md`）与[验证记录](verification/managed-rtsp-auth-guard-20261209.md) §9。
- **Linux ARM64 终版**（Jetson Orin，Ubuntu 22.04、aarch64，受验提交 `3e32a73`）：源码包 `git archive` tar 两侧 SHA-256 相等（`e323e87e…f3b1`；快照非 git 仓，验证库提交戳 `source_commit=unknown` 如实记——验证库非发布件）；发布库设备原生构建 0（`LC_ALL=C`、路径重映射）：`libam_camera.so` `3fc6b458…201b`、`libam_vision.so` `d35f7cb3…66aa`，导出 104／67，库内 `/home` 计数 0／0；37 门 37/37 逐门退出码 0（`65-baseline-decode` 计时读数按参考值记）；工作区测试 19 套件 605 过／0 败（较 Linux x64 多 2 条平台用例）；端到端 3 轮各 16/16（用例 13 三轮全过）；守卫单测 14／凭据单测 14／抓取 10／MJPEG 4／假相机 8（含 ignored，真运行库出帧）。首轮三处脚本性问题（构建缺目录切换、门清单路径变量与工作目录、装载证明过滤名）修正后重跑全绿，判据未放宽。读数见证据 `.local/evidence/managed-auth-guard-20261209/linux-arm64-3e32a73/`（`README.md`）与[验证记录](verification/managed-rtsp-auth-guard-20261209.md) §9。
- **订阅终态入口**（议题 #68 后半，受验提交 `c8eefb8`）：`H264Subscription::terminal()` 带类型读取会话终态——先红后绿（红 101、绿 0）四态单测加增补批三条稳定性单测（库测试 121 过／0 败／28 忽略），假相机端到端两轮同绿（401 终态断言 `Some(AuthFailed)` 与 `Closed(1008, "media.sourceAuthFailed")` 投递序）；仅 401 等价类计终态、403 按退避重试的边界已入方法文档（读数与口径说明见[验证记录](verification/h264-subscribe-terminal-20261209.md)，2026-12-09；Windows x64 单机批，跨平台随发版门禁统一执行）。

制品层发版门（2026-12-09 发布批，受验提交 `7620eed18d7d2d5ddd75ab4bc2e358957fe9b50e`，证据根 `.local/evidence/sdk-v0100-release-20261209/final/`，逐项读数与逐门日志见[本版发版门验证记录](verification/v0100-release-20261209.md)）：

- Windows x64（`final/windows/summary/index.md` 及各退出码文件）：①冷构建绑定发布提交（sdkVersion=0.10.0；两 DLL 提交戳各 1、旧 `70ec88c` 戳 0；`am_camera.dll` 3,771,392B／`01ad52e3…`、`am_vision.dll` 2,309,632B／`552d4485…`）；②静态十门 10/10 全 0；③clippy 零告警；④工作区测试 19 套件 728 过／0 败／119 ignored（首轮绿）；⑤单源 37 门首跑 36/37——`65-baseline-decode` 在并行验证负载下计时超容差（2160p sdk p50=20.51ms，基线 16.08ms，纯计时漂移、功能断言全过）→整份重跑 37/37 全 0（外层 1800s 硬时限，负载 97→83，计时读数按参考值记）；⑥版本门＋文件属性＋ABI 读回全 0（FileVersion=0.10.0.0×2，两库 ABI 显式读回 131074＝C ABI 2.2）；⑦基线三件＋场景五件＋旧绑定首跑 7/8——`baseline-decode` 1440p 计时漂移红（p50=14.76ms，基线 9.05ms）→安静窗复跑 0（2160p sdk p50=17.02ms 入容差，读数标注参考）；旧绑定按预期被拒；⑧a 认证守卫套件 8/8 组全 0（e2e 三轮各 16/16＝真实编码档运行库；守卫单测 14、凭据单测 10＋4 ignored、抓取 10、MJPEG 4、假相机 9——含本版新增第 9 条假相机端到端 ignored 用例）；⑧b 六件候选附件组包与排除检查退出码 0（禁入五类零命中、必入件齐；包 29 文件、源码包 1119 entries）；⑧c 源码包全量预扫（924 文件、7 类词集）：本机账户名、用户目录前缀与 rustup 痕迹词命中全 0，盘符加开发目录形态路径 11 处 3 文件（过程文档与构建记录内），逐处定性见证据索引；⑨完整候选打包复跑退出码 0（copiedFiles=95，上一版 92；gaps 2 条建议性注记与上一版同款）；⑧d 真实运行库 ignored 套件对表 11/12 组 EXIT=0（A 组组内红＝`native_success` 自隔离断言门已知模式，同名单独立进程臂 EXIT=0，与上一版同款）＋supp-E 补跑 3 门与单进程臂全 0（E2 组未执行两条由 supp-E E3 覆盖）——vision 口径 49 独一门＝机械复算 47＋单进程臂 1＝48 过＋Jetson 设备臂 1 门记跳过（归设备线口径）。
- Linux x86_64（`final/linux-x64/README.md`）：容器冷构建绑定发布提交（导出 `amc_`=104、`amv_`=67，与上一版一致；`libam_camera.so` 5,011,200B／`2d4c89b8…`、`libam_vision.so` 3,163,560B／`0f466290…`，记录＝容器＝宿主三方一致；两库提交戳各 1）；37 门 37/37 逐门真实退出码全 0（解码档＋编码档＋NOENC=1；计时门 `65-baseline-decode` 首跑即 0、无红门无复跑；推流门 37 秒含断线对照臂）；四件正式归档逐件 `--verify` 真实退出码 0，manifest 四件均为 `distribution=release-candidate`＋`releaseEligible=false`＋`version=0.10.0`；归档内 `/home/` 计数逐件 0（首扫因 Git Bash tar 误判盘符输出假 0，已按 `/e/` 形式重验为真 0）；源码包全量预扫本机账户路径命中 0、工具名宽匹配 2 处经核验均为子串误报——无新增痕迹。
- Linux ARM64（`final/linux-arm64/README.md`）：目标架构设备原生冷构建（Jetson Orin Nano，Ubuntu 22.04，glibc 2.35，rustc/cargo 1.97.1 专用工具链；git bundle 两侧 SHA-256 相等 `7c697722…`；检出 HEAD=`7620eed` 全哈希、全程 clean）；构建经路径重映射（`/cargo-home`、`/src`），随版两库 `/home` 计数 0/0、导出 104/67、全哈希提交戳各 1、旧提交戳（`70ec88c`/`5b78fb6`/`f1fbb47`/`6019da9`/`d0e36a2`）全部 0（124.5 秒冷构建）；37 门 37/37 EXIT=0（NOENC=1 基线口径 31 基线＋编码档正向 3＋解码档不支持模式 3；首轮为环境失败轮，运行库解包／PATH／门清单变量三处修正后第 2 轮全绿、判据未放宽）；计时门 65 EXIT=0，读数按参考值记（设备桌面在用、非安静窗口：1440p SDK p50=27.078ms vs cv 22.986ms，2160p SDK p50=49.708ms vs cv 49.611ms）；四件正式归档逐件 `--verify` EXIT=0，manifest 四件同上三标记；归档内 `/home` 计数全 0，观察项（FFmpeg 档 `/tmp` 计数 decode 1／encode 11、vision 库内供应商探测串等）与 0.9.0 在档件同读数、非本版新增。第二批设备读数（2026-12-09）：v0.10.0 已在第二台 Jetson（Orin NX，L4T R36.4.3）补跑设备验证，读数登记于[验证记录](verification/jetson-orinx-20261209.md)；其中两处设备条件红——发布件 ORT CPU 运行库在该设备装载期即中止（早于任何 API 调用；2026-12-09 诊断：上游 cpuid 初始化在部分核离线拓扑下越界，上游 PR #28344 已修、首入 1.27.0，读数见[验证记录](verification/ort-cpu-abort-20261209.md)）、在线核不足时门 46 默认线程预算按设计被拒——按设备条件如实登记、判据未放宽，另立议题跟踪（议题编号 `#77`）。第二批读数（Orin Nano，2026-12-09）：cuDNN 错配臂四种情形实测——三判据探测照设计放行（判据只判可发现不判版本）、严格 CUDA 定向 rc=1025 `vision.backendStrictUnavailable`（阶段 `provider_registration`，无崩溃、不静默）、allow_fallback=1 回退 CPU 并如实标注、装载器以 `version 'libcudnn.so.9' not found` 拒载错配件；MET-2 参考读数（带负载采样口径）CUDA 约 3.1～3.8 倍于 CPU、结构化正确性一致（检测集合 18＝18、坐标差 ≤0.2px），读数见[验证记录](verification/jetson-cudnn-met2-20261209.md)；设备系统 cuDNN 自 12-08 的 9.3.0.75 被外部升级到 9.20.0.48（非本仓操作），正控与 CUDA 用例不受影响。
- 14 件附件（文件名、字节数与 SHA-256 为发布提交 `7620eed` 上的组包实测值；清单 `.local/evidence/sdk-v0100-release-20261209/final/release-assets-SHA256SUMS-14.txt`，DLL 哈希另见 `SHA256SUMS.txt`，`build-record.json` 绑定发布构建与底层提交）：

| # | 文件名 | 字节 | SHA-256 |
| --- | --- | --- | --- |
| 1 | `am_camera.dll` | 3,771,392 | `01ad52e3abe1fe682a318341dd9523697a605e2cb36a98742cdae5029ef6465d` |
| 2 | `am_vision.dll` | 2,309,632 | `552d44858ca05a5c50085d73f8905859779ee124e7f68e399affe6807af046cb` |
| 3 | `FrameBraid-SDK-windows-x64-0.10.0.zip` | 2,637,044 | `3c00db21165c72b05fa695ee6a166a35a170f22de5d70aef23d27f96bf7f50c2` |
| 4 | `FrameBraid-SDK-source-0.10.0.zip` | 5,124,923 | `7e9bb8325acfb07e72a88f9bbf0a50b12f73bda7970270abd9bdde670d4f58db` |
| 5 | `SHA256SUMS.txt` | 160 | `ab0460f422d0ae4846e849e681224a23d3430895b02d4a60d2ebf80e4a61e16e` |
| 6 | `build-record.json` | 66,323 | `fecae9fc029e8ef954823704aa3c9fef343fc959d8a36ba35d5bb71c270509cc` |
| 7 | `FrameBraid-SDK-linux-x64-0.10.0.tar.gz` | 3,269,185 | `1b0fe28c70b3dda6851dcf82e6f1bdef5ef1ed7c013c336bdcca20ed84b1bac0` |
| 8 | `FrameBraid-SDK-linux-arm64-0.10.0.tar.gz` | 3,203,636 | `06dc2f4f8f7afa5eb1d1e5457007c8ade299090b14a9cc1afd7e60f928138636` |
| 9 | `FrameBraid-Runtime-ffmpeg-decode-linux-x64-0.10.0.tar.gz` | 2,120,951 | `90f4f06f7406804085bd2a24a15d3ecf56a3339e53ef007e5065910ec6d829ab` |
| 10 | `FrameBraid-Runtime-ffmpeg-encode-linux-x64-0.10.0.tar.gz` | 3,217,172 | `97c1350dfa568806a08a13efd5a62023276eb16679a923b205c28f84b9f5de08` |
| 11 | `FrameBraid-Runtime-onnxruntime-cpu-linux-x64-0.10.0.tar.gz` | 7,912,442 | `e882dc7d8a32bbe1ce25dace3d46db385a32c3ce73e3de8c762fc0773a450d98` |
| 12 | `FrameBraid-Runtime-ffmpeg-decode-linux-arm64-0.10.0.tar.gz` | 2,057,986 | `bf796f59e68254f54d0e795406bb434f4aa13d5563c5b3238afe0c45e445d686` |
| 13 | `FrameBraid-Runtime-ffmpeg-encode-linux-arm64-0.10.0.tar.gz` | 3,054,050 | `8eeb36159a64d1c1d7955794eba3172e91f5b54b0d8700447f53ccfb925f50e8` |
| 14 | `FrameBraid-Runtime-onnxruntime-cpu-linux-arm64-0.10.0.tar.gz` | 6,949,543 | `0587c3773bdf28292b284fc0932ee55e86c023513a0f463882465127f491d46b` |

计时读数按参考值口径（Windows 主机并行验证负载、ARM64 设备桌面在用）；Linux x86_64 正式计时读数按 2026-12-07 裁定暂缓；Jetson 专用臂归设备线口径；安卓不随本版、不在本版实测范围。2026-12-09 按决策人当日指示以一次性 GitHub Actions 运行补齐取证（仅手动触发、不入常规持续集成：`.github/workflows/linux-x64-baseline-timing.yml`，随请求 #74、#75 合并；运行 48331262161／48334953347）：标准 Ubuntu 运行器上发布件哈希逐字节对表、发布提交冷构建、绑定装载 104/67 符号＋ABI 读回 131074、节拍基线（100ms 目标偏差 0.0%）、多路线性度（4 路 ratio 3.99）、4K 帧预算、故障分类恢复与 MJPEG 断流重连全部退出码 0；解码基线输入摘要钉版逐字节复现、SDK 臂容差内（1440p），OpenCV 对照臂 1440p p50=12.49ms 对基线 8.188ms 超容差（共享虚拟机与记录容器不可比，环境差异、非产品回归；2160p 未及测量），判据未放宽。读数明细见[验证记录](verification/linux-x64-baseline-timing-ci-20261209.md)，本句即 2026-12-07 暂缓裁定的闭环：一次性实测、参考值口径、不冒充专用测量环境。

未验与在途（如实登记，不冒充已验）：

- 三平台终版读数见上与[验证记录](verification/managed-rtsp-auth-guard-20261209.md) §9；设备批首轮三处脚性问题修正后重跑全绿、判据未放宽（证据 README §6），场地收尾与设备空间回基线见证据 README §7。
- 上列读数为特性分支批次读数；该分支已随请求 #67 合并主干（合并提交 `f1fbb47`，2026-12-09）。候选定版批静态门（`check-boundary`、文档覆盖、零值语义、ABI 冻结、绑定与生成器 `--check`、许可清单）已在发布提交 `7620eed` 上执行通过（静态十门 10/10，读数见上文制品层发版门段）。

## v0.9.0 验证状态快照（2026-12-08 发布）

范围与流程口径（2026-12-08 决策）：版本 0.9.0；平台范围＝Windows x64＋Linux x86_64＋Linux ARM64（安卓不随本版，发布说明如实写）；干净机器问题走「发布页与发布说明写明需装微软 VC++ 2015–2022 运行库＋装载预检失败带出系统错误码、尝试路径并点名缺件」（#56 提前落地）；流程＝候选验证全部通过即打标签、建发布页、上传附件并通知下游（决策人 2026-12-08 同日裁定）；候选批与发布批的读数同登记于本节。

版本四点预核（2026-12-08）：crate 版本（根 `Cargo.toml` 工作区与包两处）＝Cargo.lock 八成员包＝`0.9.0`，`cargo metadata --format-version 1 --no-deps --locked --offline` 真实退出码 0；CHANGELOG 定版段 `[0.9.0]`（逐条绑定实现提交哈希或验证记录链接）与发布说明（`sdk/RELEASE-NOTES.md`）v0.9.0 节同日核过一致。tag 与 build-record 两点随候选组包批（从定版提交生成归档）闭环，归档 manifest 标记 `release-candidate` 且 `releaseEligible=false`。tag 与 build-record 两点于发布批闭环——版本四点一致：crate 版本＝CHANGELOG 定版段＝tag（v0.9.0）＝build-record（0.9.0）。

验证读数汇总（候选期与发布批）（细节见本页下列登记与 [verification 目录](verification/)）：

- 加密移除与 ABI 2.0：Windows x64 基线口径 37 门与 Linux x86_64 容器 37 门全绿（受验提交 `ec8556e`，2026-12-07）；Linux ARM64 真机 37 门全绿（主干快照 `5b78fb6`，Jetson Orin Nano，2026-12-08 设备批）——读数见上文「加密接入已移除」验证登记。
- Windows 编码档运行库去加密重出：构建记录 `encode-20261207.json` 入库、材料锁哈希对表同码——见「运行库重出登记」与[验证记录](verification/runtime-encode-rebuild-20261207.md)。
- 完整候选打包复跑通过（2026-12-08，真实退出码 0，manifest 五判据全过）——见[验证记录](verification/complete-candidate-20261208.md)。
- 凭据认证重试锁存（#52 止血批）、视觉库装载预检诊断增强（#56）、RKNN 合同 2.1、Jetson CUDA 一期与设备验证第一批：先红后绿与门禁读数见上文对应登记段。
- 制品层发版门（2026-12-08 发布批，受验提交 `70ec88cba45145d608f860278c4e091f9798ddf6`，证据根 `.local/evidence/sdk-v090-release-20261208/final/`）：
  - Windows x64（读数见 `final/windows/summary/index.md` 与各退出码文件）：静态十门、clippy、工作区测试（19 套件 692 过／0 失败／94 忽略，第 1 轮绿）真实退出码全 0；单源 37 门 37/37 全执行（rtsp-fault-matrix 首跑在并行 cargo 负载下超时——load 59→93——单门复跑与安静窗复跑退出码均 0，首跑红日志原样保留）；版本门＋文件属性退出码 0（0.9.0；notes=`70ec88c`…clean）；基线三件＋场景五件＋旧绑定 8/8 EXIT=0（旧绑定 rejected=true、consumerAbi 65539＝预期）；六件候选附件组包＋排除检查退出码 0（禁入五类零命中、必入五件齐）；完整候选打包复跑（tb18b 口径）退出码 0（manifest 92 文件、gaps=2 建议性注记、distributionApproved=false）。计时类读数带负载只作参考。
  - Linux x86_64（读数见 `final/linux-x64/README.md`）：容器正式构建 glibc 2.36、导出 `amc_`=104、`amv_`=67（`libam_camera.so` 5,000,544B、`libam_vision.so` 3,163,528B，记录＝容器＝宿主三方一致）；37 门 37/37 逐门真实退出码全 0（计时门 65 读数按参考值记——x86 正式计时按决策人 2026-12-07 裁定暂缓）；四件正式归档逐件 `--verify` 真实退出码 0，manifest 四件均为 `distribution=release-candidate`＋`releaseEligible=false`＋`version=0.9.0`；哈希清单 `SHA256SUMS-all.txt`（含两 `.so`）。
  - Linux ARM64（读数见 `final/linux-arm64/README.md`）：目标架构设备原生构建（Ubuntu 22.04，glibc 2.35），随版库经路径重映射不内嵌构建主机路径（SDK 两库 `/home` 计数 0——重映射前 camera 275／vision 73；导出 `amc_`=104、`amv_`=67）；构建记录 sourceCommit=`70ec88c` 全哈希、sdkVersion=0.9.0、检出全程 clean；37 门 37/37 EXIT=0（FFmpeg 两档为中性前缀 `/opt/framebraid/…` 重建件；计时门 65 读数按参考值记）；四件正式归档 `--verify` 全过，归档内 `/home` 总数 sdk=0、decode=0、encode=0、ort=0，manifest 四件 `distribution=release-candidate`＋`releaseEligible=false`；哈希清单 `SHA256SUMS-final-linux-arm64.txt`。
  - 附件回验（读数见发布页视图 `final/release-published-view-pm.json` 与组包全量清单 `final/release-assets-SHA256SUMS-14.txt`）：发布页 https://github.com/xiaoyanse/framebraid/releases/tag/v0.9.0 于 2026-12-08T17:58:58Z 发布（非草稿、非预发布；标签对象 `47d5e240c3a38d941a48f9aa6d3a90d2fcd592ae`、底层提交 `70ec88cba45145d608f860278c4e091f9798ddf6`），14 件附件全部 `uploaded`，发布页服务端 digest 与受验提交组包实测哈希逐件一致（两裸 DLL、Windows zip、源码包、`SHA256SUMS.txt`、`build-record.json`、两平台 SDK 归档与六件分档运行库档包）。
- x86 解码基线计时门的正式读数按口径仍待安静窗口（本机外部负载常态化），此前读数按参考值记。

## 加密接入已移除（2026-12-07 产品方向调整）

相机接入侧的加密功能整体移除（见议题 [#48](https://github.com/xiaoyanse/framebraid/issues/48) 与 OpenSpec `remove-encrypted-input`）：`rtsps://` 流、`https://` MJPEG 流与 ISAPI HTTPS 抓拍在入口被拒并返回 `camera.urlInvalid`；C ABI 主版本 1.9→2.0（`AM_ABI_VERSION` 65545→131072），`AM_FAULT_TLS` 与 `AM_PROBE_TLS` 移除（数值 6 保留不分配）；FFmpeg 运行库不再发布加密档（Unix tls 档删除、Windows 配方去 schannel；随包 Windows 二进制已按去除传输加密的配方重出并登记，见下段与构建记录 `encode-20261207.json`）。迁移见 [ABI 迁移指南](MIGRATION.md)。本页以下各 TLS 小节与读数保留为历史记录，其中指向已归档验证记录的链接改为归档去向。

验证登记（2026-12-07，合并前全套复核）：首验批（受验提交 `85940d2`）CI 同款静态门禁与全仓测试全部真实退出码 0——`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --features am-sdk-support/shared-frames`（19 个套件结果行合计 665 通过／0 失败／93 忽略；六条加密拒绝新用例全部在案）、发布构建、三生成器 `--check`、`check-bindings`、`check-doc-coverage`、`check-zero-semantics`、`freeze-abi --check`、`check-boundary`（受控源 322 文件／13 项豁免）、`collect-rust-licenses --check`（123 包）、`third-party-materials`、`openspec validate remove-encrypted-input --strict`。但功能门清单发现三处问题：①明文 HTTP 超时归类回归——删 `tls_classify` 时把「请求级超时归超时」的归类语义一并删掉，明文 HTTP 超时被归为不可达（`26-camera-probe` 两平台暴露）；②绑定与示例的主版本判断漏改——`safe_sdk.py` 工作预算守卫、C# `HardwareReports.cs`、示例 `lifecycle.c`（`abi_major == 1` 断言）、`test-hardware-report.py`（以 `abi_version=0x10000` 验 1.0 初始化下限）、`test-inference-hardware.py` 仍按 ABI 1.x 写（`23`、`44` 等门暴露）；③Linux 容器解码档选错——误用早期无汇编手编档导致 `22`、`50` 的 bframes 断言失败。①②随批修复并先红后绿（提交 `ecf30a4`、`ec8556e`；C 示例两种模式与 C# 绑定警告当错误编译的定向验证引用修复线在同一份代码上的记录，本机留档 `.local/tests/fix-major-gates-20261207-104311/`，本轮未重跑），③更正为带 x86 汇编的解码档后消除。

修复后头提交 `ec8556e` 的复核读数（全部真实退出码落日志）：第 1 步四连退出码 0——fmt、clippy、`cargo test --workspace --locked --offline --features am-sdk-support/shared-frames`（19 个套件结果行合计 667 通过／0 失败／93 忽略，含新增超时归类回归用例）、发布构建；`test-previous-binding.py` 退出码 0（1.x 旧绑定被 2.0 库拒初始化）。Windows x64 门清单两轮：基线口径（解码档 `ffmpeg-h2-20261026`＋编码档 `ffmpeg-s5-encode/runtime`＋`NOENC=1`，37 门）37 绿 0 红；对表口径（`FF=ENC=ffmpeg-s5-encode/runtime`，34 门）33 绿 1 红——`67-archive` 为对表口径固有的配对结构性红（脚本内 `decode_runtime_readback` 以编码档当解码档用，`write-entry-unsupported` 检查期望 6 实得 0；基线口径轮同门通过），该轮供运行库重出线逐门对表，对表基准 DLL 为 `am_camera.dll` SHA-256 `20b7e230b4cc6c2da2bb0547289d14d79c004c2917ba2f2584bdb976229f6186`、`am_vision.dll` SHA-256 `ffaea7f502fffaa945e62517807bfe9436e82cb8fc74e0eba35c3b27f369b3d1`（Windows 构建字节不可重现；两库 `am?_get_version_info` 报告 `abi=2.0`、`source_commit=ec8556e34bbe434aed03dc32b8db235c883f2937`、`source_state=clean`、`profile=release`、`support_shared_frames=enabled`）。Linux x86_64 容器 37 门（REF=`ec8556e`，FFRT=带 x86 汇编解码档、ENC=留档编码档、`NOENC=1`）37 绿 0 红；容器制品 `libam_camera.so` SHA-256 `f62acc03dfc79d33ecfc46d612badaaec8b00d994ea6492a5ac712e65961b94b`（4,999,864 字节）、`libam_vision.so` SHA-256 `539d873f0f76e00d0b6b54352cc7d09c75f16b3ddf5fbdcf8d4c8fd91770b3f1`（3,143,280 字节，与首验批字节相同）；导出计数 `amc_` 104、`amv_` 67。解码基线计时门（65）Windows 两轮与容器均通过，但本机该时段等不到安静窗口（逐 30 秒采样随档留底），按口径标「参考」读数，正式读数归跨平台事项。逐门退出码与命令见本机留档 `.local/tests/remove-encrypted-d-20261207-095457/`（首验批）与 `.local/tests/remove-encrypted-d2-20261207-111838/`（修复后批，含 `windows-gates-baseline.tsv` 与 `windows-gates.tsv` 对表）。Linux ARM64 已于 2026-12-08 设备批补测（主干快照 `5b78fb6`，Jetson Orin Nano，L4T R36.4.7 / JetPack 6：整组 37 门全部退出码 0，读数见「跨平台交付验证状态」表 Linux ARM64 行）；安卓仍未测（缺基线）。随包 Windows 运行库去除加密组件的重出与登记在另一批进行。

### 运行库重出登记（2026-12-07，请求二）

随包 Windows FFmpeg 编码档运行库已按去除传输加密的配方重出并登记。产物为 Windows x64 编码档六件（avcodec-63、avformat-63、avutil-61、swresample-7、swscale-10 加 MSYS2 预编译 `libx264-165.dll`；GPL-2.0-or-later；协议 file、tcp、udp、rtp、http、rtmp，无 HTTPS/Schannel 与 tls），归档于本机 `.local/runtimes/ffmpeg-win-x64-encode-20261207/`；构建记录逐字节入库 `sdk/runtime/ffmpeg-build/encode-20261207.json`（SHA-256 `7b744cec…`，与归档一致），`minimal-20261026.json` 原字节保留为历史记录。材料锁五 DLL 哈希换新、`libx264-165.dll` 字节不变（换新映射见[验证记录](verification/runtime-encode-rebuild-20261207.md)）；Windows 编码档构建说明现行化；构建脚本新增 pkg-config 开工自检（缺失即失败并给补装指引）。

官方对表读数（同一对发布库：`am_camera.dll` SHA-256 `20b7e230b4cc6c2da2bb0547289d14d79c004c2917ba2f2584bdb976229f6186`、`am_vision.dll` SHA-256 `ffaea7f502fffaa945e62517807bfe9436e82cb8fc74e0eba35c3b27f369b3d1`，受验提交 `ec8556e`；FF 与 ENC 同指新运行库）：34 道门与请求一验证批对照轮（旧 s5 编码档）**逐门退出码相同**——33 道为 0，`67-archive` 两侧同为 1（编码档口径下门脚本固有：`--read-runtime-dir` 按定义只收解码档，读回子进程先断言写入入口不支持，失败前读数两侧一致）；本机该时段有外部负载，计时类读数仅作参考。逐门读数见本机留档 `.local/tests/tb11-20261207-092819/gates-final/`，本批登记与打包验证证据见 `.local/tests/tb12-20261207-121219/`。完整 Windows 候选打包当时未通过（真实退出码 1，受阻于与本批改动无关的两个既有登记缺口，详见[当时验证记录](verification/runtime-encode-rebuild-20261207.md)）；2026-12-08 复跑通过（真实退出码 0）：ORT CPU 对账件改用锁钉 cp312 wheel 的解包目录、材料锁 DML 组加 `packagingScope=verification-only`（验证专用登记，不随包），manifest 判读五判据全过——CPU 件哈希＝`66e62f7b…`、FFmpeg 六件＝2026-12-07 重出值、gaps 含验证专用注记且无材料缺口、`licensing.status=materials-present-review-required`、`distributionApproved=false` 口径不变，读数见[复跑验证记录](verification/complete-candidate-20261208.md)。未测（本批未安排）：Linux ARM64 已于 2026-12-08 设备批补测（见「跨平台交付验证状态」表 Linux ARM64 行）；安卓仍未测（缺基线）。

## 凭据提供方认证重试锁存（2026-12-08，#52 止血批，已随 v0.9.0 发布）

凭据提供方模式的认证重试放大缺陷已修（议题 #52 止血部分，分支 `pm/auth-credential-unchanged`，基线 `4d023a9`，未推送未合并）：认证被拒后 SDK 以进程内键控摘要（RandomState 键控 SipHash，不保留明文凭据）锁定被拒凭据内容；提供方取到内容相同（即使版本号更高）的更新视为无效——不写凭据、不触发重连，停留 `AM_SRC_AUTH_WAITING`，源句柄最近失败详情记 `camera.credentialUnchanged`；`amc_credentials_invalidate` 与 `amc_credentials_set`/`amc_credentials_set_provider` 清除该锁定（清除后相同内容可恢复一次，再被拒重新锁定）。静态凭据、提供方失败/超时与刷新路径行为不变；C ABI 主/次版本、结构布局、导出面零变化（详情串经既有 `amc_get_last_error`/请求快照通道带出，无新增公开接口）。受管模式锁存与 `AM_EVENT_AUTH_REJECTED` 不在本批（设计稿 managed-rtsp-auth-guard §5.1–5.3 另批推进）。

验证读数（Windows x64，工作树独立编译目录，命令与真实退出码落日志 `.local/tests/tb16-auth-unchanged-20261208-081429/`）：先红后绿——红轮新用例 3 全红（`cargo test -p am-camera-ffi --lib sources::credentials_tests` exit 101：无 credentialUnchanged 详情、无效更新被应用且多一次代次递增）；修复后同命令 3 用例全绿、`cargo test -p am-camera-ffi --lib` 149 通过/0 失败/25 忽略（exit 0）；`cargo fmt --all -- --check` exit 0；`cargo clippy -p am-camera-ffi --all-targets --locked --offline -- -D warnings` exit 0；`check-doc-coverage --check` 与 `check-zero-semantics --check` exit 0；`check-boundary` exit 0（受控源 323 文件/13 项豁免；四处指纹登记：credentials.rs、sources/mod.rs、sources/tests.rs、新增 credentials_tests.rs）。合同与文档同步：dual-dll-abi §2.2 凭据提供方行为句与 §7.2 authFinalFailed 行内注、CHANGELOG Unreleased（Refs #52）、sdk/INTEGRATION.md 凭据提供方注意事项、本页登记。文档覆盖核对：README 中英文入口、示例与 docs/SUPPORT.md 不适用——本批无能力面、接入方式与支持范围变化，仅缺陷修复与合同行为澄清。未验：真实相机/RTSP 链路端到端（无真机，合成夹具只覆盖凭据工作线程边界与状态可观察面）、Linux/安卓（纯 SDK 改动，随跨平台批次节奏）、Python/C# 绑定冒烟（无 ABI/常量/导出变化，按影响面取舍未跑）。

## RKNN 后端合同与查询层（2026-12-07，合同先行批）

RKNN 后端的合同与查询层已随 C ABI 2.1（131073，兼容新增）落地（见议题 [#41](https://github.com/xiaoyanse/framebraid/issues/41) 与 OpenSpec `add-rk3588-npu-backend`）：`AM_BACKEND_RKNN=5` 尾追、后端矩阵第六行查询语义（Windows 上 hw=0、deps=0、note 报平台不支持；仅 Linux aarch64 与 Android arm64 为目标平台域）、推理硬件报告 device_probe 可选成员 `npu`、有序选择候选值域放宽到 5。**引擎实现进行中、未实测**：当前构建 backend=5 按候选失败处理（`sdk.notSupported`，错误详情说明引擎批次未落地）——有序候选 `allow_fallback=1` 时该失败记入选择报告并转下一候选；旧式单后端入口、仅 RKNN 候选与 `allow_fallback=0` 确定性返回 6（2026-12-07 修订，单测先红后绿）；设备实测随引擎批次，运行库分发闸未解除前不进任何发布候选包（标「待授权，未随包」）。Jetson 两处合同文档语义补充（Linux aarch64 显式探测说明与 CUDA 行平台注记）随本批落地，Jetson 代码批次进行中、未实测（`enable-jetson-cuda-inference`，议题 #42）。`sdk/INTEGRATION.md` 与 `docs/SUPPORT.md` 的 RKNN 行留到引擎批次再写。冻结基线 r20 → r21（r20 原字节归档 `sdk/abi/history/freeze-v2.0-r20.json`）。

## PR #30 异步请求故障快照与本地集成候选

合同先行提交 `539e6953f3f5f47bcaee0673a6bf047d88858a29`；实现候选 `dd6fca866bc1d81cabbd4170ce4269d363d597f7`（分支 `handoff/issue17-async-snapshot`，PR #30，未推送）。相机与视觉请求快照从各自请求记录读取 `fault_class`：成功为 `AM_FAULT_NONE`，失败使用现有分类；请求 ID 之间不覆盖或继承，C ABI 布局保持不变。相机保留 TLS 原始分类，即使 TLS 与网络错误共享 `AM_ERR_CAMERA_UNREACHABLE` 状态码。

Windows 本机定向验证：相机 FFI 138 通过、25 忽略；视觉 FFI 88 通过、23 忽略；改动 crate clippy、三生成器、ABI 冻结、绑定、文档覆盖、受控源边界与格式检查通过。完整命令及退出码见[PR #30 验证记录](verification/pr30-async-snapshot-20261204.md)。未验：真实 HTTPS/TLS 相机请求端到端回环、真实 ORT 推理失败路径、Linux/其他平台及现场设备；以上状态仅适用于该历史 SHA，当时未推送且没有该 SHA 的远端 CI。此记录不是发布或现场验收。

### 评审返修：同步与异步类别一致性

评审发现旧本地候选 `f3239f54d183a866ae38a75fea301da65b7bd704` 的新源同步错误历史类别为 `AM_FAULT_NONE`，异步为认证/网络/资源/解码类别 2/1/3/5。实现候选更新为 `d7fd76b68cfc919278fafdc7c06dc000de1408fc`（父 `a8a831932c4a3a1cc990ae6942fe840531a1966c`，其父为上述 `f3239f54...`；分支 `handoff/issue17-async-snapshot`，PR #30，均为本地候选、未推送）。相机同步抓拍现在记录同一详细错误映射；认证最终失败保留既有状态码并归类 `AM_FAULT_AUTH`。视觉同步推理从终态请求记录复用类别。成功调用不清除对象最近一次失败详情，异步终态仍按 request_id 隔离且不可变；C ABI 布局未变。

Windows x64 随包 Release DLL 的公开 C ABI 合成回环：认证、网络、资源、解码分别同步/异步一致为状态码/类别 `503/2`、`506/1`、`8/3`、`509/5`；TLS 同步和异步均为 `506/6`。同一认证源再次请求给出既有最终失败码 `504`、类别 2。网络请求后成功，成功为 `AM_FAULT_NONE`，先前请求快照仍为 `506/1`。合成 ONNX Gather 越界通过实际 ORT 执行，同步与异步均为 `1019/AM_FAULT_NONE`（该错误按既有映射无故障类别）；随后成功请求及先前失败记录均保留各自快照。命令、原始退出码和受验 DLL/模型路径记录见[验证记录](verification/pr30-async-snapshot-20261204.md)及忽略证据目录 `.local/evidence/pr30-r1/`。

本地相机 FFI 140 通过、25 忽略，视觉 FFI 89 通过、23 忽略；格式、双 FFI clippy、Release 构建、三生成器、ABI 冻结、绑定、文档覆盖、边界、零语义、空白与 ABI 差异检查，以及 C ABI 回环/组件命令退出码均为 0。实际证据只覆盖 Windows x64 合成回环和组件，不代表真实相机、RTSPS 受信恢复/出帧、生产模型下所有 ORT 故障类别、Linux/其他平台或现场验收。该验证记录对应的历史 SHA 当时尚无远端 CI。

### 共享源别名请求错误隔离

双句柄串写失败实际对应旧候选 `fe9cd0e848aff5581049de85eb257182a0e96d9f`：独立评审日志 `.local/evidence/pr30-independent-712bade2/alias.log` 记录 A 同步解码失败 `509/5` 后，未发请求的 B 从 `0/0` 被改写为 `509/5`。旧对照 `f3239f54d183a866ae38a75fea301da65b7bd704` 的 `baseline-alias.log` 显示 B 保持 `0/0`，不能把串写失败归属到该对照。开发方当时提供的 DLL 自报源提交 `fe9cd0e848aff5581049de85eb257182a0e96d9f`、`source_state=dirty`：相机 DLL SHA-256 `CD474FC95E7B95F0CDC2C62BF3984CCF4D7FFBB41CC9B9F7CEC6B18B4EF8628A`，视觉 DLL SHA-256 `06AD0F524351BB08F5BBE344096D93F5C2156A8F8325B1E5F6D035EF32EBF76B`。

随后对修复候选 `99bf75a8d514a0bd02d0de504f37028cbd803258` 独立构建的 Windows x64 Release DLL，自报 `source_state=clean`，实际指纹为相机 `bc8c37495ed1efb9ea77cbf5773a1806909642ed53270fdc1c733ba26c1b12ae`、视觉 `14be49f0d6aede1a7ea8e1249524976a380ff8269ec09381ad100643a69cc2c0`。该组身份、开发方 DLL 注记及独立生命周期回归分别见 `.local/evidence/pr30-independent-bffba684/identity.log`、`developer-notes.log`、`alias-lifecycle.log`；命令与真实退出码见 `ledger.jsonl`。独立 DLL 的公开 C ABI 生命周期日志确认 A 解码失败后 B 仍为 `0/0`；B 网络失败为 `506/1` 而 A 保留 `509/5`；B 后续成功及释放句柄后已取出的失败快照仍保留；关闭 B 后其历史仍可读，存活的 A 仍能请求。独立构建、相机和视觉 FFI、clippy 及上述回环命令在 ledger 中均退出 0。源工作线程故障广播的组件测试随该候选的相机 FFI 测试运行通过。

上述本地独立 DLL 与合成回环不代表真实 RTSPS 受信恢复/出帧及后续 I/O、Linux/其他平台或现场验收；远端 CI 未运行。候选未推送、未合并、未发布。完整记录见[验证记录](verification/pr30-async-snapshot-20261204.md)。


### 最新主干集成状态

PR #30 远端 head `478972c8928900387d9079b661384914a66402a5` 的 Windows Rust、Ubuntu Rust 与 ABI generator drift 三项 CI 均已通过。当前工作树在该 head 上真实 merge 远端 `main` `01b8e61dd784710740ee57ac5240869b5cdec16e`；本轮随后保存该合并，并接入 #26、#28、#27。Windows x64 两个 FFI 包的本机回归、工作区 Clippy、ABI 生成与冻结、绑定、文档、零语义和来源边界检查均通过。远端 CI 以最终 PR 候选为准。下列验证记录中较早候选的本地状态和未验范围均按各自 SHA 保留。

## TLS 运行库源码 GMP 路线（PR #28）

Linux ARM64 从冻结归档以默认配方原生重建，十库 ELF 无 RPATH/RUNPATH，迁移目录后实际装载源码 GMP 6.3.0。Linux x86_64 复验系统 GMP 6.2.1。Android 实验十库与链接探针摘要复建一致，保留 4 KiB 设备的 APK 装载证据和 `releaseEligible=false`。实测与待验范围原文已归档至 `.local/archive/remove-encrypted-20261207/`（原 `docs/verification/pr28-linux-arm64-tls-runtime.md`，本地留档不入库；相关能力已随 2026-12-07 加密移除下线）。

## 相机 TLS 跨平台合成回环（PR #26）

Windows x64 随包 Schannel 与 Linux x86_64 容器 GnuTLS 已使用含 #24 接线的 Release SDK 实测 RTSPS、HTTPS MJPEG 与 ISAPI。Windows 17 案和 Linux 18 案均退出 0。两平台过期 RTSPS 均为 TLS 6、506 及签发者不受信，未取得过期专指日志。Linux 容器可信 RTSPS 出帧，可信链下错名可独立识别。构建身份、真实退出码、适用范围和未验项原文已归档至 `.local/archive/remove-encrypted-20261207/`（原 `docs/verification/pr26-camera-tls-loopback.md`，本地留档不入库；相关能力已随 2026-12-07 加密移除下线）。

## 模型档案实例配置（本地候选）

五类固定视觉档案的配置、诊断与 RAW 对照已在 Windows x64 CPU 上通过合成模型验证。锁定 Pose 的同路径复核输出一致，ABI 1.9 布局保持一致。MET-2 读数及待验范围见[模型档案实例配置验证](verification/sdk-profile-config-20261204.md)。

评审返修补验了配置 PROFILE 的 DOUBLE 输入诊断和 JSON 置信阈值的精确范围检查。Windows Release 反例、五类回归和同路径 MET-2 读数见[评审返修验证](verification/sdk-profile-config-20261204.md#评审返修)。

## Issue #32 探测证书故障类别

在 `AM_PROBE_PENDING=5` 后追加 `AM_PROBE_TLS=6`，仅当现有 I/O 分类器明确报告证书或 TLS 握手拒绝时使用；一般网络错误仍为 `AM_PROBE_UNREACHABLE`，既有超时、认证、不支持、资源和关闭结果保持原映射。C ABI 保持 1.9（65545），候选结构布局、函数签名和旧状态值不变。冻结记录从字节不变的 r18 归档前进到 r19。Windows x64 本地 Release DLL 的 ISAPI HTTPS 合成不受信证书探测返回 TLS 类别；探测前后夹具 TLS 拒绝计数增加 1，HTTP 请求和明文计数均未变化。

候选构建、命令退出码和限制原文已归档至 `.local/archive/remove-encrypted-20261207/`（原 `docs/verification/issue32-probe-tls-20261205.md`，本地留档不入库；相关能力已随 2026-12-07 加密移除下线）。以上是本地合成回环与组件验证的历史记录，不代表 Linux/Android 状态映射、其他 TLS 后端、真实相机或现场验收；既有 PR #26 Linux x86_64 TLS 回环不验证本次探测状态新增。该状态随加密移除一并撤销，尚未发布过。

合法 F32 配置模型在 Windows 随包 OpenVINO Native 非严格模式下，路径与内存加载均已实证回退到 CPU 并成功推理。严格模式和真实配置失配的对照见 [OpenVINO Native 回退返修](verification/sdk-profile-config-20261204.md#openvino-native-回退返修)。

## 未发布：传输安全故障诊断（Issue #14）

| 入口与平台 | 已有证据 | 待验范围 |
| --- | --- | --- |
| HTTPS MJPEG 流、ISAPI HTTPS 同步抓拍（rustls） | Windows x64 在 PR #21 的实现构建上通过自签证书拒绝、连接被拒和超时回环对照（22 条断言）。五类原因映射有单测。实现 `b9d6c22`，合入 `4b1022a` | 错名、有效期等其余原因的 SDK 回环实测及其他平台验证 |
| RTSPS，Windows x64（Schannel） | PR #24 本地最终候选 `386a38e9` 的 `shared-frames` Release DLL 通过 PR #25 合同指定的合成回环独立验收。截止、取消、关闭、双候选及同一源句柄错误快照覆盖的证据见下文 | 真实 RTSPS 受信恢复 `LIVE`、出帧及后续 TCP I/O、可信链下的独立错名、过期证书和现场验收仍待验证 |
| RTSPS，Linux x86_64 容器（GnuTLS） | 早期 SDK 回环证据覆盖可信源出帧、两种证书拒绝及不回退明文（`c3b6512`）。运行库探针可区分不受信和主机名不匹配，分类设施 `4e34687` | 含 RTSPS 接线的 SDK 分型、重连错误快照及过期证书待 PR #26 回环实测 |
| RTSPS，Linux ARM64、Android arm64 | 本批无设备证据 | 加密读取及故障诊断待真机验证 |

**PR #24 旧候选本地 Windows x64 回环**对应 `786640a67356d4632866ba76420f946d54fea548`。受验 `am_camera.dll` 的 SHA-256 为 `10b7916f82a59b2ce8e604e6f423c7bfa79b27ca848033fd40ea69e6dcbc93b5`，构建输入的差异指纹已与该提交核对。测试沿用宿主证书信任存储与 hosts 配置。以下读数仅适用于该旧候选。

- 签发者不受信与主机名不匹配两个夹具均在第二次连接失败进入 `RECONNECT_WAIT` 时报告 `fault_class=6`。`amc_get_last_error` 的错误码为 `506`，故障类为 `6`，文案均为 `tls: certificate issuer not trusted`。错名夹具的根证书也未安装，Schannel 在两种情况下均报告签发者不受信，可信链下的独立错名仍待验。
- RTSPS 连接被拒时报网络类 `1`。明文 RTSP 对照拉取 3 帧并进入 `LIVE`，故障类 `0`。单源已开始 TLS 握手并卡住时，关闭订阅与源耗时 `113.352 ms`，该读数只覆盖此场景。已在 SDK 实际加载的 `avutil-61.dll` 实例上确认 Windows 默认日志回调恢复输出。
- **打开预算偏差**：排队探测请求预算为 `200 ms`，实耗约 `5097 ms`，超出该请求自身预算。
- **错误快照偏差**：同一源句柄先报 TLS 错误 `506`、类 `6`，随后连接被拒、当前故障转为网络类 `1` 时，`amc_get_last_error` 仍携带前次 TLS 诊断。

**PR #24 父候选本地 Windows x64 独立复验**对应 `d27a4144903efb4e4c20daa916e8e155fec1711f`。独立评审回报 `review-5fd17244-r2` 以命令清单及同名日志记录结果。受验 `shared-frames` Release `am_camera.dll` 自报该完整 SHA 和 `clean`，SHA-256 为 `0a13a9d51bbee953ffdb32cc51b65e094f033b6fc631111903c4479deda14f01`。以下结果仅适用于该本地候选。

- 排队探测预算 `200 ms`，实测 `201 ms`，返回 `AM_PROBE_TIMEOUT`。排队源关闭预算 `600 ms`，实测 `4.667 ms`，持有方仍在握手，排队源未进入原生连接。已进入 TLS 握手并卡住的源，关闭订阅与源实测 `114.749 ms`。
- 排队至少 `650 ms` 后获准打开，第二端收到 TLS ClientHello。配置总预算为 `1200 ms`，独立复验首测为 `1208.204 ms`，超出预算 `8.204 ms`。据本群评审回报，同一 DLL 追加五次的端到端读数为 `1304.388`、`1229.265`、`1217.919`、`1234.043`、`1223.013 ms`。六次均返回 `AM_PROBE_TIMEOUT`，端到端耗时均超过配置预算。证据支持该候选的排队和原生打开共用截止时间。`1550 ms` 仅用于夹具断言，以识别预算重置。以上两组历史数据均早于 PR #25 合同修订，最终候选按修订合同独立验收，见下节。
- 真实回环中，同一源句柄先报 TLS `506`、类 `6`，随后连接被拒，当前故障和错误快照均更新为网络类 `1`，快照错误码为 `505`、文案为 `camera.timeout`。恢复 `LIVE` 后当前故障归零、最近失败快照仍保留，覆盖证据来自同一源句柄的组件测试。真实 RTSPS 回环覆盖到拒连，恢复 `LIVE` 待验。
- 不受信夹具和同时使用不受信证书的错名夹具均报 `506`、类 `6` 及签发者不受信文案。明文 RTSP 对照拉取 3 帧并进入 `LIVE`，实际加载的 `avutil-61.dll` 恢复默认回调输出。

### PR #25 单候选同步探测预算

- **本地最终候选与证据**。PR #24 候选为 `386a38e99abe6ad3d6da27296244f317239eb493`，父候选为 `d27a4144903efb4e4c20daa916e8e155fec1711f`。独立评审 `review-02bb8385-r1` 按 PR #25 合同提交 `7eedb522ed66c7efe4ad62f2fd2cfdd38410098f` 判定。隔离工作树构建的 Windows x64 `shared-frames` Release `am_camera.dll` 自报该完整候选 SHA 和 `clean`，DLL SHA-256 为 `0301d428bbf7e4032cad67cf720354f830b69f89fd9c614b0c8ea58290b89b45`。
- **合同与验收上限**。本次输入预算为 `1200 ms`，从 ABI/API 入口建立单候选绝对截止，SDK 准备、全进程探测队列、线程派发、RTSPS 分类窗口及原生打开共享该截止，进入原生前重查剩余时间。截止后不得开始新的打开或延长预算。同步 API 等待已开始的原生打开退出及清理，截止耗尽时以候选状态 `AM_PROBE_TIMEOUT` 返回。指定 Windows x64 合成回环从调用到返回的验收上限为 `1350 ms`，包含原生轮询观察中断、清理和调度余量。结论适用范围仅为该场景，硬实时性及其他平台不在验收范围内。[ABI §2.4](design/dual-dll-abi.md#24-视频源b04-认证流程--b12-源身份--b13-状态机与故障分型)
- **独立实测通过**。干净 DLL 的 20/20 轮均观察到第二端 TLS ClientHello 并返回 `AM_PROBE_TIMEOUT`，调用到返回实测 `1211.3751–1309.3837 ms`，最慢一轮距上限 `40.6163 ms`。各轮主机 CPU 忙碌率 `20.94%–53.60%`，平均 `36.02%`。独立评审的 `review.txt` 绑定候选与合同，`release-identity.log` 记录 DLL 自报信息，`deadline-sample-01.log` 至 `deadline-sample-20.log` 和 `sample-load.jsonl` 保留原始读数，`commands.jsonl` 中 51 条命令均退出 0。
- **定向回归**。全进程队列与 RTSPS 分类窗口各以 `200 ms` 预算单独探测，分别耗时 `200.639 ms` 和 `200.539 ms`，均返回 `AM_PROBE_TIMEOUT`，过期请求均未建立原生连接。排队与活跃握手时取消上下文，分别在 `10.796 ms` 和 `110.382 ms` 返回 `AM_PROBE_PENDING`。预算为 `600 ms` 的排队源关闭耗时 `4.595 ms`，窗口持有方仍在握手。单工作线程下两个候选各用 `200 ms` 预算，两端分别持有 `217.8434 ms` 和 `215.7694 ms`，总耗时 `444.802 ms`，两候选均超时。真实同源 RTSPS 从 TLS 失败转到拒连时，错误快照从 `506/TLS 6` 更新为 `505/NETWORK 1`、`camera.timeout`。明文 RTSP 对照拉取 3 帧并进入 `LIVE`。
- **待验**。真实 RTSPS 受信恢复 `LIVE`、出帧及后续 TCP I/O、可信链下的独立错名、过期证书、当前接线候选的 Linux 回环及现场均待验。Linux 回环及过期证书由 PR #26 跟踪。PR #24 最终候选的 Windows Rust、Ubuntu Rust、ABI generator drift 三项远端 CI 均待验。

## 二进制附件状态登记（2026-12-01 GitHub 实测）

实测方法：对全部 20 个标签逐个执行 `gh release view <tag> --json tagName,assets`，记录附件数并核对是否含 `am_camera.dll` 与 `SHA256SUMS.txt`；v0.8.3 另核对其校验清单与构建记录中的两个 DLL 哈希（一致）。v0.8.5（2026-12-02 发布）不在当日盘点内，发布时另行核对：`gh release view` 六资产字节数与本地一致，下载回验逐字节相同。v0.8.6（2026-12-02 发布）与 v0.8.7（2026-12-03 发布）同法核对，结果相同。

| 状态 | 版本（括号内为附件数） |
| --- | --- |
| 按现行清单六件齐全 | v0.8.7(6)、v0.8.6(6)、v0.8.5(6)、v0.8.3(6)、v0.8.0(6)、v0.7.2(6)、v0.7.1(6)、v0.7.0(6)、v0.4.0(6)、v0.3.2(6) |
| 带裸 DLL 与校验清单、少于现行六件（按当时形态保留） | v0.6.2(5)、v0.6.1(5)、v0.6.0(5)、v0.5.0(5)、v0.3.1(3) |
| 发布页无附件 | **v0.8.4(0)**——仅源码版；2026-12-01 决策人裁定不回补 |
| 仅标签、无发布页 | v0.8.2、v0.8.1、v0.6.5、v0.6.4、v0.6.3 |
| 仅整包、无裸 DLL | v0.3.0(3)、v0.2.1(3)、v0.2.0(6)、v0.1.0(6) |

历史缺项按本表登记，不回补。后续版本的附件以[发布清单](RELEASE_CHECKLIST.md)的固定清单为准。

## 跨平台交付验证状态（第一批：编译打通与回归；第二批：库名单源、运行库装载名与脚本可移植；第三批：脚本可移植、能力位按平台、Linux 独立解码器、运行库构建脚本与两处产品修复；第四批：性能基线按平台记录、持续集成 Linux 作业、安卓交付形态读数；第五批（2026-12-03）：编码、存档写与推流三入口放开 Linux 与安卓，编码档运行库与两处修复；第六批（2026-12-03）：存档读回评估；新平台二进制未发布）

决策人 2026-12-02 定方向支持 RK3588 与 Linux，按 `openspec/changes/sdk-cross-platform-delivery` 推进；本节按平台登记实测，读数与证据位置见[跨平台探路与验证记录](verification/sdk-cross-platform-20261202.md)。跨平台源码已随 v0.8.7 提供参考；Linux 与安卓二进制未发布，对外支持仍只登记 Windows x64。

| 平台 | 实测 | 状态 |
| --- | --- | --- |
| Windows x64 | 第一批：静态十门、全工作区静态检查、受影响 crate 测试 513 通过 / 0 失败 / 92 忽略、两个 DLL 的发布构建与动态库层核心门，真实退出码全部为 0。第二批合入后复跑：静态十门与静态检查 0、测试 519 通过 / 0 失败 / 92 忽略、发布构建与动态库层核心门 0、八项基线与场景门 0；改动的 77 个脚本文件里 42 个真实运行通过，未通过的 6 个里 2 个是既有缺陷（已随第三批修）、1 个缺模型档案、3 个是资源与节拍门在本机对 v0.8.6 已发布构建同样失败（早于跨平台工作，已登记待查）。第三批复跑：静态十门与静态检查 0、测试 535 通过 / 0 失败 / 92 忽略、发布构建 0；单源三十一门清单在每一笔脚本提交上新旧两套脚本的退出码逐一相同，对两处产品修复前后的 DLL 也逐一相同（29 通过；不过的两项是模块生命周期的既有失败与共享帧脚本在负载下的偶发失败）；抓拍表脚本更正后对当前构建与 v0.8.6 退出码均为 0。卸载泄漏修复后（`a53bd5b`，主干构建复跑）：静态十门与静态检查 0、测试 637 通过 / 0 失败 / 92 忽略、动态库层核心门 0；模块生命周期门由对任何构建都是 1 变为 0（量 90 轮私有字节只涨约 148KB，阈值 4MB），单源三十一门清单 31 项全部通过。共享帧门更正后对 `9d351d2` 整组 31 项全部通过。第五批（2026-12-03，主干 `86dd24b` 的发布库，库代码与 `5a72f31` 一致、带共享帧特性重出）：整组门清单扩为 37 门（原 31 门 + 三入口正向 3 + 不支持模式 3）全部退出码 0；三道新门六式取读数（正向通过——编码门 35 帧 → 35 个 Annex B 包，不支持三式返回 6 与合同详情）；Windows 装载修复（`dac971a`）与文件源首包修复（`5a72f31`）各有红、对照、绿链；默认单测 am-camera 95 例、am-camera-ffi 134 例通过，全仓 clippy 零告警。第六批（2026-12-03，主干发布库，库代码与第五批相同）：存档门加解码档运行库读回臂（`f22c0a3`）——不支持模式 0、带读回臂 0，解码档上下文读回 45 包、首包 pts 0，与编码档读回逐项一致 | Windows 卸载泄漏、运行库依赖解析及文件源首包三处修复已随 v0.8.7 发布，C ABI 不变（见下方 v0.8.7 快照） |
| Linux ARM64（Jetson Orin 真机，Ubuntu 22.04） | 第一批：静态检查 0、工作区测试 497 / 0 / 92、发布构建无告警。第二批快照：发布构建 0，导出 104 与 67；生命周期、绑定装载、抓拍、探针四项不改脚本即通过。第三批按交付形态（发布构建加正式配方的解码档 FFmpeg 运行库）跑同一份三十一门清单：从 13 项通过依次到 18、26、28、29；解码对 FFmpeg 8 参考的最大误差 0；解码基线记录入库后复跑 30 项通过；冷跑持续集成同四条命令：格式 0、静态检查 0、发布构建 0，工作区测试 518 通过 / 0 失败 / 92 忽略（19 个套件）。第四批（九）（`da27169`）：改动前「视觉库初始化并关闭后卸载、相机库重新装载、新线程首次 `amc_init`」第 2 轮必现段错误（退出码 139）；改动后两个 `.so` 动态段 NOW NODELETE，收窄矩阵九个场景各 6 轮全 0、此前会崩的四个场景各 100 轮全 0，1000 轮四场景累计增长 0.43～0.82MB、末 10 轮无变化，单源清单除模块生命周期外全部退出码 0。第四批（十二）（`64d5d5a`，只动测试工具）：模块生命周期门的 Linux 资源读数分支已补——主线程段 100 轮私有字节增长 0、工作线程段 40 轮增长 28,672，单源清单整组 31 项全部退出码 0（含这一门与能力位门）。第五批（主干快照 `5a72f31` 发布构建 29 秒、告警 0）：整组 37 门全部退出码 0——编码门 35 包、IDR 在 0/10/20/30、SPS 320×240、编码 81 毫秒；存档门读回 45 包、首包 pts 0、首包 NAL 7/8/6/5/5/5、三段文件在位；推流门 110 帧写出、读回 20 帧 320×240、最差块均值偏差 1（容差 12），断线对照臂写返回 505（15040 毫秒）、状态 DISCONNECTED、4 次尝试、退避 8000 毫秒；三入口对解码档运行库返回 6 与合同详情。第六批（主干快照 `f22c0a3` 发布构建，告警 0）：整组 37 门全部退出码 0，存档门含解码档读回臂通过（读回 45 包、首包 pts 0）。加密接入移除合并后的设备复核批（2026-12-08，主干快照 `5b78fb6`，Jetson Orin Nano，L4T R36.4.7 / JetPack 6，`NOENC=1` 基线口径）：整组 37 门（31 基础＋编码档正向 3＋不支持模式 3）全部退出码 0；解码基线计时门（65）退出码 0、读数按参考值记（设备桌面会话在用、非安静窗口口径）；制品 `libam_camera.so` SHA-256 `91c2b7ab51614209b736514482667eb552d229a2650e44f56b66b16b8053b352`（`amc_` 导出 104）、`libam_vision.so` SHA-256 `e8ffacd01278b013b2a365d4dc67690e3c3e084afdd084444d0f9c68839967fb`（`amv_` 导出 67）；证据本机留档 `.local/tests/tb15-jetson-device-20261208-072432/` | 软解、抓拍、节拍、并发装载与关闭、CPU 推理、装载失败后的恢复、不支持能力的明确返回码、装载诊断已有交付形态读数；卸载后重新装载即崩已定性并处置；编码、存档写与推流三入口在编码档运行库下取到整组读数（2026-12-03）；加密移除合并后的复核批已补测（2026-12-08，Orin Nano；Orin NX R36.4.3 未跑，安卓仍未测） |
| Linux x86_64（容器） | 第一批：同上。第三批：从 18 项依次到 25、27、29，与 ARM64 真机逐门对应；解码对参考的最大误差 2（容差内，运行库须带 x86 汇编构建）；解码基线记录入库后复跑 30 项通过；持续集成同四条命令在合入测试修复后的主干上：工作区测试 518 / 0 / 92、发布构建 0（格式与静态检查本机容器没跑成，组件缺失）。第四批（九）（`da27169`）：两个 `.so` 动态段 NOW NODELETE；单源三十一门清单 30 项通过（未过的一项仍是只在 Windows 有资源读数分支的模块生命周期门）；线程模式 300 轮私有字节只涨 98,304（改动前同一序列逐轮线性涨 337,844、300 轮共 101,015,552）。第四批（十二）（`64d5d5a`）：模块生命周期门取到 Linux 读数——主线程段增长 0、工作线程段 40 轮增长 20,480，这一门退出码 0，整组 30 项通过，未过的解码基线门是计时门（主机有负载的读数按环境噪声分账，待机器安静后复跑整组）。第五批（主干快照 `86dd24b` 容器内发布构建 9 秒）：整组 37 门全部退出码 0（含解码基线计时门；跑的时候主机不保证安静，计时读数按参考值记）——编码门 35 包、IDR 在 0/10/20/30、SPS 320×240、编码 23 毫秒；存档门读回 45 包、首包 pts 0、首包 NAL 7/8/6/5/5/5、没有错标包、三段文件在位；推流门通过（37 秒，含断线对照臂）；三入口对解码档运行库返回 6 与合同详情（mp4 / flv）。第六批（主干快照 `f22c0a3` 容器内发布构建）：整组 37 门全部退出码 0，存档门含解码档读回臂通过（读回 45 包、首包 pts 0）；计时门读数仍按参考值记 | 同 ARM64；没有真机，显卡路径未验 |
| 安卓 ARM64（RK3588 平板，安卓 12） | 第一批：NDK r27c 交叉编译通过，13 个测试可执行文件在平板上运行 497 / 0 / 92，两个 `.so` 构建成功。第四批续（交付形态，C 检查程序，主干 `fc2e78f` 的交叉编译产物）：13 个测试可执行文件 517 / 1 / 92（失败的是一条平台相关断言的测试，已修，平板上未重跑）；CPU 推理、缺运行库 1027、装载失败后的显式恢复、宿主先装载另一份运行库 1026 都通过；安卓版 FFmpeg 五个库已在平板上装载；试验性构建上 H.264 与 HEVC 软解对参考的最大误差 0。第四批（五）（六）（正式构建 `2048baf` 的交叉编译产物）：独立解码器放开，能力位 34860 / 15，H.264 与 HEVC 各 12/12 帧、最大误差 0，四种像素格式与缩放通过，优先硬解回退软解；两个库带不可卸载标记，100 轮装载卸载循环通过、空闲线程键与驻留内存都不逐轮增长；相机库测试可执行文件 129 / 0 / 25。第四批（七）（正式构建 `593f9d5` 的交叉编译产物）：抓拍类能力位放开，与 Linux 同一组位集，能力位 40956 / 15；抓拍管线四个模式、解码与像素格式回归、单元测试实跑都通过（PM 在平板上复跑一致）；原生装载诊断在正式构建上取到读数（缺库、缺组件、坏文件、缺导出符号、主版本不符五个相机用例与对照，视觉库两种坏运行库；PM 复跑一致）。全量单元测试实跑与结构布局断言取证完成（2026-12-03）：交叉编译 13 个测试可执行文件退出码 0，平板上 13 个套件逐个退出码 0、合计 520 / 0 / 92，与 Linux ARM64 真机逐套件一致；结构布局断言 872 条通过（NDK clang 以 `-Werror` 编译退出码 0、平板上运行退出码 0）；随包两个 `.so` 在 Linux 标记改动前后逐字节相同（动态段本来就是 NOW NODELETE）。第五批（2026-12-03，主干 `5a72f31` 代码的交叉构建产物，NDK r27c、API 30，编码档与解码档运行库各一份）：C 检查程序五用例全部退出码 0——是五用例、不是整组门清单；编码 35 包、IDR 在 0/10/20/30、pts 0 到 34 单调、关闭态 CLOSED；存档 45 帧写成单文件、FILE 源加编码流订阅读回 45 包、首包 pts 0、IDR 在 0/10/20/30/40；推流 60 帧按约 33 毫秒节拍写出、已写字节 231612、状态 CONNECTED、重连 0（断线对照臂与读回画面色块比对臂这轮没做，推流正向只断言状态与字节）；解码档运行库下三个入口各返回 6、句柄为空、详情与合同逐字一致（libx264 / mp4 / flv）；rtmps:// 打开推流返回 500。推流两臂补测（2026-12-03）：同一进程读回 20 帧、最差块均值偏差 1（容差 12）；断线对照写返回 505（15097 毫秒）、DISCONNECTED、4 次尝试、字节不回退、重启后重连。第六批（2026-12-03）：解码档运行库读回臂没有在安卓上单独测（与 Linux 同一份代码，如实记未测） | 已有交付形态读数：CPU 推理、装载诊断、两处修复、独立解码器、解码类与抓拍类能力位、原生装载诊断、全量单元测试与结构布局断言；装载卸载循环已定性并处置；编码、存档写与推流三入口已有 C 检查程序五用例读数（2026-12-03，推流正向只断言状态与字节） |

未验：显卡与 NPU 加速；安卓推流门的不可达地址对照臂（断线对照臂与读回画面色块比对臂已于 2026-12-03 补测通过）；安卓的解码档读回臂没有单独测。编码器、推流、存档三组导出已在 Linux 与安卓放开（`10e65ae`，整组与五用例读数见上表及[验证记录](verification/sdk-cross-platform-20261202.md)「第五批」一节）：须配编码档运行库（Linux 与安卓三个目标已建成，留档见验证记录），给解码档时返回 6 并带部署指引详情；两档运行库都不带传输层加密。决策人 2026-12-03 定：新平台二进制随之后的正式版本一起发、不单独发预览版；新平台运行库补传输层加密（HTTPS / TLS），排在 Windows 修复版之后实施。（2026-12-07 产品方向调整：相机加密接入整体移除，见议题 #48；此项不再适用。）遗留：`rtsp.rs` 老读取器（不在两个 DLL 的导出路径上）对本地文件同样丢首包，未修；Windows 装载与文件源首包两处修复与卸载泄漏修复（`a53bd5b`）随 Windows 修复版 v0.8.7 交付（2026-12-03 定版，发布核对见下文 v0.8.7 快照）；v0.8.6 及更早的已发布版本带修复前的行为。「不带凭据的源只订解码帧不出帧」已诊断为按设计（源停在等凭据态、不发起连接，注入凭据后同一订阅自动出帧；合同 §2.6 已补文字，2026-12-03），不列为缺陷。「视觉库装载不带搜索标志」经核实无需修改（不带标志的几处只装系统库或自成一体的库，2026-12-03），不列为遗留。许可登记两项未闭合：安卓的推理运行库包不带许可文本，正式分发前要随附并核对；Windows 版 `libx264-165.dll` 的来源没细到安装包（归打包任务）。持续集成的 Linux 作业已加，远端首次运行通过（Windows 作业 635 / 0 / 92，Ubuntu 作业 518 / 0 / 92，都是 19 个套件）。官方 C 与 C++ 示例已按合同在四个平台运行（`b2e1ccc`，只动示例与说明）：带运行库目录的生命周期检查与不涉共享帧的两个示例在四个平台都通过，三个共享帧示例只在 Windows x64 通过、其余平台以 3 退出并带说明；C# 与 Python 示例不在其中。安卓的独立解码器与解码类能力位已放开（`9384cbc`，正式读数 34860 / 15），两个库默认带不可卸载标记（`2048baf`）——`dlclose` 只递减引用计数、不真正卸载，彻底重置需重启进程；Windows x64 不受这两笔影响（Linux 上两个库自 `da27169` 起也带该标记，原因不同，见验证记录「Linux ARM64 真机上卸载后重新装载、新线程首次访问即崩的定性与处置」一节）；安卓的抓拍类能力位随后放开（`593f9d5`，与 Linux 同一组位集，正式读数 40956 / 15；依据是平板上七个能力位的 C 检查程序取证，Windows x64 与 Linux 两个平台复核读数不变）（读数见[验证记录](verification/sdk-cross-platform-20261202.md)「第四批（续）」）。Windows 上这台验证机的其余既有失败在单独取证（同一份[记录](verification/sdk-w1-windows-gates-20261203.md)）：抓拍表脚本是脚本过时，已更正（`2e62d49`，只动测试工具）；模块生命周期脚本的失败是真实的卸载泄漏——两个库的卸载钩子登记在不被调用的节里，从第一版起就没有执行过——已修复（`a53bd5b`，只动两个库的钩子登记，公开接口零变化；修复随 Windows 修复版 v0.8.7 交付（2026-12-03 定版），已发布的 v0.8.6 仍带这个问题，同一进程里反复装卸两个库的宿主受影响，装载一次常驻的用法不受影响）；抓拍节拍脚本的失败是脚本自写成起的缺陷（取帧循环没有豁免超期码，订阅本身一直健康），已更正（`421a964`，只动测试工具），对当前构建与 v0.8.6 已发布构建退出码均为 0；共享帧脚本在机器有负载时的偶发失败已更正（`9d351d2`，只改脚本：断言改成有上限的轮询，超时才判失败并带出完整统计快照），访问链为何瞬时失败仍未定位，留作遗留；Linux x86_64 容器的解码基线门是计时门：第四批时主机有负载未过，读数按环境噪声分账；第五批整组 37 门通过（含这一门），但跑的时候主机不保证安静，计时读数按参考值记。正式读数未测：暂无符合口径的 x86_64 测量环境，2026-12-07 决策人裁定暂缓；容器内的功能门清单照常执行，计时读数继续按参考值记。2026-12-09 复核：已按决策人当日指示以一次性 GitHub Actions 方式补齐取证（两次运行，读数明细与判定见[验证记录](verification/linux-x64-baseline-timing-ci-20261209.md)）——计时读数按一次性实测、参考值口径在案，2026-12-07 暂缓裁定就此闭环，测量环境口径（GitHub 托管共享虚拟机）如实登记。运行库获取、合同与文档、打包见任务清单后续各组。

Android ARM64 加密运行库已有[实验配方](../sdk/runtime/ffmpeg-build/README.md#复建-android-arm64-实验运行库)。本机用冻结源码及 NDK r27c/API 30 从空目录重建，十库 ELF 闭包与 NDK 探针动态导入检查通过。正式构建入口仍拒绝 Android TLS。4 KiB 实验板通过装载、不受信 RTSPS 拒绝、明文出帧及 shell 系统信任根加载。Linux ARM64 的 SDK RTSPS 合成回环已通过。Android 应用进程的可信 RTSPS 读取、相应用例、16 KiB 页兼容及正式分发仍待验。各平台实测范围原文已归档至 `.local/archive/remove-encrypted-20261207/`（原 `docs/verification/pr28-linux-arm64-tls-runtime.md`；实验配方与构建入口已随 2026-12-07 加密移除删除，本段为历史记录）。

跨平台候选已具备[归档和逐件回验入口](RELEASE_CHECKLIST.md#package-hygiene--打包排除检查发布前必跑)。本地 Linux x86_64 Release 构建及归档、Android ARM64 NDK 交叉构建已经验证。Linux ARM64 与 Android 的设备运行，以及 Android 的 APK 装载和 C# 设备实调，仍按设备验收登记。

## Jetson CUDA 推理一期（开发完成；设备验证第一批已执行，2026-12-08 更新）

OpenSpec change `enable-jetson-cuda-inference` tasks §1–§3 的开发部分随本批完成；**状态：开发完成；设备验证第一批已于 2026-12-08 执行（Jetson Orin Nano，L4T R36.4.7 / JetPack 6），设备已验范围与未验项见下**。无 ABI 变更（`AM_ABI_VERSION` 131072 不变、无新导出、无枚举与布局变化、能力位值域不变但置位逻辑加平台门）。

**已实现（分支 `pm/jetson-cuda-dev`，基线 `5b78fb6`）**：

- 硬件探测遍历补 Linux aarch64（装载 `libcuda.so.1` 枚举设备，schema `framebraid.inference-devices/1` 不变，探测不可用如实报告）。
- `cuda_available` Linux 三判据（libcuda.so.1 文件级在场＋GPU 包提供器在场＋libcudnn.so.9 可发现——装载器解析域为准、GPU 包同目录为补充）；后端矩阵 CUDA 行 `deps_present` 同步按系统库判据（Windows 单条件不变）。
- GPU 能力位平台门：`GpuPipeline::available()` 非 Windows 恒否，能力位组装、级联入口、GPU 帧输入三处消费点一致生效；Windows x64 改动前后对照读数逐项一致（能力位 `0x13ff`、五行后端矩阵、设备探测报告；仅探测 `elapsed_ms` 随机器负载抖动）。
- 装载自检（CUDA EP 在提供器列表内断言＋取错件映射）由既有 `session.rs` 编译提供器断言承载，本批以 Linux x86_64 容器实测 CPU 包遮蔽映射（严格报 `vision.backendStrictUnavailable`、回退标注不冒充 CUDA、执行观察位不污染）。
- 材料登记：ORT GPU aarch64 wheel（jetson-ai-lab jp6/cu126 索引 1.24.0）来源与哈希（索引页锚公布值；2026-12-08 设备批主机与设备两侧复算均为该值，登记值首次实测闭环）、不随包口径与许可、获取渠道风险（旧 `.dev` 主机 2026-12-07 实测 410 Gone、已迁 `.io`）——见 `sdk/third-party/README.md`。

**设备已验（2026-12-08，Jetson Orin Nano，L4T R36.4.7 / JetPack 6，开发树 `pm/jetson-cuda-dev` 未提交工作区）**：设备探测枚举到 CUDA 设备（驱动 12.6／12060，可见 1 台）；严格 CUDA 定向装载检测档案会话实际落在 CUDA（`actual_backend=2`、无回落）；换 CPU 包时严格 CUDA 定向按 `vision.backendStrictUnavailable` 上报、不静默回落；有 CUDA 驱动时两个 GPU 能力位仍不置位；CUDA 会话的 GPU 帧输入入口与两 CUDA 会话级联（GPU 帧）入口均返回不支持（6）；GPU 推理运行库 wheel（onnxruntime_gpu 1.24.0，jp6/cu126，cp310）主机与设备两侧 SHA-256 复算均为登记值 `d980b934b9a29c1a9d6f39751edd7662b69fadd75556a10ff363773a58ce0950`（登记值首次实测闭环）。证据本机留档：`.local/tests/tb15-jetson-device-20261208-072432/`（已脱敏）。

**未验与观察项（如实）**：cuDNN 错配臂未复现（设备 cuDNN 与 GPU 包兼容，无错配件可注入）；Orin NX（R36.4.3）未跑；安卓仍未测（缺基线）；`libcuda` 文件级候选表第 4 候选（`…/nvidia/current`）与 Jetson 实际布局不符（设备在 `…/nvidia/`，候选 3 `tegra` 命中，装载域解析不受影响），留开发线后续裁决；`cuda_available` 函数级布尔正读数因测试边界限制以三判据分项取证替代；MET-2 时延与正确性对照未测；不承诺硬解、零拷贝、CUDA Graph（未测不登记）；合入 RKNN 合同线后的分支头还需在设备上复跑一轮（读数出来后另行补记）。

## v0.8.7 验证状态快照（主干线 Windows 修复版——卸载泄漏、运行库依赖解析、FILE 源首包，C ABI 1.9 不变，2026-12-03 定版）

随 v0.8.7 发布（主干线 Windows 修复版，只发布 Windows x64 二进制；定版提交 `0b74cfa6403c696217bc06c80871aac3231913eb`，标签对象 `3cf40b0564e990a276ea527e2e643dc9156d2598`）。内容 = v0.8.6 + 其后主干改动（主干快进，v0.8.6 的全部内容都在本版里）：Windows 卸载泄漏修复（`a53bd5b`——两个库的卸载钩子登记在不被调用的节里、从未执行，修复前同一进程 400 轮「装载→初始化→使用→关闭→卸载」净增 190,905,920 字节，修复后同一序列私有字节在 30.6～32.2MB 带内往复、400 轮净增 1,060,864 字节；装载一次常驻的用法不受影响）、Windows 上装载 FFmpeg 运行库组件时依赖改从运行库目录解析（`dac971a`，需要 Windows 8 / Server 2012 及以上）、FILE 源读回不再丢首包（`5a72f31`，各平台同一份代码；修复前读回 45 帧存档只得 44 包、首包 pts 3000，修复后 45 包、首包 pts 0）；其余为跨平台适配（Linux x86_64、Linux ARM64、安卓 arm64）的代码、合同文字、测试脚本与文档，以及 Python 与 C# 绑定源码更新，提交清单见 CHANGELOG 的 `[0.8.7]` 段（30 条，69 笔实现提交）。三处缺陷均自首个公开快照起就在，v0.8.6 及更早的版本都带修复前的行为。C ABI 1.9（`AM_ABI_VERSION` 65545）不变，三个 C 头文件自 v0.8.6 以来零改动，导出与布局不变（相机库 104、视觉库 67）；包版本 0.8.6 → 0.8.7。

- 发版门（定版前 2026-12-03 下午，发布库为主干 `db3cc4f` 干净检出带共享帧特性重出的两个 DLL，每门重定向落日志后单独取真实退出码）：静态十门全部 0（15:32，许可清单 149 包；2026-12-07 加密依赖移除后同口径实测 123 包，依据 `sdk/third-party/rust/inventory.json`，掉出的 26 包均为传输加密链及其传递依赖）；持续集成的四项 Python 检查 4 / 4 为 0；工作区 clippy（全目标 `--locked --offline -- -D warnings`）0（零告警，热缓存 21 秒）；工作区测试（与持续集成同一条命令，带 `am-sdk-support/shared-frames`）644 通过 / 0 失败 / 92 忽略（19 个套件，首轮即绿，热缓存 54 秒）；单源门清单 37 门 37 / 37 为 0（14:52:50 跑完，检出 `db3cc4f`、无未提交改动）；冒烟（初始化→装载→推理→关闭）0（`abi=65545`，0.13 秒，关闭返回 0、干净退出）；并发生命周期 0（97 种布局、并行 400 轮，相机 104、视觉 67 个导出齐全）；推理冒烟（Pose 样例模型，OpenVINO CPU 运行库）0（任务 1、请求状态 done、输出 `[1, 300, 57]`）；独立解码与 B 帧参考对拍 0（H.264 与 H.265 解码到共享帧逐字节一致，B 帧参考各 12 帧、最大误差 0、重排 pts 一致）；绑定装载场景 0（相机 104 / 104、视觉 67 / 67，ABI 65545）；旧版 Python 绑定实调（v0.6.5，消费者 ABI 65539 对候选 65545）0（相机：初始化 / 关闭 / 销毁；视觉：推理 / 确认 / 关闭 / 销毁）。
- 真机门：相机真机门 27 / 27，脚本退出码 0（2026-12-03 15:42 起，`run-camera-gates.ps1`，串行＋回环 RTSP/RTMP 服务端；含 GPU 帧编码对拍门）；推理侧真机套件（`am-vision`、`am-vision-ffi` 的 ignored 门，按后端分进程、串行）实跑 45 门全部通过、0 失败，13 个进程组真实退出码全 0——`am-vision-ffi` GPU 组 21 门、`am-vision` GPU 组 8 门、CPU / OpenVINO 组 6 门、选择与杂项 10 门逐门独立进程；沿用排除 3 门（`device_selector_e2e_targets_intel_igpu`、`ov_remote_gpu_frame_identity_cpu_parity_and_reference`、`gpu_selector_compiles_and_infers_on_openvino_gpu`——本机 Intel 核显驱动会楔死，与 2026-11-21 的排除相同）；较 2026-11-21 多出的照片定性两门均通过，当时夹具缺失的 `native_run_failure…` 门这次实跑通过；选择组的单门计时读数取于机器有负载的窗口，只作参考。
- 绑定与示例（定版前的发布 DLL，OpenVINO CPU 运行库；全部 C# 绑定以 `/warnaserror` 编译，C 与 C++ 示例以 `/W4 /WX` 编译）：语言封装检查 0——47 种 C# 结构、321 个字段与 Python 结构的大小和偏移逐一相同，10 项所有权检查通过，Python、C#、C# 有序筛选、C、C++ 五个示例对真实 DLL 通过（CPU 同步 / 异步、取帧与确认、共享帧）；C# 结构化复制检查编译 0（Roslyn 编译器）、运行 0（四类非空合成结构、复制后原生内存修改、关闭后复制值、布局、错误输入、掩膜累计预算、复制与关闭互斥）；两个 DLL 的导出 104 与 67 全部解析。
- 基线与场景（发布 DLL，对照记录的阈值，逐项真实退出码 0）：解码配对基线 1440p SDK p50 8.299 毫秒（OpenCV 8.642）、2160p 14.869 毫秒（OpenCV 19.207），样本夹具哈希与记录一致；节拍基线目标 100 毫秒、p50 94.27 毫秒、偏差 5.73%，请求与帧比率都是 1.0；多路线性度基线 1 / 2 / 4 路 47.1 / 94.5 / 192.7 fps、比率 2.0 / 4.09；4K 预算边界 1440p（103,272 字节）与 2160p（189,328 字节）在预算内，噪声帧 6,267,727 字节按 `sdk.resourceExhausted` 干净拒绝；节拍场景请求 30、帧 33、比率 1.0 / 1.1；MJPEG 流场景送达 2 帧（代次 1、LIVE）、断流重连后 3 帧（代次 2）；故障可观测 HTTP 500 与坏载荷都进入重连等待（错误码 506 / 509）、恢复后 LIVE。计时类读数采信说明：跑之前等到过安静窗口（15:08:26 起连续两次采样无别的编译进程、空闲内存 10.7～12.1GB、CPU 54%～59%），但八道门跑的 70 秒里主机负载读到 46%～94%（别的会话与工具在用）——这些读数只作本次发版门的通过记录，不作性能声明；安静窗口的读数没有单独取。
- 制品与发布：干净的定版源码重出两个 Windows x64 DLL，构建记录绑定 347 项输入指纹；版本门 4 / 4（两库文件与产品版本都是 `0.8.7.0`）、冒烟 5 / 5、功能门 37 / 37、基线／场景／旧绑定实调 8 / 8，发布包解包调用通过。发布于 2026-12-03 08:11:40 UTC，六件附件下载回验的字节数及 SHA-256 均与本地一致，详见[发版补记](verification/sdk-v087-release-20261203.md#发版补记定版提交之后)。
- 持续集成：定版提交的 Windows 与接口生成通过，Ubuntu 因一条平台相关的测试断言失败。发布后主干 `3e152c9` 仅修测试并登记来源指纹，三项 CI 均通过；原标签及附件不变。
- 如实边界：①完整硬件矩阵与固定 4h / 24h 长跑不在发版门内（2026-10-27 裁定），已验硬件为发布机（Intel Arc 140T 核显 + NVIDIA RTX 5060）；②Linux 与安卓的二进制不在本版，两处的验证状态见「跨平台交付验证状态」一节，不因本版发布而改变；③遗留（未修，不在本版范围）：`rtsp.rs` 老读取器（不在两个 DLL 的导出路径上，只剩测试在用）对本地文件同样丢首包，共享帧脚本在机器有负载时的访问链瞬时失败原因未定位（脚本断言已改成有上限的轮询），新平台运行库不带传输层加密（决策人 2026-12-03 定：做，排在修复版之后；后续 2026-12-07 产品方向调整：加密接入整体移除）；④OpenVINO GPU 臂的设备驻留维持显式 `notSupported`，`amc_frame_encode_gpu` 含一次同步 GPU→CPU 回读、不是零拷贝，也不提供 NVENC 硬件编码（与 v0.8.6 相同）；推理侧真机套件有 3 门沿用排除（本机核显驱动会楔死，见上条），OpenVINO GPU 臂上唯一依赖核显的门因此没有本版读数。
- 记录：[sdk-v087-release-20261203](verification/sdk-v087-release-20261203.md)。

## v0.8.6 验证状态快照（主干线正式版——v0.8.4 之后首个附 Windows 二进制，C ABI 1.9，2026-12-02 发布）

随 v0.8.6 发布（主干线 `main`，定版提交 `ed23768986c87f051d5b15ae1f43d8ad33ff706f`，标签对象 `b49aad66d2469855593cee31ce32305e93b4dd41`；制品层读数由发版后的补记提交登记，见本节「发版补记」）。内容 = v0.8.4（`56cba10`，仅源码版）+ 其后主干改动：`amc_frame_encode_gpu` 实现（U3-C `2669c8e`）、`amc_frame_encode` NV12 紧密/宽对齐视图误拒修复（`9edde42`）、执行池丢唤醒修复（`df8b772`，与维护版 v0.8.5 同一修复）、两个 DLL 的 Windows 文件属性（`3c09831`）、交付定位与命名定案登记（`9218bc5`/`76b92f4`），以及测试与登记（AI 定性检测门 `4b8fcc3`、AI 硬门扩面 `0b8b0c5`、执行池测试拆分 `2479c5f`、来源指纹补登记 `e1dbae8`）。C ABI 1.9（65545）与 v0.8.4 相同，本版未新增或改动接口。两个 DLL 带 Windows 文件属性（文件版本 `0.8.6.0`）。

- 发版门（定版提交内容上，重定向后单独取真实退出码）：fmt 0、工作区 clippy（全目标 `-D warnings`）0、工作区测试（与持续集成同一条命令）613 通过 / 0 失败 / 92 忽略（19 个套件，首轮即绿）、check-boundary 0（317 个受控源文件/13 豁免）、freeze 0（11 工件零漂移）、bindings 0、zero-semantics 0、doc-coverage 0、接口生成一致性三项 0、许可清单 0（149 包；2026-12-07 加密依赖移除后同口径实测 123 包，依据 `sdk/third-party/rust/inventory.json`）。
- 真机门：相机 27/27（2026-12-02 16:25～16:30，`run-camera-gates.ps1`，串行＋回环 RTSP/RTMP 服务端，退出码 0）——较 2026-11-21 的 26 门多出 GPU 帧编码对拍门 `real_d3d11va_gpu_frame_encode_matches_host_path`（已并入一键脚本）；相机库未进扫的 ignored 用例只有 `decoder_concurrent_create_rc8_reproduction`（已知 rc 8 问题的诊断复现，不是通过门）。推理侧真机套件本版未复跑（见下方如实边界）。
- 制品与冒烟（定版提交 `ed23768` 上）：正式构建记录通过——干净目标目录、单作业、单码生成单元，`cargo build --release --workspace --locked --offline --features am-camera-ffi/shared-frames,am-vision-ffi/shared-frames`，64.4 秒，构建输入 343 项；打包侧的构建记录校验通过。am_camera.dll 4,632,576 字节、am_vision.dll 2,045,952 字节；系统读取器回读两个 DLL 的文件版本均为 `0.8.6.0`，描述、产品名称、版权、原始文件名齐全，公司为空。版本门 4 项全过（嵌入提交＝定版提交、源码状态 clean）。发布 DLL 上的检查逐项退出码 0：初始化→装载→推理→关闭冒烟（`abi=65545`）、并发生命周期 400 轮（相机 104、推理 67 个导出齐全）、Pose 样例模型真实推理一次、H.264/H.265 独立解码与 B 帧参考对 FFmpeg 逐字节一致、绑定装载（104/67 个符号全部解析）、旧版 v0.6.5 Python 绑定实调。
- 基线与场景（发布 DLL，对照 2026-10-30 记录的阈值，逐项退出码 0）：解码配对基线（1440p SDK p50 7.94 ms、对 OpenCV 偏差 −1.11 ms；2160p 15.65 ms、偏差 −0.43 ms；容差 25%、下限 2 ms 内）、节拍基线（目标 100 ms，p50 94.94 ms，偏差 5.06%，GET 与帧比率 1.02）、多路线性度基线（1/2/4 路 48.6/81.1/198.5 fps，比率 1.67/4.08，下限 1.5/3.0）；场景五件——4K 预算边界（1440p/2160p 在预算内，4K 噪声帧按 `sdk.resourceExhausted` 干净拒绝）、节拍、MJPEG 流（送达与断流重连后代次递增）、故障可观测（HTTP 500 与坏载荷均进入重连等待并恢复）、绑定装载。计时类读数采于其他会话负载 33%～96% 的窗口，只作本次发版门的通过记录，不作性能声明。
- 发版补记（发布后登记）：附注标签 `v0.8.6` 与主干一次原子推送（`2da31d7..ed23768`），推后未推提交 0。发布页 https://github.com/xiaoyanse/framebraid/releases/tag/v0.8.6（2026-12-02 16:54，非草稿、非预发布），六件附件 `gh release view` 字节数与本地一致、下载回验逐字节相同：

| 文件 | 字节 | SHA-256（前 16 位） |
| --- | --- | --- |
| am_camera.dll | 4632576 | 8af54a460a5654d6 |
| am_vision.dll | 2045952 | c103c7a07bc6a9d0 |
| FrameBraid-SDK-windows-x64-0.8.6.zip | 3089827 | cb484f771145b3df |
| FrameBraid-SDK-source-0.8.6.zip | 4497779 | 12def483b29a2864 |
| SHA256SUMS.txt | 160 | 166005f92b06101d |
| build-record.json | 62821 | 096a481e34571de4 |

包内容与一致性核对：Windows 包 26 个文件、无目录项、无禁入项；源码包与 `git archive ed23768` 逐字节相同（1007 个条目）。版本四点一致：`Cargo.toml` 0.8.6＝CHANGELOG `[0.8.6]`＝标签 `v0.8.6`＝构建记录与 DLL 内嵌版本 `0.8.6`。持续集成（定版提交 `ed23768`，托管构建机）整轮通过（运行 46845583253）：Rust 作业（格式、静态检查、工作区测试、两个 DLL 的发布构建）与接口生成一致性作业（C 头、Python 绑定、ABI 合同与绑定覆盖、来源边界、Python 所有权与装载诊断检查）各步成功。
- 如实边界：①推理侧真机套件（`am-vision`、`am-vision-ffi` 的 ignored 门）本版未复跑——最近一次全量是 2026-11-21 的 G.2 真机径（[sdk-abi19-g2-20261121](verification/sdk-abi19-g2-20261121.md)），其后两个推理 crate 的生产代码只有执行池丢唤醒修复（不在任何 DLL 导出函数的调用链上）与两处 clippy 属性；②完整硬件矩阵与固定 4h/24h 长跑不在发版门内（2026-10-27 裁定），已验硬件为发布机；③OpenVINO GPU 臂的设备驻留维持显式 `notSupported`；④`amc_frame_encode_gpu` 含一次同步 GPU→CPU 回读、不是零拷贝，也不提供 NVENC 硬件编码。
- 记录：[sdk-v086-release-20261202](verification/sdk-v086-release-20261202.md)。

## v0.8.5 验证状态快照（基于 v0.8.3 的维护版——执行池丢唤醒修复，2026-12-02 发布）

随 v0.8.5 发布（维护线 `maint/v0.8.3`，定版提交 `8de60db7bb7415f4d930fcb76b55530152c9e6be`，标签对象 `fed6a3564406a6f587c60295ec9cb21f289a4b7f`）。内容 = v0.8.3（`3e887f8`）+ 执行池 `Lease::drop` 丢唤醒修复（维护线 `cfe9504`，主干对应 `df8b772`，含回归用例）；**不含 0.8.4 改动**。C ABI 1.8 不变，DLL 行为与 v0.8.3 一致（执行池不在任何 DLL 导出函数的调用链上）。

- 修复验证：回归用例 `executor::tests::guard_first_release_never_strands_head_waiter` 修前 5/5 轮红（等满截止 6～13 次/轮）、修后 7/7 轮绿（0 次）；独立静态复核无致命/警告级问题。记录 [sdk-executor-lost-wakeup-20261202](verification/sdk-executor-lost-wakeup-20261202.md)。
- 发版门（定版提交上，重定向后单独取码）：fmt、工作区 clippy、工作区测试 563 通过 / 0 失败 / 85 忽略、check-boundary 305、freeze 11 工件零漂移、bindings、zero-semantics、doc-coverage、许可清单全部为 0；Release DLL 冒烟通过（`abi=65544`）；六资产下载回验逐字节一致。
- 已知偶发（v0.8.3 基线既有）：相机库两条计时类用例高负载时可能超时，全量 4 轮中 2 轮各 1～2 条、2 轮全绿；单独各连跑 20 次全过。
- 未复跑：真机 ignored 套件与 DLL 行为基线脚本（改动不进 DLL，沿用 v0.8.3 记录）。整链 24 路修后实测由 AM-RT 宿主线执行并登记。

## v0.8.4 验证状态快照（sdk-abi19 族 3 批——ABI 1.9 设备驻留输出+GPU 帧编码导出+UV 寻址修复，2026-11-21 定版）

随 v0.8.4 发布（定版提交链见页首；本节由发版尾笔提交定版）。相对 v0.8.3（3e887f8，C ABI 1.8/65544）内容：ABI 1.9（65545）设备驻留输出（合同 §3.6a：`amv_result_t.device_resident`/`device_outputs_token` 尾标+`amv_result_device_readout` 单张量两段式读出+`am_device_filter_t` 声明式筛选+独立 device 显存账本 `device_resident_budget_bytes` 64MiB 默认+计数语义两形态分列不可互换+空帧门控前提条款）+`amc_frame_encode_gpu`（§2.12 GPU 帧编码导出，两段式/32MiB 上限/无状态，租约借用期内消费）+UV 寻址 P1 修复（VP BGRA 中转+RGB 域重采样内核，弃 k/k+1 双映射）+subresource 扁平 slice 口径澄清（§2.6a）。

**G.2 已过门（2026-11-21 双径）**：[sdk-abi19-g2-20261121](verification/sdk-abi19-g2-20261121.md)——本机真机径（am-vision-ffi ignored 21 门 19 过+2 iGPU 楔死排除，resident 三门全绿；am-vision 全过同排除+1 枚举外夹具缺失门；相机 26/26 含 MJPEG 实机回归）+AM-RT 形态径（dong-amd 0.8.0 现役实例，pin v0.8.3 实证，1.8 消费形态 e2e 三回执，与真机径互补）。计数合同定稿验证：[sdk-abi19-u3b-count-contract-20261120](verification/sdk-abi19-u3b-count-contract-20261120.md)；UV 修复与缺陷披露：[sdk-abi19-uvfix-20261120](verification/sdk-abi19-uvfix-20261120.md)。

**全量门禁七门绿（2026-11-21）**：fmt/clippy/workspace/boundary/freeze --check/doc-coverage/zero-semantics。**文档批完成**：INTEGRATION 消费方语义条目+MIGRATION ABI 1.8→1.9 迁移段+CHANGELOG 定版段+双语 README+ROADMAP+本节。**已定版**：CHANGELOG Unreleased→0.8.4（绑验证记录链接+提交链）、包版本 0.8.4、发布链（合并 main→push→tag v0.8.4→Release）随本尾笔执行。

**遗留登记（不阻塞，如实列出）**：①~~native_run_failure 门需"越界 Gather 合成模型"夹具~~——**2026-11-22 销账**：夹具已建（.local/tests/badrun-gather/，仅本地测试数据），门 PASS；②rtmp_loopback 首轮 flake（复跑 26/26 过，观察项）；③AM-RT reviewStats 帧口径差（输入 24 帧 vs 复核账本 20 帧——其业务口径只计进入复核的帧，SDK 帧对账由真机径帧一致性门承担，经协调线同步）；④**勘误（2026-11-22）**：本节"全量门禁七门绿"中 clippy 一项为**假绿**——门禁脚本经管道取退出码取到的是 tail 的而非 clippy 的，真实 clippy `-D warnings` 当时有 3 处风格级错误（驻留批 too_many_arguments×3 与 MJPEG 测试同型 cast，零行为影响）；已于 U3-C 批修复并改用真实退出码口径复跑全绿；⑤**勘误（2026-12-02）**：同一次门禁中 boundary、doc-coverage 两项亦为**假绿**（成因同④：门禁脚本经管道取到的是 tail 的退出码）——当日 check-boundary 实际不过、check-doc-coverage 实际报 `UNMENTIONED amc_frame_encode_gpu`，未随④一并发现。**实证（2026-12-02）**：把 v0.8.4 标签树整树导出后以树内脚本复跑静态门禁（重定向后单独取码），check-boundary 1（24 个已登记源文件指纹不符、3 个新建源文件未登记）、check-doc-coverage 1，zero-semantics 与 freeze --check 均 0；同法对照 v0.8.3、v0.8.5 标签树，两项均 0。**对本版的含义**：v0.8.4 源码包的来源指纹登记与其自身内容不一致；`amc_frame_encode_gpu` 在 v0.8.4 只有公开头声明、没有实现（U3-C 批 `2669c8e` 在定版之后才落主干，发布页"如实边界"已列"U3-C 不在本版"，并经决策人 2026-12-02 裁定追加一行澄清），接入文档当时也未提该符号，文档符号覆盖因此不过。**处置**：只在主干补齐（来源修订登记 `e1dbae8`；实现在后续批 U3-C 落地，接入文档本次补节），标签不改写。记录 [sdk-source-ledger-backfill-20261202](verification/sdk-source-ledger-backfill-20261202.md)。

## v0.8.3 验证状态快照（sdk-intel-direct——Intel 侧 GPU 帧直传 ABI 1.8 OV remote 链，2026-11-19 定版）

随 v0.8.3 发布（定版提交链：合同批 `8ff23b1`/规格 `4d3ba7b`/实现批 `0525448`/收尾批 `268be74`，合并 `94d69e5`）。**批 I-B（实现链）**：OV GPU 会话 GPU 帧直传全链经公开 FFI 真机（Arc 140T，`#[ignore]` 门实跑证据 `.local/evidence/sdk-intel-direct-ib-20261119/`）——身份 bus=5/zidane=3 零漂移；remote 对同图 CPU 像素臂对拍（配对 IoU 0.995/0.997、top conf Δ≤0.0015，GPU 域 5e-2 档）；D3 冻结参考对照（编码臂 count=5/IoU=1.000/Δconf=0.0000）；非恒等 letterbox 臂（1280×960→640²）IoU 0.994；审计增量 gpu_inputs=3、copies=0；同模型多帧尺寸显式拒绝 rc=6。**批 I-C 长窗（tasks 4.3）**：release 构建 `am_vision.dll`，OV remote 直传 3 轮×30s 定时窗双图逐帧交替（原型 30s×3 口径；60s 升格受本机外源 GPU 负载阻塞——见诚实边界）——**7144 帧身份零漂移**（bus=5/zidane=3 逐帧断言，per-round p50 9.213/9.511/9.769ms）。**回退矩阵三档实证**（`.local/evidence/sdk-intel-direct-ic-20261119/ov-ic-matrix1.json`/`ov-ic-matrix23.json`）：①无 GPU 插件运行库（拷贝去除 `openvino_intel_gpu_plugin.dll`）→bit10=false（本机 CUDA 运行库不在装载域，两互操作入口皆缺位，ABI 1.8 任一入口语义如实）+OV GPU 严格定向失败（rc=1025 `gpu_device`，OV 设备域空）+CPU 会话 GPU 帧拒绝链 rc=6（详情含会话后端与设备域快照）；②全量运行库 OV GPU 会话+NVIDIA 纹理（RTX 5060 适配器 0x10DE）→rc=6，详情"纹理适配器厂商(0x10de→nvidia)与会话设备不一致"含设备域快照 `[GPU="Intel(R) Arc(TM) Graphics (iGPU)"]`；③CPU 会话+Intel 纹理→rc=6（非互操作引擎拒绝链）。**性能量化（tasks 4.4，release，三臂双几何）**（证据 `ov-ic-perf-*.json`，口径：本机 Arc 140T、OV 2025.0.0 运行库（ort-ov-124-final）、推理 intra_threads=2、**本机处于外源 GPU 负载（另一项目 visionforge 服务持续占用 iGPU compute）下的争用态实测**，绝对值按口径纪律不作跨机外推）：

| 臂 | 几何 | 争用态 p50/p95（ms） | 空载 p50/p95（ms） | 分段 | 帧数（争用/空载） |
| --- | --- | --- | --- | --- | --- |
| A=OV remote 直传（FFI 生产入口 GPU_FRAME） | 640² 恒等 | **9.2-9.8**/—（3 轮分列） | 未落盘（驱动间歇挂死，见边界①） | 前处理融合在 OV preprocess 图内 | 7144/— |
| B=OV CPU 像素路径（PIXEL_VIEW NV12） | 640² 恒等 | **25.35**/29.43 | **24.18**/27.69 | SDK 生产 prepare+CPU 推理全链 | 391/406 |
| B | 生产几何（bus 810×1080/zidane 1280×720→640²） | **31.76**/35.58 | **30.21**/34.04 | 同上 | 314/328 |
| C=OV GPU host-f32（生产 `sdk::prepare`+`amv_infer_tensors_sync`） | 640² 恒等 | **13.27**/30.66 | **12.06**/13.26 | prepare 4.24+run 9.03（空载 3.93+8.11） | 646/803 |
| C | 生产几何 | **19.94**/30.45 | **18.50**/20.71 | prepare 10.39+run 9.29（空载 10.20+8.82） | 480/534 |

生产几何下 remote 直传臂（接受段 GPU 前处理）相对 B 臂消除 prepare 段（C 臂实测生产几何 prepare 段争用 10.39ms/空载 10.20ms）——直传的端到端增益随输入分辨率放大（640² 恒等下 A 9.5ms vs B 25.4ms ≈2.7×；A prod 臂未落盘，见诚实边界①）。**空载复测窗**（外源负载退出的干净环境、驱动劣化前）：B/C 双几何全跑完，C id640 803 帧干净落盘——B 24.182/30.213、C total 12.064/18.496，C 生产几何 p95 30.445→20.711 收紧（证据 `ov-ic-perf-BC-quiet.json`）。**A prod 臂未完成**：remote 会话建链（OV compile_with_context）进程级 AV 复现（多次；争用态与干净环境均复现——见诚实边界①），id640 臂数字由长窗证据承载。**resample 内核现状注记（PERF_COUNT 若可得）**：本机争用态下 OV 侧 PERF_COUNT 插桩复测不可得（真机门优先），沿 2026-11-16 原型实测记录——OV preprocess resize 走标量参考内核（resample_ref__u8，1727µs），生产级 resample 替换仍为后续优化候选（PROPOSAL 范围外条款，登记不启动）。**诚实边界**：①60s 定时窗升格与 remote 臂生产几何量化未落盘——根因定性为本机 iGPU 驱动间歇性内核态挂死（**四连发**：I-C 两次（visionforge 并存期）+12:44 Aprod 首帧+13:08 60s 窗 round 2 数帧即冻——后两次为干净环境复现，外源负载非必要条件，持续负载阈值实证 ~62-70s；形态=无 TDR 无错误码、进程 CPU 冻结强杀才解、杀后互操作接受路径首帧 AV 劣化而 GPU compute 本体健康）。驱动缺陷诊断在档 `.local/tasks/igpu-wedge-diagnosis-20261119.md`（最高嫌疑=Intel 驱动 6874 在 D3D11/OpenCL 互操作持续负载下的内核态挂死+多代驱动包残留叠加——**非 SDK 代码问题**）；驱动态数据不可信故 60s 升格与 A prod 不作，待驱动侧处置后补测；②量化数字为争用态实测（外源负载压低绝对吞吐、放大抖动），臂间相对关系（remote<pixel 路径、prepare 段消除）方向性可信；③harness 退出段 segfault（DLL detach 与 libloading 持有期冲突，证据落盘后发生，不影响门结果）——生产宿主显式管理 DLL 生命周期，登记观察项；④`amv_init` 对相对路径 runtime_dirs 返回 rc=3（绝对路径正常）——登记候选观察项；⑤同步结果须 ack 解除保留（未见 ack 的持续提交在 ~23 帧后耗尽 64MiB ctx 结果包络返回 resourceExhausted——保留生命周期按合同设计工作，harness 已按 amv_result_ack 生命周期修正）。**门禁**：check-boundary 304/13 不变（文档批零指纹触碰）、fmt 干净、clippy workspace 零告警、workspace 全测（见本批提交记录）；本批零生产代码改动（合同注记+五件套文档+openspec 勾选+POC harness 排除区）。**定版门禁（v0.8.3）**：freeze r15 零漂移、check-boundary 305/13、workspace 562/0、fmt/clippy 净（随 sdk-cuda-preload 合并 `cbbc3e2` 记录）；定版提交仅版本号+文档。

## v0.8.3 验证状态（sdk-refout——五资产档案参考输出入库+D4 modelMeta 表述如实化，2026-11-19 定版）

验收链债务清偿批（分支 `sdk-refout-wip`，基线 main=e49b248；仅数据/登记/文档/工具，Rust 生产代码零改动，C ABI 1.7 零变化）。**参考输出生成**：五档案（pose/detect/classify/segment/obb）经生产 FFI ctypes harness（`am_vision.dll` v0.8.2，CPU 后端 0 实证，`am_infer_params_t=NULL` 即档案默认 conf 0.25/iou 0.7/maxDet 300 未覆盖）各推理一次入库 `crates/vision/resources/reference/<档案ID>.json`（schemaVersion 1：参考图路径+SHA、生成环境、权重文件+SHA、逐容差项 verdict、逐实例结果、原始输出张量 SHA-256 锚）。cls/seg/obb 权重本机无 ONNX，按冻结 exportDefaults（ultralytics 8.4.163/opset 17/batch 1/静态/不 simplify/f32）自官方 .pt 导出并核 I/O 形态（[1,1000] 图内 Softmax 实读 / [1,116,8400]+[1,32,160,160] / [1,20,8400]）；pose/detect 用冻结样本原件（SHA 与 profiles.json 逐字一致）。**独立交叉确认**（合同 §4.2 防同实现自证）：onnxruntime 1.24.1 CPU+按档案规格手写解码（letterbox/cover-crop 双线性前处理按 `sdk/prepare.rs` f32 语义逐字镜像、detect 转置+类感知 NMS、pose e2e 行校验、classify 概率直出 top-5、segment 七步掩膜合成、obb probiou+Fast NMS+四顶点全局序），JPEG 解码用与 SDK 同源 image crate 0.25.10 消除解码器噪声——pose 关键点最大差 0.0002 px；detect/segment 框 IoU 1.0、conf 差 ≤6.6e-7；segment 掩膜 IoU 五实例全 1.0；classify top-1 一致（class 654）、概率差 ≤4.2e-7；obb 159/159 配对实例顶点差 ≤0.0004 px、角度差 0.0°，**9 个 SDK 侧实例如实登记为跨构建 Fast-NMS 抑制翻转**（逐个给出 pre-NMS 对应物：conf 匹配至 1e-7、中心距 0 px；原始张量超阈值锚集双侧一致 769/769 零翻转、均值绝对差 ~1e-6——跨 ORT 构建数值噪声在抑制边界放大，非语义分歧）。**参考图**：三件官方示例原件（bus/zidane/boats.jpg，assets release 原字节，SHA 入库实测），来源 URL+许可事实登记 `reference/images/NOTICE.md`（AGPL 生态现状按 2026-11-18 决策人批准如实标注）；任务书所指 classify 示例图 im.jpg 经 GitHub 全树检索不存在，按合同"官方示例图"首选项采用官方 classify 文档页实际引用的 bus.jpg（docs/en/tasks/classify.md L208/L220-221），未落入合成图备选路线。**对照器**：`scripts/sdk/reference-check.py`（纯 stdlib，UV 可跑）按容差表逐项判定；自测=harness 输出对照五份参考 JSON 全 PASS（detect conf 残差 ≤3.8e-8、obb 配对 168/168 顶点差 ≤0.0001 px），负向实证=篡改 conf/角度必 FAIL。**登记与文档**：profiles.json 五档案 `referenceOutputs` 字段（status generated；全局 pending-runtime-validation 标记随状态被取代移除——该标记即被替换的 pending 语义本体）；sdk-source-revisions.json 按仓规登记（previousSha256 固定=manifest 原件哈希不链式，prior 变更记入 reason）；ABI §4.1 modelMeta 表述如实化（D4：档案表无该字段、注册表不读该键，防漂移实为 I/O 匹配+sampleSha256 登记），§4.2 参考输出状态段补入库事实、容差表去"候选"改定稿（数值不变）、版式段指认 reference/ 目录与对照器；CHANGELOG Unreleased 一条；INTEGRATION §3 加参考输出对照验收段。**门禁**：check-boundary 303 checked/12 exemptions 不变；cargo fmt 干净；cargo clippy --workspace 零告警；cargo test --workspace 555 passed/0 failed/84 ignored（=v0.8.2 基线）。**诚实边界**：①obb 的 9 个未配实例未获独立实例级确认（抑制翻转机制取证+阈值集一致性佐证，见上）；②参考 JSON 数值按 7 位小数定稿（容差 2px/1e-3/0.5° 下余量 ≥20×，完整精度由 rawOutputSha256 锚定可复现）；③reference/*.json 与 images/ 未入指纹监管（boundary 受控面仅 .rs/.toml，门不要求——是否纳入监管留维护者裁决）；④脚本与中间产物在 `.local/tmp/refout/`（gitignore 区），未按发版证据目录归档（本批非发布动作）。

## 当前源码验证（sdk-fixd，随 v0.8.2 发布——深度审计 P2 修复批 D：F06 OV 输出预算时序 + F07 OV 端口释放 + F09 直传同色彩对照 + legacy DML 带标注回退，2026-11-16）

审计批 D（分支 `sdk-fixd-wip`，基线 main=630fe4c，主树直做；C ABI/导出/错误码零变化）。**F06（OV 输出预算复制后才检查）**：剩余预算传入 `read_output`/`read_output_data`，原生 byte size 取得后、`TensorData::new` 前 align8 扣减检查（对齐 ORT 先扣后复制语义），外层循环保留逐输出累加；新增 ignore 真机门锚定零预算/差一字节/累加边界三形态（对拍模型单输出 68400B，多输出中段形态同路径无独立夹具——限制登记）。**F07（OV 端口查询异常出口漏释放）**：`port_info` 获取端口即 `PortGuard` RAII 守卫（全部出口统一 Drop 释放）；stub `OvApi` 符号表失败注入 4 单测（shape/element/name 三失败点各恰释放一次、成功恰一次、未消费符号 panic stub；ov_sys `version`/`element_line` 提 `pub(crate)` 供构造面，符号/签名/布局零变化）。**legacy（批 A 移交）**：`directml_ep` 补 `.error_on_failure()`（与 openvino/cuda/trt 同构）——裁决=同修：fail_silently 使 DML 注册失败静默落 CPU 会话仍误标 DirectML（`fallback_reason=None`），绕过 `load_or_fallback` 文档化的带标注回退承诺；验证=DML 成功路径真标注（inspect e2e）+ 同链 EP 注册失败带标注回退见证（OV 缺 provider 注入）+ F01 负控制与 V8.5 DML 设备定向 e2e（含互斥探针+60s 浸泡）复跑零回归；DML 失败直接注入本机不可达（注入面限制登记）。**F09（直传 A/B 同色彩对照，证据强化批，生产代码零变化）**：POC harness 新增 `--arm cross`——像素臂 BT.601-limited 与 GPU kernel 固定域同色彩，同模型逐帧双臂硬比较（count/类无容差、IoU/conf 连续边缘带容差 `5e-3+2.5%·(1−c)`/`0.995−2%·(1−c)`，两轮容差演进如实记录）；实测 **PASS**：等价边界精确化为「几何/类/计数恒等 + conf/框坐标有界近似（高分 <0.5% 相对、边缘 1.9%，非位级）」，3.31× 吞吐比与输出等价自此分开取证。门禁：workspace **543/0**（8 套件）、am-vision 131 过/24 ignore（含新注入 4）、OV 真机 7 门（F06 门/冒烟/对拍/回退矩阵/runtime_dirs/GPU 定向两门）+ F01 负控制 + DML e2e 全绿；fmt 干净、clippy am-vision 零告警（workspace 预存债 world_e2e_tests.rs:618 一处不碰）；指纹一次性对账 297 项恰 3 mismatch=本批表内文件（openvino.rs/ov_sys.rs/lib.rs 就地登记，复对账 0）。INTEGRATION/README/SUPPORT 不适用（内部行为修复，无接入面变化）。验证 `.local/evidence/sdk-fixd-20261116/`（原 gpu-direct 报告 §5.1 追加 cross 节）。

## 当前源码验证（sdk-fixb，随 v0.8.2 发布——深度审计 P1 修复批 B：F02 GPU classify center crop + F03 直传设备 ordinal 接线，2026-11-16）

审计批 B（工作树 `.local/worktrees/sdk-fixb`，分支 `sdk-fix-b-wip`，基线 main@ee84099；C ABI/导出/错误码零变化）。**F02（GPU_FRAME 分类档案恒 letterbox 分叉）**：NV12 CUDA kernel 增谓词化 center-crop 映射模式（`s=(d+0.5)/scale-0.5+crop_src`，公式与运算顺序逐字对齐 CPU `prepare.rs` resize==2；crop 标志 0 时 letterbox/ROI 三模式与旧 kernel 逐指令同路——旧调用方全部传 0）；`preprocess_to_binding` 按档案携带 classify 语义，变换元数据（max 比例/源域 crop 偏移/零填边）与 CPU 像素路径逐字段一致。定向验证双门：①纯逻辑门（`crop_geometry` vs 生产 `sdk::prepare` 真调用，6 组非方形尺寸逐字段）；②真机门（新 ignore 测试 `gpu_classify_center_crop_matches_cpu_mapping`：640×480→224² 高频条纹 NV12，变换元数据 CPU 对拍 + 设备张量回读对独立 CPU 镜像（kernel 语义手写复刻、常数取 PTX 位型）max|Δ|=**1.79e-7**——修复前 letterbox 误映射为多像素级源窗口偏移，远超该容差）。**F03（直传设备 0 硬编码与 CUDA 定向脱节）**：`GpuPipeline` 按 ordinal 键控缓存（进程级、每 ordinal 首次结果含失败缓存、成功管线进程保活）；纹理注册缓存收敛为管线设备级成员（注册资源绑定创建时上下文，多卡各持 LRU）；ORT 输入张量分配按会话 ordinal（`Model::cuda_ordinal` 与 device_label 同源）；capture/攒批组装按会话取管线，级联快照路径经 `ModelHandle.cuda_ordinal` **无锁镜像**+Plan 快照取管线（首版曾锁 session——GPU 级联真机门在持 session 锁下提交即自死锁，门揪出后重设计，该路径零 session 锁）；关闭清理逐设备管线执行。级联 GPU 路径维持合同 CUDA:0 两级约束（cascade 网关未动）。门禁：am-vision 127 过/22 ignore、am-vision-ffi 81 过/17 ignore、workspace **549/0**（18 套件）；真机 CUDA 门复跑全绿——letterbox e2e（检测级对拍）、批组装 e2e、冷启动、cascade replay（19.48s 全相位，含死锁回归）、world 批窗口（2.48s）、vocab GPU 直注（0.74s）、pool GPU 直传分片（4.15s）（逐门 --test-threads=1 串行）；fmt 干净、clippy am-vision 零告警（vision-ffi 预存债 1 处不碰）、boundary 297、bindings 0 issue。**诚实边界**：①双 GPU/非 0 ordinal 定向为代码可达性修复+单卡 ordinal 0 全链回归（本机单 NVIDIA 卡，双卡并发管线未实测）；②classify 修复验证至 kernel 输出张量与变换元数据层（对拍镜像独立复刻 kernel 语义），未跑 classify ONNX 推理级对拍（本仓无 classify 冻结样本模型；采样映射+色路与检测 e2e 同 kernel 主路径，色路等价由既有 letterbox e2e 门承载）；③PTX 改动经 cuModuleLoadData JIT 实载验证（sm_120），无 ptxas 离线工具链复核。验证 `.local/evidence/sdk-fixb-20261116/`。

## 当前源码验证（sdk-prepopt，随 v0.8.1 发布——CPU prepare 位级等价实现形态优化，2026-11-16）

演化模式第四波实施批（分支 `sdk-prepopt-wip`，基线 main@bb96193；公开接口/行为/依赖零变化，不升 ABI）。`sdk::prepare` 热循环按"每个输出值的算式与运算顺序逐字保留"重排（a+b 路径）：行/列采样常数预计算（xx 只依赖 x、yy 只依赖 y）、`fx=fy=0` 零权重单像素直采快速路（f32 有限非负分量下按位退化证明在注释）、tap 边界去重、letterbox 填充带常值直写、两段式行缓冲（raw 平面行→通道外连续归一化→平面连续写出，消除 NCHW 跨步写）。**位级等价三证全保持**：972 组合冻结 oracle 字节对拍（张量/shape/变换位一致/8 字节对齐）、`perf_prepare` FNV `ddf89c9aea3b3f3b` 不变（=R2 1.3 记录值）、真机 Pose 全链原始输出 SHA `1463641e…` 不变（旧/新 DLL 双侧复现）。**实测（release 同二进制 A/B，3×20s 窗中位，cpu 后端 prepare 段 p50）**：NV12 640²→640 letterbox **13.286→3.883ms（3.42×）**、NV12 1920×1080→640 **8.080→2.657ms（3.04×）**、RGBA 1920×1080→640（perf_prepare 口径）p50 **4.859→1.801ms（2.70×）**。分配对账 4→7（+25,600B=列常数+双行缓冲，~0.5% 输出张量）。**分段探针归因（修正侦察静态归因）**：旧循环=坐标 ~4.5%/rgb×4+混合 ~55%/归一化+跨步写 ~41%（坐标链权重被下修、写出份额被证实）；新结构剩余地板=逐像素单次 NV12 `rgb()` 标量转换（640² 残余 ~72%）——640² 落在 3.42× 低于探索预期 5-9× 即因此（u8 域/多线程为否决项，重写冻结 pixels.rs 变换或 SIMD 出范围），如实报告不改口径。门禁：workspace 548+78 ignore 全绿、fmt 干净、clippy am-vision 零告警（vision-ffi world_e2e_tests.rs:618 一处**预存**债登记不碰）、check-boundary 297 通过（sdk-source-revisions.json 已按仓规登记本批修订）、ABI 冻结 11 工件零漂移、bindings 0。诚实边界：探针窗 3×20s（侦察口径 3×60s，排序与比值稳定）；分配数 +3 小 scratch（代价已声明）；单线程如旧；1080p 输入为 ffmpeg 上采样生成夹具（bus/zidane 1080p NV12，非现场流分布）。INTEGRATION/README/SUPPORT 不适用（内部优化，无接入面变化）。验证 `.local/evidence/sdk-prepopt-20261116/` + `docs/verification/sdk-prepopt-20261116.md`。

## v0.8.1 验证状态快照

随 v0.8.1 发布（定版提交见 Git tag v0.8.1）。本版验证内容=下方"当前源码验证"各节随版定稿：sdk-rtmp-wip（ABI 1.7 合同+生成链 r14+回环真机门+两既有重连缺陷修复）/sdk-rtmp-multi（多路 4-8 路并发验证+边界探测）/sdk-ovgpu（OV native GPU 定向+两线运行库适配）/sdk-prepopt（prepare 位级等价重排五门：972 oracle 字节门+Pose SHA 23/23+两几何矩阵 3.04×/3.42×）/sdk-bench 与 sdk-bench-gpu（真实模型算力分列+直传量化，定性结论进公开文档绝对数值留验证记录）/sdk-ovproto（Intel 侧直传立项原型）。门禁：workspace 全测绿+四检绿+freeze r14+boundary 297。诚实边界：RTMP 仅回环（跨机/公网/rtmps/rtmpt/小时级长稳未测）；直传 CUDA 线限定；DML/CUDA 同进程互斥维持；本版无制品组包（联测窗口供应链 tag 需求优先，Release 页与制品随联测后窗口补）。

## 当前源码验证（sdk-ovproto，原型验证已随 v0.8.3 生产化兑现——Intel 侧 GPU 前处理 OV remote context 原型验证，2026-11-16）

Intel 侧 GPU 帧直传通路验证（调研批结论的实跑闭环；纯 POC 零 crates 改动，POC/evidence 排除区）。**通路走通**：D3D11 NV12 纹理（Intel 适配器，SDK 采集合同同款 640²）→ OV remote context（VA_SHARED/VA_SURFACE 字符串键制，openvino_c.dll 2025.0.0 C API 直连）→ Y/UV 双平面 remote 张量 → preprocess（NV12 双平面转色+resize LINEAR+pad CONSTANT+scale）→ compile_with_context → infer 全链零错误码；context/张量 params 回读证实真实 CL 媒体缓冲（非空 OCL_CONTEXT/MEM_HANDLE）。**正确性**：三臂检测身份 bus=5/zidane=3 零漂移（remote 三轮 12198 帧）；top conf 对拍 Δ≤0.012（门 5e-2，sdk-ovgpu 先例口径）；同一 preprocess 图 CPU+host 张量出同身份（图构造语义隔离证）。**性能（原型口径 3×30s 中位）**：remote 臂（前处理+推理融合，零像素 host 上传）run p50 5.76ms，对 host-f32 臂（4.34ms 含上传）的**前处理边际成本 ≈+1.4ms**——对标 SDK 生产 CPU prepare 基线（13.4ms）：前处理 13.4ms→~1.4ms 边际，端到端 17.7ms→5.76ms（≈3.1×），对 OV CPU 线 ≈5.9×。PERF_COUNT 插桩显示 resize 走标量参考内核（resample_ref__u8，1727µs）——替换生产级 resample 后仍有下探空间。**两个实证坑（实现批必读）**：OV preprocess `scale` 语义为除法（传 255.0 非乘 1/255——误传致 FP16 溢出全 NaN）；D3D11 创建期上传需显式同步点才对 CL 可见（无同步 VA_SURFACE 读恒定垃圾——生产形态由解码完成信号天然满足，上传型流程需自带同步）。**意外对照**：同语义的手写朴素标量复刻（POC C 臂：单次 rgb 变换+坐标预计算+无逐像素分支，零 SIMD 零多线程）仅 1.1ms（vs SDK 生产 CPU prepare 13.4ms）——差距为纯实现形态（侦察批静态归因：冗余 rgb()×4+串行坐标除法链+阻碍向量化的逐像素分支），SDK CPU prepare 路径存在独立优化空间（位级等价路径预期 640² 口径 5-9×），登记为候选方向。诚实边界：单纹理单会话串行形态；2 张照片循环；原型级 30s 窗精度；绝对数值按口径纪律不进 README。harness `POC/core-performance/baseline/src/bin/ov-remote-proto.rs`；验证 `.local/evidence/sdk-ovproto-20261116/`。

## 当前源码验证（sdk-bench-gpu，已收口——GPU 帧直传臂端到端量化，2026-11-16）

清偿 sdk-bench 边界「prepare 为 CPU 像素路径；GPU 帧直传不在本批」。经 FFI 生产入口（`AM_IMG_GPU_FRAME`+D3D11 NV12 纹理，libloading 动态解析与宿主同形态）实测直传臂，同环 A/B 双臂设计（同 DLL 同请求环像素对照臂）剥离 FFI 环开销。**定性结论（绝对数值按口径纪律不进公开文档，完整数据见 `.local/evidence/sdk-bench-gpu-20261116/gpu-direct-arm.md`）**：①CPU 预处理段几乎全额收回——接受残差收回 96%（昨日"prepare≈13.4ms 占帧延迟约半"的固定开销在直传形态下仅剩残差级，其中互操作三件套未做缓存优化即已达次要量级）；②run 侧同步受益——IOBinding 设备张量直达免输入拷贝+H2D，infer 窗再降约三分之一；③端到端同环 3.31×、对昨日像素基线保守口径 3.91×、对 CPU 臂从 1.56× 拉开到 6.09×——**「固定开销约半主导」被推翻为推理主导**；④剩余瓶颈完全转移到推理执行本身（infer 窗占 wall 90%），输入路径不再是可观杠杆，单帧后续提速唯一实质杠杆=run 内部（量化/EP 配置）或批形态摊薄；⑤显存代价直传 single 形态按 590MiB/路量级估列（同环 +94.9MiB）。**随批发现（FFI 面行为分叉，观察项登记）**：输出声明全符号维（如 `[-1,-1,-1]`）的动态批模型在 FFI 生产路径任何物理批形态恒 `sdk.resourceExhausted`（`run_profile` 批计费需行字节数、符号维算不出故保守拒绝——机制行级定位+三面探针可复现）；Rust facade `run_batch` 研究面不查声明形状故可达。接入方按公开 FFI 面规划批形态时以探针为准；修复与否（符号维批计费策略）等下游联测反馈定优先级。口径差异：直传 kernel 固定 BT.601 vs 像素路径可传色彩域——检测数身份断言 32715 帧零漂移、top conf 微漂移<0.2%，绝对精度敏感场景（阈值边缘目标）应知悉。诚实边界：单会话串行同步；单纹理驻留（纹理池生命周期未测）；批 4 直传未测得（API 面不可达如实登记，SPLIT 仅探针级）；2 张照片循环；单日单窗。harness `POC/core-performance/baseline/src/bin/realmodel-gpu-direct.rs`（纯 POC 零 crates 改动）。

## 当前源码验证（sdk-bench，已收口——真实模型三后端算力分列实测，2026-11-16）

清偿 v0.8.0 诚实边界"真实模型核显/独显算力分列未测"（v85 合成分列口径警示"合成管线固定开销主导不具算力代表性"）。真实 YOLO11n（动态批版）在 CUDA@RTX 5060（selector "rtx"）/ DML@Arc 140T（selector "arc"）/ CPU（ort-dml-124 CPU EP）三后端×批 1/攒批 4 两形态实测（每臂独立进程——DML/CUDA 互斥；3 轮×60s 取中位+warmup；输入 bus/zidane 640² NV12 循环；检测数身份断言六臂零漂移）。**定性结论（对外口径；绝对数值按 v0.8.0 口径纪律不进公开文档，完整矩阵+复现命令见 `.local/evidence/sdk-bench-20261116/realmodel-split.md`）**：①真实模型下 run 段（纯推理）分列显著——GPU 对 CPU 加速 2~3×，合成口径"三后端无分列"被打破；②端到端仍被 CPU 预处理拉平一半——prepare（NV12→RGB letterbox 归一化）三后端同值、占 GPU 臂帧延迟约半，"固定开销主导"从完全主导降为约半主导，预处理 GPU 化是下一步拉开端到端差距的明确杠杆；③小模型单帧形态 DML@核显快于 CUDA@独显（单帧同步提交形态开销主导），独显价值在攒批形态兑现；④攒批方向后端分裂（接入方选型要点）——CUDA 攒批正收益（run 摊薄+端到端提速两成），DML/CPU 攒批负收益（DML 端到端降两成半，与 v0.7.x ROI 线"照片实测批 4 较慢"一致）：**攒批只推 CUDA 线，DML/CPU 线逐帧更优**；⑤显存攒批约翻倍（核显含共享内存口径），多路预算按形态+后端取表。诚实边界：单会话串行同步形态（多路未测）；输入仅 2 张公开照片循环；prepare 为 CPU 像素路径（GPU 帧直传不在本批）；单日单窗（跨日复跑/小时级长稳/冷启动未测）；DML 单帧快于 CUDA 不外推大模型/高并发形态。harness `POC/core-performance/baseline/src/bin/realmodel-split.rs`（纯 POC，crates 生产代码零改动）。

## 当前源码验证（sdk-rtmp-multi，随 v0.8.1 发布——多路并发 RTMP 推流验证，2026-11-16）

纯验证+测试扩展（分支 `sdk-rtmp-multi-wip`，基线 main@bf797e9；ABI/API/行为零变化），清偿 sdk-rtmp-wip 诚实边界"多路并发未测"。新 ignore 门 `rtmp_multi_lane_gate_pushes_concurrent_streams`（run-camera-gates.ps1 批 RTMP）：单 ctx N 路并发推流对同一 MediaMTX 实例（rtmp-gate.yml@11935）不同路径 `live/lane{N}`，**每路互不相同编码尺寸**为串流断言载体（串流必致宽高失配）——逐路 ffprobe（h264+本路宽高+flv+单视频流 `width=` 恰一次）+并行 2s ffmpeg 接收窗口+每路独立泵线程+逐路状态断言（CONNECTED/字节独立累计/零重连零退避零失败）+逐路三段式关闭；路数 `AM_SDK_RTMP_GATE_LANES`（默认 4，2..=8，更高为探测复跑不进批）。实测：4 路两轮全绿（10.04s/10.02s）、单路回环门零回归（42.71s=bf797e9 基线）；边界探测 6 路绿（10.07s）、8 路两轮绿（10.22s/10.13s）+MediaMTX 日志实证 8 路独立连接/发布——**到顶形态=门的尺寸表设计容量（8 尺寸）而非系统上限**：MediaMTX 默认 maxSessions 无限（8 会话同窗全收）、SDK 控制预算 8×256B=2KiB≪64KiB 且不占 controls 项数、8 路门时长与 4 路持平（瓶颈在收流等待窗非编码）；>8 路需扩尺寸表（测试设计演进），不据此宣称已验。诚实边界维持：仅回环（127.0.0.1），跨机/公网对端、rtmps/rtmpt 前缀、小时级长稳、>8 路未测。验证 `.local/evidence/sdk-rtmp-multi-20261116/`（含 mediamtx-8lanes 日志归档与 bash/MSYS PATH 盘符冒号排障记录）。

## 当前源码验证（sdk-rtmp-wip，随 v0.8.1 发布——RTMP 推流状态导出+首次真机回环验证，2026-11-15）

串行链第三环（v0.8.x RTMP）：**ABI 1.6→1.7 兼容新增（65543）**——`amc_stream_get_status` 只读快照（连接状态/累计重连尝试/累计推送载荷字节/最近退避档/最近失败稳定码；write 重连持锁期间并发查询 `sdk.tryAgain`；错误码复用零新增；生成链全量同步 freeze r13→r14，`am_stream_status_t` 布局按基线复用路径手工登记+sdk-abi layout 测试交叉验证——本机 gcc 工具链不可用）。**首次真机 RTMP 服务端端到端**（关闭 S5 期"RTMP 对端未验"诚实边界）：回环门 `rtmp_loopback_gate_pushes_valid_stream_and_exports_status`（ignore 清单，run-camera-gates.ps1 批 RTMP；MediaMTX v1.21.3 显式 rtmp-gate.yml@127.0.0.1:11935）——SDK x264 推流+ffprobe h264/320×240/flv+ffmpeg 2 秒接收窗口全绿；断线臂（杀服务端→write 15s 预算耗尽 `camera.timeout`→并发 get_status 实证 tryAgain→DISCONNECTED/重连计数/退避档/最近失败全导出→字节跨断线单调）；重启服务端续推回 CONNECTED（失败码保持），门 42.7s 收口无残留进程。**顺带两处既有重连路径缺陷修复**（门暴露，行为修复非 ABI）：预算耗尽/停止出口不累计重连计数；connect_stream 将 5s 单段中断线上暴露的连接失败归一 Timeout 致重试环单发终止（本机 FFmpeg 拒连最迟 5s 暴露实测）——修复后 Io 类失败在总预算内走完整退避梯，预算越过仍归一 timeout。既有 amc_stream 单测零回归；workspace 561/0。诚实边界：仅回环验证（127.0.0.1）；跨机/公网 RTMP 对端、rtmps/rtmpt 前缀（FFI 校验仍限 `rtmp://`）、真实长稳（小时级）未测。验证 `.local/evidence/sdk-rtmp-wip-20261115/`。

## 当前源码验证（sdk-ovgpu，随 v0.8.1 发布——OpenVINO 原生 GPU 设备定向，2026-11-15）

OpenVINO 原生引擎（backend=4）GPU 定向贯通（清偿 v0.8.0 诚实边界"OV native 仅 CPU 插件"；C ABI 零变化，消费 v0.8.0 selector 合同 §3.5b）。实现面：DXGI 存在性校验照旧 → 引擎装载期按 OV 自身设备域解析（`ov_core_get_available_devices` 可用性检查 → FULL_DEVICE_NAME 子串消歧（同 needle/instance）→ 单 GPU 域名称未命中回退 → DXGI 命中适配器厂商核对词把关）；无 GPU 域/定向不可达=候选失败 stage=`gpu_device`（不静默编译 CPU、不跨厂商换卡）；不传 selector 的 backend=4 保持 CPU 现状零变化；device 标签按实际编译设备回填（`OpenVINO:GPU`）。**运行库评估**：盘上唯一含 GPU 插件的运行库=ort-ov-124-final（官方 onnxruntime_openvino 1.24.1 wheel 的 OpenVINO 2025.0.0；205 导出⊂2026 线 211，绑定 30 符号全在；元素序数为 2025.1 前旧表全表 +1——SDK 按 buildNumber 选线适配后该运行库 CPU/GPU 双可用；2025.0.0/2025.1.0/2025.3.0/2026.1.0 头文件逐项对照定位分界）。**真机门**（Intel Arc 140T，OV 2025.0.0 GPU 插件经 Windows 驱动店发现可达——本机无注册 OpenCL ICD）：GPU 定向编译+真实推理+同进程 GPU/CPU 统计对拍（mean 3.214e-3/std 1.994e-3/max 1.691e-4/min 1.431e-2——OV Intel GPU 插件对 f32 模型隐式 FP16 变换的官方默认行为；门=稳健统计 1e-2+极值 5e-2）+CUDA 线 ORT 同进程共存零互斥（OV 原生不在 ORT 进程域）；不可达定向（needle "rtx" 命中 DXGI 独显、OV GPU 域仅核显）stage=`gpu_device` 候选失败→回退 ORT CPU 真实推理+strict 拒绝；E1 矩阵（冒烟/ORT 对拍 3.15e-4/回退三档/runtime_dirs 接线）两线运行库双绿（2025.0.0 六门全绿 5.06s、2026.1.0 五门全绿 3.07s，GPU 编译门对 2026.1.0 不适用——CPU 插件闭包按设计诚实失败）。单位测新增：元素序数双线往返/版本前缀判定/pick_gpu_device 纯函数八域案例/DXGI vendor 解析与 backend=4 匹配域。诚实边界：同厂商多实例 OV 域内次序不与 DXGI 序挂钩；GPU 数值带隐式 FP16 漂移类；真实模型（YOLO 级）吞吐未测；OV EP 线（backend=1）Error 127 维持。验证 `.local/evidence/sdk-ovgpu-20261115/`（两线门 log）+`docs/verification/sdk-ovgpu-20261115.md`；门禁 fmt 干净/clippy 仅预存警告/单测 am-vision 126+am-vision-ffi 81 全绿/check-boundary 297/doc-coverage 0/bindings 0/zero-semantics 0。

## v0.8.0 验证状态快照

设备定向选择器（sdk-v08 线，随 v0.8.0 发布；ABI 1.6 兼容新增 65542，合同 §3.5b+types §3.1 `am_device_selector_t`）：适配器描述子串+实例序号显式定向 GPU 适配器（定向键跨重启稳定，不依赖 DXGI 枚举序与 LUID），vision（`am_backend_selection_t.device`，CUDA 候选 selector 优先于既有 device_id）与 camera（`am_decoder_config_t.device`，D3D11VA）双侧贯通；匹配域排除软件适配器，零命中/实例越界 `sdk.invalidArgument` 同步拒绝，定向与回退正交（定向核显后硬解失败仍按 PREFER_HW 回退软解）。顺带三债修复：DirectML 会话选择报告 device 字段误写 "CPU" 改真值；DML 依赖检查按合同回退系统 DirectML 可见性（System32 1.15.6 实测含单测）；后端共存矩阵补缺失的 OpenVINO 原生（backend=4）行。

门口径：vision **17 门=两批两进程**（DML/CUDA ORT 同进程互斥是部署形态，见下）——批一 16 门 CUDA ORT 进程（`--skip device_selector_e2e`）16 passed 48.33s，批二新门 `device_selector_e2e_targets_intel_igpu`（DML ORT 专进程）1 passed 多次复跑绿；camera **21 门**（新门 `decoder_device_selector_targets_intel_igpu_and_rejects_zero_match` 入列一键脚本，SUMMARY 21/21）。**定版时点登记例外（协调裁定 2026-11-15）**：world_e2e 攒批时序门（40ms 窗口四帧断言）负载敏感——定版窗口系统内存压态（free 7.8-16.7%，外部构建负载）下批跑+单跑红（batched 3/4），轻载全绿历史链完整（v0.7.2 发版 16 门 39s/V8.3 分支 3 轮 50-53s/单跑 2.6s）+改动面零交集非回归；**负载退后已即时补验：单跑绿（6.62s，2026-11-15 定版同日）——登记升级为"负载敏感 flaky、轻载稳定绿"**。新门断言面：定向 Arc 命中 device_label 真值+候选 device_id 精确回读+逐帧推理身份断言（DML 最大偏差 0.000000）/对照臂 match:"RTX" 命中独显同款跑通/零命中 rc 3 双侧同步拒绝+零句柄/多路浸泡。

纯核显端到端（Intel Arc 140T，10 分钟并发窗口，硬解与推理并发表跑）：D3D11VA@Arc 4 路 284,988 帧、聚合 **475.0 fps**、单路 p50 8.16-8.19 ms；DML@Arc 4 路（image-dynamic 224² 同步请求）34,319 帧、聚合 **57.2 fps**、p50 68.4 ms——双门终态 ok、零失败零身份漂移断言触发；3 分钟复跑平稳（475→430 fps/57.8）。采样法（如实）：核显无 nvidia-smi 口径，用 Windows 性能计数器（任务管理器同源，5s 间隔、按 engtype 分列）——camera 进程 GPU 提交内存 328.4MiB 恒定（21 采样零漂移）、VideoDecode 引擎 avg 63.4%/peak 71.0%、3D 引擎 avg 28.7%（RGBA 转换落 3D）；vision 进程（DML）提交内存 75.0MiB 恒定、呈 3D 引擎 avg 6.1%/peak 8.0%（Compute 0）。首窗采样调用失误落空（传参错误非计数器不可用）已如实登记，3 分钟补窗为有效采样窗。

DML/CUDA 同进程互斥实证：DML ORT 已初始化（模型已加载并推理）后，同进程第二 ctx 挂 CUDA 线 ORT 目录发起加载——legacy（`amv_model_load`）与 selection（`amv_model_load_selected`）两入口均返回 rc 1026 `vision.backendConflict`，DML 会话拒绝后继续推理正常（多轮复现；反向顺序同码路径对称）。部署结论：每进程单一 ORT 运行库，DML 形态=专用进程且 PATH 不挂 CUDA 线 ORT 目录（INTEGRATION 已载）。

性能分列（image-dynamic.onnx 同模型同输入逐帧身份断言，每臂独立进程、warmup 20、窗 60s）：DML@Arc 140T 59.4 fps/p50 16.37 ms；CUDA@RTX 5060 60.1/16.22；CPU（DML 包 CPU EP，纯核显机回退臂）62.5/15.94。**口径警示：三后端数字几乎相同不是"核显追平独显"**——该合成模型计算量极小（DML 引擎占用仅 ~6%），瓶颈是同步请求的管线固定开销（解码/预处理/调度/会话提交）；本表只证「定向不引入回退代价」与「三后端同管线可用性」，不作算力对比，真实模型（YOLO 级）分列待后续批次。

诚实边界：真实模型核显/独显算力分列未测；4 解码器并发创建个别 rc 8（resourceExhausted）未定位（浸泡窗口采用窗口前串行创建+窗口内并解，多路并解语义不受影响）；OV EP 线 provider 运行库 Error 127 维持阻塞；OV 原生引擎对合成模型编译失败（native -1，E1 真实模型线不受影响）。验证记录 `.local/evidence/sdk-v08-20261115/v85-igpu-e2e.md`（原始 log/csv 与复现命令同目录）；门禁：fmt/clippy 干净、check-boundary 297/0/0（mod.rs 两处指纹链式登记）、ABI 生成物零触碰。

## v0.7.2 验证状态快照

质量收尾批（sdk-p2，决策人 2026-11-15 批的 v0.7.2→v0.8 核显→v0.8.x RTMP 串行链首版）：①**池退出 detach 挂死根治**——根因 cdb 双变体实证：GPU 纹理注册缓存 atexit 清理运行在 DllMain detach 上下文（持 loader lock），末引用 COM Release 触发 NVIDIA 驱动（nvwgf2umx）内纹理销毁永久等待=挂死变体；ExitProcess 跳 onexit+cudart detach 拆残留注册访问已释放地址=崩溃变体（0xC0000409，即 v0.7.1 登记的失败模式退出异常，同根消除）。修复=删 atexit 登记改末位会话显式清理（registry::release_for_shutdown，调用方线程）。验证：最小复现 exit 0（修复前 120s 挂死）+pool_soak 去 TerminateProcess exit 0×4+PM 复跑+16 门×2+workspace 18 套件；已知代价=close 重开会话重注册纹理毫秒级。②失败模式 0xC0000409 复验消除：强制严格对拍失败（166px TF32 分歧 panic 如预期）退出码 101 标准、c409/STACK_BUFFER_OVERRUN 输出零命中。③**多会话冷启动补验**（v0.7.1 诚实边界清偿）：容量=ctx max_models 8 槽位实测（8 检测+池化塔=9 槽被预检拒）；满槽 7 独立会话 120s **零拒绝**、GPU 峰值=稳态 5378MiB/8151MiB 无冷启动尖峰、host priv 6.72GB 150s 零爬升、7 会话冷启动 <30s 含预热；级联对×N 并发冷启动/小时级长时/现场负载仍如实未测。④**am-camera-ffi 门 harness 债清偿**：20/20 门全绿（PM 复跑复现）——散佚根因=单变量服务诉求冲突多门（如 AM_SDK_H264_SAMPLE 被 5 门共用），必须分批设 env；回环 RTSP=仓内 MediaMTX v1.21.3；沉淀 run-camera-gates.ps1 一键脚本+映射 README（附源码断言依据）防再散佚。收口门禁：fmt/四检/freeze（ABI 1.5 工件零触碰）/boundary 296/workspace 全绿。证据 `.local/evidence/sdk-p2-20261115/`（t1-detach-diagnosis.md+cdb 三栈/t3-multi-session-coldstart.md）。

## v0.7.1 验证状态快照

研究线（GPU ROI 级联）验证（`b230ecd`..`ed51905`，证据 `.local/evidence/roi-production/`）：四张合成测试图案回放、每张 8 ROI 对拍，CUDA CPU 像素前处理和 GPU 纹理输入的最大框差为 0.123 像素，CUDA 逐个和批 4 最大框差为 0.947 像素。CPU 与 CUDA 后端的低置信度首选框存在 166.05 像素差异，在相同 CPU 像素输入下复现（阈值边缘首选框切换，与 GPU ROI 坐标回映无关）。隔离进程禁用 TF32 后，四张画面 CPU/CUDA 最大框差为 0.00142 像素，CUDA 逐个与批 4 最大框差为 0.00277 像素。ABI 1.5 严格 CUDA FP32 会话选项复测：同一批四帧 CPU/CUDA 最大框差 0.00130 像素，CUDA 逐个与批 4 最大框差 0.00142 像素。20,275,200 字节准入边界、拒绝、CPU 像素显式回退、取消及双模型在途排空已在本机验证。随后在 bus 与 zidane 两张公开实景照片上，以真实 YOLO11n 权重、0.25 置信度阈值验证——两张照片各 8 个固定 ROI 的首框一致，CPU/CUDA 最大差 0.000077 像素，逐个/批 4 最大差 0.000115 像素，动态 ROI 回映最大差 0.00008 像素。三路共用会话的 15 请求均完成，热态账本峰值 60,825,600 字节，排空归零，设备显存采样增量 2 MiB 后回到空闲读数。批 4 在照片实测中较慢，保持显式可选。冷启动峰值、多独立会话和现场负载未测。

语言封装验证（`0ad06fa`）：Python 四路结果逐项对拍，C# 四路异步请求提交后释放 RGB 拥有者，随后等待、取回并确认结果；两种封装均在同一 Context 连续创建、关闭三个池；旧 v0.6.5 Python 绑定以 ABI 1.3 加载 ABI 1.4 双库，完成初始化、单帧结果对拍、确认和关闭销毁（前向兼容实证）。

**PM 独立复验（定版前）**：GPU 级联门 `gpu_cascade_public_entry_real_replay` 以 FP32 严格对拍（FB_ROI_CUDA_FP32=1+FB_ROI_REQUIRE_CPU_PARITY=1）复跑绿——回放臂 33.53s+照片臂（真实 YOLO11n）14.65s；workspace **18 套件 528/0 零失败**；四检绿（bindings 0/doc-coverage 197 符号 0 漏/zero-semantics 0/freeze 11 工件过=ABI 1.5 基线已重算）；boundary 296 源文件 0 违规；**vision 侧真机门 16 门同进程串行全绿 39.03s**（15 门+gpu_cascade 新门入列）。发布门环境债如实登记：am-camera-ffi 19 个 ignore 门 12 绿 8 阻塞（回环 RTSP 服务器搭建+样本变量映射的历史 harness 配置散佚；8 门全在本版改动半径外，所涉文件的 workspace 单测全绿）——登记 v0.7.x 待办不阻塞本版。构建注意：本机 Release 并行 codegen 出现 rustc 原生异常（研究线发现），`CARGO_BUILD_JOBS=1`+`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` 绕过，发布构建采用。

GPU ROI 已实现 ABI 1.5 显式可选级联输入，随 v0.7.1 发布。四张合成测试图案回放、每张 8 ROI 对拍，CUDA CPU 像素前处理和 GPU 纹理输入的最大框差为 0.123 像素，CUDA 逐个和批 4 最大框差为 0.947 像素。CPU 与 CUDA 后端的低置信度首选框存在 166.05 像素差异，在相同 CPU 像素输入下复现。隔离进程禁用 TF32 后，四张画面 CPU/CUDA 最大框差为 0.00142 像素，CUDA 逐个与批 4 最大框差为 0.00277 像素。候选新增 ABI 1.5 严格 CUDA FP32 会话选项。采用该选项复测，同一批四帧 CPU/CUDA 最大框差 0.00130 像素，CUDA 逐个与批 4 最大框差 0.00142 像素。20,275,200 字节准入边界、拒绝、CPU 像素显式回退、取消及双模型在途排空已在本机验证。随后在 bus 与 zidane 两张公开实景照片上，以真实 YOLO11n 权重、0.25 置信度阈值验证。两张照片各 8 个固定 ROI 的首框一致，CPU/CUDA 最大差 0.000077 像素，逐个/批 4 最大差 0.000115 像素，动态 ROI 回映最大差 0.00008 像素。三路共用会话的 15 请求均完成，热态账本峰值 60,825,600 字节，排空归零，设备显存采样增量 2 MiB 后回到空闲读数。批 4 在照片实测中较慢，保持显式可选。冷启动峰值、多独立会话和现场负载未测。

v0.7.0 后的语言封装已用本地 Release DLL 和合成 ONNX 模型验证。Python 四路结果逐项对拍，C# 四路异步请求提交后释放 RGB 拥有者，随后等待、取回并确认结果。两种封装均在同一 Context 连续创建、关闭三个池。旧 v0.6.5 Python 绑定以 ABI 1.3 加载 ABI 1.4 双库，完成初始化、单帧结果对拍、确认和关闭销毁。

## v0.7.0 验证状态快照

推理池编排 API（sdk-p1，六批提交 `95ada4e`/`0dea86b`/`f6da676`/`edc3faf`/`1a6a971`/`592a170`，ABI 1.4 兼容新增 65540）：合同冻结（§3.5a/§3.4a——三导出校验顺序/原子回滚/借用语义/两阶段关闭/线程；错误码零新增）→生成链全量同步（freeze 基线升 r11）→池实现（含 batching.rs TOCTOU 既有生产竞态修复：两段锁索引跨锁复用并发缩表越界，改单锁 upsert）→关键路径单测 11（desc 域全分支/槽位记账/回滚/lane 映射/借用关闭语义/非池红线回归）→真装配 e2e 两门（GPU 直传 8 路双分片全流程+CPU 像素批 2 臂）。**验证**：**15 门真机门同进程串行全绿 25.74s**（cb72418 串行口径；门禁执行坑两条登记：真机门须 `--test-threads=1`，rtk 代理清洗 PATH 须直跑 cargo）；workspace **18 套件 528 测试零失败**；fmt 干净/clippy 零新增（3 条 am-camera 预存）/bindings 0 issues/doc-coverage 0/zero-semantics 0/freeze-abi 11 工件过（ABI 1.4 r11）/boundary **291** 源文件 0 业务依赖 0 外部路径。**长稳**：通道层 8h（内存零爬升+GPU 事件零异常）；池 API 形态按组合论证收口——归因复跑进程级采样**池进程稳态 Priv 净增 <8MB/11min≪500MB 判据线（净健康实锤）**，凌晨 8.6GB 系统级增长定性复合外部负载（复跑窗口 top5 进程级抓证当场复现，归因报告存内部证据目录）。**诚实边界**：①194.8 items/s 为发布机单卡研究口径（RTX 5060 Laptop/CUDA ORT 1.31.1/驱动 621.14），跨机需复验；②已知问题（仅退出期，运行期零影响）：宿主退出时池分片会话 DLL detach 路径可能挂死——退出前显式 `amv_pool_close` 排空即可规避，强杀不损数据，列 v0.7.x 首个修复候选；③完整 4h 长窗定量未补跑（组合论证收口，列可选补强）；④批 3 形态固有低吞吐维持 INTEGRATION 分通道指导（GPU 直传批 4 主推）。

## v0.6.5 验证状态快照

v0.6.4 热修（`314d2f8`，内部修复无 C ABI 变更）：①单帧非攒批回归——B1.2 执行槽入口（exec_stage::enter）长度一致性检查排在零份额旁路之前，单帧一次性全额入账路径（admissions 非空+charges 空）len 1≠0 误报 `sdk.internalError`(28) 整笔收口；vocab/world 真实权重 4 门暴露（rc=28 无 detail）；**归因链=v0.6.3 worktree 同环境对照绿（排除驱动/ORT 漂移）→input.rs 还原仍红→scheduler 家族还原绿→锁定 B1.2→diff 复核定案**（全程 `.local/evidence/sdk-b1-20261112/p1-attribution.md`）；修复=旁路前置（两块对调）。②GpuPipeline 冷启动顺序——establish_context（cuInit+primary）前置到 PTX JIT 前，业务线程冷启动首触 GPU 帧不再必败伪 JIT(3)（探针可复现→RED→GREEN 回归测试 coldstart_tests）。**验证**：4 门真实权重门修复后单跑/跨进程全绿；**ignore 真机门 13 门分进程全绿**（同进程串行末门 ctx 初始化挂=预存测试隔离债另登记——12 门资源累积，与本次修复无关）；am-vision 112/0+am-vision-ffi 69/0；m2b 四门/批 C 组装/B1.5 双 Model 门回归全绿；workspace 门禁绿；boundary 287。**影响面如实登记**：v0.6.4 制品单帧非攒批路径全坏（rc=28 误报），AM-RT 在 0.6.3 无恙未受影响；**发布清单已补"ignore 真机门全列"检查项**（B1 验证盲区制度修复：守恒族全攒批路径，单帧覆盖仅 ignore 门）。

## v0.6.4 验证状态快照

多 Model ctx 预算分配（sdk-b1，`5388a78`，内部调度无 C ABI 变更）：执行错峰槽（exec_stage.rs——补账前取槽至执行完成释放，等槽批仅持守恒挂起份额；GPU 直传零执行份额批整槽旁路）+编码路径瞬态源面出账+包络混记注释；护栏总量/三层/整笔拒绝/守恒全保持。**验证**：am-vision-ffi **69 单测**（新增守恒族 8 测：双 Model 叠加压力/交替周期归零/等槽保持归还/取消 TTL 排空）+真机 ORT 门 **4/4**（新增 `batch_e2e_dual_model_staggered_execution`：双窗成批/逐项身份/在途关闭互不干扰/守恒/零拒绝）；workspace **9 套件两轮全绿**；boundary **287**（源码修订链式登记）；freeze-abi 过（ABI 工件零触碰）。**量化四臂（SDK 真路径 8 路 25fps w40，ORT 1.31/CUDA 13.4.92 驱动 621.14，`.local/evidence/sdk-b1-20261112/`）**：CPU 双 Model 批 3=20.1/批 4=56.5（拒绝 75%→0 解锁达成；错峰买可用性不买速度——持槽含预处理串行化；CPU 通道最优仍批 2=97.7）；**GPU 直传双 Model 批 4=194.8 items/s 零拒绝（200 需求 97.4% 实质满额）——120-150 承诺超额兑现，"8 路不可达"旧论（CPU 像素口径）在 GPU 直传通道推翻**；单 Model 回归锚 56.3（vs 57.9 差 2.8% 噪声内）；GPU 事件日志四臂零新增。**诚实边界**：批 3 反常（全凑满零截止却 355ms/批 vs 批 4 131ms）归因未拆分登记后续；GpuPipeline 冷启动顺序（PTX JIT 先于 cuInit，首触线程无上下文必败，探针可复现）登记下轮立项候选；GPU 直传 194.8 为开发机单卡口径（RTX 5060 Laptop/621.14），跨机需复验。
当前本地源码与发布版一致时以 Git 提交核对；领先时以本页登记。发布流程见 [发布清单](RELEASE_CHECKLIST.md)，逐项验证证据见 [verification 目录](verification/)（按主题命名，含过程记录）。

## v0.6.3 验证状态快照

**文档指导版（零代码语义变更；变更=文档+公开头文件注释+版本元数据 0.6.2→0.6.3，DLL 功能与 v0.6.2 一致）**：攒批吞吐优先配置指导（批 I，`sdk/INTEGRATION.md` 攒批段）——max_wait_ms 取凑满时间尺度（非帧周期）、非整除路数陷阱（6 路×批 4×wait=40 比全凑满低约 45% 且可低于逐项；wait=120 恢复 99.9% 凑满）、wait=0 即入即发语义（代码取证：零宽窗口零挂起零死等）；CHANGELOG 定版段含 131 复测锚点（621.14 驱动+ORT 1.31.1/CUDA 13.4.92：8 路 w40=57.9 items/s 1868 批零截止 meanN=4.00；6 路陷阱=34.8 items/s 截止/凑满交替同构 meanN=3.0——陷阱形态跨驱动复现、幅度驱动敏感）与 CUDA 口径勘误（126 口径实为 12.9.79，按包内 DLL ProductName 订正）。**门禁债清偿（v0.6.0 起积压，本版复跑清单检查暴露）**：dual-dll-abi-types.md 为 0.6.0 新增级联/跟踪/帧导出结构体补 20 个零值语义标注（语义取自合同正文，如 track_id/hits 输出自 1 起故 zero=invalid；一处旧标格式规范化）+生成链同步 am_sdk_types.h 注释（41 行，仅注释无布局/签名变化）+INTEGRATION 四个级联/跟踪 API 名展开全名（过整词文档检查）。am_sdk_types.h 属 11 项冻结工件（全文哈希），注释同步触发 freeze 检查漂移——**freeze 基线已重算并单文件归因**（无 ABI 布局/符号变化，同批 D 先例）。**验证**：workspace **508 绿/0 失败**（与 0.6.2 基线同数，PM 独立统计）；fmt 稳定/clippy（1.97.1 工具链组件当日补装）零告警/bindings 0 issues/doc-coverage 0 missing/zero-semantics 0 problems/boundary 285（0 业务依赖/0 外部路径）/freeze-abi check 过（11 条目，重算后基线）；探针+复测两臂监控全绿（事件日志零新增、显存满载后完全释放、内存账本闭合）——报告 `.local/evidence/driver-incident-20261112/`（内部证据，不入公开包）。**诚实边界**：本版无新代码验证面（测试数字沿用 0.6.2 基线的同一代码语义）；131 复测为本机单卡口径（RTX 5060 Laptop/621.14），跨机绝对值需接入方复验；GPU 推理验收范围维持既有登记（Windows x64 CPU+硬解探测为主体验收面）。


## v0.6.2 验证状态快照

档案注册表演进（批 D，兼容新增、无 C ABI 变更）：`detect-yolo-world-batch-v1`（批动态双输入亲和档案：images 批动态 H/W 钉 640、3-D txt_feats 批轴对齐、输出 anchors 钉 8400）+ `text-encoder-clip-dynseq-v1`（seq 动态文本塔）——批 C 登记的"无可批 PROFILE 图像模型"接口级缺口解除；vocab 注入批语义 CPU/GPU 统一（3-D 逐帧快照，[N,rows,dim] 字节同构）；raw-affinity 解码 anchors 改取实际运行期形状（批拆分 [1,rows,anchors] 与既有行主序索引兼容，无新解码分支）。**验证**：分 crate 测试 am-vision **112**/am-vision-ffi **61** 零失败（新增单测：注册表条目/批轴解码等价/注入秩/平铺/估计）；真机门全绿——新增 `world_e2e_cpu_real_vocab_pipeline`（真实 text.onnx dynseq 塔编码词表→真实 world.onnx 3-D 注入→亲和解码/hits/label；输出布局 [1,7,8400] 断言）与 `world_e2e_gpu_direct_and_batch_window_match_single_runs`（GPU 直传 vs CPU PNG 亲和分通道 Pearson r=0.927；真实 PROFILE 图像攒批 4 帧成单物理批 formed=1/batched=4/rejected=0 四跑稳定、逐项 raw 对拍 ≤0.4% 相对漂移）；既有 vocab e2e 2/2、FFI batch e2e 3/3、批合同门、GPU 组装门全绿；clippy 改动 crate 零告警；fmt 稳定；闸门 **284**（11 条目链式登记 reason 历史保留）。**诚实边界**：仓内无 CLIP tokenizer——真实权重 e2e 用词表区间确定性 token ids，断言管线正确性不主张检测语义（真实画面近噪声段最高亲和分 0.0042，阈值自 raw 头自标定）；攒批夹具为 world.onnx 仅追加 `am.sdk.batch_axis` 元数据的派生副本（权值不动，`.local/tests/yolo-world-batchd/`）；anchors 全动态档案与级联路径维持既有输出预算回退口径；~~freeze 基线漂移与 vocab.rs 登记缺口~~ **已随 87c4d68 处理**：freeze-v1 全数归因重算（v0.6.0 ABI 1.3 工件+档案演进六工件，RELEASE_CHECKLIST 补 `freeze-abi --check` 检查项堵漏）+vocab.rs 补登记（闸门 284→285）。

**批 E（攒批入账分期计费 `170dd7e`）**：挂起期按实驻留入账（1080p→640 从 17.8MB 全周期估算降至 3.1MB/项）+执行期补账（载荷+合并+ORT 副本 24B/px），上限/拒绝语义零改动。**验证**：池化复跑窗口凑满 3.0→4.0（1843 批凑满触发 1840/截止仅 3）、背压 30270→0、吞吐 +14%（31.9→36.5fps）；净增 3 守恒单测；FFI 批 e2e 3/3（含 6MiB 收紧判别门）。尾延迟形态变化（排队替代节流）入档供接入方按 SLA 选择。

**批 H（JPEG 导出编码提速 `8d48137`）**：底座换 jpeg-encoder 0.7.1（纯 Rust+AVX2 运行时检测），4:4:4 钉死对齐旧底座实际输出（image crate 文档标 4:2:2 与实际不符，SOF0 取证）；纯编码 1.75-2.1x（1080p q95 50.9→26.6ms），PSNR 全档略优+守门测试（参考编码 ±3% 尺寸界）；许可三文本入 NOTICES。诚实边界：端到端增益按 NV12→RGB 换算占比折算，接入方绝对值复验中（AM-RT 排期）。

**workspace 508 绿/0 失败**（发版时点全量）；指纹闸门 **285**；bindings 0 issues；ABI frozen 11 不变。

## v0.6.1 验证状态快照

张量攒批回归修复（`631e68d`：10-29 起 N>1 动态轴合批整批拒，复原为输入首轴对照）+ GPU 直传开放词汇（`fd88c62`）+ 图像项自适应攒批（`cdd3027`：聚合键执行入口三态/GPU 帧接受段预处理 §3.3a 落地/设备侧组装/逐项 params，合同 §3.5 图像项条款，无 C ABI 变更）+ H264 会话 NotReady 热修（`d6b8fc1`）。**验证**：workspace **499 零失败**（两遍口径：批 B 验收 496+批 C 净增 3）；真机门全绿——批合同门（动态 1/3/64+固定 4+漂移拒斥）、FFI `batch_e2e_*` 2/2（真实窗口攒批→单物理批→逐项身份）、vision `gpu_batch_assembly_matches_single_runs`（world.onnx 四帧设备组装对角差<0.8%）、vocab GPU 直传对拍 5/5（PM 独立复跑）、vocab CPU/GPU e2e、m2b-repro full 8 零崩（fmt 后复跑）；clippy 改动 crate 零告警；闸门 **284**；Release DLL 重建+冒烟（攒批真实活跃）。**池化 8 路对照**（`POC/core-performance/briel-c-pooled.md`）：结构性负结论——池化+攒批 AUTO 31.9fps vs 独立会话裸跑 109.6fps（单池化会话串行进单 CUDA 流，合批 3.0×1.36=4.1 流当量<8 流），不推翻"8 路 25fps 单卡不可达"；尾延迟池化 P99 114ms vs 348ms 平滑。**登记未验/边界**：①档案注册表无可批 PROFILE 图像模型（单输入档案锁 batch=1/双输入亲和档案互斥）——机制就绪待注册表演进（PM 决策，world-head 3-D 文本条目候选）；②CPU/GPU 双路径 vocab 批语义暂不一致（受①保护，演进时统一）；③预处理入账口径 17.8MB/项估算 vs ≈8MB 驻留把攒批在飞压到 3 项（多路必背压，重估待办 PM 决策级）；④vocab H2D 搬运成本未单独计时；⑤真实 world.onnx 权重 GPU 直传未测（验证基于合成亲和头）。

## v0.6.0 验证状态快照

ROI 级联推理 C1（合同 §4.1，接入方 8 点确认冻结 2026-11-05）+ 跨帧目标跟踪（§4.1b，接入方 6 点确认，参数上限入合同）+ 单帧 JPEG/PNG 导出（§2.11，接入方确认归档）+ Rust 直依赖调用示例。**验证**：workspace **489 项测试零失败、两遍稳定**（含 cascade 7 核心+1 FFI、tracker 13 核心+7 FFI、frame-export 7 核心+1 FFI）；真机门——cascade/vocab 双 e2e 合成模型真实 ORT 全断言过（静态 ROI 坐标回映手算值/动态规则 primary_index 溯源/独立阈值/跳过计数三态）；帧导出 PNG 无损往返+JPEG 质量序+NV12 矩阵换算单测过；并行测试 ctx 准入竞争修复后两遍全绿；clippy 新码零告警；check-boundary 282 全绿；C ABI `AM_ABI_VERSION` 65539。下游实证背景：小目标全图直检 0.167→ROI 放大 0.461、检出框 7→15（EXTENSION_CAPABILITIES C1）。

## v0.5.0 验证状态快照

FILE 阶段 2（seek/duration/rate/loop，合同 §2.4 阶段 2 段，接入方两轮确认锁定）+ 开放词汇 A1+A2+A4（`amv_vocab_bind` 词表绑定+亲和解码+命中明细，合同 §4.1，接入方六点确认含 pad 约束）+ 审计清偿批（P1/P3/L1/L2 修复+测试盲区 9 项回归锁，七项合同语义全过未发现真缺陷）。**验证**：workspace 447 项测试零失败（437 常规+10 真机门）；真机门——camera 侧 14+12 passed（含 seek 三模式/EOF 复活/循环重放/EXACT 过滤集成、FILE EOF 全链），1 项 D3D11 并行 flaky 单跑通过（既有已知非回归），8 项回环 RTSP/native 隔离库环境缺与基线一致；**vocab 双模型端到端已验**（合成 Gather 常量表文本塔+Mul 广播亲和头，真实 ORT：bind→注入→组内合并→hits/class_name→re-bind 换词全断言过；过程中修出三个集成缺口——load 动态维/图像入口双输入放行/hits 所有权，见提交 2e7a723）；clippy 零告警；check-boundary 270 全绿（指纹链式更新）；四机器闸门（bindings/doc-coverage/zero-semantics/freeze）过。C ABI `AM_ABI_VERSION` 65538。运行库版本：FFmpeg s5-encode（avcodec-63）。

## v0.4.0 验证状态快照

FILE 阶段 2 seek、时长、倍速和循环正在开发，尚未完成验收。

FILE 本地文件源（P1-8 阶段 1）+ 开放词汇首批（A3+B1）+ v0.3.3 制度批次三合一功能版。**三源真机回归**（新 DLL，`.local/tests/v040-regression/`）：RTSP transport 三 codec（H.264/H.265 D3D11VA verified + MJPEG CPU，16 包/慢订阅者重同步/时间基/RA 真实像素全绿）+ ISAPI 抓图全场景（jpegExact/生命周期/推拉互斥/回调屏障）；FILE 源 EOF 全链集成测试通过（真机 FFmpeg，29 包 PULL→EOF→排空 streamEnded→三段式关闭）。Rust 回归 428 项零失败；check-boundary 过闸（含 vocab 批新增 5 条目）。Framing 的 is_avcc 链自洽判定（P1-8 修复）对三源行为等价已由上述回归实证。运行库版本：FFmpeg s5-encode（avcodec-63）。

## v0.3.2 验证状态快照

本版已验运行库版本：OpenVINO 原生 2025.3.0/2026.1.0/2026.2.1；FFmpeg 以 build-record/验证记录为准。

接入方反馈批（2026-11-03，已发布）。本批 P0-1（E1 OpenVINO 原生引擎 2026.x）：
根因为运行库发现只认未文档化的 `AM_SDK_OPENVINO_DIR` 环境变量、未接 ABI 合同的
runtime_dirs 通道——非 2026.x 符号断裂（绑定 28 符号在 2025.3.0/2026.1.0/2026.2.1
三线的 openvino_c.dll 导出表全存在，元素类型枚举/结构布局/变参签名逐项一致；2026 线
仅新增 2 个日志回调符号）。修复后单一绑定覆盖两线，**三线真机实测**（装载+编译+推理+
对拍 yolo26n-pose，matched max_rel 6.468e-4 / 3.150e-4 / 3.375e-4，容差 5e-3）+
回退矩阵三档 + runtime_dirs 接线用例（不设环境变量）全过；失败详情经 amv_get_last_error
携带检测版本与期望线。运行库存放：`.local/deps/ov2026|ov2025`（wheel 解包，仅本地验证用）。

批 D（2026-11-03）：错误详情架构——动态文本驻留下沉 sdk-support（`diagnostics::intern`
内容去重进程保活 + `Detail::dynamic`），键纪律修订为稳定键与动态详情并存；FFmpeg 版本
不匹配失败详情带具体库名/检测主版本/期望主版本（经驻留下发）。C#/Python 绑定参数对齐
（init 线程参数、intra_threads、confidence、capture deadline、PULL 队列参数、stream 主/子
码流、abi_version/magic 生成常量）。本地验证：三 crate 单测/clippy 绿 + 工作区 check 绿 +
check-boundary 过闸（270 核心源码，指纹链式登记）+ C# 全绑定 csc 语法编译通过 + Python
py_compile/生成器 --check 通过。真机 FFmpeg 版本不匹配注入复现未跑（需伪造主版本 DLL，
登记为待验，不阻塞：构造路径为纯格式化字符串，映射单测已锁定）。

## v0.3.1 验证状态快照

审查缺陷全量修复版（无 ABI 破坏，前缀兼容增强）：issue #2-#8 七项缺陷（尺寸校验防越界、
CUDA 缓冲 RAII、MP4 finish 错误上抛、RTMP 连接预算与可唤醒退避、编码 PTS/DTS 时基贯通、
旧版结构前缀协商、C# 绑定补齐）+ 全仓模式审计同修 10 项 + 扩展审计高危 2 项（攒批三锁环
挂死、DETACH 排空假成功）。GPU 帧句柄族导出在闭环落地前统一 notSupported（安全加固）。
合同语义六条增补见 dual-dll-abi.md 2026-11-01 段。Rust 回归 402 项通过；真机 FFmpeg 套件
全绿且失败清单与改动前基线逐项一致；源码修订按仓规则登记 sdk-source-revisions.json。
审计报告与待修台账：.local/audit/（F7 丢包、F5 GPU 借用窗口等后续项不随本版）。

## v0.3.0 验证状态快照

GPU 零拷贝主线全通（M2a/M2b/M2c/M3：每帧 2 次 GPU 内拷贝/0 CPU 回读，真机检测级对拍）；
五推理引擎（E1 OpenVINO 原生对拍 matched max_rel 3.15e-4+回退矩阵三档）；M5 热切换 8 线程
零失败；S5 编码推流 MP4 可播放验证（RTMP 真机待环境如实登记）；R 系列 7 项闭环；V1 消费方
验证体系（基线门禁+场景库+画像过堂）。Rust 回归 408 项通过。FFmpeg 运行库自本版起为 GPL
构建（libx264，用户 2026-10-29 裁决；x264 许可文本随包分发）。

## v0.2.1 验证状态快照

v0.2.1 为兼容优化版（无 ABI 破坏）：R1 帧预算 96→128MiB、R2a/R2b Digest 缓存与
订阅节拍修复、R6 JPEG 直解 RGBA（720p 下游判据达标 GAP 0.79ms，1080p 复测进行
中）、M2c GPU 搬运审计计数。Rust 回归 387 项通过；R7（MJPEG 流源）与 GPU 零拷贝
主线属未发布扩展，不随本版。R6-1080p 保留 1.71ms 已知差距（2026-10-29 裁决：
纯 Rust zune-jpeg 内核取向，不引入 C libjpeg-turbo 依赖；720p 判据达标 GAP 0.79ms）。构建指纹见包内 build-record.json 与 SHA256SUMS.txt。

## v0.2.0 验证状态快照

| 面 | 状态 | 依据 |
| --- | --- | --- |
| Rust 回归 | 384 项通过 / 20 项环境门槛忽略 | workspace 全量（fmt/clippy 零告警） |
| ABI 与生成物 | 冻结 11 工件；C 头/Rust/Python/C# 生成链零漂移 | generate-abi/-rust-abi/-python-abi --check |
| 来源完整性 | 239 核心文件指纹核查通过 | check-boundary |
| 包级验证 | 四语言示例（C/C++17/C#/Python）+ 攒批六场景在干净包端到端通过 | [打包复验](verification/sdk-r5-clean-bundle-20261028.md) |
| 硬件解码 | H.264/H.265 360p～4K（含 Main10）D3D11VA 实测全过；断流恢复/在途关闭矩阵通过 | [矩阵](verification/sdk-r2-h24-matrix-20261027.md)、[故障矩阵](verification/sdk-r2-h23-fault-matrix-20261027.md) |
| 资源对照 | 单/双/四路 MET-2 对照：CPU RGBA 回读合同下硬解不省 CPU（如实负结论，1/2/4 路一致） | [单路](verification/sdk-r2-current-s1-20261027.md)、[双路](verification/sdk-r2-h24-dual-20261027.md)、[四路](verification/sdk-r2-h24-quad-20261028.md) |
| 自适应攒批 | 合成单测 + 真实 ORT 六场景通过（两项调度死锁已修复）；小模型无显著吞吐差异（如实保留） | [实测](verification/sdk-r5-batching-live-20261028.md)、[对照](verification/sdk-r5-scheduler-compare-20261028.md) |
| 模型档案 | Pose 真实图对拍通过；Detect/Classify/Segment/OBB 无本地权重未验 | [档案收口](verification/sdk-r4-ownership-closeout-20261027.md) |
| 推理后端 | CPU 全链验证；CUDA/OpenVINO 分层诊断齐备但无 EP 实测 | [分层收口](verification/sdk-h5-layered-closeout-20261027.md) |

## 未验边界（不阻塞使用，选用前自查）

- 四类模型真实权重端到端；CUDA/OpenVINO 执行后端；现场相机码流
- 多路（>4）解码、跨进程崩溃恢复、固定时长长跑（2026-10-27 用户裁决移出强制门槛）
- GPU 原生输出（非 CPU RGBA 回读合同）下的硬解收益

## 历史候选与制品

- 公开制品：v0.1.0 / v0.2.0 GitHub Release（校验以 Release 附带 SHA256SUMS 为准）
- 本地开发候选：`.local/releases/candidates/`（含 r4clean/r5clean 过程候选，非公开下载依据）

## 历史验证流水归档说明

2026-10-26～28 优化期间的逐批验证播报已并入上方快照与 [CHANGELOG](../CHANGELOG.md)；原始过程记录保留于 [verification 目录](verification/)（工作透明，不作为发布验收替代）。R1～R5 OpenSpec 工作流全部收口，入口见 [OpenSpec](../openspec/README.md)。
