# 测试迁入自动检查·回环流媒体第二批验证记录（2026-12-26）

关联议题 #130，规格 `openspec/changes/migrate-tests-to-ci/`；接第一批
（`ci-migration-batch3-20261226.md`）之后。

## 范围与做法

- **清单** `scripts/sdk/ci-gates/python-tier1.txt` 新增 3 条：
  - `camera-loopback` 段增 `test-camera-transport.py`（RTSP 三编码格式拉流＋慢订阅重同步＋ffprobe 探测＋`--child` 子进程重入；LGPL 解码档＋PATH 上 GPL 档 ffmpeg/ffprobe 命令行；不带 `--require-hardware`）；
  - 新段 `stream-loopback`（`# platform: windows,linux`、`# timeout: 300`）两条：正向 GPL 编码档 SDK 自编码推流（RTMP 推→RTSP 收回环，MediaMTX 双口，含断线重启服务端一臂），负臂 LGPL 解码档 `--expect-unsupported`（期望返回不支持且详情以「FFmpeg muxer is not available」开头，无需服务端）。
  - 参数名按各脚本 argparse 原文逐一核对（transport 用 `--runtime-dir`＋`--work-dir`，stream 用 `--runtime-dir`＋`--work`）。
- **说明与条数** `scripts/sdk/ci-gates/README.md`、`.github/workflows/ci-integration.yml` 内写死的条数说明按两平台干跑实测改（见下读数）；工作流仅改注释文字，不加步骤。
- 未改任何被测脚本、夹具脚本与取件脚本；`--mediamtx` 占位符沿用第一批的 `mediamtx_bin`。

## 读数

- 两平台干跑（`run-python-gates.py --dry-run`）：Windows **55 条**、Linux **50 条**（camera-loopback 段 4 条、stream-loopback 段 2 条，两平台同跑）。
- 本机 Windows 单跑三条（PATH 前置 GPL 档命令行目录、不设任何 AM_*/FB_* 环境变量）：camera-transport、stream 正向、stream 负臂各 exit 0，结论行均 passed/ok；stream 正向在只传 `--runtime-dir` 指向 GPL 运行库目录的条件下装载到编码档并完成推流＋断线重连臂。
- 本机 Windows 整份清单实跑（夹具由 `prepare-python-fixtures.py` 现场生成、只靠配方运行）：**55 条执行 54 绿 1 红 0 遗漏**。版本信息 1 条红，原因是本机复用的发布版 DLL 内嵌提交与检出 HEAD 不一致（该条断言「DLL 内嵌提交＝检出 HEAD」，检查机内按检出现场构建 DLL 天然自洽），此条归检查机实证。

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
| camera-loopback | 4 | 全绿 |
| stream-loopback | 2 | 全绿 |

## 未验项

- 检查机两平台首次实跑（本批随请求的集成检查运行为准）。
- camera-transport 与 stream 两条脚本 Linux 侧运行归检查机首次实跑核验（本机仅 Linux 平台干跑核对展开参数）。
