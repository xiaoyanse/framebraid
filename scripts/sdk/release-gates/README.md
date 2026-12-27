# 发版功能门清单目录（release-gates）

发版候选对发布件实物跑的功能门清单单源。37 清单项＝31 基础门＋3 编码正向门（设
`ENC`）＋3 不支持模式门（`NOENC=1`），另有 24a 真硬解段仅设备渠道（设
`DEVICE_ONLY=1`）。决策口径（2026-12-27）：能上 GitHub 托管运行器的发版门全部
迁上去，真硬件门留在设备上按需跑；清单随受验版本一起走，故入仓为唯一来源。

与 `ci-gates/` 的关系：两目录用途不同、互不并拢。`ci-gates/` 是「测试迁入自动
检查」的日常清单（Rust 被忽略用例与 DLL 级 Python 集成脚本，检查机常跑）；
本目录是发版门清单，按版本对发布件实物逐门执行。两清单有 29 条脚本同源
（`python-tier1.txt` 已覆盖其中 29 条门），但受验对象、运行库档与对账口径不同，
不互相替代。

## 清单格式与调用约定

`gates-list.sh` 由平台驱动脚本 `source`，与 v0.13.1 三平台同一份清单文件逐字
同源。调用方必须先定义（语义见清单头注）：

- 函数 `run <名称> <超时秒> <命令…>` 与解释器 `PY`
- 目录：`REL`（发布件双动态库）、`FF`（FFmpeg 解码档）、`ORT`、`H2`、`FR`、
  `RTP`、`MET`、`TEN`、`MTX`、`W`（检出 `.local/tests` 下不存在的新目录）、
  `EVB`（检出 `.local/evidence` 下不存在的新目录）
- 可选：`REFD`（解码参考目录）、`ENC`（编码档目录）、`NOENC=1`（对解码档跑
  三个编码入口的不支持模式）、`DEVICE_ONLY=1`（选跑真硬解段）

三平台调用入口（v0.13.1 先例，驱动脚本当时在发版证据目录、入仓属后续批次）：

| 平台 | 入口 |
| --- | --- |
| Windows x64 | 本机驱动脚本（先例 `gates-win37-131.sh:59`）`source` 本清单，Git Bash 直跑 |
| Linux x64 | 容器内独立 clone 检出，`source` 本清单 |
| Linux ARM64 | 设备侧驱动（先例 `run-arm.sh:66`）`. ./gates-list.sh`，/tmp 临时目录纪律 |

## 24a 两段化

`24a-decoder-hardware-prefer`（优先硬解）写成两段，命令逐字相同、同一脚本
`scripts/sdk/test-decoder-hardware.py`：

- **CI 段**（清单主体内的 `24a-decoder-hardware-prefer`）：在无硬解实现平台
  （`host_platform.py:16` 旗标＝仅 Windows x64 有实现），脚本内置弱断言生效——
  优先硬解按软件解码执行、回退原因如实上报（含 `UnsupportedPlatform`）、CPU
  出帧成功，即「无硬解时回退 CPU 路径」。发版证据：v0.13.1 Linux x64 容器
  EXIT=0，actual_backend=ffmpeg-cpu。Windows x64 托管机不跑本门（该平台脚本
  恒按真硬解断言，无 GPU 检查机会红），其 CI 臂为 24b（`--software`）。
- **真硬解段**（`24a-decoder-hardware-device`，`DEVICE_ONLY=1` 区块）：仅设备
  渠道，断言真实硬解出帧（`hw_accelerated==1`）。发版证据：v0.13.1 Windows
  发版机 EXIT=0，h264/h265 三例 `hardware=true`。CI 对账按留置计。

## 运行库与夹具来源

| 变量 | 来源 |
| --- | --- |
| `REL` | 发布件实物（Windows zip 解包 / SDK 包解包 / 交叉构建两库） |
| `FF` / `ENC` / `ORT` | 发布随包运行库档包（`sdk/third-party/unix-runtime-materials.json` 锁配方）；CI 检查载体可走 `fetch-ci-runtime-ffmpeg.py` / `fetch-ci-runtime-ort.py` 钉值取件（与注册档的档差已在迁移设计登记） |
| `MTX` | `fetch-ci-runtime-mediamtx.py`（win64／linux64／linux_arm64 制品均已备，钉值见脚本；发版候选工作流的 ARM64 门作业暂仍内联同一钉值） |
| `TEN` | 仓内生成器 `generate-tensor-samples.py` / `generate-batch-samples.py` 可产同类模型；发版存量为开发机 `batch2-inputs/tensors` |
| `H2` / `FR` / `RTP` | 目前只在开发机忽略目录存量（h2-codec / r1-baseline-inputs / h2-rtsp-reconfigure）；仓内 `generate-codec-samples.py` 与 `ci-gates/generate-camera-samples.py` 覆盖同类合成样本但与发版样本集细节有差（附加 frame*.h264/h265、multi-h265.mp4），CI 需补齐生成器覆盖 |
| `MET` | 真实姿态模型作为测试夹具已入仓 `sdk/third-party/test-models/`（AGPL-3.0，随附来源声明），检查机门作业直接用仓内目录；不进任何发布包与源码包 |
| `REFD` | 与运行库同主版本 FFmpeg 命令行预生成的解码参考，目前只在开发机存量；CI 需补生成步 |
| 65 门基线 | `scripts/sdk/baselines/recorded.json`（仓内）；CI 发版候选门经 `CI_BASELINE_JSON` 指向 ci-recorded 系，本地发版门缺省仍指 recorded 系，互不覆盖；OpenCV 参照臂需 opencv（CI 检查机临时安装） |

类别合计：功能 34｜计时 2（62、65）｜硬件 1（24a 两段）。

## 单源声明

本目录 `gates-list.sh` 是发版门清单唯一来源。忽略目录
`.local/hardware/probe/gates-list.sh` 旧副本退役（不再随三平台驱动取用），
今后改门清单只改仓内这份；忽略目录里的平台驱动脚本（`gates-win37-*.sh`、
`run-arm.sh` 等）继续指向各自的清单副本，入仓驱动为后续批次工作。
