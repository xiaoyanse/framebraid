# Release checklist / 发布前清单

[Documentation / 文档入口](README.md) · [Current local status / 当前本地状态](RELEASE_STATUS.md)

**v0.1.0 publication authorized by the owner on 2026-10-26; v0.2.0 authorized on 2026-10-28; v0.2.1 on 2026-10-29.**

**锚点双层哈希（annotated tag，下游对接必读）**：发布回执须同时报 **tag 对象哈希**（ls-remote 直接可见）与**底层 commit**（tag 解引用所得）。按 tag 取某一版源码（源码包或 git 引用）时两种写法语义等价：`tag = "v0.2.1"` 或 `rev = 底层 commit 全哈希`（需要不可变引用时用——tag 是可移动引用，与锁定语义冲突）。示例 v0.2.1：tag 对象 `4cfb2afd`，底层 commit `656c8ac8`。 Each authorization covers only the identified build and scoped validation, not future versions or platforms.

**负责人已于 2026-10-26 授权发布 v0.1.0、2026-10-28 授权发布 v0.2.0。**每版授权仅覆盖具名构建与限定验证；未来版本须重新核对。

## 消费方画像 / Consumer profile（发版前必答）

发布候选确认前逐条作答，答案进发布说明；画像变化须复核基线/场景档位（豁免类别 profile-change）。

1. **多路形态**：几路并发接入？各自目标频率？
2. **主链路协议**：ISAPI 抓图 / RTSP H.264+H.265 / MJPEG 流，主消费路径是哪条？
3. **分辨率档**：实际接入档位（含最大档，4K 档须过预算边界场景）？
4. **认证方式**：HTTP Digest / 明文凭据 / 无认证？

v0.2.1 实例：1-4 路并发；ISAPI HTTP 抓图 + RTSP H.264/H.265 + MJPEG 流；720p-2160p（4K 档预算边界已验证）；HTTP Digest（合成凭据本地验证）。

## 发版门主路径 / Release gate main path（2026-12-28 起）

- [ ] **主路径＝发版候选工作流** `.github/workflows/release-candidate.yml`（仅手动触发）：输入三项——候选提交（ref）、版本号（version）、上一正式版版本号（previous-version，用于旧绑定实开门）；流程四段＝三平台构建 → 打包 14 件附件并逐件核哈希（「发布件＝受验件」由哈希等式保证）→ 三平台逐门检查（含两道计时门按托管检查机参考记录 `scripts/sdk/baselines/ci-recorded*.json` 判定）→ 汇总总结论。门命令单源＝`scripts/sdk/release-gates/gates-list.sh`，本清单不复制清单。
- [ ] **人工动作五步**：①定版本与候选提交并触发工作流；②确认全部作业与汇总为绿并读逐门表；③下载 14 件附件、本地再核一次校验清单；④打标签、建发布页、上传附件（由产品负责人决定）；⑤通知下游。触发前先把上一正式版源码包的 sha256 登记进发版候选工作流的登记表：从发布页下载该源码包、重算并核对 sha256 后再写入登记表。
- [ ] **触发方式**：Actions 页面手动运行，或 `gh workflow run release-candidate.yml --ref main -f ref=<候选提交完整 40 位提交号> -f version=X.Y.Z -f previous-version=<上一正式版版本号>`；候选提交用完整 40 位提交号。
- [ ] **去哪里读结果**：各门作业的逐门表在作业摘要里，日志与表随产物上传；汇总作业给出三平台逐门总表、14 件核对总表与总体结论。
- [ ] **预期结果的样子**：全部作业与汇总为绿；逐门数 Windows x64 通过 38、跳过 1（真硬解门）、失败 0，Linux x64 与 Linux ARM64 各通过 39、跳过 0、失败 0；逐门表里计时门两行的备注列是计时前后的检查机负载。
- [ ] **未覆盖项（如实记录）**：真硬解门（24a 设备段）留在设备渠道按需跑、每次先取得设备使用授权；硬件按实际设备与已声明范围记录实测／未测，不要求穷尽；linux-x64 计时容差偏宽（79%／84%），只拦粗粒度回退；开发机本地发版门（`recorded*.json` 系）保持不变，作备用路径（见下节）。

## 发版补充检查（Windows 托管检查机，必做）

原「主路径未覆盖、发版前仍须完成的检查」由发版补充检查工作流
`.github/workflows/release-supplement-gates.yml` 在 Windows 托管检查机上执行，
不再要求在开发机完成（2026-12-29 定）：

- [ ] **发版补充检查工作流**：发版候选运行全绿后手动触发，输入候选运行号（`candidate_run`）与受验提交（`ref`，完整 40 位）；单作业在 Windows 托管检查机上下载候选发布件并逐件核 14 件哈希、解出发布 DLL、取钉值解码档与 ORT CPU 运行库、现场生成推理侧合成夹具，然后逐项执行下述检查并出逐项表（名字｜退出码｜耗时｜判定｜负载）。**全部检查项为绿（或如实登记为「环境无法证明」——不计通过、不判红，见下）才算发版门通过**，与主路径口径一致：逐项表在作业摘要里，日志与表随产物上传（工件 `release-supplement-gates-windows-x64`），除如实登记为「环境无法证明」的项外，任一项非 0 即作业红；真硬件解码段留设备渠道，按实际设备与已声明范围登记实测／未测，不要求穷尽。
- [ ] **节拍精度与多路线性度**（工作流 `s1-baseline-cadence`／`s2-baseline-lanes` 项，`baseline_capture_cadence.py`、`baseline_lanes.py` 对发布 DLL，带 `--baseline recorded.json`）：判据为相对量（节拍偏差百分比、多路吞吐比率），托管检查机与开发机同口径判定。
- [ ] **4K 预算边界**（工作流 `s3-scenario-budget-4k` 项，`scenario_budget_4k.py` 对发布 DLL）：判据为帧预算字节数与超限干净拒绝，与机器无关。
- [ ] **真实运行库测试**（工作流 `s4-build` 编译预热＋四组，`s4g1a`／`s4g1b`／`s4g2`／`s4g3`）：`s4-build` 为测试二进制的编译预热（冷编译不计入各测试组时限）；其后为钉值 ORT CPU 运行库上、不改测试源码即可在公共检查机运行的被忽略 Rust 测试 CPU 子集，按已验证的分组与进程隔离执行——空窗停转两道 Windows 计时门各自独立进程且模型用仓内提交的真实姿态模型（小输出 RAW），五类冻结模型样本与驱动盘点一组，三件配对基准一组（同机两臂自比、无绝对毫秒断言）。`s4g1a`（逐轮空窗＋阳性对照门）在托管检查机上可能判「环境无法证明」：默认会话的空窗 CPU 在该共享环境低于阳性对照下限，此结果不计通过、不判红，逐项表与作业摘要如实列出（含逐轮读数）；「启用停转后空窗 CPU 低于预算」由 `s4g1b`（回退到 CPU 的会话，必须为绿）验证；默认会话明显自旋环境下的完整证明留设备或开发渠道，见议题 #129 的验证记录。未上检查机的用例去处：需要 NVIDIA／Intel 真件或 Jetson 设备的留设备渠道按需跑；夹具不在仓内、检查机无法现场生成的（AI 照片两件）与测试源写死开发机路径无法环境变量覆盖的（实时词表全链路一件）、依赖核数预算的（换模槽位两件），另行登记并按实际设备记录实测／未测，不冒充实测。
- [ ] **改动工具合规性自查**（2026-11-15 协调线令，sed 二次违纪后机制化）：版本 bump/文档改动/diff 产出前核验——全部代码与配置文件改动仅经 Edit/Write 工具（数据文件生成脚本除外且须显式说明）；发现脚本改码立即停止并按登记处置（第三次违纪=无条件撤销重做）。人工自查项，不属上述工作流范围。
- [ ] **随版运行库档包的二进制与构建记录不得含构建主机账号路径**（2026-12-08 新增）：随版 FFmpeg 档包用 `--install-prefix` 中性安装前缀构建，并对二进制与构建记录抽查字符串确认无构建主机路径。发版候选工作流的打包段与发版补充检查工作流均不检查此项；随版运行库档包取自已核过的发布归档（哈希钉值、逐字节一致）时沿用其核验结论，重新构建档包时本项须在本地完成。
- [ ] **运行结果（数字）进当版验证记录**，输入档位与消费方画像对齐：数字取发版补充检查工作流的逐项表与证据工件登记，人工步骤。
- [ ] 绑定参数覆盖（`check-bindings.mjs --check`）：已由日常集成检查在每个请求上执行、合并前已通过（`.github/workflows/ci.yml` 的 generator-consistency 作业）。
- [ ] 文档符号覆盖（`check-doc-coverage.mjs --check`）：已由日常集成检查在每个请求上执行、合并前已通过（`.github/workflows/ci.yml` 的 generator-consistency 作业）。
- [ ] 零值语义覆盖（`check-zero-semantics.mjs --check`）：已由日常集成检查在每个请求上执行、合并前已通过（`.github/workflows/ci.yml` 的 generator-consistency 作业）。
- [ ] ABI 冻结基线（`freeze-abi.mjs --check`；漂移＝发布阻断，须先按授权变更重算基线并登记原因；2026-11-07 补——v0.6.0 发版漏检教训）：已由日常集成检查在每个请求上执行、合并前已通过（`.github/workflows/ci.yml` 的 generator-consistency 作业）。
- [ ] 旧版 Python 绑定实调：已由两路覆盖——主路径 `zz-previous-binding-positive-open` 门（上一正式版绑定对候选库正向实开）＋日常集成检查 python-tier1 旧绑定段（v0.6.5 跨主版本拒载语义）。
- [ ] 发布包与源码包不得包含测试夹具模型目录 `sdk/third-party/test-models/`（2026-12-27 新增）：三个打包脚本（`package-windows-delivery.py`、`package-unix-delivery.py`、`prepare-public-bundle.py`）默认硬排除该目录并带产出后护栏；发布前用 `verify-release-assets.py` 回验，它逐包扫描条目，含该目录即判失败——回验通过即满足本项。发版候选工作流的打包段已含排除断言与预上传回验。
- [ ] 场景门与解码基线的其余条目已由主路径覆盖：节拍＝62 门、坏源可观测＝63 门、MJPEG 流＝64 门、绑定装载＝21 门、解码基线＝65 门（按 ci-recorded 判定）。

## 漂移阻断口径

- 主路径：计时门（62／65）判红即发版门红，不设例外分支、不自动重跑；只有门作业自带的负载记录显示机器不安静才允许作废重跑一次，仍红则停下，不放宽判据、不改参考记录。65 门在 CI 参考记录路径用配对判定：SDK 臂与 OpenCV 对照臂同比例偏慢记环境差异（`env-slower`）不判红，SDK 相对变慢仍判红；判红即发版门红的口径不变。
- 备用路径：基线 FAIL＝发布阻断；豁免仅限验证制度三类并按登记格式执行（见 VERIFICATION_DOCTRINE.md）。

## 备用路径（开发机，recorded 系）/ Baseline & scenario gate（fallback on dev machine）

本节所列检查中，节拍精度、多路线性度与 4K 预算边界已由发版补充检查工作流在 Windows 托管检查机上执行（见「发版补充检查」节），不再要求在开发机完成；解码基线与场景门其余条目已由主路径覆盖。以下命令仅作托管检查机不可用时的应急备用口径（`recorded*.json` 系），与主路径互不覆盖，主路径可用时以主路径为准。

- 基线三件（`scripts/sdk/baselines/`，仅备用）：`baseline_decode.py`（解码配对）、`baseline_capture_cadence.py`（节拍精度）、`baseline_lanes.py`（多路线性度）带 `--baseline recorded.json` 全过
- 场景五件（`scripts/sdk/scenarios/`，仅备用）：`scenario_budget_4k.py`、`scenario_cadence.py`、`scenario_mjpeg_stream.py`、`scenario_fault_observability.py`、`scenario_binding_load.py` 全过
- 命令样例：`python scripts/sdk/baselines/baseline_decode.py --dll-dir <release> --runtime-dir <ffmpeg bin> --baseline scripts/sdk/baselines/recorded.json`。运行环境（2026-12-02 立）：`baseline_decode.py`、`scenario_budget_4k.py`、`scenario_mjpeg_stream.py` 依赖 OpenCV 与 numpy，系统 Python 没有时在仓内 `.local/envs/` 下用 uv 建隔离环境（`opencv-python-headless`＋`numpy`）运行，不进项目依赖、不入库。
- 旧版 Python 绑定实调：主路径 `zz-previous-binding-positive-open` 门已覆盖（见「发版门主路径」节）；备用命令为 `python -B scripts/sdk/test-previous-binding.py --dll-dir <候选双 DLL 目录> --runtime-dir <ORT 目录> --model <生成的 image-dynamic.onnx>`。模型用 `scripts/sdk/generate-batch-samples.py` 生成。脚本从本地 Git 标签读取旧绑定，默认 v0.6.5，可用 `--baseline` 指定历史基线。

## Completed locally / 本地已完成

- [x] One FrameBraid repository containing Media SDK and Vision SDK; no host business dependency.
- [x] GitHub account `xiaoyanse` verified; attribution excludes private login email.
- [x] Apache-2.0 originals, upstream notices, bilingual guides, support limits, contribution/security guidance and issue/PR templates.
- [x] Extraction provenance retained; original decoupling commit is in host main ancestry.
- [x] Current reachable history screened for credentials/private details; synthetic credential fixtures reviewed.
- [x] Windows x64 Release built from recorded FrameBraid source with toolchain/features/input fingerprints.
- [x] Packaged DLLs verified through 11 groups, including C/C++/C#/Python, missing dependencies, resource rejection, reload and shared-frame ownership.
- [x] Final artifacts inventoried and hashed; relative links checked; isolated source archive build checked.
- [x] Exact `minimal-20261026` runtimes paired with FFmpeg source/build archives, toolchain notices and ORT LICENSE/ThirdPartyNotices.
- [x] Cargo.lock-based Windows dependency inventory and original notices collected; conservative build-dependency superset identified.
- [x] Matching FFmpeg recipe archive physically included in Windows candidate, also available as a separate release asset.
- [x] Public candidate excludes environment files, customer data, private logs and weights; internal evidence stored separately.

详见当前状态：Release 单测 177 通过，11 组 DLL 验证通过。未复跑五类真实权重的
端到端测试；不冒充 GPU、硬解、跨平台、现场或长跑验收。旧 BtbN 档案仍不用于分发。

- [x] Process document scope confirmed and superseded records archived; generator/ABI/license/provenance inputs preserved.

## Publication actions / 发布动作（推送获批后按序执行，缺一即发布不完整）

- [ ] **署名身份核对（2026-12-02 立）**：定版提交与附注标签只在仓级 `user.email` 为 GitHub 匿名地址（域名 `users.noreply.github.com`）的配置下创建——临时检出或工作树若未带仓级配置，会沿用全局配置的真实邮箱并随提交者、打标签者字段公开。提交与打标签前各核一次：`git config user.email`、`git log -1 --format='%ae %ce'`；标签打出后核 `git cat-file -p <tag> | grep ^tagger`。
- [ ] **Git 层**：annotated tag（`git tag -a vX.Y.Z -m ...`）+ `git push origin main --tags`——按当次授权，推送通常由用户亲手执行
- [ ] **GitHub Release 页**（git push 只同步标签对象，不建发布条目，必须单独创建）：`gh release create vX.Y.Z --title ... --notes-file ...`，正文必须含**双哈希锚点**（tag 对象 + 底层 commit，见本页锚点段）与升级须知
- [ ] **资产上传**：按下方固定清单上传全部 Release 附件，上传后 `gh release view` 核对文件名与字节数
- [ ] **回执**：向决策通道报 tag/commit 双哈希 + Release URL；`docs/RELEASE_STATUS.md` 首行版本与链接同步
- [ ] **下游联动通知**：向固定引用方（vl-SDK）发送 tag 双哈希锚点通知（按供应链冻结纪律对称约定）

> 教训登记（2026-11-02，v0.3.1）：推送完成后 Release 页未建即回执"发布完成"，缺口由用户问询发现——根因是本清单此前无此段，发布动作靠会话临场发挥。

### Artifact set / 附件形态固定清单（每版逐项勾选）

Linux x86_64 开发者预览版按当版声明的范围核验。附件为 SDK、LGPL FFmpeg 明文软解、ONNX Runtime CPU、对应 SDK 源码和 FFmpeg 对应源码；GitHub 以预发布方式登记。现有 Windows 正式版继续使用下方固定清单。Linux 预览包通过 `package-unix-delivery.py --public-preview` 明确生成，版本和目标受校验。对实际归档执行完整性、原生装载、明文读取、CPU 推理及关闭验收，并在发布页逐项列出范围和实测条件。

v0.3.2 起最低形态：

- [ ] `am_camera.dll` + `am_vision.dll`（裸 DLL，直取即用）
- [ ] `FrameBraid-SDK-windows-x64-<ver>.zip`：`sdk/` 目录包含双 DLL、`include/`、`bindings/`、`INTEGRATION.md`、`RELEASE-NOTES.md`、`SHA256SUMS.txt`、`build-record.json` 和 `LICENSE`。
- [ ] `FrameBraid-SDK-source-<ver>.zip`（git archive 全仓源码）
- [ ] `SHA256SUMS.txt`（裸 DLL 哈希）
- [ ] 正式版在发布目录外保存逐件 SHA-256 清单（包含上述双库清单自身）。草稿与正式版各下载到独立空目录，执行 `python -B scripts/sdk/verify-release-assets.py --formal-version X.Y.Z --release-dir <原件目录> --download-dir <回下载目录> --manifest <完整清单>`。正式范围目前为 Windows 六件和 Linux 两架构各四件。预览、本地候选不使用本模式。目录比对不替代包内校验与实测。
- [ ] `build-record.json`（独立附件，与 zip 内同源）

附件形态不得低于上一正式版；缺项须当版登记原因，不得静默缩水。zip 打包前必须过排除检查（下节），上传前必须核对附件字节大小与本地一致。

新平台附件清单（2026-12-03 定，随之后获准的正式版本启用；v0.8.7 不适用。2026-12-08 决策：自 v0.9.0 起对 Linux x86_64 与 Linux ARM64 正式启用；安卓件 v0.9.0 不适用——本版安卓不随版发布，发布说明如实写）：

已落地事实：自 v0.9.0（2026-12-08 发布）起 Linux 两平台各四件随版（SDK 归档、FFmpeg 解码档、FFmpeg 编码档、ONNX Runtime CPU 档各一件），安卓不随版。

- [ ] Linux x86_64 与 Linux ARM64 各一件 `FrameBraid-SDK-<linux-x64|linux-arm64>-<ver>.tar.gz`：`tar.gz` 保留可执行位与符号链接；`sdk/` 目录内容与 Windows 包同构——`libam_camera.so`、`libam_vision.so`、`include/`、`bindings/`、`INTEGRATION.md`、`RELEASE-NOTES.md`、`SHA256SUMS.txt`、`build-record.json`、`LICENSE`。
- [ ] 安卓 ARM64 一件 `FrameBraid-SDK-android-arm64-<ver>.zip`：`jniLibs/arm64-v8a/` 下两个 `.so`（安卓原生库的标准消费路径），其余与 Linux 包同构。
- [ ] 运行库另发档包、不进 SDK 包（与 Windows 口径一致）：每平台每档一件，档包内必须带该档的许可文本与运行库构建记录。
- [ ] `build-record.json` 按平台记录目标三元组与工具链（安卓含 NDK 版本），校验按平台取库名。
- [ ] 新平台不再附裸二进制与顶层 `SHA256SUMS.txt`：`tar.gz` 内的校验和承担同一职责，发布页附件数因此少于 Windows 的六件，登记时写明原因。

本地候选使用 `node scripts/sdk/package-delivery.mjs --platform <目标> --version <版本> --output <仓内绝对目录>`。SDK 包提供 `--dll-dir` 和 `--build-record`，须在对应的干净源码提交运行。FFmpeg 档包提供 `--ffmpeg-record` 和 `--ffmpeg-dir` 或 `--ffmpeg-archive`，ORT CPU 档包提供 `--ort-archive`。可独立生成每个档包。用 `python -B scripts/sdk/package-unix-delivery.py --verify <归档>` 复核归档成员、校验值、库架构与构建记录，证据仍按实际目标登记。候选清单标记为未批准发行。

Linux 两平台的正式候选归档有显式出口：`python -B scripts/sdk/package-unix-delivery.py --formal-release --platform <linux-x64|linux-arm64> --version <x.y.z> --output <仓内绝对目录>` 加对应档包输入——只接受 `x.y.z` 形态版本、拒绝 preview 版本，覆盖 SDK、解码档、编码档与 ORT CPU 四类；归档内 manifest 标记 `release-candidate` 且 `releaseEligible=false`（候选、未获发布批准语义）——出口存在不等于发布授权，最终随版本发布的归档在候选批从定版提交生成。

Linux 交叉编译使用 `build-local-release.py --platform <Linux 目标> --target-libc <该交叉工具链 sysroot 的 libc.so.6> --record <记录路径>`。构建记录读取目标库的 glibc 版本和 SHA-256。

### Package hygiene / 打包排除检查（发布前必跑）

- 禁入公开包：`__pycache__/`、`*.pyc`、`.exp`/`.lib`（导入库另有交付渠道时）、`.local/`、`.omc/`、IDE/临时文件。
- 必入项核对：`build-record.json` 必须在 windows zip 内且含 `sourceCommit`、`binaries`、`buildInputs`；上传前重算 `BUNDLE-SUMS`。
- 检查示例（无输出即通过此项）：`unzip -l <zip> | grep -Ei 'pycache|\.pyc'`；其余禁入项亦须逐项检查。

> 教训登记（2026-11-03，v0.3.2）：首版 windows zip 混入 3 个 .pyc 且缺 build-record.json，发布前核查发现后清污重打包——本段即该教训的制度化。

## Version consistency & compatibility matrix / 版本一致性与兼容矩阵（定版提交前核对，2026-11-15 统一发布架构纪律层新增）

- [ ] **vl 锚点核对（兼容矩阵联合验证）**：发版前核对 vl-SDK 固定引用方当前 pin（tag 双哈希锚点或 rev）与本版组合验证声明是否仍成立——当前基线 **framebraid v0.7.2 × vl v0.6.3 无已知冲突**（AM-RT 链消费中）。pin 发生变化、或本版改动半径触及 vl 消费面（ABI/绑定/包形态）时，先按联合验证跑对方消费冒烟再定版；组合验证声明随下游通知附件发布并回填本项。固定引用方只读核对事实（2026-12-08 登记）：判断 SDK 仓 contract-lock.json 记 framebraid_revision `9ecd93307fc46947cf1aa70be165077e1cd1f072`（vendor 目录副本）；AM-RT 仓自 2026-12-02 起用仓内副本、基准 v0.8.5。上列基线「framebraid v0.7.2 × vl v0.6.3」与下游仓实际 pin 不一致，待与下游核对后更正。
- [ ] **版本四点一致校验**：**crate 版本（workspace Cargo.toml）= 发布版本（CHANGELOG 定版段）= tag 版本 = build-record 版本**，定版提交前单点核对；任一点不一致即中止定版并先对齐，不得带差异发版（统一发版管线单 rev 驱动的前提检查）。**DLL 文件属性回读**：两个 DLL 的文件版本/产品版本与包版本同源（包版本补足四段），文件描述、产品名称、版权、原始文件名齐全——`python -X utf8 scripts/sdk/test-version-info.py --dll-dir <release 输出目录> --work-dir <仓内 .local/tests 下的新子目录>` 全绿（含文件属性一项）。`--dll-dir` 用构建输出目录（`…/release`，2026-12-02 立）：版本门核对 DLL 所在目录名与内嵌的构建 profile 一致，指到发布目录 `.local/release/<版本>` 会因目录名不符失败。

## Publication authorization and scope / 发布授权与范围

- [x] FrameBraid is the public SDK maintenance source; host version-pinning migration is separate work.
- [x] Owner authorized public source/assets and matching Windows runtime materials.
- [x] Selected a clean initial public snapshot and v0.1.0 developer preview; release manifests bind the exact artifacts.
- [x] GitHub private vulnerability reporting enabled and verified.
- [x] Explicit authorization covers repository creation, push, tag and this release; future releases require new authorization.

源码与匹配运行库已获本次分发授权，安全反馈入口已配置。发布前核制品、指纹与源码对应，
不以历史测试扩大当前验收；未来版本按改动半径复验。

## Intended first delivery / 拟首发内容

Source snapshot, C headers, C#/Python bindings, C/C++/C#/Python examples, bilingual
guides and a separate Windows x64 Release package with matching dependency materials.
No weights, Java wrapper, mobile binaries or universal accelerator promise.

首次交付源码、接口/封装/示例、双语指南及单独 Windows x64 Release 包；不包含模型权重，
不承诺 Java、移动端或通用加速适配。版本为 v0.1.0 开发者预览版，日期 2026-10-26。
