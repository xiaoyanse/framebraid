## Why

产品方向调整（2026-12-07）：相机接入侧的加密功能从 SDK 一步到位彻底移除，SDK 聚焦明文接入与本地文件源。现有三种加密入口（`rtsps://` 流、`https://` MJPEG 流、ISAPI HTTPS 抓拍）及其故障识别、加密运行库档位使合同面与分发面持续背负加密维护成本；移除后合同更小、运行库分发与许可闭包随之收敛。相关在途项（#12 安卓加密段、#43）随本 change 关闭或作废。全仓盘点（77 条，本地留档的全仓盘点，不入库）已核清影响面。

## What Changes

- 移除三种加密入口：`rtsps://` 流、`https://` MJPEG 流、ISAPI HTTPS 抓拍——URL 方案白名单收敛为流源仅 `rtsp`、ISAPI 仅 `http`，加密地址按「不支持的地址方案」返回既有 `camera.urlInvalid`；不设带「加密」字样的专门错误。
- 移除配套加密故障识别：`AM_FAULT_TLS` 类别与 `AM_PROBE_TLS` 探测状态、TLS 分类设施、相关固定脱敏文案；数值 6 在两个枚举里保留不分配、不报告，其余枚举值不重编号。
- 移除加密专用依赖：rustls 直依赖与 reqwest 的 rustls-tls 特性；不再发布任何带加密的 FFmpeg 运行库包（Unix tls 档整体删除，Windows 配方去 schannel 与 https,tls——本批不重出 Windows 运行库二进制，重出与全套门禁放第二个请求），许可清单随运行库范围更新。
- 不兼容变更：`abiMajor` 1→2、`abiMinor` 9→0（`AM_ABI_VERSION` 65545→131072），两个 DLL 同升；冻结基线按主版本另起（r17–r19 归档原字节保留）；附迁移说明（加密地址改用明文地址、ISAPI 改用 HTTP 端点、枚举值 6 保留）。
- 保留范围零变化：明文 `rtsp://`/`http://` 接入、ISAPI 明文 HTTP、FILE 本地文件源；独立明文 RTSP 读源仅认 `rtsp://`（默认端口 554）。

## Capabilities

### New Capabilities

- `camera-address-schemes`: 相机地址方案的接受口径（仅明文）、加密接入与加密故障识别的移除、迁移与平台验证。

## Impact

影响 `docs/design/dual-dll-abi*.md`（故障枚举、探测状态、脱敏文案表、RTSPS 平台差异、日志回调窗口契约、运行库白名单、ABI 版本与冻结记录，含合同 §1.4 破坏兼容规则修订——导出名与库文件名不变，主版本由版本协商区分）、`sdk/abi/constants.json`、冻结基线、四个生成器与 C 头、Rust 常量、Python/C# 绑定、`crates/am-camera` 与 `crates/camera-ffi` 的 TLS 分支、Cargo 依赖与许可清单、运行库构建脚本与第三方材料、`docs/MIGRATION.md`（新增「ABI 1.9 → 2.0」一段）与 `sdk/INTEGRATION.md`（原传输安全诊断小节位置换一段指引）、双语 README、`docs/SUPPORT.md`、GETTING_STARTED 中英、examples README、ROADMAP、CHANGELOG Unreleased 与交付状态页；三份纯 TLS 历史验证记录原字节归档后从仓内移除。明文路径与 FILE 源行为零变化；既有明文用例读数不变。全仓盘点与连锁风险见本地留档盘点文件（不入库）第三、四节。
