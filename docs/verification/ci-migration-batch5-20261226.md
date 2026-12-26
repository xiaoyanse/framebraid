# 测试迁入自动检查·回环流媒体第三批验证记录（2026-12-26）

关联议题 #130，规格 `openspec/changes/migrate-tests-to-ci/`。

## 范围与做法

- **清单** `scripts/sdk/ci-gates/python-tier1.txt` 新增两条：
  - `camera-loopback` 段追加 `test-reader-reservations.py`（读包预留；两平台）——
    脚本自起 MediaMTX＋ffmpeg 推流后在本仓检出跑被忽略的 Rust 用例
    （`cargo test -p am-camera-ffi --all-features --lib … --ignored`，子进程 90 秒
    上限），FFmpeg 运行库经 `--runtime-dir` 传入；
  - 新段 `camera-recovery`（恢复门；`# platform: windows`、`# timeout: 300`）一条
    `test-camera-recovery.py`——脚本经 WinDLL 枚举 worker 仅 Windows 可跑，Linux
    不跑。参数自默认 20/100/5 下调为 `--fault-rounds 4 --cycles 4 --warmup 2`
    定向回归口径：故障场景按轮次奇偶交替为断流与认证两类（各 2 轮），生命周期
    4 计量轮＋2 预热轮；本机单次约 50 秒（默认参数口径约 5–10 分钟，属长跑档，
    不属本门范围）。脚本内重连退避窗断言（期望 200/400ms、下界 −15ms）不随
    参数缩减，共享检查机负载抖动下有偶发红风险，以重跑为准。
- **工作流** `.github/workflows/ci-integration.yml`：Windows 与 Linux 的 Python 门
  构建步之后各新增「Prebuild camera-ffi lib tests for Python gates」一步——
  `cargo test -p am-camera-ffi --all-features --lib --no-run`，与清单条目内的
  cargo 调用同目标/特性/档位、同一编译目录，使门内 cargo 只做新鲜度检查并运行
  用例（脚本内子进程硬上限 90 秒，检查机冷编译有超时风险）。另更新两处条数
  说明（Windows 54 条、Linux 48 条）。

## 读数

- 两平台干跑（`run-python-gates.py --set-file <配方> --dry-run`）：Windows **54 条**、
  Linux **48 条**（g-language＋六个集成段；camera-loopback 段两平台各 4 条、
  camera-recovery 段仅 Windows 1 条）。
- 本机 Windows 单条验证：
  - reader-reservations 冷编译（工作树自带全新编译目录，天然冷）：不设并行度
    30 秒绿、限 4 并行 34 秒绿——本机未触脚本内 90 秒上限；检查机单核更慢且
    rust-cache 冷态仍有风险，预热步照常交付。预热等价验证：全新编译目录先
    `--no-run` 预编译（32 秒、exit 0），同目录再跑脚本 8 秒绿（exit 0）。
  - camera-recovery 下调参数连跑两次均 exit 0（51 秒、48 秒），每类故障各 2 轮、
    生命周期 4 计量轮全数走完。
- 本机 Windows 整份清单实跑（夹具由 `prepare-python-fixtures.py` 现场生成）：
  运行器对账 `planned=54 executed=54 ran_ok=53 failed=1 missing=0`，退出码 1
  （即下述唯一红）。版本信息 1 条红，原因是本机复用的发布版 DLL 内嵌提交
  （71de1c5，v0.13.0）与检出 HEAD（1495c71）不一致（该条断言「DLL 内嵌提交＝
  检出 HEAD」，检查机内按检出现场构建 DLL 天然自洽），此条归检查机实证。
  两条新条目均绿（reader-reservations 8.5 秒、camera-recovery 49.0 秒）。

| 段 | 条数 | 结果 |
| --- | --- | --- |
| g-language | 4 | 全绿 |
| windows-static | 1 | 全绿 |
| vision-core | 11 | 全绿 |
| windows-vision-host | 2 | 全绿 |
| vision-extra | 6 | 全绿 |
| windows-lang-run | 1 | 全绿 |
| camera-decode | 13 | 全绿 |
| camera-structure | 6 | 全绿 |
| windows-version-info | 1 | 1 红（DLL 内嵌提交≠检出 HEAD，归检查机实证） |
| camera-encode | 4 | 全绿 |
| camera-loopback | 4 | 全绿（含新增 reader-reservations） |
| camera-recovery | 1 | 全绿（新增，下调参数 4/4/2） |

## 未验项

- 预热步与两条新条目在检查机的首跑（冷编译实际耗时、毫秒断言稳定性）归检查机
  首跑实证；camera-recovery 为仅 Windows 段，Linux 作业不涉及。
- 本机计时读数均为参考口径（同机有其它会话活动，2026-11-24 采信条件）。
