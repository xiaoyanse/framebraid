# H264 订阅终态读数验证记录（h264-subscribe-terminal，2026-12-09）

> 议题 #68 后半：H264 订阅入口对外暴露带类型的会话终态。含 2026-12-09 下游意见增补批（403 边界入文档、读数稳定性单测、订阅前终态不暴露边界）。

## 1. 受验对象与环境

- 分支 `pm/h264-subscribe-auth-terminal`（基线主干 `f1fbb47`），工作树 `.local/worktrees/h264-terminal`，实现提交 `71d8a83d0dcca7490acfd4c21ad4907b39a1a7db`。
- 变更：`crates/am-camera/src/media/h264/session.rs`（`DenyReason` 派生行＋两处模块声明＋`AuthFailed` 文档补 403 边界句，822→826 行——首批净增 3 行，增补批按裁决加 1 行文档）、新文件 `session/terminal.rs`（入口本体，16 行）、`session/terminal_tests.rs`（七条单测，107 行）、`media/fake_rtsp_tests.rs`（端到端用例，242→288 行）、`sdk-source-revisions.json`（指纹登记）。`H264Message` 各变体、关闭码与原因串、`subscribe()` 的 `Err` 取值集合、重试与退避逻辑、`camera-ffi`、C 合同与生成物均未触碰；`DenyReason` 无新增变体。
- 编译目录：工作树自有 `.local/build/current`（冷编译属预期）。运行库 `.local/runtimes/ffmpeg-win-x64-encode-20261207/runtime`（Windows 编码档），端到端经 `AM_RT_FFMPEG_DIR` 注入，直接 cargo。
- 所有退出码为命令重定向落日志后单独 `echo $?` 实取，非管道吃码。日志留档工作树 `.local/tests/h264-terminal-*.log`（红/绿/绿2/绿3/端到端×2/clippy×2/boundary×2）。

## 2. 先红后绿与七条单测（验收判据 1＋下游增补②）

- 红：新增 `session/terminal_tests.rs`（入口未实现）后 `cargo test -p am-camera --lib` 退出码 **101**，5 处 `error[E0599]: no method named terminal found for struct session::H264Subscription`。日志 `.local/tests/h264-terminal-red.log`。
- 绿（首批）：同命令退出码 **0**，`118 passed; 0 failed; 27 ignored`。四条基础用例：
  - `terminal_is_none_before_terminal_state`：未终态 `None`；
  - `auth_terminal_reads_typed_and_pushes_closed_message`：`mark_terminal(.., AuthFailed)` 后 `terminal() == Some(AuthFailed)` 且订阅队列收到 `Closed(1008, "media.sourceAuthFailed")`；
  - `codec_terminal_reads_detected_codec`：编码终态 `Some(CodecNotSupported("mpeg4"))`；
  - `normal_stop_stream_keeps_terminal_none`：正常停流 `Closed(1001, "media.sourceStopped")` 后仍 `None`。
- 增补批三条（下游保证钉值，均不起拉流线程）：
  - `terminal_readable_and_stable_after_auth_close_drained`：认证终态口径，`recv()` 排空到 `None` 后连续两次 `terminal()` 均 `Some(AuthFailed)`；
  - `terminal_none_after_normal_stop_drained`：正常停流口径，排空后两次读均 `None`；
  - `old_handle_keeps_terminal_after_worker_teardown`：以 `SessionWorker` 真实析构模拟线程退出清理（置 stop、清就绪、清配置与缓存，用例内断言清理已发生），旧句柄 `terminal()` 仍 `Some(AuthFailed)`——旧句柄读数不随会话状态变化。
  - 「重新订阅得到新核心」变体未做：`ensure_session` 建新核心必然 spawn 真实拉流线程（session.rs spawn 段），按裁决不起线程的用例只做上面三条；该保证的线程路径由既有 `budget_tests::stopped_but_live_core_is_not_replaced`（反向）与端到端覆盖。
- 增补批后全量：`121 passed; 0 failed; 28 ignored`（绿3）。单测为 `session` 子模块，直接构造 `H264Subscription`／`SessionCore` 并调用私有 `mark_terminal`／`SessionWorker`，产品代码无测试锚点。

## 3. 端到端（验收判据 2；真实运行库）

- 用例 `hub_subscribe_surfaces_auth_terminal_after_closed_message`（`fake_rtsp_tests.rs`，`#[tokio::test]`＋`#[ignore = "需要显式FFmpeg运行库（AM_RT_FFMPEG_DIR）"]` 口径与既有假相机用例一致）：`Script::ExpireAfterPlay` 假相机（首连接放行出帧约 1.2s 后断连，后续连接恒 401）→ `H264Hub::subscribe` 重试至就绪取得订阅句柄 → 断连退避后重连遇 401 认证终态 → 在订队列收到 `Closed(1008, "media.sourceAuthFailed")` → 断言 `terminal() == Some(DenyReason::AuthFailed)`。
- 结果（两轮同绿）：退出码 **0**，`1 passed; 0 failed`（首轮 2.96s、复跑 2.94s）。日志 `.local/tests/h264-terminal-e2e.log`、`-e2e2.log`（含「Failed reading RTSP data: End of file」→重连「method OPTIONS failed: 401」链路）。
- 口径说明（已裁决成立，留档）：任务书原文「错误密码脚本 → H264Hub::subscribe」若按订阅 URL 直接带错误密码实施，`subscribe()` 因配置未发布恒返回 `NotReady`（config 门先于客户端插入），订阅句柄无法建立、`Closed(1008)` 无投递对象（session.rs `subscribe()` config 检查与 `mark_terminal()` 仅对在订客户端投递）。故按同一断言链路改用假相机 `ExpireAfterPlay` 脚本（首连正确凭据放行、重连恒 401＝后续连接错误密码），在订客户端真实收到 `Closed(1008, "media.sourceAuthFailed")` 后断言终态，非空保证（终态先登记后投递）由此实证。

## 4. 边界与 403 落点（下游增补①③）

- `terminal()` 方法文档（`session/terminal.rs`）：补「仅 401 等价类计终态；403 不判终态按既有退避重试、本入口保持 `None`（403 计终态的开关在 C 接口 `auth_guard`）」与「订阅建立前发生的认证终态不经本入口暴露：`subscribe()` 持续返回未就绪，每次订阅都会重新尝试（既有行为）」。
- `DenyReason::AuthFailed` 文档注释（`session.rs`）：补「仅 401 等价类计终态；403 不判终态按退避重试，403 计终态的开关在 C 接口 `auth_guard`」。
- 未加 `DenyReason` 新变体：本路径 403 从不判终态，新变体为永不返回的死变体且破坏宿主穷尽匹配（裁决）。
- CHANGELOG 草稿与验证记录均已写入上述两条边界；`sdk/INTEGRATION.md` 与 `docs/SUPPORT.md` 补句草稿同步带上 403 边界。

## 5. 门禁与登记（验收判据 3、4）

| 命令 | 退出码 | 备注 |
| --- | --- | --- |
| `cargo test -p am-camera --lib`（红，入口未实现） | 101 | 5 处 E0599，预期红 |
| 同命令（首批实现后） | 0 | 118 passed; 0 failed; 27 ignored |
| 同命令（rustfmt＋e2e 并入后复跑） | 0 | 118 passed; 0 failed; 28 ignored |
| 同命令（增补批后，绿3） | 0 | 121 passed; 0 failed; 28 ignored |
| `AM_RT_FFMPEG_DIR=… cargo test -p am-camera --lib hub_subscribe_surfaces_auth_terminal_after_closed_message -- --ignored` | 0 | 首轮与增补批后复跑均 1 passed |
| `cargo clippy -p am-camera --all-targets`（两轮） | 0 | 均零告警 |
| `rustfmt --edition 2021`（两轮，各自触碰文件） | 0 | 已格式化 |
| `node scripts/sdk/check-boundary.mjs` | 0 | 首次 1（前指纹须取原始提取清单口径，修正后 0）；指纹同步后复跑 0，checkedSourceFiles=335 |

独立复跑读数：静态十门含许可清单、fmt、clippy（`-D warnings`）、库测试 121 过/0 败/28 忽略、定向端到端 1 过，退出码全 0，证据 `.local/evidence/managed-auth-guard-20261209/pm-final/h264-terminal/`。

指纹登记（`previousSha256` 保持原始提取清单口径：既有条目为清单原值，新文件为 `null`；历次批准值记于 reason 文本「Prior approved SHA-256」链）：

| 文件 | previousSha256 | sha256（最终） |
| --- | --- | --- |
| `session.rs` | `f2d5ad0b…06dd`（清单原值） | `0925e3a2…3c01`（链：`b758b247…`→`ec2fe891…`→现值） |
| `fake_rtsp_tests.rs` | `null` | `6d3a46a5…725e`（Prior approved `01249f13…bade`） |
| `session/terminal.rs`（新增） | `null` | `3e1129c1…6b34b`（Prior approved `51ba6599…974b`） |
| `session/terminal_tests.rs`（新增） | `null` | `53af29f6…95991`（Prior approved `53c1dcbd…9cfa`） |

## 6. 范围对照（验收判据逐条＋增补三点）

| 判据 | 结果 |
| --- | --- |
| 1 先红后绿四态单测 | 达成（§2） |
| 2 端到端（真实运行库，ignore 口径一致） | 达成（§3，替代口径已裁决） |
| 3 check-boundary 退出码 0 | 达成（§5） |
| 4 clippy／全量库测试／rustfmt／定向 ignored | 达成（§5） |
| 5 diff 可追溯与行尾 | 达成：`git diff --stat` 可追溯本任务；触碰既有文件 w/lf 无整文件改写，新文件纯 LF；`session.rs` 822→826（首批 +3、增补批 +1 文档行，均为裁决内） |
| 6 登记落仓 | 本记录与 CHANGELOG 双语条目已落仓；`sdk/INTEGRATION.md`／`docs/SUPPORT.md` 补句已落仓；中英 README 无 H264 订阅路径（不适用） |
| 增补① 403 落点入文档（无新变体） | 达成（§4） |
| 增补② 两条保证单测钉值 | 达成（§2；「重新订阅」变体因必起拉流线程未做，已说明） |
| 增补③ 边界三处写明 | 达成（§4；§3 替代口径说明保留） |
| 不变项 | 未触碰（diff 只含 4 个代码/清单文件） |

## 7. 未验项

- 非 Windows 平台（Linux x86_64／ARM64）未跑：本批 Windows x64 单机验证；跨平台随发版门禁统一执行。
- `terminal()` 为 Rust 便利层只读 API，无 C ABI 变化，无 ABI 检查项。
- 「重新订阅得到新核心、旧句柄读数不变」未起线程验证（§2 说明）；该路径的线程级行为由既有 budget_tests 与端到端覆盖。
