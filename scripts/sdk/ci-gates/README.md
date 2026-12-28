# 检查门清单目录（ci-gates）

本目录存放「测试迁入自动检查」（openspec `changes/migrate-tests-to-ci`）各批
检查门的清单与装配脚本。第一批两份清单与推理侧第二档清单：

- `vision-tier1.txt`：推理侧第一档，5 段 11 条被忽略 Rust 用例（crate `am-vision` / `am-vision-ffi`）。
- `vision-tier2.txt`：推理侧第二档，7 段 9 条被忽略 Rust 用例（需现场补合成模型生成步；crate `am-vision` / `am-vision-ffi`）。
- `vision-tier3.txt`：推理侧第三档，1 段 4 条被忽略 Rust 用例（需 OpenVINO 公开运行库；crate `am-vision`）。
- `camera-decode.txt`：相机解码/封装档，42 条（crate `am-camera` 23 + `am-camera-ffi` 19），LGPL 运行库档。
- `camera-encode.txt`：相机编码档，7 条（需真实 libx264），GPL 运行库档。

第二批第一份清单（DLL 级 Python 集成脚本，两平台）：

- `python-tier1.txt`：Windows 63 条（无待定段；`# platform: pending` 机制保留备用）；
  Linux 作业跑其中 58 条（g-language、八个集成段、version-info 与真实权重三段），五个仅 Windows 段
  （语言工具链、Windows 专属初始化语义与恢复门、Windows 专属真实权重段）不跑。由 `run-python-gates.py`  按清单逐条独立子进程运行；夹具与配方由 `prepare-python-fixtures.py`
  一条命令生成（按当前平台拼库文件名）。真实权重段（vision-real-model 三段，
  2026-12-27 加入，议题 #173）的模型取仓内测试夹具目录
  `sdk/third-party/test-models`（五件 YOLO ONNX，AGPL-3.0，仅测试用）、参考图取
  `crates/vision/resources/reference/images/bus.jpg`，均为检出内相对路径，
  不经配方占位符；`test-pose-independent-ort` 另需 `onnxruntime` Python 包
  （集成工作流按 1.24.4 与取件运行库同版安装）。

范围真相源是 openspec `changes/migrate-tests-to-ci`（proposal/design/tasks）与
逐用例归类盘点记录（内部工作记录，不入仓），本目录各清单与之对账。

## 这个检查是什么

`.github/workflows/ci-integration.yml` 在 GitHub 托管的检查机
（windows-latest 与 ubuntu-latest）上：

1. 取第三方运行库到检查机临时目录，不进仓、不随包分发（构件与哈希登记见
   [docs/RUNTIME-LICENSING.md](../../../docs/RUNTIME-LICENSING.md)「自动检查环境构件登记」一节）：
   - ONNX Runtime CPU 1.24.4（PyPI 官方轮子，哈希钉死）——推理侧用；
   - OpenVINO CPU 2026.5.1（PyPI 官方轮子，哈希钉死，Apache-2.0）——推理侧第三档用；
   - FFmpeg 共享构建（BtbN 快照标签，LGPL 与 GPL 两档）——相机侧用；
   - MediaMTX v1.23.0（bluenviron/mediamtx 官方发布，哈希钉死，MIT）——
     python-tier1 回环流媒体段（探测预算、断流恢复、重配、读包预留、恢复门）用。
2. 现场生成合成夹具/样本（模型、纯色 PNG、H.264/H.265/MP4 样本；不落仓不提交）。
   推理侧第二档的合成模型由 `prepare-tier2-fixtures.py` 现场生成；第三档由
   `prepare-tier3-fixtures.py` 生成到夹具目录并经 `AM_SDK_PARITY_MODEL` 注入
   （不触碰仓内既有文件）。
3. `scripts/sdk/run-ci-gates.py` 按清单逐段独立进程运行被忽略用例，并与清单
   逐条对账：零失败、零遗漏、不多跑才退出 0；对账表原文留在检查日志。

## 触发方式

| 触发 | 说明 |
| --- | --- |
| `pull_request`（目标分支 main） | 随请求运行，**当前不是合入前必过项** |
| `schedule`（每日 04:23 UTC） | 升格判据的数据来源 |
| `workflow_dispatch` | 手动试跑 |

升格条件（design.md §3）：某批连续 5 次定时运行零偶发失败后，该批升为合入前
必过（改触发/必需状态并登记，不改用例本身）；偶发失败先排障定性，不放宽断言。

## 各份清单需要的环境变量与运行库目录

### vision-tier1.txt（ONNX Runtime CPU 档）

| 变量 | 指向 |
| --- | --- |
| `AM_SDK_ORT_LIBRARY` | 运行库**文件全路径**（Windows `onnxruntime.dll` / Linux `libonnxruntime.so`） |
| `AM_SDK_ORT_DIR` | 运行库目录（FFI 装载链的 runtime_dirs） |
| `AM_SDK_BATCH_SAMPLE_DIR` / `AM_SDK_RAW_MODEL` / `AM_SDK_MATMUL_MODEL` / `AM_SDK_IO_BOUNDARY_DIR` / `AM_SDK_TEST_FIXTURES` | 夹具目录/文件（`prepare-tier1-fixtures.py` 产出） |

### vision-tier2.txt（ONNX Runtime CPU 档，合成模型生成步）

| 变量 | 指向 |
| --- | --- |
| `AM_SDK_ORT_LIBRARY` / `AM_RT_ORT_LIBRARY` | 运行库**文件全路径**（`am-vision` 侧两条用例走 `locate_runtime` 线） |
| `AM_SDK_ORT_DIR` | 运行库目录（FFI 装载链 runtime_dirs） |
| `AM_SDK_TEST_FIXTURES` | 夹具根（其下 `met2-s3/`、`cascade-e2e/`、`vocab-e2e/` 由 `prepare-tier2-fixtures.py` 产出） |
| `AM_SDK_PARITY_MODEL` | [1,3,640,640] 合成模型（openvino 回退矩阵门；未设时回落仓内 `.local/tests` 既有真实模型路径） |
| `AM_SDK_IDLE_STOP_MODEL` | [1,3,640,640] RAW 合成模型（idle_stop 两门） |
| `AM_SDK_BAD_RUN_MODEL` | 越界 Gather 运行期失败模型（selection 原生失败计数门） |
| `FRAMEBRAID_POSE_MODEL` | pose 布局合成模型（preprocess 交替 JPEG 门） |

### vision-tier3.txt（OpenVINO CPU 档）

| 变量 | 指向 |
| --- | --- |
| `AM_SDK_OPENVINO_DIR` | OpenVINO 运行库目录（**进程启动前**设置；`runtime_dirs_registered_engine_loads_and_infers` 依赖进程启动时的值） |
| `AM_SDK_PARITY_MODEL` | `[1,3,640,640]` 恒等合成模型（与 fallback_matrix 同一变量；未设时四条用例回落仓内常量路径 `.local/tests/met2-s3/yolo26n-pose.onnx` 的真实模型——检查环境没有该文件，必须设置） |
| `AM_RT_ORT_LIBRARY` / `AM_SDK_ORT_LIBRARY` | ORT CPU 运行库**文件全路径**（仅 `parity_matches_ort_cpu` 双引擎对拍需要） |

模型夹具由 `prepare-tier3-fixtures.py` 写到 `--output` 夹具目录（默认
`<仓根>/.local/tests/ci-gates/tier3-<时间戳>`，必须是不存在的新目录），经配方
`AM_SDK_PARITY_MODEL` 注入，crates/ 断言零改动、不触碰仓内任何既有文件；
`--recipe-file` 会覆盖同名配方文件（帮助文本已写明），其余目标一律拒绝覆盖。
检查环境用的 OpenVINO 版本（2026.5.1）与本机验证件
`.local/runtimes/ov-cpu-only-124`（2025.0.0，ORT OpenVINO EP 形态的旧档）不同，
行为以检查机实跑为准。
未纳入：两条 GPU 定向真机门（`gpu_selector_compiles_and_infers_on_openvino_gpu`、
`gpu_selector_unreachable_adapter_fails_candidate_and_falls_back`）——需要含 GPU 插件
且真实存在 Intel GPU 的机器（needle 命中 + 设备身份核对），公共检查机无 GPU，
无合成替代，留设备渠道。

### camera-decode.txt（FFmpeg LGPL 解码档）

| 变量 | 指向 |
| --- | --- |
| `AM_RT_FFMPEG_DIR` | LGPL 档运行库目录（win64 为含五个 DLL 的 `bin`；linux64 为解包根下的 `lib`） |
| `AM_SDK_FFMPEG_DIR` | 同上（选型档显式装载，可与 `AM_RT_FFMPEG_DIR` 同目录） |
| `AM_SDK_CODEC_SAMPLES` | 合成样本目录（`generate-camera-samples.py` 产出） |
| `AM_SDK_FILE_SOURCE_SAMPLE` / `AM_SDK_SEEK_SAMPLE` / `AM_SDK_H264_SAMPLE` | 样本目录内的 `multi-h264.mp4` / `seek-sample.mp4` / `blue-1080.h264` |

### camera-encode.txt（FFmpeg GPL 编码档）

| 变量 | 指向 |
| --- | --- |
| `AM_RT_FFMPEG_DIR` | **GPL** 档运行库目录（缺 libx264 时编码入口返回 `sdk.notSupported`，可用判据：`bin` 下 `ffmpeg -encoders` 能找到 libx264） |
| 样本三件 | 同解码档（样本一次生成，两档共用） |

约束：解码档与编码档必须**分进程**运行（同名环境变量指向不同目录，工作流里
是两步各自独立进程）；GPL 构件仅测试、不分发、禁入库。另需 ffmpeg 命令行在
PATH 上（`probe_non_h264_reports_codec_name` 用它现场合成 MJPEG AVI；缺 CLI
时该用例软跳过），工作流把 GPL 档 `bin` 目录加入 PATH。仓内已提交夹具
`crates/am-camera/src/media/testdata/probe_source.mp4` 供假相机回环用例直接
使用，无需装配。

## 本机等价复现

前置：本机 Rust 工具链（工具链版本同 `.github/workflows/ci.yml`）、Python 3.13
（需 `onnx==1.23.2`、`numpy==2.5.4` 供推理侧夹具生成）、Git Bash。运行库与样本
等临时产物放统一临时根（`PM_TMP_ROOT`）或仓内 `.local/` 忽略目录。推理侧夹具
默认生成到 `<仓根>/.local/tests/ci-gates/tier1-<时间戳>`（既有生成器约束），
第二档夹具默认生成到 `<仓根>/.local/tests/ci-gates/tier2-<时间戳>`。

### Windows（Git Bash）

```bash
cd <仓根>
RT=<统一临时根目录>; mkdir -p "$RT"
# 推理侧
python -B scripts/sdk/fetch-ci-runtime-ort.py --target-dir "$RT/ort-cpu" --paths-file "$RT/ort-paths.env"
set -a; source "$RT/ort-paths.env"; set +a
python -B scripts/sdk/ci-gates/prepare-tier1-fixtures.py --ort-dir "$ORT_DIR" --recipe-file "$RT/gate-recipe.env"
set -a; source "$RT/gate-recipe.env"; set +a
python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/vision-tier1.txt --timeout 1800
# 推理侧第二档
python -B scripts/sdk/ci-gates/prepare-tier2-fixtures.py \
  --output "$RT/tier2-fixtures" --ort-dir "$ORT_DIR" --recipe-file "$RT/tier2-recipe.env"
set -a; source "$RT/tier2-recipe.env"; set +a
python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/vision-tier2.txt --timeout 1800
# 推理侧第三档（OpenVINO）
python -B scripts/sdk/fetch-ci-runtime-openvino.py --target-dir "$RT/ov-cpu" --paths-file "$RT/ov-paths.env"
set -a; source "$RT/ov-paths.env"; set +a
python -B scripts/sdk/ci-gates/prepare-tier3-fixtures.py \
  --output "$RT/tier3-fixtures" --ov-dir "$OV_DIR" --ort-dir "$ORT_DIR" --recipe-file "$RT/tier3-recipe.env"
set -a; source "$RT/tier3-recipe.env"; set +a
python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/vision-tier3.txt --timeout 1800
# 相机侧：两档取到同一目录
python -B scripts/sdk/fetch-ci-runtime-ffmpeg.py "$RT/ffmpeg" --flavor lgpl --paths-file "$RT/ffmpeg-lgpl.env"
python -B scripts/sdk/fetch-ci-runtime-ffmpeg.py "$RT/ffmpeg" --flavor gpl --paths-file "$RT/ffmpeg-gpl.env"
set -a; source "$RT/ffmpeg-gpl.env"; set +a
python -B scripts/sdk/ci-gates/generate-camera-samples.py --output "$RT/samples" --ffmpeg "$FFMPEG_BIN/ffmpeg.exe" --recipe-file "$RT/camera-recipe.env"
set -a; source "$RT/camera-recipe.env"; set +a
# 解码档用 LGPL 档目录
set -a; source "$RT/ffmpeg-lgpl.env"; set +a
PATH="$FFMPEG_BIN:$PATH" AM_RT_FFMPEG_DIR="$FFMPEG_RT_DIR" AM_SDK_FFMPEG_DIR="$FFMPEG_RT_DIR" \
  python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/camera-decode.txt --timeout 1800
# 编码档另起进程，环境变量改指 GPL 档目录
set -a; source "$RT/ffmpeg-gpl.env"; set +a
PATH="$FFMPEG_BIN:$PATH" AM_RT_FFMPEG_DIR="$FFMPEG_RT_DIR" AM_SDK_FFMPEG_DIR="$FFMPEG_RT_DIR" \
  python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/camera-encode.txt --timeout 1800
```

注意：两档取到同一目录后各自 env 文件记录本档的 `FFMPEG_RT_DIR`/`FFMPEG_BIN`；
样本用 GPL 档 CLI 生成（编码需要 libx264/libx265），解码档与编码档各自 source
对应档位的 env 文件并分进程运行。

### Linux（x86_64）

```bash
cd <仓根>
RT=<统一临时根目录>; mkdir -p "$RT"
# 推理侧（同 Windows 组，但 run-ci-gates 加 --platform linux）
python -B scripts/sdk/fetch-ci-runtime-ort.py --target-dir "$RT/ort-cpu" --paths-file "$RT/ort-paths.env"
set -a; source "$RT/ort-paths.env"; set +a
python -B scripts/sdk/ci-gates/prepare-tier1-fixtures.py --ort-dir "$ORT_DIR" --recipe-file "$RT/gate-recipe.env"
set -a; source "$RT/gate-recipe.env"; set +a
python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/vision-tier1.txt --platform linux --timeout 1800
# 推理侧第二档
python -B scripts/sdk/ci-gates/prepare-tier2-fixtures.py \
  --output "$RT/tier2-fixtures" --ort-dir "$ORT_DIR" --recipe-file "$RT/tier2-recipe.env"
set -a; source "$RT/tier2-recipe.env"; set +a
python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/vision-tier2.txt --platform linux --timeout 1800
# 相机侧
python -B scripts/sdk/fetch-ci-runtime-ffmpeg.py "$RT/ffmpeg" --flavor lgpl --paths-file "$RT/ffmpeg-lgpl.env"
python -B scripts/sdk/fetch-ci-runtime-ffmpeg.py "$RT/ffmpeg" --flavor gpl --paths-file "$RT/ffmpeg-gpl.env"
set -a; source "$RT/ffmpeg-gpl.env"; set +a
python -B scripts/sdk/ci-gates/generate-camera-samples.py --output "$RT/samples" --ffmpeg "$FFMPEG_BIN/ffmpeg" --recipe-file "$RT/camera-recipe.env"
set -a; source "$RT/camera-recipe.env"; set +a
# 解码档用 LGPL 档目录
set -a; source "$RT/ffmpeg-lgpl.env"; set +a
PATH="$FFMPEG_BIN:$PATH" AM_RT_FFMPEG_DIR="$FFMPEG_RT_DIR" AM_SDK_FFMPEG_DIR="$FFMPEG_RT_DIR" \
  python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/camera-decode.txt --platform linux --timeout 1800
# 编码档另起进程，环境变量改指 GPL 档目录
set -a; source "$RT/ffmpeg-gpl.env"; set +a
PATH="$FFMPEG_BIN:$PATH" AM_RT_FFMPEG_DIR="$FFMPEG_RT_DIR" AM_SDK_FFMPEG_DIR="$FFMPEG_RT_DIR" \
  python -B scripts/sdk/run-ci-gates.py scripts/sdk/ci-gates/camera-encode.txt --platform linux --timeout 1800
```

说明：`--platform` 按清单段的 `# platform:` 标记过滤（现有三份清单全部用例无
平台限定，过滤为空操作；后批清单可用 `# platform: windows` 标记把段限定到指定
平台）。不传 `--platform` 时全量段照跑，清单格式向后兼容。运行脚本另有
`--dry-run`（只解析清单打印将执行命令，不调用 cargo）。清单用例名不含库名
前缀（lib 单元测试 `--list` 实测），按精确名 `--ignored --exact` 运行。

## python-tier1.txt（第二批，DLL 级 Python 集成脚本）

| --set 占位符（配方文件全部给出） | 指向 |
| --- | --- |
| `dll_dir` | 双动态库目录（目录名必须是构建 profile 名 `release`：`test-version-info` 断言 `notes.profile==DLL_DIR.name`） |
| `mjpeg_dll` / `mjpeg_lib` | camera 库与 FFmpeg LGPL 五个运行库同目录的装载目录；`mjpeg_lib` 是 `check-mjpeg-reconnect.py` 按文件路径装载的库（Windows `am_camera.dll` / Linux `libam_camera.so`），目录即 `mjpeg_dll` |
| `ort_dir` | ONNX Runtime CPU 目录 |
| `ffmpeg_lgpl` / `ffmpeg_gpl` | FFmpeg 两档运行库目录（解码/编码） |
| `ffmpeg_bin` | GPL 档 ffmpeg/ffprobe CLI 目录（配方含 `PATH+=` 行，供现场参考解码） |
| `tensor_dir` / `batch_dir` / `batch_image_dir` | 合成模型目录（`prepare-tier1-fixtures.py` 与 `generate-tensor-samples.py`/`generate-batch-samples.py` 产物） |
| `codec_samples` | 合成相机样本目录（`generate-camera-samples.py` 产物＋清单附加样本 frame*.h264/h265、multi-h265.mp4） |
| `mediamtx_bin` | MediaMTX 服务可执行文件（`fetch-ci-runtime-mediamtx.py` 取件，回环流媒体段用） |
| `work` / `evidence` | 本轮输出根（仓内 `.local/tests` 与 `.local/evidence` 之下，逐轮新建） |

批量轴模型（dynamic/fixed4/unproved 等）统一取 `batch_dir`
（`generate-batch-samples.py`，带 `am.sdk.batch_axis` 声明）；`tensor_dir` 只出
普通张量模型（image/matmul/numeric 等）。两者产物文件名部分重叠、语义不同，
不可互换。

### 本机等价复现（Windows，Git Bash）

```bash
cd <仓根>
RT=<统一临时根目录>; mkdir -p "$RT"
python -B scripts/sdk/fetch-ci-runtime-ort.py --target-dir "$RT/ort-cpu" --paths-file "$RT/ort-paths.env"
python -B scripts/sdk/fetch-ci-runtime-ffmpeg.py "$RT/ffmpeg" --flavor lgpl --paths-file "$RT/ffmpeg-lgpl.env"
python -B scripts/sdk/fetch-ci-runtime-ffmpeg.py "$RT/ffmpeg" --flavor gpl --paths-file "$RT/ffmpeg-gpl.env"
python -B scripts/sdk/fetch-ci-runtime-mediamtx.py "$RT/mediamtx" --paths-file "$RT/mediamtx-paths.env"
source "$RT/ort-paths.env"; source "$RT/ffmpeg-gpl.env"; source "$RT/mediamtx-paths.env"   # 取 ORT_DIR、GPL 档目录与 MEDIAMTX_BIN
python -B scripts/sdk/ci-gates/prepare-python-fixtures.py \
  --ort-dir "$ORT_DIR" --ffmpeg-lgpl-dir "$(grep -oP '(?<=FFMPEG_RT_DIR=).*' "$RT/ffmpeg-lgpl.env" | head -1)" \
  --ffmpeg-gpl-dir "$FFMPEG_RT_DIR" --ffmpeg-bin "$FFMPEG_BIN" \
  --dll-dir <发布版双DLL目录> --mediamtx "$MEDIAMTX_BIN" --recipe-file "$RT/gates-recipe.env"
python -B scripts/sdk/run-python-gates.py scripts/sdk/ci-gates/python-tier1.txt \
  --set-file "$RT/gates-recipe.env" --platform windows --log-dir "$RT/logs"
```

说明：

- 运行器把子进程继承的 `AM_SDK_*`/`AM_RT_*`/`FB_*` 全部剥除，只保留配方文件
  显式给出的值与 `PATH+=` 目录；宿主残留环境变量不影响结果。
- 每条独立 `python -B` 子进程、cwd 为仓根、真实退出码直取；对账口径与
  `run-ci-gates.py` 相同：实跑数＝清单条数、零失败才退出 0。
- 段元数据 `# platform:` 支持 `windows`/`linux` 逗号列表与 `pending`（待定段，
  两平台过滤都不选中）；`# timeout:` 覆盖该段单条超时（默认 600 秒）。
- `test-version-info` 断言 DLL 内嵌构建提交＝检出 HEAD——检查工作流内按当前
  检出构建 DLL 时自洽；本地复跑须在与 DLL 同一提交的干净检出上执行。
- `test-module-lifecycle` 子进程硬上界 180 秒（脚本内定），清单显式降轮数
  （`--reload-cycles 30 --warmup-cycles 6`）保真卸载/重载断言完整跑完。
- C# 编译器取默认 .NET Framework csc 路径；`test-native-diagnostics` 的 MSVC
  fixture 由脚本经 vswhere 自找 cl.exe。

## 集成检查工作流里的接法（第二批）

`.github/workflows/ci-integration.yml` 末尾各有三步（Windows 与 Linux 对称，
步骤级条件 `if: runner.os == …`；Linux 作业跑 Linux 段 58 条，仅 Windows 段
（语言工具链、Windows 专属初始化语义与恢复门）不跑）：
1. **Build release DLLs / libraries for Python gates**：先 `cargo fetch
   --locked`，再 `build-local-release.py --platform windows|linux-x64 --record
   $GITHUB_WORKSPACE/.local/evidence/ci-gates/release-record.json`（Linux 另带
   `--target-libc /lib/x86_64-linux-gnu/libc.so.6`；干净检出现场按发布口径构建
   双动态库，锁定依赖、共享帧特性；构建记录与日志落仓内忽略的
   `.local/evidence`，脚本要求绝对路径与干净检出）。日志落文件后原样打印，
   以真实退出码退出。
2. **Prepare Python gate fixtures**：动态库目录取与构建脚本同一口径
   （`build_record_platforms.output_subdir`：Windows＝CARGO_TARGET_DIR 下的
   `release/`，Linux＝`x86_64-unknown-linux-gnu/release/`），并逐件核对构建
   记录里的库确实在该目录；运行库目录从相机侧两份路径文件
   （`ffmpeg-lgpl.env`/`ffmpeg-gpl.env` 的 `FFMPEG_RT_DIR`、`FFMPEG_BIN`）、
   第一批导出的 `ORT_DIR` 与 `mediamtx-paths.env` 的 `MEDIAMTX_BIN`（回环流
   媒体段服务可执行文件）取，不手拼；随后 `prepare-python-fixtures.py` 出
   夹具与配方文件（按当前平台拼库文件名）。
3. **Run Python gate manifest**：`run-python-gates.py … --set-file …
   --platform windows|linux --log-dir $RUNNER_TEMP/py-gates`，对账表原样进
   日志，失败打印后以真实退出码退出。Linux 运行步骤把两档 FFmpeg 与 ORT
   目录并入 `LD_LIBRARY_PATH` 后再起运行器（子进程 `.so` 传递依赖靠它解析），
   只作用于该步骤，不并入 `GITHUB_ENV`。

重跑注意：每次重跑清单前必须重新执行 `prepare-python-fixtures.py` 生成新的
输出目录（新夹具根与配方）——沿用同一份配方重跑会约 11 条红：写证据与工作
目录的脚本要求输出目录尚不存在，在已有输出上撞位（如 inference-recovery-
ownership、notification-storage、capture-cache、capture-storage、decoder-
metadata、decoder-retained、media-workers、encoder、archive 等）。检查机每次
是全新环境，不受影响；本机复现时逐轮新建即可。

### 本机等价复现（含检查内出 DLL，Windows，Git Bash）

```bash
cd <仓根>
# 要求干净提交检出（构建脚本拒绝脏树）；运行库取法同上节
cargo fetch --locked
python -B scripts/sdk/build-local-release.py --platform windows \
  --record <仓根绝对路径>/.local/evidence/ci-gates/release-record.json
# DLL 目录＝<仓根>/.local/build/current/release（与构建脚本 output_subdir 同口径）
python -B scripts/sdk/ci-gates/prepare-python-fixtures.py \
  --ort-dir "$ORT_DIR" --ffmpeg-lgpl-dir <LGPL 运行库目录> \
  --ffmpeg-gpl-dir <GPL 运行库目录> --ffmpeg-bin <GPL bin> \
  --dll-dir <仓根>/.local/build/current/release --recipe-file "$RT/py-gate-recipe.env"
python -B scripts/sdk/run-python-gates.py scripts/sdk/ci-gates/python-tier1.txt \
  --set-file "$RT/py-gate-recipe.env" --platform windows --log-dir "$RT/logs"
```

注意：`build-local-release.py` 的记录文件要求绝对路径且检出全程干净（含未跟
踪文件），本机复现时先把手头未提交文件移出或备份再构建、构建后还原。

### 本机等价复现（Linux，x86_64 容器）

Windows 主机上可在一台 Linux x64 容器里复现 Linux 作业：另建一棵干净分离
检出（`git worktree add --detach <路径> <提交>`；构建脚本拒绝脏检出，改动中
的工作树不能直接构建），容器里 `bash` 执行：

```bash
export PATH="/usr/local/cargo/bin:$PATH" CARGO_BUILD_JOBS=4
cd <挂载为 /src 的干净检出>
cargo fetch --locked --target x86_64-unknown-linux-gnu
python3 -B scripts/sdk/build-local-release.py --platform linux-x64 \
  --target-libc /lib/x86_64-linux-gnu/libc.so.6 \
  --record <仓根绝对路径>/.local/evidence/ci-gates/release-record.json
# 动态库目录＝<仓根>/.local/build/current/x86_64-unknown-linux-gnu/release
# 运行库取件、夹具生成与清单运行与「本机等价复现（Windows，Git Bash）」同构，
# 把命令换成 python3、--platform linux，并先把两档 FFmpeg 与 ORT 目录并入
# LD_LIBRARY_PATH。
```

容器注意（镜像 Python 为 3.11 时）：`Path.is_junction`（3.12+）等仅新解释器
具备的接口会让个别纯语言侧脚本在容器里红，检查机 3.13 不受影响；tarfile 的
`filter=` 参数（3.12+）同理影响 `fetch-ci-runtime-ffmpeg.py` 解包步，容器里
可等价手工下载解包替代，CI 无此问题。

## 哪些用例不在这批里

- 推理侧第一档只收「装配即跑」的 10 条，第二档只收「需先补合成模型生成步」
  的 10 条（清单与范围真相源见各自清单头注；逐用例归类盘点为内部工作记录，
  不入仓）。
  需要真实模型的用例、DML/CUDA 设备线、写死 Windows 路径的 world 池用例
  （`pool_e2e_tests.rs` 的 `WORLD`/`BATCHD` 常量组）均不在两档之内，按 change
  的批次规划另批处理。
- **第二档移出 1 条（2026-12-26，留本地（核数不足））**：
  `swap_tests.rs` 的 `swap_slot_addressing_and_release_paths`。检查机首跑
  Windows 与 Ubuntu 两侧一致，第三次换模确定性返回 8（`sdk.resourceExhausted`，
  非超时；本机复跑通过）。定性：`amv_model_swap` 经 `load_for_swap` 走装载准入
  `scheduler::reserve_model`，拒绝条件为 `extra + parallel > total`——默认预算
  `total` = 机器逻辑核数（GitHub runner 为 4），`parallel` = 请求的推理线程数
  （本用例 `intra_threads=2`），`extra` 含在持模型与新模型各自的
  `intra_threads-1`（许可随模型生命周期持有，close 才释放）；本用例非 DETACH
  连续换模，失败断言在 `swap_tests.rs:274`，对应第 273 行那次换模，即第 3 次
  装载（第二次换模）时在持两个旧模型、加新模型自身，`extra=3`、`parallel=2`、
  `total=4`，`3+2=5 > 4` 在会话创建之前即被 `scheduler.rs:110` 的
  `reserve_model` 准入拒绝，与模型快慢无关（合成 pose 替身仅
  796 字节；错误码非 TRY_AGAIN，不涉关闭屏障等待）。原因：检查机只有 4 个
  逻辑核，默认线程预算按核数计，用例非 DETACH 连续换模同时持有多个模型；
  与模型是否真实无关，合成替身可用。归「留本地（核数不足）」：需要更多逻辑核，
  或由用例显式设定线程预算——是否调整属用例设计决策，待另行立项核实，本批
  不动用例、不调超时。
- 相机侧未纳入 23 条（详见盘点清单第四节）：
  - **d 类 11 条（留设备）**：硬性断言真实硬件——Intel 核显定向（vendor
    0x8086/Arc）、D3D11VA/NVIDIA GPU 纹理路、真实硬解故障注入与 HEVC Rext
    硬解错误触发；其中 2 条另带长稳/压力性质（V8.5 浸泡、Q1 并发竞态诊断）。
  - **f 类 8 条（留手工/计时渠道）**：3 条 F05 黑洞门（`mux_blackhole_tests`，
    真实阻塞 ≥12s、单段截止、停止信号的预算-截止语义断言，属议题明文排除的
    计时门范畴）；3 条真实时钟采样节拍断言（`live_sampling_tests`，min
    gap≥1/fps 严格间隔，检查机抖动会假红）；1 条 JPEG 解码计时诊断
    （`jpeg_bench`，零断言纯计时）；1 条等待粒度量化（`timing_tests`）。
  - **g 类 4 条**：1 条独立裁判驻留入口（`standalone_fake_camera_for_external_probe`，
    设计即供外部命令行直连 120 秒，无自动断言）；1 条外部回环 RTSP 读包预算
    用例（技术上可迁但需先实测假相机承载 25 包读预算场景，暂留附加装配批次）；
    2 条回环 RTMP 门（需检查机装 MediaMTX 与系统 ffprobe/ffmpeg CLI 并落端口
    11935 串行口径，属 RTMP 门批次调度，是否并入自动检查待派工方定）。

## 平台限定核查结论

- 推理侧第二档 9 条（2026-12-26）：全部无 `#[cfg(windows)]`、无平台相关依赖
  （idle_stop 组的 `#[cfg(windows)]` 只落在空窗计时门，不在本档两门上）；
  `swap_failure_keeps_serving_model` 的 `E:\nonexistent\missing.onnx` 在 Linux
  上同为不存在路径，断言语义不变。运行库文件名差异由装载代码按平台解析
  （`crates/vision/src/sdk/runtime.rs` 的 `library_name`），环境变量值由
  `prepare-tier2-fixtures.py` 按当前平台生成，清单无需平台分段。
- 推理侧 10 条（2026-12-25）：全部无 `#[cfg(windows)]`、无写死 `.dll`/反斜杠
  路径、无 Win32 依赖，可在 Linux 作业运行；运行库文件名差异由装载代码按平台
  解析（Windows `onnxruntime.dll` / Linux `libonnxruntime.so`，见
  `crates/vision/src/sdk/runtime.rs` 的 `library_name`），环境变量值由脚本按
  当前平台生成，清单无需平台分段。
- 相机侧 49 条（2026-12-25）：同样全部平台中性（核查依据见集成报告），清单
  无需平台分段；运行库目录形态差异（win64 `bin` / linux64 `lib`）由装载代码
  按平台解析（`crates/am-camera/src/media/ffmpeg_lib.rs`），环境变量值由取件
  脚本按当前平台输出。
- python-tier1 集成段 44 条（并入主干后口径，2026-12-26）：容器实测跑的是改版
  前 42 条内容（41 条通过＋1 条容器 Python 3.11 缺 `Path.is_junction` 的环境
  差异）；并入主干后的 44 条以检查机首次实跑为准（43 条通过＋通知统计脚本缺
  运行库参数一条，已修）。3 条为 Windows 专属语义移回仅 Windows——
  `test-inference-hardware`/`test-inference-recovery-ownership`/`test-version-info`
  依赖 `host_platform.SHARED_FRAMES_IMPLEMENTED`（恒 Windows-x64）派生的初始化
  旗标懒装载分支、kernel32 worker 探测与 shared-frames 断言，Linux 构建按
  shared-frames 特性上报 enabled 与脚本期望相驳，不改被测脚本。清单其余段
  按平台标记分段；`check-mjpeg-reconnect` 的装载库名经配方 `mjpeg_lib` 按
  平台给出（Windows `am_camera.dll` / Linux `libam_camera.so`）。
- camera-loopback 回环流媒体段 5 条（2026-12-26 加入，Windows+Linux 同跑）：
  五条脚本无平台分叉（ctypes＋随机回环端口＋自起自清 MediaMTX，运行库与样本
  路径经参数传入；camera-transport 另需 PATH 上 GPL 档 ffmpeg/ffprobe
  命令行推流与探测，`--require-hardware` 不入清单），段 `# timeout: 300`；
- stream-loopback 推流回环段 2 条（2026-12-26 加入，Windows+Linux 同跑）：
  正向 GPL 编码档 SDK 自编码推流（RTMP 推→RTSP 收回环，含断线重启服务端
  一臂），负臂 LGPL 解码档 `--expect-unsupported` 期望不支持、无需服务端，
  段 `# timeout: 300`；并入后 Windows 全量 57 条、Linux 八个集成段 51 条
  （该批当时口径；2026-12-27 真实权重三段并入后为 63/57，见清单头注）
  （两平台干跑实读），以检查机首次实跑为准。
- camera-recovery 恢复门段 1 条（2026-12-26 加入，仅 Windows）：脚本经 WinDLL
  枚举 worker 仅 Windows 可跑，段 `# platform: windows`、`# timeout: 300`；
  参数自默认 20/100/5 下调为 `--fault-rounds 4 --cycles 4 --warmup 2` 定向
  回归口径——断流与认证各 2 轮、生命周期 4 计量轮＋2 预热轮，本机单次约
  50 秒；脚本内重连退避窗断言（下界 −15ms）不随参数缩减，共享检查机负载
  抖动下有偶发红的风险，以重跑为准。reader-reservations 条目会调
  `cargo test --all-features`（脚本内子进程 90 秒上限），工作流在 Python 门
  前加同目标/特性/档位的 `--no-run` 预编译步保暖。
- Linux ARM64 条目（ubuntu-24.04-arm，2026-12-26 起）：矩阵第三台检查机。
  跑：五份 Rust 门清单全量（72 条，清单无平台标记、全平台选中）、ORT/OpenVINO
  取件（两脚本均有 linux-arm64 制品与 aarch64 识别）、FFmpeg 取件（取件脚本
  已补 linux-arm64 两档）、tier1/2/3 与相机夹具生成。不跑：Python 门 Linux
  四步（构建、预编译、夹具、运行）与 MediaMTX 取件（构建步骤硬编码 linux-x64，
  MediaMTX 取件脚本暂只有 win64/linux64 制品；均按架构限定跳过，Python 门上
  ARM64 为紧随的第二小步）。五清单 4 核线程预算判定沿用既有处置（swap 已
  移出），ARM64 单核性能差异致超时余量变化以首跑实测为准。原生构建的 ARM64
  库 GLIBC 基线高于发版承诺，只作检查内载体、不作发布件。

## 发版补充检查工作流（release-supplement-gates.yml）

`.github/workflows/release-supplement-gates.yml` 把发布清单中原要求发版前在
开发机完成的检查搬到 Windows 托管检查机（windows-latest）上执行，与
`ci-integration.yml` 共用本目录的夹具装配链（`prepare-tier1-fixtures.py`、
`prepare-tier2-fixtures.py`）与钉值取件脚本（FFmpeg LGPL 解码档、ONNX Runtime
CPU）。逐项表在作业摘要，日志随工件
`release-supplement-gates-windows-x64` 上传。

| 触发 | 说明 |
| --- | --- |
| `workflow_dispatch` | 候选运行（release-candidate.yml）全绿后手动触发，输入候选运行号 `candidate_run` 与受验提交 `ref`（40 位） |
| `pull_request`（仅本工作流文件变更） | 请求上演练，取工作流内登记的演练缺省值 |

包含的检查项（全部为绿、或如实登记为「环境无法证明」，才算发版门通过）：

- `s1-baseline-cadence`／`s2-baseline-lanes`：节拍精度与多路线性度基线脚本对
  候选发布 DLL（`--baseline recorded.json`；判据为相对量，托管检查机同口径）；
- `s3-scenario-budget-4k`：4K 帧预算边界与超限干净拒绝；
- `s4-build`：测试二进制的编译预热（`cargo test --lib --no-run`，冷编译不计入各测试组时限）；
- `s4g1a`：逐轮空窗＋阳性对照门（被忽略 Rust 测试，钉值 ORT CPU、独立进程、
  `--test-threads=1`；模型用仓内提交的真实姿态模型，小输出 RAW）。在托管检查机
  上可能判「环境无法证明」——默认会话的空窗 CPU 在该共享环境低于阳性对照下限；
  此结果不计通过、不判红，逐项表与作业摘要如实列出（含逐轮读数）；默认会话
  明显自旋环境下的完整证明留设备或开发渠道（议题 #129 的验证记录）；
- `s4g1b`：回退到 CPU 的空窗停转门（独立进程，必须为绿）——「启用停转后
  空窗 CPU 低于预算」由该项验证；
- `s4g2`：五类冻结模型样本与驱动盘点（仓内提交的真实权重）；
- `s4g3`：三件 Release 配对基准（同机两臂自比，无绝对毫秒断言）。

未纳入：需要 NVIDIA／Intel 真件或 Jetson 设备的被忽略用例（留设备渠道）、
夹具不在仓内无法现场生成的用例、测试源写死开发机路径的用例、依赖核数预算
的用例——去处与登记口径见 docs/RELEASE_CHECKLIST.md「发版补充检查」节。

## 计时门参考记录：CI 与开发机两套并存，不混用

发版候选在托管运行器上量计时类门（解码性能基线等）时，对照 **CI 自建参考记录**
（`ci-recorded*.json` 系，记录环境＝同规格托管运行器）；开发机与设备上量时对照
**现有 `recorded*.json` 系**（记录环境＝开发机或设备）。两套记录并存、按测量环境
取用、互不替代：`recorded*.json` 的原字节不动。

CI 运行器上的绝对毫秒数只是参考值——它反映共享虚拟机的性能，不代表开发机或
客户机的性能；参考记录的用途是**抓回退**（超容差判红），不是复现某个环境的
绝对读数。CI 记录文件缺席时，计时门按「尚未播种」处理（脚本以独立退出码报告
未记录，不判漂移）；播种由 CI 实测数据直接写成完整记录。首次播种已于
2026-12-28 完成（`ci-recorded*.json`，见
`docs/verification/ci-timing-reference-records-20261228.md`）；此后记录文件缺席＝
记录异常，需排查。

CI 参考记录路径上，65 门用配对判定（`--paired`，门清单经 `CI_BASELINE_JSON`
联动启用）：同机同跑 SDK 臂与对照臂、比较两臂 p50 比值（容差 25%），两臂同比例
偏慢记 `env-slower` 不判红，SDK 相对变慢仍判红；判红即发版门红的口径不变。

## 发布件归属口径

日常检查工作流（含本目录各清单）在检查机上构建的库**不作发布件**；候选发版
工作流打包产出的件**才是发布件**，门与回验对的都是那份打包件。

决策口径（产品负责人 2026-12-27 定）：能上托管运行器的测试全部迁上去；计时门
用 CI 自建参考记录做漂移比较；真硬件门留在设备上按需跑。
