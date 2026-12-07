# FrameBraid 后续优化路线图

> Work tracking follows the [project workflow](../.github/project-workflow.md). New work is recorded as issues. Existing entries keep their original references until each has been reconciled and linked to its issue. Once linked, follow the issue and Project status for updates.
>
> 本页保留技术方向、阶段决策及历史记录。新事项按[项目开发管理规范](../.github/project-workflow.md)登记。旧事项逐条核对并链接 Issue 后，以 Issue 和 Project 跟进，保留原编号及证据。未核对的条目继续从原位置查找。

The active cross-platform delivery items below are linked to their tracking issues. / 跨平台交付已对账的条目如下。详细验收仍在 OpenSpec。

| Existing item / 原条目 | Issue |
| --- | --- |
| 跨平台交付 §2，运行库获取脚本的传输加密部分 | [#12](https://github.com/xiaoyanse/framebraid/issues/12)（2026-12-07 产品方向调整：相机加密接入整体移除，传输加密部分移出范围，#12 作废） |
| 跨平台交付 §4，打包和相应交付文档 | [#11](https://github.com/xiaoyanse/framebraid/issues/11) |

GPU ROI 生产接入及本机对拍已完成，见 [OpenSpec](../openspec/changes/sdk-gpu-roi-cascade/tasks.md)。后续验证覆盖冷启动显存峰值、多组独立会话及现场视频负载。

- OpenVINO EP acceptance: blocked on Intel publishing a compatible provider/runtime wheel pair (symbol-level root cause: docs/verification/sdk-gpu-m1-openvino-blocker-20261028.md). DirectML enum extension is the evaluated fallback for Intel Arc GPUs.

## 下一轮方向 v0.3+（2026-10-28 负责人确认）

已批准立即实施：
- **离线录像文件分析**：MP4 文件源 + seek → 解码 → 推理（录像 AI 复盘）；FILE 源 seek/倍速/循环已随 v0.5.0 交付（真机 seek 集成全绿）。
- **帧抓图编码输出**：解码帧/推理关联帧导出 JPEG/PNG（与后续流编码输出共享编码器）——已随 v0.6.0 交付（`amc_frame_encode`）

登记待实现（防遗忘，按需启动）：GPU 全程显存管线（2026-11-16 收窄口径：**NVIDIA 主线已交付**——v0.3.0 GPU 帧直传 §3.3a（AM_IMG_GPU_FRAME+CUDA kernel 预处理+IOBinding，15 门绿）与 v0.7.1 NV12 级联共用同一底座；**Intel 侧直传已随 sdk-intel-direct 实现并随 v0.8.3 发布（ABI 1.8 OV remote 链，2026-11-19 批 I-C 真机长窗+回退矩阵+量化收口——见下方进度条目）**；剩余未交付=A 线三靶点之外的多路定批优化）、Intel 核显 GPU 设备支持（~~OpenVINO 插件运行库已就绪，SDK 两处硬编码 CPU 设备待合同化放开——研究 R0.1 发现，无下游拉动暂缓~~；2026-11-15 更新：核显支持经 DML 路径随 sdk-v08 设备定向选择器落地（在途 v0.8.0，见下方进度条目）——DML 推理定向+D3D11VA 硬解定向已端到端验证；同日 sdk-ovgpu：OV native GPU 定向亦贯通（ort-ov-124-final 运行库 2025.0.0+元素序数线适配，核显定向编译推理+不可达回退双验，见 RELEASE_STATUS 当前源码验证节）、~~运行期模型热切换~~（已随 M5 `amv_model_swap` 交付，v0.3.0）、编码推流输出（RTMP/MP4）、Linux 移植（2026-12-02 起按跨平台交付推进中，见第 6 节 E3 与 `openspec/changes/sdk-cross-platform-delivery`）、包管理器分发（PyPI/NuGet）、多模型流水线、ARM64 Windows、GB28181 客户端、ONVIF 发现+取流（低优先）。

2026-11-05 进度：ROI 区域裁剪推理（C1 级联，合同 §4.1，消费方确认冻结）、跨帧目标跟踪（§4.1b，SORT 级轻量关联，消费方确认）、单帧 JPEG/PNG 导出（§2.11）均已随 **v0.6.0 发布**（C ABI 1.3）。

2026-11-07 进度（攒批/池化线）：图像项自适应攒批（批 C）落地——图像项（含 GPU 帧直传）与张量项同等参与攒批、GPU 帧预处理移至接受段（§3.3a 落地）、GPU 物理批设备侧组装、动态轴模型 run_batch 回归修复（R5 张量攒批自 10-29 损坏复原）；真机门（批合同/FFI 攒批×2/GPU 组装/vocab×2/m2b-repro）全绿，全量闸门过（workspace 499 绿/clippy 零告警/boundary 284）。池化 8 路对照实验完成（`POC/core-performance/briel-c-pooled.md`）：**负结论**——池化+攒批 AUTO 31.9fps vs 独立会话裸跑 109.6fps（同机况 3.4x 落后），但尾延迟显著更平滑（P99 114ms vs 348ms）。~~登记待办：①档案注册表演进…②预处理逐项入账口径重估~~（①已随 v0.6.2 批 D 完成、②前半已随批 E 完成——见 2026-11-12 条目）；②后半多物理批并行维持 PM 决策级待办（见 11-12 立项评估登记）；Intel 核显与 A 线多路定批维持原登记。

2026-11-12 进度（攒批研究收口+v0.6.3）：批 F~I 研究链收口——单 session 并发 Run 出局（CUDA 内存损坏）、多 session 曲线 4 见顶、N 抖动交替惩罚确证（直连 2.3x）；批 I 定性 **N 抖动在 SDK 攒批路径可配置消解**（max_wait_ms 取凑满时间尺度；非整除路数陷阱=真实产品风险，配置指导覆盖，形状粘性合同扩展证伪不需要），落点 INTEGRATION 吞吐优先配置指导随 **v0.6.3 发布**（纯文档版+门禁债清偿：0.6.0 结构体零值语义标注 20 处+doc-coverage 补账+freeze 基线单文件归因重算）；131 复测锚点（621.14 驱动，616.56 事故链后）=8 路 w40 定形 57.9 items/s（零截止）/6 路陷阱 34.8（交替同构，幅度驱动敏感）。**登记待办（PM 决策级，立项评估已批）**：多 session 架构（单 session 单 CUDA 流串行吃掉合批收益，8 路@25fps 唯一可达路径；2 session×N4=177 items/s≈7.1 路当量已实测；代价=架构改动+每 session ≈1.1GB host/1GB GPU）——评估重点=资源账与 8 路可达性论证，结论报决策。

2026-11-13 进度（多 Model 编排 API 化，sdk-p1）：推理池编排 API（ABI 1.4 兼容新增 65540：`amv_pool_create`/`amv_pool_lane_model`/`amv_pool_close`+`am_pool_desc_t`；B 案提交路径零新增）——P1.1 合同冻结（§3.5a/§3.4a，错误码零新增）、P1.2 生成链同步（freeze 基线升 r11）、P1.3 池实现（含 batching.rs TOCTOU 既有竞态附带修复）、P1.4 关键路径单测 11、P1.5 编排 e2e 两门（GPU 直传 8 路双分片全流程+CPU 像素批 2 臂，15 门同进程串行全绿）完成；通道前置长稳收数完成（~8h 窗口内存零爬升+GPU 事件日志零异常，P1.0 报告 `.local/evidence/sdk-p1-20261113/p0-soak-collection.md`）；P1.6 API 形态长稳按组合论证收口（受控复跑进程级采样：池进程稳态 Priv 净增 <8MB/11min≪500MB 判据线+通道 8h 长稳背书；凌晨 8.6GB 系统级内存事件归因复合外部负载、复跑窗口进程级抓证当场复现，归因报告 `.local/evidence/sdk-p1-20261113/p16-attribution-report.md`；完整 4h 长窗定量列为可选补强）；验证记录汇总 `.local/evidence/sdk-p1-20261113/verification.md`。上表运行期模型热切换条目已划线（已随 M5 交付）。

2026-11-15 进度（v0.7.2 已发+设备定向在途，串行链与联合发布架构并行）：**v0.7.2 质量收尾批已发布**（C ABI 不变 1.5：池退出 detach 挂死根治+严格对拍失败模式 0xC0000409 消除+多会话冷启动补验+相机门 harness 债清偿 20 门全绿）。对照决策人既批串行链 **v0.7.2 → v0.8 Intel 核显 → v0.8.x RTMP**，第二环设备定向选择器（sdk-v08，在途 v0.8.0）——**V8.0～V8.5 完成**：V8.0 侦察（DXGI/CUDA 枚举序跨重启漂移实证+定向键选型=适配器描述子串+实例序号，默认策略维持现状零变化）→V8.1 合同冻结（§3.5b+types `am_device_selector_t`，`am_backend_selection_t.device`/`am_decoder_config_t.device` 双挂载+能力位 bit12，ABI 1.6 兼容新增 65542，错误码零新增）→V8.2/V8.3 生成链与实现（freeze 基线升 r13+39 条指纹链式登记；vision device.rs+camera selection.rs 双侧贯通；顺带三债修复——DML 会话选择报告 device 真值/DML deps 系统 DirectML 回退/后端共存矩阵补 backend=4 行）→V8.4 关键路径单测 15→V8.5 纯核显端到端（vision 17 门两批两进程+camera 21 门双侧新真机门；Intel Arc 140T 上 4 路 D3D11VA 硬解与 4 路 DML 推理并发表跑 10 分钟稳定；DML/CUDA 同进程互斥 rc1026 双入口实证进 INTEGRATION；三后端同模型分列=定向零回退代价、合成模型口径警示随证据登记——验证记录 `.local/evidence/sdk-v08-20261115/v85-igpu-e2e.md`，汇总见[交付状态](RELEASE_STATUS.md) v0.8.0 验证状态快照节）→V8.6 文档链（INTEGRATION 设备定向节+detach 已知问题改历史说明+CHANGELOG Unreleased+README×2+RELEASE_STATUS+本条目）。**V8.7 发版收口待令**：门禁全套+制品+版本 0.7.2→0.8.0+tag+推送+回执。并行两线：统一发布架构纪律层实施启动（framebraid×vl 两仓同规：版本四点一致/双哈希锚点/校验和/兼容矩阵，新增检查项见 RELEASE_CHECKLIST"版本一致性与兼容矩阵"段，ABI 演进迁移说明见 MIGRATION.md）；registry 分发（B 案 token 保护静态托管）预授挂触发条件——第二消费方/跨机 CI 等条件到达后启用，启用时点按仓治理方裁。

2026-11-15 进度（串行链第三环 RTMP，sdk-rtmp-wip 分支在途）：**RTMP 推流真机验证+可观测补强**落地——ABI 1.6→1.7 兼容新增 65543（`amc_stream_get_status` 只读状态快照：连接/重连计数/推送字节/退避档/最近失败；错误码零新增；freeze r13→r14+23 条指纹登记，`am_stream_status_t` 布局基线复用路径手工登记+layout 测试交叉验证）；**首次真机 RTMP 服务端回环门全绿**（MediaMTX v1.21.3 rtmp-gate.yml@11935：ffprobe h264/flv+ffmpeg 2s 接收窗口+杀服务端断线重连臂+重启续推，门进 run-camera-gates.ps1 批 RTMP；关闭 S5 期"RTMP 对端未验"欠账）；顺带修复门暴露的两处既有重连缺陷（预算耗尽不累计重连计数；单段中断线上暴露的连接失败被归一 Timeout 致重试单发终止）。上表"编码推流输出（RTMP/MP4）"登记项：MP4 已随 v0.3.0 交付、RTMP 推流导出自 v0.3.0 在+真机对端验证本轮闭环，**sink 化（一次编码多端分发）与 rtmps/rtmpt 前缀放开维持 1.8+ 登记不启动**。诚实边界：仅回环验证，跨机/公网对端与小时级长稳未测。汇总见[交付状态](RELEASE_STATUS.md)当前源码验证节。

2026-11-16 进度（第三环 RTMP 边界补验，sdk-rtmp-multi-wip 分支在途）：**多路并发 RTMP 推流验证**落地（纯验证+测试扩展，ABI/API 零变化；清偿上条"多路并发未测"边界）——新 ignore 门 `rtmp_multi_lane_gate_pushes_concurrent_streams`（run-camera-gates.ps1 批 RTMP）：单 ctx N 路并发会话推同一 MediaMTX 实例不同路径 `live/lane{N}`，每路互不相同编码尺寸为串流断言载体（串流必致 ffprobe 宽高失配+单视频流断言），逐路收流校验+逐路状态导出（CONNECTED/字节独立累计/零重连）+逐路三段式关闭；4 路两轮全绿、单路门零回归（42.71s=基线）；边界探测 6/8 路全绿且 MediaMTX 日志实证 8 路独立发布——**8 路到顶为门尺寸表容量而非系统上限**（MediaMTX 默认会话无上限、SDK 每路 256B 控制元数据 8 路仅占 64KiB 池 2KiB、门时长与 4 路持平），>8 路未验如实登记。验证 `.local/evidence/sdk-rtmp-multi-20261116/`。

2026-11-16 进度（v0.8.0 边界清偿，sdk-bench 实验批）：**真实模型三后端算力分列实测**落地（清偿 v0.8.0 边界"真实模型核显/独显算力分列未测"；纯实验+harness，POC 零 tracked 改动）——真实 YOLO11n 在 CUDA@5060/DML@Arc 140T/CPU 三后端×批 1/攒批 4 双形态（独立进程互斥隔离，3×60s 中位）：run 段 GPU 对 CPU 加速 2~3×（合成口径"无分列"被真实模型打破）；端到端被 CPU 预处理拉平一半（prepare 三后端同值、占 GPU 臂约半——GPU 帧直传为下一步明确杠杆）；小模型单帧 DML@核显快于 CUDA@独显；**攒批方向后端分裂（选型要点）：CUDA 攒批正收益、DML/CPU 攒批负收益——攒批只推 CUDA 线**。绝对数值按口径纪律不进公开文档（完整矩阵见 `.local/evidence/sdk-bench-20261116/realmodel-split.md`）。

2026-11-16 进度（Route A 量化批，sdk-bench-gpu 实验批）：**GPU 帧直传臂端到端量化**落地（清偿上条 bench"直传不在本批"边界；纯实验零 tracked 改动）——经 FFI 生产入口实测（同环 A/B 双臂剥离环开销）：CPU 预处理段收回 96%；IOBinding 免输入拷贝 infer 窗再降三分之一；端到端同环 3.31×/对 CPU 臂 1.56×→6.09×，**「固定开销约半主导」推翻为推理主导**；剩余瓶颈完全转移到推理执行（后续单帧杠杆=run 内部或批摊薄）。随批发现 FFI 面行为分叉（观察项）：全符号维输出声明的动态批模型在 FFI 生产路径物理批恒 resourceExhausted（批计费保守拒绝，机制行级定位）vs facade run_batch 可达——接入方批形态规划以探针为准，修复等联测反馈。§8"GPU 全程显存管线"登记项同日收窄（NVIDIA 主线已交付，剩余=Intel 侧直传+多路定批）。数据 `.local/evidence/sdk-bench-gpu-20261116/`。

2026-11-16 进度（Intel 侧直传调研+原型，sdk-ovproto）：**Intel 线 GPU 前处理立项材料齐**——调研定通路（OV remote context 一条首选实锤：D3D11 VA_SHARED/VA_SURFACE 与现采集合同无缝、DML 因 D3D12 错配弃主线）+原型实跑验证（Arc 140T：通路全链走通+身份对拍过+**前处理 13.4ms→~1.4ms 边际、端到端 ≈3.1×**；resize 尚走标量参考内核=实现批明确优化抓手；两实证坑定位在案：OV scale 除法语义+D3D11→CL 同步点）。意外对照：同语义手写朴素标量复刻仅 1.1ms（vs SDK 生产 prepare 13.4ms，差距=纯实现形态）——SDK CPU prepare 路径存在独立优化空间（候选方向登记，位级等价路径预期 640² 口径 5-9×）。**实现批维持挂池等 AM-RT 联测反馈排期**（立项依据已齐）。数据 `.local/evidence/sdk-ovproto-20261116/`。

2026-11-16 进度（演化模式第四波实施批，sdk-prepopt-wip 分支在途）：**CPU prepare 位级等价实现形态优化落地**（上条登记的候选方向实施；MVO=a+b 路径，u8 域/多线程按裁决不做）——行/列采样常数预计算+零权重单像素直采快速路（f32 按位退化证明在注释）+tap 边界去重+填充带常值直写+两段式行缓冲消除 NCHW 跨步写；位级等价三证保持（972 组合冻结 oracle 字节对拍、perf_prepare FNV 不变、真机 Pose 原始输出 SHA 不变）。实测 prepare 段 p50：NV12 640² 13.286→3.883ms（**3.42×**）、NV12 1080p 8.080→2.657ms（**3.04×**）、RGBA 1080p 4.859→1.801ms（2.70×）；分配 4→7（+25.6KB scratch）。分段探针修正归因：旧循环坐标链仅 ~4.5%（侦察高估）、归一化+跨步写 ~41%（侦察低估）；新结构剩余地板=单次 NV12 rgb 标量转换（640² 残余 ~72%）——**640² 3.42× 低于上条 5-9× 探索预期即此地板**（位级等价约束下 rgb 无法再降，如实登记不改口径）。sdk-source-revisions.json 按仓规登记修订。数据 `.local/evidence/sdk-prepopt-20261116/` + `docs/verification/sdk-prepopt-20261116.md`。

2026-11-19 进度（Intel 侧直传实现收口，sdk-intel-direct 批 I-B+I-C，随 v0.8.3 发布）：**Intel 侧 GPU 帧直传实现链+真机收口落地**（§8 登记项的 Intel 半边兑现；ABI 1.8 OV remote 链）——批 I-B 实现链（0525448：接受段纹理快照+厂商核对+remote context+preprocess 图+compile_with_context+FFI 分派+审计计数，e2e 三证）+批 I-C 真机门（30s×3 轮 **7144 帧身份零漂移**、回退矩阵三档 JSON 实证、三臂量化：remote 直传 640² p50 9.2-9.8ms vs OV CPU 像素 25.4ms vs GPU host-f32 13.3ms，生产几何 prepare 段 10.4ms 被 remote 臂整段消除）。**两条限定/候选如实登记**：同模型单帧尺寸流+classify center crop+双输入亲和三处显式拒绝（合同 ABI 1.8 实现注记）；OV preprocess resize 仍走标量参考内核（resample_ref__u8，2026-11-16 原型实测维持）——生产级 resample 替换与 CPU prepare rgb 标量转换地板同列后续优化候选（本批不启动）。**环境阻塞如实**：60s 窗升格与 A 臂生产几何量化被本机驱动间歇性内核挂死阻塞（2026-11-19 修正归因：wedge 四连发诊断实证为驱动 6874 互操作路径缺陷，干净环境亦复现，非外源负载——诊断在档 .local/tasks/igpu-wedge-diagnosis-20261119.md；B/C 臂空载数字已补），待驱动侧处置后补测（REST 说明见 RELEASE_STATUS 当前源码验证节）。数据 `.local/evidence/sdk-intel-direct-ic-20261119/`。

开放词汇检测方向的扩展能力提案（词表绑定、嵌入配对校验、通用检测头解码、ROI 级联、提示词组、量化工具链等，源自下游探针实证）见 [EXTENSION_CAPABILITIES.md](EXTENSION_CAPABILITIES.md)；其中 ROI 级联与多模型流水线条目与本清单对应项细化衔接。

---

 / Optimization roadmap

R3模型元数据/运行期校验与来源快照已收口：加载元数据165→130分配、每次32输入校验65→0，195点失败注入无部分保留；339工作区及最终DLL真实CPU/RTSP见[记录](verification/sdk-r3-model-metadata-20261027.md)。只证明局部机制和定向保护，不宣称全部场景更快；固定服务体/边界汇总仍待。

> 2026-10-27用户裁决：完整硬件矩阵及固定4h/24h长跑已移出强制验收，不再作为R1～R5收口阻塞，也不改记为通过。保留已有原始证据；功能、失败回退、资源上限、所有权/取消/关闭定向回归及适用量化继续必验。硬件按实际设备和已声明范围记录实测/未测，不要求穷尽全部设备组合。历史“矩阵/长跑仍待”仅描述旧范围，不恢复已撤销门槛。 详见[范围调整](verification/sdk-acceptance-scope-20261027.md)。

R3基础容量阶段已整合：初始化pending、固定状态/Hub快照和共享三表、全域源索引；329项工作区及最终双DLL/跨进程/真实CPU回归见[整合记录](verification/sdk-r3-foundation-integration-20261027.md)。基础容量父项仍核剩余快照/模型元数据，不升级AM-RT。

本地R3共享源别名表实际容量及增长重叠已计费，8定向/65包测试和真实Release DLL 257次别名通过；16/48/32字节临界与取舍见[记录](verification/sdk-r3-alias-storage-20261027.md)。基础全域表、完整预算/硬件/长跑继续，AM-RT保持固定版本。

2026-10-27阶段收口：共享源死亡别名回收、语言通知256上限、原生Run观察修正已集成；R3其余预算、R2硬件/热路径、R4完整拥有者/五类档案及R5自适应组批、4h/24h保持开放。中间候选已完成并接入AM-RT固定9ecd；后续按持续目标继续SDK余包，不自动升级宿主或发布。

R3 1.1r实际Rust辅助路径H264Hub已补16源额度、首订/停止占位、Guard退出清理和原Core退订。320次并发首订1次resolver、旧ID隔离及301项全工作区/真实本地取流通过，见[验证](verification/sdk-r3-rust-hub-20261027.md)。新增Rust枚举迁移单列；原生不可管线程及全矩阵/长跑继续。

R3 1.1q固定域句柄/Buffer索引及销毁隔离槽，隔离区8192→4096、128子项关闭快照分配1→0；启动存储和满表登记/查询代价如实记录。295项全工作区、400次并发生命周期及真实两DLL压力/回环见[记录](verification/sdk-r3-domain-registry-20261027.md)。BP10服务体/其他索引和BP12、完整矩阵/长跑继续。

R3 1.1p固定Context服务索引/关闭钩子及关闭栈快照，登记5服务的索引分配2→0、钩子登记及关闭列表各1→0；每Context512字节固定索引的代价单列，C ABI不变。见[验证](verification/sdk-r3-context-services-20261027.md)。BP10域句柄/Buffer及其他索引、BP12与长跑继续开放。

[文档入口 / Documentation](README.md) · [当前交付 / Release status](RELEASE_STATUS.md) · [支持范围 / Support](SUPPORT.md)

日期：2026-10-27。公开基线仍为`5ee707153796cf1d8f9dd7118c664bacf757f97b`（v0.1.0）。MET-2后续本地实现及候选身份见各阶段验证；旧原始数据不覆盖，未替换公开制品。

R3 1.1o已接通CABI媒体Context八类SDK worker统一额度及真实活槽/峰值；r10两个新增导出/能力位和Python/C#封装、5线程回环/4槽像素资源等待与压缩隔离见[验证](verification/sdk-r3-media-workers-20261027.md)。直接Rust SessionPool、原生不可管线程、完整矩阵/长跑及BP10仍另核，不把工作槽说成CPU并行度或整进程线程硬限。

R3 1.1n抓图请求/合并采集/频率缓存/消费者/订阅索引容量及Flight本体已计费，缓存登记失败可终态通知、回收在途索引，Closed订阅不占活动索引；真实低预算/20次留存Closed句柄、53项默认/全特性和Digest/变频回归见[记录](verification/sdk-r3-capture-tables-20261027.md)。首轮慢消费尾值保留，近邻对照不证明整体提速；通用服务/对象索引、BP12线程和整包长跑仍待。

R3 1.1m推理请求表容量/增长重叠已纳入控制字节，真实低预算拒绝、无ID空洞/旧请求替换、批量/取消/压力及关闭通过；见[记录](verification/sdk-r3-record-storage-20261027.md)。仅修计费，不宣称整体推理提速；BP10媒体记录/服务索引、BP12线程与整包长跑仍待。

**当前阶段：已恢复SDK main串行开发。R1新增S1真实GOP/CPU与GPU采集和三轮A/A已验证，见[记录](verification/sdk-met2-s1-20261026.md)；单路硬解CPU收益仍证据不足；[S3真实Pose CPU与缺EP回退](verification/sdk-met2-s3-20261026.md)已测，[S2真实RTSP](verification/sdk-met2-s2-20261026.md)复现30 FPS配置约16～17 FPS；后续[采样修复](verification/sdk-r2-cadence-20261026.md)三组对照达29.49～29.75 FPS，帧龄代价与HEVC/MJPEG完整矩阵仍分别登记；R1量化前置收口，真实加速及后续功能继续，未关闭整包任务。任务与证据以[OpenSpec](../openspec/README.md)及[统一指标](PERFORMANCE_ACCEPTANCE.md)为准，不改变发布制品。**
阶段编号 R1～R5 是工作包编号，不是严格串行顺序、已确定的版本号、日期或完成率。
2026-10-26 用户追加：**原生解码和推理的硬件探测、自动选择、实际后端查询及故障恢复提升为本轮前置项**。R1 最小基线后，R5 第 1 组与 H5、R2 的 H2 优先，之后继续 R2 热路径及其余阶段；不再把基础硬件能力一概留给 E2。

H2.0b的共用Rust初始化选择与回退见[本地记录](verification/sdk-r2-hardware-selection-20261026.md)；后续H2.3a/b已接直接DLL与RTSP，仍不作为整组完成。

R4 C# 五类结果安全复制入口已覆盖，四类非 Pose 仅合成结构及生命周期验证，真实模型对拍仍待；见[记录](verification/sdk-r4-csharp-structured-20261027.md)。

H5 Rust 旧矩阵查询改为显式 probe，迁移与限定验证见[记录](verification/sdk-h5-rust-query-20261027.md)；实际 CUDA 模型及整体 H5 仍待。

R4 C# Pose 结构化复制已完成限定验证，其他 C# 类型及真实模型对拍继续；见[记录](verification/sdk-r4-csharp-pose-copy-20261027.md)。

R4 Python 五类结构化结果均有复制入口，非 Pose 暂仅合成结构验证；C#、真实模型对拍继续，见[记录](verification/sdk-r4-python-structured-copy-20261027.md)。

R4 Python Pose 结构结果复制已提供，其他结果类型及 C# 继续；见[验证](verification/sdk-r4-python-pose-copy-20261027.md)。

H5 旧 C 矩阵改用显式设备探测缓存，迁移和限定验证见[记录](verification/sdk-h5-matrix-cache-20261027.md)；Rust 旧入口及真实加速验证继续。

R2 当前候选单路硬解资源对照见[记录](verification/sdk-r2-current-s1-20261027.md)：指定 CPU RGBA 输出下本轮硬解 CPU 时间更高且波动较大，不能外推或宣称已实现卸载。

R2 同进程共享帧与 Python 复制局部基线见[记录](verification/sdk-r2-shared-copy-baseline-20261027.md)，不代表全链零拷贝或跨进程性能。

R2 最近邻缩放局部优化与局部测量见[验证](verification/sdk-r2-nearest-scale-20261027.md)；共享搬运与整包验收继续。

R2 无适配器时保留后端编译/编码配置状态及未知标识，见[验证](verification/sdk-r2-backend-support-20261027.md)；H2整体继续开放。

R2 自动选择已保留设备初始化的精确失败分类；无设备时完整编译清单仍待处理。详见 [阶段验证](verification/sdk-r2-hardware-reasons-20261027.md)。

H2.0c/R2 1.1已完成回读预算适配与转换上下文复用，见[阶段记录](verification/sdk-r2-readback-cache-20261026.md)。上下文次数220→1，三组CPU/GPU交替比较无警戒，但跨时段波动及未验矩阵仍保留。

H2.0d已验证参数上下文重建复用设备引用，见[记录](verification/sdk-r2-device-reuse-20261026.md)；只量化构造开销，不替代DLL/RTSP自动回退与整链性能验收。

H2.3a直接C入口自动硬解/CPU恢复已验证，见[记录](verification/sdk-r2-direct-auto-20261026.md)。短测GPU冷启动更慢，不能据此宣称吞吐提升或选择最快设备；继续RTSP接线、完整查询和H5。

本地ABI 1.1显式探测/已有context与decoder快照已实现并做C/Python/C#实调，见[记录](verification/sdk-r2-abi11-hardware-20261026.md)。五层原因及真实执行区分已补，r7已装配RTSP策略/源快照，完整矩阵仍未验，不将H2.1/H2.3整体关闭。

R2 1.2采样前移代码及H.264原生/生产fanout量化已保存，见[记录](verification/sdk-r2-sampling-20261026.md)。真实网络、HEVC/MJPEG矩阵未验，本项不勾选；RTSP源策略已以兼容新增函数接线，不借用保留位。
本次将原 R3 热路径优化前移为 R2，原 R2 恢复深化改为 R3；R1/R4/R5 的主要职责保留。
重排不撤销已有队列与租约保护，也不把所有建议变成本轮必做。

English overview: establish a small reproducible baseline, prioritize conversion-context reuse,
sampling before pixel conversion and preprocessing allocation/copy reduction, then deepen
queue/recovery checks, language/profile integration and opt-in adaptive batching.
Soak and fault-injection checks accompany these stages. Native decode/inference hardware
discovery and policy-driven selection are now priority H2/H5 work; network camera discovery,
additional platforms and specialized backends remain extensions. This roadmap is not a claim
that planned capabilities are implemented or production-accepted.

## 1. 目标与边界

围绕“采集 → 解码 → 前处理 → 推理 → 结果消费”提高可预测性、效率和接入体验。
优先处理实测瓶颈，不以增加功能数量衡量成果。

- 延续 Media SDK、Vision SDK 两组件及共享公共层，不为此次优化新增第三个 DLL。
- SDK 提供底层采集、处理、资源控制和诊断能力；设备台账、凭据持久化、业务规则、
  报警处理、存储和 UI 仍由宿主负责。诊断事件不扩展成业务报警中心。
- Windows x64 CPU 是现有验收起点；GPU、硬解、其他系统、Java 与移动端不因写入路线图而获得支持承诺。
- 延续有限预算、明确所有权、显式错误、可查询结果和关闭排空，性能不能以破坏这些约束换取。
- 本路线最初整理为文档规划；现获授权在 SDK 内实施与隔离负载验证，按需修订合同及来源覆盖清单，仍不覆盖历史冻结或标签、不操作现场相机或发布。

## 2. 现有能力、待优化和后续扩展

“已有”表示代码存在并有相应限定验证，不代表所有场景或后端均已验收。
发布时的新验证和历史候选验证须分别查看 [Release 状态](RELEASE_STATUS.md)
及 v0.1.0 附件 VALIDATION.md，不把历史结果算成本轮新跑。

| 方向 | 已有基础 | 待优化或验证 | 阶段 |
| --- | --- | --- | --- |
| 共享帧与跨语言传输 | 显式启用的共享池、发布/借用/归还、租约引用及异步持有桥接 | 发布入池仍复制；优先减少重复分配和转换，池内直写按收益再评估 | R2/R4 |
| 媒体转换与采样 | 转换上下文/有预算回读缓存复用及需求前移已保存，有限定H.264局部证据 | 真实网络有效采样、其他编码/尺寸与混合负载仍待；机制减少不外推整机CPU收益 | R2 |
| 原生硬件解码 | 本地C ABI/RTSP已接PREFER_HW/软件策略及参数重建设备复用；本机有限Intel/NVIDIA合成硬解、新运行库现代D3D11入口通过，旧包不变，见[重建记录](verification/sdk-r2-rtsp-reconfigure-20261026.md) | 完整设备/码流/耐压隔离及性能对照仍待H2.1～H2.4；参数重建局部验证不代表GPU卸载或所有设备验收，与浏览器分开 | R2-H2 前置 |
| 推理硬件选择 | Rust允许列表/strict/CPU回退、显式CUDA设备探测和C缓存报告已保存；有GPU不等于实际执行 | 模型C策略已接线；真实加速模型、运行期恢复及旧矩阵迁移仍待；OpenVINO当前仍CPU，不承诺自动选最快 | R5-H5 前置 |
| 张量前处理 | 已融合变换并直写最终对齐拥有者；972种配置/实际CPU链与少一块分配已验证，见[记录](verification/sdk-r2-prepare-direct-20261026.md) | 共享帧/其他搬运、受控SIMD、真实多路及持续负载仍待；局部收益不外推系统CPU | R2 |
| 有界队列与恢复 | 数量/字节预算、背压、重连/慢客户端重同步；RTSP像素worker已与压缩读流隔离并共用decoder额度，见[记录](verification/sdk-r3-pixel-worker-20261026.md) | 全通道预算审计、真实故障组合/公平性/关闭竞争与长跑仍待；受控阻塞不代表所有驱动故障已验 | R3 |
| 推理与批次 | 同步/异步/显式 batch，模型批次声明、后端选择/查询/重试及执行预算 | 不等于自动跨请求凑批；自适应与运行期切换需独立验证 | R5 |
| 可观测性 | 既有统计及R1身份/局部工具，MET-2的S1/S2/S3 CPU/GPU采集与重复性已补 | S4混合推理/故障长跑等按后包补；R1前置完成不等于全链观测或收益已证 | R1/后包 |
| 跨语言接入 | C/C++ 示例、C# SafeHandle、Python ctypes/上下文管理及结构化错误 | 常见流程聚合、借用视图使用体验、取消/关闭/异常指导及可运行示例 | R4 |
| 模型档案 | 五类限定 profile、模型信息、输入输出与导出配置约束 | 档案演进、兼容矩阵、校验诊断及代表模型验收材料 | R4 |
| 诊断通知 | 已有回调/通知和统计入口 | 丢帧原因、队列压力、重连和后端变化的统一且有界的通知语义 | R1/R3/R5 |
| 设备接入辅助 | 显式端点探测；Rust CameraEndpoint 生成无凭据 ISAPI/主/子流地址 | 自动网络发现、跨品牌发现及部署参数建议属于扩展 | E1 |
| 持续运行 | 已有有限生命周期、资源拒绝及反复装卸验证 | 长时间负载、故障组合与故障后恢复，不能由短测推导 | 贯穿 R1～R5 |

R3 分类预算阶段：推理实时/离线与多 Context 不再用一个全局字节数套用各自较小上限；保留 Context 合计及执行器总额、在途归还屏障。三场景各三轮由0/9健康准入变为9/9，超额拒绝、并发与批量/关闭回归另验，见[记录](verification/sdk-r3-budget-isolation-20261027.md)。这是隔离可用性修复，不代表吞吐提速或全路径/长跑通过。

R3 Rust辅助分发阶段：H264Hub补齐36项/8 MiB双限、35包GOP、视频优先及不可逆终态，消除关闭丢唤醒；源文件读取/重开代次与健康200包隔离通过，见[记录](verification/sdk-r3-rust-fanout-20261027.md)。队列载荷峰值12→8 MiB是该受控用例的有界性结果，不是RSS下降比例或C/RTSP整包验收。

R3公共恢复/启停阶段：实际C源完成10次断流+10次认证失败、100次真实启停和回调排空，首个新鲜解码帧0.92～1.51s，关闭P95约109.5ms；结果TTL、外部引用、原生取消与外库句柄误用回归通过，见[记录](verification/sdk-r3-c-recovery-20261027.md)。覆盖本机H.264软件回环，完整预算审计、其他慢消费者组合、硬件矩阵及4h/24h长跑未由这些数据关闭。

R3受控慢消费者组合：同源压缩停读、帧/事件回调阻塞时，三轮健康新鲜画面9.35～9.60 FPS；未取结果、慢通知、共享槽活持有明确受配额限制，另一Context/模型/池继续，见[记录](verification/sdk-r3-pressure-isolation-20261027.md)。这是局部隔离验证，无整链承载/提速声明；完整预算审计、硬件故障与4h/24h继续。

R3预算补查发现并修复ISAPI历史频率缓存：最后同频订阅排空即回收，阻止晚提交复活/旧帧覆盖；32 MiB相同预算三轮切换6→20/20、遗留缓存8→1，健康单次抓图恢复，见[记录](verification/sdk-r3-capture-cache-20261027.md)。这是受控准入与逻辑占用改善，不是RSS/吞吐声明；完整预算审计仍开放。

R3计费/观测补查：独立解码输入的数量、字节及域过载累计与实际调用对账，订阅对象/引用槽/预设容量进入控制额度并在最终引用释放后归还，见[记录](verification/sdk-r3-budget-audit-20261027.md)。RTSP转换前暂存、推理通知元组字节仍由1.1续查；旧对象scope与实现差异交R4接口审计，不宣称已实现。

现状证据入口：

- [共享池发布](../crates/sdk-support/src/shared/pool.rs)、[租约桥接](../crates/vision-ffi/src/shared.rs)。
- [公共队列预算](../crates/sdk-support/src/queues.rs)、[媒体队列](../crates/camera-ffi/src/subscriptions/queue.rs)。
- [推理准入](../crates/vision-ffi/src/inference/scheduler/admission.rs)、[批次声明](../crates/vision/src/sdk/batch.rs)。
- [媒体统计](../crates/camera-ffi/src/telemetry.rs)、[推理统计](../crates/vision-ffi/src/inference/telemetry.rs)、[公开统计结构](../sdk/include/am_sdk_types.h)。
- [前处理](../crates/vision/src/sdk/prepare.rs)、[模型档案](../crates/vision/resources/profiles.json)。

## 3. 分阶段范围与验收

### R1：既有最小基线与MET-2量化前置

目标：解释延迟和资源消耗来自哪里，让 R2 能尽快开始；不先建设完整监控平台。
旧CPU/合成基线已完成；新增S1目标卡、A/A与CPU/GPU有界采集已实施；下一包S2/H5所需场景仍按任务补齐。更丰富的事件整理仍随R3/R5补齐。

范围：

- 定义帧序号、流代次、模型身份和请求 ID 的关联；多路和同帧多模型不能串结果。
- 记录接收、解码、入队、出队、前处理、执行、结果可取及消费各时间边界。
  SDK 内端到端延迟与设备曝光到显示的延迟分开；不同钟域不直接相减。
- 统计 P50/P95/P99、帧龄、有效吞吐、队列峰值、丢弃/拒绝原因、内存、线程和外部持有量。
  不适用或不可测标为未知，不用零值冒充耗时为零。
- 优先由基准工具聚合已有指标；新增 SDK 观测采用可关闭、采样且有界的方式。
  不引入监控服务依赖，不在采集/推理热路径同步写文件。

验收要求：

1. 提供可复现负载：单路、预算内并发、超预算三档；固定图片/视频指纹、尺寸、格式、
   采样率、模型及消费者速度。并发档位是测试输入，不是承诺支持路数。
2. 结果绑定源码与 DLL 指纹、工具链、运行库/实际后端、硬件、配置、预热规则和样本数。
   明确吞吐分母、丢帧口径及分位数算法；样本不足时不声称可靠 P99。
3. 队列及帧关联可用于定位至少一次人为注入的慢消费或慢推理；不得把播放器预测结果算成新推理。
4. 对比观测开启/关闭的开销；结项记录测量波动范围，并为各负载选定帧龄、截止时间、
   内存/线程预算和后续性能回归容差。未测量前不预设“提速百分比”。

### R2：优先优化转换、采样与前处理热路径

**新增前置 H2：硬件解码。** R1 后先落实探测和选择合同及实际接线，D3D11VA 优先、DXVA2 为构建可用时的兼容候选；覆盖直接压缩数据解码与 RTSP 像素订阅。明确编译支持、硬件发现、依赖、初始化和目标码流输出五层状态，不以设备名或“prefer hardware”宣称正在硬解。压缩直传不为探测而启动解码器。

验收：H.264/H.265 尺寸/profile/位深、无设备/依赖/不支持格式诊断、CPU 回退、暂时故障重试、关键帧恢复、活帧与关闭安全；按MET-2固定输出与宿主预算，主评CPU时间卸载或合格路数，保护有效交付/帧龄，分列GPU引擎、显存与回读；不要求硬解单帧比CPU更快。缺目标设备标未验，不以软件模拟证明真实硬解。浏览器看板的 WebCodecs 提示与自动降级属于宿主显示层，SDK 完成不会自动修复该页面。本次不改 AM-RT。

依赖：R1 最小基线可复现，已有预算、租约和关闭约束保持有效。
不等待 R3 的完整长跑后才开始这些局部优化；发现底层安全缺口时先修复该前置问题。
只优化有证据的路径，不先承诺全链路零拷贝。同进程优先安全引用复用，
跨进程共享帧继续可选；保留解码缓冲 → SDK 帧 → 共享池 → 张量 → 语言视图的复制/分配图。
按下列顺序分成可回退小包：

| 顺序/ID | 原问题、阶段成果与剩余范围 | 参考 | 必测的机制指标与正确性 |
| --- | --- | --- | --- |
| R2-1 | [copy_pixels](../crates/am-camera/src/media/codec.rs)原来逐次创建转换上下文；SwsContext及单回读缓存复用已保存，后续按热点评估输出分配/复用 | REF-A1 | 上下文创建/释放次数、输出分配次数与字节/帧、转换耗时；稳定格式下创建不再随帧数线性增加，格式变化只在需要时重建 |
| R2-2 | [emit_decoded](../crates/camera-ffi/src/subscriptions/hub.rs)像素需求已前移，保留[fanout](../crates/camera-ffi/src/subscriptions/pixels.rs)推进采样机会；H.264实际节拍已三组对照修复，延迟仍受250ms保护；[HEVC/MJPEG及三编码尺寸/间隔覆盖](verification/sdk-r2-codec-sampling-20261026.md)已补；硬件完整矩阵与长跑仍待 | REF-W1 | 实际解码帧数、像素转换次数、交付次数、有效采样率；无到期像素消费者时避免无用转换，预览与控制通知不被误停 |
| R2-3 | [prepare](../crates/vision/src/sdk/prepare.rs) 生成浮点数组，[TensorData::new](../crates/vision/src/sdk/model.rs) 再分配并复制；先减少中间复制，再评估安全工作区与 SIMD | REF-A2/REF-P1 | 张量分配次数/字节、复制字节/帧、前处理耗时；目标路径取消可避免的临时数组到最终张量复制，保持对齐、并发安全和输出坐标合同 |
| R2-4（条件项） | 减少共享帧发布、缩放输出和 C#/Python 搬运；必要颜色/布局转换单独列账 | REF-A1/REF-P3 | 先列当前复制图；只有仍属实测热点且前三项收益可复现时纳入，否则转后续候选，不阻塞 R2 收口 |

验收要求：

1. 每个小包都按第 4 节量化，分别记录机制计数、局部耗时和端到端变化；
   没有实测数据不得勾选“性能优化完成”，没有收益也须保留结果。
2. R2-1 的结构性目标示例：单会话、单转换路径、格式固定的 N 帧，
   上下文应由逐帧创建变为初始化创建一次、关闭释放一次；重连/重配另计。
   这是待验目标，不是已测结果；仍须核对转换耗时和整体收益。
   覆盖同格式长序列、分辨率/像素格式切换、重连、消费者持帧及缓冲池耗尽。
   活缓冲不得覆写；复用池和兜底分配都计入预算，不能直接照搬 AIMM 的分配兜底。
3. R2-2 至少覆盖输入 30 FPS、目标 5/10/30 FPS，以及混合采样、多消费者和无到期消费者。
   对比同一输入的转换次数与 CPU；按有效输入窗口验证交付率，不许靠少交付伪装提速。
   H.264/H.265 参考链继续完整解码或显式重同步，不能将少做颜色转换写成少做参考帧解码。
4. R2-3 覆盖既有支持的输入格式、缩放/填充/裁切、通道顺序、布局及分辨率；
   对拍像素/张量、反映射坐标和真实模型结果。SIMD 误差界限须预先定义并核对阈值附近输出，
   不把 AIMM 的数值容差直接作为 FrameBraid 验收值。模型缺失则保留对应未验项。
5. 覆盖异步推理、调用方提前归还、消费者退出、关闭竞争及槽位耗尽；
   活租约不因超时强收，并发请求不能共享可变工作区造成串帧。
6. 在相同有效交付率下报告 CPU、内存、延迟、有效吞吐及分配/复制量。
   P95/P99、预算与关闭行为不超出 R1 确定的容差；只改变代码形式或收益落在噪声内，
   不算已证明性能提升，需简化、回退或注明仅完成机制改造。

### R3：队列、重连与故障恢复深化

依赖：R1 基线与预算、R2 已交付热路径候选。目标是在压力下保持结果新鲜和资源有界。
R2 必需的生命周期与背压定向测试不能延后；这里补齐跨队列、组合故障和长跑验证。

范围：

- 分别定义采集帧、压缩包、实时推理、离线批量、结果和控制通知的满载处理。
  压缩包丢弃须保持或重建解码参考链，不能照搬独立图片的任意丢旧策略。
- 统一过期判断、源代次变化、重连退避、慢消费者隔离及回调退出屏障。
- 已接受请求在约定查询窗口内有成功/失败/取消/过期等明确状态；满载拒绝不能伪装已接受。
- 不用无限缓存、无限重试或每帧增建线程处理压力；回调变慢不能拖死整个管线。
- 借鉴 REF-W2 的分批投递方式时，同时约束线程到事件循环的暂存队列；
  队列数量、字节和外部持有须覆盖整条路径，不能只限制最后一级。
- 借鉴 REF-A4 的并发退出与 REF-P3 的槽位持有用例，不移入业务事件总线或进程管理器。

验收要求：

1. 覆盖过载、慢回调、结果长期不取、断流、认证失败和反复重连；计数与处置原因可对账。
2. 按 R1 预算验证队列、字节与 SDK 可控线程上限。原生库/驱动内存与 SDK 可控预算分列，
   不承诺外部库 RSS 可由 SDK 硬性限制。
3. 压力解除后在既定恢复窗口内恢复有效处理，队列不持续积压；新代次不混入旧帧/旧结果。
4. 定向候选至少验证 20 次断流恢复、100 次启动/关闭循环；记录失败和重试，关闭排空后无迟到回调。
   次数是测试覆盖要求，不是长期稳定性证明。

### R4：跨语言接入与模型档案完善

依赖：前面阶段形成稳定的所有权、错误及统计语义；可先整理需求，但不并行扩张接口。

范围：

- 完善 C#/Python 常用采集与推理流程、错误诊断、结果释放、取消和关闭指导。
  保留底层 API；高层封装不偷偷增加第二层无界队列。
- 明确复制式输出与借用视图：借用须有明确拥有者、只读约束和有效期，不依赖 GC 时机来保障帧安全。
- 统一 profile 版本、模型摘要、前后处理配置及输入输出诊断；仍限定明确模型版本/导出档案，
  不承诺所有 YOLO 模型通用，不建设云端模型注册中心。

验收要求：

1. C/C++、C#、Python 示例从干净解压的匹配 SDK 包运行，覆盖成功、缺依赖、形状错误、背压和关闭。
2. 多模型、异步回调和借用视图不发生串帧、泄漏、二次释放或释放后读取；误用有明确诊断或使用约束。
3. 五类档案分别准备合法取得的代表模型，绑定权重摘要和导出配置，核对预处理与实际输出。
   外部模型缺失时保留未验项，不能用 Identity 图或单测代替五类真实模型端到端验收。
4. 档案更新有兼容矩阵和不兼容错误；头文件、语言封装、能力查询及示例保持匹配。

### R5：条件化 batching 与后端调度

**新增前置 H5：推理硬件探测与自动选择。** 只依赖 R1 最小基线和现有模型合同，与第 1 组调度优先推进。分别核硬件、依赖、provider、目标模型会话及真实执行；按调用方允许列表、优先级与 strict/fallback 约束选择 CPU/OpenVINO/CUDA，报告请求/实际后端、设备、原因及未验状态。OpenVINO 当前 CPU 及单加速后端共存约束不变。查询只读，探测/刷新有界，暂时失败可显式重试；不每帧切后端、不重放已完成或状态不确定请求、不宣称自动选择一定最快。设备忙、缺依赖、不兼容、运行期故障和关闭须定向测试，实际加速效果按设备分别验收。

其余自适应组批及联合调度依赖 R1～R4 有实测基线和明确模型合同。目标是验证有收益的调度，不默认改变实时策略。

范围：

- 自适应组批显式启用，仅组合兼容模型版本、后端、形状及前处理约定的请求。
  设置最大批次、等待窗口、截止时间及总资源预算；实时与离线用途分开。
- 不从动态尺寸猜 batch 轴，不擅自给固定 batch 补虚假样本；不满足条件时沿用已声明的拒绝/回退合同。
- 借鉴 REF-A3/REF-P2，以有效检测帧率与实测模型容量评估准入；固定 batch=1 不为凑批等待，
  实时请求与有序/离线请求分别验证公平性。不照搬默认容量、线程数或自动降帧规则，
  不静默降低调用方的检测帧率；后端切换或增加模型实例须有资源证据。
- 后端选择与切换受调用方策略和能力/资源检查约束；报告实际后端、切换原因和恢复状态。
  不静默重放已完成请求，也不因切换重置帧身份或扩大线程预算。

验收要求：

1. 在兼容的代表模型和多路负载上，对比开启/关闭后的吞吐、等待、P95/P99、帧龄及内存。
   吞吐增加但违反实时延迟预算不能认定为实时优化通过。
2. 覆盖不满批、固定/动态 batch、不兼容形状、过期、取消和并发公平性，逐项回执及结果关联保持正确。
3. 覆盖后端缺失、初始化失败、竞争和允许的回退；未具备 GPU/加速器环境的项目继续标未验。
4. 新调度可关闭并回到既有策略；回退不能隐瞒失败或造成重复完成。

## 4. 量化与验收：MET-2统一入口

完整字典、场景和目标卡见[SDK量化指标与验收目标](PERFORMANCE_ACCEPTANCE.md)，历史结论差异见[复核记录](verification/sdk-metrics-review-20261026.md)。此处只列各包主目标，不再重复一套统一耗时门槛。

| 包 | 主评价 | 保护项/前置 |
| --- | --- | --- |
| R1 | 计时、资源/计数正确，A/A重复性、观测开销和目标卡 | 旧CPU合成基线保留，先补下一包所缺CPU时间/GPU/场景采集；新前置未完成 |
| R2-H2 | 同等交付下CPU时间卸载，或同预算下更多合格视频路数 | 帧龄、GPU相关引擎/显存、恢复和其他消费者；硬解RGBA更慢不单独判失败 |
| R2热路径 | 可避免的转换、分配、复制及热点CPU成本 | 内容/采样/参考链、租约、有界常驻量；机制次数不外推整机CPU比例 |
| R3 | 首个正确新鲜输出及恢复，健康流服务、资源边界 | 定向故障/恢复验证，不要求全硬件矩阵或4h/24h；不以无崩溃或首尾内存差证明安全 |
| R4 | 语言复制/借用成本透明、正确拥有者和五类档案 | 同包/同绑定、实际模型容差、释放安全；不要求各语言同速 |
| R5-H5/调度 | H5先策略与真实可用；调度看准入/等待/过期/公平性或离线吞吐 | 场景截止时间、有效交付、精度与总资源；不把GPU/批次均摊必快作为通过条件 |

共同底线：

1. 区分同路径改前/后和跨后端取舍；后者记录资源分配差异，不要求每个指标都改善。
2. 每候选先固定目标卡：一个主目标、可选次目标、保护预算、计时/分母、绝对与相对实际影响、A/A波动及未知项。没有实测不预设提速百分比或最大路数。
3. 旧5%只是既有工具调查标签，非统一通过/失败线。旧20/50/100ms等仍属历史负载预算，不升级为SDK SLA。原始数据/告警保留，不事后为既有候选改硬线。
4. 内容/精度、帧身份、预算、活租约、请求唯一终态和关闭安全不能用性能抵销。功能通过、机制变化、收益已证、资源取舍、证据不足及确认回归分别登记。
5. 按改动半径跑局部和相关组合场景；整候选复核受影响边界，不强制长测或全硬件矩阵，不反复跑无变化的全量。新工具/补测按适用目标登记。

## 5. 持续运行与故障注入：贯穿各阶段

优先构造可控故障和核对恢复结果，不以“跑了一段时间没崩”代替机制验证。

| 故障/压力 | 需要观察的结果 | 主要阶段 |
| --- | --- | --- |
| 网络抖动、断流、认证失效 | 有界退避、状态明确、不忙循环，恢复后代次正确 | R3 |
| 慢消费者、慢回调、结果不取 | 背压/丢弃有原因，队列与外部持有分别可见，正常消费者不被拖死 | R1/R3 |
| 持有共享帧不归还、消费者异常退出 | 不覆写活槽位、不释放后使用；拒绝/故障退化符合合同 | R2/R3 |
| 模型无效、运行库缺失、推理失败 | 错误可定位、失败责任可查询，不崩溃或假成功 | R4/R5 |
| 高并发、关闭时仍有请求、反复装卸 | 截止时间有效、请求收口、回调排空、SDK 对象回收 | R2～R5 |
| 观测消费端停滞或关闭观测 | 指标通道有界，数据处理不依赖监控端在线 | R1/R3 |

验证分层：

- **日常改动**：最小受影响测试及编译/合同检查；文档改动只做内容、引用与不变项核对。
- **阶段候选**：固定基线负载、相关故障注入和新旧结果对比。因新增失败再扩大验证，不循环跑无变化全量。
- **阶段收口候选**：按相关功能、故障恢复、资源边界和关闭场景定向验证，沿用同候选证据，不设4h/24h固定时长，也不要求完整硬件组合覆盖。
- **后续实际部署**：若有特定硬件或持续运行需求，再按场景决定针对性验证；当前不列作必做待办或收口门槛。

如后续另行选择持续运行观察，报告预热与稳定段的内存/句柄/线程趋势、尾延迟、失败/恢复次数、队列与外部持有量；当前不要求执行。
不能仅用首尾内存差证明无泄漏；异常增长应给出归属和解释。底层库允许常驻，不等于 SDK 对象可无限累积。

样本、故障注入与测试库使用隔离目录/随机本机端口；实机操作需另行授权。
结束后回收生成的大样本及测试副本，保留精简原始数值、日志、摘要和源码/制品指纹。
归档无法取得时标明证据缺口，不把摘要当成原始日志仍存在的证明。

## 6. 后续扩展池（不进入前五阶段的必交范围）

| ID | 候选方向 | 拉起条件与验收边界 |
| --- | --- | --- |
| E1 | 自动设备发现、跨品牌探测与参数建议 | 有明确部署需求再设计；扫描由调用方显式启动并限定网卡/范围/超时，区分发现、认证、可取流，不能把探测成功等同设备健康；不持久化设备台账/凭据 |
| E2 | 专用加速后端、GPU 设备缓冲共享深化 | 基础探测/自动选择已前移 R2-H2/R5-H5；CUDA/QSV 专用视频解码、OpenVINO GPU、新后端及 GPU 跨库零拷贝仍需独立需求和验证，不从 CPU 结果推导 |
| E3 | Linux/macOS、移动端及其他语言封装 | 有实际接入方和验证环境；构建通过、运行可用、正式支持分别登记，不提前承诺通用适配。2026-12-02 起推进（决策人定方向，硬件已备）：Linux ARM64 与 x86_64、安卓 RK3588 已构建通过、测试全过，运行验证进行中，正式支持未登记——见 `openspec/changes/sdk-cross-platform-delivery` 与交付状态页。2026-12-03 第五批：编码、存档写与推流三入口已在代码上放开 Linux 与安卓（合同先行，实现 `10e65ae`；四处读数——Windows x64、Linux ARM64 真机、Linux x86_64 容器整组门清单通过，安卓是 C 检查程序五个用例）；运行库缺组件的错误详情按合同补齐（`7e9a5e2`）；Windows 装载修复（`dac971a`）与文件源丢首包修复（`5a72f31`）——两个修复自首个公开快照就在，本批未发版；三道新门（编码、存档、推流，`454ad9c`）并把单源门清单扩到 37 门，Windows x64、Linux ARM64 真机与 Linux x86_64 容器整组通过；运行库构建脚本补编码档（`fcc2f68`，修复 `cd14e4d`、`86dd24b`），三平台编码档运行库已建成。待办：老读取器 open_input 同性质丢首包遗留（不在导出路径）；无凭据只订解码帧不出帧一项已诊断为按设计（合同 §2.6 补了文字），vision 侧装载标志一项经核实无需修改；待决策人：新平台二进制是否对外发布。新平台运行库是否带 HTTPS/TLS 一项随 2026-12-07 产品方向调整（相机加密接入整体移除，见议题 #48）不再适用。 |
| E4 | 配套播放器性能示例 | 借鉴 REF-W3 的全局渲染节拍、帧释放、解码积压与实际后端恢复；仅在有接入需求时设计，JS/Qt 显示层不并入 DLL，不默认增加第三个 DLL |

这些是可重新讨论的候选项，不是自动实施授权，不绑定交付日期。

## 7. 三项目参考索引与采纳边界

本次只读核对日期为 2026-10-26。以下为私有本地参考项目的仓库内位置，
用于获授权的维护者定位机制；不是 FrameBraid 构建或使用的前置依赖，不要求公开这些源码。
HEAD 仅标记定位快照，其他团队的未提交工作不被本路线归档或认定已验收；实施前复核对应文件版本。

| 参考项目 | 核对 HEAD |
| --- | --- |
| AIMM | `57d6a7c369f3219ec44e128002e9e8e4b59afc2a` |
| AIeng | `3ab61f35b340b2006f04c5d3616395bf56135aaa` |
| WEB_0815 / monitoring-online-management | `e6c2ea28774ce7353aee1c2ee5df6df107e341ab` |

| ID / 阶段 | 参考位置与机制 | 采纳边界 |
| --- | --- | --- |
| REF-A1 / R2 | AIMM `src/services/stream/DecodePipeline.cpp`：`acquireAndScale` / `scaleInference`；`ReusableImagePool.h`：`tryAcquire` | 缓存转换上下文、按持有状态复用缓冲；Qt QImage 不进入 SDK，池满兜底也须受预算约束 |
| REF-A2 / R2 | AIMM `libs/inference/backends/OnnxRuntimeBackend.Infer.cpp`；`libs/inference/TensorFiller.h`、`TensorFillerSimd.h` | 工作区、输入缓冲复用与 SIMD 对拍；复用须隔离并发写，数值误差和平台回退独立验收 |
| REF-A3 / R5 | AIMM `src/services/inference/FrameScheduler.Rebalance.cpp`、`FrameScheduler.Workers.cpp` | 按有效需求和模型容量调度、及时取最新帧；不照搬自动降帧、默认容量和实例数 |
| REF-A4 / R3 | AIMM `src/services/inference/FrameBroadcaster.cpp` | 消费者隔离、回调排空与关闭场景；FrameBraid 已有相应基础，优先补测试而非再建一套管理器 |
| REF-P1 / R1/R2 | AIeng `apps/business-server/python/src/visionforge/inference/processing/preprocess.py`；`scripts/benchmarks/inference/README.md` | 借鉴减少临时量与基线对拍方法；Rust 已融合多步前处理，不引入 Python/NumPy，不把历史提速比例当作 SDK 收益 |
| REF-P2 / R1/R5 | AIeng `docs/development/inference-timing.md`；`apps/business-server/python/src/visionforge/inference/worker/batcher.py` | 区分排队/执行/逐帧等待，参考截止时间、公平调度与 batch=1 立即执行；不移入规则、区域和截图业务 |
| REF-P3 / R2/R3 | AIeng `apps/business-server/python/src/visionforge/inference/worker/subprocess_transport.py`；`common/shm/shm_frame_pool.py`（同一 visionforge 源码根） | 槽位须持有到实际读取结束；调用方超时不等于可覆写，参考故障用例，不重建已有共享帧机制 |
| REF-W1 / R2 | WEB_0815 `backend/app/services/detection_runtime/pyav_capture.py`：`_maybe_to_ndarray` / `_demux_loop`；同目录 `video_source_runtime.py` | 采样在像素物化前、压缩预览与检测分路；减少颜色转换不能写成任意跳过参考帧解码 |
| REF-W2 / R3 | WEB_0815 `backend/app/services/detection_runtime/preview_broker.py`：`_schedule_packet` / `_drain_scheduled_packet` | 借鉴分批投递和关键帧恢复；其中 pending_packets 暂存没有明确容量限制，不能照搬为整体有界方案 |
| REF-W3 / E4 | WEB_0815 `frontend/src/components/video/frameRenderScheduler.ts`、`H264VideoPlayer.vue` | 配套播放器可参考统一渲染时钟、节拍容差、VideoFrame 释放和解码故障恢复；显示层不属于 SDK 核心 |

已有的连接共享、有界队列、GOP/关键帧重同步、共享帧和公平执行预算继续保留，
不能把同类参考机制再次登记为“从无到有”的新功能。硬解后转回 CPU 不等于 GPU 零拷贝。
只借鉴机制与验证方法；若需搬入具体代码，须先确认权属和许可与 Apache-2.0 分发兼容。

## 8. 阶段登记与维护

| 阶段 | 当前状态 | 开工前提 |
| --- | --- | --- |
| R1 | MET-2目标卡、S1/S2/S3与A/A前置已收口，见R1 tasks | 原始证据不变，新前置见R1 tasks；不可把旧预算外推成SLA |
| R2 | H2基础/直接DLL/RTSP及转换缓存已有阶段成果；采样有局部证据，整包未完成 | 先MET-2当前硬解CPU卸载/组合负载证据，再继续设备复用、张量热路径及未验矩阵 |
| R3 | 像素worker隔离首项已验；其余组合故障/预算/长跑开放 | 复用 R1/R2 候选，补整条路径压力、组合故障与恢复证据 |
| R4 | 语言封装多轮已交付（C#/Python 五类结构化复制入口、OwnedPixels 拥有像素提交、推理池封装）；五类代表模型真实对拍仍待 | 所有权/错误语义稳定，代表模型来源与档案明确 |
| R5 | H5 探测/有序选择与自适应攒批已随 v0.2.0 发布（图像项攒批随 v0.6.1），推理池编排随 v0.7.0、设备定向选择器随 v0.8.0 交付；运行期恢复与真实加速验收及组合/长跑仍开放 | 先MET-2目标卡与真实可用性；剩余按依赖推进运行期恢复与组合/长跑，不凭单请求5%标签下结论 |
| E1～E4 | 讨论储备 | 明确需求后重新评估范围与成本 |

- 开工前复查当前代码、上一阶段验证结果和本路线；必要时修订范围，不照搬过期目标。
- 新能力先更新合同/生成器方案，评估 ABI 兼容；不得直接覆盖冻结布局或为通过检查重算历史来源指纹。
- 用户已授权在 SDK 初始化独立 OpenSpec 并按五包推进；不改原宿主的 OpenSpec/计划。R5 第 1 组依用户优先级前移，其他依赖保持。
- 阶段结束记录来源提交、制品、配置、实测结果、失败及未验项；实现、组件测试、实机/现场验收和发布分别登记。
- 只有实际验收后才把目标更新为已有能力。工作状态按页首的逐条切换规则维护，技术说明和证据仍可在对应文档补充。每个阶段可回退，版本号、发布与支持承诺另行决定。

本地R2/H2 r7：RTSP共享策略与源报告已接线，H264/HEVC实际D3D11VA、MJPEG软件及强制CPU对照通过；原生Rext错误后像素分支恢复CPU、压缩队列及其代次不变。见[记录](verification/sdk-r2-rtsp-hardware-20261026.md)。H2-STREAM-01：本机1080p RGBA回读硬件P95高于CPU，不能宣称提速；H2-STREAM-02：同步读流阻塞隔离交R3执行。设备复用/完整矩阵/H5/4h/24h保持开放。

本地H5.0a：Rust有界选择、显式驱动枚举和模型真实Run诊断完成首组功能验证，见[记录](verification/sdk-h5-selection-core-20261026.md)。C导出/运行库选择、加速EP/运行期恢复继续开放。H2-STREAM-01改为跨后端取舍待量化：硬解RGBA慢于CPU不单独算缺陷；CPU卸载、GPU引擎及延迟/并发预算仍须实测。旧5%事件转为MET-2待复核，H2-STREAM-02读流隔离问题独立保持开放。

本地H5.0b显式推理探测/缓存报告已进入C ABI1.1 r8并配套Python/C#，见[验证](verification/sdk-h5-inference-report-20261026.md)。支持无ORT使用，设备发现不冒充加速Session/Run；旧矩阵缓存迁移、模型C选择策略和恢复保持开放。

本地H5.2有序模型选择C导出、Python/C#、实际CPU Run与缺EP strict/回退已验证，见[记录](verification/sdk-h5-ordered-selection-20261026.md)。不关闭H5.1/3/4、旧矩阵迁移、组批和压力长跑；ABI1.1 r9 已随 v0.2.0 发布。

H5.2有序策略及候选线程准入已接通并按CPU/负向EP验证；总线程3的场景由3/3拒绝变为3/3允许CPU执行，strict/无CPU/第二模型超额仍拒绝，实际资源上限不变。见[验证](verification/sdk-h5-resource-admission-20261027.md)。H5.1/3/4真实加速、硬件资源故障及长跑继续开放。

本地R3 1.1e：RTSP配置及framing分配前预留、Reader/包寿命计费和HTTP/RTSP探测准入已接通；同64字节预算旧探测OK→候选Pending，正常预算恢复。通知完整条目本机48字节取代32字节固定计费，临界/归还及真实回环/推理压力通过。见[验证](verification/sdk-r3-reader-reservations-20261027.md)。兼容新增Rust预算入口，C ABI不变；父任务完整元数据审计、H2/H5及4h/24h未关闭。

本地R3 1.1f：推理通知固定队列先预付存储，空闲容量持续计费、活项不重复计字节；注销/停止待回调返回后释放。单控制项注册旧OK且增线程→候选明确资源拒绝且不增线程，百次真实注册和压力通过，见[验证](verification/sdk-r3-notification-storage-20261027.md)。媒体事件等路径及长跑仍由父任务继续，未发布。

本地R3 1.1g：媒体源事件固定存储预付、空闲槽计费和排空释放完成；保留丢旧留新、忙项不可抢，低预算注册不留线程。5项定向、百次线程复用及三轮真实回环压力通过，见[验证](verification/sdk-r3-media-event-storage-20261027.md)。不称RSS/吞吐普遍改善，父任务全路径对账和长跑仍未关闭。

R3独立解码配置阶段：1 MiB预算下旧DLL接受约2 MiB配置的问题已修复，创建/重置明确拒绝且旧代次/外持帧保持；参数缓存和序列化暂存先准入，Rust NAL检查取消列表分配。见[验证](verification/sdk-r3-decoder-retained-20261027.md)。这是预算安全与分配机制改善，不宣称整链吞吐或RSS收益；父任务审计/长跑仍开放。

R3独立解码元数据阶段：输入槽和256项时间表先占控制额度、固定容量、空闲持续计费；本机默认存储13,408字节，1字节旧创建OK→新拒绝，重置失败旧帧/代次保持。见[记录](verification/sdk-r3-decoder-metadata-20261027.md)。更早准入拒绝/默认总额限制单列，不宣称RSS或吞吐改善；父任务继续RTSP时间表和全路径对账。

R3 RTSP容器容量阶段：36项像素队列由64槽改为36槽，128项时间表由256槽改为128槽，最终序列不变，本机两块存储合计6144→3200字节；45项单测、实际Worker抖动/尺寸与真实回环压力通过，见[记录](verification/sdk-r3-rtsp-storage-20261027.md)。这是容量/预算修复，不是RSS或吞吐声明；全路径矩阵和长跑继续。

R3连续抓图存储阶段：FPS历史表和引用槽完整预付，3槽配置本机1272字节，512字节旧start成功→新拒绝且无HTTP请求；48项默认和真实Digest/回调/20次变频回归通过，见[记录](verification/sdk-r3-capture-storage-20261027.md)。[全路径矩阵](verification/sdk-r3-budget-matrix-20261027.md)明确BP10请求/执行器常驻元数据与BP12线程观测尚未闭合，父任务和长跑继续，不用子项数量冒充完成。

R3执行器存储阶段：固定Job/线程句柄槽，Context索引常驻/增长重叠进入原64 MiB共享总额，清理/统计取消Vec快照；3槽容量4→3，单测18及真实CPU预算/批量/取消/通知/压力通过。初次尾延迟慢轮和有限近邻复核完整保留，未证整体提速，见[记录](verification/sdk-r3-executor-storage-20261027.md)。BP10请求表/服务索引、BP12线程和长跑仍开放。

R3媒体硬件报告暂存已改为有界借用序列化，208→1次构造分配；351项/真实硬解与回退及CPU压力见[记录](verification/sdk-r3-report-storage-20261027.md)。固定服务体已测；父项仍待模型文件并发增长的读取上限修复，不把局部许可当进程RSS上限。当前不升级宿主或发布。

R3 SDK受控容量收口：模型文件预检查限制打开句柄尺寸、拒绝读中增长，内存模型同步借用；354项及同候选CPU/回环/共享帧见[记录](verification/sdk-r3-model-read-20261027.md)。文件路径在ORT中会重新打开，稳定可信输入仍由调用方保障；后续加固与R2/R4/R5未完成项独立继续，不自动升级宿主或发布。

ABI19 族 v0.8.4 准备（2026-11-21）：G.2 ABI 1.8 向后兼容实证门完成（双径：本机真机径基线枚举门+驻留三门+相机 26/26 含 MJPEG 实机回归，AM-RT dong-amd 0.8.0 形态径三回执），见[验证](verification/sdk-abi19-g2-20261121.md)；U3-B 驻留输出侧收口（3.3 输出侧/3.4 GPU 筛选/3.6 测试随 G.2 真机验收复核，计数合同定稿见[验证](verification/sdk-abi19-u3b-count-contract-20261120.md)）；3.5 GPU 帧导出输入面实现留 U3-C 批（合同与生成物已在 U3-A 落地，实现未动工、不冒充已验收）；文档批随本批落地（INTEGRATION 消费方语义条目+MIGRATION ABI 1.8→1.9 段+CHANGELOG Unreleased+双语 README+RELEASE_STATUS 状态段），全量门禁七门绿（其中 clippy、boundary、doc-coverage 三项事后勘误为假绿，见 RELEASE_STATUS v0.8.4 段④⑤）；v0.8.4 定版与发布待令，候选工作树改动待统一提交。

ABI19 族串行收尾批（2026-11-22）：U3-C `amc_frame_encode_gpu` 实现收口（合同 CPU 回读合法路径+共享编码段，真机对拍门过）+clippy 预存债清偿（v0.8.4 门禁该腿假绿勘误见 RELEASE_STATUS 段④，风格级零行为影响）；Gather 夹具门销账（.local 本地夹具）；`amc_frame_encode` NV12 紧密 pitch 误拒缺陷修复（v0.3.0 起，校验层 bpp 口径与内核不一致，可用性缺陷零误读，回归测试=紧密与 padded 输出逐字节一致）；**OV 臂驻留可行性侦察定谳：维持 notSupported**（挂点=DX_BUFFER+输出绑定已有，断点=读出侧 D3D11 buffer interop 需从零建+筛选 CUDA 硬绑结构性缺口，且本机 iGPU 楔死（~62-70s 负载阈值）使驻留价值场景（多路持续提交）结构性不可验——无真机实证解除拒绝违反能力一致性；开闸前置=驱动侧处置+短窗功能实证，侦察结论固化 `.local/tasks/` 供后续批）；rtmp_loopback flake 维持观察未复发。

主干门禁补齐（2026-12-02）：v0.8.4 系列批遗留的两处缺口在主干补齐——来源修订登记（28 个已登记文件指纹漂移+6 个新建源文件未入账，来源提交逐条与文件历史核对，登记提交 `e1dbae8`）与 `amc_frame_encode_gpu` 接入说明小节（v0.8.4 公开头已声明、实现在 U3-C `2669c8e` 落地，此前未入接入文档）。主干 check-boundary、check-doc-coverage、check-zero-semantics、freeze --check、fmt、许可清单真实退出码全部为 0（零源码改动，clippy 与工作区测试未复跑），记录见[验证](verification/sdk-source-ledger-backfill-20261202.md)。v0.8.4 标签树的 check-boundary 与 check-doc-coverage 实测仍不过，标签不改写，已在交付状态与变更记录勘误。v0.8.4 发布页功能列表列有 `amc_frame_encode_gpu`、"如实边界"同时注明 U3-C 不在该版，两处并存易被读成该版可直接调用——决策人 2026-12-02 裁定补澄清：发布页已追加一行（该函数在 v0.8.4 只有公开头声明、未含实现，请勿在 v0.8.4 上调用，随其后的发布版交付），页面其余内容逐字节未动。

交付定位与命名定案（2026-12-02 决策人定）：

- **交付定位**：交付物与对外合同只有两个 DLL（`am_camera.dll`、`am_vision.dll`）、C 头文件、Python/C# 绑定与校验清单；Rust 源码公开仅供参考、不建议直接使用，不为「把 crate 当依赖链接」的用法承诺兼容或修复。取代两处旧口径——2026-10-25「源码 SDK 为交付主体」与 2026-11-15 统一发布架构中「git tag 锚点为现役主形态」；登记项里的 crates.io 分发随之移出。本次只改规则与文档，源码、C ABI、布局与已发布制品（v0.8.3、v0.8.4、v0.8.5）零变化，发布页不改写。
- **过渡方式**：现阶段不要求下游改接 DLL；下游把所用发布版的源码复制进自己仓库自行维护，源码包随各发布页提供、下游自行下载。
- **命名定案（2026-12-02 用户定，同日查重后调整）**：产品线 Applied Machine Perception（应用机器感知，简称 AM，只在内部使用，标语 Perception, applied. / 机器感知，应用为本）；Media SDK 定名 AM-Capture（机器视觉采集 SDK），Vision SDK 定名 AM-Percept（机器视觉推理 SDK）。原定名 Applied Machine Vision / AMV / Machine Vision, Applied. / AM-Vision 经公开查重后弃用（见下条）。落地时 `am_camera.dll` 更名 `am_capture.dll`，`am_vision.dll`、`amc_`/`amv_` 导出前缀与 crate 名不变——使用方只改加载的文件名，ABI 不变。
- **名称查重结论（2026-12-02，启用改名的前置已做）**：AM-Capture 可启用；AM-Vision 原样不可启用——AM-Flow 公司的「AM-Vision」是工业视觉领域在售的商业产品（产品族同为 AM-Xxx 结构），GitHub 账号也已被注册，受影响的只是产品名，文件名 `am_vision.dll` 无冲突；产品线名 Applied Machine Vision 需调整（美国两家同名公司，且是通用短语），简称 AMV 只宜内部使用，标语与一家英国集成商的页面标题仅大小写不同。官方商标库未查成，「未检出注册商标」只到搜索引擎一层，正式启用前须人工查中国商标网与 USPTO。证据与边界见[查重记录](verification/sdk-name-collision-20261202.md)。决策人 2026-12-02 同日同意调整方向：AM-Capture 照用；AM-Vision 只保留为 DLL 文件名（`am_vision.dll` 不变），产品名另取；产品线名与标语更换，简称只在内部使用。第二轮查重后决策人同日选定：产品线 Applied Machine Perception、推理 SDK AM-Percept（备选与出局名单见查重记录）。落地前公开名称与文件名保持现状；官方商标库人工核查是正式启用的前置。
- **DLL 统一版（未排期）**：DLL 线功能补齐后的统一切换版本，编号高于 0.8.7（v0.8.7 为不带改名的 Windows 修复版，见下方发版条目）；下游需要而 DLL 线缺的能力按需经 C ABI 合同补进（C 接口合同先行）；命名变更（AM-Capture、AM-Percept）随该版一并落地，公开查重已做，正式启用前完成官方商标库人工核查（见上方「名称查重结论」）。该版落地前公开文档的产品名与文件名保持现状。

v0.8.6 发版（2026-12-02，决策人令「发下一个正式版、不带改名」）：主干线正式版，v0.8.4 之后第一个附 Windows 二进制的发布版（C ABI 1.9/65545，接口与 v0.8.4 声明一致、其后未增未改）。内容＝v0.8.4＋U3-C `amc_frame_encode_gpu` 实现＋`amc_frame_encode` NV12 紧密 pitch 误拒修复＋执行池丢唤醒修复（与维护版 v0.8.5 同一修复）＋两个 DLL 的 Windows 文件属性。发版门读数、制品核对与如实边界见[验证记录](verification/sdk-v086-release-20261202.md)与[交付状态](RELEASE_STATUS.md) v0.8.6 快照。名称查重（启用改名的前置）同日完成，结论见上方命名定案条目的「名称查重结论」。

v0.8.7 发版（2026-12-03，决策人批准出一个修复版）：主干线修复版，v0.8.6 之后的发布版（C ABI 1.9/65545 不变，三个 C 头文件自 v0.8.6 以来零改动，导出与布局不变）。内容＝Windows 卸载泄漏修复＋Windows 上运行库组件依赖从运行库目录解析（需 Windows 8 / Server 2012 及以上）＋FILE 源读回不再丢首包；其余为跨平台适配（Linux x86_64、Linux ARM64、安卓 arm64）的代码、合同文字、测试脚本与文档（Windows x64 的返回码、行为与对外文本不变的部分）及绑定源码更新（按平台取库名、装载可移植）。本版只发布 Windows x64 二进制；Linux 与安卓的二进制随之后的正式版本发布。发版门读数、制品核对与如实边界见[验证记录](verification/sdk-v087-release-20261203.md)与[交付状态](RELEASE_STATUS.md) v0.8.7 快照。
