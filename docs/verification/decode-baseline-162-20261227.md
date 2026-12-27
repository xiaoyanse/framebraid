# 解码性能基线专项复验（议题 #162）· 2026-12-27

Refs #162、#161。受测对象：v0.13.1 发布件（受验提交 `29ae08f54e9ef839831440bfb5bf71879ca19085`）。这道门＝37 门第 65 门，与 DLL 层同脚本（`scripts/sdk/baselines/baseline_decode.py`）：SDK 臂计时含回环 HTTP、解码及 RGBA 拷贝，OpenCV 臂单独计时 imdecode。对照基线与阈值未动：`recorded.json`／`recorded.linux-arm64.json` 原字节未改，两侧阈值 25%、下限 2 ms 不变（口径同 [MET-2](../../docs/PERFORMANCE_ACCEPTANCE.md) 与 [2026-12-18 复测](decode-gate-20261218.md)）。

v0.13.1 发布时本门单次暂停（见 [v0.13.1 发布验证](v0131-release-20261226.md) 决策记录），本记录为发版后的专项复验收口。

## 判定与决策记录（2026-12-27 决策人）

按「SDK 解码臂三平台无回退」销账，议题 #162 关闭。OpenCV 对照臂在 GitHub 托管共享运行器上偏慢记为已知限制：测量环境与记录环境不可比，与 SDK 版本无关。判据未放宽、`recorded*.json` 未改。

## Windows x64（本机安静窗口，对照 recorded.json：1440p sdk p50 9.05 ms、2160p sdk p50 16.08 ms）

起跑前占用连续三次不高于 20%，2026-12-27 06:32 起跑，每轮间 15 秒。

| 轮次 | 退出码 | SDK 1440p p50 ms | SDK 2160p p50 ms | 断言 |
| --- | --- | --- | --- | --- |
| 1 | 0 | 7.997（drift −1.053） | 14.883（drift −1.197） | 两臂两档全部 within |
| 2 | 0 | 7.834（drift −1.216） | 13.800（drift −2.280） | 两臂两档全部 within |
| 3 | 0 | 7.684（drift −1.366） | 14.349（drift −1.731） | 两臂两档全部 within |

带载参考（同日 04:33，占用 83–100%）：三轮退出码均 1，两臂同向偏慢（SDK 1440p p50 10.363／11.415／25.669，2160p p50 20.553／22.343／46.794）。只作参考读数保留，不采信、不更新基线与阈值（同 v0.13.1 发布验证决策记录第 4 条口径）。

## Linux ARM64（Jetson Orin NX 设备侧，对照 recorded.linux-arm64.json，recorded_at 2026-12-03：1440p sdk p50 27.181 ms、2160p sdk p50 49.062 ms）

设备安静（负载 0.12 起）；门 65 调用与发版 run 脚本逐字同形，上传递件 `sha256sum -c` 3/3 全 OK，受测双库哈希与 v0.13.1 构建记录逐字一致；决策人 2026-12-27 授权本轮使用设备，仅设备临时目录，跑完已清理。

| 轮次 | 退出码 | SDK 1440p p50 ms | SDK 2160p p50 ms | 断言 |
| --- | --- | --- | --- | --- |
| 1 | 0 | 18.755（drift −8.426） | 33.522（drift −15.540） | 四臂全部 faster |
| 2 | 0 | 18.677（drift −8.504） | 33.732（drift −15.330） | 四臂全部 faster |
| 3 | 0 | 18.639（drift −8.542） | 33.783（drift −15.279） | 四臂全部 faster |

比 2026-12-03 记录快约三成，SDK 与对照臂同步变快；与 v0.13.0 同设备读数（1440p sdk 18.516、2160p sdk 33.552）一致量级。设备或环境与记录当时不同，不能直接归因为版本提速（同 [2026-12-18 复测](decode-gate-20261218.md)口径），对照记录不改。

## Linux x64（Actions 一次性工作流 [linux-x64-baseline-timing](../workflows/linux-x64-baseline-timing.yml)，共享运行器，参考值口径；对照 recorded.json：1440p sdk p50 5.662 ms、2160p sdk p50 10.458 ms、cv 8.188／16.887 ms）

首次运行 [52005115101](https://github.com/xiaoyanse/framebraid/actions/runs/52005115101) 因工作流把 v0.10.0 运行库包哈希写死在步骤里、对 v0.13.1 在对表步确定性失败（不涉运行库内容）；经合并请求 #169 把哈希改为触发时输入（提交 c7f3701）后，运行 [52008491839](https://github.com/xiaoyanse/framebraid/actions/runs/52008491839) 计时步执行（运行器 EPYC 9V45 4 核，Python 3.11.18／numpy 1.24.2／cv2 4.6.0）：

| 臂 | 1440p p50 ms（记录 5.662） | 2160p p50 ms（记录 10.458） | 断言 |
| --- | --- | --- | --- |
| SDK | 4.271（drift −1.391） | 8.583（drift −1.875） | 两档 within 且更快 |
| OpenCV imdecode | 12.797（drift +4.609） | 28.423（drift +11.536） | 两档 slower |

decode 退出码 1：SDK 臂两档 within 且更快，对照臂两档偏慢。与 [2026-12-09 首次 CI 取证](linux-x64-baseline-timing-ci-20261209.md)的对照臂超限同性质——记录环境是开发机容器，共享运行器不可比。同一运行的其余七个脚本（capture_cadence、lanes、binding_load、budget_4k、cadence、fault_observability、mjpeg_stream）全部通过。

## 判定汇总

三平台 SDK 解码臂无回退：Windows x64 两臂两档 within、Linux ARM64 四臂 faster、Linux x64 SDK 臂两档 within 且更快。

## 已知限制

- Linux x64 正式读文本轮未取得：开发机容器安静窗口未获（本机负载来自其他项目）。这道门若在 Actions 上量，对照臂会持续超限，不能据此判 SDK 回退；在开发机量则需要安静窗口。
- OpenCV 对照臂在 GitHub 托管共享运行器上偏慢为已知限制（测量环境与记录环境不可比），不作为 SDK 回退依据。
- ARM64 本轮读数明显快于 2026-12-03 记录，SDK 与对照臂同步变快，归因留待环境差异核实，对照记录不改。
- Windows 带载三轮仅作参考读数保留。

## 未验项

无（本专项范围内）。后续版本按验收文档既有节奏继续执行这道门。
