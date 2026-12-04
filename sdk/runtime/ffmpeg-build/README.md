# SDK 专用 FFmpeg 运行库构建

此构建用于双 SDK 的独立分发候选；不覆盖主项目 `vendor/ffmpeg`，也不改变 SDK 接口。源代码与原运行库保持同一 FFmpeg 提交 `303510f9d1`，但去除与首版无关的第三方静态库，从而能够按实际产物提供完整材料。

## 重建

在 Windows x64 上准备 Python 3.12+、MSYS2 MinGW64 GCC、binutils、基础 MSYS shell 工具和 zstd。脚本只向显式输出目录下载、校验并展开 NASM 2.16.03、GNU Make 4.4.1、GNU diffutils 3.12；不会安装系统软件或修改 PATH。实际构建保留 x86 汇编优化。

```powershell
python scripts/sdk/build-ffmpeg-runtime.py `
  --source-archive D:/FrameBraid-materials/ffmpeg-303510f9d1.tar.gz `
  --output-root D:/FrameBraid-ffmpeg-build `
  --msys-root C:/msys64 --jobs 6
```

源码归档 SHA-256 固定为 `5a1063443078be230709462c289f10b6695dfc88e7fb7009d5a1c58885562f2a`。归档下载源与原始提交由第三方材料清单登记；脚本不接受同名但不同字节的源码。相同配置的专属构建目录可显式加 `--resume` 继续编译。脚本给出可重复的构建配方，不承诺跨工具链版本、路径与时间的逐字节确定性。

输出包括五个 DLL、实际版本与配置、PE 直接导入列表、源码和工具摘要、构建日志、`config.h`、LGPL 2.1 原文及 GCC Runtime Library Exception / MinGW 运行库许可文本。FFmpeg 使用 Windows 线程；GCC/libatomic 所需的 winpthreads 通过末尾 `EXTRALIBS=-Wl,-Bstatic -lwinpthread -Wl,-Bdynamic` 静态链接，并附其 MIT 类原文。该 make 变量与 configure 参数分别记录，不能仅凭 FFmpeg 的 configuration 字符串推断最终链接内容。若意外引入 libgcc/libwinpthread 动态依赖则拒绝生成完成记录。

## 能力边界

- 解码器及解析器：H.264、HEVC/H.265、MJPEG。
- 输入：RTSP、RTP/SDP、Annex B、MP4/MOV、Matroska、MPEG-TS、MJPEG；网络 TCP/UDP/RTP/HTTP/HTTPS（Windows Schannel）。
- 格式转换：swscale、swresample；H.264/HEVC MP4 到 Annex B 等必要 bitstream filters。
- Windows 原生 D3D11VA/DXVA2 编译支持。编译开启不代表已在所有显卡通过硬件解码验收；软件解码仍需以 SDK 真实回归为准。
- 禁用自动外部库探测、GPL、nonfree、version3，不提供 FFmpeg 命令行程序、额外编码器或其他模型/编解码库。

不能把这个精简包当成原大包的等价通用 FFmpeg 发行版。是否作为 SDK 默认分发必须先通过 SDK 的 H.264/H.265/MJPEG、网络输入、像素与 ABI 验证；主项目自带运行库不随之替换。最终分发仍需同时携带受控材料清单、对应源码归档和许可证，不能只复制五个 DLL。

## Linux 与安卓

`build-ffmpeg-runtime-unix.py` 用同一份源码归档（同一 SHA-256）构建解码档共享运行库，构建策略、许可检查与构建记录和 Windows 脚本同形。只支持原生构建：`--target linux-x64`、`linux-arm64` 须在相同架构的 Linux 主机上运行，`android-arm64` 须另给 `--ndk <NDK 目录>`（API 级别默认 30）。Linux 目标的主机需有 gcc、make、readelf；`linux-x64` 默认保留 x86 汇编优化，PATH 上没有 nasm 或 yasm 时须显式加 `--disable-x86asm`，记录里的 `x86Assembly` 如实记为 false。

```sh
python3 scripts/sdk/build-ffmpeg-runtime-unix.py \
  --target linux-arm64 \
  --source-archive /path/ffmpeg-303510f9d1.tar.gz \
  --output-root /path/fb-ffmpeg-arm64 --jobs 4
```

与 Windows 构建的差别：不含 HTTPS/TLS（协议只有 file、tcp、udp、rtp、http），不含硬件解码，线程后端为 pthreads，输出为带主版本号的 `lib<组件>.so.<主版本>` 及两级符号链接。安卓运行库不能在 Linux 主机上装载，版本取自已安装头文件里的版本宏。这些运行库是否随发布包交付以[当前验证状态](../../../docs/RELEASE_STATUS.md)为准。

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

在获准的 ARM64 Linux 构建环境上原生执行。准备 gcc、make、m4、pkg-config、readelf、Python 3，以及冻结的 FFmpeg 和 TLS 链源码归档。TLS 归档目录应含 GnuTLS、Nettle、libtasn1 和完整 GMP 的钉死归档。启动前确认只有一条编译链。以下命令把实际退出码、GMP 探测与构建输出分别落盘。

```sh
export LC_ALL=C
export FFMPEG_ARCHIVE=/path/to/ffmpeg-303510f9d1.tar.gz
export TLS_ARCHIVES=/path/to/tls-archives
out="$PWD/.local/build/pr28-linux-arm64-tls"
evidence="$PWD/.local/evidence/pr28-linux-arm64-tls"
mkdir -p "$evidence"
if [ "$(uname -m)" != aarch64 ]; then exit 1; fi
PYTHONPATH=scripts/sdk python3 -B -c 'from ffmpeg_tls_chain import query_system_gmp; from ffmpeg_unix_profiles import gmp_route; version = query_system_gmp(); print("systemGmpVersion:", version); print("expectedGmpRoute:", gmp_route(version))' \
  > "$evidence/gmp-route.log" 2>&1 || exit $?
python3 -B scripts/sdk/build-ffmpeg-runtime-unix.py --profile tls \
  --target linux-arm64 --source-archive "$FFMPEG_ARCHIVE" \
  --tls-archives "$TLS_ARCHIVES" --output-root "$out" --jobs 6 \
  > "$evidence/build.log" 2>&1
build_rc=$?
printf '%s\n' "$build_rc" > "$evidence/build.exit"
if [ "$build_rc" -ne 0 ]; then exit "$build_rc"; fi
```

- 在 `build-record.json` 对照实际 `gmpRoute`、GMP 版本或归档哈希、编译器、目标、配置和逐库指纹。系统路线核目标系统包、实际 `libgmp.so.10` 路径和运行时版本。源码路线核暂存目录里的 GMP 6.3.0、匹配源码与许可。
- 源码路线由配方为 Nettle/Hogweed 和 GnuTLS 传入本轮暂存前缀。复建直接执行上述命令。将产生的运行库目录移动到另一处，使用新目录核对实际装载，并确认 ELF 没有绝对 RPATH 或 RUNPATH。
- 核查 `config.h` 中 GNUTLS、GPL、NONFREE、VERSION3，以及 `config_components.h` 中 TLS_PROTOCOL 与 HTTPS_PROTOCOL。用 `readelf -h -d` 检查每个 ELF 的 AArch64 架构、SONAME 和 NEEDED，核对每条暂存链接实际指向同目录正确文件。用 `LD_LIBRARY_PATH="$out/runtime" ldd "$out/runtime/libavformat.so.63"` 检查依赖实际归属、缺库和宿主意外回退。SDK 仍需经正式入口显式传运行库目录独立装载验证。
- 用对应 SDK 的 Release 库查询版本、构建身份和 FFmpeg 许可串。准备每个实装库的来源、配置、对应源码与许可材料。Linux x86_64 容器证据仅供复核装载方式。
- 等 #24 与 #26 前置满足后，用其入库夹具跑同一候选的 SDK RTSPS。记录可信且主机名匹配出帧、不信任签发者、主机名不匹配、适用的过期证书、超时、取消、关闭、夹具侧明文零回退，以及独立的明文 RTSP 成功对照。逐项记环境、退出码、耗时和脱敏日志。

Linux ARM64 在测试设备上以默认命令完成源码 GMP 构建，十库通过重定位和装载。SDK 加密回环另行验收。[真机构建与重定位读数](../../../docs/verification/pr28-linux-arm64-tls-runtime.md) · [TLS 链许可材料](../../third-party/README.md#transport-encryption-chain-tls-profile--传输层加密档的-tls-链)

### Android ARM64 加密链交叉构建验证

使用 Debian x86_64 容器、NDK r27c（Clang 18.0.3）和目标 `aarch64-linux-android30`，用冻结的源码归档串行构建 GMP 6.3.0、libtasn1 4.21.0、Nettle/Hogweed 3.10.2、GnuTLS 3.8.14，再构建 FFmpeg `303510f9d1` 的 TLS 解码档。目标 `pkg-config` 搜索路径只收录本轮 AArch64 依赖。Nettle 与 Hogweed 用 Android 的无版本 `lib*.so` 文件名和 SONAME 链接。GnuTLS 的默认信任库未配置。

检查中发现 GnuTLS 的 libtool 链接即使配置 `--disable-rpath` 仍生成构建目录的绝对 RUNPATH。候选只重新链接 GnuTLS，从实际链接命令去掉两个指向该目录的 `-rpath` 参数，保留 SONAME、NEEDED、原版本脚本和 1999 个导出名称。其余已构建的共享库复用。

最终十个 AArch64 ELF 的 SONAME 均与 `lib*.so` 文件名一致，直接依赖全在候选闭包或 Android 系统库内，未发现 RPATH/RUNPATH。FFmpeg 配置启用 GnuTLS、TLS、HTTPS、RTSP 解复用，保留 LGPL 2.1+ 配置。用同一 NDK 对 `avformat_license` 和 `avformat_network_init` 的调用做交叉链接，检查产出解释器为 `/system/bin/linker64`，并确认入口依赖 `libavformat.so`。本轮 ELF 的 `PT_LOAD` 对齐为 4 KiB。

候选构建和交叉链接证据已取得。正式 `android-arm64 --profile tls` 入口仍显式拒绝。设备上的 APK/动态装载命名空间、实际信任锚与 SDK RTSPS 行为等待验证。需要支持 16 KiB 页设备时，还要核对构建与 APK 对齐。

#### 复建 Android ARM64 实验运行库

在 Linux x86_64 主机或容器内准备 Python 3、GCC、GNU make、m4、pkg-config 和 unzip。准备上文钉死的 FFmpeg 归档及四份 TLS 源码归档，其中必须包含 GMP 6.3.0。使用 Google 的 [Linux x86_64 NDK r27c 归档](https://dl.google.com/android/repository/android-ndk-r27c-linux.zip)，SHA-256 为 `59c2f6dc96743b5daf5d1626684640b20a6bd2b1d85b13156b90333741bad5cc`。

从仓库根运行，使用 Linux 原生文件系统上的空目录或尚未创建的独立目录。构建路径请勿包含空格。启动前确认主机没有其他编译链。构建过程使用本地归档，可在断网容器中运行。

```sh
python3 -B scripts/sdk/build-ffmpeg-runtime-unix.py \
  --target android-arm64 --profile tls --experimental-android-tls \
  --source-archive "$ffmpeg_archive" --tls-archives "$tls_archives" \
  --ndk-archive "$ndk_archive" --api 30 --jobs 6 --output-root "$out"
```

退出 0 后，`runtime/` 有十个无版本共享库。用 `build-record.json` 对照源码与 NDK 摘要、逐库 SHA-256、NEEDED、段对齐和 C 探针动态导入。`commands.jsonl` 记录构建阶段命令、退出码与耗时，逐库及探针的 `*.readelf.txt` 保留 ELF 读数。失败后可查看同目录日志，并换空目录复跑。

构建记录以 `-experimental` 标记配方并登记 `releaseEligible: false`。正式入口仍拒绝 Android TLS。4 KiB 设备的装载、SDK 不受信 RTSPS 拒绝与明文 RTSP 已验证。配方没有显式指定 CA 文件，GnuTLS 的 Android 分支仍可读取系统证书目录，本轮 shell 原生探针加载了 129 个系统信任根。应用进程的可信 RTSPS 出帧、匹配的负向用例、16 KiB 页兼容及正式分发待验。[设备补验](../../../docs/verification/pr28-linux-arm64-tls-runtime.md#issue-12-sdk-接入补验2026-12-05)
