# vision-profile-configuration Specification

## Purpose
视觉模型档案的按实例配置：ONNX 模型经元数据携带既有档案的四项配置与指纹，PROFILE 加载时校验并冻结， RAW 路径与固定档案行为保持不变。

## Requirements

### Requirement: 现有档案接受模型级配置

SDK SHALL 在显式选择固定视觉档案时读取 ONNX 模型内的四项受控配置，验证指纹、模型 I/O 和解码器约定，并将生效配置冻结在该模型实例。

#### Scenario: 同家族的三类检测模型

- **WHEN** 调用方选定内置检测档案，并加载带匹配指纹、三类名称及合法非默认尺寸的同家族模型
- **THEN** 图像推理使用冻结尺寸，交付对应 class_id、名称和结构化检测框

#### Scenario: 置信默认值和显式覆盖

- **WHEN** 模型配置含置信度，调用方分别传空参数及显式阈值
- **THEN** 空参数使用模型默认值，显式阈值优先，结果所有权遵守原合同

### Requirement: 不支持形态与既有路径保留

SDK SHALL 拒绝不支持的配置，返回既有不支持码和可区分的诊断。固定档案、RAW 语义及公开 C ABI SHALL 保持兼容。

#### Scenario: 关键点定义或冻结配置不匹配

- **WHEN** 模型 I/O 不符合选定档案，或者配置字段、重复键、指纹不符合规则
- **THEN** PROFILE 加载返回 `vision.profileUnsupported`，不发布模型句柄，也不自动切换 RAW

#### Scenario: 既有模型和显式 RAW

- **WHEN** 调用方加载未配置的固定档案，或显式选择 RAW
- **THEN** 沿用原来的校验、推理和结果合同，RAW 忽略本配置
