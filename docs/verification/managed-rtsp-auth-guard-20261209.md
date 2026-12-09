# 受管 RTSP 认证防锁号验证记录（managed-rtsp-auth-guard，2026-12-09）

OpenSpec change `managed-rtsp-auth-guard`（Refs #52）的验证数据整理。**状态：三平台（Windows x64、Linux x86_64、Linux ARM64）在受验提交 `3e32a73` 上验证通过（2026-12-09，见 §9）**（未验收，不冒充已验收）；收口状态以 [RELEASE_STATUS](../RELEASE_STATUS.md)「未发布（主干领先 v0.9.0）」段为准。数据来源：批 3a 验证数据（staging `verification-data.md`，第一段 2026-12-08、第二段 2026-12-09 追加）与第三段复跑读数（2026-12-09，原始日志留档 `.local/evidence/managed-auth-guard-20261209/pm-checks-3a/`），按批次原样整理。

## 1. 批次与受验对象

| 批次 | 内容 | 提交 |
| --- | --- | --- |
| 批 1 合同与生成链 | ABI 2.2 合同、四生成器、冻结 r22 | `4ccf811` |
| 批 2a 错误分类 | 401/403 返回码分立与 Rust 结构化打开错误（合入 `cf70705`） | `d73f36d` |
| 批 2b STRICT 接线 | 终态判定、凭据代锁存、事件与两入口拦截 | `c2f55f8` |
| 批 2b 单测修正 | 消除注入终态与在途连接上报的竞态及凭据缓冲提前释放（Linux 持续集成两例失败暴露） | `d275c1d` |

验证运行环境（两段相同口径）：第一段工作树 `auth-guard-3a`（分支 `pm/managed-auth-guard-3a`，HEAD `cf70705`——含批 1＋2a；第二段起点 HEAD `2c4b720`，含批 1、2a、2b 与第一段假相机）。运行库 `E:/dev/01-active/014-framebraid/.local/runtimes/ffmpeg-win-x64-encode-20261207/runtime`（Windows 编码档六件），经树内 `.local/run-3a.sh` 注入 `AM_RT_FFMPEG_DIR` 后 exec cargo（直接 cargo，不经包装）。样本 `crates/am-camera/src/media/testdata/probe_source.mp4`（H.264 High 640x360 yuv420p，ffprobe 核）。所有退出码为命令重定向后单独 `echo $?` 实取，非管道吃码。

## 2. 假相机与单元用例（不依赖运行库）

- 合成 RTSP 假相机（进程内线程，每用例 stop/Drop join 回收）：摘要认证＋NTLM 质询脚本＋stale 质询脚本、带凭据请求计数器——只计数与判定，不记录认证材料。
- `cargo test -p am-camera --lib fake_rtsp`：退出码 0，8 passed（RFC 2617 例输入摘要校验、unknown nonce/qop/Basic 拒绝、RFC 2069 回退、stale 标志、RTP 单 NALU/FU-A、交织帧头）。
- MD5 钉值仲裁：Rust `md5::compute` 与独立工具 python hashlib（`python -I -c`）对 RFC 2617 示例输入串实算一致——`MD5("Mufasa:testrealm@host.com:Circle Of Life")`＝`939e7578ed9e3c518a452acee763bce9`、`MD5("GET:/dir/index.html")`＝`39aff3a2bab6126f332b942af96d3366`。
- 装载前提：既有解码类 ignored 用例 `open_options_applied_on_local_file`（`--ignored --exact`）退出码 0，运行库装载正常。

## 3. 冒烟对表（7 条，接真实解码档运行库，一次进程内全绿；退出码 0，7 passed）

| 用例 | SDK 侧结果（错误类别经 `OpenError::category()`） | 服务端计数（requests／带凭据总数） | 应答流水要点 |
| --- | --- | --- | --- |
| 正向挑战→认证成功→出帧 | `decode_first_frame` 解出 640x360 首帧（像素非全黑） | 6／5（OPTIONS、DESCRIBE、SETUP、PLAY、TEARDOWN 各 1） | OPTIONS auth=0→401；auth=1→200；其余 auth=1→200 |
| 错误密码恒 401 | `open_input` 失败，类别 `AuthRejected` | 2／1 | OPTIONS auth=0→401；auth=1→401 |
| stale nonce 自愈 | 出帧成功（无终态） | 7／6（DESCRIBE 2：首吃 401+stale 新 nonce 重试） | DESCRIBE auth=1→401(stale)；auth=1→200 |
| 连续 stale 耗尽 | 失败，类别 `AuthRejected`（窄缺口同码浮出） | 2／1 | OPTIONS auth=0→401；auth=1→401(stale) |
| 仅 NTLM 挑战 | 失败，类别 `AuthRejected` | 1／0（凭据从未发送） | OPTIONS auth=0→401(NTLM) |
| 403 | 失败，类别 `AuthForbidden` | 1／0 | OPTIONS auth=0→403 |
| 发送后提前断连 | 失败，类别 `Other`（AVERROR_EOF 兜底文案，非认证类别） | 1／0 | 无应答（closed） |

## 4. 等强度钉值（design §4.4 依据）

- **STRICT 下错误密码单轮打开带凭据发送总数＝1**（三次独立脚本实测同值：错误密码与连续 stale 耗尽均 requests=2、credentialed_total=1；用例 2 断言钉死）。
- 机制依据（FFmpeg 303510f9d1 源码）：`ff_rtsp_send_cmd_with_content`（libavformat/rtsp.c:1561-1598）`attempts < 2` 限每命令最多两次发送；OPTIONS（rtsp.c:2193-2197）失败即 abort `ff_rtsp_connect`，DESCRIBE 不可达；挑战前 `auth_type==NONE` 不附加 Authorization（httpauth.c:257-266）——首发不带凭据、仅第二发带凭据。
- 正向全链路带凭据发送＝5（OPTIONS/DESCRIBE/SETUP/PLAY/TEARDOWN 各 1，TEARDOWN 在关闭路径发出）；stale 自愈路径＝6（同命令 DESCRIBE 带凭据最多 2 次，仍在 `attempts<2` 预算内）。
- 终态后零新增：用例 2/4/5/8/9/10/11/13 均含 ≥3.5 秒观察窗口断言（盖过 1 秒初始退避），服务端 credentialed/requests 计数零增长，实测通过。

## 5. 用例 1～16 端到端对表（第二段，2026-12-09；经 C ABI 入口 `amc_source_open`/`amc_credentials_set`/`amc_probe_streams`/事件回调，`--include-ignored --test-threads=1`）

| 用例 | 服务端计数要点 | 事件/状态要点 | 语义断言 | 拆解（destroy） |
| --- | --- | --- | --- | --- |
| 1 正向 STRICT＝OFF | OPTIONS/DESCRIBE/SETUP/PLAY 各带凭据 1，出帧 aus>0 | 无认证事件 | 通过 | 通过 |
| 2 错误密码 STRICT | credentialed=1（OPTIONS 1、DESCRIBE 0）；窗口零新增 | AUTH_REJECTED＋AUTH_WAITING（credentialsRejectedFinal）；详情码 512/文案终态 | 通过 | 失败（见 §7.1） |
| 3 stale 自愈 | DESCRIBE 带凭据 2、其余 1，出帧 | 无终态事件 | 通过 | 通过 |
| 4 连续 stale 耗尽（窄缺口） | 首轮 1→同凭据重提交恰好 +1→再锁后窗口零新增 | 两代各一次 AUTH_REJECTED | 通过 | 失败（见 §7.1） |
| 5 仅 NTLM（窄缺口） | credentialed 恒 0；换凭据新一轮仍 0 | 终态锁存＋可恢复 | 通过 | 失败（见 §7.1） |
| 6 提前断连 | connections 增长（退避重连） | 无认证事件；实测码 506 camera.unreachable | 通过 | 通过 |
| 7 取消/关闭 | 关闭路径只新增带凭据 TEARDOWN 1；关闭后计数冻结 | 无终态 | 通过 | 通过 |
| 8 读流期会话失效 | 首轮出帧 60 AU（`Script::ExpireAfterPlay`）；终态后窗口零新增 | 断连非 401（码非终态）→退避→新 open 轮终态 | 通过 | 失败（见 §7.1） |
| 9 并发两源＋轮换 | A、B 各 credentialed=1；B 恢复轮出帧；A 相机窗口零新增 | A 终态不受 B 恢复影响；旧代迟到由批 2b 单测承载 | 通过 | 失败（见 §7.1） |
| 10 OFF 全链路 | 401/403 计数冻结（空转防护）；403 credentialed=0 | 两态均 AUTH_WAITING＋camera.authFailed，无 AUTH_REJECTED | 通过 | 失败（见 §7.1） |
| 11 403 双口径 | 默认：requests 退避增长、credentialed=0；FINAL：窗口冻结 | 默认不锁存 camera.authForbidden；FINAL 终态 | 通过 | 失败（见 §7.1） |
| 12 终态后新凭据 | 恢复轮 credentialed=5、aus=11 | 锁存解除、恰一次终态事件、LIVE | 通过 | 失败（见 §7.1） |
| 13 同凭据重提交 | 1→恰好 +1→窗口零新增 | 两代各一次终态事件 | 通过（首轮实测） | 失败（见 §7.1） |
| 14 probe 受管 | 探测单轮 credentialed=1；同凭据再探测拦截不重发；换凭据真实第二轮=2 | AM_PROBE_AUTH_FAILED | 通过 | 通过 |
| 15 provider 未变（#54 回归） | 驻留期服务端零新增、取数停在 2 次 | STRICT：终态锁存＋版本不写入（=1）＋credentialUnchanged；OFF：不锁存同驻留 | 通过（两口径实测） | 失败（见 §7.1） |
| 16 空凭据 | credentialed≤1 | 不锁存、无 AUTH_REJECTED；实测状态 4（RECONNECT_WAIT）；正确凭据恢复出帧 | 通过 | 失败（见 §7.1） |

「错误密码恒 401」复用 HappyPath 脚本＋错误口令 URL（服务端按口令校验拒绝），与独立 always-401 脚本等价，未另设脚本。ffmpeg 命令行独立裁判入口已建（默认端口 18556，FAKE_RTSP_PORT 可覆盖，驻留 120 秒自退）；SDK 侧一次通过后无分歧需仲裁，未实际调用。第二段拆解列的失败经第三段排障定性为夹具强引用问题（见 §7），复跑 16 条全绿。

## 6. 退出码全表（真实取码，重定向后单独 `echo $?`；第一、二段日志在对应工作树 `.local/`，第三段日志在 `.local/evidence/managed-auth-guard-20261209/pm-checks-3a/`）

| 命令 | 退出码 | 备注 |
| --- | --- | --- |
| `sh .local/run-3a.sh test -p am-camera --lib fake_rtsp` | 0 | 8 passed |
| 冒烟七条（`--ignored --exact` 逐条全名） | 0 | 7 passed |
| `sh .local/run-3a.sh test -p am-camera --lib`（全量非忽略） | 0 | 114 passed; 0 failed; 27 ignored |
| `sh .local/run-3a.sh clippy -p am-camera --tests` | 0 | 零告警 |
| `rustfmt --edition 2021`（第一段 5 个触碰文件） | 0 | 已格式化 |
| `cargo check -p am-camera -p am-camera-ffi --tests --locked --offline` | 0 | 第二段 |
| `cargo clippy -p am-camera -p am-camera-ffi --tests … -D warnings`（拆分后） | 0 | 第二段 |
| `rustfmt --edition 2021 --check`（第二段 4 个触碰文件） | 0 | — |
| `node scripts/sdk/check-boundary.mjs` | 0 | checkedSourceFiles=333 |
| e2e 全套（第二段，`--include-ignored auth_guard_e2e --test-threads=1`） | 101 | 语义断言零失败；14 条失败为夹具强引用钉住上下文所致（见 §7，复跑后消除） |
| `cargo clippy --workspace --all-targets …` | 见该批日志 | — |
| `cargo test -p am-camera-ffi --lib`（第二段，非忽略全量） | 127 | 测试进程崩溃（STATUS_STACK_BUFFER_OVERRUN），见 §7，复跑批消除 |
| workspace 全量测试（第二段时点） | 未跑 | 当时被拆解驻留阻塞；第三段已跑通（见下） |
| e2e 全套（第三段复跑，同命令） | 0 | 16 条全绿，全程 64 秒 |
| 全工作区测试（第三段） | 0 | 19 套件 717 过／0 失败 |
| 守卫单测 5 轮（Windows＋Linux 容器，第三段） | 0 | 13 条全绿 |

## 7. 验证中发现并已修正的测试侧问题（2026-12-09 排障线结论；对已发布版本无影响）

第二段的「拆解驻留」经排障线定位为**测试夹具问题、非产品缺陷**：用例经测试助手 `shared_of()` 取得源的强引用并跨拆解持有，把上下文钉住——持有引用的 11 条用例全部复现、不持有的 5 条全过；提前释放引用后销毁立即成功。产品调用面拿不到这类引用，v0.9.0 不受影响、不需要补丁。随复跑批一并修正的测试侧问题：观察等待上限 2 秒低于产品合法延迟（改 10 秒）；一条并发用例的确定性问题；两条探测单测按「无运行库」环境写死前提；用例 11 的 FORBIDDEN_FINAL 臂此前传参为无效值 2（按无效参数拒绝、未真正执行终态口径），改为合法值 3。

复跑结果（第三段，2026-12-09，真实运行库、单线程）：16 条端到端全绿（退出码 0，全程 64 秒）；错误密码单轮带凭据发送＝1、终态后零新增，与第二段钉值一致（用例 11 的「403 也终态」口径首次真实执行并通过）；守卫单测 13 条在 Windows x64 与 Linux 容器各 5 轮全绿；全工作区测试 19 套件 717 过／0 失败（退出码 0）；clippy 与 `check-boundary` 退出码 0（第一段新增 test-only 门控文件的指纹登记随批完成）。

## 8. 竞态修复：认证失败上报只消费失败尝试所用的凭据代（2026-12-09，提交 `3e32a73`）

- **现象**：本变更新增的端到端用例 13（同凭据重提交＝新代、恰好一次重试）在 Linux 慢机器上暴露竞态——宿主在「认证等待状态已可见」与「SDK 消费当前凭据」之间的窗口内重提交凭据时，该次重提交被迟到的失败上报吞掉，源停留认证等待、不再重试，须再提交一次。
- **根因（修复前形态）**：`SharedSource::report` 把状态切到 AUTH_WAITING 后无条件调 `credentials.auth_failed()` 消费「此刻的当前凭据」，不校验版本；`auth_failed()` 清空当前 secret 并写入被拒摘要，宿主刚重提交的新凭据因此被当作被拒凭据锁定。
- **既有竞态结论与依据**：该窗口自首个公开快照（v0.1.0 初始提交）即存在——修复前 `auth_failed()` 无版本参数（`3e32a73` 之前的形态），主干与已发布 v0.9.0 均带。用户可感后果限于上述微秒级窗口内的静默丢弃（须再提交一次），不造成锁号、不新增发送。
- **修法**：`Credentials::auth_failed(expected: Option<u32>)`（`crates/camera-ffi/src/sources/credentials.rs:412`）版本比对不符即空操作；新增 `SharedSource::report_auth_waiting`（`crates/camera-ffi/src/sources/mod.rs:135`）绑定失败尝试的凭据代，内部 `report_state`（`sources/mod.rs:138`）把 expected 传入消费步（`sources/mod.rs:160`）；订阅守卫两条路径（`crates/camera-ffi/src/sources/auth_guard.rs:106`、`:149`）、ISAPI 抓取（`crates/camera-ffi/src/captures/io.rs:281`）、MJPEG 流（`crates/camera-ffi/src/subscriptions/hub/mjpeg.rs:108`）由尝试驱动的上报带版本；其余调用方经 `report()`（expected=None）保持旧行为。
- **红→绿**：确定性红测试先红后绿——红证据 `.local/evidence/managed-auth-guard-20261209/race-fix/red-before-fix.log`、`red-captures-before-fix.log`；修复后绿（同目录 `green-captures-after-fix.log`）。
- **稳定性**：Linux 容器端到端 5 轮各 16/16（用例 13 五轮全过）＋用例 13 单跑 20 轮全过；Windows 端到端 3 轮各 16/16（用例 13 三轮全过）＋用例 13 单跑 20 轮全过。

## 9. 三平台终版对表（受验提交 `3e32a737c457702b364f577e54e5b0777d3ddafe`，2026-12-09）

| 平台 | 终版读数 | 证据 |
| --- | --- | --- |
| Windows x64 | 发布构建 0；库内提交戳（full_hash）两 DLL 各 1；静态十门 10/10；clippy 0；工作区测试 19 套件 721 过／0 败／118 ignored；37 门 37/37 首跑全绿；版本门 0 且 ABI 读回 `amc`/`amv_get_abi_version`=131074（C ABI 2.2）×2；基线场景 8/8（baseline-decode 首跑计时漂移→安静复跑 0）；端到端 3 轮各 16/16（用例 13 三轮全过）；守卫单测 14、凭据单测 10（另 4 条 ignored 为带运行库 e2e，已在端到端三轮全过）、抓取 10、MJPEG 4、假相机 8。DLL SHA-256：`am_camera.dll`=4569e069…、`am_vision.dll`=6dcf7c66…（逐字节读数见证据 index.md） | `.local/evidence/managed-auth-guard-20261209/windows-3e32a73/`（`index.md` 逐项命令与退出码） |
| Linux x86_64（容器） | 37 门 37/37（`65-baseline-decode` 首跑与第 2 次满载窗口计时越限、第 3 次负载 29% 安静窗复跑 0，按计时采信条件以安静窗为准）；`libam_camera.so` `bbdb09a6…`、`libam_vision.so` `4d77eebb…`（vision 与上轮逐字节同，变更不触 vision）；导出 `amc_`=104、`amv_`=67；工作区测试 19 套件 603 过／0 败；端到端 5 轮各 16/16（用例 13 五轮全过）；守卫单测 14×3、凭据 10×3、抓取 10×3、MJPEG 4×3、假相机 8；容器内 `check-boundary` 0、C 头与 Python 生成器 `--check` 0。Rust ABI 生成器 `--check` 在 Linux 报「布局基线仅允许 Windows x64 编译器生成」——**既有环境限制**（该生成器仅在 Windows x64 作业执行，持续集成同口径），非本变更引入，如实登记不掩盖 | `.local/evidence/managed-auth-guard-20261209/linux-x64-3e32a73/`（`README.md` 逐项命令与退出码） |
| Linux ARM64（Jetson Orin，Ubuntu 22.04、aarch64） | 源码包 `git archive` tar 两侧 SHA-256 相等（`e323e87e…f3b1`；快照非 git 仓，验证库提交戳 `source_commit=unknown` 如实记——验证库非发布件）；发布库设备原生构建（`LC_ALL=C`、路径重映射）EXIT=0：`libam_camera.so` `3fc6b458…201b`、`libam_vision.so` `d35f7cb3…66aa`，导出 `amc_`=104、`amv_`=67，库内 `/home` 计数 0／0；37 门 37/37 逐门 EXIT=0（`65-baseline-decode` 计时读数按参考值记）；工作区测试 19 套件 605 过／0 败（较 Linux x64 多 2 条平台用例）；端到端 3 轮各 16/16（用例 13 三轮全过）；守卫单测 14、凭据单测 14、抓取 10、MJPEG 4、假相机 8（含 ignored，真运行库出帧）。首轮三处脚本性问题（构建缺目录切换、门清单路径变量与工作目录、装载证明过滤名）修正后重跑全绿，判据未放宽 | `.local/evidence/managed-auth-guard-20261209/linux-arm64-3e32a73/`（`README.md` 逐项读数与退出码） |

**ignored 套件计数口径**（Windows 侧，主线程裁决口径）：final 配方机械计数 45 个独一名（vocab/world 两门在两个进程组各跑一次、独一名只计 1）＋supp-E 补跑 2 门（E4 `pool_e2e_sharded_batching_gpu_direct_full_flow`、E5 `gpu_cascade_public_entry_real_replay`，上一版发版时即单独补跑过、本轮按同口径补新鲜绿）＋Jetson 专用臂 1 门（不在 Windows 跑，记录为跳过）＝上一版「49 门」口径。A 组组内 `native_success` 红为自隔离断言门已知模式（与 70ec88c 轮同款），由 A3 独立进程臂同名单 EXIT=0 覆盖。

## 10. 未验项与留档（如实登记）

- 三平台终版读数见 §9（受验提交 `3e32a73`）；设备批首轮三处脚本性问题的修正经过与场地收尾（构建产物清理、派生进程盘点、设备空间回基线）见证据 `linux-arm64-3e32a73/README.md` §6/§7。
- 第三段复跑的逐条命令与原始日志留档于仓内忽略目录 `.local/evidence/managed-auth-guard-20261209/pm-checks-3a/`：`exits.txt`（逐条退出码清单）、`e2e.log` 与 `tb30-e2e-full2.log`（端到端）、`test-workspace.log` 与 `tb30-ws-test.log`（全工作区测试）、`clippy.log`、`boundary.log`、`fmt-touched.log`、`tb30-agt3-round1..5.log`（Windows 稳定性五轮）、`tb30-linux2-round1..5.log`（Linux 容器稳定性五轮）。
- 环境与进程纪律（第一、二段）：假相机均为进程内线程随用例回收，无独立子进程；ffmpeg/ffprobe CLI 仅只读核查（样本编码、MD5 仲裁）；存活自派生进程数 0；编译目录为各工作树 `.local/build/current` 独占。
