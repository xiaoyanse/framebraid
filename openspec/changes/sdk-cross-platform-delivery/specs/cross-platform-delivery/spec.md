# cross-platform-delivery

同一套 C 接口在 Windows 之外的平台上可构建、可装载、可调用；能力查询与实际支持一致。

## ADDED Requirements

### Requirement: 两个动态库可在新目标上构建

系统 SHALL 能由本仓受控脚本在 Linux ARM64、Linux x86_64 与安卓 ARM64 上构建出两个动态库，导出名与 Windows 相同。

#### Scenario: Linux 构建产出

- **WHEN** 在 Linux ARM64 或 Linux x86_64 上用受控脚本做发布构建
- **THEN** 产出 `libam_camera.so` 与 `libam_vision.so`，导出清单与 ABI 清单一致

#### Scenario: 安卓交叉编译

- **WHEN** 在装有 NDK 的开发机上对安卓 ARM64 目标构建
- **THEN** 产出两个可在安卓 ARM64 上装载的 `.so`；可用性以真机实跑为准，不以编译通过代替

### Requirement: 原生库文件名按平台单源

原生库文件名 SHALL 只在一处定义并按平台取值，绑定、示例、测试脚本与打包校验都从这一处取。

#### Scenario: 绑定按平台装载

- **WHEN** 在 Linux 上用 Python 或 C# 绑定装载动态库
- **THEN** 装载的是该平台的库文件名，调用方不改代码

#### Scenario: 运行库缺失或版本不符

- **WHEN** 运行库目录缺少组件，或放了其他主版本的 FFmpeg
- **THEN** 装载返回诊断，指明组件名与期望和实际版本

### Requirement: 新平台 SDK 和非加密运行库候选分别归档

构建工具 SHALL 按目标平台核对 SDK 构建记录与二进制摘要，Linux 两个架构分别生成 tar.gz，Android ARM64 生成 ZIP 并把两库置于 `jniLibs/arm64-v8a/`。每份 SDK 包 SHALL 包含头文件、绑定源码、接入说明、版本说明、许可、构建记录及包内校验清单。

#### Scenario: 本地候选包与运行库档包核验

- **WHEN** 为指定目标打包 SDK 或非加密运行库候选
- **THEN** SDK 与运行库分别归档，运行库包包含对应档的实际二进制、来源及匹配的许可文本。Linux 档包保留库文件权限及对应的 SONAME 链接
- **AND** 校验覆盖每一归档成员的名字、文件字节及链接目标。缺输入、平台不匹配或摘要不符时构建失败。候选不表示分发批准

### Requirement: 新平台相机源支持经过身份校验的加密读取

新平台 SHALL 能装载带传输层加密的 FFmpeg 运行库，并通过 SDK 的 `rtsps://` 相机源读取视频。加密连接 SHALL 同时核验证书信任链与目标主机名；失败 SHALL NOT 降级为明文。

#### Scenario: 从可信端点读取

- **WHEN** 使用受信任的证书、匹配的主机名和带 TLS 的运行库连接回环 RTSPS 夹具
- **THEN** SDK 相机源收到并交付视频帧

#### Scenario: 校验失败或连接被取消

- **WHEN** 证书签发者不受信任、主机名不匹配、握手超时或调用方取消连接
- **THEN** 本次连接不交付帧，不另试明文，报告相应失败或取消，并遵守既有关闭预算

### Requirement: 不支持的能力如实返回

在缺少平台能力的目标上，依赖该能力的入口 SHALL 返回明确的不支持结果，能力查询 SHALL 报告不支持。

#### Scenario: Linux 上调用显卡纹理共享

- **WHEN** 在没有该能力的平台上调用 GPU 纹理共享入口
- **THEN** 返回不支持错误码，不崩溃，不返回伪造句柄

### Requirement: 证据按设备登记

每个新平台 SHALL 有真机或声明环境的功能证据；没有设备证据的路径 SHALL 登记为未验并写明原因。

#### Scenario: 没有显卡真机的平台

- **WHEN** 交付状态页列出 Linux x86_64 的显卡路径
- **THEN** 标为未验并写明原因

### Requirement: Windows 行为不变

跨平台改动 SHALL NOT 改变 Windows x64 的公开接口、布局、导出与既有行为。

#### Scenario: Windows 回归

- **WHEN** 在 Windows x64 上运行既有发版门
- **THEN** 结果与改动前一致

### Requirement: Android 加密实验运行库可从固定输入重建

Android ARM64 加密实验配方 SHALL 通过 Unix 运行库构建入口显式选择，使用固定 SHA-256 的 FFmpeg、GnuTLS、Nettle、libtasn1、完整 GMP 和 Linux x86_64 NDK r27c 归档，目标为 API 30。正式 Android 加密构建入口 SHALL 继续拒绝，实验制品 SHALL 标记设备运行待验。

#### Scenario: 从干净输出构建并审计

- **WHEN** 使用实验入口和空的专属输出目录按钉源构建
- **THEN** 暂存的十个共享库均为 ELF64 AArch64，使用与文件名一致的无版本 SONAME，没有 RPATH 或 RUNPATH，且依赖闭包只包含候选库与 Android 系统库
- **AND** FFmpeg 的 TLS 解码档仍启用 GnuTLS、TLS、HTTPS 和 RTSP，NDK 探针实际导入 avformat 函数并完成交叉链接
- **AND** 构建记录包含输入与制品摘要、依赖、对齐读数、链接探针及验证边界。APK/设备装载、默认信任根、16 KiB 页和 SDK RTSPS 待验
