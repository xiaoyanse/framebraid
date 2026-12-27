# 冻结样本重冻结（detect/classify/segment/obb 四档案）验证记录

日期：2026-12-27。范围：四类 YOLO11 档案 `sampleSha256` 换版（合同 §4.2 换版记录同步）、三个五件测试脚本的配对缺陷修正、来源登记与 ABI 冻结基线轮转 r24→r25。C ABI 签名、布局、枚举、导出面零变化（AM_ABI_VERSION 保持 131075）。

## 一、背景与决定

- 2026-10-25 冻结的四件样本原件（detect/classify/segment/obb）备料目录路径未留档；最早缺席实证 2026-11-16（sdk-fixb-20261116 记录：本机夹具无 classify 冻结样本）。
- 2026-12-27 追查：三盘全盘、回收站、全部本地归档与 git 全历史均无原字节；ultralytics 导出含非确定性元数据（`date` 等），同版本同参数重导出不可复现原字节。
- 产品负责人 2026-12-27 决定：不再追原字节，改用手头真实权重替代件重新冻结。四件替代件与原件同为 ultralytics 8.4.163 同参数导出，字节差异来自导出元数据（§4.2 冻结导出参数合同逐项一致）。

## 二、替代件出身与形态对照

| 档案 | 替代件出身 | SHA-256（新冻结值） | 形态对照 |
| --- | --- | --- | --- |
| detect-yolo11n-nms-v1 | 2026-11-18 自 AM-RT 交接 `.pt` 重导出，`sdk-models-default-v1` 发布组包 provenance 全链登记 | `72df2d565d3b87e5b2a70d0db38cb2ba337ab09bfc8745d53b7b75a45eb82c3e` | 输入 `images` f32 [1,3,640,640]、输出 `output0` f32 [1,84,8400]、opset 17、无内置 NMS，与档案合同逐项一致 |
| classify-yolo11n-prob-v1 | 2026-11-19 自官方 `.pt`（上游哈希实测登记）重导出 | `f09e6d9a5aa89888b3a5689fbcfb919480c0d8853d66432b7b61d2ff6ee571da` | 输入 f32 [1,3,224,224]、输出 f32 [1,1000]、图内 Softmax 节点实证（概率直出），一致 |
| segment-yolo11n-nms-v1 | 同 classify 批 | `af5d7a2071055ec4d18ed6dce233b5bbd6e98772b7308eeeec85b84b9143a557` | 检测头 [1,116,8400] + 原型 [1,32,160,160]，一致 |
| obb-yolo11n-nms-v1 | 同 classify 批 | `29e5c9296e6059b0dfb2996e712ae2c3e646051ab298cac95154d4bed2428625` | 输出 [1,20,8400]（4 box+1 角度+15 类）、无内置 NMS，一致 |

四件均为 ultralytics 8.4.163 / opset 17 / batch=1（静态）/ dynamic=False / simplify=False / f32；imgsz：detect/segment/obb=640、classify=224；模型内嵌 AGPL-3.0 许可声明（许可事实随样本进仓批登记）。形态对照手段：onnx 库实读计算图（输入/输出名、dtype、shape、opset、节点构成）。与原件的形态等价性无法直接证明（原件灭失），由「与合同一致 + 参考输出链自洽」间接支撑，见第三节。

## 三、实装载与推理、参考输出链自洽

- 实装载与推理：v0.13.1 正式发布双 DLL（Windows x64）+ ONNX Runtime CPU 档运行库（1.24 线），五件样本经 C 导出函数全路径逐件装载（返回码 0）、按档案推理成功、输出形状与合同一致、数值有限、两次推理逐位一致（4×4 合成 PNG 输入，只证装载/形状/有限性/确定性）。
- 参考输出容差对照（全链）：`scripts/sdk/reference-check.py` 对照五份入库参考输出（`crates/vision/resources/reference/`，2026-11-19 经独立参考实现交叉确认生成）与本次 v0.13.1 DLL 真实推理输出：**ALL-PASS**——detect/segment 框几何与置信度在容差内（segment 掩膜 SHA 逐位相等，严于 IoU≥0.95）；classify top-1 一致、概率差在 1e-3 内；obb 168/168 实例配对，顶点差 ≤0.0001 px、角度差 0.0°，无未配实例。
- **自洽结论**：五份参考输出的 `generated.weights.sha256` 本就绑定上述替代件值（2026-11-19 生成入库）；本次换版后 `profiles.json` 冻结值、参考输出证据链与实际推理三方一致——比换版前（冻结值指向已灭失原件、与参考输出链不一致）更强。
- SDK 装载路径不核对 `sampleSha256`（哈希断言只存在于测试脚本层）；装载校验范围见 `crates/vision/src/sdk/model.rs` 与 `crates/vision/src/profiles/`。

## 四、测试脚本配对缺陷修正（存量缺陷，随本批修正）

三个五件脚本原先以 `zip(档案表全量条目, 五个文件名)` 顺序配对，而档案表现有 9 条（其中 4 条 `sampleSha256="ignore"` 的开放词汇/文本塔条目），第三对起断言必败；五件路径此前因样本缺席从未实跑，缺陷未暴露。修正：三个脚本统一改为先过滤 `sampleSha256=="ignore"` 条目再与文件名列表配对（档案表非 ignore 条目顺序 pose→detect→classify→segment→obb 与文件名列表一一对应）；哈希断言本身一字未改。

改前红/改后绿（同一模型目录五件真实样本，真实退出码）：

| 脚本 | 改前（红） | 改后（绿） |
| --- | --- | --- |
| `test-inference.py` | exit 1，`basic` 第 49 行哈希断言失败（第 3 对起 `sha256=="ignore"` 必败） | 五件配对段全绿；后续 `pressure` 段失败，为与本批无关的预存问题（见第六节） |
| `test-tensors.py` | exit 1，`profiles` 第 200 行哈希断言失败 | exit 0（全脚本） |
| `test-batch.py` | exit 1，`profile_images` 第 337 行以开放词汇档案装分类样本，`vision.formatIncompatible`（1001） | exit 0（全脚本，含五件档案批推理段） |
| `test-batch.py --raw-only` | exit 0（对照臂，证明失败仅在配对段） | — |

## 五、换了哪些值与登记链

- `crates/vision/resources/profiles.json`：四处 `sampleSha256`（pose 原件存活不动）。旧值→新值对照见 §4.2 换版记录表；旧值仅在换版记录留档，机器可读现行值以 profiles.json 为准。
- `docs/design/dual-dll-abi.md` §4.2：新增换版记录（旧四值留档、原因与最早缺席证据日期、决定、替代件出身、自洽证据、本记录链接）。
- `sdk-source-revisions.json`：profiles.json 条目按既有格式续写（`previousSha256` 保持原始提取清单指纹不变，`sha256` 更新为新文件哈希，`reason` 末尾续写换版事由并附 prior approved SHA-256）。
- ABI 冻结基线：`sdk/abi/freeze-v1.json` 经 `scripts/sdk/freeze-abi.mjs` 重新生成（不手改生成物），id `am-sdk-cabi-2.3-load-options-r24`→`am-sdk-cabi-2.3-load-options-r25`，`previousFreezeSha256` 指向新归档 `sdk/abi/history/freeze-v2.3-r24.json`（r24 版字节副本），abiVersion 131075 不变。
- `CHANGELOG.md` Unreleased：登记本批（样本重冻结与测试配对修正；不改接口、不改运行时行为）。

## 六、检查与门（真实退出码）

| 检查 | 结果 |
| --- | --- |
| `node scripts/sdk/check-boundary.mjs` | exit 0（340 个受控源文件、14 项既有豁免） |
| `node scripts/sdk/freeze-abi.mjs --check` | exit 0（r25，11 工件） |
| `generate-abi` / `generate-rust-abi` / `generate-python-abi`（--check） | 均 exit 0 |
| `check-bindings` / `check-doc-coverage` / `check-zero-semantics`（--check） | 均 exit 0 |
| `generate-csharp-types.py --check` | exit 0 |
| 五件真实样本 + 三个测试脚本 | 见第四节 |
| 参考输出容差对照 `reference-check.py` | exit 0，ALL-PASS |
| 仓内 Rust 源码 | 零改动（fmt/clippy/test 不适用；profiles 注册表单测对 64 位长度断言在换版后仍成立） |

## 七、未验项与诚实边界

- `test-inference.py` 全量在五件段之后新增暴露一个**预存失败**：`pressure` 段（实时策略队列满预期）断言 `rejected > 0` 不成立（两轮复现，v0.13.1 正式 DLL + CPU 运行库）。该段写死档案 id、与配对修正无关，此前因五件段先红而不可达；归独立缺陷另行诊断，不在本批范围。
- 与原件的形态等价性无法直接证明（原件灭失）；由合同一致性 + 参考输出链自洽间接支撑，作为登记边界。
- 参考 `.pt` 的上游哈希对账以实测值登记（上游无公布 SHA 可查）；「官方权重」属性依据导出脚本与追查记录登记，未做独立上游验证。
- 本记录验证载体为 Windows x64 CPU 单平台；其他平台与硬件后端不在本批范围（样本文件进仓批另行核对打包清单）。
- 四件替代件 ONNX 元数据 `date` 字段随导出时间变化，属导出非确定性的既知来源（§4.2 换版记录），不作复现要求。
