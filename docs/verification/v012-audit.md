# v0.12.0 技术审计 · 2026-12-18

[#103](https://github.com/xiaoyanse/framebraid/issues/103) 以 [v0.11.0](v0110-release-20261218.md) 的 673f191、C ABI 2.2 为基线。审查范围为出货接口、分发材料、测试与任务差异。本文不宣称新版本已构建。

## 接口与核心能力

- 从 C 头提取函数名，与 Python FUNCTIONS 集合逐库比对，并对公开回下载的 DLL 调用 bind(require_all=True)。相机 104/104、视觉 67/67。生命周期测试同时核对 97 个布局、400 轮并发。名称匹配不代表每个参数组合均实调。
- C# 的 extern 声明分别为 29/104、33/67。按下表补齐优先项（#108），先处理两库版本查询。现有 check-bindings 只验证 4 个结构的 32 个字段。高级封装、回调与所有权需单独评审。
- 相机帧导出经 camera-ffi/src/encode.rs 连接 frame_export，帧预算用于解码及订阅。视觉批处理与模型选择已有 C 入口，需优先补语言层。CameraEndpoint 地址拼接与 FairExecutor 泛型调度没有同名 C 接口，属构造工具与内部调度，不直接导出 Rust 对象。核心内部辅助函数不按缺失 C API 计数。
- 此轮只更改发布校验工具及记录。头文件、布局、绑定与接入步骤无变化，双语 README、示例、支持范围及集成指南沿用原合同。

## 复验与缺口

| 范围 | 证据与结论 |
| --- | --- |
| 正式下载 | #107 用独立原件、完整摘要和新下载的 14 个附件运行 --formal-version 0.11.0，全部一致。另用 package-unix-delivery.py --verify 核对 Linux 和 Android 共 12 包。 |
| Windows | 公开双 DLL 配本地 FFmpeg 编码档及 ORT CPU，解码、抓图推理、生命周期均通过。默认材料锁的 FFmpeg 静态依赖仍标记不完整。minimal-20261026 限定另一组二进制，不能跨档套用。#104 分开核对两档，DirectML 仅验证。 |
| Linux x64 | 本地容器重新解包同版 SDK、FFmpeg 双档和 ORT，37/37 通过，包括编码、归档、推流及解码档不支持回退。1440p / 2160p SDK p50 为 5.53 / 10.62 ms，未调整基线。 |
| Linux ARM64 | 本轮核包，Orin NX 37/37 引用上版记录。新版 CPU 与 CUDA 同机数值对照归 #106，不以 Nano 的旧版结果替代。 |
| Android arm64 | 四包仍为本地候选，RK3588 双库 CPU 和编解码引用上版实测。#105 处理正式交付准备，#41 保留，未分发 RKNN。 |

## Windows 双库与绑定逐项对照

每行在 C 头、实际导出及 Python 函数表中均存在。末列仅统计 C# 直接声明。

| C 入口 | C# extern |
| --- | --- |
| `amc_archive_close` | — |
| `amc_archive_open` | — |
| `amc_archive_write` | — |
| `amc_capture_async` | — |
| `amc_capture_continuous_start` | — |
| `amc_capture_continuous_stop` | — |
| `amc_capture_sub_get_stats` | — |
| `amc_capture_sub_pull` | — |
| `amc_capture_sub_set_callback` | — |
| `amc_capture_sync` | 有 |
| `amc_captured_image_ack` | — |
| `amc_captured_image_fetch` | — |
| `amc_credentials_invalidate` | — |
| `amc_credentials_set` | — |
| `amc_credentials_set_provider` | — |
| `amc_decoder_close` | — |
| `amc_decoder_create` | — |
| `amc_decoder_drain` | — |
| `amc_decoder_get_info` | — |
| `amc_decoder_get_status` | — |
| `amc_decoder_receive` | — |
| `amc_decoder_reset` | — |
| `amc_decoder_submit` | — |
| `amc_encoded_packet_release` | — |
| `amc_encoded_packet_retain` | — |
| `amc_encoded_pull` | — |
| `amc_encoded_set_callback` | — |
| `amc_encoded_unsubscribe` | — |
| `amc_encoder_close` | — |
| `amc_encoder_create` | — |
| `amc_encoder_drain` | — |
| `amc_encoder_encode` | — |
| `amc_encoder_receive` | — |
| `amc_frame_as_pixel_view` | 有 |
| `amc_frame_encode` | — |
| `amc_frame_encode_gpu` | — |
| `amc_frame_get_meta` | — |
| `amc_frame_get_scaled` | — |
| `amc_frame_get_view` | 有 |
| `amc_frame_pull` | 有 |
| `amc_frame_release` | 有 |
| `amc_frame_release_bridge` | — |
| `amc_frame_retain` | — |
| `amc_frame_retain_bridge` | — |
| `amc_frame_set_callback` | — |
| `amc_frame_unsubscribe` | 有 |
| `amc_get_abi_version` | 有 |
| `amc_get_decode_hardware_report` | 有 |
| `amc_get_init_error` | 有 |
| `amc_get_last_error` | 有 |
| `amc_get_limits` | — |
| `amc_get_queue_policy` | — |
| `amc_get_stats` | — |
| `amc_get_version_info` | — |
| `amc_get_worker_budget` | 有 |
| `amc_gpu_frame_borrow` | — |
| `amc_gpu_frame_desc` | — |
| `amc_gpu_frame_pool_create` | — |
| `amc_gpu_frame_release` | — |
| `amc_gpu_frame_return` | — |
| `amc_gpu_frame_stats` | — |
| `amc_gpu_frame_texture` | — |
| `amc_image_release` | 有 |
| `amc_image_retain` | — |
| `amc_init` | 有 |
| `amc_object_destroy` | 有 |
| `amc_object_query_state` | — |
| `amc_object_request_close` | — |
| `amc_probe_decode_hardware` | 有 |
| `amc_probe_result_release` | — |
| `amc_probe_streams` | — |
| `amc_query_capability` | 有 |
| `amc_request_cancel` | — |
| `amc_request_query` | — |
| `amc_request_snapshot_release` | — |
| `amc_set_limits` | — |
| `amc_set_queue_policy` | — |
| `amc_set_worker_budget` | 有 |
| `amc_shared_pool_close` | 有 |
| `amc_shared_pool_create` | 有 |
| `amc_shared_pool_get_attach` | — |
| `amc_shared_pool_get_stats` | — |
| `amc_shared_pool_publish` | — |
| `amc_shared_pool_publish_view` | 有 |
| `amc_shutdown` | 有 |
| `amc_shutdown_query` | — |
| `amc_source_close` | 有 |
| `amc_source_get_duration` | 有 |
| `amc_source_get_status` | — |
| `amc_source_open` | 有 |
| `amc_source_seek` | 有 |
| `amc_source_set_decode_policy` | 有 |
| `amc_source_set_event_callback` | — |
| `amc_source_set_loop` | 有 |
| `amc_source_set_rate` | 有 |
| `amc_source_set_reconnect_policy` | — |
| `amc_stats_release` | — |
| `amc_status_name` | — |
| `amc_stream_close` | — |
| `amc_stream_get_status` | — |
| `amc_stream_open` | — |
| `amc_stream_write` | — |
| `amc_subscribe_encoded` | — |
| `amc_subscribe_frames` | 有 |
| `amv_backend_retry` | — |
| `amv_get_abi_version` | 有 |
| `amv_get_inference_hardware_report` | 有 |
| `amv_get_init_error` | 有 |
| `amv_get_last_error` | 有 |
| `amv_get_limits` | — |
| `amv_get_model_selection_report` | 有 |
| `amv_get_queue_policy` | — |
| `amv_get_selection_attempt_report` | 有 |
| `amv_get_stats` | — |
| `amv_get_version_info` | — |
| `amv_infer_batch` | — |
| `amv_infer_cascade_async` | — |
| `amv_infer_cascade_sync` | — |
| `amv_infer_image_async` | 有 |
| `amv_infer_image_sync` | 有 |
| `amv_infer_tensors_async` | — |
| `amv_infer_tensors_sync` | — |
| `amv_init` | 有 |
| `amv_model_close` | 有 |
| `amv_model_configure_batching` | — |
| `amv_model_get_batching` | — |
| `amv_model_get_info` | — |
| `amv_model_load` | 有 |
| `amv_model_load_memory` | — |
| `amv_model_load_memory_selected` | 有 |
| `amv_model_load_selected` | 有 |
| `amv_model_swap` | — |
| `amv_object_destroy` | 有 |
| `amv_object_query_state` | — |
| `amv_object_request_close` | — |
| `amv_pool_close` | 有 |
| `amv_pool_create` | 有 |
| `amv_pool_lane_model` | 有 |
| `amv_probe_inference_hardware` | 有 |
| `amv_query_backends` | — |
| `amv_query_capability` | 有 |
| `amv_receipt_release` | — |
| `amv_request_cancel` | 有 |
| `amv_request_query` | 有 |
| `amv_request_snapshot_release` | 有 |
| `amv_result_ack` | 有 |
| `amv_result_device_readout` | — |
| `amv_result_fetch` | 有 |
| `amv_result_notify_callback_set` | 有 |
| `amv_result_release` | 有 |
| `amv_result_retain` | — |
| `amv_set_limits` | — |
| `amv_set_queue_policy` | — |
| `amv_set_realtime_policy` | — |
| `amv_shared_frame_as_pixel_view` | 有 |
| `amv_shared_frame_release_bridge` | — |
| `amv_shared_frame_retain_bridge` | — |
| `amv_shared_pool_attach` | 有 |
| `amv_shared_pool_borrow` | 有 |
| `amv_shared_pool_detach` | 有 |
| `amv_shared_pool_get_stats` | — |
| `amv_shared_pool_return` | 有 |
| `amv_shutdown` | 有 |
| `amv_shutdown_query` | — |
| `amv_stats_release` | — |
| `amv_status_name` | — |
| `amv_tracker_close` | — |
| `amv_tracker_create` | — |
| `amv_tracker_reset` | — |
| `amv_tracker_update` | — |
| `amv_vocab_bind` | 有 |
