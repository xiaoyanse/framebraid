# 相机证书回环验证

PR #26（Refs #14、Refs #12）。验证使用含 #24 接线的干净 Release SDK，ABI 1.9。

| 平台 | SDK 构建提交 | 相机库 SHA-256 | 随包运行库 |
| --- | --- | --- | --- |
| Windows x64 | `386a38e99abe6ad3d6da27296244f317239eb493` | `0301d428bbf7e4032cad67cf720354f830b69f89fd9c614b0c8ea58290b89b45` | FFmpeg `303510f9d1`，Schannel |
| Linux x86_64 容器 | `0b3bd9e35360b039a01973980f115d44a243ee0e` | `b26b4f4bfe4319bce145778b1330e54470145a4306f324de50c812b639b938ea` | FFmpeg `303510f9d1`，GnuTLS 3.8.14，运行库只读挂载 |

## 运行结果

- Windows 17 案、Linux 18 案，各退出 0。拒连和卡住均报告当前故障类 1。明文 RTSP 与 MJPEG 各拉取 3 帧，ISAPI 明文抓到 1 张 JPEG，故障类均为 0。全部关闭在 5000 ms 内，卡握手阶段取消后 Windows 源关闭 48.552 ms、Linux 11.255 ms。
- Linux 在容器中注入临时信任锚，可信 RTSPS 经 TLS 拉取 3 帧。RTSPS 不受信为类 6、506、`tls: certificate issuer not trusted`，可信链下错名为类 6、506、`tls: certificate hostname mismatch`。Windows 未注入信任锚，不受信及不受信链上的错名均报签发者不受信。拒绝夹具均观察到连接，0 帧、0 个 RTSP 请求、0 次 TLS 端口明文尝试。重连期间的源快照可读。
- HTTPS MJPEG、ISAPI 抓拍的 rustls 客户端使用内置 WebPKI 信任根。两平台对合成签发者及其错名证书均报类 6、506、签发者不受信，夹具侧未收到 HTTP 请求。两入口的可信 HTTPS 与可信链下的独立错名留待有可用测试信任配置时验证。
- 两平台故意将不受信夹具的预期故障类改为网络类，验证脚本均退出 1，失败项为源故障类及快照故障类错误。Linux 容器退出后无容器残留，两平台均已核对临时目录删除。

## 过期证书

夹具生成已过期叶证书，并用 OpenSSL 单独核对链、目标 IP 和有效期。SDK 与同一随包 FFmpeg 的独立探针分别记录。

| 平台 | FFmpeg 原生打开与日志 | SDK 对象诊断 |
| --- | --- | --- |
| Windows Schannel | `-1313558101`，`Creating security context failed (0x80090325)` | `506`、TLS 6、`tls: certificate issuer not trusted` |
| Linux GnuTLS | `-5`，`Peer certificate failed verification` | `506`、TLS 6、`tls: certificate issuer not trusted` |

两平台均无过期专指日志，沿用现有分类表。Windows 的证书链未加入宿主信任库，可信链下的独立过期拒绝仍待验。Linux ARM64、Android ARM64、持续出帧及后续 I/O 预算、受信 RTSPS 同句柄恢复和现场均未验。

原生过期探针使用独立监听器计数，要求实际接触该夹具并完成 TLS 握手观测，应用请求和 TLS 端口明文尝试均为零。上表中的原生返回和后端证书拒绝日志必须同时匹配。用 `--entry rtsp --case expired --native-refused-control` 只改原生探针的目标为未监听回环端口，SDK 仍访问真实过期夹具。Windows 原生拒连返回 −138，Linux 返回 −111，原生过期夹具均为零连接。两平台脚本均退出 1。原生过期证据单独判定，SDK 正向的证书拒绝读数仍保留。

## 复现

`scripts/sdk/test-camera-tls-fault.py --sdk <库路径> --runtime-dir <运行库目录> --expected-sdk-sha <完整构建提交> --json`。用 `--ffmpeg` 与 `--openssl` 指定合成资源工具。私钥写入 `PM_TMP_ROOT` 的专用临时目录。未设时使用 `D:/scratch`。Linux 在断网、用完即销毁的 Docker 容器内设 `PM_TMP_ROOT=/tmp`，对运行库使用只读挂载，设置指向该目录的 `LD_LIBRARY_PATH`，加 `--container-trust`。Windows 保留宿主信任库。用 `--entry rtsp --case untrusted --negative-control` 复核故障类判错。

详细命令、真实退出码、外层时限与逐案读数保存在原工作树 `.local/evidence/`。（2026-12-06 注：原工作树已回收，证据已按原相对布局迁至本仓忽略目录 `.local/archive/worktrees-20261206/pr26/evidence/`。）
