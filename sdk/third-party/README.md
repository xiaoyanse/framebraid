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

The recorded CPU DLL comes from `onnxruntime-openvino==1.24.1`, cp312/cp312/win_amd64, with fixed wheel/member hashes. The SDK validation uses the CPU core only; this is not an OpenVINO/CUDA provider bundle. Other wheel builds or provider packages need separate matching materials and validation. The original MIT LICENSE is in [onnxruntime/LICENSE](onnxruntime/LICENSE).

已验 CPU DLL 来源与哈希固定，仅使用 CPU 核心，不表示附带 OpenVINO/CUDA provider。其他 wheel 或 provider 单独核材料及功能。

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

Local candidates for Linux x86_64, Linux ARM64 and Android arm64 package FFmpeg and ONNX Runtime separately from the SDK. FFmpeg has a decode profile (LGPL-2.1-or-later) and an encode profile (GPL-2.0-or-later, with libx264 linked statically). The ONNX Runtime archive contains the MIT CPU core. The SDK candidate includes [the third-party declarations](NOTICE.md), and each runtime archive includes its matching license texts and build or upstream provenance record. The [machine-readable profile](unix-runtime-materials.json) pins the ORT upstream archives and members and the FFmpeg and ORT license texts. Standalone ORT verification hashes the actual library and compares its filename and digest with the platform profile.

Linux x86_64、Linux ARM64 与 Android arm64 本地候选把 FFmpeg、ONNX Runtime 与 SDK 分开归档。FFmpeg 提供解码档（LGPL-2.1-or-later）和编码档（GPL-2.0-or-later，静态链入 libx264），ONNX Runtime 档包含 MIT CPU 核心。SDK 候选随附[第三方声明](NOTICE.md)，每个运行库档包随附相符的许可原文和构建或上游来源记录。[机器可读档案](unix-runtime-materials.json)固定 ORT 上游整包、成员及 FFmpeg 和 ORT 许可原文摘要。ORT 独立回验重新计算包内实际库文件的摘要，并与档案的固定文件名和成员摘要比对。

### ONNX Runtime packages / 推理运行库的包

| Target / 目标 | Package / 包文件名 | Official source / 官方来源 | Version / 版本 | Size (bytes) / 大小 | Archive checksum / 归档摘要 | Taken library / 取用的库文件 |
| --- | --- | --- | --- | --- | --- | --- |
| Linux x86_64 | `onnxruntime-1.24.1-cp312-cp312-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl` | PyPI（公布 SHA-256） | 1.24.1 | 17,098,191 | PyPI 公布 SHA-256 `34b6119526eda12613f0d0498e2ae59563c247c370c9cef74c2fc93133dde157` ＝ 本地重算 | 包内 `onnxruntime/capi/libonnxruntime.so.1.24.1`，22,052,768 字节，SHA-256 `94ac52f650e195b784587e1cb7d25b4bf074048b50fa9a7127795b2ed34db22e` |
| Linux ARM64 | `onnxruntime-1.24.1-cp312-cp312-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl` | PyPI（公布 SHA-256） | 1.24.1 | 15,016,224 | PyPI 公布 SHA-256 `780add442ce2d4175fafb6f3102cdc94243acffa3ab16eacc03dd627cc7b1b54` ＝ 本地重算 | 包内 `onnxruntime/capi/libonnxruntime.so.1.24.1`，18,559,840 字节，SHA-256 `31d6df98d3a2942ce10472109f988037f330dad6cb1c19e214fd2b1327315ee0` |
| Android arm64 | `onnxruntime-android-1.24.1.aar` | Maven Central `com/microsoft/onnxruntime/onnxruntime-android/1.24.1/` | 1.24.1 | 40,806,767 | Maven 公布 SHA-1 `b9eb4ff98f80c0a3efc7904139490082d6041112` ＝ 本地重算；SHA-256 为本地重算值 `133134e2b01ffb91f8f66d46a3149f7fe402ac2e3e2d1df4f8fc679e999689f6`（上游未公布） | 包内 `jni/arm64-v8a/libonnxruntime.so`，25,763,824 字节，SHA-256 `71592ea77d4e6aed7877bbc3139a15cb77785c7d2a5b273c2832c3e56aca91b4` |

Each taken library is byte-for-byte identical to the library actually deployed for platform validation; the Linux ARM64 member hash matches the library in use on the ARM64 device. The wheels additionally contain `libonnxruntime_providers_shared.so` and the AAR contains the Java-side `libonnxruntime4j_jni.so`; neither is deployed and neither is part of this registration. The Android package contains no `libc++_shared.so`, and the taken library does not need it.

三个取用库与各平台验证时实际部署的库逐字节一致（Linux ARM64 那份与设备上在用库的哈希一致）。wheel 里另有 `libonnxruntime_providers_shared.so`、AAR 里另有 Java 用的 `libonnxruntime4j_jni.so`，都没有部署、不在登记的取用范围。安卓包里没有 `libc++_shared.so`，取用库也不需要它。

### License texts / 许可与声明文本

Both CPU wheels (Linux x86_64 and Linux ARM64) carry the same MIT `onnxruntime/LICENSE` (1,073 bytes, SHA-256 `2f07c72751aed99790b8a4869cf2311df85a860b22ded05fa22803587a48922c`) and the same `onnxruntime/ThirdPartyNotices.txt` (325,054 bytes, SHA-256 `0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2`). The LICENSE text is word-for-word identical to [onnxruntime/LICENSE](onnxruntime/LICENSE) in this directory; only line endings differ (the repository copy is CRLF, 1,094 bytes). The notices fingerprint registered here differs from the Windows-wheel notices fingerprint recorded in the historical materials lock (`fb0af774…`) — each wheel ships with its own copy and they are not interchangeable. The Android AAR carries no license text at all (the Maven coordinate publishes only the aar, sources.jar, javadoc.jar and pom, with a one-line MIT declaration in the pom), so distribution of the Android runtime must attach the MIT license and the third-party notices instead. As of 2026-12-03 this directory carries both texts for the Android runtime: [onnxruntime/LICENSE](onnxruntime/LICENSE) (CRLF, 1,094 bytes) and [onnxruntime/ThirdPartyNotices.txt](onnxruntime/ThirdPartyNotices.txt) (LF, 325,054 bytes, SHA-256 `0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2`), both taken from the members of the PyPI `onnxruntime` 1.24.1 CPU wheels, whose x64 and ARM64 builds carry byte-for-byte identical copies of each text (verified by direct downloads of both wheels on 2026-12-03). Evidence limit: the upstream GitHub repository (`microsoft/onnxruntime`) was unreachable on 2026-12-03 — web, API, raw and codeload endpoints all returned 404 — so the `v1.24.1` tag bytes could not be fetched directly and the identity of the wheel copies with the tag bytes is not independently proven. The repository LICENSE copy is CRLF while the wheel members are LF; after normalizing line endings the license texts are byte-for-byte identical.

两个 CPU wheel（Linux x86_64 与 Linux ARM64）带同一份 MIT `onnxruntime/LICENSE`（1,073 字节，SHA-256 `2f07c72751aed99790b8a4869cf2311df85a860b22ded05fa22803587a48922c`）与同一份 `onnxruntime/ThirdPartyNotices.txt`（325,054 字节，SHA-256 `0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2`）。LICENSE 文本与本目录 [onnxruntime/LICENSE](onnxruntime/LICENSE) 逐字一致、仅行尾不同（仓内件为 CRLF，1,094 字节）。本节登记的 ThirdPartyNotices 指纹与历史材料锁里 Windows wheel 那份指纹（`fb0af774…`）不同——各随各的二进制分发，不可互替。安卓 AAR 本身不带任何许可文本（Maven 该坐标只发布 aar、sources.jar、javadoc.jar 与 pom 四类制品，pom 仅一行 MIT 声明），分发安卓运行库改为随附 MIT 许可与第三方声明。2026-12-03 起本目录已带这两份文本：[onnxruntime/LICENSE](onnxruntime/LICENSE)（CRLF，1,094 字节）与 [onnxruntime/ThirdPartyNotices.txt](onnxruntime/ThirdPartyNotices.txt)（LF，325,054 字节，SHA-256 `0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2`），取自 PyPI `onnxruntime` 1.24.1 CPU wheel 的成员，x64 与 ARM64 两包内逐字节相同（2026-12-03 双包独立下载实测）。证据边界：上游 GitHub 仓库（`microsoft/onnxruntime`）2026-12-03 实测不可达（网页、API、raw、codeload 均 404），`v1.24.1` 标签原文未能直取，wheel 副本与标签字节的同一性未经独立证明。

### FFmpeg and x264 / FFmpeg 与 x264

Both Unix profiles are built from the same FFmpeg commit `303510f9d1` source archive used on Windows (archive SHA-256 `5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a`) and the pinned x264 source (commit `c24e06c2e184345ceb33eb20a15d1024d9fd3497`, source archive SHA-256 `090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689`, X264_BUILD 164; x264 is linked as a position-independent static library into libavcodec). Build entry: [FFmpeg runtime build](../runtime/ffmpeg-build/README.md). The decode profile is LGPL-2.1-or-later; the encode profile is GPL-2.0-or-later. This directory now adds the two original texts `ffmpeg/COPYING.GPLv2` (18,092 bytes, SHA-256 `8177f97513213526df2cf6184d8ff986c675afb514d4e68a404010521b880643`) and `x264/COPYING` (17,992 bytes, SHA-256 `32b1062f7da84967e7019d01ab805935caa7ab7321a7ced0e30ebe75e5df1670`); together with `ffmpeg/COPYING.LGPLv2.1` and `ffmpeg/LICENSE.md.original` they form the license texts for the two Unix profiles. The decode archives themselves carry no license texts; neither does the Android AAR above.

Unix 两档与 Windows 用同一 FFmpeg 提交 `303510f9d1` 的源码归档（SHA-256 `5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a`）与钉死的 x264 源码（提交 `c24e06c2e184345ceb33eb20a15d1024d9fd3497`，源码包 SHA-256 `090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689`，X264_BUILD 164；x264 以位置无关静态库链入 libavcodec）。构建入口：[FFmpeg 运行库构建](../runtime/ffmpeg-build/README.md)。解码档 LGPL-2.1-or-later；编码档 GPL-2.0-or-later。本目录新增两份原始文本 `ffmpeg/COPYING.GPLv2`（18,092 字节，SHA-256 `8177f97513213526df2cf6184d8ff986c675afb514d4e68a404010521b880643`）与 `x264/COPYING`（17,992 字节，SHA-256 `32b1062f7da84967e7019d01ab805935caa7ab7321a7ced0e30ebe75e5df1670`），与 `ffmpeg/COPYING.LGPLv2.1`、`ffmpeg/LICENSE.md.original` 一起构成 Unix 两档运行库的许可文本。解码档归档本身不带许可文本；上节的安卓 AAR 同样不带。

### Transport-encryption chain (tls profile) / 传输层加密档的 TLS 链

Since 2026-12-03 the Unix runtime build scripts can also build a transport-encryption profile (`tls`): the decode configuration plus the `https,tls` protocols and GnuTLS, built and asserted by `scripts/sdk/build-ffmpeg-runtime-unix.py` with the chain logic in `scripts/sdk/ffmpeg_tls_chain.py` and the pinned constants in `scripts/sdk/ffmpeg_unix_profiles.py`. The chain sources are pinned by archive SHA-256 and each shipped license text is verified against a pinned text hash at build time. The FFmpeg license string stays `LGPL version 2.1 or later`. Recorded facts: `libavformat` directly imports `libgnutls.so.30`; the gnutls runtime closure is libtasn1, libnettle, libhogweed and libgmp; nettle must be built against full GMP (a mini-gmp build leaves unresolved `mpz_inits` references and FFmpeg linking fails). When the host provides `libgmp-dev` >= 6.2 the chain uses the system libgmp and does not distribute it (registered as a host prerequisite); otherwise GMP 6.3.0 is built from the pinned source below. GnuTLS is configured with `--with-included-unistring --without-p11-kit --without-idn` and bakes `/etc/ssl/certs/ca-certificates.crt` as the default trust store. Android arm64 is explicitly refused by the script for this profile (no verified Android cross-build exists). This registration is documentation only: the distribution license-closure review for the TLS chain has NOT been performed and no redistributability conclusion is asserted here.

自 2026-12-03 起 Unix 运行库构建脚本可另建传输层加密档（`tls`）：解码档配置加 `https,tls` 协议与 GnuTLS，由 `scripts/sdk/build-ffmpeg-runtime-unix.py` 构建并断言，链构建逻辑在 `scripts/sdk/ffmpeg_tls_chain.py`，钉死常量在 `scripts/sdk/ffmpeg_unix_profiles.py`。链源码按归档 SHA-256 钉死，随分发件的每份许可文本在构建时按钉死文本哈希校验。FFmpeg 许可串仍为 `LGPL version 2.1 or later`。登记的事实：`libavformat` 直接依赖 `libgnutls.so.30`；gnutls 运行时闭包为 libtasn1、libnettle、libhogweed 与 libgmp；nettle 必须用完整 GMP 构建（mini-gmp 版本留有未解析的 `mpz_inits` 引用，FFmpeg 链接必败）。宿主有 `libgmp-dev` >= 6.2 时链用系统 libgmp 且不随运行库分发（登记为主机前置）；否则用下方钉死的 GMP 6.3.0 源码构建。GnuTLS 以 `--with-included-unistring --without-p11-kit --without-idn` 配置，默认信任库烘焙为 `/etc/ssl/certs/ca-certificates.crt`。安卓 arm64 对该档被脚本显式拒绝（没有经验证的安卓交叉构建）。本节仅文档登记：TLS 链的分发许可闭包评审未做，不在此断言可分发结论。

| Component / 组件 | Version / 版本 | Source archive / 源码包 | Archive SHA-256 / 归档摘要 | Shipped license text / 随分发件许可文本 | Text SHA-256 / 文本摘要 |
| --- | --- | --- | --- | --- | --- |
| GnuTLS | 3.8.14 | `gnutls-3.8.14.tar.xz` | `7e2d258071f5db9620aa7ff34259331d004f7beafa3eb18560cfaf60acfbf02a` | 源码树 `COPYING.LESSERv2`（LGPLv2.1+，另含 GPLv3 文本） | `20e50fe7aae3e56378ebf0417d9de904f55a0e61e4df315333e632a4d3555d95` |
| Nettle（含 libhogweed） | 3.10.2 | `nettle_3.10.2.orig.tar.gz` | `fe9ff51cb1f2abb5e65a6b8c10a92da0ab5ab6eaf26e7fc2b675c45f1fb519b5` | 源码树 `COPYING.LESSERv3`（LGPLv3+，另含 GPLv2/GPLv3 文本） | `a853c2ffec17057872340eee242ae4d96cbf2b520ae27d903e1b2fef1a5f9d1c` |
| libtasn1 | 4.21.0 | `libtasn1-4.21.0.tar.gz` | `1d8a444a223cc5464240777346e125de51d8e6abf0b8bac742ac84609167dc87` | 源码树 `COPYING.LESSERv2`（LGPLv2.1+，另含 GPLv3 文本） | `20e50fe7aae3e56378ebf0417d9de904f55a0e61e4df315333e632a4d3555d95` |
| GMP（系统前置或源码构建） | 6.3.0（源码构建路线） | `gmp-6.3.0.tar.xz` | `a3c2b80201b89e68616f4ad30bc66aee4927c3ce50e33929ca819d5c43538898` | 源码构建时随分发 `COPYING.LESSERv3`（LGPLv3+）；系统路线不随分发 | `a853c2ffec17057872340eee242ae4d96cbf2b520ae27d903e1b2fef1a5f9d1c` |

### Per-platform components / 按平台的第三方组件与系统前置

| Component / 组件 | Windows x64 | Linux x86_64 | Linux ARM64 | Android arm64 |
| --- | --- | --- | --- | --- |
| FFmpeg 解码档 | BtbN `ffmpeg-N-127941-g303510f9d1-win64-lgpl-shared.zip`（提交 `303510f9d1`）；文本：仓内 `sdk/third-party/ffmpeg/`（LGPLv3 `da7eabb7…`、GPLv3 `8ceb4b9e…`、LICENSE.md.original `e6dc72d5…`）+ profile 期望「LGPL version 2.1 or later」 | `ffmpeg-decode-profile-unix/linux-x64-runtime.tgz`（同提交）；LGPL-2.1-or-later；归档内不带许可文本 | 同一构建路线（设备在用份已核）；LGPL-2.1-or-later；主机上单独的 arm64 解码档归档未取到读数 | `android-arm64-runtime.tgz`（同提交）；LGPL-2.1-or-later；归档内不带许可文本 |
| FFmpeg 编码档 | 五 DLL（avcodec/avformat/avutil/swresample/swscale，lock artifact `ffmpeg-encode-gpl-build`）+ MSYS2 预编译 `libx264-165.dll`（已核对包级来源，见下）；FFmpeg 许可文本见既有材料锁（GPLv3、LGPLv3、LICENSE.md.original） | `x64-encode-bundle.tgz`；GPL-2.0-or-later；随构建留档 GPLv2 / LGPLv2.1 / LICENSE.md / x264-COPYING 四件 | `arm64-encode-bundle.tgz`；GPL-2.0-or-later；同上四件 | `runtime/` 目录直出；GPL-2.0-or-later；同上四件 |
| x264 | `libx264-165.dll`（build 165，MSYS2 `0.165.r3222.b35605a-2` 软件包成员，元数据许可字段为 `custom`） | 源码 `c24e06c2` build 164，PIC 静态链入 libavcodec；GPL-2.0-or-later（文本 x264-COPYING `32b1062f…`） | 同左，文本同哈希 | 同左，文本同哈希 |
| ONNX Runtime | CPU：`onnxruntime_openvino-1.24.1` wheel → `onnxruntime.dll`（`66e62f7b…`）；DML：`onnxruntime-directml-1.24.4` → 3 DLL；MIT，LICENSE 在仓（`c250d627…`，CRLF），ThirdPartyNotices 为外部材料 | PyPI cp312 manylinux wheel（整包 `34b61195…`）；MIT，包内 LICENSE+TPN（`2f07c727…`/`0e07b95f…`） | PyPI cp312 aarch64 wheel（整包 `780add44…`）；MIT，两份文本与 x64 完全同哈希 | Maven `onnxruntime-android-1.24.1.aar`（公布 SHA-1 `b9eb4ff9…`）；MIT（上游）；AAR 内无许可文本 |
| Rust 依赖 | 122 包（多 `windows-link 0.2.1`、`windows-sys 0.61.2`） | 120 包 | 120 包 | 120 包 |
| 系统前置 | SDK 两个库的直接依赖全是系统 DLL；VC 运行库按既有口径不随包分发 | SDK 两个库的直接依赖全是系统库；ONNX Runtime 依赖宿主的 `libstdc++.so.6` 与 `libgcc_s.so.1`，不随包分发 | 同左（SDK 库另需加载器 `ld-linux-aarch64.so.1`） | SDK 两个库的直接依赖全是系统库；ONNX Runtime 依赖系统的 `liblog.so` 与 `libandroid.so` |

The package sets resolved for all four targets are covered by [rust/inventory.json](rust/inventory.json) (zero missing): the three new targets resolve 120 packages each including build dependencies, while the Windows target resolves 122 and additionally carries `windows-link 0.2.1` and `windows-sys 0.61.2`. Re-check with `cargo tree --workspace --locked --offline --target <目标> -e normal,build --prefix none` and compare the name-plus-version set against the inventory. On all four platforms the two SDK libraries depend only on system libraries; the non-system files shipped alongside are the five FFmpeg libraries and the single ONNX Runtime library.

四个目标解析出的包集合全部被 [rust/inventory.json](rust/inventory.json) 覆盖（缺失 0）：三个新目标各 120 包（含构建依赖），Windows 目标 122 包，多出 `windows-link 0.2.1` 与 `windows-sys 0.61.2`。复核命令：`cargo tree --workspace --locked --offline --target <目标> -e normal,build --prefix none`，输出去掉带本地路径的 workspace 成员行后取「名+版本」集合与清单比对。四个平台的 SDK 两个库直接依赖全是系统库；随包的非系统件只有 FFmpeg 五件与 ONNX Runtime 一件。

### Windows x264 provenance / Windows x264 来源

The Windows encode build's `libx264-165.dll` matches `mingw64/bin/libx264-165.dll` in the MSYS2 `mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2-any.pkg.tar.zst` package. The archive SHA-256 is `1d47bc2ebe6211c745db7304ed2e8f5959c857392b7974dea0404764d31f9574`; the member matches the existing lock's SHA-256 `3cda80e1c872fe1aae0bc8cd62cec6bb729a0bac6365697488783ab48e7651d7`. Package metadata labels its license `custom`. This establishes byte provenance for the existing DLL. [MSYS2 archive](https://repo.msys2.org/mingw/mingw64/mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2-any.pkg.tar.zst)

Windows 编码档的 `libx264-165.dll` 与 MSYS2 `mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2-any.pkg.tar.zst` 中的 `mingw64/bin/libx264-165.dll` 逐字节匹配。软件包 SHA-256 为 `1d47bc2ebe6211c745db7304ed2e8f5959c857392b7974dea0404764d31f9574`，成员 SHA-256 为 `3cda80e1c872fe1aae0bc8cd62cec6bb729a0bac6365697488783ab48e7651d7`，与既有材料锁一致。软件包元数据许可字段为 `custom`。此记录用于确认现有 DLL 的字节来源，分发材料仍待评审。[MSYS2 软件包](https://repo.msys2.org/mingw/mingw64/mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2-any.pkg.tar.zst)

### Open items / 未闭合项

Distribution review and the transport-encryption profile remain open.

Known risk, accepted 2026-12-03 (decision maker): the ONNX Runtime source repository was unreachable that day (web, API, raw and clone endpoints all returned 404, anonymous and authenticated alike, while control repositories and the official site responded) and its cause is not externally determinable. The binaries in use come from PyPI and Maven Central, which remain reachable, and their published or recomputed checksums are registered above; they continue to be used. What is affected is only the path of verifying bytes against an upstream tag — re-check reachability before any version upgrade, and keep recording wheel-member hashes as the provenance for license texts.

- 分发材料仍须评审。
- 传输层加密档：2026-12-03 受控构建脚本与上方来源钉死登记已落地（见「传输层加密档的 TLS 链」一节）；分发许可闭包评审、Linux ARM64 真机构建与安卓路线仍未闭合（见跨平台变更与加密事项）。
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
