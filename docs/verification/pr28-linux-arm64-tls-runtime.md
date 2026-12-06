# Linux ARM64 TLS 源码 GMP 构建与重定位验证

PR #28。实际受测配方为 `b70f3b2451cb6e699d13ec2f9bb30465a5a86311`。在非生产 AArch64 Linux 测试机的空隔离目录使用固定 FFmpeg 与 TLS 源码归档，单编译链运行 [原生构建命令](../../sdk/runtime/ffmpeg-build/README.md#linux-arm64-加密档构建与验收)。启动时清空调用方 CPPFLAGS、LDFLAGS、LD_LIBRARY_PATH 和 PKG_CONFIG_PATH。系统 GMP 探测为空。

| 验证 | 退出码 | 读数 |
| --- | ---: | --- |
| 冻结旧版本默认源码路线 | 1 | Nettle 探测找不到已构建的 GMP，GnuTLS 缺 Hogweed。仅对照使用临时搜索路径曾构建成功，GnuTLS 仍含绝对 RUNPATH |
| 修复候选默认构建 | 0 | 337.666 秒，限时 2400 秒。GnuTLS 重链去除绝对搜索路径，核对 SONAME、NEEDED 与导出符号。FFmpeg 的暂存库搜索路径仅用于构建期链接 |
| 独立重定位及装载 | 0 | 将十库移至另一处并移走原安装前缀。十个 AArch64 ELF 的摘要、SONAME、NEEDED、相对链接和四份许可文本通过，十库均无 RPATH/RUNPATH。各库从迁移后的运行库目录装载 |
| 实际 GMP 与 TLS 运行库 | 0 | `gmpRoute=source`，装载暂存 GMP 6.3.0 和 GnuTLS 3.8.14，`avformat_version=4131685`。TLS/HTTPS 协议查找与网络初始化、清理通过 |
| Linux x86_64 容器复建 | 0 | 130.147 秒，x86 汇编开启，九库闭包，实装系统 GMP 6.2.1。主机首轮读取 UTF-8 记录失败，按 UTF-8 独立复核通过 |
| Android ARM64 实验档复建 | 0 | 138.572 秒，十库和链接探针摘要与已评审实验产物一致。原 4 KiB 测试设备 APK 装载证据继续适用该组二进制。正式入口按预期退出 1，`releaseEligible=false` |

66 项运行库测试、材料、来源边界、文档覆盖、OpenSpec strict 和差异空白检查均退出 0。脱敏命令、真实退出码、构建记录、重链前后 ELF、重定位输出在原工作树 `.local/evidence/pr28/source-gmp-final/`。（2026-12-06 注：原工作树已回收，证据已按原相对布局迁至本仓忽略目录 `.local/archive/worktrees-20261206/pr28/evidence/pr28/source-gmp-final/`。）两轮失败和临时搜索路径对照的原始证据保留，设备的本轮隔离目录已清理。

以上为运行库构建与装载证据。

## Issue #12 SDK 接入补验（2026-12-05）

- **Linux ARM64 实验机。** SDK 源码为 `6a3ed07d861154b686abdda24be86cc066badf3d`，相机库 SHA-256 为 `48a52e7654ac861cd36a9086192abcaca922f28b236bef80e5a0925c2548b52a`。固定归档的源码 GMP 路线原生重建退出 0。公开 SDK 回环 8 案退出 0。可信且主机名匹配的 RTSPS 和独立明文 RTSP 各读到 3 帧。不受信、可信链错名及过期各为 0 帧和 TLS 类别 6。拒连、握手阻塞和取消通过；可信连接保持加密。隔离挂载仅使用本轮的合成 CA，宿主信任库摘要一致。[Issue 验收记录](https://github.com/xiaoyanse/framebraid/issues/12#issuecomment-7422107239)
- **Android ARM64 实验板，API 32、4 KiB 页。** 同一 SDK 源码构建，相机库 SHA-256 为 `f2348bcaa61c52d391ceafef33b5ad6fbca09499bff4a745617c915299bc2ba5`。不受信 RTSPS 为 506、TLS 类别 6、0 帧，夹具侧 0 次 RTSP 请求及明文回退。独立明文 RTSP 读到 3 帧。GnuTLS 在设备 shell 中加载了 129 个系统信任根，并能加载 1 个显式合成 CA。设备信任库未改动。[设备回环](https://github.com/xiaoyanse/framebraid/issues/12#issuecomment-7421793890) · [信任根复核](https://github.com/xiaoyanse/framebraid/issues/12#issuecomment-7422049304)

Android 仍需在应用进程通过 SDK 验证可信 RTSPS 出帧、可信链错名、超时、取消及加密保持。可复现的合成验收需要应用可访问的测试信任源，生产配方需明确 CA 的来源与加载失败的行为。Android 16 KiB 页及正式分发许可仍待验收。
