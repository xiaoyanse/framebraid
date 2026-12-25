# managed-rtsp-auth-guard 设计（修订版：无补丁主方案）

> **方案取向（2026-12-08 下游回执后改向）**：下游现场实际部署的运行库是 BtbN 预编译件（autobuild-2026-10-22-13-06，N-127941-g303510f9d1，win64-lgpl-shared），按哈希钉死；宿主只用解码与流复制。任何运行库补丁都触发其原生依赖换装流程（逐件哈希对账、版本戳拒载、装载自检），成本高——下游正式请求优先评估「不动运行库」的路径。本修订把**返回码终态（无补丁）**定为主方案；原补丁方案整体降级为附录 A（查证与设计保留，触发条件见附录 A 头部）。
>
> 范围输入不变：首版只覆盖 SDK 托管的原生 RTSP over TCP（源订阅与流探测共享打开路径），不改 ISAPI/MJPEG 明文 HTTP、独立 RTSP 读源（`crates/am-camera/src/media/rtsp.rs`）与 FILE 源。凭据代际、共用拒绝闸与全部消费出口归宿主。行号基于主干 `7ec15a6`（2026-12-08 重核）与锁定版 FFmpeg 源码 303510f9d1（下游 BtbN 件为同 commit 构建，认证路径行为一致；FFmpeg 源码侧行号以 2026-12-08 锁定版核实为准，本轮未动）。决策人 2026-12-08 晚放行立项并实施。

## 1. 事实基础一：SDK 侧放大路径（根因，代码证据）

凭据被拒后的完整链路：

1. **映射**：`avformat_open_input`/`av_read_frame` 返回码经 `Interrupt::result`（`crates/am-camera/src/media/sdk_io/rtsp.rs:52-61`）——`-825242872`（AVERROR_HTTP_UNAUTHORIZED）与 `-858797304`（AVERROR_HTTP_FORBIDDEN）同映 `IoError::Auth`。
2. **上报**：hub 重连循环把 `IoError::Auth` 报为 `AM_ERR_CAMERA_AUTH_FAILED`＋状态 `AM_SRC_AUTH_WAITING`＋原因 `camera.authenticationRejected`（`crates/camera-ffi/src/subscriptions/hub.rs:25-52`，Auth 分支 `hub.rs:440-447`）。
3. **联动取凭据**：状态变为 AUTH_WAITING 时 `SharedSource::report` 调 `credentials.auth_failed()`（`crates/camera-ffi/src/sources/mod.rs:137-148`，调用点 `:145`）。`auth_failed()`（`crates/camera-ffi/src/sources/credentials.rs:410-424`）清空当前 secret、`pending=provider.is_some()`（`:416`）、置 `require_new_version`（`:417`）——**立即**触发工作线程向宿主 provider 重新取凭据，并要求返回**更高版本号**（fetch 结果校验 `credentials.rs:317-318`：版本不升即拒绝）。
4. **重连驱动**：fetch 成功即 `credentials_ready()`（`mod.rs:184-213`）——报 CONNECTING、`hub.credentials_changed()`（revision+1，`hub.rs:246-248`）。hub 的 Auth 等待循环只等 revision 变化（`hub.rs:440-447`），变化后回到循环顶部取到新 secret 立刻重连（`hub.rs:336-342、373-381`）。
5. **附带放大**：`changed()`（`mod.rs:214-231`）每轮清探测缓存（`probe::invalidate`，`:215`）并递增 generation（`:217`）；探测每次调用都按 `cache.identity(&secret)` 重新打开连接（`crates/camera-ffi/src/probe.rs:153、245`）。

**推演结论（有代码证据；含 2026-12-08 后现状）**：凭据提供方模式下，宿主 fetch 每次返回更高版本号（即使密码内容相同或同样错误），SDK 就循环「401 → AUTH_WAITING → fetch → revision 变 → 重连」，周期内一次 `avformat_open_input` 含 OPTIONS 与 DESCRIBE 各一次带凭据 401 重试。其中「内容相同仍重连」的空转分支已由请求 #54（提交 `d0870b9`，2026-12-08 合入主干，随 v0.9.0 发布）止住：相同内容＋更高版本号判为无效更新，不写 secret、不触发 `credentials_ready()`（`credentials.rs:332-341`，上报 `:357-370`）；**剩余锁号路径＝提供方每次返回不同内容（凭据表轮换、宿主反复改错）或宿主反复显式提交错误凭据——每一新凭据代仍逐次重连、逐次累积相机侧失败计数**。fetch 失败时不循环（`mod.rs:123-150` 仅状态变化时触发，`:127-129`）。静态凭据（无 provider）不循环（`credentials.rs:416`，`pending=provider.is_some()`）。

**与合同差距**：合同 §2.2 已声称「不沿旧凭据风暴重试（B13）」（相同内容无效更新部分已随 #54 落地并写入合同，`dual-dll-abi.md:271`）、§2.4 已定义「最终认证失败=凭据被明确拒绝且重试耗尽；正常 Digest challenge 不算」——实现仍把一切 401/403 当最终失败，无返回码级终态闸与凭据代锁存。本设计把剩余差距补齐到合同语义。

## 2. 事实基础二：锁定版 FFmpeg（303510f9d1）认证流

行号均在 `E:\dev\01-active\014-framebraid\.local\build\rt-rebuild-20261207-092819\source\FFmpeg-303510f9d1\`。

- **凭据入口**：SDK 把用户名密码写入 URL（`rtsp.rs:152-163`）→ `ff_rtsp_connect` 经 `av_url_split` 提取到 `rt->auth`（`libavformat/rtsp.c:1983-1998`）。
- **授权头组装**：`ff_rtsp_send_cmd_with_content_async`（`rtsp.c:1472-1527`）——`rtsp.c:1497-1502` 在 `rt->auth[0]` 非空时调 `ff_http_auth_create_response` 附加 Authorization；`auth_type==NONE`（尚未收到挑战或挑战方案未识别）返回 NULL 不加头（`httpauth.c:257-266`）；调用即清 stale（`httpauth.c:262-264`）。发送 `ffurl_write` 返回值被忽略（`rtsp.c:1516`）。
- **同步命令 401 重试**：`ff_rtsp_send_cmd_with_content`（`rtsp.c:1561-1598`）——`rtsp.c:1584-1587`：401 且（发送前 `cur_auth_type==NONE` 或 `auth_state.stale`）且收到挑战后 `auth_type != NONE` 且 `attempts < 2` → 重发。**同一命令最多两次发送**；OPTIONS（`rtsp.c:2193-2197`）与 DESCRIBE（`libavformat/rtspdec.c:754-757`）都走此路径。
- **挑战解析只认 Basic/Digest**：`ff_http_auth_handle_header`（`httpauth.c:100-126`）仅匹配 `Basic `/`Digest ` 前缀（:105、:111）；NTLM/Negotiate 等未识别方案使 `auth_type` 保持 NONE → retry 条件不满足 → 401 直接浮出，**凭据从未被发送**。Digest 质询 `stale=true` → `state->stale=1`（`httpauth.c:120-121`）。
- **401→错误码（数值独立、结构化）**：`ff_rtsp_averror` → `ff_http_averror`（`libavformat/rtspcodes.h:144-147`；`libavformat/http.h:120-136`）——401→`AVERROR_HTTP_UNAUTHORIZED`、403→`AVERROR_HTTP_FORBIDDEN`（`libavutil/error.h:79-80`，FFERRTAG(0xF8,'4','0','1'/'3')，验算 -825242872/-858797304）；其余 4xx→OTHER_4XX、5xx→SERVER_ERROR。**401 与 403 在返回码层面天然可分**；SDK 映射（`rtsp.rs:57`）正确。
- **响应配对**：CSeq 不匹配只告警仍当本次响应（`rtsp.c:1378-1393`）。
- **读流期 401 不浮出**：`parse_rtsp_message`（`rtsp.c:2284-2305`）读 reply 后只看 `rt->state`，`status_code` 无人检查（原生自注释 `/* XXX: parse message */`）——keepalive 的 401 被静默吞掉；会话失效表现为 RTP 停流→`AVERROR(ETIMEDOUT)`（`rtsp.c:2378-2379`）或连接错误，**不是 401**。
- **打开失败无收尾重发**：`ff_rtsp_connect` 的 fail 标签只 `ff_rtsp_close_streams`＋`ff_rtsp_close_connections`（`rtsp.c:2250-2254`），不发 TEARDOWN；TEARDOWN 仅在成功打开后的 `rtsp_read_close`（`rtspdec.c:65-89`）发出。**终态判定只出现在 open 失败后，彼时无连接存在——「收尾不能重发」无补丁下自然满足**。
- **异步保活**：`rtspdec.c:1064-1080`——距上次命令 ≥`rt->timeout/2` 或 stale 时发 `GET_PARAMETER`/`OPTIONS`（带凭据头、不等回复、不重试）；其 401 响应即上述被吞路径。
- 下游指认的 1497–1502（授权头进入请求）与 1573–1587（401 后重发判定）确认正确。

## 3. 事实基础三：本仓运行库装载、构建与许可现状

- **装载校验**：`crates/am-camera/src/media/ffmpeg_lib.rs:449-471` 只核常规符号存在性与五个组件主版本；句柄 `forget` 常驻（`ffmpeg_lib.rs:559-562`）。
- **日志静默**：`quiet.rs:19-21` 仅调 `av_log_set_level`，不装回调——设计遵循同一约束，不依赖原生日志。
- **打开选项**：`open_options.rs:15-22` 固定六项；`rtsp.rs:205-237` 已有 dict 路径。
- **构建脚本**：`scripts/sdk/build-ffmpeg-runtime.py`——`GPL_BUILD=True` 写死（:46）；续建逐文件核对原归档（:118-127）；无补丁入口。
- **许可义务**：`docs/RUNTIME-LICENSING.md:34`——LGPL「修改过须声明＋提供精确对应源码」；`sdk/third-party/materials-lock.json` sourceClosure 自认不完整。**现有 Windows 完整候选打包的材料对账障碍依旧，本设计不把它写成已解决**。无补丁主方案不动运行库二进制，本批不触发上述义务与障碍。
- **下游部署事实（改向依据）**：下游运行库为 BtbN 预编译件（同 commit 303510f9d1、win64-lgpl-shared、哈希钉死）；其换装流程（逐件哈希对账、版本戳拒载、装载自检）对补丁件成本高。
- **次版本占用（2026-12-08 核）**：RKNN 合同批已按次版本 2.1＝131073 落地（`sdk/abi/constants.json` 现值 `abiMinor=1`；冻结 r21 见 `add-rk3588-npu-backend/tasks.md:7、:9`，活动冻结件 `sdk/abi/freeze-v1.json` 现值 id `am-sdk-cabi-2.1-resident-r21`，`freeze-abi.mjs:32、36`）。本变更定为 **2.2＝131074**，冻结链在其后登记一轮（轮次编号落地时核对后填）。

## 4. 主方案：返回码终态（无补丁）

### 4.1 判定规则

STRICT 源在打开（源订阅与流探测两入口）失败时，满足以下全部才锁存凭据终态：

1. **结构化明确拒绝**：`avformat_open_input` 返回 `AVERROR_HTTP_UNAUTHORIZED`（-825242872）。`IoError::Auth` 细化携带状态子类（401/403，见 4.3），不经文本解析。
2. **凭据确已注入**：本次打开 URL 注入了非空凭据（SDK 侧自查，`sdk_io/rtsp.rs:152-163` 注入路径，`set_username` :157、`set_password` :160）。用户名与密码皆空 → 视为凭据未有效提供，按 `camera.credentialRequired` 类处理，不锁存。
3. **重试预算已耗尽**：FFmpeg 同步命令 `attempts < 2`（`rtsp.c:1582-1587`）保证浮出的 401 必是「挑战—重发—再拒」后的最终响应；Basic/Digest 场景下该前一次请求必带凭据（挑战已解析 `auth_type != NONE` 且 `rt->auth` 非空 → `create_response` 非 NULL）。此为代码路径必然性推证（无运行时证据，缺口见 4.2）。
4. **优先级排除**：interrupt/stop（`IoError::Closed`）与预算超时优先于返回码判定（`sdk_io/rtsp.rs:52-61`，`check()` 先于返回码匹配的现状顺序保留，`:53`）；超时/网络类错误不进入终态。
5. **403 默认不锁存**：`AVERROR_HTTP_FORBIDDEN`（-858797304）语义为「已认证但禁止」，独立子类上报（可观测），默认不驱动终态；宿主以 `AM_AUTH_GUARD_FORBIDDEN_FINAL=2` 标志（只可与 STRICT 组合，合法取值 0／1／3，单独 2 按既有描述校验拒绝）显式选择加入时 403 同口径计入终态（2026-12-08 裁决）。

锁存后：该凭据代不再发起任何连接（hub 与 probe 两入口同构拦截）；单轮即终态、**零确认轮**（见 4.4）。恢复见第 5 节。

### 4.2 判据满足度与窄缺口

| 共同判据 | 无补丁路径 | 说明 |
|---|---|---|
| 明确拒绝且结构化可判 | 满足 | 401/403 返回码数值独立（§2） |
| 凭据已随请求提供 | 满足（前提自查） | SDK 恒注入凭据；空凭据排除 |
| 拒绝为最终响应（非挑战中间态） | 满足 | `attempts<2` 必然性 |
| 代际配对、旧代迟到不影响新代 | 满足 | SDK 侧 SessionStamp 锁存（第 5 节） |
| 零新增认证发送（终态后） | 满足 | 终态即停重连；open 失败路径无 TEARDOWN（§2）；读流期 401 不浮出故无读流期终态与收尾重发问题 |
| stale 排除 | **不满足** | stale 401 与凭据错 401 同码（§2；`httpauth.c:120-121`、`rtsp.c:1585`），无独立码或可读字段 |
| 已发凭据的运行时证据 | **部分** | Basic/Digest 下由代码路径必然性保证，但无法出示运行时证据；未支持方案（NTLM 等）下凭据**从未发送**却同码浮出（`httpauth.c:100-126` 只认 Basic/Digest → 不重试） |
| 响应与请求 CSeq 配对 | **不满足** | 原生错序号仅告警（`rtsp.c:1378-1393`），无补丁不可证 |

**窄缺口三项**：①未支持认证方案的 401（凭据未发送而误判，现场条件：NTLM/Negotiate-only 服务器，监控相机极罕见）；②Digest stale 风暴（nonce TTL 短于一次命令往返且连续两轮耗尽 attempts，罕见）；③恶意/异常服务器伪造错序号 401（低概率）。三项误判的代价一致：**停流等新凭据代**——宿主同凭据重提交即构成新代（`replace()` version+1）触发一次重试，若再 401 再锁；恢复成本一次显式操作。误判方向与漏判方向（锁号）相比安全得多。补丁方案（附录 A）可将三项缺口运行时证据化，启用条件见附录 A 头部。

### 4.3 IoError 细化

`IoError::Auth` 细化为携带状态子类（内部类型，不进公开合同）：`Auth{status: 401}` / `Auth{status: 403}`（或独立变体 `AuthRejected`/`AuthForbidden`）。hub 与 probe 消费端按子类分流：401 走终态判定，403 走可观测上报＋有限退避。既有 `IoError::Auth` 的其他消费点（`hub.rs:25-52` 映射）行为保持。

### 4.4 与宿主兜底的等强度验收（硬验收项）

下游现状：宿主按「错误串含 401 Unauthorized」停试兜底，并在 SDK 原生能力到位后撤除。**验收判据：SDK 判据至少不弱于宿主兜底**——

- 发送强度：STRICT 下错误密码的带凭据发送总数 **不多于** 宿主兜底场景（单轮 open 的固定上限：OPTIONS/DESCRIBE 各一次挑战重试，实测计数断言）；终态后零新增（服务器侧计数器验证）。
- 判定强度：结构化返回码（非文本匹配）、凭据注入前提、空凭据排除、代际锁存、恢复仅显式新代——各项均不低于「串含 401 即停」的兜底口径。

### 4.5 Rust 侧结构化错误（下游要求，2026-12-08 已裁决）

下游注册表拉流与预览管线两条路径直接调用 Rust `am-camera` 的 `open_input`（`crates/am-camera/src/media/rtsp.rs:293`，现返回 `Result<InputGuard, String>`）与 `classify_open_failure`（`crates/am-camera/src/media/h264/codec_probe.rs:41`，`AUTH_MARKERS` 文本匹配 `:43、:60`）——不经 C ABI，返回码子类化若只落 C 侧，这两条路径仍只能文本匹配。批 2 把失败分类落到 Rust 侧：`open_input` 一族与失败分类改为带类别枚举的结构化错误（Auth401／Auth403／Timeout／Network／Cancelled／Unsupported／Invalid 等，401 与 403 分立），字符串文案经 `Display` 保留现值（现有调用方零改动、渐进迁移）；H264 会话与编码探测路径同步接线。`AUTH_MARKERS` 文本匹配路径保留并标注为过渡，供迁移完成后清理。**边界：不承诺 Rust API 长期稳定**（交付合同只有两个 DLL，Rust 源码公开仅供参考，2026-12-02 交付定位）；`sdk/INTEGRATION.md` 写明该形态为过渡期便利，下游应在 DLL 线切换时迁到 C ABI。

## 5. SDK 侧锁存、恢复与放大缺陷处置

### 5.1 锁存（按代原子比对）

每源新增终态锁存 `{locked, lock_stamp(=SessionStamp{revision, generation, credentials}), locked_status, locked_at_ms}`。终态判定成立时：与当前 `SessionStamp`（`hub.rs:54-59` 现有三元组）原子比对——一致才锁存并进入 AUTH_WAITING；**stamp 不符（旧代迟到）直接丢弃**。锁存后 hub 与 probe 对该源该凭据代不再发起连接。

### 5.2 恢复

仅两条路径清锁存：`credentials.replace()`（`credentials.rs:174`，`amc_credentials_set/set_provider`，version+1）与 `invalidate()`（`credentials.rs:396`）——均为**显式新凭据代**；同凭据重提交也构成新代（重试一次的机会，即 4.2 窄缺口的恢复路径）。恢复后走既有 `credentials_ready()` 重连链路。provider fetch 失败仍停留 AUTH_WAITING（现状语义保留）。

### 5.3 事件与错误通道

状态复用 `AM_SRC_AUTH_WAITING`；新增事件枚举 `AM_EVENT_AUTH_REJECTED`（尾部追加）随状态事件发出，固定原因串 `camera.credentialsRejectedFinal`、fault=AUTH；机器判别=枚举值。数值错误码沿用既有 `AM_ERR_CAMERA_AUTH_FINAL_FAILED`；403 子类经固定原因 `camera.authForbidden` 可观测上报。不依赖粘滞最近错误：判定只消费结构化返回码与锁存态。

### 5.4 凭据空转防护（已随 #54 落地，本变更只保留回归）

「provider 返回更高版本号但内容与上次终态失败相同 → 无效更新，不写 secret、不触发 `credentials_ready()`，停留 AUTH_WAITING 并上报 `camera.credentialUnchanged`」已随请求 #54（提交 `d0870b9`，2026-12-08 合入主干，随 v0.9.0 发布）实现：被拒凭据摘要锁定与命中判定 `credentials.rs:332-341`，上报与状态保持 `:357-370`；合同语义已写入 `dual-dll-abi.md:271` 与 §7.2 表（`:1477`）；回归用例 `credentials_tests.rs:76-105`。本变更不重实现；用例 15 作回归保护，终态锁存叠加在其上（清锁钩挂 `replace()`/`invalidate()`，见 5.2）。

## 6. 对宿主的公开接口（兼容新增）

- **选择加入**：`am_source_desc_s` **末尾**（`reserved[4]` 之后，`dual-dll-abi-types.md:266-278`）追加 **`uint64_t auth_guard;`**——偏移 64（旧结构 64 字节止于 `reserved[4]`＋尾垫，`uint32` 落 60 会掉进垫片位、新旧大小同值不可分，2026-12-08 晚布局返工裁决），新大小 72；旧调用方 struct_size=64 读不到该字段、按关闭态。`am_probe_request_s` 同为 `uint64_t`（偏移 32；旧大小 32、新大小 40，`:328-333`）。`am_auth_guard_e`：`AM_AUTH_GUARD_OFF=0`（默认）、`AM_AUTH_GUARD_STRICT=1`、`AM_AUTH_GUARD_FORBIDDEN_FINAL=2`（标志位：403 也计入终态；只可与 STRICT 组合，合法取值 0／1／3，单独 2 按既有描述校验拒绝）。协商规则（写进合同）：旧结构大小的调用方一律按关闭态，新库不得因其未提供该字段而拒绝。**适用范围**：`auth_guard` 非 0 只对 RTSP 流源有效；FILE／ISAPI／MJPEG 等范围外源类型非 0 一律按无效参数拒绝（与 FILE 禁用凭据同款——静默忽略会让宿主误以为保护已生效），DEVICE_REF 按宿主解析后的地址方案判定；探测请求守卫非 0 且候选含非 RTSP 地址时整次请求按无效参数拒绝。
- **默认值与行为**：OFF=现状完全一致（401 语义与既有事件序列不变）。STRICT=本文全语义。**无需运行库能力探测**：`AVERROR_HTTP_*` 属 libavutil 公共错误码空间，装载版本门（主版本冻结）内映射链恒定；STRICT 对任何过装载门的运行库可用——含下游 BtbN 同 commit 件，零换装。
- **兼容新增处理（2026-12-08 晚定）**：ABI 次版本 **2.2**，`AM_ABI_VERSION`=**131074**（RKNN 合同批已占 2.1＝131073，`sdk/abi/constants.json` 现值 `abiMinor=1`）；冻结链在其后登记一轮，轮次编号按既有链式机制由落地批次核对后填。不改既有结构布局、错误语义、DLL 与导出名；`amc_*` 导出面零新增。
- **生命周期/线程/队列**：纯 SDK 行为，无新回调注册、无运行库交互；事件经既有事件通道（源工作线程）。
- **宿主职责**：收到 `AM_EVENT_AUTH_REJECTED` 后停用该凭据代；确认修正后经 `amc_credentials_set/provider` 提交新代（同凭据重提交亦可，构成一次重试机会）；SDK 原生能力验收后撤除其文本兜底（4.4 判据为验收依据）。
- **逐处合同改动清单（本 change 落地范围）**：主文件——头版本记录加 ABI 2.2 段、§2.2 追加受管认证守卫段（判定口径、窄缺口如实声明、宿主职责、生命周期/线程/队列）、§2.4 守卫字段段（`uint64_t`、协商规则、适用范围）与状态机 AUTH_WAITING 触发条件补 STRICT 终态判定、§2.9 事件枚举尾追加＋事件表加行、§7.2 固定原因串两行（`camera.credentialsRejectedFinal`、`camera.authForbidden`；`camera.credentialUnchanged` 为既有串仅引用）；附录——`am_auth_guard_e` 枚举定义、`am_source_desc_s`/`am_probe_request_s` 尾部 `uint64_t auth_guard` 字段。

## 7. 构建、分发与许可（本批）

无补丁主方案**不改动运行库二进制与构建配方**——本批不重出运行库、不新增补丁资产、不触发 LGPL「修改过须声明」义务与材料闭包变更。下游 BtbN 件按其既有钉死哈希继续使用。解码（LGPL）/编码（GPL）两档与跨平台档位的运行库工作全部移入附录 A 随补丁方案备用；`--profile decode` 参数化与 build-record 补丁标识等构建脚本扩展同属附录 A 交付物，本批不做。

## 8. 测试（合成回环相机）

扩展现有合成 RTSP 测试基建（`crates/am-camera/src/media/rtsp_tests.rs` / `sdk_io/tests.rs` 本地回环服务器）增加摘要认证：固定用户名/密码/nonce，对每个请求记录「是否含 Authorization」（**只计数与判定，不记录认证材料**），按脚本回放状态码。用例清单与判据：

| # | 场景 | 判据 |
|---|---|---|
| 1 | 正常挑战→认证成功出帧 | STRICT 与 OFF 行为一致；带凭据发送计数=预期（OPTIONS/DESCRIBE/SETUP/PLAY 各 1） |
| 2 | 错误密码（open 期终态） | 401 重试一次后 `AM_EVENT_AUTH_REJECTED`＋AUTH_WAITING 停留；观察窗口内服务器带凭据请求数不再增长；**总带凭据发送数 ≤ 宿主兜底口径**（4.4 等强度断言） |
| 3 | stale nonce 流（401+stale→重试→200） | 不产生终态；允许同一凭据 2 次带凭据发送；最终出帧（stale 正常自愈路径不误伤） |
| 4 | 连续 401+stale 直至耗尽 | **已知窄缺口**：STRICT 下会锁存（误判方向验证）——判据改为：锁存后零新增发送＋同凭据重提交（新代）触发恰好一次重试；文档标注此为窄缺口行为 |
| 5 | 仅 NTLM 挑战（未支持方案） | 同 4：窄缺口行为验证（锁存＋可恢复＋零新增发送）；OFF 模式走既有语义 |
| 6 | 服务器提前断连（发送后无响应） | 无终态；网络类错误 |
| 7 | 取消/关闭（打开中断、读流中断） | 无终态；关闭路径无新增带凭据发送 |
| 8 | 读流期会话失效（keepalive 401 后停流） | 表现为超时/断连而非 401；有限退避重连→新 open 轮拿终态；终态后零新增 |
| 9 | 并发两源＋凭据轮换 | 源 A 终态不影响源 B；旧代迟到（人为延迟投递）不锁新代；新凭据代自动恢复出帧 |
| 10 | OFF 行为不变 | 全链路与现状对照读数一致（含 401→AUTH_WAITING 既有事件序列与重连语义） |
| 11 | 403 | 默认：独立子类可观测上报、不锁存、有限退避；`FORBIDDEN_FINAL` 标志开启：403 同口径计入终态（锁存＋零新增发送） |
| 12 | 终态后 `amc_credentials_set` 新凭据 | 自动重连出帧 |
| 13 | 同凭据重提交 | 恰好一次重试机会（新代语义）；再 401 再锁 |
| 14 | probe 受管 | 探测在错误密码下不重复带凭据轮（凭据未变时缓存不失效） |
| 15 | 凭据空转防护回归（#54 已落地，防退化） | provider 返回更高版本号但内容与上次失败相同：停留 AUTH_WAITING、原因 `camera.credentialUnchanged`、零重连（OFF 模式同样验证；现成用例 `credentials_tests.rs:76-105`） |
| 16 | 空凭据 | 不锁存，按凭据未提供处理 |

用例 4/5 是对窄缺口的**行为锁定**（不是否认缺口，而是把误判方向的行为钉死为可恢复且零新增发送），防止未来改动悄悄恶化。

## 9. 分批实施与退出门

| 批 | 内容 | 退出门 |
|---|---|---|
| 1 合同与规格 | 合同逐处改动落地（清单见第 6 节）、ABI 次版本 2.2（131074）、生成链四件重跑＋检查、OpenSpec 入仓过 strict 校验、ABI 冻结轮转登记 | 生成检查退出码全 0；`openspec validate` 通过；冻结链完整 |
| 2 SDK 接线 | `IoError::Auth` 子类化；STRICT 判定（凭据注入自查＋空凭据排除＋403 分流＋`FORBIDDEN_FINAL` 标志）；锁存/恢复；事件与原因串；probe 接线；Rust `open_input` 一族结构化错误（4.5，401/403 分立、Display 保文案、`AUTH_MARKERS` 标注过渡） | 用例 1～3、6～7、9～11、13～14、16 单测先红后绿；用例 15 为 #54 已落地行为回归（应保持绿）；cargo fmt/clippy 受影响面零告警 |
| 3 集成验证与文档 | 合成回环全用例（1～16）；三平台门清单：Windows x64（本仓解码档＋编码档各一轮受影响测试，运行库零改动故无重出门）、Linux x86_64 容器 37 门、Linux ARM64 设备 37 门（设备按既有授权口径：登录用户家目录专用目录、不用 root、不改系统设置、无界面、批后清理回报）；文档五处＋等强度验收记录 | 全用例绿；三平台门清单真实退出码登记；4.4 等强度断言（发送计数对比）留证入验证记录 |

**验证与交付范围（2026-12-08 决策人定：方案评审→实施→三平台验证→合并主干）**：验证覆盖三平台——Windows x64 门清单（本仓解码档＋编码档）、Linux x86_64 容器 37 门、Linux ARM64 设备 37 门；设备实测按既有授权口径（登录用户家目录专用目录、不用 root、不改系统设置、无界面、批后清理回报）。因不动运行库，编码/解码档与下游 BtbN 件行为同源（同 commit 认证路径），下游件由其自行按钉死哈希验收。文档如实标注各平台实测/未测，不冒充已验。

---

## 附录 A（备选）：运行库受控补丁方案

> **启用条件**：现场实测出现窄缺口误判（NTLM-only 或 stale 风暴相机在 STRICT 下被误锁）且下游不接受「同凭据重提交一次」的恢复成本时，经决策人批准启用本附录；启用时运行库补丁触发下游换装流程（逐件哈希对账、版本戳拒载、装载自检），并满足 LGPL/GPL「修改过须声明」与对应源码提供义务。补丁相对主方案多覆盖三点：未支持方案的 401 区分（凭据未发送不误锁）、stale 的运行时排除（401+stale 不计终态）、CSeq 配对证据（错序号响应不计终态）。

### A.1 私有接口形态比较与推荐

| 形态 | 做法 | 判定 |
|---|---|---|
| ① 纯新增导出符号＋按上下文挂接 | SDK 在 `avformat_alloc_context` 后把回调挂到上下文 | 不可行：凭据拒绝发生在 `avformat_open_input` 内部，失败时上下文已被原生释放并置 NULL（`crates/am-camera/src/media/rtsp.rs:148-163` InputGuard Drop 空检查印证）——打开失败后无上下文可挂可读 |
| ② 纯私有打开选项＋可回读字段 | 选项传入、结果经上下文字段带出 | 同①死穴；且外部旧运行库不认识选项时 open 照常进行，无法满足「任何网络发送前拒绝」 |
| ③ 版本化导出符号＋进程内会话表＋选项绑令牌＋**上下文外**证据快照（推荐） | 能力探测走导出符号；绑定走私有 demuxer 选项传令牌；证据存会话表 | 满足全部硬要求：版本化、绑定实际装载实例、发送前拒绝、不读已释放上下文、不依赖内部布局、不依赖原生日志 |

### A.2 推荐形态③的接口定义（运行库私有，不入公开 C 合同）

五个导出（前缀 `amrt_guard_`）：

```c
uint32_t amrt_guard_api_version(void);   /* 高16主/低16次；首版 0x00010000 */
int amrt_guard_session_open(const amrt_guard_config_t* cfg, uint64_t* out_token);
int amrt_guard_session_close(uint64_t token);      /* 幂等 */
int amrt_guard_session_revoke(uint64_t token);     /* 此后不附加 Authorization、配额清零 */
int amrt_guard_session_poll(uint64_t token, amrt_guard_report_t* out); /* 纯轮询无回调 */

typedef struct amrt_guard_config_s {
  uint32_t struct_size;
  uint32_t open_credentialed_max;      /* 打开期带凭据发送总量上限；默认 8 */
  uint32_t keepalive_credentialed_max; /* 会话期保活带凭据累计上限（短期限票据）；默认 3 */
  uint32_t flags;                      /* bit0：吊销后 TEARDOWN 不带凭据（默认1）；
                                          bit1：403 计入终态（默认0） */
  uint32_t reserved[4];
} amrt_guard_config_t;

typedef struct amrt_guard_report_s {
  uint32_t struct_size;
  uint32_t credentialed_sends, challenges_seen, stale_retries, response_mismatches,
           send_failures, credentials_encoding_failed, keepalive_rejected,
           forbidden_observed, quota_exhausted;
  uint32_t terminal_reject;            /* 0/1：四条件全真 */
  uint32_t terminal_method, terminal_cseq, terminal_status;
  uint32_t revoked;                    /* 终态自动吊销或 SDK 显式吊销 */
  uint32_t reserved[4];
} amrt_guard_report_t;
```

绑定：补丁给 rtsp demuxer 的 `AVOption` 表加 `AV_OPT_TYPE_INT64` 项 `amrt_guard`（默认 0=无守卫，行为与现版一致）；SDK 在既有 dict 设 token；`ff_rtsp_connect` 起点经 token 从进程内会话表取快照存 `RTSPState` 新增字段（补丁内部布局，SDK 不感知）。token 存于本次装载 DLL 的全局表（Windows 同名 DLL 单实例），天然绑定实际装载实例。

能力探测：装载链可选符号解析（缺符号不构成装载失败）；STRICT 而运行库无守卫符号或版本不符 → open/probe 在任何网络发送前拒绝（专用错误码）；dict 剩余项含 `amrt_guard` 时 fail-closed。

### A.3 终态证据的精确判定（补丁内）

`terminal_reject=1` 当且仅当：①请求完整发出（非 NULL Authorization 且 `ffurl_write` 无短写——补丁捕获返回值，原生 `rtsp.c:1516` 忽略）；②响应 CSeq 与该请求配对（补丁强化 `rtsp.c:1378-1393` 只告警的现状）；③状态码 401（或 flags.bit1 时 403）；④该 401 质询非 stale。排除表：初始挑战（无凭据发送不计）、stale（`httpauth.c:120-121` 判定，永不入终态）、错序号、短写、取消（SDK 侧 Closed 优先）、超时（无响应）、凭据编码失败（软信号）、保活异步 401（软信号 keepalive_rejected：吊销＋网络类有限重连，重连新 open 轮拿终态）、403（默认软信号）、配额耗尽（不带凭据发出，软信号）。终态即自动吊销：同连接后续一切请求（含 keepalive/TEARDOWN 请求本体）不再附加 Authorization。首版只覆盖 RTSP over TCP plain；HTTP 隧道不保证（本仓打开选项固定 TCP，不可达）。

### A.4 构建与分发（启用时交付）

1. 补丁入仓 `sdk/runtime/patches/ffmpeg-303510f9d1/`（补丁文件＋SHA-256＋`INTERFACE.md` 私有合同）；原始源码包与 `SOURCE_SHA256` 锁值不动。
2. `build-ffmpeg-runtime.py` 扩展：`--profile encode|decode` 参数（encode=现配方；decode=去 GPL/x264，LGPL 期望分支已有 ：47-49）、`--patch-dir` 入口、补后摘要清单、续建双清单核对（每文件 ∈{原件,补后件}摘要，补丁触及文件必须等于补后摘要）、build-record 扩展（`patches`/`patchedFileDigests`/`sourceModified:true`）。
3. 重出 Windows x64 解码档与编码档；导出符号两档留证、未打补丁旧档负向对照、`amrt_guard_api_version` 装载实测 1.0。
4. 许可：补丁＋基线即「精确对应源码」增量，随材料闭包登记；`RUNTIME-LICENSING.md` 增「受控补丁」小节。既有 Windows 完整候选打包材料对账障碍继续如实标注未解决。
5. 验证：补丁档全用例＋附录专项（stale 排除、未支持方案不误锁、CSeq 配对）；下游按其换装流程重新钉哈希。
