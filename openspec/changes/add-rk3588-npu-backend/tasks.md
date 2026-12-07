# Tasks

> 本 change 等级：L3（动公开合同——后端枚举尾追与硬件报告 schema 扩展；无数据库迁移）。门禁要件：关键路径单测先红后绿、真实装配集成验证（设备实测，验证设备方案经决策人裁决后执行）、代码取证（真实退出码）。基线：移除加密后的主干（ABI 2.0）。

## 1. 合同先行

- [ ] `am_backend_e` 尾追 `AM_BACKEND_RKNN = 5`（`base.rs` 为生成物——改合同文档后走生成器；`am_sdk_types.h`、`dual-dll-abi-types.md` 枚举段、`dual-dll-abi.md` §3.1 矩阵第六行语义与 H5 r9 候选清单）；旧绑定 invalidArgument 先例口径写明。
- [ ] 硬件报告 schema 追加可选成员 `npu`（厂商/运行库版本/驱动版本/核数），schema 同步。
- [ ] 四个生成器真跑与冻结检查（兼容新增、次版本加一，主基线不动；与 ABI 2.0 同版发布则并入同一次定版）；`check-boundary` 全量盘点登记。

## 2. 引擎与装载实现

- [ ] `engine/` 增 rknn 模块（动态装载 `librknnrt.so`；`AM_SDK_RKNN_DIR`＋`vendor/rknpu/<平台>` 定位）；`ModelEngine::Rknn` 臂与 `model.rs` 各 match 扩臂。
- [ ] Rust 绑定自建（约 20 个主 API；社区 crate 只作参考不作依赖）。
- [ ] 装载链按引擎分叉：绕过 ONNX 专属校验；`rknn_query` IO 契约与档案比对；输出请求浮点（`want_float`，INT8 反量化）；输入侧对调用方一律 float32（张量信息 dtype 恒 0，INT8 转换由运行库完成）；FP16 与 INT8 支持。
- [ ] 运行库版本检测；NPU 驱动版本可读则报、不可读标未知；不匹配（可读且过低）人话报错。
- [ ] 关键路径单测先红后绿：装载成功/损坏文件/版本过旧/IO 契约不匹配。

## 3. 进程级接线

- [ ] 矩阵第六行：按 design「进程级接线」全量特判点清单（九处）逐一扩——含 Rows 数组与 row_count、`0..5`、deps 匹配 `_` 通配臂（先于 hw 臂触发）、hw `_` 通配臂、conflict/loaded 位（`backend != 4`／`backend == 4 || ready`）、note 臂、loaded 登记与分派臂；Windows 第六行语义 hw=0、deps=0、note 平台不支持；单测含通配臂落点断言（防 RKNN 落进 CUDA 语义）。
- [ ] 加速域语义同 backend=4（不占）；`hw_detected` 按 NPU 设备存在性；失败详情通道仿 openvino_load_failure。
- [ ] 硬件报告 `npu` 可选成员组装。
- [ ] 选择校验放宽到 5 与单测更新。

## 分发前置（外部依赖，未授权前不阻塞其余任务）

- [ ] 取得厂商书面授权或法务确认（决策人侧动作，列为本 change 的外部依赖；办理材料由决策人保管，不入库）。
- [ ] 打包脚本与材料锁登记：两份二进制（Linux aarch64 与 Android arm64-v8a）的来源与 SHA-256、许可文本随包条目。
- [ ] 交付说明与许可文本随包；未取得授权前交付状态页标「待授权，未随包」，其余任务照常推进。

## 4. 验证（设备实测，验证设备方案定后执行）

- [ ] 验证设备方案经决策人裁决后执行（平板运行库在只读分区、驱动版本不可读，「放入新版运行库即可验证」不成立——见 design 验证设计）；`rknn_benchmark` 取五条件性能基线。
- [ ] 设备验证第一步：识别库 CPU 推理在该设备先跑通（安卓/设备上 vision CPU 推理零实测证据）；依赖复核：`ldd`/`ldconfig -p` 确认 `librknnrt.so` 在装载域可见并记录版本。
- [ ] FP16 与 INT8 模型各一例：装载→推理→结构化结果全链，与宿主机预生成基准输出容差对照（不依赖设备 CPU 推理线）。
- [ ] 版本过旧/损坏文件负向读数；矩阵第六行与硬件报告 `npu` 成员读数。
- [ ] 既有后端与明文/FILE 回归：读数不变；Windows x64 零变化对照。
- [ ] 安卓线按设备登记实测/未测。

## 5. 文档与记录

- [ ] `sdk/INTEGRATION.md` RKNN 后端接入说明（运行库随包口径：授权或法务确认前候选包不含、标「待授权，未随包」；版本要求、模型转换指引指向 rknn-toolkit2 官方文档）；双语 README、`docs/SUPPORT.md` 矩阵行。
- [ ] CHANGELOG Unreleased（兼容新增，次版本 2.1）；`docs/RELEASE_STATUS.md` 验证登记；关联议题 #41 评论回填读数。
