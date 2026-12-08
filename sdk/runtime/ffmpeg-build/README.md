# SDK 专用 FFmpeg 运行库构建

此构建用于双 SDK 的独立分发候选；不覆盖主项目 `vendor/ffmpeg`，也不改变 SDK 接口。源代码与原运行库保持同一 FFmpeg 提交 `303510f9d1`，但去除与首版无关的第三方静态库，从而能够按实际产物提供完整材料。

## 重建

在 Windows x64 上准备 Python 3.12+ 与 MSYS2 MinGW64 环境：gcc 15.2.0-9（`mingw-w64-x86_64-gcc`）、binutils、pkgconf（提供 pkg-config，configure 探测 libx264 必需，脚本开工即自检）、libx264 开发包 0.165.r3222.b35605a-2（`mingw-w64-x86_64-libx264`，随附 `libx264-165.dll` 运行库）与 zstd。脚本只向显式输出目录下载、校验并展开 NASM 2.16.03、GNU Make 4.4.1、GNU diffutils 3.12；不会安装系统软件或修改 PATH。实际构建保留 x86 汇编优化。

```powershell
python scripts/sdk/build-ffmpeg-runtime.py `
  --source-archive D:/FrameBraid-materials/ffmpeg-303510f9d1.tar.gz `
  --output-root D:/FrameBraid-ffmpeg-build `
  --msys-root C:/msys64 --jobs 6
```

源码归档 SHA-256 固定为 `5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a`。归档下载源与原始提交由第三方材料清单登记；脚本不接受同名但不同字节的源码。相同配置的专属构建目录可显式加 `--resume` 继续编译。脚本给出可重复的构建配方，不承诺跨工具链版本、路径与时间的逐字节确定性。

输出包括六个文件——五个 FFmpeg DLL 与 MSYS2 预编译的 `libx264-165.dll`（编码闭包随运行库分发）——以及实际版本与配置、PE 直接导入列表、源码和工具摘要、构建日志、`config.h`、LGPL 2.1 与 GPLv2 原文、`LICENSE.md`、x264 许可文本及 GCC Runtime Library Exception / MinGW 运行库许可文本。FFmpeg 使用 Windows 线程；GCC/libatomic 所需的 winpthreads 通过末尾 `EXTRALIBS=-Wl,-Bstatic -lwinpthread -Wl,-Bdynamic` 静态链接，并附其 MIT 类原文。该 make 变量与 configure 参数分别记录，不能仅凭 FFmpeg 的 configuration 字符串推断最终链接内容。若意外引入 libgcc/libwinpthread 动态依赖则拒绝生成完成记录。

现行 Windows 构建记录为编码档 `encode-20261207.json`（2026-12-07，GPL-2.0-or-later，协议不含 TLS/HTTPS）；`minimal-20261026.json` 是此前保留的历史最小档记录（旧配方含 Schannel 与 https/tls 协议），仅作历史比对，不再按它构建发布运行库。

## 能力边界

- 解码器及解析器：H.264、HEVC/H.265、MJPEG。
- 输入：RTSP、RTP/SDP、Annex B、MP4/MOV、Matroska、MPEG-TS、MJPEG；网络 TCP/UDP/RTP/HTTP/RTMP（2026-12-07 按去除传输加密的配方重出并登记，构建记录 `encode-20261207.json`；协议只有 file、tcp、udp、rtp、http、rtmp，无 HTTPS/Schannel 与 tls）。
- 编码与封装：H.264 编码经 libx264（另有内置 AAC 编码器），封装器 mp4/mov/flv/rtmp。
- 格式转换：swscale、swresample；H.264/HEVC MP4 到 Annex B 等必要 bitstream filters。
- Windows 原生 D3D11VA/DXVA2 编译支持。编译开启不代表已在所有显卡通过硬件解码验收；软件解码仍需以 SDK 真实回归为准。
- 禁用自动外部库探测、nonfree、version3；启用 GPL（随 libx264 整体按 GPL-2.0-or-later 分发），不提供 FFmpeg 命令行程序、其他编码器或模型/编解码库。

不能把这个精简包当成原大包的等价通用 FFmpeg 发行版。是否作为 SDK 默认分发必须先通过 SDK 的 H.264/H.265/MJPEG、网络输入、像素与 ABI 验证；主项目自带运行库不随之替换。最终分发仍需同时携带受控材料清单、对应源码归档和许可证，不能只复制六件运行库文件。

## Linux 与安卓

`build-ffmpeg-runtime-unix.py` 用同一份源码归档（同一 SHA-256）构建解码档共享运行库，构建策略、许可检查与构建记录和 Windows 脚本同形。只支持原生构建：`--target linux-x64`、`linux-arm64` 须在相同架构的 Linux 主机上运行，`android-arm64` 须另给 `--ndk <NDK 目录>`（API 级别默认 30）。Linux 目标的主机需有 gcc、make、readelf；`linux-x64` 默认保留 x86 汇编优化，PATH 上没有 nasm 或 yasm 时须显式加 `--disable-x86asm`，记录里的 `x86Assembly` 如实记为 false。

```sh
python3 scripts/sdk/build-ffmpeg-runtime-unix.py \
  --target linux-arm64 \
  --source-archive /path/ffmpeg-303510f9d1.tar.gz \
  --output-root /path/fb-ffmpeg-arm64 --jobs 4
```

与 Windows 构建的差别：不含 HTTPS/TLS（协议只有 file、tcp、udp、rtp、http），不含硬件解码，线程后端为 pthreads，输出为带主版本号的 `lib<组件>.so.<主版本>` 及两级符号链接。安卓运行库不能在 Linux 主机上装载，版本取自已安装头文件里的版本宏。这些运行库是否随发布包交付以[当前验证状态](../../../docs/RELEASE_STATUS.md)为准。

随版分发的档包一律加 `--install-prefix <以 / 开头的绝对路径>` 构建（2026-12-08 新增）：FFmpeg 的 configure 命令行整体编进 libavutil（`FFMPEG_CONFIGURATION`）并写入 `config.h`，缺省 `--prefix` 是构建主机家目录下的绝对路径（含账号名），这类二进制不得随公开版本分发。给出该参数后 configure 使用中性前缀（如 `/opt/framebraid/<profile>-<target>`），安装步骤改为 `make install DESTDIR=<输出根>/stage`，脚本内的安装目录相应为 stage 目录拼该前缀，装载冒烟、版本核对与许可断言照常进行；构建记录新增 `installPrefix` 字段并注记「二进制内嵌的 configure 命令行使用该前缀」。不给参数时行为与以前完全一致；x264 静态库的前缀不进分发物，不随此参数变化。

### 编码档（Linux 与安卓）

`--profile encode`（默认仍为 decode，解码档构建不变）在解码档之上启用 GPL 与 libx264：编码器 libx264、封装器 mp4 与 flv、协议 rtmp；nonfree 与 version3 保持关闭。两档都不带传输层加密（无 tls/https）；编码、存档写、推流三个入口必须使用编码档运行库，给解码档时按合同返回不支持。许可串为「GPL version 2 or later」（GPL-2.0-or-later）。

```sh
python3 scripts/sdk/build-ffmpeg-runtime-unix.py \
  --profile encode \
  --x264-archive <x264 源码归档> \
  --source-archive /path/ffmpeg-303510f9d1.tar.gz \
  --target linux-arm64 \
  --output-root /path/fb-ffmpeg-arm64-encode --jobs 4
```

安卓交叉构建取 `--target android-arm64` 另加 `--ndk <NDK 目录>`，宿主 PATH 上须有 pkg-config。

x264 来源钉死为提交 `c24e06c2e184345ceb33eb20a15d1024d9fd3497`（X264_BUILD 164，归档 SHA-256 `090d730e867fc63631782a1287974635d1237d0fa7c6fd1d09fd543620a56689`），编成带位置无关代码的静态库链入 libavcodec，不产出共享库、不加白名单、不带 rpath。FFmpeg 源码归档与 Windows 构建、解码档为同一份（提交 `303510f9d1`，SHA-256 `5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a`）。

构建后断言分两组：`config.h` 组五项（`CONFIG_GPL`、`CONFIG_LIBX264`、`HAVE_PTHREADS` 为 1，`CONFIG_NONFREE`、`CONFIG_VERSION3` 为 0），`config_components.h` 组四项（`CONFIG_RTMP_PROTOCOL`、`CONFIG_MP4_MUXER`、`CONFIG_FLV_MUXER`、`CONFIG_LIBX264_ENCODER` 为 1）——组件开关宏在这一 FFmpeg 提交的构建里写在 `config_components.h`，不在 `config.h`，编码档下该文件缺失直接报错；两份配置头都随构建拷到输出根目录留档。装载冒烟只在 Linux 两个目标做：不设 `LD_LIBRARY_PATH`，按绝对路径装载后读版本，并核编码器与两个封装器可找到；安卓目标在 glibc 宿主上不做装载冒烟，由两组配置宏断言覆盖。安卓交叉的链接行不带 `-lpthread`（bionic 没有独立的 libpthread，线程接口在 libc 里）。

输出为五个共享库与构建记录；随构建留档的许可文本：FFmpeg 的 `COPYING.GPLv2`、`COPYING.LGPLv2.1` 与 `LICENSE.md`，x264 的 `COPYING`（落盘名 `x264-COPYING`）。Windows 的编码档运行库仍是既有做法（MSYS2 预编译的 `libx264-165.dll`），未随本节改动。

### Linux ARM64 加密档构建与验收

本节原讲 Linux ARM64 上 tls 档（FFmpeg＋GnuTLS 链，源码/系统 GMP 两路线）的原生复建步骤与逐项验收清单。该能力已随 2026-12-07 相机加密接入整体移除下线（议题 #48），tls 档配方与构建入口已删除。本节原文与历史构建读数归档至 `.local/archive/remove-encrypted-20261207/`（`ffmpeg-build-README-018aefd.md`；配套验证记录原文为同目录 `pr28-linux-arm64-tls-runtime.md`，本地留档不入库）。现状：Unix 构建入口只有 decode/encode 两档，两档均不含传输层加密。

### Android ARM64 加密链交叉构建验证

本节原记录 Android ARM64 加密链（NDK r27c 交叉构建 GMP/libtasn1/Nettle/GnuTLS 加 FFmpeg TLS 档）的 ELF 闭包与 C 探针交叉链接验证读数。该能力已随 2026-12-07 相机加密接入整体移除下线（议题 #48）。本节原文与交叉构建读数归档至 `.local/archive/remove-encrypted-20261207/`（`ffmpeg-build-README-018aefd.md`）。现状：构建入口无 tls 档，两档均不含传输层加密。

#### 复建 Android ARM64 实验运行库

本节原给 Android ARM64 实验运行库（`--experimental-android-tls` 与 `--ndk-archive` 参数）的复建步骤与设备补验读数；该实验入口已随 2026-12-07 相机加密接入整体移除从构建脚本删除（议题 #48）。本节原文与设备补验读数归档至 `.local/archive/remove-encrypted-20261207/`（`ffmpeg-build-README-018aefd.md`；配套验证记录原文为同目录 `pr28-linux-arm64-tls-runtime.md`）。现状：构建入口无安卓实验参数，两档均不含传输层加密。
