## Why

跨平台交付把「RK3588 的 NPU 推理后端」标为另行立项（跨平台交付 change 的任务清单）；决策人确认 #41 立项（2026-12-06）：先出方案与合同变更。RKNPU2 2.5.0 线可用（C API 约 20 个函数、aarch64 与 Android 预编译 .so 直接链接、DMA-BUF 零拷贝有官方一等接口——首版不做）；librknnrt 的自定义 EULA 对原样再分发二进制权利存在二义（运行库随包已裁决、带分发闸，见下）；社区 Rust 绑定无一达到生产成熟度（自建绑定，面小）。调研记录见议题 #41 评论。Refs #41。

## What Changes

- 后端枚举尾追 `AM_BACKEND_RKNN = 5`（兼容新增，次版本加一；与 ABI 2.0 同版发布则并入同一次定版），字符串键 `rknn`；旧绑定对未知值按既有口径收到 `invalidArgument`。
- 引擎第三臂 `ModelEngine::Rknn`，照 E1 OpenVINO 原生引擎样板：动态装载 `librknnrt.so`（定位：环境变量 `AM_SDK_RKNN_DIR` 与 `vendor/rknpu/<平台>` 约定，不改冻结结构）；Rust 绑定自建（约 20 个函数，社区 crate 只作参考）。
- 模型格式 `.rknn`（rknn-toolkit2 2.5.0 离线转换）：装载链按引擎分叉、绕过 ONNX 专属校验；IO 契约由 `rknn_query` 读出并与档案比对；输出请求浮点、dtype 集不扩；首版支持 FP16 与 INT8 模型（INT8 由运行库反量化为浮点输出——以官方接口实况为准）。
- 前后处理复用现有 CPU 预处理与 profiles 后处理（引擎无关、产收 TensorData）。
- 零拷贝首版不做（CPU 拷贝路径），DMA-BUF 列为后续优化。
- 进程级：后端矩阵增第六行（写死位置按 design 的全量特判点清单逐一扩——九处，含 deps/hw 通配臂与 conflict/loaded 位）；加速域语义同 backend=4（不占 ORT 加速域）；`hw_detected` 按 NPU 设备存在性；`provider_loadable`/`verified` 仍只反映本进程真实观察；运行库版本检测，NPU 驱动版本可读则报、不可读标未知，不匹配明确报错。
- 硬件报告追加可选成员 `npu`（厂商、运行库版本、驱动版本可读则报、核数），schema 同步、老消费者忽略未知成员。
- 能力位不新增（矩阵行承载）。
- 运行库分发：`librknnrt.so` 随包（2026-12-07 决策人裁决；取厂商官方发布包的 Linux aarch64 与 Android arm64-v8a 二进制，来源与 SHA-256 进材料锁、许可文本随包）；分发闸——取得厂商书面授权或法务确认前不进任何发布候选包（交付状态页标「待授权，未随包」），驱动不随包（随固件）；`.rknn` 模型未单独裁决，暂按建议执行：样例模型不随包、生产环境模型分发归属由使用方按自身许可判断（可另改）。
- Android：同一 API、同一 `.rknn` 模型；安卓线按设备登记。

## Capabilities

### New Capabilities

- `rknn-npu-backend`: RK3588 上 RKNN 后端的枚举扩展、引擎接入、模型装载分叉、矩阵报告与运行库校验口径。

## Impact

影响 `docs/design/dual-dll-abi.md` §3.1（矩阵第六行语义）与 H5 r9 候选清单、`docs/design/dual-dll-abi-types.md` 枚举段、`crates/sdk-abi`（am_backend_e 尾追）、`crates/vision`（engine 第三臂、装载分叉、selection 校验）、`crates/vision-ffi`（矩阵查询、进程观察位、失败详情通道）、硬件报告 schema（追加可选成员 `npu`）、`sdk/INTEGRATION.md` 与支持文档、CHANGELOG 与交付状态页。兼容新增、次版本加一；既有枚举值 0–4 与全部结构布局零变化；Windows x64 零行为变化。
