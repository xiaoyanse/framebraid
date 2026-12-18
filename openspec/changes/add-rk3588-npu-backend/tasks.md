# Tasks

继续由 [#41](https://github.com/xiaoyanse/framebraid/issues/41) 跟踪。Android SDK 包的准备归 #105，不包含 RKNN 运行库。

2026-12-18 范围确认：Linux RK3588 实机环境具备后补验，不阻塞当前 SDK 收口。先在无 Rockchip NPU 的 Linux ARM64 环境验证动态装载、错误、回退、释放和硬件报告。替身仅用于隔离测试，不随包，不作为 Linux RK3588 支持或性能证据。

> 本 change 等级：L3（动公开合同——后端枚举尾追与硬件报告 schema 扩展；无数据库迁移）。门禁要件：关键路径单测先红后绿、真实装配集成验证（设备实测，验证设备方案经决策人裁决后执行）、代码取证（真实退出码）。基线：移除加密后的主干（ABI 2.0）。

## 1. 合同先行

- [x] `am_backend_e` 尾追 `AM_BACKEND_RKNN = 5`（`base.rs` 为生成物——改合同文档后走生成器；`am_sdk_types.h`、`dual-dll-abi-types.md` 枚举段、`dual-dll-abi.md` §3.1 矩阵第六行语义与 H5 r9 候选清单）；旧绑定 invalidArgument 先例口径写明。（2026-12-07 合同批完成：次版本 2.1＝131073，冻结 r21）
- [x] 硬件报告 schema 追加可选成员 `npu`（厂商/运行库版本/驱动版本/核数），schema 同步。（2026-12-07 合同批完成：types 合同段＋`inference-hardware-report-v1.schema.json`）
- [x] 四个生成器真跑与冻结检查（兼容新增、次版本加一，主基线不动；与 ABI 2.0 同版发布则并入同一次定版）；`check-boundary` 全量盘点登记。（2026-12-07 合同批完成：按次版本 2.1 出 r21，r20 原字节归档；受控源 322 文件指纹全量盘点登记，`sdk-source-manifest.json` 原件未动）

## 2. 引擎与装载实现

- [x] `engine/` 增 rknn 模块（动态装载 `librknnrt.so`；`AM_SDK_RKNN_DIR`＋`vendor/rknpu/<平台>` 定位）；`ModelEngine::Rknn` 臂与 `model.rs` 各 match 扩臂。
- [x] Rust 绑定自建（约 20 个主 API；社区 crate 只作参考不作依赖）。
- [x] 装载链按引擎分叉：绕过 ONNX 专属校验；`rknn_query` IO 契约与档案比对；输出请求浮点（`want_float`，INT8 反量化）；输入侧对调用方一律 float32（张量信息 dtype 恒 0，INT8 转换由运行库完成）；FP16 与 INT8 支持。
- [x] 运行库版本检测；NPU 驱动版本可读则报、不可读标未知；不匹配（可读且过低）人话报错。
- [ ] 关键路径单测先红后绿：装载成功/损坏文件/版本过旧/IO 契约不匹配。

## 3. 进程级接线

- [x] 矩阵第六行：按 design「进程级接线」全量特判点清单（九处）逐一扩——含 Rows 数组与 row_count、`0..5`、deps 匹配 `_` 通配臂（先于 hw 臂触发）、hw `_` 通配臂、conflict/loaded 位（`backend != 4`／`backend == 4 || ready`）、note 臂、loaded 登记与分派臂；Windows 第六行语义 hw=0、deps=0、note 平台不支持；单测含通配臂落点断言（防 RKNN 落进 CUDA 语义）。（2026-12-07 合同批完成：九处落地；loaded 登记点不扩——引擎未实现，loaded_mask 第 5 位恒 0 为如实观察）
- [x] 加速域语义同 backend=4（不占）；`hw_detected` 按 NPU 设备存在性（devfreq 节点文件级判据）；失败详情通道仿 openvino_load_failure（`runtime::rknn_failure`，来源键 `vision.backend.rknn`）。（2026-12-07 合同批完成，确定性拒绝形态；同日修订：仅 RKNN 候选在任何模型解析前确定性拒绝（模型字节非 ONNX 亦得 6），有序候选 allow_fallback=1 时按候选失败（sdk.notSupported/engine）转下一候选，allow_fallback=0 与旧式单后端入口仍确定性返回 6——单测先红后绿）
- [x] 硬件报告 `npu` 可选成员组装。（2026-12-07 合同批完成：`devices::detect_npu`，不可用平台成员缺省）
- [x] 选择校验放宽到 5 与单测更新。（2026-12-07 合同批完成：core `validate` 与 FFI `policy.requested` 两处放宽＋rknn 值域单测）

## 分发前置（外部依赖，未授权前不阻塞其余任务）

- [ ] 取得厂商书面授权或法务确认（决策人侧动作，列为本 change 的外部依赖；办理材料由决策人保管，不入库）。
- [x] Linux aarch64 与 Android arm64-v8a 来源、SHA-256 与许可原件摘要已进 unix-runtime-materials.json。生成与复核均拒绝运行库和 .rknn 文件，许可随包留待取得授权。
- [ ] 交付说明与许可文本随包；未取得授权前交付状态页标「待授权，未随包」，其余任务照常推进。

## 4. 验证（设备实测，验证设备方案定后执行）

- [x] 平板隔离目录实测及 rknn_benchmark 参考读数，未锁频。
- [x] 设备验证第一步：识别库 CPU 推理在该设备先跑通；依赖复核：Linux 用 `ldd`/`ldconfig -p`，Android 用 `dlopen` 确认 `librknnrt.so` 在装载域可见并记录版本。（2026-12-18 Android 通过独立 dlopen、符号解析及 CPU Identity 实测，见 docs/verification/arm64-resume-20261218.md。当前进程可读驱动 0.8.2，模型执行未验。）
- [x] FP16 与 INT8 模型各一例：装载→推理→结构化结果全链，与宿主机预生成基准输出容差对照（不依赖设备 CPU 推理线）。
- [x] 版本过旧/损坏文件负向读数；矩阵第六行与硬件报告 `npu` 成员读数。
- [ ] 既有后端与明文/FILE 回归：读数不变；Windows x64 零变化对照。
- [x] 安卓线按设备登记实测/未测。

## 5. 文档与记录

- [x] `sdk/INTEGRATION.md` RKNN 后端接入说明（运行库随包口径：授权或法务确认前候选包不含、标「待授权，未随包」；版本要求、模型转换指引指向 rknn-toolkit2 官方文档）；双语 README、`docs/SUPPORT.md` 矩阵行。（2026-12-07 注：按任务书本批不写，留引擎批次）
- [x] CHANGELOG Unreleased（兼容新增，次版本 2.1）；`docs/RELEASE_STATUS.md` 验证登记；关联议题 #41 评论回填读数。（#93 合并后已在 #41 回填 Android 读数。）

2026-12-18 引擎及 Android 证据见 [实测记录](../../../docs/verification/rknn-20261218.md)。实际绑定 7 个所需符号。旧库用替身测，Windows 为定向回归，未穷尽后端。

2026-12-18 Linux ARM64 替身与 Windows DLL [验收记录](../../../docs/verification/rknn-20261218.md#linux-arm64-stub)。装载四类路径已有动态库集成验证，未追认历史单测先红后绿。既有后端仅登记实跑范围。
