# HTTP Digest 复用 nonce 的请求计数（nc）修复

## 缺陷与测前目标

基线 `557d000`（派单基线，工作树 `pm/issue69-digest-nc`）。下游（议题 #69，针对 v0.9.0 提出，主干同样存在）发现：HTTP 抓图与 MJPEG 建连复用进程级缓存的 Digest challenge 时，qop=auth 的 `nc` 写死 `00000001`（`digest.rs` 的 `authorization()`），缓存只存 challenge 串不记计数——对同一 nonce 要求递增 nc 的服务器，第二次起的授权请求被 401 拒收。

测前目标（裁决契约三条）：`authorization(challenge, secret, uri, nc)` 有 qop 时摘要与头部均用实际 nc（八位十六进制）；缓存条目改「challenge＋nonce＋已用计数」并在缓存锁内原子分配（同 nonce 饱和递增不回绕、换 nonce 从 1 起、取号后未发出的请求允许跳号）；抓图快路径、抓图 401 重试与 MJPEG `authorized_retry` 三条路径共用该入口。行为不变项：每拍至多 2 个事务、401/403 仍映射 `IoError::Auth`、无 qop 挑战与 `-sess` 算法（cnonce 每请求新取）保持、缓存键仍按 origin、不存凭据；C 合同、生成物与其他模块不动。

## 修复内容

- `crates/am-camera/src/media/sdk_io/digest.rs`：challenge 解析抽为可复用 `parse_challenge`，新增 `challenge_nonce` 取 nonce 入口（供缓存判「同一 nonce」）；`authorization` 增加 `nc` 参数，qop=auth 时摘要与头部均用 `{nc:08x}`，无 qop 行为不变。
- `crates/am-camera/src/media/sdk_io/http.rs`：缓存条目改 `CacheEntry { challenge, nonce, count }`；新增 `authorize_with_count` 在缓存锁内原子分配计数（同 nonce `saturating_add`、换 nonce 置 1、锁不可用按新 nonce 从 1 兜底——缓存尽力而为语义不变），三条授权路径共用；快路径读缓存 challenge 与 401 分支的两处手工 `cache.insert` 随统一入口移除。
- `crates/am-camera/src/media/sdk_io/digest_nc_tests.rs`（新增）与 `mod.rs`（挂载声明）。

## 先红后绿

- 红 A（单测层）：`authorization` 尚用写死 `00000001` 时，`qop_digest_and_header_use_request_count` 在 `nc=0000000a` 断言失败（digest.rs:176），其余 123 用例全绿——真实退出码 101（`.local/logs/issue69-red-a2.log`）。
- 红 B（回环集成层）：四用例全红——同 nonce 序列实际 `00000001×3`（期望 1/2/3）、并发唯一 nc 数 1/12、新 nonce 不轮换致服务端接受超时、MJPEG 计数不延续（`issue69-red-b5.log`，退出码 101）。
- 绿：格式/静态/全量测试与边界全过（下表），`issue69-green-test2.log`。

## 门禁与读数

| 检查 | 命令 | 退出码 | 读数 |
| --- | --- | --- | --- |
| 格式 | `cargo fmt -p am-camera -- --check` | 0 | — |
| 静态 | `cargo clippy -p am-camera --all-targets --locked --offline -- -D warnings` | 0 | — |
| 全量 lib | `cargo test -p am-camera --lib --locked --offline` | 0 | 128 通过 / 0 失败 / 28 忽略（既有抓图、MJPEG 建连、无 qop 用例不变通过） |
| 并发稳定性 | digest_nc 定向用例连跑 5 轮 | 0×5 | 12 个 nc 互不相同 5/5 |
| 边界 | `node scripts/sdk/check-boundary.mjs` | 0 | 336 源文件核对、13 豁免 |

编译目录为本工作树自有 `.local/build/current`（冷编译属预期）。回环集成用例（TcpListener 夹具，体例照 `sdk_io/tests.rs`）的服务端对每个授权请求**独立重算 MD5 摘要**并校验 uri/username/realm/qop/nc 形制，覆盖：

a. 同一 nonce 连续抓图 3 次：授权请求 nc 依次 `00000001`/`00000002`/`00000003`，三次均返回同一 PNG。
b. 第 3 次抓图服务端 401＋`stale=true`＋新 nonce（拒收的那次请求带 nonce-one/`00000003`，单独记录）：客户端在原请求期限内重试一次，以 nonce-two/`00000001` 成功；第 4 次抓图从 `00000002` 起。
c. 4 线程各抓 3 次（同 origin、同 nonce）：12 个授权请求 nc 互不相同（锁内原子分配）。
d. 抓图与 MJPEG 建连共用同一计数入口：抓图 `00000001` 后，MJPEG 建连的 `authorized_retry` 接 `00000002`，帧正常交付。

## 范围与同步

- 登记：`sdk-source-revisions.json` 四条——digest.rs、http.rs、mod.rs 更新 sha256（`previousSha256` 保持清单原值）、digest_nc_tests.rs 新增（`previousSha256` 为 null，同仓先例）。
- `sdk/INTEGRATION.md`：未描述 Digest 复用/nc 行为（全文仅一处提及本地 Digest 合成图工具），补句不适用。中英文 README/快速接入、`docs/SUPPORT.md`、示例：Rust 内部修复、无公开接口或接入面变化，不适用。
- `CHANGELOG.md` Unreleased 双语条目已随实现批次落仓，实现提交 `e38e547ac082d8700e217d3e8e1d4fe9592c2a2e`。

## 未验项

- 真机各厂商服务器 nc/stale 策略差异未测（本仓无 live 设备授权）——回环夹具覆盖 RFC 7616 qop=auth 语义与 stale 换发路径。
- `-sess` 算法族在真实服务器上的 nc 行为未实测（单测覆盖算法矩阵的头部形态与无 qop 不变性）。
