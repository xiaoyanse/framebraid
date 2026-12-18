# add-rk3588-npu-backend 设计

门禁等级：L3（动公开合同——后端枚举尾追与硬件报告 schema 扩展；无数据库迁移）。要件：关键路径单测（先红后绿）、真实装配集成验证（设备实测）、代码取证（真实退出码）。接缝与外部事实的结论已并入正文；调研记录见议题 #41 评论。行号锚点为 2026-12-07 主干快照，实施时以函数名为准复核。基线以移除加密后的主干（ABI 2.0）为准。

## 后端枚举与选择扩展

`am_backend_e` 尾追 `AM_BACKEND_RKNN = 5`（兼容新增，次版本加一；与 ABI 2.0 同版发布则并入同一次定版），字符串键 `rknn`（`backend_key`/`parse_backend`）；旧绑定对未知值按既有口径收到 `sdk.invalidArgument`（先例：DML/E1，`docs/design/dual-dll-abi.md:945` 口径）。落点：`sdk/include/am_sdk_types.h:806-807`、`crates/sdk-abi/src/base.rs:159-163`（base.rs 是 Rust 生成器的生成物——改合同文档后走生成器，不手改）、`dual-dll-abi.md` §3.1 与 H5 r9 候选清单、`dual-dll-abi-types.md` 枚举段。Rust 选择校验（`selection.rs` 的 `backend≤4`）放宽到 5；有序允许列表语义不变。

## 引擎第三臂

照 E1 OpenVINO 原生引擎样板：`engine/` 增 rknn 模块（`ov_sys.rs` 的动态装载样板＋`openvino.rs` 的 create/infer 形状），`ModelEngine` 加 `Rknn` 臂（`engine/mod.rs:10-13`），`model.rs` 各 match 分支逐处扩臂（逐分支盘点）。动态装载 `librknnrt.so`：运行库目录定位经环境变量 `AM_SDK_RKNN_DIR` 与 `vendor/rknpu/<平台>` 约定（不改冻结结构，仿 OV 的 `AM_SDK_OPENVINO_DIR` 先例 `runtime.rs:286-300`）。Rust 绑定自建（C API 约 20 个函数：`rknn_api.h` 主 API，`rknn_matmul_api.h` 不入首版；bindgen 或手写 FFI——厂商无官方 Rust 绑定、社区绑定均未达生产成熟度，故自建）。

## 模型装载分叉

装载主链按引擎分叉：`backend=5` 走 rknn 臂、绕过 ONNX 专属校验（`onnx.rs:121` external-data 校验、ORT commit 解析、profile_configuration 读 ONNX 元数据均为 ONNX 专属——`model.rs:402-409`、`919-955`）；`.rknn` 模型的 IO 契约由 `rknn_query` 读出并与档案比对（等价替换 `matches_profile_io` 的角色）；输出请求浮点、dtype 集不扩（`model.rs:71-86` 冻结集 0..4 不动）——反量化走官方输出接口 `rknn_output.want_float`（`rknn_api.h:431-433`，经官方头文件核实）由运行库转浮点；**迁移注记**：首版走 `rknn_outputs_get` 旧路，二期零拷贝（`rknn_set_io_mem`）路径无 want_float 字段，输出反量化需重新设计。首版支持 FP16 与 INT8 两种模型。档案/配置来源（非 ONNX 元数据）为方案点：首版以档案文件直配（与 OV 档案同思路），细节实施时定。

## 量化输入映射

对调用方一律报告并只接受 float32 输入：张量信息（TensorInfo）的 dtype 仍为 0（float32），量化模型的 INT8 输入不进张量信息取值域；量化转换由厂商运行库在提交输入时按声明的输入类型完成（`rknn_input` 的 type/fmt 字段声明转换，官方接口）。档案 IO 比对按 SDK 报告的 float32 契约执行（`model.rs:925-930` 的 dtype==0 硬条件因此自然满足，无需放宽）。

## 前后处理与零拷贝

前后处理复用现有 CPU 预处理（`prepare.rs`）与 profiles 后处理（引擎无关、产收 TensorData）；前提是 NPU 模型 IO 形状契约与档案一致（`rknn_query` 比对保证）。零拷贝首版不做（CPU 拷贝路径）；DMA-BUF（`rknn_create_mem_from_fd`）列为后续优化——注意官方明示零拷贝省拷贝不省格式转换，选型时一并评估。

## 进程级接线

后端矩阵增第六行——**全量特判点清单（九处，经当前主干逐一 grep 验证，行号为 2026-12-07 快照）**：
① `backends.rs:18` `Rows` 数组 `[am_backend_row_t; 5]`；② `backends.rs:21` Default 默认数组；③ `backends.rs:121` `row_count: 5`（漏改则矩阵仍报 5 行、RKNN 行永不可见）；④ `runtime.rs:191` `0..5`；⑤ `runtime.rs:218-224` deps 匹配的 `_` 通配臂（RKNN 会落进 CUDA providers 检查——比 hw 臂更早触发，Windows 装 ORT GPU 包时 deps_present 误报）；⑥ `runtime.rs:240-241` hw 判定 `_` 通配臂（与 CUDA 共用）；⑦ `runtime.rs:243-247` conflict 排除只写 `backend != 4` 与 loaded 位 `backend == 4 || ready`（RKNN 不依赖 ORT 初始化，loaded 位语义按「会话成功后登记」照 OV 先例定）；⑧ `runtime.rs:268` note 臂；⑨ `model.rs:483-485` `loaded(4)` 登记点与 `model.rs:374` 分派臂；另 `selection.rs:30` `>4`、`models.rs:281` `>4` 校验放宽、`device.rs:113-157` selector `_` 臂对 5 拒绝（行为可接受、写明即可）。Windows 上第六行语义：hw=0、deps=0、note 报平台不支持。线程记账：仿 OpenVINO 原生引擎先例——不另加线程配额，执行占用既有推理槽；librknnrt 自己的内部线程不归 SDK 线程预算。加速域语义同 backend=4：不占 ORT 加速域（`claim_backend` 现拒绝 backend>3 即天然不占；conflict 排除臂 244 需把 RKNN 与 OV 同列排除）；`hw_detected` 按 NPU 设备存在性（devfreq 节点/驱动版本可查则查）；`provider_loadable`/`verified` 仍只反映本进程真实观察（§3.1 口径不变）；运行库与驱动版本检测、不匹配明确报错（驱动 ≥0.9.8 推荐，示例固件 0.8.8 低版——版本检测与人话报错是硬要求）；失败详情通道仿 `openvino_load_failure`（`runtime.rs:302-310`）。

## 硬件报告 schema

追加可选成员 `npu`（厂商、运行库版本、驱动版本可读则报、核数）到 `framebraid.inference-devices/1`，schema 同步，老消费者忽略未知成员（首字段 struct_size 前缀协商惯例同源）。

## 能力位

能力位不新增——后端矩阵行承载可用性语义（`AMV_CAP_*` 不动）。

## 运行库分发（已定：随包，2026-12-07 决策人裁决；带分发闸）

随包口径：`librknnrt.so` 取自厂商官方公开发布包里的两份二进制（Linux aarch64 与 Android arm64-v8a），来源与 SHA-256 登记进材料锁，许可文本随包；内核驱动不随包（GPL-2.0，随设备固件）。**分发闸**：裁决写明的前提是「需要先取得厂商书面授权或法务确认」——取得之前，打包入口不把该运行库放进任何候选包，交付状态页标「待授权，未随包」；授权落定后按材料锁登记的来源与哈希入包。闸的依据（保留）：librknnrt 的自定义 EULA（非 OSI）§1.1 原文授权再分发仅限「为与 Rockchip 产品兼容的应用做设计、开发与测试」之用的「You 作出的修改或衍生作品」、未明确授权原样再分发 Rockchip 二进制、§1.3 无默示许可——原样再分发权利存在二义（授权或法务确认由决策人办理，办理材料不入库）。`.rknn` 模型未随本次裁决单独定：暂按建议执行——样例模型不随 SDK 包，生产环境模型文件的分发归属由使用方按其自身许可判断（供知悉，可另改）。

## Android

同一 API、同一 `.rknn` 模型（NDK `arm64-v8a/librknnrt.so` 与 Linux aarch64 同源）；运行库进程内**只装载一次、不卸载**（仿 ov_sys OnceLock 保活样板——安卓 TLS 键不回收条款下反复装卸会复现键耗尽，`dual-dll-abi.md:182`）；安卓线按设备登记实测/未测。前提依赖：识别库推理本体在安卓可用（尚未实测，列为前置验证项）。

## 风险清单

算子回退 CPU 拖慢（「能转不等于快」，转换后按算子分布评估）；量化精度代价（官方不承诺统一数值，auto_hybrid/QAT 兜底，验收以本仓模型实测）；固件驱动碎片化（驱动版本检测与人话报错为硬要求）；许可二义（已定随包＋分发闸：取得厂商书面授权或法务确认前不进候选包，授权或法务确认由决策人办理，办理材料不入库）。

## 验证设计

前置条件：实验室平板的 librknnrt 1.4.0 在只读的 vendor 分区、NPU 驱动版本非 root 读不到，新版运行库只能放应用私有目录、能否工作取决于驱动版本——「放入新版运行库即可验证」不成立。验证设备方案待决策人定（在现行平板上先做一次不改系统文件的兼容性试探，或另找驱动较新的设备），未定前实测项保持开放。性能基线用官方 `rknn_benchmark`（输出自带平台/版本/模型/core_mask 五条件）；正确性对照用宿主机预先生成的基准输出做容差比对（不依赖设备上的 CPU 推理线——安卓上 vision CPU 推理零实测证据），FP16 与 INT8 各一；另把「识别库 CPU 推理先在该设备跑通」列为设备验证的第一步；FP16 与 INT8 模型各取一例过装载→推理→结构化结果全链。

## 合同变更清单

性质：兼容新增（不兼容项为零），次版本加一；与 ABI 2.0 同版发布则并入同一次定版。既有枚举值 0–4、全部结构布局、所有权与既有语义零变化。逐条：

| # | 合同/文档位置 | 改动性质 | 替换文本/内容 |
|---|---|---|---|
| 1 | `docs/design/dual-dll-abi-types.md` `am_backend_e` 枚举段 | 兼容新增（枚举值尾追） | 追加 `AM_BACKEND_RKNN = 5`，注释：「RKNN（Rockchip RKNPU2/librknnrt）后端；运行库随包附带（取得厂商书面授权或法务确认前不进候选包）」。 |
| 2 | `sdk/include/am_sdk_types.h:806-807` | 生成物 | 随生成器更新（禁手改）。 |
| 3 | `crates/sdk-abi/src/base.rs:159-163` | 生成物 | base.rs 是 Rust 生成器的生成物（加密移除批次重生成时已随合同变动）——改合同文档后走生成器，不手改。 |
| 4 | `docs/design/dual-dll-abi.md` §3.1 后端矩阵段（677–699） | 兼容新增 | 矩阵增第六行语义：`hw_detected`＝NPU 设备存在性；`deps_present`＝`librknnrt.so` 文件存在；`provider_loadable`/`verified`＝本进程真实观察（口径与既有行一致）；RKNN 行不占 ORT 加速域（同 backend=4 语义）；运行库与驱动版本检测、不匹配明确报错；运行库随包（厂商官方发布包二进制，来源与 SHA-256 进材料锁、许可文本随包；分发闸——取得厂商书面授权或法务确认前不进任何发布候选包）。Windows 上第六行语义：hw/deps 均为 0、note 报平台不支持。组合口径：RKNN 同 OpenVINO 原生引擎——不占加速域、不进冻结组合表（「CPU＋单加速后端」不含 NPU）、与其他加速后端共存行为未验。线程记账：仿 OpenVINO 原生引擎——不另设线程配额，执行占用既有推理槽；厂商运行库内部线程不归 SDK 线程预算。 |
| 5 | `docs/design/dual-dll-abi.md` H5 r9 有序选择（第 738 行区）与 §3.5b 设备定向 | 兼容新增 | 候选合法值集补 `rknn`；校验口径（backend≤5）；设备选择器 NPU 命名域首版不定义（rknn 行不接设备选择器，候选对 device_id 须 0——照「仅 CUDA 可带非零 device_id」的既有校验句式扩展写明）。 |
| 6 | 硬件报告 schema（`dual-dll-abi.md` 第 143 行一带 device_probe 字段段；`framebraid.inference-devices/1` 只是代码与 JSON 输出里的内嵌子报告名，合同正文以 `framebraid.inference-hardware/1` 的 device_probe 子段承载） | 兼容新增（可选成员尾追） | 追加可选成员 `npu`：{vendor, runtime_version, driver_version（可读则报、不可读如实标未知）, core_count}；老消费者忽略未知成员；JSON 约束段同步。 |
| 7 | `docs/design/dual-dll-abi-types.md` 模型描述结构 | 无变化确认 | `am_model_desc_t.backend` 为数值字段，无需结构扩展——值域扩展已由枚举段覆盖；档案/配置来源的非 ONNX 通道为 SDK 内部实现，不进 C 合同。 |
| 8 | 平台条款（`dual-dll-abi.md` 平台一节、`sdk/INTEGRATION.md`、`docs/SUPPORT.md:27/35`） | 文档（L0） | RKNN 后端仅 Linux aarch64 与 Android arm64（RK3588）；运行库随包（带分发闸：授权或法务确认前不进候选包）、驱动不随包（随设备固件）、驱动 ≥0.9.8 推荐、版本不匹配报错行为。 |
| 9 | `CHANGELOG.md` Unreleased ＋ `docs/RELEASE_STATUS.md` | 文档 | 兼容新增条目（次版本 2.1）与验证状态登记（设备实测/未测如实）。 |
| 10 | `docs/design/dual-sdk-abi-freeze-v1.1.md` | 不动 | 冻结设计文档不在本 change 范围（主版本不变、布局零变化）。 |

先例口径：值尾追＋旧绑定 invalidArgument（`dual-dll-abi.md:945`，DML/E1 同式）；矩阵行数本为动态字段（row_count 消费者按行读）。

## 2026-12-18 设备复核与实现范围

平板可在隔离目录装载新版库，查询驱动 0.8.2。先验证 Android arm64 C ABI，运行库最低 1.4.0，可读驱动最低 0.8.2，0.9.8 仍为推荐值。静态 float32 边界与进程固定路径见 ABI §3.1。合成卷积 256 值与 CPU 逐值对照，FP16 最大绝对误差 ≤0.25，INT8 ≤3，检查重复执行、预算、失败及关闭。Linux 和厂商基线独立登记。
