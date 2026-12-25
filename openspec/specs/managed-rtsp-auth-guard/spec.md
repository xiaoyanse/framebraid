# managed-rtsp-auth-guard Specification

## Purpose
受管 RTSP 认证防锁号：按结构化返回码做凭据终态判定（STRICT 选择加入），凭据代锁存与恢复、终态后零新增带凭据发送，防止宿主反复提交错误凭据导致相机锁号。

## Requirements

### Requirement: 返回码终态判定（无补丁）

SDK SHALL 仅凭结构化返回码与 SDK 侧自查事实认定凭据终态拒绝：STRICT 源打开（源订阅与流探测）失败返回 `AVERROR_HTTP_UNAUTHORIZED` 且本次打开注入了非空凭据时，锁存该凭据代终态并停止其一切连接尝试。403（`AVERROR_HTTP_FORBIDDEN`）SHALL 独立子类可观测上报且默认不锁存；宿主以 `AM_AUTH_GUARD_FORBIDDEN_FINAL`（只可与 STRICT 组合）显式选择加入时 403 SHALL 同口径计入终态。空凭据、超时、网络类错误与取消 SHALL 不进入终态；判定 SHALL 不解析日志或错误文本。

#### Scenario: 错误密码产生终态且零新增认证发送

- **WHEN** STRICT 源以错误密码打开，服务器对带凭据请求回 401（非 stale）
- **THEN** SDK 上报 `AM_EVENT_AUTH_REJECTED` 与固定原因串，源停留 AUTH_WAITING；观察窗口内服务器不再收到任何带 Authorization 的请求

#### Scenario: 403 不锁存凭据代

- **WHEN** STRICT 源打开收到 `AVERROR_HTTP_FORBIDDEN`
- **THEN** 独立子类原因串上报，按网络类有限退避，不产生终态事件

#### Scenario: FORBIDDEN_FINAL 显式开启时 403 计入终态

- **WHEN** STRICT 源带 `AM_AUTH_GUARD_FORBIDDEN_FINAL` 标志打开收到 `AVERROR_HTTP_FORBIDDEN`
- **THEN** 按终态锁存该凭据代并上报终态事件；锁存后零新增带凭据发送

#### Scenario: 非法组合值被拒绝

- **WHEN** 宿主提交 `auth_guard` 为单独的 `AM_AUTH_GUARD_FORBIDDEN_FINAL`（值 2，未与 STRICT 组合）
- **THEN** 按既有描述校验拒绝，不进入打开流程

#### Scenario: 空凭据不进入终态

- **WHEN** 用户名与密码皆为空串的 STRICT 源收到 401
- **THEN** 按凭据未有效提供处理，不锁存、不触发终态事件

#### Scenario: 取消与超时优先于返回码

- **WHEN** 打开期间发生停止/中断或预算超时
- **THEN** 按 Closed/Timeout 归类，不进入终态判定

### Requirement: 窄缺口行为钉死与可恢复

对无补丁路径不可分的两类误判源——服务器仅提供未支持认证方案（Basic/Digest 之外）的 401、以及连续 stale 质询耗尽重试的 401——STRICT 判定 SHALL 接受其可能锁存（误判方向），但 SHALL 保证：锁存后零新增带凭据发送；同凭据重提交构成新凭据代并恰好触发一次重试机会，再拒再锁。该行为 SHALL 在用例中固定，防止后续改动隐性恶化。

#### Scenario: 仅未支持认证方案的服务器

- **WHEN** 服务器仅回 NTLM 挑战（凭据从未被编码发送），STRICT 源锁存后
- **THEN** 零新增发送；宿主同凭据重提交后发生恰好一次重试

#### Scenario: 连续 stale 质询耗尽

- **WHEN** 服务器持续以 stale=true 的 401 响应直至重试耗尽
- **THEN** STRICT 下按终态锁存（窄缺口方向），恢复路径同上；正常单次 stale 自愈流（401+stale→重试→200）不产生终态、不误伤

### Requirement: 凭据代锁存与恢复

终态 SHALL 按源身份、配置代与凭据代原子比对后锁存；迟到的旧代证据 SHALL 被丢弃且不影响新代。恢复 SHALL 仅由显式新凭据代触发（`amc_credentials_set/set_provider` 更新或 `amc_credentials_invalidate`，同凭据重提交亦构成新代）；既有 AUTH_WAITING 状态与等待语义 SHALL 复用，终态 SHALL 经专用事件枚举（尾部追加）与固定原因串机器判别，不依赖粘滞最近错误。

#### Scenario: 旧代迟到证据不影响新代

- **WHEN** 凭据已轮换至新代后，旧代的终态判定结果才被投递
- **THEN** 新代连接行为不受影响，旧代结果被丢弃

#### Scenario: 新凭据代自动恢复

- **WHEN** 终态锁存后宿主经 `amc_credentials_set` 提交内容不同的新凭据
- **THEN** 锁存清除，源自动重连并出帧

### Requirement: 与宿主兜底等强度（验收项）

STRICT 模式下错误密码场景的带凭据发送总数 SHALL 不多于「错误串含 401 即停试」的宿主兜底口径（单轮打开的固定上限：每命令一次挑战重试）；终态后 SHALL 零新增带凭据发送。该强度 SHALL 以合成服务器侧发送计数在验证记录中留证，作为下游撤除其文本兜底的依据。

#### Scenario: 发送总数不超兜底口径

- **WHEN** STRICT 源以错误密码打开直至终态，统计服务器收到的带 Authorization 请求数
- **THEN** 计数不超过宿主兜底场景下的同口径计数，终态后计数不再增长

### Requirement: SDK 不沿相同凭据风暴重试

凭据提供方 fetch 返回更高版本号但凭据内容与上次终态失败相同时，SDK SHALL 视为无效更新：停留 AUTH_WAITING、上报固定原因串、不触发重连；探测缓存不因此反复失效。凭据内容不同的新版本 SHALL 正常生效。

#### Scenario: 相同内容的更高版本号不触发重连

- **WHEN** 终态失败后 provider 返回版本号+1 但用户名密码与上次失败相同
- **THEN** 源停留 AUTH_WAITING，服务器侧带凭据请求计数不变，上报可判别的固定原因

### Requirement: 公开选择加入接口

`am_source_desc_t` 与探测请求结构 SHALL 各自尾部追加 `uint64_t auth_guard` 字段（源描述落 `reserved[4]` 之后偏移 64——旧结构 64 字节、新大小 72；探测请求偏移 32——旧大小 32、新大小 40），取值 `am_auth_guard_e`：0=OFF（默认，行为与现状完全一致）、1=STRICT、2=`AM_AUTH_GUARD_FORBIDDEN_FINAL` 标志位（403 也计入终态；只可与 STRICT 组合，合法取值 0／1／3，单独 2 按无效参数拒绝）。旧结构大小的调用方 SHALL 一律按关闭态处理，新库 SHALL NOT 因其未提供该字段而拒绝。`auth_guard` 非 0 SHALL 只对 RTSP 流源有效：FILE、ISAPI、MJPEG 等范围外源类型设非 0 SHALL 按无效参数拒绝（静默忽略会让宿主误以为保护生效），DEVICE_REF SHALL 按宿主解析后的地址方案判定；探测请求守卫非 0 且候选含非 RTSP 地址时 SHALL 整次请求按无效参数拒绝。

#### Scenario: 默认关闭行为零变化

- **WHEN** 宿主以旧结构（struct_size 不覆盖新字段）打开源，或显式填 OFF
- **THEN** 调用不被拒绝，全链路行为与现状一致，401 语义与既有事件序列不变

#### Scenario: 旧大小结构按关闭态不被拒绝

- **WHEN** 宿主以旧结构大小（源描述 64／探测请求 32）提交，字段未随结构提供
- **THEN** 新库按 OFF 处理并正常打开，不返回结构大小类错误

#### Scenario: 对 MJPEG 源设守卫被拒

- **WHEN** 宿主对 `AM_SRC_MJPEG_URL` 源（ISAPI、FILE 同款）在源描述设非 0 `auth_guard`
- **THEN** 按无效参数拒绝，不打开连接、不进入守卫语义

#### Scenario: 探测请求候选含非 RTSP 地址且守卫非 0 整次拒绝

- **WHEN** 宿主提交守卫非 0 的探测请求，候选引用含非 RTSP 地址
- **THEN** 整次请求按无效参数拒绝，不产出任何候选观察

#### Scenario: 锁存期内相同凭据探测一律拦截

- **WHEN** 某凭据代已在锁存期，宿主以相同凭据内容、`auth_guard=0` 发起流探测
- **THEN** 返回 `AM_PROBE_AUTH_FAILED` 且不发起连接，不论该请求自身的 `auth_guard` 取值
- **WHEN** 宿主以不同凭据内容发起流探测
- **THEN** 照常探测，不受该锁存影响

#### Scenario: 探测入口自建锁存与恢复

- **WHEN** 探测请求以非 0 守卫打开失败且满足同一终态判定
- **THEN** 在该上下文的探测缓存层按（地址，凭据身份）建立同样的锁存
- **WHEN** 同凭据内容再次探测（含 `force_refresh=1`）
- **THEN** 不发起连接、返回认证失败
- **WHEN** 凭据内容更换后探测
- **THEN** 锁存解除，照常探测

### Requirement: 零运行库依赖与 ABI 兼容交付

STRICT SHALL 不要求运行库具备任何新增能力（无新符号、无补丁、无版本探测）——对任何通过既有装载版本门的运行库可用，包括接入方自备的预编译件。本变更以 ABI 次版本 **2.2**（`AM_ABI_VERSION`=131074）兼容新增交付（RKNN 合同批已占 2.1），冻结链登记一轮；既有字段布局、错误语义、DLL 与导出名 SHALL 零变化；运行库二进制、构建配方与第三方材料 SHALL 零改动。

#### Scenario: 自备预编译运行库可用

- **WHEN** STRICT 源在接入方自备的预编译 LGPL 运行库（同冻结主版本）上打开
- **THEN** 守卫语义完整生效，不发生任何运行库能力探测或拒绝

### Requirement: Rust 侧结构化失败分类（过渡期便利）

Rust `am-camera` 的 `open_input` 一族与打开失败分类 SHALL 提供带类别枚举的结构化错误（含 Auth401／Auth403／Timeout／Network／Cancelled／Unsupported／Invalid 等，401 与 403 分立）；既有字符串文案 SHALL 经 `Display` 保留现值，现有调用方 SHALL 可零改动渐进迁移。既有 `AUTH_MARKERS` 文本匹配路径 SHALL 保留并标注为过渡。该形态 SHALL NOT 被解释为 Rust API 长期稳定承诺（交付合同只有两个 DLL）。

#### Scenario: 401 与 403 分立

- **WHEN** `open_input` 因服务器返回 401（或 403）失败
- **THEN** 结构化错误的类别分别为 Auth401 与 Auth403，两者可机器判别，不需文本匹配

#### Scenario: 既有文案保持

- **WHEN** 既有调用方按字符串消费错误（未迁移到类别枚举）
- **THEN** 经 `Display` 取得的文案与现状一致，行为零变化

### Requirement: 首版范围与平台口径

首版 SHALL 只覆盖 SDK 托管的原生 RTSP over TCP（源订阅与流探测共享打开路径）；ISAPI/MJPEG 明文 HTTP、独立 RTSP 读源与 FILE 源在未设守卫时 SHALL 行为零变化（设非 0 守卫按无效参数拒绝，见公开选择加入接口要求）。验证 SHALL 覆盖三平台：Windows x64 门清单（本仓解码档＋编码档）、Linux x86_64 容器 37 门、Linux ARM64 设备 37 门；设备实测按既有授权口径（登录用户家目录专用目录、不用 root、不改系统设置、无界面、批后清理回报）；各平台实测/未测按实际登记，不冒充已验。

#### Scenario: 范围外路径零变化

- **WHEN** 在本批构建上运行 ISAPI、MJPEG、独立 RTSP 读源与 FILE 源既有用例
- **THEN** 全部通过且读数与现状一致
