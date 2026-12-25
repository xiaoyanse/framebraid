# 集成检查矩阵加 Linux ARM64 检查机条目（#130 第三批）验证记录

- 日期：2026-12-26
- 分支：`pm/ci-arm64-runner`（基于 `pm/ci-ffmpeg-arm64` 分支头 3c6dafa——该分支已给 `fetch-ci-runtime-ffmpeg.py` 补 linux-arm64 两档制品并登记）
- 改动：
  - `.github/workflows/ci-integration.yml`：`gates` 作业矩阵加第三个条目 `ubuntu-24.04-arm`（矩阵行加注释）；MediaMTX 取件步与 Python 门 Linux 对称三步加架构限定。
  - `scripts/sdk/ci-gates/README.md`：「平台限定核查结论」节追加 Linux ARM64 条目小节。
  - 新增本验证记录。

## 范围与边界

- ARM64 条目跑：五份 Rust 门清单全量 72 条（vision-tier1 10＋tier2 9＋tier3 4＋camera-decode 42＋camera-encode 7；清单无 `# platform:` 标记，全平台选中）、ORT/OpenVINO 取件（两脚本均已有 linux-arm64 制品条目与 aarch64 平台识别）、FFmpeg 取件（本分支前置）、tier1/2/3 与相机夹具生成、GPL ffmpeg CLI 入 PATH。
- ARM64 条目不跑（本批，按架构限定跳过）：
  - Python 门 Linux 对称三步（出库/夹具/运行）：构建步骤仍硬编码 `--platform linux-x64`，Python 门上 ARM64 是紧随其后的第二小步；
  - MediaMTX 取件：`fetch-ci-runtime-mediamtx.py` 暂只有 win64/linux64 制品，ARM64 上会取到 amd64 二进制且运行自检失败——该脚本补 linux-arm64 制品后再随 Python 门第二小步一并放开。
- 原生构建的 ARM64 库 GLIBC 基线（ubuntu-24.04 镜像 2.39）高于发版承诺（2.34），CI 构建产物只作检查内自洽载体，**不作发布件**。
- 4 核线程预算沿用既有处置：swap 用例不因 ARM64 捡回（4 vCPU 同判据）；ARM64 单核性能差异对 1800 秒段超时与 60 分钟作业上限的余量影响以首跑实测为准。

## 工作流条件核对（步骤 × 检查机执行表）

| 步骤 | windows-latest | ubuntu-latest | ubuntu-24.04-arm |
| --- | --- | --- | --- |
| checkout（完整历史） | ✓ | ✓ | ✓ |
| 工具链 1.97.1 / rust-cache / setup-python / pip 依赖 | ✓ | ✓ | ✓ |
| Fetch ONNX Runtime CPU | ✓ | ✓ | ✓（脚本识别 aarch64 → linux-arm64 条目） |
| tier1/2/3 夹具生成与清单运行 | ✓ | ✓ | ✓（`--platform linux` 只按清单平台标记过滤，Rust 清单无标记） |
| Fetch OpenVINO CPU runtime | ✓ | ✓ | ✓（linux-arm64 条目） |
| Fetch FFmpeg runtimes (LGPL+GPL) | ✓ | ✓ | ✓（本分支补的 linux-arm64 两档） |
| Fetch MediaMTX runtime | ✓ | ✓ | ✗（`runner.arch != 'ARM64'` 限定） |
| Generate camera samples / ffmpeg CLI 入 PATH | ✓ | ✓ | ✓（GPL 档 linux-arm64 含 ffmpeg CLI） |
| camera decode (LGPL) / encode (GPL) 清单运行 | ✓ | ✓ | ✓ |
| Python 门 Windows 三步 | ✓ | ✗ | ✗ |
| Python 门 Linux 三步 | ✗ | ✓ | ✗（`runner.os == 'Linux' && runner.arch == 'X64'` 限定） |

## 本机验到什么

- 本机无 ARM64 Linux 环境（不起容器、不连设备），检查机实跑不可本机等价；上表为对工作流条件表达式与脚本平台识别代码的静态核对结论（file:line 见报告）。
- YAML 解析通过（两台检查机之外的逻辑核对）：`python -c "import yaml; yaml.safe_load(...)"` 无异常；`run-ci-gates.py --platform linux --dry-run` 对五份 Rust 清单的展开与主机架构无关（只依赖清单标记），Linux 段口径不变。

## 未验项

- `ubuntu-24.04-arm` 首跑实际耗时与 60 分钟作业上限的余量。
- pip 依赖（onnx 1.23.2 / numpy 2.5.4 / pillow 13.0.0）aarch64 manylinux 轮子：2026-12-26 经 PyPI 镜像站索引页核对，三个钉死版本均有 aarch64 manylinux 轮子（onnx 走 abi3，兼容 3.13）；官方索引未直接核对，首跑即验。
- 各门在 ARM64 上的通过性（含 OpenVINO/ORT/FFmpeg ARM64 轮子与共享库在检查机的真实装载）。
- `ubuntu-24.04-arm` 镜像上 setup-python 3.13 的可用性（镜像自带 3.12，setup-python 提供 3.13 aarch64 构建，首跑即验）。
