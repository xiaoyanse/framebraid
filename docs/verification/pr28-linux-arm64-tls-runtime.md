# Linux ARM64 TLS 源码 GMP 构建与重定位验证

PR #28。实际受测配方为 `053847bdf3a526a4217d793aaf7c66f145aebeb0`。在非生产 AArch64 Linux 测试机的空隔离目录使用固定 FFmpeg 与 TLS 源码归档，单编译链运行 [原生构建命令](../../sdk/runtime/ffmpeg-build/README.md#linux-arm64-加密档构建与验收)。启动时清空调用方 CPPFLAGS、LDFLAGS、LD_LIBRARY_PATH 和 PKG_CONFIG_PATH。系统 GMP 探测为空。

| 验证 | 退出码 | 读数 |
| --- | ---: | --- |
| 冻结旧版本默认源码路线 | 1 | Nettle 探测找不到已构建的 GMP，GnuTLS 缺 Hogweed。仅对照使用临时搜索路径曾构建成功，GnuTLS 仍含绝对 RUNPATH |
| 修复候选默认构建 | 0 | 337.666 秒，限时 2400 秒。GnuTLS 重链去除绝对搜索路径，核对 SONAME、NEEDED 与导出符号。FFmpeg 的暂存库搜索路径仅用于构建期链接 |
| 独立重定位及装载 | 0 | 将十库移至另一处并移走原安装前缀。十个 AArch64 ELF 的摘要、SONAME、NEEDED、相对链接和四份许可文本通过，十库均无 RPATH/RUNPATH。各库从迁移后的运行库目录装载 |
| 实际 GMP 与 TLS 运行库 | 0 | `gmpRoute=source`，装载暂存 GMP 6.3.0 和 GnuTLS 3.8.14，`avformat_version=4131685`。TLS/HTTPS 协议查找与网络初始化、清理通过 |
| Linux x86_64 容器复建 | 0 | 130.147 秒，x86 汇编开启，九库闭包，实装系统 GMP 6.2.1。主机首轮读取 UTF-8 记录失败，按 UTF-8 独立复核通过 |
| Android ARM64 实验档复建 | 0 | 138.572 秒，十库和链接探针摘要与已评审实验产物一致。原 4 KiB 测试设备 APK 装载证据继续适用该组二进制。正式入口按预期退出 1，`releaseEligible=false` |

66 项运行库测试、材料、来源边界、文档覆盖、OpenSpec strict 和差异空白检查均退出 0。脱敏命令、真实退出码、构建记录、重链前后 ELF、重定位输出在原工作树 `.local/evidence/pr28/source-gmp-final/`。两轮失败和临时搜索路径对照的原始证据保留，设备的本轮隔离目录已清理。

以上为运行库构建与装载证据。Linux ARM64 和 Android 的 SDK RTSPS 端到端、信任根、Android 16 KiB 页及正式分发仍待验或待决策。
