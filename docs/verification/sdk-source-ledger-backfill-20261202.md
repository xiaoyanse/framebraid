# 来源指纹补登记与门禁补齐验证记录（2026-12-02）

来源：主干三项预存门禁红（来源指纹、许可清单、文档符号覆盖）补齐；核查中发现 v0.8.4 发版门另有两项假绿。登记提交 `e1dbae8`；接入文档与勘误随本文所在提交。改动性质：登记与文档——Rust 源码、公开接口、C ABI、布局、生成物、制品零变化。

## 结论

- 主干三项全绿（真实退出码）：check-boundary 0（312 受控源 / 13 豁免）、许可清单 0、check-doc-coverage 0。
- v0.8.4 发版门（2026-11-21）除已勘误的 clippy 外，boundary 与 doc-coverage 两项也是假绿：标签树实测两项不过；v0.8.3、v0.8.5 标签树对照两项均过。缺口只在主干补齐，标签不改写。
- 补登记只绑定来源提交与当前指纹，内容评审以原批次记录为准，不构成新评审。

## 补前状态（主干 `b2f6360`）

| 项 | 读数 |
| --- | --- |
| check-boundary | 1：首报 `crates/vision-ffi/src/inference/ai_photos_tests.rs` 未登记 |
| 全量盘点 | 306 个已登记受控源中 28 个指纹不符；受控目录另有 6 个源文件未登记（2 个正式源码 + 4 个测试源） |
| 许可清单 | 0（已随 `98f1967` 同步） |
| check-doc-coverage | 1：`UNMENTIONED amc_frame_encode_gpu` |

check-boundary 一次只报第一个问题（先指纹后覆盖），以上范围由只读盘点脚本全量列出。

## 补登记内容

| 类别 | 数量 | 处理 |
| --- | --- | --- |
| 指纹漂移的已登记条目 | 28 | `sha256` 更新为当前文件指纹；原因后追加登记注记，写明来源提交 |
| 新建未入账——正式源码 | 2 | `crates/camera-ffi/src/encode/frame_gpu.rs`（`2669c8e` 新建）、`crates/vision/src/gpu/filter.rs`（`2fd836e` 新建、`2669c8e` 续改一行）；新条目 `previousSha256: null` |
| 新建未入账——测试源 | 4 | `encode/frame_gpu/tests.rs`、`inference/resident_tests.rs`、`inference/resident_e2e_tests.rs`、`inference/ai_photos_tests.rs` |
| 豁免表 | 13 | 维持既有裁决，不动 |

来源核对（只读脚本）：28 条注记所列提交逐条与文件历史回溯比对——先找出「基线指纹」对应哪次提交之前的文件内容，其后的提交即漏登记范围；28/28 一致。其中 5 个文件（`gpu/e2e_tests.rs`、`gpu/mod.rs`、`gpu/pipeline/roi_prototype.rs`、`gpu/pipeline/snapshot.rs`、`gpu/uv_truth_tests.rs`）的 `c75e92b` 版本当时已登记，只有 `2fd836e` 的改动漏登；其余 23 个的登记指纹一直停在 v0.8.3 时的内容，之后的改动（`2fd836e`、`2669c8e`、`9edde42`、`4b8fcc3`、`0b8b0c5`）全部漏登。

差异核对（只读脚本）：登记表相对 `b2f6360` 的差异恰为上述 28 改 + 6 增，306 → 312 条；其余条目逐字段不变、顶层字段不变、无重复路径。

## 门禁读数（主干工作区，重定向后单独取码）

| 门 | 补前 | 补后 |
| --- | --- | --- |
| check-boundary | 1 | 0（checkedSourceFiles 312、coverageExemptions 13、businessDependencies 0、externalLocalPaths 0） |
| 指纹漂移盘点 | 28（306 中） | 0（312 中） |
| 未登记受控文件 | 6 | 0（受控文件 321 = 312 + 13 豁免） |
| `collect-rust-licenses.py --check` | 0 | 0（149 包） |
| `check-doc-coverage.mjs --check` | 1 | 0 |
| `check-zero-semantics.mjs --check` / `freeze-abi.mjs --check` / `check-bindings.mjs --check` / `cargo fmt --all -- --check` | — | 0 / 0（frozen 11）/ 0 / 0 |
| clippy、工作区测试 | 未复跑 | 未复跑（零源码改动；最近读数见 [执行池修复记录](sdk-executor-lost-wakeup-20261202.md)与 U3-C 批记录） |

文档符号覆盖转绿的两个来源：接入说明新增 `amc_frame_encode_gpu` 小节；双语 README 状态段同时写入该符号。

## v0.8.4 标签树复核

方法：`git archive <标签>` 整树导出到仓内 `.local/tests` 临时目录（非工作树，用后删除），在各导出树内以**树内脚本**运行静态门禁，重定向后单独取码；v0.8.3、v0.8.5 为方法对照。

| 标签树 | check-boundary | 指纹不符 / 未登记 | check-doc-coverage | check-zero-semantics | freeze-abi --check |
| --- | --- | --- | --- | --- | --- |
| v0.8.3 | 0 | 0 / 0（305 登记） | 未跑 | 未跑 | 未跑 |
| v0.8.4 | 1 | 24 / 3（306 登记） | 1（`UNMENTIONED amc_frame_encode_gpu`） | 0 | 0 |
| v0.8.5 | 0 | 0 / 0（305 登记） | 0 | 0 | 0 |

成因与含义：2026-11-21 的 v0.8.4 门禁日志里，boundary 一节留着脚本报错的尾巴、doc-coverage 一节打印了两条未提及符号，却都记成 0——与 clippy 一项同一成因（门禁脚本经管道取到的是 tail 的退出码）。v0.8.4 的 3 个未登记源文件是 `inference/resident_tests.rs`、`inference/resident_e2e_tests.rs`、`gpu/filter.rs`；`amc_frame_encode_gpu` 在 v0.8.4 只有公开头声明、没有实现（U3-C `2669c8e` 在定版之后才落主干，发布页"如实边界"已列"U3-C 不在本版"），接入文档也未提该符号。标签不改写，主干已补齐。

## 未验与边界

- 补登记不是对这批源码内容的新评审。
- clippy、工作区测试本次未复跑。
- v0.8.4 发布页（GitHub）未声称 boundary 通过，无需更正。其功能列表与"如实边界"并存的问题经决策人 2026-12-02 裁定补澄清：发布页末尾追加一行（`amc_frame_encode_gpu` 在 v0.8.4 只有公开头声明、未含实现，请勿在 v0.8.4 上调用），改后回读核对——标签、标题、发布时间、附件数不变，原有正文逐字节一致；证据 `release-before.json`、`release-after.json`、`release-verify.txt`。

## 证据位置

`.local/evidence/sdk-v085-release-20261202/main-ledger-registration/`（本地，不入库）：登记提交后的读数 `boundary-2.txt`、`drift-2.txt`、`unregistered-2.{json,txt}`、`ledger-note-audit-2.{json,txt}`、`ledger-diff-audit.txt`、`licenses-2.txt`；接入文档补节后的终读数 `final-{boundary,doccov,zero,freeze,bindings,fmt,licenses}.txt`（七门全部 0）；补前读数 `main-doccov.txt`；标签树复核 `probe-boundary-v0.8.{3,4,5}.txt`、`probe-drift-*.json`、`probe-unregistered-*.json`、`probe2-*-v0.8.{4,5}.txt`；发布页原文 `gh-release-v0.8.4-body.txt`；v0.8.4 内容事实 `v084-content-facts.txt`。只读盘点脚本在上一级目录：`ledger-note-audit.mjs`、`ledger-diff-audit.mjs`、`list-fingerprint-drift.mjs`、`list-unregistered-controlled.mjs`。2026-11-21 门禁日志：`.local/evidence/g2-20261121/v084-gates.txt`。
