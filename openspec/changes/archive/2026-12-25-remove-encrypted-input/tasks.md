# Tasks

> 本 change 等级：L3（删公开能力＋ABI 主版本升级；无数据库迁移）。门禁要件：合同先行并过生成器与冻结检查、关键路径单测先红后绿、真实装配集成验证、三平台验证（设备占用项如实标未测）、代码取证（真实退出码）。
>
> 交付拆分：请求一＝合同、生成物、代码、测试、脚本、材料、文档、OpenSpec 一次到位（合同与规格提交排分支最前）；请求二＝Windows 运行库重出与全套门禁（另单）。第 4 节验证由请求一的验证任务书（tb-10d）执行登记。

## 1. 合同与规格先行

- [x] `docs/design/dual-dll-abi.md` 与 `-types.md` 按本地留档的合同改法稿（不入库）逐处落地（盘点 #1–#12，编号见本地留档的盘点）；合同开头冻结记录清单加一行（主版本另起）。
- [x] `sdk/abi/constants.json`：`abiMajor` 1→2、`abiMinor` 9→0。
- [x] 四个生成器真跑（generate-abi / generate-python-abi / generate-rust-abi / generate-csharp-types.py）；生成物枚举核对：数值 6 保留不分配。
- [x] 冻结基线按主版本另起：照 `02c7b5a` 先例与 `freeze-abi.mjs` 链式机制（脚本第 34 行），r17–r19 原字节保留于 `sdk/abi/history/`。
- [x] `scripts/sdk/bindings-coverage.json` 暴露状态登记（新状态按检查当时口径，删除项清理）。
- [x] OpenSpec：本 change 四件移入 `openspec/changes/remove-encrypted-input/` 并过 `openspec validate remove-encrypted-input --strict`；`probe-tls-status` 四件原字节归档后从仓内移除。
- [x] C# 类型生成器探测状态枚举名元组同步去掉 TLS（`scripts/sdk/generate-csharp-types.py`）；重跑生成与 `--check`，生成物 `am_probe_status_e` 只剩 OK 至 PENDING 六个成员。
- [x] `sdk-cross-platform-delivery` 规格增量两条纯加密需求整块移除并在 proposal 顶部留日期注记；严格校验与基点同一条预存告警（规格文件首个 `## ` 节之前有说明文字），无新增告警或错误。
- [x] 合同 §1.4 破坏兼容规则随主版本升级修订（导出名与 DLL 文件名不变、主版本经版本协商区分），§8.3 映射表同改。

## 2. 相机库与相机 FFI 层代码

- [x] 删 `sdk_io/tls_classify.rs`、`sdk_io/tls_log.rs`、`IoError::Tls`/`TlsReason`（盘点 #23–#28）。
- [x] 打开与读流失败 TLS 分支回退 Network（#29、#31、#32）；`validate_url` 白名单收敛（#26；isapi 仅 http、流源仅 rtsp）。
- [x] 独立读源 `media/rtsp.rs` 仅认 `rtsp://`、默认端口 554；`open_input` 对非 `rtsp://` 的 URL 形态地址（含 `rtsps://`、`http(s)://`）在入口直接返回错误、不交给 FFmpeg（移除预探测跳过未知方案照常下走的行为）；本地文件路径照旧接受（#33；322 为预探测里 rtsps 形态的默认端口，随 rtsps 移除）。
- [x] `ffmpeg_lib.rs` 两符号装载项删除（#34；全仓确认无其他引用后）。
- [x] 相机 FFI 层 TLS 快照/探测映射/重连分支与单测删除（#35–#36、#40–#41、#43–#46）。
- [x] 「加密地址在三个入口被拒」用例，先红后绿。
- [x] 「必须保留」九项共享设施逐一核对未动（盘点第二节）。
- [x] 验证批发现的回归随批修复：删 `tls_classify` 时把「reqwest 请求级超时归超时」语义一并删掉，明文 HTTP 超时被归为不可达——`sdk_io/http.rs`、`mjpeg.rs` 恢复按超时归类并补半开连接回归用例（提交 `ecf30a4`，先红后绿）。

## 3. 依赖、脚本与运行库材料

- [x] reqwest 改 `default-features = false, features = ["blocking"]`；删 rustls 直依赖（#48–#49）；重生成 Cargo.lock；`cargo tree` 实证掉出包清单（含 quinn 触发实测）。
- [x] `collect-rust-licenses.py`（不带 --check 后再 --check）；第三方材料检查同步。
- [x] 删 `test-camera-tls-fault.py`、`camera_tls_fixture.py`、`test_camera_tls_fault.py`（#51–#53，同批删）。
- [x] Unix tls 档从 `ffmpeg_unix_profiles.py`、`ffmpeg_tls_chain.py`、`ffmpeg_android_tls.py`、`build-ffmpeg-runtime-unix.py` 整体删除（#54–#56）。
- [x] Windows 配方去 schannel 与 https,tls（#57；本批不重出二进制）。
- [x] 第三方材料清单与 ffmpeg-build README 的 TLS 链内容删除（#60–#61）。
- [x] 验证批发现的漏改随批修复：绑定、示例与测试脚本的主版本判断未随 ABI 2.0 更新——`safe_sdk.py` 工作预算接口守卫、C# `HardwareReports.cs`、示例 `lifecycle.c`（`abi_major == 1` 断言）、`test-hardware-report.py`（1.0 初始化下限写法）、`test-inference-hardware.py`、`test-previous-binding.py`（改为断言 1.x 旧绑定被 2.0 库拒初始化）（提交 `ec8556e`；语言封装与示例的定向验证见本机留档 `.local/tests/fix-major-gates-20261207-104311/`，来源为修复线在同一份代码上的验证）。

## 4. 验证（tb-10d 执行登记）

- [x] Windows 本机受影响测试与门清单。（2026-12-07 两轮，受验提交 `ec8556e`：CI 同款四连退出码全 0，测试合计 667 通过／0 失败／93 忽略；A 基线口径（解码档＋编码档＋`NOENC=1`，37 门）37 绿 0 红，B 对表口径（`FF=ENC=编码档`，34 门）33 绿 1 红——67-archive 为对表口径固有的配对结构性红（脚本把编码档当解码档做写入口-unsupported 检查），基线口径轮同门通过，该轮供运行库重出线对表；`test-previous-binding` 退出码 0（1.x 旧绑定被 2.0 库拒初始化）。解码基线计时门两轮通过，非安静窗口按口径标「参考」。首验批（`85940d2`）功能门清单暴露的两处随批缺陷（明文 HTTP 超时归类回归、绑定/示例主版本判断漏改）已修复，见第 2、3 节修复条目。读数见 RELEASE_STATUS 验证登记与本机留档 `.local/tests/remove-encrypted-d-20261207-095457/`、`.local/tests/remove-encrypted-d2-20261207-111838/`。）
- [x] Linux x86 容器门清单（计时门按安静窗口口径，取不到标参考）。（2026-12-07，受验提交 `ec8556e`：FFRT 用带 x86 汇编的解码档——首验批误用早期无汇编手编档，22/50 的 bframes 断言失败归因于此，更正运行档后消除；ENC/NOENC 照旧，37 门 37 绿 0 红；65 计时门按口径标「参考」。）
- [x] Linux ARM64 与安卓：设备占用、基线缺失，如实标未测。（2026-12-07：两平台保持未测——设备占用、基线缺失；已在 docs/RELEASE_STATUS.md 验证登记与 docs/MIGRATION.md 未验项如实登记。本项只要求如实标注，不代表两平台已验证。）
- [x] 明文与 FILE 源既有用例读数不变对照。（首验批发现明文 HTTP 请求级超时被归为不可达——删 `tls_classify` 时丢失超时归类语义的本批回归；已随批修复并先红后绿（`ecf30a4`，含半开连接回归用例）。修复后明文 RTSP/HTTP/FILE 全链路在测试与两平台门清单全绿。）

## 5. 文档与记录

- [x] `sdk/INTEGRATION.md`：删「传输安全诊断」整节、凭据说明去 rtsps、原位置换一段指引（加密地址不再支持、同批更换版本、指向迁移指南）；迁移说明正文落 `docs/MIGRATION.md` 新增「ABI 1.9 → 2.0」一段（全文见本地留档的迁移改法稿，不入库）。
- [x] 双语 README、`docs/SUPPORT.md`、GETTING_STARTED 中英、examples README、ROADMAP 删改（#65–#69、#71）。
- [x] `docs/RELEASE_STATUS.md`：各 TLS 小节保留为历史，新增「加密接入已移除」条目；三份纯 TLS 验证记录原字节归档 `.local/archive` 后从仓内移除并留去向（pr26/pr28/issue32）；pr30 与 sdk-cross-platform 两份加「已随功能移除」注记（#62、#70）。
- [x] `CHANGELOG.md` 只动 Unreleased：删未发布加密能力条目，加不兼容变更条目并引用迁移小节；历史定版段一字不改。
- [x] `sdk-cross-platform-delivery` 按本地留档的 OpenSpec 处置建议稿（不入库）就地标注（proposal 2 处、design 8 行、tasks 条目）（另：规格增量两条纯加密需求已移除，见第 1 节）。
- [x] `sdk-source-revisions.json` 指纹登记：依赖移除后全量盘点、一次补齐（#22）。（check-boundary 全量盘点通过：受控源 322 文件／13 项豁免，退出码 0。）

## 6. 请求二：Windows 运行库重出与登记（2026-12-07，tb-12 执行）

- [x] 重出产物归档核对与构建记录入库：`sdk/runtime/ffmpeg-build/encode-20261207.json` 与归档 build-record.json 逐字节一致（SHA-256 `7b744cec…`），`minimal-20261026.json` 原字节保留；入库前脱敏核对通过（记录内路径均为仓内路径，无账号名与设备信息）。
- [x] Windows 编码档构建说明现行化：准备工作补全（gcc 15.2.0-9、binutils、pkgconf、libx264 开发包 0.165.r3222.b35605a-2、zstd）、输出六件、能力边界按构建记录实际配置、`minimal-20261026.json` 先后关系交代、删「重出前」句。
- [x] 构建脚本 pkg-config 开工自检：configure 之前检查，缺失即失败并给补装指引（两场景实测——无 pkg-config 环境立即退出码 1 并出人话提示；在场环境通过自检走到后续步骤）。
- [x] 「重出前」句清理：合同 `docs/design/dual-dll-abi.md`、`docs/MIGRATION.md` 未验项段、`docs/RELEASE_STATUS.md` 顶部条目、`sdk/runtime/ffmpeg-build/README.md` 四处改为「已按去除传输加密的配方重出并登记」；`docs/verification/sdk-dll-version-info-20261202.md` 为历史记录不改写；change 目录 design/spec 两处为请求一拆分决策与条件性需求条款不改写（理由见验证记录）。
- [x] 材料锁五 DLL 哈希换新留痕（旧值→新值映射＋换因）、scope 同步；`sdk/third-party/README.md` 与 `docs/RUNTIME-LICENSING.md` 相应段核对同步。
- [x] 交付候选打包验证：复跑通过（2026-12-08，真实退出码 0）。判据读数：manifest `runtime/onnxruntime-cpu/onnxruntime.dll`＝`66e62f7b…`（cp312 wheel 解包件）；`licensing.gaps` 含 DML 组验证专用注记与源码闭包注记、无许可文本/工件缺口（五工件全对锁）；FFmpeg 六件哈希＝2026-12-07 重出值（与材料锁逐一相等）；`licensing.status=materials-present-review-required`；`check-boundary` 0（`da608cdd`，324 受控源文件）。材料锁 DML 三件加 `packagingScope=verification-only`（哈希零改动）、打包器验证专用豁免与两处失效引用修复随批落地。读数、staging 偏离与未决项见 [complete-candidate-20261208.md](../../../docs/verification/complete-candidate-20261208.md)（受阻原记录见 runtime-encode-rebuild-20261207.md 第 4 节）。
- [x] 登记收尾：`docs/verification/runtime-encode-rebuild-20261207.md` 新增；`CHANGELOG.md` Unreleased 加条目；`docs/RELEASE_STATUS.md` 增「运行库重出登记」段（含官方对表读数：34 门与请求一对照轮逐门退出码相同，33 道为 0、67-archive 两侧同为 1，计时类标参考）。
