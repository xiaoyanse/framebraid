# 完整候选打包验证（2026-12-08，#48 请求二收口）

OpenSpec change `remove-encrypted-input` 请求二「交付候选打包验证」的复跑验证记录。分支 `pm/complete-candidate-packaging`：自主干 `d0870b9` 切出；执行中途该分支被快进合入当时 origin/main（`d0870b9`→`da608cdd`，含请求 #57 Jetson CUDA 合并），本批未提交改动完好保留，打包运行与门禁读数均绑定当前提交 `da608cdd`（manifest `source.commit` 如实记录、`source.dirty=true` 反映本批未提交改动）。执行代理 tb18b；全部命令输出落本机留档 `.local/tests/tb18b-20261208-071453/`，每条命令重定向后单独取真实退出码。

## 1. 改动清单（对任务条目）

| 任务条目 | 落地 |
| --- | --- |
| 缺口②（②-A） | 从在档 cp312 wheel 解出 capi 三件建 `.local/runtimes/ort-cpu-124-cp312/`（仓内忽略目录，不入库）；解包来源 wheel 整包 SHA-256＝锁值 `f186335a…`，`onnxruntime.dll`＝`66e62f7b…`（逐件核，见第 2 节）。`ort-ov-124-final` 未动 |
| 缺口①（①-C） | `sdk/third-party/materials-lock.json` 三条 DML binaries 加 `"packagingScope": "verification-only"`（哈希零改动）；`scripts/sdk/third-party-materials.mjs` 对账循环对带该字段的条目不强制实件，改为把「候选包未含 <组> 组（验证专用登记）」写入 gaps（同组去重，经新增 `advisoryGaps` 通道返回）；字段只认枚举值 `verification-only`，缺省（无字段）仍强制，未知值直接拒绝 |
| status 判定配套 | `scripts/sdk/package-delivery.mjs` 的 `licensing.status` 由 `gaps.length` 改为按「材料缺口数」（gaps 减 advisoryGaps）判定——验证专用注记与源码闭包注记不降级材料状态。此为判据「status=materials-present-review-required 且 gaps 含验证专用注记」的必要配套（原实现对默认锁恒判 incomplete），随 ①-C 一并登记 |
| 失效引用修复 | `package-delivery.mjs` 两处：`source/README.md` 源码指引改指 Git 仓库交付（来源提交见 manifest `source.commit`）＋ manifest 删除 `sourceSdk.exportCommand` 字段（引用不存在的 `scripts/sdk/export-source.mjs`，仓内无任何消费方）；`sdk/runtime/README.md:57` 同类引用按主线程追加指示同口径修复；另修复执行中新暴露的第三处——无 build-record 时打包器硬拷三份 2026-10-25/26 历史验证记录，三份在当前主干均不存在（清理时归档至 `.local/archive/am-rt-sdk-delivery/dual-sdk-*-20261026*/`），拷贝块删除，包内容相应少三份历史记录文件 |
| 校验器测试 | 新增 `scripts/sdk/third-party-materials.test.mjs` 三例：verification-only 条目跳过实件对账且注记入 gaps（同组去重）、未知 packagingScope 值拒绝、缺省条目仍强制实件。既有覆盖该入口的测试原无（仅 package-paths 边界两例），无需改写，随批全跑通过 |
| 登记 | 本记录、`runtime-encode-rebuild-20261207.md` §4 结论指向、`remove-encrypted-input/tasks.md` §6 勾选、CHANGELOG Unreleased（Refs #48）、RELEASE_STATUS 运行库重出登记段、`sdk/third-party/README.md` 与 `docs/RUNTIME-LICENSING.md` 锁结构口径、#48 收口评论稿（本机 `.local/handoff/takeover-20261206/drafts/comment-48-closeout.md`，只出稿不发） |

## 2. 输入对账（全部本机在档，零下载）

| 输入 | 来源 | 对账 |
| --- | --- | --- |
| cp312 wheel | `.local/archive/am-rt-sdk-delivery/third-party-20261026/` | 整包 `f186335a9c9b…`＝锁 artifact `ort-wheel`；capi 三件解至 `.local/runtimes/ort-cpu-124-cp312/`：`onnxruntime.dll` `66e62f7b…`＝锁值、`onnxruntime_providers_openvino.dll` `85bddbff…`、`onnxruntime_providers_shared.dll` `5cb1ffe3…` |
| DML wheel | `.local/tmp/dml-wheel/` | `2f1031cb…`＝锁 artifact `ort-dml-wheel` |
| FFmpeg 归档 zip / 源码包 / 构建配方 | 同 third-party-20261026 归档 | `cf0a33cd…` / `5a106344…` / `9ee4b55c…` 全＝锁 artifacts |
| 外部 TPN | 同归档 `texts/onnxruntime/ThirdPartyNotices.txt` | `fb0af774…`＝锁 texts |
| 锁内非 external 许可文本 ×4 | 受控 `sdk/third-party/` | `c250d627…`/`da7eabb7…`/`8ceb4b9e…`/`e6dc72d5…` 全＝锁 texts |
| SDK 双 DLL | `verified-release/`（tb11 受验对，SHA256SUMS 在档） | `20b7e230…`/`ffaea7f5…`；只读未改，打包用拷贝 |

Staging 偏离（均如实登记，主线程可另行裁决）：

1. **--dll-dir 用 staging 目录而非 verified-release 直指**：打包器要求 dll-dir 内含 `am_camera.dll.lib`/`am_vision.dll.lib` 导入库（`package-delivery.mjs` 拷入 `lib/win-x64/`），verified-release 只有 DLL/PDB；原始构建（`pm-remove-encrypted` 工作树）已回收，同构建 .lib 全机无存档。处理：DLL 从 verified-release 拷贝（哈希复验＝受验对），.lib 由受验 DLL 导出表再生——`pe_exports.py` 有预存布局 bug（导出目录按 44 字节解，名称表 RVA 取到序号表），本批用内联 40 字节正确布局取导出（am_camera 104、am_vision 67，全 ASCII），llvm-dlltool 生成导入库后 llvm-nm 对账符号集逐名相等（104/67），再哈希入 staging。再生的 .lib 字节与 cargo 原生导入库不同（函数符号集一致）；若不接受再生件，可改由 ec8556e 重出库对后复跑（另行编译，超出本单）。
2. **--materials-dir 用 staging 目录而非归档目录直指**：锁五工件中 DML wheel（`ort-dml-wheel`）不在 `.local/archive/am-rt-sdk-delivery/third-party-20261026/`（调研报告 §6「五工件本机全在档」为跨目录合计，单目录不成立），直指会登记「第三方原始工件缺失」缺口、违反判据三。staging 目录＝归档四工件＋TPN 拷贝＋在档 DML wheel 拷贝，逐件哈希对锁后使用；归档目录未改动。
3. **验证专用豁免机制的 status 配套**（见第 1 节）与**第三处失效引用**（见第 1 节）为执行中定性后按判据必要配套修复，非任务书预先列明。

## 3. 命令与真实退出码（日志在 `.local/tests/tb18b-20261208-071453/`）

```
node scripts/sdk/package-delivery.mjs \
  --dll-dir <evidence>/dll-stage \
  --ffmpeg-dir E:/dev/01-active/014-framebraid/.local/runtimes/ffmpeg-win-x64-encode-20261207/runtime \
  --ort-dir E:/dev/01-active/014-framebraid/.local/runtimes/ort-cpu-124-cp312 \
  --materials-dir E:/dev/01-active/014-framebraid/.local/tests/tb18b-20261208-071453/materials-stage \
  --output <工作树>/.local/tests/tb18b-20261208-071453/package
```

真实退出码 **0**（`package-exit2.txt`；首跑退出码 1，定性为第三处失效引用后修复复跑，`package-exit.txt`）。产物 92 文件，manifest SHA-256 `25f94b74e8265597a07f57cebe78c52fcc7ed51471c395d38b07634a6a2563e7`。

## 4. 判据对表（调研报告 §8 五条）

| 条目 | 读数 | 判定 |
| --- | --- | --- |
| 打包退出码 | 0（独立取码） | 过 |
| manifest `runtime/onnxruntime-cpu/onnxruntime.dll` | `66e62f7b…`（16,161,648 字节）＝锁值 | 过 |
| `licensing.gaps` | 恰两条注记：「候选包未含 onnxruntime-directml 组（验证专用登记）」＋「FFmpeg 静态集成第三方组件的完整源码及声明未闭合…」；无许可文本缺口、无工件缺口（五工件 verifiedArtifacts 齐） | 过 |
| FFmpeg 六件哈希 | avcodec/avformat/avutil/swscale/swresample/`libx264-165.dll` 六件与材料锁（2026-12-07 重出值）逐一相等 | 过 |
| `licensing.status` | `materials-present-review-required`；`distributionApproved=false`（口径不变）；`acceleratedProviders=separate-package-not-included`（包形态未动） | 过 |
| 语法自检 | `node --check` 两脚本各 0 | 过 |
| 校验器测试 | `node --test`（新三例＋package-paths 两例＋build-record 套件）0，12 例 11 过 1 平台跳过 0 失败 | 过 |
| `check-boundary` | 0（`da608cdd` 上 324 受控源文件、13 项豁免） | 过 |
| `freeze-abi.mjs --check` | 0（11 工件零漂移） | 过 |

manifest 旁证读数：SDK 双 DLL＝受验对哈希 `20b7e230…`/`ffaea7f5…`；导入库（再生件）`fc8483e5…`/`618c0440…`；`vcRuntime.packaged=false`。

## 5. 受控源指纹盘点

`sdk-source-manifest.json` 为历史提取指纹（按仓规不覆盖）：`scripts/sdk/third-party-materials.mjs` 登记值 `a2589a85…`（6,385 字节）→ 本批工作树实测 `d44d8bd5…`（169 行）；`scripts/sdk/package-delivery.mjs` 登记值 `f435a633…`（24,260 字节）→ 实测 `d64ae314…`（582 行）。`sdk-source-revisions.json` 修订登记机制按校验器只收 `crates/**` 路径，scripts 漂移不可登记于此；`check-boundary` 对 crates/** 全量核过（324 文件 0）。新增 `third-party-materials.test.mjs` 不在受控清单语义内（清单不含该文件），无登记义务。

## 6. 待主线程裁决与未决项

1. **再生的导入库**：候选包 `lib/win-x64/*.lib` 为受验 DLL 导出表再生件（符号集逐名相等、字节与 cargo 原生导入库不同）。接受即本批闭环；不接受则需 ec8556e 重出库对后复跑（另行编译）。
2. **--dll-dir/--materials-dir 走 staging**：偏离任务书字面（verified-release 只读直指、归档目录直指），原因与对账见第 2 节；verified-release 与归档目录字节未动。
3. **licensing.status 判定口径**：改为「建议性注记不降级、材料缺口才 incomplete」，与判据五绑定的必要改动，随本批评审。
4. `sdk/runtime/README.md` 第 57、59 行失效引用已按主线程追加指示随批修复（57 行 `export-source.mjs` 改现行说法；59 行对已归档验证记录的引用改为归档去向＋现行两条验证记录指向；仓内 Markdown 链接检查该文件 0 断链；第 3 行「独立构建无需 export-source」为否定句表述、仍属实，保留）。
5. 工作树分支执行中途被快进至 `da608cdd`（他线合入 origin/main 所致），本批改动经 diff 审计逐行完好；提交与推送归落地员。
6. 本机 `.local/tests/tb18b-20261208-071453/`（证据＋staging 约 300MB）与 `.local/runtimes/ort-cpu-124-cp312/` 按 tb 先例留档，回收裁决归主线程；候选包输出在工作树 `.local/tests/tb18b-20261208-071453/package`。
