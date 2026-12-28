# 发版功能门清单（单源）：37 清单项＝31 基础门＋3 编码正向门（设 ENC）＋3 不支持模式门（NOENC=1），
# 另有 24a 真硬解段仅设备渠道（设 DEVICE_ONLY=1）。由各平台驱动脚本 source，调用方必须先定义：
# run <名称> <超时秒> <命令…>、PY（Python 解释器命令）、REL（两个动态库所在目录，发布件实物）、
# FF（FFmpeg 解码档运行库目录）、ORT（ONNX Runtime 目录）、H2（码流样本）、FR（帧样本）、
# RTP（RTSP 输入样本）、MET（真实姿态模型）、TEN（合成张量）、MTX（MediaMTX 可执行文件）、
# W（工作目录，须在检出的 .local/tests 下且不存在）、EVB（证据目录，须在 .local/evidence 下且不存在）。
# 可选 ENC（编码档 FFmpeg 运行库目录）、NOENC=1（对解码档跑三个入口的不支持模式）、
# DEVICE_ONLY=1（真硬解段，仅设备渠道），见清单相应区块。
# 输出目录约定：带 --output 的脚本要求落在 .local/evidence，带 --work/--work-dir 的落在 .local/tests。
#
# 类别口径：功能＝纯软件、结果确定；计时＝结论取决于耗时/比率阈值，须安静环境；硬件＝需真实硬解。
# 运行库与夹具来源缩写见同目录 README.md「运行库与夹具来源」一节。

# 20 FFI 生命周期（创建/使用/销毁次序）。功能；只依赖 REL。
run 20-ffi-lifecycle 600 $PY scripts/sdk/test-ffi-lifecycle.py --dll-dir "$REL"
# 21 Python 绑定 require 式全符号装载＋ABI 版本一致。功能；只依赖 REL。
run 21-binding-load 600 $PY scripts/sdk/scenarios/scenario_binding_load.py --dll-dir "$REL" --output "$EVB/binding-load.json"
# 可选 REFD：解码参考目录（ffprobe JSON 与 RGBA 参考，由与运行库同一主版本的 FFmpeg 命令行预生成）；
# 设了就不再依赖 PATH 里的命令行版本。目前只在开发机忽略目录存量（decoder-reference），CI 需补生成步。
run 22-decoder 600 $PY scripts/sdk/test-decoder.py --dll-dir "$REL" --runtime-dir "$FF" --samples-dir "$H2" ${REFD:+--reference-dir "$REFD"}
# 23 硬解能力探测报告契约（schema＋上一主版本拒绝）。功能；FF＋FR。
run 23-hardware-report 600 $PY scripts/sdk/test-hardware-report.py --dll-dir "$REL" --runtime-dir "$FF" --samples-dir "$FR"
# 24a CI 段：优先硬解策略的自动选择与不兼容码流回退。硬件门的两段化见 README；本段命令与原单源逐字相同。
# 在无硬解实现平台（host_platform.py:16 旗标＝仅 Windows x64 有实现），脚本内置弱断言生效：
# 优先硬解一开始就按软件解码执行，并断言回退原因如实上报（报告含 UnsupportedPlatform）＋CPU 出帧成功
# （scripts/sdk/test-decoder-hardware.py:40,61-67）——即「无硬解时回退 CPU 路径」。
# 发版证据：v0.13.1 Linux x64 容器（无硬解）EXIT=0，actual_backend=ffmpeg-cpu（release131/linux-x64/gates/24a 日志）。
# Windows x64 托管机不跑本门：该平台脚本恒按真硬解断言（hw_accelerated==1，scripts/sdk/test-decoder-hardware.py:83），
# 无 GPU 检查机会红；其 CI 臂为 24b（--software，同 python-tier1.txt 的解码硬软件臂）。真硬解断言走下方仅设备段。
run 24a-decoder-hardware-prefer 600 $PY scripts/sdk/test-decoder-hardware.py --dll-dir "$REL" --runtime-dir "$FF" --samples-dir "$FR"
# 24b 强制软解路径与回退。功能；FF＋FR。FR 帧样本目前只在开发机存量（r1-baseline-inputs），CI 需补生成器。
run 24b-decoder-hardware-software 600 $PY scripts/sdk/test-decoder-hardware.py --dll-dir "$REL" --runtime-dir "$FF" --samples-dir "$FR" --software
# 25 抓图主路径（Digest 替身→帧）。功能；只依赖 REL。
run 25-camera-capture 600 $PY scripts/sdk/test-camera-capture.py --dll-dir "$REL"
# 26 源探测。功能；FF。
run 26-camera-probe 600 $PY scripts/sdk/test-camera-probe.py --dll-dir "$REL" --runtime-dir "$FF"
# 27 像素语义（格式/尺寸）。功能；FF＋H2（码流样本，开发机存量 h2-codec；仓内 generate-codec-samples.py
# 覆盖同类合成码流样本但与发版样本集细节有差，CI 需补齐）。
run 27-camera-pixels 600 $PY scripts/sdk/test-camera-pixels.py --dll-dir "$REL" --runtime-dir "$FF" --samples-dir "$H2"
# 28 RTSP 传输（MediaMTX 回环，软解策略）。功能；FF＋MTX＋回环端口（MTX 取件脚本 fetch-ci-runtime-mediamtx.py，
# arm64 制品待补）。
run 28-camera-transport 900 $PY scripts/sdk/test-camera-transport.py --dll-dir "$REL" --runtime-dir "$FF" --mediamtx "$MTX" --decode-policy software --work-dir "$W/transport"
# 29 运行时重配（源参数切换）。功能；FF＋RTP＋MTX（RTP 输入样本为开发机存量 h2-rtsp-reconfigure，CI 需补生成器）。
run 29-rtsp-reconfigure 900 $PY scripts/sdk/test-rtsp-reconfigure.py --dll-dir "$REL" --runtime "$FF" --inputs "$RTP" --mediamtx "$MTX" --work "$W/rtsp-reconfigure" --output "$EVB/rtsp-reconfigure.json"
# 34 抓图像素进入异步推理。功能但依赖真实 YOLO 姿态模型（MET＝met2-s3，模型不落仓，
# 目前只在开发机存量，CI 供给待解决——合成替身不适用本门）。
run 34-camera-inference 600 $PY scripts/sdk/test-camera-inference.py --dll-dir "$REL" --runtime-dir "$ORT" --model-dir "$MET"
# 35 批量提交元数据。功能；ORT＋TEN（合成张量，仓内生成器 generate-tensor-samples.py／
# generate-batch-samples.py 可产同类模型；发版存量为开发机 batch2-inputs/tensors）。36/37/38/45/46/50 同 TEN。
run 35-batch-metadata 600 $PY scripts/sdk/test-batch-metadata.py --dll-dir "$REL" --runtime-dir "$ORT" --sample-dir "$TEN"
# 36 通知统计。功能；ORT＋TEN。
run 36-notify-stats 600 $PY scripts/sdk/test-notify-stats.py --dll-dir "$REL" --runtime-dir "$ORT" --sample-dir "$TEN"
# 37 后端选择契约。功能；ORT＋TEN。
run 37-backends 600 $PY scripts/sdk/test-backends.py --dll-dir "$REL" --runtime-dir "$ORT" --sample-dir "$TEN" --output "$EVB/backends.json"
# 38 RAW 批量（仅合成输入）。功能；ORT＋TEN。
run 38-batch-raw 600 $PY scripts/sdk/test-batch.py --dll-dir "$REL" --runtime-dir "$ORT" --sample-dir "$TEN" --raw-only
# 40 抓图存取。功能；只依赖 REL。
run 40-capture-storage 600 $PY scripts/sdk/test-capture-storage.py --dll-dir "$REL" --output "$EVB/capture-storage.json"
# 42 解码元数据。功能；FF＋H2/one.h264。
run 42-decoder-metadata 600 $PY scripts/sdk/test-decoder-metadata.py --dll-dir "$REL" --runtime-dir "$FF" --sample "$H2/one.h264" --output "$EVB/decoder-metadata.json"
# 44 媒体工作线程。功能；只依赖 REL。
run 44-media-workers 600 $PY scripts/sdk/test-media-workers.py --dll-dir "$REL" --output "$EVB/media-workers.json"
# 45 所有权像素拷贝。功能；ORT＋TEN/image.onnx。
run 45-owned-pixels 600 $PY scripts/sdk/test-owned-pixels.py --output "$EVB/owned-pixels" --dll-dir "$REL" --runtime-dir "$ORT" --model "$TEN/image.onnx"
# 46 通知缓冲。功能；ORT＋TEN/image.onnx。
run 46-notification-buffers 600 $PY scripts/sdk/test-notification-buffers.py --output "$W/notification-buffers" --dll-dir "$REL" --runtime-dir "$ORT" --model "$TEN/image.onnx"
# 47 断流/坏流故障矩阵（回环）。功能；FF＋RTP＋MTX。
run 47-rtsp-fault-matrix 900 $PY scripts/sdk/test-rtsp-fault-matrix.py --dll-dir "$REL" --runtime "$FF" --inputs "$RTP" --mediamtx "$MTX" --work "$W/rtsp-fault-matrix" --output "$EVB/rtsp-fault-matrix.json"
# 49 原生装载诊断。功能；FF。
run 49-native-diagnostics 600 $PY scripts/sdk/test-native-diagnostics.py --dll-dir "$REL" --runtime-dir "$FF"
# 50 模块卸载/重载。功能；ORT＋TEN＋FF＋H2。已知偶发门（议题 #164），偶发先排障定性，不放宽断言。
run 50-module-lifecycle 600 $PY scripts/sdk/test-module-lifecycle.py --dll-dir "$REL" --runtime-dir "$ORT" --sample-dir "$TEN" --ffmpeg-dir "$FF" --codec-sample-dir "$H2"
# 51 队列统计。功能；FF＋H2/one.h264。
run 51-camera-queue-stats 600 $PY scripts/sdk/test-camera-queue-stats.py --dll-dir "$REL" --runtime-dir "$FF" --sample "$H2/one.h264"
# 53 探测预算（回环）。功能；FF＋MTX。
run 53-probe-budget 900 $PY scripts/sdk/test-probe-budget.py --dll-dir "$REL" --runtime-dir "$FF" --mediamtx "$MTX" --work-dir "$W/probe-budget"
# 54 共享帧特性。功能；只依赖 REL。
run 54-shared-frames 600 $PY scripts/sdk/test-shared-frames.py --dll-dir "$REL"
# 62 连续抓图节拍≈目标（GET≥0.8x、帧≥0.7x 比率双判据）。计时门：须安静环境，共享运行器以 CI 侧
# 参考记录比较（另行播种），本清单命令与原单源逐字一致。
run 62-scenario-cadence 900 $PY scripts/sdk/scenarios/scenario_cadence.py --dll-dir "$REL" --runtime-dir "$FF" --output "$EVB/scenario-cadence.json"
# 63 坏源状态可观测与恢复（RECONNECT_WAIT/fault→LIVE）。功能；FF。
run 63-scenario-fault 900 $PY scripts/sdk/scenarios/scenario_fault_observability.py --dll-dir "$REL" --runtime-dir "$FF" --output "$EVB/scenario-fault.json"
# 64 MJPEG 订阅送达＋断流重连（本地 multipart 替身）。功能；FF。
run 64-scenario-mjpeg 900 $PY scripts/sdk/scenarios/scenario_mjpeg_stream.py --dll-dir "$REL" --runtime-dir "$FF" --output "$EVB/scenario-mjpeg.json"
# 65 解码性能基线：SDK 与 OpenCV 配对，按 CI_BASELINE_JSON 指定的参考记录断言 P50/P95 漂移
# （发版候选 CI 门经环境变量指 ci-recorded 系；本地发版门不带该变量时缺省指 recorded.json，行为逐字等价）。
# CI 参考记录路径启用配对判定（--paired）：同机同跑两臂比 p50 比值，机型快慢不误伤、
# SDK 相对回退仍判红；开发机本地路径不带该变量，绝对容差判法不变。
# 计时门：须安静机器，计时结论只在机器安静时采信。
# OpenCV 参照臂需 opencv（CI 检查机临时安装）。
run 65-baseline-decode 900 $PY scripts/sdk/baselines/baseline_decode.py --dll-dir "$REL" --runtime-dir "$FF" --baseline "${CI_BASELINE_JSON:-scripts/sdk/baselines/recorded.json}" ${CI_BASELINE_JSON:+--paired} --output "$EVB/baseline-decode.json"
# 可选 ENC：编码档（GPL，真实 libx264）FFmpeg 运行库目录。设了就跑编码、存档、推流三个入口的正向门。
# 可选 NOENC=1：FF 是解码档时，对它跑这三个入口的不支持模式（断言状态码 6 与合同详情）。两个都设就两组都跑。
# 这三道门的 --output 是目录（结果写在目录内的 result.json），与上面带 .json 的不同。
if [ -n "${ENC:-}" ]; then
# 66 编码正向（真实 libx264）。功能；ENC。
run 66-encoder 600 $PY scripts/sdk/test-encoder.py --dll-dir "$REL" --runtime-dir "$ENC" --output "$EVB/encoder"
# 67 存档正向（编码写＋解码读双档）。功能；ENC＋FF。
run 67-archive 600 $PY scripts/sdk/test-archive.py --dll-dir "$REL" --runtime-dir "$ENC" --read-runtime-dir "$FF" --output "$EVB/archive" --work "$W/archive"
# 68 SDK 自编码推流回环（MediaMTX）。功能；ENC＋MTX。
run 68-stream 900 $PY scripts/sdk/test-stream.py --dll-dir "$REL" --runtime-dir "$ENC" --mediamtx "$MTX" --output "$EVB/stream" --work "$W/stream"
fi
if [ "${NOENC:-0}" = "1" ]; then
# 66 解码档跑编码入口，断言 sdk.notSupported(6) 与合同详情。功能；FF。
run 66-encoder-unsupported 600 $PY scripts/sdk/test-encoder.py --dll-dir "$REL" --runtime-dir "$FF" --output "$EVB/encoder-unsupported" --expect-unsupported
# 67 同上（存档）。功能；FF。
run 67-archive-unsupported 600 $PY scripts/sdk/test-archive.py --dll-dir "$REL" --runtime-dir "$FF" --output "$EVB/archive-unsupported" --work "$W/archive-unsupported" --expect-unsupported
# 68 同上（推流）。功能；FF。
run 68-stream-unsupported 600 $PY scripts/sdk/test-stream.py --dll-dir "$REL" --runtime-dir "$FF" --output "$EVB/stream-unsupported" --expect-unsupported
fi
# 24a 真硬解段（仅设备渠道）：命令与上面 CI 段逐字相同、同一脚本；只在有硬解实现且真实 GPU 在位的
# 设备/本机渠道执行（DEVICE_ONLY=1 时由驱动选跑），断言真实硬解出帧（hw_accelerated==1 与 source_generation，
# scripts/sdk/test-decoder-hardware.py:83-85）。发版证据：v0.13.1 Windows 发版机 EXIT=0，
# h264/h265 三例 hardware=true。CI 对账时按留置计，不计入执行数。
if [ "${DEVICE_ONLY:-0}" = "1" ]; then
run 24a-decoder-hardware-device 600 $PY scripts/sdk/test-decoder-hardware.py --dll-dir "$REL" --runtime-dir "$FF" --samples-dir "$FR"
fi
