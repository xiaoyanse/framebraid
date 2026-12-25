# 测试迁入自动检查·回环流媒体第一批验证记录（2026-12-26）

关联议题 #130，规格 `openspec/changes/migrate-tests-to-ci/`。

## 范围与做法

- **取件脚本** `scripts/sdk/fetch-ci-runtime-mediamtx.py`：钉 MediaMTX v1.23.0，双平台资产与 sha256 写死；下载→本地 sha256 核对→发布页 `checksums.sha256` 二次对账→解包→`--version` 自检→`--paths-file` 输出 `MEDIAMTX_BIN`。本机 Windows 实跑 exit 0（双哈希对账一致）。
- **许可登记** `docs/RUNTIME-LICENSING.md` 新增「MediaMTX（自动检查用）」小节：v1.23.0（官方最新稳定发布）、Windows x64 与 Linux x86_64 资产 sha256、MIT（归档内 LICENSE 原文核实）、仅自动检查使用不随产品分发。
- **样本配方** `scripts/sdk/ci-gates/generate-camera-samples.py` 补 `first-lowdelay.hevc`、`alternate-lowdelay.hevc` 两条低延迟 H.265 配方（rtsp-reconfigure 的 H.265 臂用）。
- **清单** `scripts/sdk/ci-gates/python-tier1.txt` 新增 `camera-loopback` 段：`# platform: windows,linux`、`# timeout: 300`，三条——`test-probe-budget.py`（探测预算）、`test-rtsp-fault-matrix.py`（断流恢复）、`test-rtsp-reconfigure.py`（重配）。脚本自起 MediaMTX、随机回环端口、只清自己进程，与运行器逐条独立子进程模型契合；`--mediamtx` 占位符 `mediamtx_bin`。
- **夹具脚本** `scripts/sdk/ci-gates/prepare-python-fixtures.py` 新增 `--mediamtx` 参数并写入配方键 `mediamtx_bin`。
- **工作流** `.github/workflows/ci-integration.yml`：「Fetch FFmpeg runtimes」后新增「Fetch MediaMTX runtime」一步；Windows 与 Linux 的「Prepare Python gate fixtures」各自 source `mediamtx-paths.env` 并传 `--mediamtx "$MEDIAMTX_BIN"`；不并入 GITHUB_ENV。

## 读数

- 两平台干跑（`run-python-gates.py --dry-run`）：Windows **52 条**、Linux **47 条**（g-language＋六个集成段；camera-loopback 段两平台各 3 条）。清单与主干版条目级比对（去注释、去空行、排序后 diff）：恰为新增三条，无其他差异。
- 本机 Windows 整份清单实跑（夹具由 `prepare-python-fixtures.py` 现场生成、只靠配方运行）：**52 条执行 51 绿 1 红 0 遗漏**。版本信息 1 条红，原因是本机复用的发布版 DLL 内嵌提交与检出 HEAD 不一致（该条断言「DLL 内嵌提交＝检出 HEAD」，检查机内按检出现场构建 DLL 天然自洽），此条归检查机实证。camera-loopback 段三条全绿（探测预算 6.8s、断流恢复 23.5s、重配 15.6s）。

| 段 | 条数 | 结果 |
| --- | --- | --- |
| g-language | 4 | 全绿 |
| windows-static | 1 | 全绿 |
| vision-core | 11 | 全绿 |
| windows-vision-host | 2 | 全绿 |
| vision-extra | 6 | 全绿 |
| windows-lang-run | 1 | 全绿 |
| camera-decode | 13 | 全绿 |
| camera-structure | 6 | 全绿 |
| windows-version-info | 1 | 1 红（DLL 内嵌提交≠检出 HEAD，归检查机实证） |
| camera-encode | 4 | 全绿 |
| camera-loopback | 3 | 全绿 |

## 未验项

- 检查机两平台首次实跑（本批随请求的集成检查运行为准）。
- MediaMTX 的 Linux 装载与三条脚本 Linux 侧运行归检查机首次实跑核验。
