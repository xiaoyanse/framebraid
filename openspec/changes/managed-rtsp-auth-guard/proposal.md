# managed-rtsp-auth-guard 立项（修订版：无补丁主方案）

门禁等级：L3（SDK↔宿主公开选择加入接口＋凭据错误处理语义变更；无数据库迁移、无硬件协议、**不动运行库二进制**）。要件：合同先行过生成器与冻结检查、关键路径单测先红后绿、合成回环真实装配集成验证、代码取证（真实退出码）、4.4 等强度验收留证。

## Why

下游宿主出现：相机密码填错时被自动重试，直到相机账号被锁定。两侧静态结论一致——原生 401、现有 AUTH_WAITING／503、探测的认证失败，都不是「这次请求确实带了凭据且被明确拒绝」的证据。本仓现状把一切 401/403 映成 `IoError::Auth` 后立即当作最终认证失败处理（证据链见 design.md 第 1 节，行号已按主干 `7ec15a6` 于 2026-12-08 重核）。「provider 返回相同内容＋更高版本号仍重连」的空转循环已随请求 #54（提交 `d0870b9`，2026-12-08 合入主干，随 v0.9.0 发布）止住；但提供方每次返回不同内容、宿主反复提交错误凭据时 SDK 仍逐次重连，每轮打开含多次带凭据 401 重试，相机侧失败计数持续累积直至锁号。决策人 2026-12-08 晚放行本方案立项并实施（方案评审→实施→三平台验证→合并主干）。

下游 2026-12-08 回执改向：现场实际部署运行库为 BtbN 预编译件（同 commit 303510f9d1、win64-lgpl-shared、哈希钉死），任何运行库补丁都触发其高成本换装流程——下游正式请求优先「不动运行库」路径。经锁定源码核实（design.md 第 2、4 节）：RTSP 401 经 `ff_rtsp_averror` 映射为 `AVERROR_HTTP_UNAUTHORIZED`，是 `avformat_open_input` 返回值里的独立结构化错误码（与 403 数值可分），本仓 `sdk_io/rtsp.rs:57` 已正确映射——**返回码分类＋SDK 侧锁存可以满足防锁号判据的绝大部分**，本版以此为唯一实施主方案；运行库补丁方案降级为附录 A 备选（保留全部查证，启用条件明确）。

## What Changes

- **返回码终态判定（纯 SDK）**：`IoError::Auth` 细化为 401/403 子类；STRICT 源在打开（源订阅与流探测两入口）失败返回 `AVERROR_HTTP_UNAUTHORIZED` 且本次注入了非空凭据时锁存凭据终态——该凭据代不再发起任何连接。403 默认不锁存（独立可观测）；宿主以 `AM_AUTH_GUARD_FORBIDDEN_FINAL` 标志（只可与 STRICT 组合）显式选择加入时 403 计入终态。空凭据、超时、网络类、取消不进入终态。
- **SDK 侧锁存与恢复**：终态按源身份/配置代/凭据代（SessionStamp）原子锁存，旧代迟到证据丢弃；仅显式新凭据代恢复（同凭据重提交亦构成新代＝一次重试机会，即窄缺口的恢复路径）。既有 AUTH_WAITING 状态复用，新增专用事件枚举 `AM_EVENT_AUTH_REJECTED` 与固定原因串，不依赖粘滞最近错误。
- **凭据空转防护已随 #54 落地**：「provider 返回更高版本号但内容与上次失败相同」已按合同 §2.2 的 B13 语义实现为无效更新——停留 AUTH_WAITING、不重连、上报 `camera.credentialUnchanged`（提交 `d0870b9`，2026-12-08；实现 `credentials.rs:332-341`、上报 `:357-370`，回归用例 `credentials_tests.rs:76-105`）。本变更不重实现，只保留回归用例（用例 15），终态锁存在其上叠加。
- **公开接口（兼容新增，ABI 次版本 2.2，`AM_ABI_VERSION`=131074）**：`am_auth_guard_e`＝`AM_AUTH_GUARD_OFF=0`（默认，行为与现状完全一致）、`AM_AUTH_GUARD_STRICT=1`、`AM_AUTH_GUARD_FORBIDDEN_FINAL=2`（标志位：403 也计入终态；只可与 STRICT 组合，合法取值 0／1／3，单独 2 按既有描述校验拒绝）；`am_source_desc_s` **末尾**追加 `uint64_t auth_guard;`（落在 `reserved[4]` 之后、偏移 64——旧结构 64 字节，新大小 72，旧调用方 struct_size=64 读不到、按关闭态）；`am_probe_request_s` 同为 `uint64_t`（偏移 32，旧大小 32、新大小 40）。协商规则写进合同：旧结构大小的调用方一律按关闭态，新库不得因其未提供该字段而拒绝。`auth_guard` 非 0 **只对 RTSP 流源有效**；FILE／ISAPI／MJPEG 等范围外源类型非 0 一律按无效参数拒绝（与 FILE 禁用凭据同款——静默忽略会让宿主误以为保护生效），DEVICE_REF 按解析后地址方案判定；探测请求守卫非 0 且候选含非 RTSP 地址时整次请求拒绝。事件枚举尾追加；新固定原因串两条（`camera.credentialsRejectedFinal`、`camera.authForbidden`）；不改动既有字段布局、错误语义、DLL 与导出名；**无需运行库能力探测**（STRICT 对任何过装载版本门的运行库可用，含下游 BtbN 件，零换装）。冻结链登记一轮（轮次编号由落地批次按既有链式机制核对后填，不写死）。
- **Rust 侧结构化错误（下游要求，2026-12-08 已裁决）**：`am-camera` 的 `open_input` 一族与打开失败分类改为带类别枚举的结构化错误（Auth401／Auth403／Timeout／Network／Cancelled／Unsupported／Invalid 等，401 与 403 分立），字符串文案经 `Display` 保留现值、现有调用方零改动渐进迁移；`AUTH_MARKERS` 文本匹配路径保留并标注为过渡。不承诺 Rust API 长期稳定（交付合同只有两个 DLL），接入文档写明过渡期便利。
- **等强度验收**：「SDK 判据至少不弱于宿主兜底」入验收——错误密码的带凭据发送总数不多于宿主「串含 401 即停」兜底口径（单轮 open 固定上限），终态后零新增发送（合成服务器计数断言）；下游以此为据撤除其文本兜底。
- **已核窄缺口（如实登记不掩盖）**：未支持认证方案（NTLM 等）的 401（凭据未发送而误锁）、Digest stale 风暴 401、CSeq 配对不可证——三项误判代价均为停流等新代（一次显式重提交即恢复），行为在用例 4/5 中钉死；是否值得为三项走补丁由附录 A 启用条件裁决。
- **范围边界**：首版只覆盖 SDK 托管的原生 RTSP over TCP（源订阅与流探测共享打开路径）；ISAPI/MJPEG 明文 HTTP、独立 RTSP 读源、FILE 源不改。验证范围三平台：Windows x64 门清单（本仓解码档＋编码档）、Linux x86_64 容器 37 门、Linux ARM64 设备 37 门；设备实测按既有授权口径（登录用户家目录专用目录、不用 root、不改系统设置、无界面、批后清理回报）。凭据代际、共用拒绝闸与全部消费出口归宿主。

## Capabilities

### New Capabilities

- `managed-rtsp-auth-guard`: 受管 RTSP 认证守卫（无补丁）——返回码终态判定、凭据代锁存与恢复、零新增认证发送、公开选择加入接口、与宿主兜底的等强度验收、合成回环验证；运行库补丁为附录备选。

## Impact

影响 `docs/design/dual-dll-abi.md` 与 `-types.md`（§2.2/§2.4/§7 与附录：头版本记录 ABI 2.2 段、§2.2 受管认证守卫段、§2.4 守卫字段段与状态机 AUTH_WAITING 触发、§2.9 事件枚举与事件表、§7.2 固定原因串两行、附录 `am_auth_guard_e` 枚举与两结构尾部 `uint64_t auth_guard` 字段及协商/适用范围规则——逐处清单见 design.md 第 6 节）、`sdk/abi/constants.json`、四个生成器与 C 头/Rust/Python/C# 绑定、`crates/am-camera`（`sdk_io/rtsp.rs` 返回码子类化）、`crates/camera-ffi`（hub/probe/事件/锁存与恢复钩；凭据空转防护已随 #54 落地，credentials 侧只加锁存清钩）、`sdk/INTEGRATION.md`、双语 README、`docs/SUPPORT.md`、`CHANGELOG.md` Unreleased、`docs/RELEASE_STATUS.md`。**运行库、构建脚本、第三方材料与许可闭包零改动**。默认关闭时非受管路径行为零变化；既有用例读数不变。
