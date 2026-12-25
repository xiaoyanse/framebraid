# Tasks（修订版：无补丁主方案）

> 本 change 等级：L3（SDK↔宿主公开选择加入接口＋凭据错误处理语义变更；无数据库迁移；**运行库零改动**）。门禁要件：合同先行并过生成器与冻结检查、关键路径单测先红后绿、合成回环真实装配集成验证、代码取证（真实退出码）、4.4 等强度验收留证。
>
> 分批与退出门见 design.md 第 9 节。运行库补丁方案为附录 A 备选，其任务不在本清单（启用时另立任务书）。

## 1. 合同与规格先行（批 1）

- [x] `docs/design/dual-dll-abi.md` 与 `-types.md` 按 design.md 第 6 节合同改动清单逐处落地；ABI 次版本 **2.2**（`sdk/abi/constants.json` `abiMinor` 1→2，`AM_ABI_VERSION` 131073→**131074**；RKNN 合同批已占 2.1）。（2026-12-08 批 1 完成：合同两文档逐处落地，`constants.json` 改毕）
- [x] 四个生成器真跑＋`--check`（顺序：`generate-abi.mjs` → `generate-python-abi.mjs` → `generate-csharp-types.py`——C# 生成器 import 生成的 Python 绑定，必须在其后跑；`generate-rust-abi.mjs` 依赖 rustfmt）；生成物核对：`auth_guard` 字段（`uint64_t`：源描述偏移 64／旧大小 64／新大小 72，探测请求偏移 32／旧大小 32／新大小 40）、`am_auth_guard_e` 三值、`AM_EVENT_AUTH_REJECTED` 尾部追加、`AM_ABI_VERSION`=131074。（2026-12-08 批 1 完成：四生成器真跑＋`--check` 真实退出码全 0；布局经 gcc 探针实测，基线复用机制同批补类型签名——类型变更不再沿用旧条目）
- [x] ABI 冻结链登记：先把现活动冻结件 `sdk/abi/freeze-v1.json`（r21 原字节）归档进 `sdk/abi/history/`，再按 `scripts/sdk/freeze-abi.mjs` 既有链式机制推进 id／`abiVersion`=131074／`previousFreezeSha256` 指针（轮次编号核对后填），重跑生成冻结件并 `--check`；禁止为过检查盲目重算哈希。（2026-12-08 批 1 完成：r21 原字节归档 `sdk/abi/history/freeze-v2.1-r21.json`（逐字节核同），r22 出件，`--check` 通过；受控源指纹按最终态登记）
- [x] OpenSpec：本 change 四件入 `openspec/changes/managed-rtsp-auth-guard/`，`openspec validate managed-rtsp-auth-guard --strict` 通过（本机 openspec 2.3.0）。（2026-12-08 批 1 完成：四件入仓，`--strict` 校验通过）

## 2. SDK 接线（批 2）

- [x] `sdk_io/rtsp.rs`：`IoError::Auth` 细化为 401/403 子类（内部类型），映射点与既有消费端行为核对（先红后绿）。（2026-12-08 批 2a 完成：401/403 返回码分立，提交 `d73f36d`）
- [x] STRICT 判定：源描述/探测请求的 `auth_guard` 字段读取（`uint64_t`；旧结构大小按关闭态、新库不得拒绝旧大小调用方；合法值 0／1／3，单独 2 按既有描述校验拒绝；非 0 只对 RTSP 流源有效，FILE／ISAPI／MJPEG 等范围外源类型非 0 按无效参数拒绝，DEVICE_REF 按解析后地址方案判定，探测请求候选含非 RTSP 地址且守卫非 0 整次拒绝）；凭据注入自查（非空）与空凭据排除；403 分流（默认不锁存，`FORBIDDEN_FINAL` 标志开启计入终态）；终态判定产出到 camera-ffi 层。（2026-12-08 批 2b 完成：STRICT 判定与范围外拒绝落地，提交 `c2f55f8`）
- [x] `camera-ffi`：终态锁存（SessionStamp 原子比对、旧代丢弃）、恢复挂钩（replace/invalidate 清锁存，同凭据重提交＝新代一次重试）、`AM_EVENT_AUTH_REJECTED` 事件与固定原因串、hub 与 probe 两入口对已锁凭据代的连接拦截。（2026-12-08 批 2b 完成：锁存/恢复/事件/两入口拦截落地，提交 `c2f55f8`）
- [x] Rust 侧结构化错误（design §4.5，下游要求 2026-12-08 已裁决）：`open_input` 一族与 `classify_open_failure` 改带类别枚举（Auth401／Auth403／Timeout／Network／Cancelled／Unsupported／Invalid，401 与 403 分立）；字符串文案经 `Display` 保留现值；`AUTH_MARKERS` 文本匹配路径保留并标注过渡（先红后绿）。（2026-12-08 批 2a 完成：结构化打开错误落地、文案经 `Display` 保留，提交 `d73f36d`）
- [x] 凭据空转防护回归保护：#54（`d0870b9`）已落地相同内容无效更新与 `camera.credentialUnchanged`（`credentials.rs:332-341、:357-370`，用例 `credentials_tests.rs:76-105`）——本批不重实现，STRICT 接线不破坏其行为（用例 15 保持绿）。（2026-12-08 接线随批 2b 提交 `c2f55f8`；用例 15 两口径（STRICT/OFF）端到端回归实测保持绿，见验证记录 §5）
- [x] 单测：用例 1～3、6～7、9～11、13～14、16 先红后绿，用例 15 回归保持绿（合成回环桩）；cargo fmt、clippy 受影响面零告警。（2026-12-08 批 2b 完成：单测先红后绿，提交 `c2f55f8`；Linux 持续集成两例失败暴露注入终态与在途连接上报竞态及凭据缓冲提前释放，修正提交 `d275c1d`；fmt/clippy 退出码 0 见验证记录 §6）

## 3. 集成验证与文档（批 3）

- [x] 合成回环相机基建扩展（摘要认证＋NTLM 质询脚本＋stale 质询脚本、带凭据请求计数器、只计数不记录认证材料）；用例 1～16 全绿。（2026-12-09 完成：复跑 16 条全绿——真实运行库、单线程、退出码 0、全程 64 秒；读数见 `docs/verification/managed-rtsp-auth-guard-20261209.md` §5/§7 与端到端复跑日志。此前拆解臂失败经排障定性为夹具强引用钉住上下文（非产品缺陷，v0.9.0 不受影响），随批修正）
- [x] 等强度验收（design §4.4）：错误密码场景带凭据发送总数与宿主兜底口径对比断言，服务器侧计数留证入验证记录（下游撤兜底依据）。（2026-12-09 完成：STRICT 错误密码单轮 open 带凭据发送总数实测钉值 1（三次独立实测＋用例 2 断言钉死）、终态后零新增（用例 2/4/5/8/9/10/11/13 观察窗口断言），依据与读数见验证记录 §4/§5）
- [x] 三平台门清单：Windows x64（本仓解码档与编码档各一轮受影响测试，运行库零改动无重出门）、Linux x86_64 容器 37 门、Linux ARM64 设备 37 门（设备按既有授权口径：登录用户家目录专用目录、不用 root、不改系统设置、无界面、批后清理回报）；真实退出码登记（重定向取码，禁管道吃码）。（2026-12-09 Windows x64 与 Linux x86_64 终版完成：受验提交 `3e32a73`（含竞态修复，红→绿与稳定性轮次见验证记录 §8）——Windows 37 门 37/37 首跑全绿＋终版全表（工作区 721 过、版本门 ABI 读回 131074、端到端 3 轮各 16/16），Linux x86_64 37/37（65 计时门安静窗复跑 0）＋端到端 5 轮各 16/16；逐项读数见验证记录 §9 与证据 `.local/evidence/managed-auth-guard-20261209/{windows,linux-x64}-3e32a73/`）
- [x] Linux ARM64 设备 37 门（Jetson Orin）：37/37 逐门退出码 0（`65-baseline-decode` 计时读数按参考值记）；工作区 19 套件 605 过／0 败；端到端 3 轮各 16/16（用例 13 三轮全过）；发布库构建与导出、源码包两侧哈希、首轮三处脚性问题修正判据未放宽——读数见证据 `.local/evidence/managed-auth-guard-20261209/linux-arm64-3e32a73/`（`README.md`）与验证记录 §9。（2026-12-09 完成）
- [x] 文档同步：`sdk/INTEGRATION.md`（STRICT 接入与事件消费指引、撤兜底条件）、双语 README、`docs/SUPPORT.md`、`CHANGELOG.md` Unreleased（绑定实现提交）、`docs/RELEASE_STATUS.md`（各平台实测/未测如实；窄缺口如实登记）。（2026-12-09 批 3b 完成：另含 MIGRATION 2.1→2.2 双节、验证记录入仓、RELEASE_CHECKLIST 日期笔误更正；改动在工作树未提交，随收编批核）
- [x] OFF 路径与范围外路径（ISAPI/MJPEG/独立读源/FILE）对照读数不变。（2026-12-09 完成：三平台 37 门清单在受验提交 `3e32a73` 上逐门退出码全 0（读数见验证记录 §9 与证据 `windows-3e32a73`／`linux-x64-3e32a73`／`linux-arm64-3e32a73`），其中既有门即范围外路径的对照读数——ISAPI 抓取（25-camera-capture）、MJPEG 场景（64-scenario-mjpeg）、FILE 读取（22-decoder、40-capture-storage）、独立读源与传输（28-camera-transport、29-rtsp-reconfigure）；另守卫单测 `guard_off_keeps_closed_mode_readings_for_401_and_403`（`auth_guard_tests.rs:893`）与端到端用例 10 钉死关闭态 401/403 读数一致。未新测任何用例，全部为既有门与既有用例的证据归位）

## 附录 A 备选任务（不在本批，启用时另立）

- 运行库补丁成文与构建脚本扩展（--profile/--patch/双清单核对/build-record）；两档重出与符号留证；守卫会话装载与绑定；poll 消费；补丁档全用例＋附录专项（stale 排除、未支持方案不误锁、CSeq 配对）；许可材料与 RUNTIME-LICENSING「受控补丁」小节。

## 裁决记录（主线程 2026-12-08（立项评审）；决策人 2026-12-08 晚放行实施：方案评审→实施→三平台验证→合并主干）

1. ABI 次版本定 **2.2**（`AM_ABI_VERSION`=131074）；RKNN 合同批已占 2.1。冻结链登记一轮，轮次编号由落地批次核对后填，不写死。
2. `am_auth_guard_e`＝`AM_AUTH_GUARD_OFF=0`（默认，行为与现状完全一致）／`AM_AUTH_GUARD_STRICT=1`／`AM_AUTH_GUARD_FORBIDDEN_FINAL=2`（标志位：403 也计入终态；只可与 STRICT 组合，合法取值 0／1／3，单独 2 按既有描述校验拒绝）。默认 403 不锁存。`am_source_desc_s` 与 `am_probe_request_s` 两结构均在末尾追加 `uint64_t auth_guard;`（2026-12-08 晚布局返工裁决，见下方补充）。
3. 凭据空转防护（相同内容不再重连、上报 `camera.credentialUnchanged`）已随请求 #54（提交 `d0870b9`，v0.9.0 发布）合入主干——不再列为本变更任务，只保留回归用例（用例 15）。
4. Rust 侧结构化错误列入批 2（下游要求 2026-12-08 已裁决）：`open_input` 一族与失败分类改带类别枚举、401/403 分立、`Display` 保文案、`AUTH_MARKERS` 标注过渡；不承诺 Rust API 长期稳定，接入文档写明过渡期便利。
5. 验证范围为三平台：Windows x64 门清单（解码档＋编码档）、Linux x86_64 容器 37 门、Linux ARM64 设备 37 门；设备实测按既有授权口径。
6. design.md 代码事实行号已按主干 `7ec15a6`（2026-12-08）逐个重核更新；FFmpeg 源码侧行号（第 2 节）不动。
7. 分批保持三批（合同与规格→SDK 接线→集成验证与文档）；批 2 不再含止血项。
8. 修订完成后对六份文稿做工具名与署名残留检索，须零命中。

### 补充裁决（主线程 2026-12-08 晚，放行实施后第二轮）

- **布局返工**：首版把 `auth_guard` 放在 `am_source_desc_t` 偏移 60——那是旧结构（64 字节）的尾部对齐垫片位，新结构大小仍 64、新旧调用方 struct_size 同值，`read_versioned(previous=64)` 也分不出来，旧调用方的对齐字节会被当字段读入。改定：两结构字段均为 **`uint64_t`**——`am_source_desc_s` 落 `reserved[4]` 之后（偏移 64，新大小 72）；`am_probe_request_s` 偏移 32（旧大小 32、新大小 40）。协商规则写进合同：旧结构大小的调用方一律按关闭态，新库不得因其未提供该字段而拒绝。
- **范围外源类型拒绝**：`auth_guard` 非 0 只对 RTSP 流源有效；FILE、ISAPI、MJPEG 等范围外源类型非 0 一律按无效参数拒绝（与 FILE 禁用凭据同款——静默忽略会让宿主误以为保护生效）；探测请求带非 0 守卫而候选含非 RTSP 地址时整次请求按无效参数拒绝；DEVICE_REF 按宿主解析后的地址方案判定。
- 关闭态对照用例把 403 读数一并钉上（今天 403 与 401 同走 AUTH_WAITING＋`auth_failed`）。
