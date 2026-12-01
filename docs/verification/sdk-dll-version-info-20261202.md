# DLL 文件属性验证记录（2026-12-02）

来源：决策人 2026-12-02 批准给两个 DLL 补文件属性并定下填写内容（版本取自包版本、版权沿用仓根 NOTICE、公司留空）。实现提交 `3c09831`；文档随本文所在提交。改动性质：构建期内部优化——C 接口、ABI、布局、导出与行为零变化，不新增依赖；两个 DLL 各增大 1024 字节（新增版本资源节）。

## 结论

- 重出的两个 DLL 回读字段与定案逐项一致；版本门由红转绿——新增的文件属性一项在无资源的 DLL 上以「没有版本资源」失败，重出后四项全过。
- 冒烟通过：并发生命周期 400 轮、真实模型推理一次（Pose 样例模型、CPU 运行库）、独立解码 H.264/H.265 与 FFmpeg 参考逐字节一致。
- 门禁真实退出码全部为 0。

## 改了什么

| 文件 | 改动 |
| --- | --- |
| `crates/camera-ffi/build.rs`、`crates/vision-ffi/build.rs`（新建，各 10 行） | 包根构建脚本，经 `#[path]` 引入共享模块，分别声明两个 DLL 的文件描述、内部名、原始文件名 |
| `crates/sdk-support/build-support/version_info.rs`（新建，288 行） | 构建期共享逻辑：版本号四段化、NOTICE 版权行、资源源文件生成与入参校验、资源编译器定位（PATH → 注册表 KitsRoot10 → 常规安装目录）、仅 Windows MSVC 目标嵌入、缺编译器即构建失败 |
| `crates/sdk-support/tests/version_info.rs`（新建，261 行） | 纯函数单元测试 24 条 |
| `scripts/sdk/test-version-info.py`（+94 行） | 新增文件属性读取（经系统 version.dll 按字段路径查询）与一条回读测试；既有三项未动 |
| `sdk-source-revisions.json` | 4 个新文件入账，313 → 317 个受控源文件 |
| 文档 | 双语 README（构建前提与产物说明）、`sdk/INTEGRATION.md` §2.1、`docs/RELEASE_CHECKLIST.md` 版本一致项、`CHANGELOG.md` |

## 填写内容与回读

系统读取器（PowerShell `VersionInfo`）对重出 DLL 的回读，两个 DLL 除文件描述、内部名、原始文件名外相同：

| 字段 | am_camera.dll | am_vision.dll |
| --- | --- | --- |
| 文件版本 / 产品版本 | 0.8.4.0（主干当前包版本 0.8.4） | 0.8.4.0 |
| 文件描述 | FrameBraid Media SDK | FrameBraid Vision SDK |
| 产品名称 | FrameBraid SDK | FrameBraid SDK |
| 版权 | 取自仓根 NOTICE 的版权行 | 同左 |
| 原始文件名 / 内部名 | am_camera.dll / am_camera | am_vision.dll / am_vision |
| 公司 | 空 | 空 |

## 验证读数

| 项 | 读数 |
| --- | --- |
| 基线：改动前的版本门对重出前的 DLL | 3 项通过 |
| 红：加上文件属性一项后，对无资源的 DLL | 新增一项失败（`am_camera.dll: 没有版本资源`）；另一项因工作区未提交（嵌入的 clean 标记与当前 dirty 不符）失败，属预期 |
| 绿：重出后 | 4 项全过 |
| 体积 | 5,426,176 → 5,427,200 字节；2,198,528 → 2,199,552 字节 |
| `test-ffi-lifecycle.py` | 400 轮并发生命周期通过；相机 104 个、推理 67 个导出齐全 |
| 真实模型推理（Pose 样例模型、CPU ONNX Runtime） | 一次同步推理返回正常（任务类型 pose、输出形状 1×300×57），关闭干净 |
| `test-decoder.py`（受控 FFmpeg 运行库） | H.264 与 H.265 独立解码到共享帧，与 FFmpeg 参考逐字节一致 |
| `cargo test -p am-sdk-support` | 28 + 6 + 2 + 24 通过，0 失败 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 |
| `check-boundary` | 0（317 受控源 / 13 豁免） |
| 文档符号覆盖 / 零值语义 / ABI 冻结 / 绑定覆盖 / 许可清单 / `cargo fmt --check` | 0 / 0（frozen 11）/ 0 / 0（包数不变）/ 0 |
| 干净提交 `5535bff` 上的正式构建记录脚本 | 通过（17.9 秒；构建输入 343 项，含 4 个新源文件）；打包侧的构建记录校验通过；版本门对这次构建 4 项全过（嵌入的提交号＝HEAD、源码状态 clean） |
| 持续集成（托管构建机，`6139a46`） | 整轮通过：格式、静态检查、工作区测试、两个 FFI crate 的发布构建，以及接口生成一致性作业各步——托管机上同样能定位资源编译器并嵌入属性 |

以上 DLL 都是开发构建，不是发布候选；发布版的读数以发版时的同一版本门为准。

## 未验与边界

- 工作区全量测试未在本机复跑（开发期口径），由持续集成覆盖并通过。
- 只在 Windows x64 MSVC 验证（本机与托管构建机）；其他目标不嵌入资源并给出构建警告。
- 持续集成的接口生成一致性作业自 2026-10-29 起一直失败，与本次改动无关：来源边界检查以离线方式读依赖图，全新构建机没有本地缓存时报找不到依赖，编译测试作业不受影响。已随提交 `6139a46` 修正（该步骤前先拉取锁定的依赖，检查脚本未改），修正后整轮通过。
- 已发布的 DLL（v0.8.3、v0.8.5 及更早）没有文件属性、不回补，自下一个发布版起生效。
- 改名落地（`am_camera.dll` → `am_capture.dll`）时须同步改两处：crate 的库名与构建脚本里的内部名、原始文件名；不一致会被版本门拦下。
- 过程记录：实施稿中读取函数有一处属性名笔误（语法检查查不出），由红跑发现后修正——新脚本必须实际运行一次再采信。首次解码冒烟因运行库目录给错返回 6（不支持），换受控运行库后通过，与改动无关。
- `docs/RELEASE_STATUS.md` 不适用：未发布的变更，定版时随版本登记。

## 证据位置

`.local/evidence/sdk-dll-versioninfo-20261202/`（本地，不入库）：基线 `00-baseline-stale-dlls.txt`、`01-baseline-fresh-dlls.txt`；红跑 `03-red-no-resource.txt`、`03b-red-reason.txt`；格式与静态检查 `04-fmt.txt`、`05-clippy.log`；单元测试 `06-test-sdk-support.log`；重出 `07-release-build.log`；回读 `08-readback-powershell.txt`；绿跑 `09-green-with-resource.txt`；冒烟 `10-smoke-ffi-lifecycle.txt`、`11-smoke-inference.txt`、`12c-smoke-decoder-*.txt`；门禁 `14-gates.txt` 与各门日志；提交前扫描 `16-precommit-scan.txt`；正式构建记录 `build-record.json`、干净提交上的版本门 `21-green-clean-commit.txt`、持续集成记录 `39-ci-final.txt`；可行性探针（实施前，仓内隔离目录，用后已清）：`.local/evidence/sdk-v085-release-20261202/versioninfo-spike/`。
