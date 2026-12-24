# migrate-tests-to-ci 立项：测试迁入 GitHub 自动检查（除真机硬件与计时）

门禁等级：L1（配置/工具类：只动检查工作流、测试装配与文档，不动 SDK 业务代码、公开 C 接口与 ABI、运行库二进制）。门禁要件：工作流语法与干跑验证、每批「改前/改后在检查环境实际运行的用例数」对照留证、连续多轮定时运行稳定后才升为合入前必过、中英文文档同步。

## Why

现状（2026-12-25 于主干 `e19fde7` 核实）：

- 现有快速检查 `.github/workflows/ci.yml` 每次推送与请求都跑：Rust fmt/clippy/工作区测试（windows + ubuntu 双机）、发布构建（shared-frames）、四个生成器 `--check`、来源边界检查、仅 3 个 Python 绑定脚本（`test-safe-bindings.py`、`test-library-names.py`、`test-sdk-load-diagnostics.py --python-only`）。
- `scripts/sdk/` 下集成脚本共 **65 个**（`test-*.py` 63 个、`check-*.py` 2 个），其中仅上述 3 个进了持续检查；其余 62 个依赖本机 DLL、运行库、样本或模型，只在发版与验收时手工执行——缺陷发现后置到合并之后。
- `crates/` 下 `#[ignore]` 用例共 **131 条**，依赖环境变量提供运行库、样本或模型：`AM_RT_FFMPEG_DIR`（21 处引用）、`AM_SDK_ORT_LIBRARY`（9）、`AM_SDK_ORT_DIR`（3）、`AM_RT_ORT_GPU_LIBRARY`（3）、`AM_SDK_MODEL`/`AM_SDK_RAW_MODEL`（7）、`FB_ROI_PHOTOS`/`FB_AI_PHOTOS`（8）、`AM_SDK_SEEK_SAMPLE`/`AM_SDK_FILE_SOURCE_SAMPLE`/`AM_SDK_FFPROBE`（6）等。这些用例在持续检查环境里被跳过，等于解码、推理与媒体主链路的真实装配回归不自动跑。
- 计时类已有先例：`linux-x64-baseline-timing.yml` 为手动触发的单次取证，刻意不进常规门。真机硬件（Jetson、RK3588）按 AGENTS.md 留在设备与一次性取证。

目标：除真机硬件与计时类外，全部测试进入 GitHub 自动检查；真机、GPU/NPU、硬件解码、计时与长稳仍留在设备和一次性取证。

## What Changes

- **第一批（Rust 被忽略用例中只差运行库/样本/模型的部分）**：检查环境安装 FFmpeg 与 ONNX Runtime 的公开可再分发构建（许可允许下载使用、来源与许可登记在案）；样本与模型用合成数据在检查内现场生成；相应解除忽略标记或由检查提供环境变量。不改用例断言与通过标准。
- **第二批（不需要 GPU 与真机的 DLL 级 Python 集成脚本）**：检查内先按发布口径构建两个正式版 DLL，再运行 `scripts/sdk/test-*.py` / `check-*.py` 中不依赖硬件加速的脚本；需要 GPU/真机的脚本维持本地或设备执行并在文档登记。
- **第三批（平台扩展）**：Linux ARM64 公共免费检查机上跑编译与 CPU 用例；Android 交叉编译检查。
- **触发分层**：现有快速检查（格式、静态检查、单元测试、发布构建、接口生成一致性）保持每次请求都跑；新增集成检查在合入主干前与每晚定时各跑一次；稳定后按批升格。
- **许可纪律**：第三方运行库只取许可允许下载使用的公开构建，逐件登记来源、版本与许可；不引入 GPL 构件到商用模块；厂商未授权的运行库（RK3588 相关）不进检查环境。
- **不做**：不提交模型、运行库、凭据与内部证据（沿用 AGENTS.md 条文）；不把检查机上的计时读数当作计时门证据（计时门为计时类，留在一次性取证工作流）；现有快速检查的通过标准不放宽。

## Capabilities

### New Capabilities

- `migrate-tests-to-ci`: 测试迁入自动检查——三批迁移（Rust 运行库依赖用例、DLL 级 Python 集成、ARM64/安卓平台扩展）、触发分层（请求级快速检查／合入前与定时集成检查）、第三方运行库许可登记纪律、分批升格判据（改前/改后用例数对照＋连续定时稳定）。

## Impact

- 新增/修改 `.github/workflows/`（新增集成检查工作流，不动现有 `ci.yml` 的既有步骤与标准）；`scripts/sdk/` 各脚本的运行环境说明；被解除忽略的 `crates/` 用例的装配代码（仅测试侧）；`CONTRIBUTING.md`、双语 README 的检查说明段、`docs/RELEASE_STATUS.md` 的验证口径。
- 不影响：公开 C 接口与 ABI、生成物、`sdk-source-manifest.json` 指纹、运行库二进制、现有快速检查的任何步骤。
- 风险与对策：第三方运行库在检查机的装载差异——每批先跑改前/改后对照再升格；偶发失败（网络下载、共享机抖动）——连续多轮定时运行稳定后才设为合入前必过，升格判据在 tasks 固化。
