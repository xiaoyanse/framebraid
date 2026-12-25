# remove-encrypted-input 设计

门禁等级：L3（删公开能力＋ABI 主版本升级；无数据库迁移）。要件：关键路径单测（先红后绿）、真实装配集成验证、三平台验证（设备占用项如实标未测）、代码取证（真实退出码）。全仓事实源：本地留档的全仓盘点（77 条带 file:line，不入库；下文「#n」皆指其编号，编号见本地留档的盘点）。

## ABI 与冻结

`sdk/abi/constants.json` 的 `abiMajor` 1→2、`abiMinor` 9→0，且 `AM_ABI_VERSION` 常量显式同改（65545→131072；红队核实三个生成器只读 `constants.AM_ABI_VERSION` 键，漏改常量则生成物静默漂移），两个 DLL 同升。受控点实测：`constants.json:2-5` 三键、`scripts/sdk/freeze-abi.mjs:32,34,36` 三处硬编码（id 字符串、previousFreezeSha256 读 `history/freeze-v1.9-r18.json`、abiVersion 65545）全部同改。冻结基线按主版本另起：`history/` 目录只有 r1–r18，现行 `sdk/abi/freeze-v1.json` 本身就是 r19 基线——轮转时先把 `freeze-v1.json` 原字节存为 `history/freeze-v1.9-r19.json`，再出新主版本基线并按链式机制回指（先例 `02c7b5a`）；r17、r18 已在 `history/` 原字节保留；`sdk/abi/defaults.json:2` 的 `"abiVersion": 65536` 按先例不动；`docs/design/dual-sdk-abi-freeze-v1.1.md` 不另起新文档、也不动它（在 freeze 工件清单内）；`docs/README.md:31` ABI 版本表述同批改。合同开头的冻结记录清单加一行。SDK 包版本开发期不动，定版时另议。C# 类型生成器的探测状态枚举名元组同步去掉 TLS（`scripts/sdk/generate-csharp-types.py`，它读重生成后的 Python 绑定）。合同 §1.4 破坏兼容规则同步修订（导出名与库文件名不变，主版本由版本协商区分；§8.3 映射表同改）。

## 枚举

`am_fault_class_e` 删 `AM_FAULT_TLS`、`am_probe_status_e` 删 `AM_PROBE_TLS`（盘点 #11–#12；生成物 #13–#17 随生成器更新，禁手改）。数值 6 在两个枚举里保留不分配、不报告——合同枚举处与迁移说明各写一句「6 已保留（原传输安全类别，已移除）」；其余枚举值不重编号。

## 加密地址的处置

不设带「加密」字样的专门错误。`validate_url`（`crates/am-camera/src/media/sdk_io/mod.rs:124-127` 实测）方案白名单收敛：isapi 仅 `http`、流源仅 `rtsp`，加密地址返回既有 `camera.urlInvalid`（盘点的「必须保留」节：函数本身、长度/控制字符/host 校验全保留）；详情文案沿用既有「方案不支持」类固定文案，没有就新增一条通用固定文案。独立读源 `media/rtsp.rs` 只认 `rtsp://`（默认端口 554）。盘点记的 322 是独立读源 TCP 预探测里 rtsps 形态的默认端口（`media/rtsp.rs` 第 179–183 行）；移除后只认 `rtsp://`，rtsps 地址在入口被拒、不会走到端口默认值。另补硬要求：`media/rtsp::open_input` 对非 `rtsp://` 的 URL 形态地址（含 `rtsps://`、`http(s)://`）在入口直接返回错误、不交给 FFmpeg——现有预探测对不认识的方案是跳过探测照常往下走，不补这条则 rtsps 地址会被原样送进运行库；本地文件路径照旧接受。探测候选里的加密地址走既有路径：候选 URL 校验经 `sdk_io::validate_url` 返回 `AM_ERR_CAMERA_URL_INVALID`（`crates/camera-ffi/src/probe/planning.rs:107-110` 实测）。流源打开、探测、抓拍三个入口一致。

## 代码移除

删 `sdk_io/tls_classify.rs`、`sdk_io/tls_log.rs`（#27–#28，含合同 #6 的日志回调窗口契约）、`IoError::Tls(TlsReason)` 与 `TlsReason`（#23–#24）；打开与读流失败的 TLS 分支回退 Network（#29、#31、#32）；`ffmpeg_lib.rs` 只供日志窗口用的两个符号装载项随删（#34，先全仓确认无其他引用）；相机 FFI 层 TLS 故障快照、探测映射、MJPEG 重连 TLS 分支与相关单测删除（#35–#36、#40–#41、#43–#44、#45–#46）；`validate_url` 白名单收敛（#26）；独立读源 rtsps 形态移除（#33）。新增「加密地址在三个入口被拒」用例，先红后绿。盘点第二节「必须保留」九项共享设施一个不动（明文 HTTP 客户端、Digest 认证、URL 校验函数、IoError 其余变体、故障类别机制、探测机制、明文 RTSP 两线、FILE 源与订阅重连、base64/sha2/md5）。

## 依赖

reqwest 改 `default-features = false, features = ["blocking"]`（#48），删 rustls 直依赖（#49）；重生成 Cargo.lock 与许可清单（`collect-rust-licenses.py` 不带 --check 后再 --check）；第三方材料检查同步。用 `cargo tree` 实证掉出包（预期 rustls/hyper-rustls/tokio-rustls/webpki-roots/ring/quinn 系/untrusted/subtle，zeroize 归属待实证——盘点第三节）。reqwest 本身保留（明文客户端与 Url 解析仍在用）。

## 运行库

Unix 的 tls 档从构建脚本、配方常量、第三方材料清单、运行库构建说明里整体删除（#54–#56、#60–#61；GnuTLS 链及其许可材料不再登记）；Windows 配方去掉 schannel 与 https,tls 协议（#57）。**本批不重出 Windows 运行库二进制**——重出与全套门禁放第二个请求；合同里写清「随包 Windows 运行库二进制在重出前仍含未被调用的 TLS 协议实现」。本机 `.local` 留档不动。

## 合同文本

`docs/design/dual-dll-abi.md` 与 `-types.md` 逐处改法与替换文本见本地留档的合同改法稿（不入库；对照盘点 #1–#12 编号）：删 AM_FAULT_TLS 专段、脱敏文案表、RTSPS 平台差异、日志回调窗口契约；改写故障类别列举、重连可观测性段、探测状态列举、探测预算段（去掉 RTSPS 分类窗口字样，预算与截止机制保留）、Unix 运行库白名单句；ABI 版本号与冻结记录同步。迁移说明正文落 `docs/MIGRATION.md` 新增「ABI 1.9 → 2.0」一段（全文见本地留档的迁移改法稿，发布说明链接过来），`sdk/INTEGRATION.md` 只在原位置留一段指引（加密地址不再支持、同批更换版本、指向迁移指南）：加密地址改明文地址、两个枚举值移除且 6 保留、ISAPI 用 HTTP 端点、运行库要求。

## 测试脚本

删 `test-camera-tls-fault.py`、`camera_tls_fixture.py`、`test_camera_tls_fault.py`（#51–#53；后两者直接引用被删的绑定常量，必须同批删——盘点连锁风险 2）；其余门禁脚本不动。

## 文档与记录

INTEGRATION 删「传输安全诊断」整节、凭据说明去 rtsps（#63–#64）；README 中英、SUPPORT、GETTING_STARTED 中英、examples README、ROADMAP 删改（#65–#69、#71）；RELEASE_STATUS 各 TLS 小节保留为历史，新增「加密接入已移除」状态条目（#70）；三份纯 TLS 历史验证记录（pr26、pr28、issue32）原字节归档到 `.local/archive` 后从仓内移除，RELEASE_STATUS 留一句去向；pr30 与 sdk-cross-platform 两份保留、TLS 处加「已随功能移除」注记（#62）；CHANGELOG 只动 Unreleased——删其中描述未发布加密能力的条目，加不兼容变更条目并引用迁移小节，历史定版段一字不改。

## OpenSpec

`remove-encrypted-input` 四件（本 change；proposal 已立，design/spec/tasks 随本设计）；`sdk-cross-platform-delivery` 按第十单建议稿就地标注；其规格增量里两条纯加密需求（身份校验加密读取、安卓加密实验运行库重建）整块移除并留日期注记——规范性交付范围，不属于「进展与读数不改写」的范围；`probe-tls-status` 四件原字节归档到 `.local/archive/remove-encrypted-20261207/openspec-probe-tls-status-018aefd/` 后从仓内移除（能力从未发布且规格与新合同相反，留在待归档位置会被误当已完成规格归档提升；盘点 #72）。

## 交付拆分与验证

请求一＝合同、生成物、代码、测试、脚本、材料、文档、OpenSpec 一次到位（合同与规格提交排分支最前）；请求二＝Windows 运行库重出与全套门禁（另单）。请求一的验证：Windows 本机受影响测试与门清单；Linux x86 容器门清单（计时门按安静窗口口径，取不到标参考）；Linux ARM64 与安卓按设备登记——设备现被占用、基线缺失，如实标未测。
