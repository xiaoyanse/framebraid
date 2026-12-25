# camera-address-schemes Specification

## Purpose
相机源地址方案白名单与传输安全移除后的口径：流源仅 rtsp、ISAPI 仅 http、FILE 本地路径，加密地址按不支持的方案返回既有错误，配套故障类别与探测状态收敛。

## Requirements

### Requirement: 加密地址在入口被拒绝

SDK SHALL 在流源打开、探测、抓拍三个入口一致地拒绝加密地址：URL 方案白名单收敛为流源仅 `rtsp`、ISAPI 仅 `http`，加密方案（`rtsps`、`https`）返回既有 `camera.urlInvalid`，不设带「加密」字样的专门错误。独立明文 RTSP 读源 SHALL 仅接受 `rtsp://`（默认端口 554）；对非 `rtsp://` 的 URL 形态地址（含 `rtsps://`、`http(s)://`）SHALL 在入口直接返回错误、不交由 FFmpeg 处理（现有预探测跳过未知方案照常下走的行为 SHALL 移除）；本地文件路径照旧接受。

#### Scenario: rtsps 流源地址被拒

- **WHEN** 调用方以 `rtsps://` 地址打开流源
- **THEN** 返回 `camera.urlInvalid`，不发起任何连接，错误详情不含「加密」字样

#### Scenario: https MJPEG 地址被拒

- **WHEN** 调用方以 `https://` 地址打开 MJPEG 流或发起 ISAPI HTTPS 抓拍
- **THEN** 返回 `camera.urlInvalid`，不发起任何连接

#### Scenario: 探测候选中的加密地址

- **WHEN** 探测候选列表中含加密地址
- **THEN** 整次调用返回 `camera.urlInvalid`（既有的候选地址非法路径），不对任何候选发起连接

#### Scenario: 明文 RTSP 读源仅认 rtsp 方案

- **WHEN** 独立读源收到 `rtsps://` 形态地址
- **THEN** 入口拒绝该地址、不发起连接、不调用运行库；默认端口 554 口径不变；本地文件路径照旧接受

### Requirement: 加密故障识别移除且枚举值 6 保留

SDK SHALL 移除 `AM_FAULT_TLS` 故障类别与 `AM_PROBE_TLS` 探测状态及其分类设施；数值 6 在两个枚举里 SHALL 保留不分配、不报告，其余枚举值 SHALL 不重编号。合同枚举处与迁移说明 SHALL 各写明「6 已保留（原传输安全类别，已移除）」。

#### Scenario: 打开与读流失败不再产生 TLS 分类

- **WHEN** 流源打开或读流失败（原 TLS 分支覆盖的失败形态）
- **THEN** 失败按网络类归类上报，不再产生 fault_class=6 或探测状态 6

#### Scenario: 枚举值 6 不复用

- **WHEN** 检查生成的枚举表
- **THEN** 两个枚举中数值 6 均不存在具名成员，且后续新增枚举值不使用 6

### Requirement: 明文与本地文件源行为零变化

明文 `rtsp://`/`http://` 接入、ISAPI 明文 HTTP、FILE 本地文件源的行为 SHALL 与移除前完全一致；既有明文用例的读数 SHALL 不变。

#### Scenario: 既有明文用例保持原读数

- **WHEN** 在移除后的构建上运行既有明文接入与 FILE 源用例
- **THEN** 全部通过且读数与移除前一致

### Requirement: 能力位与运行库不再携带加密

SDK SHALL 不再报告任何与相机加密接入相关的能力位；SHALL 不再发布带加密的 FFmpeg 运行库包（Unix tls 档删除，Windows 配方去 schannel 与 https,tls）；随包 Windows 运行库二进制在重出前 SHALL 在合同与交付说明中写明仍含未被调用的 TLS 协议实现。

#### Scenario: 运行库与许可清单收敛

- **WHEN** 检查运行库构建入口与第三方材料清单
- **THEN** 无 TLS 档配方与 GnuTLS 链许可材料；许可清单与运行库范围一致

### Requirement: 迁移说明随主版本升级交付

主版本升级 SHALL 附迁移说明，落 `docs/MIGRATION.md`「ABI 1.9 → 2.0」一段，按该文档既有体例覆盖变了什么、谁受影响、怎么迁、不迁会怎样，并写明头文件、绑定与两个 DLL 须同批更换；发布说明在定版时 SHALL 链接该段。

#### Scenario: 检查迁移指南

- **WHEN** 检查迁移指南
- **THEN** 该段覆盖四问与同批更换要求

### Requirement: 主版本经版本协商区分

导出名与两个 DLL 文件名 SHALL 不变；主版本不符的初始化请求 SHALL 返回 `sdk.abiUnsupported`，不按错误布局执行。

#### Scenario: 旧版头文件配新版库

- **WHEN** 旧版头文件配新版库发起初始化
- **THEN** 返回 `sdk.abiUnsupported`，不产生可用上下文
