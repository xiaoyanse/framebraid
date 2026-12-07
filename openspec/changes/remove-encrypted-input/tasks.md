# Tasks

> 本 change 等级：L3（删公开能力＋ABI 主版本升级；无数据库迁移）。门禁要件：合同先行并过生成器与冻结检查、关键路径单测先红后绿、真实装配集成验证、三平台验证（设备占用项如实标未测）、代码取证（真实退出码）。
>
> 交付拆分：请求一＝合同、生成物、代码、测试、脚本、材料、文档、OpenSpec 一次到位（合同与规格提交排分支最前）；请求二＝Windows 运行库重出与全套门禁（另单）。第 4 节验证由请求一的验证任务书（tb-10d）执行登记。

## 1. 合同与规格先行

- [ ] `docs/design/dual-dll-abi.md` 与 `-types.md` 按本地留档的合同改法稿（不入库）逐处落地（盘点 #1–#12，编号见本地留档的盘点）；合同开头冻结记录清单加一行（主版本另起）。
- [ ] `sdk/abi/constants.json`：`abiMajor` 1→2、`abiMinor` 9→0。
- [ ] 四个生成器真跑（generate-abi / generate-python-abi / generate-rust-abi / generate-csharp-types.py）；生成物枚举核对：数值 6 保留不分配。
- [ ] 冻结基线按主版本另起：照 `02c7b5a` 先例与 `freeze-abi.mjs` 链式机制（脚本第 34 行），r17–r19 原字节保留于 `sdk/abi/history/`。
- [ ] `scripts/sdk/bindings-coverage.json` 暴露状态登记（新状态按检查当时口径，删除项清理）。
- [ ] OpenSpec：本 change 四件移入 `openspec/changes/remove-encrypted-input/` 并过 `openspec validate remove-encrypted-input --strict`；`probe-tls-status` 四件原字节归档后从仓内移除。
- [x] C# 类型生成器探测状态枚举名元组同步去掉 TLS（`scripts/sdk/generate-csharp-types.py`）；重跑生成与 `--check`，生成物 `am_probe_status_e` 只剩 OK 至 PENDING 六个成员。
- [x] `sdk-cross-platform-delivery` 规格增量两条纯加密需求整块移除并在 proposal 顶部留日期注记；严格校验与基点同一条预存告警（规格文件首个 `## ` 节之前有说明文字），无新增告警或错误。
- [x] 合同 §1.4 破坏兼容规则随主版本升级修订（导出名与 DLL 文件名不变、主版本经版本协商区分），§8.3 映射表同改。

## 2. 相机库与相机 FFI 层代码

- [ ] 删 `sdk_io/tls_classify.rs`、`sdk_io/tls_log.rs`、`IoError::Tls`/`TlsReason`（盘点 #23–#28）。
- [ ] 打开与读流失败 TLS 分支回退 Network（#29、#31、#32）；`validate_url` 白名单收敛（#26；isapi 仅 http、流源仅 rtsp）。
- [ ] 独立读源 `media/rtsp.rs` 仅认 `rtsp://`、默认端口 554；`open_input` 对非 `rtsp://` 的 URL 形态地址（含 `rtsps://`、`http(s)://`）在入口直接返回错误、不交给 FFmpeg（移除预探测跳过未知方案照常下走的行为）；本地文件路径照旧接受（#33；322 为预探测里 rtsps 形态的默认端口，随 rtsps 移除）。
- [ ] `ffmpeg_lib.rs` 两符号装载项删除（#34；全仓确认无其他引用后）。
- [ ] 相机 FFI 层 TLS 快照/探测映射/重连分支与单测删除（#35–#36、#40–#41、#43–#46）。
- [ ] 「加密地址在三个入口被拒」用例，先红后绿。
- [ ] 「必须保留」九项共享设施逐一核对未动（盘点第二节）。

## 3. 依赖、脚本与运行库材料

- [ ] reqwest 改 `default-features = false, features = ["blocking"]`；删 rustls 直依赖（#48–#49）；重生成 Cargo.lock；`cargo tree` 实证掉出包清单（含 quinn 触发实测）。
- [ ] `collect-rust-licenses.py`（不带 --check 后再 --check）；第三方材料检查同步。
- [ ] 删 `test-camera-tls-fault.py`、`camera_tls_fixture.py`、`test_camera_tls_fault.py`（#51–#53，同批删）。
- [ ] Unix tls 档从 `ffmpeg_unix_profiles.py`、`ffmpeg_tls_chain.py`、`ffmpeg_android_tls.py`、`build-ffmpeg-runtime-unix.py` 整体删除（#54–#56）。
- [ ] Windows 配方去 schannel 与 https,tls（#57；本批不重出二进制）。
- [ ] 第三方材料清单与 ffmpeg-build README 的 TLS 链内容删除（#60–#61）。

## 4. 验证（tb-10d 执行登记）

- [ ] Windows 本机受影响测试与门清单。
- [ ] Linux x86 容器门清单（计时门按安静窗口口径，取不到标参考）。
- [ ] Linux ARM64 与安卓：设备占用、基线缺失，如实标未测。
- [ ] 明文与 FILE 源既有用例读数不变对照。

## 5. 文档与记录

- [ ] `sdk/INTEGRATION.md`：删「传输安全诊断」整节、凭据说明去 rtsps、原位置换一段指引（加密地址不再支持、同批更换版本、指向迁移指南）；迁移说明正文落 `docs/MIGRATION.md` 新增「ABI 1.9 → 2.0」一段（全文见本地留档的迁移改法稿，不入库）。
- [ ] 双语 README、`docs/SUPPORT.md`、GETTING_STARTED 中英、examples README、ROADMAP 删改（#65–#69、#71）。
- [ ] `docs/RELEASE_STATUS.md`：各 TLS 小节保留为历史，新增「加密接入已移除」条目；三份纯 TLS 验证记录原字节归档 `.local/archive` 后从仓内移除并留去向（pr26/pr28/issue32）；pr30 与 sdk-cross-platform 两份加「已随功能移除」注记（#62、#70）。
- [ ] `CHANGELOG.md` 只动 Unreleased：删未发布加密能力条目，加不兼容变更条目并引用迁移小节；历史定版段一字不改。
- [x] `sdk-cross-platform-delivery` 按本地留档的 OpenSpec 处置建议稿（不入库）就地标注（proposal 2 处、design 8 行、tasks 条目）（另：规格增量两条纯加密需求已移除，见第 1 节）。
- [ ] `sdk-source-revisions.json` 指纹登记：依赖移除后全量盘点、一次补齐（#22）。
