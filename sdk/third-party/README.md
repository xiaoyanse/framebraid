# Third-party materials / 第三方材料

[Project license](../../LICENSE) · [NOTICE](../../NOTICE) · [Release checklist](../../docs/RELEASE_CHECKLIST.md)

Original FrameBraid code is Apache-2.0. This does not relicense FFmpeg, ONNX Runtime, compiler runtimes, models or other dependencies. Original license texts in this directory must not be reformatted or have their copyright holders replaced.

FrameBraid 自有代码采用 Apache-2.0，不改写 FFmpeg、ONNX Runtime、编译器运行时、模型及其他依赖许可。原始许可文本不格式化、不替换版权人。

## What is in this checkout? / 仓库包含什么？

- Original license texts, the historical [materials lock](materials-lock.json), and the reviewed [minimal runtime profile](profiles/minimal-20261026.json).
- No runtime DLLs, FFmpeg source archive, controlled build-materials archive or model weights.
- ONNX Runtime's ThirdPartyNotices for the Android runtime is now a local file, [onnxruntime/ThirdPartyNotices.txt](onnxruntime/ThirdPartyNotices.txt) (added 2026-12-03, taken from the members of the PyPI `onnxruntime` 1.24.1 CPU wheels); the Windows-wheel copy registered in the profile stays an external material identified by archive member and SHA-256.

包含许可原文、历史锁及受控档案，不附运行库、FFmpeg 源码/构建材料大包或模型。安卓运行库随附的 ORT ThirdPartyNotices 已于 2026-12-03 取自 PyPI `onnxruntime` 1.24.1 CPU wheel 成员入库；profile 登记的 Windows wheel 那份仍是归档成员＋指纹的外部材料，不在此目录。

The Windows release package physically includes the matching FFmpeg source/build archives and ORT ThirdPartyNotices under `licenses/`. The source-only checkout remains separate; see [current candidate status](../../docs/RELEASE_STATUS.md).

Windows 发布包在 licenses/ 附齐上述匹配材料；源码仓库的内容边界保持独立。

## Reviewed runtime profiles / 已审运行库档案

| Profile | Purpose and limit / 用途与限制 |
| --- | --- |
| `minimal-20261026` | Controlled FFmpeg source build, LGPL-2.1-or-later, no external media libraries; exact sources/configuration/toolchain notices still accompany binary distribution / 受控精简构建，二进制仍须配匹配源码、配置和工具链声明 |
| Historical default `materials-lock.json` | Old BtbN FFmpeg LGPL-3.0-or-later build; static-dependency source/notice closure incomplete, not for formal distribution / 旧 BtbN 构建材料闭包未齐，不用于正式分发 |

The profiles describe different binaries. Never apply the minimal profile's material status or LGPL version to old BtbN DLLs.

两个档案对应不同二进制，不把精简档案许可与材料状态套到旧 DLL。

## ONNX Runtime / 推理运行库

The recorded CPU DLL comes from `onnxruntime-openvino==1.24.1`, cp312/cp312/win_amd64, with fixed wheel/member hashes. The SDK validation uses the CPU core only; this is not an OpenVINO/CUDA provider bundle. Other wheel builds or provider packages need separate matching materials and validation. The original MIT LICENSE is in [onnxruntime/LICENSE](onnxruntime/LICENSE). The three DirectML binaries registered in the lock carry `packagingScope: "verification-only"` (added 2026-12-08): they remain registered for verification provenance and component identity, are not shipped in Windows candidate packages, and the packager records their exclusion explicitly in the manifest `licensing.gaps` instead of requiring the files.

已验 CPU DLL 来源与哈希固定，仅使用 CPU 核心，不表示附带 OpenVINO/CUDA provider。其他 wheel 或 provider 单独核材料及功能。锁内登记的 DirectML 三件自 2026-12-08 标记 `packagingScope: "verification-only"`（验证专用）：登记保留其验证溯源与组件身份，不随 Windows 候选包分发；打包器不再强制其实件，改为在 manifest `licensing.gaps` 显式注记「候选包未含该组」。

## Acquiring materials / 取得材料

Maintainer tools live under `scripts/sdk/` at the repository root. The downloader accepts an absolute output directory outside the checkout, then an optional profile name:

```text
node scripts/sdk/fetch-third-party-materials.mjs <absolute-materials-directory> minimal-20261026
```

This command downloads only locked HTTPS artifacts and verifies size/hash. The minimal profile also requires the exact reviewed `ffmpeg-sdk-minimal-20261026-build-materials.zip`, available as a separate v0.1.0 release asset and inside the Windows package. A newly rebuilt ZIP with different bytes does not satisfy the old lock. The tool intentionally fails rather than inventing or silently accepting it. Network availability is separate from hash validation.

下载器仅取锁定 HTTPS 工件并校验。精简档案的已审构建材料 ZIP 在 v0.1.0 Release 单独提供，也包含在 Windows 包内；不能把不同字节的新 ZIP 冒充原档案。未具备会明确失败，不静默跳过。

For new runtimes, capture their own source, build configuration, dependency notices and provenance, then review/update the material profile deliberately. A generic link to ffmpeg.org or a hash without actual source availability does not provide corresponding source to recipients.

新构建须登记自身源码、配置、依赖许可和来源，再审档案，不以泛指上游网址或只有哈希代替向接收者提供对应源码。

## Linux 与安卓 / Linux and Android

Local candidates for Linux x86_64, Linux ARM64 and Android arm64 package FFmpeg and ONNX Runtime separately from the SDK. FFmpeg has a decode profile (LGPL-2.1-or-later) and an encode profile (GPL-2.0-or-later, with libx264 linked statically). The ONNX Runtime archive contains the MIT CPU core. The SDK candidate includes [the third-party declarations](NOTICE.md), and each runtime archive includes its matching license texts and build or upstream provenance record. The [machine-readable profile](unix-runtime-materials.json) pins the ORT upstream archives and members and the FFmpeg and ORT license texts; the profile's top-level `version` is the default for platforms without an explicit `version` (Linux ARM64 has carried its own `version` since 2026-12-09). Standalone ORT verification hashes the actual library and compares its filename and digest with the platform profile.

Linux x86_64、Linux ARM64 与 Android arm64 本地候选把 FFmpeg、ONNX Runtime 与 SDK 分开归档。FFmpeg 提供解码档（LGPL-2.1-or-later）和编码档（GPL-2.0-or-later，静态链入 libx264），ONNX Runtime 档包含 MIT CPU 核心。SDK 候选随附[第三方声明](NOTICE.md)，每个运行库档包随附相符的许可原文和构建或上游来源记录。[机器可读档案](unix-runtime-materials.json)固定 ORT 上游整包、成员及 FFmpeg 和 ORT 许可原文摘要；档案顶层 `version` 是未显式声明 `version` 的平台的缺省值（Linux ARM64 自 2026-12-09 起在平台条目自带 `version`）。ORT 独立回验重新计算包内实际库文件的摘要，并与档案的固定文件名和成员摘要比对。

### ONNX Runtime packages / 推理运行库的包

| Target / 目标 | Package / 包文件名 | Official source / 官方来源 | Version / 版本 | Size (bytes) / 大小 | Archive checksum / 归档摘要 | Taken library / 取用的库文件 |
| --- | --- | --- | --- | --- | --- | --- |
| Linux x86_64 | `onnxruntime-1.24.1-cp312-cp312-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl` | PyPI（公布 SHA-256） | 1.24.1 | 17,098,191 | PyPI 公布 SHA-256 `34b6119526eda12613f0d0498e2ae59563c247c370c9cef74c2fc93133dde157` ＝ 本地重算 | 包内 `onnxruntime/capi/libonnxruntime.so.1.24.1`，22,052,768 字节，SHA-256 `94ac52f650e195b784587e1cb7d25b4bf074048b50fa9a7127795b2ed34db22e` |
| Linux ARM64 | `onnxruntime-1.27.0-cp312-cp312-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl` | PyPI（公布 SHA-256） | 1.27.0 | 16,438,140 | PyPI 公布 SHA-256 `c6fddce0539a4898c7bef35b052ffd37935b2190e35488eab99ce91887743ea1` ＝ 本地重算 | 包内 `onnxruntime/capi/libonnxruntime.so.1.27.0`，20,001,880 字节，SHA-256 `9275ef52956228686ae47b0219f67476a1148505084bdc5571e7bf1bf69b11f2` |
| Android arm64 | `onnxruntime-android-1.24.1.aar` | Maven Central `com/microsoft/onnxruntime/onnxruntime-android/1.24.1/` | 1.24.1 | 40,806,767 | Maven 公布 SHA-1 `b9eb4ff98f80c0a3efc7904139490082d6041112` ＝ 本地重算；SHA-256 为本地重算值 `133134e2b01ffb91f8f66d46a3149f7fe402ac2e3e2d1df4f8fc679e999689f6`（上游未公布） | 包内 `jni/arm64-v8a/libonnxruntime.so`，25,763,824 字节，SHA-256 `71592ea77d4e6aed7877bbc3139a15cb77785c7d2a5b273c2832c3e56aca91b4` |

Each taken library is byte-for-byte identical to the library actually deployed for platform validation (the Linux ARM64 1.24.1 member matched the library in use on the ARM64 device; re-registration on 2026-12-09). The wheels additionally contain `libonnxruntime_providers_shared.so` and the AAR contains the Java-side `libonnxruntime4j_jni.so`; neither is deployed and neither is part of this registration. The Android package contains no `libc++_shared.so`, and the taken library does not need it.

三个取用库与各平台验证时实际部署的库逐字节一致（Linux ARM64 的 1.24.1 成员与设备上在用库哈希一致；2026-12-09 重新登记换版）。wheel 里另有 `libonnxruntime_providers_shared.so`、AAR 里另有 Java 用的 `libonnxruntime4j_jni.so`，都没有部署、不在登记的取用范围。安卓包里没有 `libc++_shared.so`，取用库也不需要它。

Linux ARM64 line change (2026-12-09, Refs #77): the packaged CPU wheel for this target moves from 1.24.1 to 1.27.0 (the first upstream release containing the PR #28344 fix). The 1.24.1 manylinux aarch64 CPU library aborts during load-time static initialization on ARM64 Linux devices where some CPU cores are offline (kernel-level present/online mismatch); 1.27.0 was verified working on the affected device during diagnostics (CreateEnv via C API v24), and 1.27.0 is the newest patch release of the 1.27 line on PyPI. Windows x64 and Linux x86_64 registrations stay on 1.24.1; the Android AAR is unchanged.

Linux ARM64 线变更（2026-12-09，Refs #77）：该目标的随包 CPU 轮从 1.24.1 换为 1.27.0（上游 PR #28344 修复的首个发布版）。1.24.1 的 manylinux aarch64 CPU 运行库在「部分 CPU 核离线」（内核级 present/online 失配）的 ARM64 Linux 设备上装载期静态初始化即中止；诊断批次已在受影响设备实测 1.27.0 正常（C API v24 口径 CreateEnv 成功），1.27.0 为 PyPI 上 1.27 线最新补丁版。Windows x64 与 Linux x86_64 登记保持 1.24.1；安卓 AAR 不变。

### ONNX Runtime GPU（Jetson / Linux aarch64，不随包再分发）

登记 Jetson（JetPack 6.2 家族、CUDA 12.6）的 GPU 推理运行库获取来源（2026-12-07 开发期登记，**开发完成、未实测**；登记不构成已验收）。本条目是获取来源与口径登记，**不随包再分发**：该 wheel 及任何 NVIDIA 依赖（cuDNN/cuBLAS/TensorRT）都不进 SDK 包，依赖设备系统库（JetPack 系统级提供 cuDNN/cuBLAS，CUDA 驱动库 `libcuda.so.1` 由驱动包提供）——不捆绑故 NVIDIA 再分发条款不触发，此为「不随包、依赖设备系统库」口径的判断依据。`onnxruntime_gpu` wheel 不下载进仓，下表哈希**取自公开索引页锚、未经本地重算**（未下载 wheel；设备验证批次须下载后本地重算比对）。

| 项目 / Item | 内容 / Content |
| --- | --- |
| 归属产品线 | AM-Percept（vision SDK）Jetson CUDA 推理一期（openspec change `enable-jetson-cuda-inference`） |
| wheel | `onnxruntime_gpu-1.24.0-cp310-cp310-linux_aarch64.whl` |
| 来源索引 | jetson-ai-lab `jp6/cu126` 简单索引：`https://pypi.jetson-ai-lab.io/jp6/cu126/+simple/onnxruntime-gpu/`（2026-12-07 实测 200） |
| SHA-256 | `d980b934b9a29c1a9d6f39751edd7662b69fadd75556a10ff363773a58ce0950`（索引页锚公布值，2026-12-07 只读索引页取，未下载、未本地重算） |
| 版本一致性 | GPU 线 1.24.0 与 CPU 线版本对照（`unix-runtime-materials.json`；Linux ARM64 CPU 线自 2026-12-09 起为 1.27.0，Linux x86_64 CPU 线仍 1.24.1）：版本差对每进程单 ORT 合同与 API 兼容面的影响列设备验证核对项，方案层不预设结论 |
| 许可条款 | ONNX Runtime 运行库 MIT（同 [onnxruntime/LICENSE](onnxruntime/LICENSE) 线）；wheel 内声明文本随包核对；NVIDIA 依赖不捆绑、用设备系统库，再分发条款不触发（见上） |
| 获取渠道风险 | 渠道唯一性：该索引是当前唯一公开获取渠道（官方 PyPI GPU wheel 为 CUDA ≥12.8 基线，不满足 CUDA 12.6 设备）；索引稳定性：jetson-ai-lab 主机 2026-12-07 实测从 `pypi.jetson-ai-lab.dev` 迁移到 `pypi.jetson-ai-lab.io`，旧主机整仓 410 Gone（永久移除）——升级/换源前先复核索引可达性，哈希以设备验证批次本地重算为准 |

### License texts / 许可与声明文本

The CPU wheels carry the same MIT `onnxruntime/LICENSE` (1,073 bytes, SHA-256 `2f07c72751aed99790b8a4869cf2311df85a860b22ded05fa22803587a48922c`) and the same `onnxruntime/ThirdPartyNotices.txt` (325,054 bytes, SHA-256 `0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2`) across both registered lines — Linux x86_64 at 1.24.1 and Linux ARM64 at 1.27.0 (since 2026-12-09); the 1.27.0 cp312 aarch64 wheel's two texts are byte-for-byte identical to the 1.24.1 ones (verified by direct download and member hashing on 2026-12-09), so this directory's copies cover both versions and no per-version texts are kept. The LICENSE text is word-for-word identical to [onnxruntime/LICENSE](onnxruntime/LICENSE) in this directory; only line endings differ (the repository copy is CRLF, 1,094 bytes). The notices fingerprint registered here differs from the Windows-wheel notices fingerprint recorded in the historical materials lock (`fb0af774…`) — each wheel ships with its own copy and they are not interchangeable. The Android AAR carries no license text at all (the Maven coordinate publishes only the aar, sources.jar, javadoc.jar and pom, with a one-line MIT declaration in the pom), so distribution of the Android runtime must attach the MIT license and the third-party notices instead. As of 2026-12-03 this directory carries both texts for the Android runtime: [onnxruntime/LICENSE](onnxruntime/LICENSE) (CRLF, 1,094 bytes) and [onnxruntime/ThirdPartyNotices.txt](onnxruntime/ThirdPartyNotices.txt) (LF, 325,054 bytes, SHA-256 `0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2`), both taken from the members of the PyPI `onnxruntime` 1.24.1 CPU wheels, whose x64 and ARM64 builds carry byte-for-byte identical copies of each text (verified by direct downloads of both wheels on 2026-12-03). Evidence limit: the upstream GitHub repository (`microsoft/onnxruntime`) was unreachable on 2026-12-03 — web, API, raw and codeload endpoints all returned 404 — so the `v1.24.1` tag bytes could not be fetched directly and the identity of the wheel copies with the tag bytes is not independently proven. The repository LICENSE copy is CRLF while the wheel members are LF; after normalizing line endings the license texts are byte-for-byte identical.

两条登记线上的 CPU 轮带同一份 MIT `onnxruntime/LICENSE`（1,073 字节，SHA-256 `2f07c72751aed99790b8a4869cf2311df85a860b22ded05fa22803587a48922c`）与同一份 `onnxruntime/ThirdPartyNotices.txt`（325,054 字节，SHA-256 `0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2`）：Linux x86_64 为 1.24.1，Linux ARM64 自 2026-12-09 起为 1.27.0；1.27.0 cp312 aarch64 轮内两份文本与 1.24.1 轮内逐字节相同（2026-12-09 直接下载并按成员哈希实测），本目录两份文本继续覆盖两个版本，不按版本另存副本。LICENSE 文本与本目录 [onnxruntime/LICENSE](onnxruntime/LICENSE) 逐字一致、仅行尾不同（仓内件为 CRLF，1,094 字节）。本节登记的 ThirdPartyNotices 指纹与历史材料锁里 Windows wheel 那份指纹（`fb0af774…`）不同——各随各的二进制分发，不可互替。安卓 AAR 本身不带任何许可文本（Maven 该坐标只发布 aar、sources.jar、javadoc.jar 与 pom 四类制品，pom 仅一行 MIT 声明），分发安卓运行库改为随附 MIT 许可与第三方声明。2026-12-03 起本目录已带这两份文本：[onnxruntime/LICENSE](onnxruntime/LICENSE)（CRLF，1,094 字节）与 [onnxruntime/ThirdPartyNotices.txt](onnxruntime/ThirdPartyNotices.txt)（LF，325,054 字节，SHA-256 `0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2`），取自 PyPI `onnxruntime` 1.24.1 CPU wheel 的成员，x64 与 ARM64 两包内逐字节相同（2026-12-03 双包独立下载实测）。证据边界：上游 GitHub 仓库（`microsoft/onnxruntime`）2026-12-03 实测不可达（网页、API、raw、codeload 均 404），`v1.24.1` 标签原文未能直取，wheel 副本与标签字节的同一性未经独立证明。

### FFmpeg and x264 / FFmpeg 与 x264

Both Unix profiles are built from the same FFmpeg commit `303510f9d1` source archive used on Windows (archive SHA-256 `5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a`) and the pinned x264 source (commit `c24e06c2e184345ceb33eb20a15d1024d9fd3497`, source archive SHA-256 `090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689`, X264_BUILD 164; x264 is linked as a position-independent static library into libavcodec). Build entry: [FFmpeg runtime build](../runtime/ffmpeg-build/README.md). The decode profile is LGPL-2.1-or-later; the encode profile is GPL-2.0-or-later. This directory now adds the two original texts `ffmpeg/COPYING.GPLv2` (18,092 bytes, SHA-256 `8177f97513213526df2cf6184d8ff986c675afb514d4e68a404010521b880643`) and `x264/COPYING` (17,992 bytes, SHA-256 `32b1062f7da84967e7019d01ab805935caa7ab7321a7ced0e30ebe75e5df1670`); together with `ffmpeg/COPYING.LGPLv2.1` and `ffmpeg/LICENSE.md.original` they form the license texts for the two Unix profiles. The decode archives themselves carry no license texts; neither does the Android AAR above.

Unix 两档与 Windows 用同一 FFmpeg 提交 `303510f9d1` 的源码归档（SHA-256 `5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a`）与钉死的 x264 源码（提交 `c24e06c2e184345ceb33eb20a15d1024d9fd3497`，源码包 SHA-256 `090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689`，X264_BUILD 164；x264 以位置无关静态库链入 libavcodec）。构建入口：[FFmpeg 运行库构建](../runtime/ffmpeg-build/README.md)。解码档 LGPL-2.1-or-later；编码档 GPL-2.0-or-later。本目录新增两份原始文本 `ffmpeg/COPYING.GPLv2`（18,092 字节，SHA-256 `8177f97513213526df2cf6184d8ff986c675afb514d4e68a404010521b880643`）与 `x264/COPYING`（17,992 字节，SHA-256 `32b1062f7da84967e7019d01ab805935caa7ab7321a7ced0e30ebe75e5df1670`），与 `ffmpeg/COPYING.LGPLv2.1`、`ffmpeg/LICENSE.md.original` 一起构成 Unix 两档运行库的许可文本。解码档归档本身不带许可文本；上节的安卓 AAR 同样不带。

### Transport-encryption chain (tls profile) / 传输层加密档的 TLS 链

本节原登记 Unix tls 档的第三方材料：GnuTLS、Nettle（含 libhogweed）、libtasn1 与 GMP 的钉源归档与哈希表、随分发许可取材、Linux x86_64 候选依赖核对及「加密档另包待审材料」清单。该档已于 2026-12-07 随相机加密接入整体移除下线（议题 #48），不再登记。本节原文归档至 `.local/archive/remove-encrypted-20261207/`（`third-party-README-018aefd.md`）。现状：仓库内不再有加密档的材料清单，`materials-lock.json` 与 `unix-runtime-materials.json` 无相关条目，不再有加密档待审材料。

### Per-platform components / 按平台的第三方组件与系统前置

| Component / 组件 | Windows x64 | Linux x86_64 | Linux ARM64 | Android arm64 |
| --- | --- | --- | --- | --- |
| FFmpeg 解码档 | BtbN `ffmpeg-N-127941-g303510f9d1-win64-lgpl-shared.zip`（提交 `303510f9d1`）；文本：仓内 `sdk/third-party/ffmpeg/`（LGPLv3 `da7eabb7…`、GPLv3 `8ceb4b9e…`、LICENSE.md.original `e6dc72d5…`）+ profile 期望「LGPL version 2.1 or later」 | `ffmpeg-decode-profile-unix/linux-x64-runtime.tgz`（同提交）；LGPL-2.1-or-later；归档内不带许可文本 | 同一构建路线（设备在用份已核）；LGPL-2.1-or-later；主机上单独的 arm64 解码档归档未取到读数 | `android-arm64-runtime.tgz`（同提交）；LGPL-2.1-or-later；归档内不带许可文本 |
| FFmpeg 编码档 | 五 DLL（avcodec/avformat/avutil/swresample/swscale，lock artifact `ffmpeg-encode-gpl-build`）+ MSYS2 预编译 `libx264-165.dll`（已核对包级来源，见下）；FFmpeg 许可文本见既有材料锁（GPLv3、LGPLv3、LICENSE.md.original） | `x64-encode-bundle.tgz`；GPL-2.0-or-later；随构建留档 GPLv2 / LGPLv2.1 / LICENSE.md / x264-COPYING 四件 | `arm64-encode-bundle.tgz`；GPL-2.0-or-later；同上四件 | `runtime/` 目录直出；GPL-2.0-or-later；同上四件 |
| x264 | `libx264-165.dll`（build 165，MSYS2 `0.165.r3222.b35605a-2` 软件包成员，元数据许可字段为 `custom`） | 源码 `c24e06c2` build 164，PIC 静态链入 libavcodec；GPL-2.0-or-later（文本 x264-COPYING `32b1062f…`） | 同左，文本同哈希 | 同左，文本同哈希 |
| ONNX Runtime | CPU：`onnxruntime_openvino-1.24.1` wheel → `onnxruntime.dll`（`66e62f7b…`）；DML：`onnxruntime-directml-1.24.4` → 3 DLL；MIT，LICENSE 在仓（`c250d627…`，CRLF），ThirdPartyNotices 为外部材料 | PyPI cp312 manylinux wheel（整包 `34b61195…`）；MIT，包内 LICENSE+TPN（`2f07c727…`/`0e07b95f…`） | PyPI cp312 aarch64 wheel 1.27.0（2026-12-09 起，整包 `c6fddce0…`，成员 `9275ef52…`）；MIT，包内 LICENSE+TPN（`2f07c727…`/`0e07b95f…`）与 x64 同哈希 | Maven `onnxruntime-android-1.24.1.aar`（公布 SHA-1 `b9eb4ff9…`）；MIT（上游）；AAR 内无许可文本 |
| Rust 依赖 | 114 包（多 `windows-link 0.2.1`、`windows-sys 0.61.2`）（2026-12-07 复核更新；加密依赖移除后许可清单 123 包） | 112 包 | 112 包 | 112 包 |
| 系统前置 | SDK 两个库的直接依赖全是系统 DLL；VC 运行库按既有口径不随包分发 | SDK 两个库的直接依赖全是系统库；ONNX Runtime 依赖宿主的 `libstdc++.so.6` 与 `libgcc_s.so.1`，不随包分发 | 同左（SDK 库另需加载器 `ld-linux-aarch64.so.1`） | SDK 两个库的直接依赖全是系统库；ONNX Runtime 依赖系统的 `liblog.so` 与 `libandroid.so` |

The package sets resolved for all four targets are covered by [rust/inventory.json](rust/inventory.json) (zero missing): the three new targets resolve 112 packages each including build dependencies, while the Windows target resolves 114 and additionally carries `windows-link 0.2.1` and `windows-sys 0.61.2`. Re-checked 2026-12-07 after the encryption-dependency removal (license inventory: 123 packages); re-check with `cargo tree --workspace --locked --offline --target <目标> -e normal,build --prefix none` and compare the name-plus-version set against the inventory. On all four platforms the two SDK libraries depend only on system libraries; the non-system files shipped alongside are the five FFmpeg libraries and the single ONNX Runtime library.

四个目标解析出的包集合全部被 [rust/inventory.json](rust/inventory.json) 覆盖（缺失 0）：三个新目标各 112 包（含构建依赖），Windows 目标 114 包，多出 `windows-link 0.2.1` 与 `windows-sys 0.61.2`（2026-12-07 复核更新；加密依赖移除后许可清单 123 包）。复核命令：`cargo tree --workspace --locked --offline --target <目标> -e normal,build --prefix none`，输出去掉带本地路径的 workspace 成员行后取「名+版本」集合与清单比对。四个平台的 SDK 两个库直接依赖全是系统库；随包的非系统件只有 FFmpeg 五件与 ONNX Runtime 一件。

### Windows encode rebuild / Windows 编码档重出（2026-12-07）

随包 Windows FFmpeg 编码档五 DLL 已按去除传输加密的配方重出（配方去 Schannel 与 https/tls 协议，协议为 file、tcp、udp、rtp、http、rtmp；构建记录 [encode-20261207.json](../runtime/ffmpeg-build/encode-20261207.json) 为凭据），材料锁五件哈希换新：avcodec-63 `d8850319…`→`f9ee483f…`、avformat-63 `81a35c82…`→`d64fcd60…`、avutil-61 `dbad7b69…`→`5a7eaa92…`、swscale-10 `929012a0…`→`293163f4…`、swresample-7 `2550145b…`→`6972b455…`。换因为重出去传输加密组件，不是为过检查重算哈希；`libx264-165.dll`（`3cda80e1…`）为 MSYS2 同版软件包成员，字节不变、登记不变。旧哈希对应的上一批编码档构建（含未被调用的 TLS 实现）随本次换新退役，不再分发。

### Windows x264 provenance / Windows x264 来源

The Windows encode build's `libx264-165.dll` matches `mingw64/bin/libx264-165.dll` in the MSYS2 `mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2-any.pkg.tar.zst` package. The archive SHA-256 is `1d47bc2ebe6211c745db7304ed2e8f5959c857392b7974dea0404764d31f9574`; the member matches the existing lock's SHA-256 `3cda80e1c872fe1aae0bc8cd62cec6bb729a0bac6365697488783ab48e7651d7`. Package metadata labels its license `custom`. This establishes byte provenance for the existing DLL. [MSYS2 archive](https://repo.msys2.org/mingw/mingw64/mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2-any.pkg.tar.zst)

Windows 编码档的 `libx264-165.dll` 与 MSYS2 `mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2-any.pkg.tar.zst` 中的 `mingw64/bin/libx264-165.dll` 逐字节匹配。软件包 SHA-256 为 `1d47bc2ebe6211c745db7304ed2e8f5959c857392b7974dea0404764d31f9574`，成员 SHA-256 为 `3cda80e1c872fe1aae0bc8cd62cec6bb729a0bac6365697488783ab48e7651d7`，与既有材料锁一致。软件包元数据许可字段为 `custom`。此记录用于确认现有 DLL 的字节来源，分发材料仍待评审。[MSYS2 软件包](https://repo.msys2.org/mingw/mingw64/mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2-any.pkg.tar.zst)

### Open items / 未闭合项

Distribution review remains open; the transport-encryption profile was removed with the 2026-12-07 encrypted-input removal and is no longer an open item.

Known risk, accepted 2026-12-03 (decision maker): the ONNX Runtime source repository was unreachable that day (web, API, raw and clone endpoints all returned 404, anonymous and authenticated alike, while control repositories and the official site responded) and its cause is not externally determinable. The binaries in use come from PyPI and Maven Central, which remain reachable, and their published or recomputed checksums are registered above; they continue to be used. What is affected is only the path of verifying bytes against an upstream tag — re-check reachability before any version upgrade, and keep recording wheel-member hashes as the provenance for license texts.

- 正式分发路线与许可闭包仍须评审。
- 加密档已记录 Linux x86_64 候选和 Linux ARM64 源码 GMP 的原生构建与迁移装载。Android ARM64 仅为实验档，默认信任根、16 KiB 页及 SDK RTSPS 仍待验证。（2026-12-07 产品方向调整：加密档随相机加密接入移除整体移出范围，上句为历史记录。）
- 已知风险（2026-12-03 决策人接受）：ONNX Runtime 上游源码仓库当日不可达（网页、API、raw、克隆通道匿名与登录态全部 404，对照仓与官网正常），原因从外部无法判定。在用的二进制取自 PyPI 与 Maven Central，两处可达、公布或重算的校验值已登记在上文，继续使用；受影响的只是「按上游标签核对字节」这条路径——升级版本前先复核可达性，许可文本继续以 wheel 成员哈希作为来源依据。

## Distribution gates / 分发检查

Resolved Windows Cargo dependency originals and the reproducible inventory are
now in [rust/](rust/README.md), separate from native runtime profiles.

当前 Windows Cargo 依赖的原始声明与清单见 rust/，与原生运行库档案分开。

- Keep SDK Apache-2.0, FFmpeg LGPL, ORT MIT and other component requirements distinct.
- Review all Rust/native dependencies for the actual packaged build, not just the two major runtimes.
- Include matching runtime manifests, originals, source/build materials and dependency notices when distributing binaries.
- Allow replacement of compatible FFmpeg dynamic libraries and preserve LGPL rights; do not add restrictions that defeat them.
- Do not redistribute arbitrary Windows system DLLs. Use the official Microsoft redistributable when required, under its terms.
- No legal approval, source publication or binary publication is asserted by this document.

SDK 与各依赖许可分别履行，按实际构建审全部依赖，二进制附准确材料。保留 LGPL 权利，不随意分发系统 DLL。本说明不代替发布批准。
