# 交付定位与命名定案登记验证记录（2026-12-02）

来源：决策人 2026-12-02 定向——视频 SDK 只交付 DLL，Rust 源码公开仅供参考、不建议直接使用；同日命名定案（Applied Machine Vision / AMV，AM-Capture 与 AM-Vision）。授权范围为仓规与公开文档同步。规则提交 `9218bc5`；文档随本文所在提交。改动性质：规则与文档——Rust 源码、公开接口、C ABI、布局、生成物、制品零变化。

## 结论

- 仓规、公开入口、支持边界、接口设计、两仓维护说明与路线图共 13 个文件口径一致：交付物与对外合同只有两个 DLL（及 C 头文件、Python/C# 绑定与校验清单），Rust 源码仅供参考。
- 旧口径措辞 21 个关键词逐个全仓检索：17 个清零，其余 4 个只剩在「取代说明」「1.0 阶段当时口径」的引用句或与定位无关的既有表述里（位置见下表）。
- 五项静态门禁真实退出码全部为 0。

## 改了什么

| 文件 | 改动 |
| --- | --- |
| `AGENTS.md` | 交付定位、命名定案两条规则；「Rust API/语言封装源码兼容性另行核对」收窄为语言封装；两仓维护口径按过渡方式改写 |
| `README.md`、`README.zh-CN.md` | 首段定位；分发包形态由「git tag 锚点为现役主形态」改为「Release 资产为交付形态、源码仅供参考」；源码构建段导语与语言接入表 Rust 行同步 |
| `sdk/INTEGRATION.md` | 导语定位（Rust 调用类段落标为参考资料）；两种包对照表用途行；自行构建产物定性 |
| `docs/SUPPORT.md` | 支持的交付范围；构建行；「Rust 接口不是兼容合同」 |
| `CONTRIBUTING.md` | 与仓规同句收窄 |
| `docs/RELEASE_CHECKLIST.md` | 双哈希锚点说明去掉「下游 Cargo git 依赖」的框架 |
| `docs/design/dual-dll-abi.md`、`docs/design/dual-dll-sdk.md` | 交付主体口径改为 DLL（取代 2026-10-25「源码 SDK 为交付主体」） |
| `docs/LOCAL_LAYOUT.md`、`docs/SOURCE_MAINTENANCE.md` | 首段定位；Git 依赖交接段限定为仍按该方式接入的下游 |
| `sdk/README.md` | 1.0 阶段技术说明的导语标明当时口径与现行定位 |
| `docs/ROADMAP.md` | 新增「交付定位与命名定案」条目；2026-11-15 条目删去「git tag 锚点维持现役主形态」；登记项移出 crates.io 分发 |
| `CHANGELOG.md` | Unreleased 条目 |

## 旧口径残留核对

方法：`git grep` 对全部受管 Markdown 逐关键词计数，改前取 `9905d36`，改后取文档提交的工作区。

| 关键词 | 改前 | 改后 | 改后命中位置 |
| --- | --- | --- | --- |
| 源码 SDK 为交付主体 | 1 | 2 | 路线图条目与接口设计「交付主体口径」的取代说明句 |
| 现役主形态 | 2 | 1 | 路线图条目的取代说明句 |
| Rust 源码 SDK | 4 | 1 | `sdk/README.md` 导语「1.0 阶段当时的口径」 |
| not a second host runtime | 1 | 1 | 宿主只跑一种运行域的既有表述，与交付定位无关 |
| 其余 17 个 | 各 1～2 | 0 | — |

其余 17 个关键词：交付主体是、交付主体=源码、current primary form、Rust source SDK、Rust API/语言封装、Rust API and wrapper、下游 Cargo git 依赖、不在宿主恢复核心副本、separate delivery option、Four consumption forms、四种消费形态、git tag 锚点维持、until it is enabled, git tag、Local dependencies on、本地依赖（语言接入表 Rust 行）、唯一维护根、sole SDK source repository。

## 门禁读数（主干工作区，重定向后单独取码）

| 门 | 读数 |
| --- | --- |
| `check-boundary.mjs` | 0 |
| `check-doc-coverage.mjs --check` | 0 |
| `check-zero-semantics.mjs --check` | 0 |
| `freeze-abi.mjs --check` | 0（frozen 11） |
| `check-bindings.mjs --check` | 0 |
| `cargo fmt`、clippy、工作区测试 | 不适用（零 Rust 改动、零源码改动） |

行尾：改动的 3 个 CRLF 文件（`CONTRIBUTING.md`、`docs/SUPPORT.md`、`docs/RELEASE_CHECKLIST.md`）保持 CRLF，其余保持 LF。

## 未验与边界

- 只改规则与文档。已发布制品与发布页（v0.8.3、v0.8.4、v0.8.5）不动；下游团队是否按过渡方式复制源码，以各下游自己的流程与回执为准，本文不代表下游已完成任何动作。
- 历史记录不改写：CHANGELOG 定版段、`sdk/RELEASE-NOTES.md`、`docs/RELEASE_STATUS.md` 各版快照、`docs/ROADMAP-PLAN.md` 里的旧口径属当时记录，保留原文。
- `docs/design/dual-dll-sdk.md` 边界 1「AM-RT 静态链接同源 Rust 核心」是首版设计的来源描述，未改；交付定位以边界 2 为准。
- 接入说明里逐条的「Rust 调用方 / Rust 高级调用」技术注记未逐条改写，由导语统一标为参考资料。
- 命名定案落地前的名称查重未做（同日稍后完成，AM-Vision 原样不可启用，见[查重记录](sdk-name-collision-20261202.md)）；DLL 统一版之前公开文档的产品名与文件名保持现状。
- 范围外旧债，只记录：`sdk/README.md` 构建示例仍写旧的仓外输出目录（现行为仓内 `.local/build/current`）；`docs/README.md` 接口参考段的 ABI 现状描述停在 1.6/1.7。

## 证据位置

`.local/evidence/sdk-v085-release-20261202/rules-alignment/`（本地，不入库）：维护前 Git 状态 `00-before.txt`、改前哈希与行尾 `01-pre-edit-hashes.txt`、残留核对 `02-alignment-audit.txt`、`02b-audit-rest.txt`、`04b-keyword-counts.txt`、门禁 `03-gates.txt` 与各门日志、工作区差异 `05-working-diff.patch`、提交前扫描 `06-precommit-scan.txt`。规则文件改前原件：`.local/archive/rules-backup-20261202/AGENTS.md.before-c5a9f907ba09.bak`。
