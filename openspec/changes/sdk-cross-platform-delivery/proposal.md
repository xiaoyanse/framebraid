# Proposal

> 2026-12-07 产品方向调整：规格增量中两条纯加密需求（新平台相机源经过身份校验的加密读取、Android 加密实验运行库可从固定输入重建）随 SDK 相机加密接入整体移除（change remove-encrypted-input），不再属于本 change 交付范围，已从 specs/cross-platform-delivery/spec.md 整块删除。

## Why

决策人 2026-12-02 定方向：视频 SDK 需要支持 RK3588 与 Linux，并提供硬件供自行测试。现行交付只有 Windows x64 二进制；接口设计文档把其他平台列为「首版设计、后续平台实施」，两个动态库的入口在非 Windows x64 平台上直接返回不支持。下游要在英伟达 Jetson（Linux ARM64）、Linux x86_64 工控机或 RK3588 安卓终端上使用同一套 C 接口，目前没有可交付的库和运行库。

## What Changes

- 两个动态库扩到三个新目标：Linux ARM64（glibc）、Linux x86_64、安卓 ARM64（RK3588）。C ABI 的导出名不变；库文件名、调用约定与结构布局按平台核对。
- 先交付不依赖显卡的路径（FFmpeg 软解与网络源、ONNX Runtime CPU 推理、进程内帧传递），再按硬件逐项接入加速。Jetson 的 CUDA 推理与硬解、RK3588 的 NPU 推理不在本包，可行性与需求另行立项。
- 运行库随平台提供：FFmpeg 同源基础解码档与编码档（后者带 x264），ONNX Runtime 取官方各平台包，由本仓脚本获取并登记版本与校验值。2026-12-03 决定为新平台补传输层加密，Windows 不随此项改动。（随 2026-12-07 产品方向调整移出范围：SDK 移除相机加密接入，不再发布带加密运行库包）
- 库文件名与绑定按平台取值：生成器、C#/Python 绑定、示例与测试脚本共用一套库名；接口合同、接入文档与支持说明补「平台」内容。
- 持续集成增加 Linux x86_64 的编译与测试；ARM64 与安卓用真机及交叉编译脚本验证，按实际设备登记实测与未测。
- 平台不支持的能力（D3D11 纹理共享、Windows 同会话共享帧等）在各平台如实返回不支持，能力查询与实际支持保持一致。

## Capabilities

### New Capabilities

- `cross-platform-delivery`：同一套 C 接口在 Windows 之外的平台上可构建、可装载、可调用，能力查询与实际支持一致。

### Modified Capabilities

无已有主规格被修改；Windows 现有行为与已发布制品不变。

## Impact

- 代码：`am-camera`、`camera-ffi`、`sdk-support`、`vision` 的平台分支与运行库命名；`scripts/sdk` 的生成器、打包与校验脚本；绑定与示例。
- 文档：`docs/design/dual-dll-abi*.md`（平台一节）、`sdk/INTEGRATION.md`、`docs/SUPPORT.md`、双语 README、CHANGELOG、验证记录。
- 不在本包：第三个动态库、宿主业务代码、JNI/Java 封装、RK3588 NPU 推理后端与硬解、已发布版本的回补、改名的落地（归 DLL 统一版）。

## 门禁等级

本包基础跨平台交付按 L2 执行：不动 Windows 主链路、不改既有导出语义；每个新平台以真机（或声明的容器）功能证据与代码取证收口，接口合同的平台条款先于实现落地。

加密读取子批按 L3 执行，覆盖相机源连接、读取、错误返回与关闭关键路径：定向单测、真实装配及回环端到端、适用真机的退出门和独立复核。无数据库或迁移变更。（加密读取子批随 2026-12-07 产品方向调整移出范围）
