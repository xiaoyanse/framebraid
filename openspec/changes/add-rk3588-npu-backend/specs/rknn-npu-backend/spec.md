## ADDED Requirements

### Requirement: RKNN 后端枚举与选择

后端枚举 SHALL 尾追 `AM_BACKEND_RKNN = 5`（字符串键 `rknn`，兼容新增）；既有枚举值 0–4 与全部结构布局 SHALL 零变化；旧绑定对未知值 SHALL 按既有口径收到 `sdk.invalidArgument`。有序选择候选集 SHALL 接受 `rknn` 并沿用有序允许列表语义。

#### Scenario: 新旧绑定共存

- **WHEN** 旧绑定（不认识值 5）传入 rknn 候选，或新绑定显式选择 `rknn`
- **THEN** 旧绑定收到 `sdk.invalidArgument` 而非未知崩溃；新绑定按有序允许列表进入装载

### Requirement: RKNN 引擎装载与模型分叉

`backend=5` SHALL 经引擎第三臂装载 `librknnrt.so`（定位经 `AM_SDK_RKNN_DIR` 与 `vendor/rknpu/<平台>` 约定），装载链按引擎分叉、绕过 ONNX 专属校验；`.rknn` 模型的 IO 契约 SHALL 由 `rknn_query` 读出并与档案比对；输出 SHALL 请求浮点、dtype 集不扩；输入侧 SHALL 对调用方一律报告并只接受 float32（张量信息 dtype 恒为 0，量化模型的 INT8 输入不进张量信息取值域，量化转换由厂商运行库按声明的输入类型完成）；首版 SHALL 支持 FP16 与 INT8 模型（INT8 由运行库反量化为浮点输出）。

#### Scenario: FP16 模型全链

- **WHEN** 装载经 rknn-toolkit2 2.5.0 转换的 FP16 `.rknn` 模型并推理
- **THEN** 装载成功、`rknn_query` 读出的 IO 契约与档案比对通过、推理产出结构化结果且与宿主机预生成的基准输出在容差内

#### Scenario: 非法模型文件

- **WHEN** 装载损坏或非 `.rknn` 的文件
- **THEN** 返回人话错误（经既有失败详情通道），不产生未定义行为

### Requirement: 运行库与驱动版本校验

SDK SHALL 检测所装载 `librknnrt.so` 的版本；设备 NPU 驱动版本 SHALL 可读则报、不可读如实标未知（非特权环境常见）；驱动版本可读且低于运行库要求时 SHALL 明确报错——最低版本校验不因不可读而免除，运行库自身装载失败同样映射人话错误。SDK 包 SHALL 随包附带 `librknnrt.so`（取厂商官方发布包的 Linux aarch64 与 Android arm64-v8a 二进制，来源与 SHA-256 按材料锁登记，许可文本随包）；在取得厂商书面授权或法务确认之前，该运行库 SHALL NOT 进入任何发布候选包（交付状态页标「待授权，未随包」）；内核驱动 SHALL NOT 随包（随设备固件）。`.rknn` 模型 SHALL 由模型提供方转换与分发（样例模型不随 SDK 包）。

#### Scenario: 运行库版本过旧

- **WHEN** 设备运行库低于所要求版本线
- **THEN** 装载前给出人话错误（含检测到的版本与要求），不进入推理

### Requirement: 矩阵报告与硬件报告扩展

后端矩阵 SHALL 增第六行：`hw_detected` 按 NPU 设备存在性、`deps_present` 按 `librknnrt.so` 文件存在性、`provider_loadable`/`verified` 仍只反映本进程真实观察；RKNN 行 SHALL 不占 ORT 加速域（同 backend=4 语义）。硬件报告 SHALL 追加可选成员 `npu`（厂商、运行库版本、驱动版本可读则报、核数），老消费者 SHALL 忽略未知成员。能力位 SHALL 不新增。

#### Scenario: 矩阵第六行如实报告

- **WHEN** 在具备 NPU 与运行库的 RK3588 设备上查询后端矩阵
- **THEN** 第六行 `rknn` 的 hw/deps/loadable/verified 各位反映真实观察；加速域语义与 backend=4 一致

#### Scenario: 老消费者读硬件报告

- **WHEN** 只认识旧 schema 的消费者读取含 `npu` 成员的硬件报告
- **THEN** 未知成员被忽略，既有字段语义不变

### Requirement: 保留范围零变化

既有后端（CPU/OpenVINO/CUDA/DirectML/OpenVINO 原生）行为、明文接入、FILE 源 SHALL 零变化；Windows x64 SHALL 零行为变化；前后处理与 profiles 后处理 SHALL 复用现有实现。

#### Scenario: 既有后端回归

- **WHEN** 在加入 RKNN 后端的构建上运行既有后端与明文/FILE 用例
- **THEN** 全部通过且读数不变；Windows x64 零变化对照成立
