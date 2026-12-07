# Design

## Context

2026-12-02 探路（Linux ARM64 真机，细节见验证记录）：两个动态库在非 Windows 平台已有入口守卫——依赖 Windows 显卡接口的入口直接返回不支持；运行库（FFmpeg、ONNX Runtime、CUDA）全部在运行期装载，代码里的库文件名目前只有 Windows 名。工作区在该平台只差三处编译改动，补上后发布构建可产出两个 `.so`。

## Goals / Non-Goals

目标：同一套 C 接口在三个新目标上可构建、可装载、可调用；先软解与 CPU 推理，后硬件加速；Windows 行为零变化；证据按设备如实登记。
不做：第三个动态库、JNI/Java 封装、NPU 推理后端、硬解新后端、托管构建机上的 ARM64 与安卓构建承诺。

## Decisions

1. **产物命名随平台默认**：Linux 与安卓的产物是 `libam_camera.so`、`libam_vision.so`（cdylib 默认名）；导出名、导出前缀与头文件不变。改名落地（`am_capture.dll`）仍归 DLL 统一版。
2. **库名单源**：两个动态库自身的文件名只在 `sdk/bindings/library-names.json` 定义一次——Python 取值助手随包分发，C# 常量类由生成器按它生成；FFmpeg 运行库的装载名在相机核心里另有独立模块按平台取值（Windows `<组件>-<主版本>.dll`、Linux `lib<组件>.so.<主版本>`、安卓 `lib<组件>.so`，安卓工具链不安装带版本号的链接）。C#/Python 绑定、示例、测试与打包脚本都从单源取，不各写各的。
3. **入口守卫逐项放开**：现有「非 Windows x64 返回不支持」的守卫保留语义，只在对应平台真机验证通过后才替换为真实实现；没放开的能力在能力查询里如实报告。
4. **运行库来源固定、登记可核**：FFmpeg 取与 Windows 包同一提交的共享包；基础解码档不含 x264（LGPL 2.1+），基础编码档带 x264（GPL 2.0+，Windows 随包使用编码档，2026-10-29 决策）。2026-12-03 决定为新平台补传输层加密，Windows 运行库不改。（随 2026-12-07 产品方向调整移出范围）FFmpeg、TLS 后端与传递依赖分别按每个候选构建的实际链接和分发方式核对许可；不把 FFmpeg 的配置摘要当成整包许可结论。ONNX Runtime 仍取对应平台的官方发布包（Linux 用 PyPI wheel，安卓用 Maven Central AAR）。所有分发组件的来源、版本与校验值写入构建记录，按平台附许可材料。
5. **测试口径**：沿用合成数据与随机回环端口；每个平台的真机证据分「功能、不支持项的明确返回、资源与关闭」三类登记，GPU 与 NPU 路径没有设备证据时记未验。
6. **持续集成**：Linux x86_64 用容器作业做格式、静态检查、工作区测试与发布构建；ARM64 与安卓走本机脚本加真机，不新增托管构建机承诺。

7. **新平台加密先通过实际读取链路**（随 2026-12-07 产品方向调整移出范围）：优先验证现有 `rtsps://` 相机源，不以独立 FFmpeg HTTPS 探针代替 SDK 验收。三目标均用回环夹具验证可信证书与正确主机名能送帧，未知 CA、主机名不匹配和握手失败均拒绝且不退回明文，连接超时、取消与关闭遵循既有预算。先查明各平台信任库来源，并用回环夹具验证 TLS 选项确实生效。固定提交的 FFmpeg 会把 `rtsps://` 映射到 TLS，并从 RTSP 解复用器向底层传递 `tls_verify`、`ca_file` 和 `verifyhost`；现有 SDK 打开选项未显式配置这些字段，Android 的可用信任库也未验证。不靠关闭校验跑通用例。不将此项扩为 RTMPS 写入；ISAPI/MJPEG 的 HTTPS 仍走既有独立链路。

### 加密档的装载与材料闭包

本节随 2026-12-07 产品方向调整移出范围；已完成的构建与核对读数保留归档（`.local/runtimes/`、验证记录原文不改写）。

Linux x86_64 受验 ELF 路径为 FFmpeg `libavformat` → GnuTLS → libtasn1、Nettle、Hogweed、GMP，Hogweed 也依赖 GMP。该构建用 Debian 12 的系统 GMP 6.2.1，容器装载核实了解析结果。另有钉死的 GMP 6.3.0 源码路线，Linux ARM64 以目标上的实际探测和 ELF 结果登记。SONAME 链接须在暂存目录内解析到匹配的带版本文件。只登记 `DT_NEEDED` 无法证明能装载到该文件。

Linux 源码 GMP 路线由配方为 Nettle/Hogweed 与 GnuTLS 指定本轮暂存前缀，配置探测及编译只在各子进程中补充头文件、链接和动态装载搜索路径。若 GNU Libtool 写入绝对暂存路径，按实际 GnuTLS 链接命令去掉该路径并重链，核对 SONAME、NEEDED 和导出符号。FFmpeg 的配置及链接从相同前缀解析传递依赖，链接器搜索路径仅在构建期使用。产物的 ELF 搜索路径不得内嵌绝对构建路径。独立装载时将运行库整体移动到另一处，核对暂存库的装载归属、GMP 实际版本和许可文件。Linux 系统 GMP 与 Android 实验配方继续使用各自的既有前缀及闭包检查。

Android ARM64 实验配方从钉死的 Linux x86_64 NDK r27c 与源码归档开始，目标为 API 30，固定使用源码 GMP。目标 pkg-config 只搜索本次构建的依赖。Nettle 与 Hogweed 在链接时使用无版本 SONAME，GnuTLS 从实际链接命令去掉指向构建目录的 RUNPATH 参数，重链后核对 SONAME、NEEDED 与导出名称。十库 ELF 审计和 NDK 探针交叉链接通过后写实验构建记录。正式 Android TLS 入口保留守卫，设备信任根、APK 装载、16 KiB 页及 SDK 读取仍待验。

加密档材料核对逐个候选记录 ELF、来源、配置、直接与传递依赖及内置代码。系统 GMP 与源码 GMP 要分别登记宿主支持边界与对应源码、许可材料义务。GnuTLS 的内置 libunistring 配置和传递依赖一并审阅。正式材料清单与路线选择待审核，构建时输出的 FFmpeg 许可串用于核对该组件。[TLS 链许可材料](../../../sdk/third-party/README.md#transport-encryption-chain-tls-profile--传输层加密档的-tls-链)

## Risks / Trade-offs

- 结构布局随平台不同（字符符号性、句柄宽度、共享帧的内核对象）：每个平台补布局断言，不以 x86_64 Windows 的断言代替。
- 运行库许可与移植：Linux ARM64 探路已验证完整 GMP 下的 FFmpeg HTTPS 可信／不可信对照。Android ARM64 候选已取得 [NDK 交叉构建、ELF 闭包和 C 探针交叉链接证据](../../../sdk/runtime/ffmpeg-build/README.md#android-arm64-加密链交叉构建验证)。Android 候选未配置默认信任锚，APK/设备装载、SDK RTSPS 读取和分发仍待验证与决策。（加密相关部分随 2026-12-07 产品方向调整移出范围）
- 安卓差异（装载命名空间、线程优先级、无系统 FFmpeg）：交叉编译只能证明可构建，可用性以平板上的实跑为准。
- 英伟达 Jetson 设备的系统 FFmpeg 是旧版本，不能直接用；必须用随包运行库，诊断信息要能指出组件与版本不符。

## Rollout

按任务清单分四段推进：编译打通与 Windows 回归 → 库名、绑定与运行库 → 各平台真机功能证据 → 文档、合同与持续集成。每段验证后合入主干；新平台二进制随之后获准的正式版本一起发布，不单开预览版（2026-12-03 决策）。
