# Runtime licensing guide / 运行库许可选择指引

> 适用对象：Windows x64 运行包与自备运行库的 FrameBraid 接入方。回答一个问题——什么时候需要 GPL（libx264）构建的 FFmpeg，什么时候 LGPL minimal 档案就够了，各自分发要带什么。
> This page summarizes selection boundaries and distribution obligations; it is not legal advice. The license texts shipped under `licenses/` and each component's own license remain authoritative.

## Why this page / 为什么有这一页

v0.3.0 起 SDK 增加编码推流（S5），H.264 编码使用 libx264，随包 FFmpeg 运行库因此切换为 GPL 构建（2026-10-29 决策接受 GPL，x264 入材料闭包，提交 `1f8b8bf`）。只做解码、取图、订阅与推理的接入方并不需要接受 GPL——这条边界此前要靠逐层考古才能确认（接入方反馈 P1-7 附带），本页把它一次写清。

Since v0.3.0 the shipped FFmpeg runtime is a GPL build because S5 encoding uses libx264. Integrators that only decode, capture, subscribe or run inference do not need GPL components; this page draws that boundary once.

## The two FFmpeg builds / 两种 FFmpeg 构建

| | LGPL minimal 档案 | GPL 编码构建（v0.3.0 起随包） |
| --- | --- | --- |
| 构建配置 | 受控源码精简构建，`--disable-gpl`（档案 `minimal-20261026`） | `--enable-gpl --enable-libx264` |
| FFmpeg 许可 | LGPL-2.1-or-later | GPL-2.0-or-later（启用 GPL 部分后整体按 GPL） |
| DLL | avcodec-63 / avformat-63 / avutil-61 / swscale-10 / swresample-7 | 同名五个 DLL + `libx264-165.dll` |
| 解码、RTSP/ISAPI 取图、订阅、推理 | 可用（这些路径不调用编码器；vision 侧 onnxruntime.dll 为 MIT，与 FFmpeg 构建无关） | 可用 |
| S5 编码/存档/推流（`amc_encoder_*` / `amc_archive_*` / `amc_stream_*`） | 不可用：create/open 返回 `sdk.notSupported`（运行库缺 libx264 编码器），不静默降级 | 可用 |

判定口诀：**用到编码三入口才需要 GPL 构建；只消费视频与推理入口，LGPL minimal 档案即可，不引入 GPL。** 没有单独的编码能力位，运行库是否含 libx264 以实际 create/open 调用结果为准。

Rule of thumb: only the three encode entry points require the GPL build; decode, capture, subscription and all inference entry points run on the LGPL minimal profile and pull in no GPL code. There is no separate encode capability bit — the actual create/open result tells you whether the runtime carries libx264.

## What the package ships / 分发包里是什么

v0.3.0 起 Windows 运行包物理携带 GPL 构建闭包（材料锁 `sdk/third-party/materials-lock.json` 登记为 `ffmpeg-encode-gpl-build`：五 DLL + `libx264-165.dll`），即"开箱即用含编码"；FFmpeg 与 x264 许可文本随包分发，打包管线在生成时校验运行库实际许可与锁定许可文本一致，材料不齐拒绝正式分发。这同时意味着**包内 FFmpeg 二进制按 GPL 分发**。若你的产品分发不能接受 GPL：把 `runtime/ffmpeg` 替换为 LGPL minimal 档案的同名 DLL（动态库接口兼容，解码路径行为不变；S5 明确 notSupported），并按 LGPL 义务配齐该构建自己的源码/配置/声明材料。两个档案对应不同二进制，材料、哈希与许可状态不可互相套用。

If your distribution cannot accept GPL, substitute the LGPL minimal build's same-name DLLs (decode paths unchanged; S5 fails explicitly) and carry that build's own matching source/configuration/notices. Never mix the material status or license version of one profile onto the other build's binaries.

## Distribution obligations / 分发义务要点

- **LGPL-2.1-or-later（minimal 档案）**：动态链接不要求宿主开源。随二进制附 LGPL 许可文本与声明；向接收者提供该库二进制精确对应的源码与构建配置（minimal 档案为受控源码构建，匹配源码/构建材料随包 `licenses/` 提供）；保留最终用户替换、反向工程 DLL 的能力，不加技术或合同限制；修改过须声明。
- **GPL-2.0-or-later（编码构建：FFmpeg + libx264）**：分发这些二进制即触发 GPL——随附 GPL 许可文本与 x264 许可文本；向接收者提供与二进制精确对应的源码（FFmpeg 源码、构建配置与 x264 源码；构建档案在仓内 `.local` 留有匹配来源，分发时按 GPL 要求随附或另行提供）；与之结合形成的作品须可按 GPL 授权分发。注意许可组合：FrameBraid SDK 自有代码为 Apache-2.0，与 GPL-2.0-only 不兼容、与 GPL-3.0 单向兼容；FFmpeg/x264 的 GPL 部分为 "GPL-2.0-or-later"，分发方可选择按 GPL-3.0-or-later 履行组合分发，或让 GPL 运行库与自有代码保持独立分发。组合边界与义务解释请自行做法律复核，本页不构成法律意见。
- **ONNX Runtime（MIT）**：保留版权与许可声明及 ThirdPartyNotices；vision 侧运行库与 FFmpeg 构建选择无关。
- **VC 运行库**：不随包分发系统 DLL；需要时使用微软官方 Redistributable 安装器并遵守其条款，不复制 System32。

## Linux 与安卓 / Linux and Android

2026-12-03 起 FFmpeg 运行库在 Linux x86_64、Linux ARM64 与 Android arm64 上同样提供两档构建（构建入口见 [FFmpeg 运行库构建](../sdk/runtime/ffmpeg-build/README.md)）：

- **解码档：LGPL-2.1-or-later。** 与 Windows 的 LGPL minimal 档案同一口径；只做解码、取图、订阅与推理用这一档，不引入 GPL。
- **编码档：GPL-2.0-or-later。** 在解码档之上启用 GPL 与 libx264；与 Windows 随包的独立 `libx264-165.dll` 不同，这里的 libx264 编成位置无关静态库链入 libavcodec，不单独产出 x264 共享库。分发带编码档运行库的包时，按 GPL 对整个 FFmpeg 二进制履行义务，并随包提供 x264 与 FFmpeg 的对应源码和许可文本。
- 编码、存档写、推流三个入口必须用编码档；给解码档时入口返回 `sdk.notSupported`，不静默降级。SDK 自身 Apache-2.0 与 GPL 运行库一并分发时的组合边界沿上文「分发义务要点」既有口径。
- **两档都不含传输层加密（无 tls/https 协议）。** 各平台验证状态见 [交付状态](RELEASE_STATUS.md)。
- ONNX Runtime 在三个目标的包、校验值与许可文本，以及 x264 的许可文本，登记在[第三方材料](../sdk/third-party/README.md)的「Linux 与安卓」一节；分发安卓运行库须随附 MIT 许可与第三方声明（安卓包本身不带）。

Linux and Android ship the same two profiles: the decode profile is LGPL-2.1-or-later; the encode profile is GPL-2.0-or-later with libx264 statically linked (position-independent) into libavcodec rather than shipped as a separate DLL — distributing it triggers the GPL obligations for the whole FFmpeg binary along with the matching x264 and FFmpeg sources and license texts. The three encode entry points require the encode profile, and neither profile carries TLS. The ONNX Runtime packages, checksums and license texts for the three targets, along with the x264 license text, are registered in the "Linux and Android" section of the third-party materials README; distributing the Android runtime must attach the MIT license and the third-party notices (the AAR itself carries none).

## Decision record / 决策与登记

- 2026-10-29：编码运行库 GPL 化（x264 入闭包）经决策接受，x264 许可文本随包分发（提交 `1f8b8bf`，材料锁 scope 同步改写）。
- 2026-12-07：随包 Windows 编码档运行库按去除传输加密的配方重出（配方去 Schannel 与 https/tls 协议），材料锁五 DLL 哈希换新、`libx264-165.dll` 字节不变，构建记录 `sdk/runtime/ffmpeg-build/encode-20261207.json`。
- 2026-12-08：材料锁 `onnxruntime-directml` 组三件标记 `packagingScope=verification-only`（验证专用登记）：DirectML 验证溯源与组件身份保留在锁，不随 Windows 候选包分发；打包器对带该字段的组不强制实件，在 manifest `licensing.gaps` 显式注记，`licensing.status` 只由材料缺口决定（读数见 [验证记录](verification/complete-candidate-20261208.md)）。
- LGPL minimal 档案（`minimal-20261026`）保留为"无编码"场景的自备选项；其材料状态与许可版本只对该档案的二进制成立，不套用到 GPL 构建，反之亦然。

## 自动检查环境构件登记 / CI verification builds

2026-12-25 起，自动检查（议题 #130 第一批）按需下载 BtbN/FFmpeg-Builds 快照标签 `autobuild-2026-12-24-14-01` 的四件共享构建（2026-12-26 为第三批 ARM64 检查机补 Linux ARM64 两档），取件脚本 `scripts/sdk/fetch-ci-runtime-ffmpeg.py` 按下表哈希逐件核对，并与同标签发布页的 `checksums.sha256` 二次对账：

| 制品 | 平台/档位 | sha256 | 许可 | 用途 |
| --- | --- | --- | --- | --- |
| `ffmpeg-n9.1-58-gdc3fa0e87b-win64-lgpl-shared-9.1.zip` | win64 解码档 | `ef7f4a6d1a268cdff484d0d92d44746401b04aa2bfa6d3da08fd56f84417b9e5` | LGPL-2.1-or-later | 仅用于自动检查，不随产品分发 |
| `ffmpeg-n9.1-58-gdc3fa0e87b-linux64-lgpl-shared-9.1.tar.xz` | linux64 解码档 | `6b9b289c6f19180f04b43c3cc73293ba212da8b749a4323896787751f32811a8` | LGPL-2.1-or-later | 仅用于自动检查，不随产品分发 |
| `ffmpeg-n9.1-58-gdc3fa0e87b-win64-gpl-shared-9.1.zip` | win64 编码档（libx264） | `590a5ed3a7ce224f96afeb0732ceff800e0e2f5beb889d912efb1756d44fe94f` | GPL-2.0-or-later（FFmpeg + x264） | 仅用于自动检查，不随产品分发 |
| `ffmpeg-n9.1-58-gdc3fa0e87b-linux64-gpl-shared-9.1.tar.xz` | linux64 编码档（libx264 静态链入） | `14dccd23067a8741dd55aa105cf884560477e462d65115a599bdcb519fcd5060` | GPL-2.0-or-later（FFmpeg + x264） | 仅用于自动检查，不随产品分发 |
| `ffmpeg-n9.1-58-gdc3fa0e87b-linuxarm64-lgpl-shared-9.1.tar.xz` | linux-arm64 解码档 | `0c7701225925dcc1b27932bb256711a5dc400fbbeeba61f216a3bde46b776db0` | LGPL-2.1-or-later | 仅用于自动检查，不随产品分发 |
| `ffmpeg-n9.1-58-gdc3fa0e87b-linuxarm64-gpl-shared-9.1.tar.xz` | linux-arm64 编码档（libx264） | `8fd5ffa6b056838407ff9d71a3736ff4dbfac1a459e05d14756d2002d6492c78` | GPL-2.0-or-later（FFmpeg + x264） | 仅用于自动检查，不随产品分发 |

- LGPL 档（LGPL-2.1-or-later）覆盖解码/转换类用例；GPL 档（GPL-2.0-or-later）用于需要真实 libx264 的用例——编码六条与封装上下文创建一条（封装创建用到 H.264 编码器，LGPL 档返回 `media.ffmpegEncoderMissing`；清单 `scripts/sdk/ci-gates/camera-encode.txt`）。
- **GPL 档禁止入库、禁止进候选包**：仅存在于检查环境的临时目录，不提交、不随任何制品分发；其分发义务条款在本仓不触发，因为不分发。
- 运行库目录不进仓；构件缓存目录由检查工作流管理与回收。
- Linux ARM64 两档（2026-12-26 补登记，议题 #130 第三批）供 GitHub 托管的 `ubuntu-24.04-arm` 检查机取件，来源同为快照标签 `autobuild-2026-12-24-14-01`；归档内运行库 glibc 需求最高 2.28（检查机 Ubuntu 24.04 为 glibc 2.39，可装载），真装载自检在检查机首跑验证。

### ONNX Runtime CPU（自动检查用）

推理侧检查门（`scripts/sdk/ci-gates/vision-tier1.txt`，取件脚本 `scripts/sdk/fetch-ci-runtime-ort.py`：下载→sha256 核对→解包 `onnxruntime/capi/*`→装载自检）按需下载 PyPI 官方轮子，版本与哈希取自 PyPI 公开元数据 `https://pypi.org/pypi/onnxruntime/1.24.4/json`：

| 项 | 值 |
| --- | --- |
| 名称 / 版本 | ONNX Runtime CPU / 1.24.4 |
| Windows x64 轮子 | `onnxruntime-1.24.4-cp313-cp313-win_amd64.whl`，sha256 `3b6ba8b0181a3aa88edab00eb01424ffc06f42e71095a91186c2249415fcff93` |
| Linux x86_64 轮子 | `onnxruntime-1.24.4-cp313-cp313-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl`，sha256 `e30c972bc02e072911aabb6891453ec73795386c0af2b761b65444b8a4c4745f` |
| Linux ARM64 轮子 | `onnxruntime-1.24.4-cp313-cp313-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl`，sha256 `dc4aaed1e5e1aaacf2343c838a30a7c3ade78f13eeb16817411f929d04040a13` |
| 许可证 | MIT（轮子内 `onnxruntime/LICENSE` 与 `ThirdPartyNotices.txt`） |
| 用途 | 仅用于自动检查，不随产品分发 |
| 版本依据 | 本仓 `ort = "=2.0.0-rc.13"` feature `api-24`，对应 onnxruntime 1.24 线（见 `crates/vision/Cargo.toml`）；GPU 档不进检查环境 |

登记日期：2026-12-25。换源或换版须重核哈希并更新本节。

### OpenVINO CPU（自动检查用）

推理侧第三档检查门（`scripts/sdk/ci-gates/vision-tier3.txt`，取件脚本
`scripts/sdk/fetch-ci-runtime-openvino.py`：下载→sha256 核对→解包 `openvino/libs/*`→
装载自检取 buildNumber）按需下载 PyPI 官方轮子，版本与哈希取自 PyPI 公开元数据
`https://pypi.org/pypi/openvino/2026.5.1/json`：

| 项 | 值 |
| --- | --- |
| 名称 / 版本 | OpenVINO Runtime CPU（含 openvino_c、CPU 插件、ONNX 前端）/ 2026.5.1 |
| Windows x64 轮子 | `openvino-2026.5.1-23908-cp313-cp313-win_amd64.whl`，sha256 `1640e3b5c5c9b43c74ad75b6bd04da657b1302f3bab6cdb46372b3a362bb6b6d` |
| Linux x86_64 轮子 | `openvino-2026.5.1-23908-cp313-cp313-manylinux_2_28_x86_64.whl`，sha256 `8a237a208e312063189f97240c7f706382c6e5044ea5d30a0fc1c0ffe7df2d06` |
| Linux ARM64 轮子 | `openvino-2026.5.1-23908-cp313-cp313-manylinux_2_35_aarch64.whl`，sha256 `0d64efef1ce27dc08f43b2bdbb10f6a667876dc60f11d9697c55ce6e9405be4b` |
| 许可证 | Apache-2.0（PyPI 元数据 `license_expression`） |
| 用途 | 仅用于自动检查，不随产品分发 |
| 版本依据 | 本仓 `ov_sys` C 绑定按 2025.0.0/2025.1.0/2025.3.0/2026.1.0 四线核对符号集（见 `crates/vision/src/engine/ov_sys.rs` 头注，期望版本线 2025.x/2026.x）；GPU 插件虽在轮子内但不进检查用例，GPU 真机门留设备渠道 |

注意：检查环境用的版本（2026.5.1）与本机开发验证件 `.local/runtimes/ov-cpu-only-124`（2025.0.0，ORT OpenVINO EP 形态的旧档）不同；两份运行库各自的行为以各自环境实跑为准，检查门结论以检查机为准。

登记日期：2026-12-26。换源或换版须重核哈希并更新本节。

### MediaMTX（自动检查用）

回环流媒体检查门（`scripts/sdk/ci-gates/python-tier1.txt` 的回环流媒体段（探测预算、断流恢复、重配；推拉流等后续批次接入），取件脚本
`scripts/sdk/fetch-ci-runtime-mediamtx.py`：下载→sha256 核对→发布页 `checksums.sha256` 二次对账→解包→`--version` 自检）
按需下载 bluenviron/mediamtx 官方发布，版本与哈希取自发布页
`https://github.com/bluenviron/mediamtx/releases/tag/v1.23.0`：

| 项 | 值 |
| --- | --- |
| 名称 / 版本 | MediaMTX / v1.23.0（官方最新稳定发布；仓内测试配置所用配置键自 v1.21.3 起可用（已实测），四份测试配置写手的 `rtspTransports`/`moq`/`authMethod: internal` 等键均接受） |
| Windows x64 资产 | `mediamtx_v1.23.0_windows_amd64.zip`，sha256 `4bd2a2d5347c9644faa1479aacfb6bd7d376870f4b27a60de829ac8d3c5a1534` |
| Linux x86_64 资产 | `mediamtx_v1.23.0_linux_amd64.tar.gz`，sha256 `cd82c51ba450f2a495a54e3a2780c63cfe06fc2686ef453171b71759f1c30bbc` |
| Linux ARM64 资产 | `mediamtx_v1.23.0_linux_arm64.tar.gz`，sha256 `012019f4a4b63f3b6a0fded157ec849b0731e16a650e074ce0111f6769dbb8ef`（出处＝同页官方 `checksums.sha256`，2026-12-28 实下载核对一致；用于 ARM64 检查机的回环流媒体门） |
| 许可证 | MIT（发布归档内 `LICENSE` 原文核实） |
| 用途 | 仅用于自动检查，不随产品分发 |
| 版本依据 | 流媒体服务只进自动检查环境（不进仓、不进候选包）；取官方最新稳定发布，仓内测试配置所用配置键自 v1.21.3 起可用（已实测） |

登记日期：2026-12-26。换源或换版须重核哈希并更新本节。

相关入口：[第三方材料](../sdk/third-party/README.md) · [接入说明](../sdk/INTEGRATION.md) · [交付状态](RELEASE_STATUS.md)
