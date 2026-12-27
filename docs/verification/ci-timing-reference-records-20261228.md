# 计时门 CI 参考记录建立（2026-12-28）

## 目的与口径

为两道计时门（62 连续抓图节拍、65 解码基线）在托管检查机上建立参考记录：每格取五轮 p50 的中位数为记录值；容差按公式 `tolerance_pct = max(25, ceil((max-min)/median*100) + 10)` 计算，一格一个 `tolerance_pct`、SDK 与对照（cv）两臂共用、取两臂较大者；`abs_floor_ms` 维持 2.0；p95 只作观察值不设门。判据形态不变：观测值超过记录值加容差（或绝对下限）判红。节拍门（62）是比率结构断言，不设毫秒记录，不受本记录影响。

## 数据来源

- 播种工作流：`.github/workflows/ci-timing-seed.yml`（三平台各五次独立作业）。
- 汇总脚本：`scripts/sdk/ci-gates/summarize-timing-seed.py`。
- 受测提交：29ae08f54e9ef839831440bfb5bf71879ca19085（v0.13.1 对应提交）；计时工具脚本提交：058cf752f8fa3bd7010b227fd4b039ace72b3fb7。
- 播种运行：https://github.com/xiaoyanse/framebraid/actions/runs/52176597823；采集时间范围 2026-12-27T21:52:27Z 至 2026-12-27T21:54:14Z。
- 记录文件：`scripts/sdk/baselines/ci-recorded.json`（windows-x64）、`ci-recorded.linux-x64.json`、`ci-recorded.linux-arm64.json`（由 `baseline_record.resolve` 按平台键解析；windows-x64 用基文件本体）。
- 复现命令：`python -B scripts/sdk/ci-gates/summarize-timing-seed.py --dir <播种产物采集目录>`。

## 逐格离散度

| 平台 | 格 | 轮数 | 各轮 p50 (ms) | 中位数 | 最小 | 最大 | 离散% | 容差% | 标记 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| linux-arm64 | 1440p cv | 5 | 7.453, 7.469, 7.494, 7.120, 7.494 | 7.469 | 7.120 | 7.494 | 5.0 | 25 |  |
| linux-arm64 | 1440p sdk | 5 | 10.823, 10.811, 11.244, 9.589, 11.067 | 10.823 | 9.589 | 11.244 | 15.3 | 26 |  |
| linux-arm64 | 2160p cv | 5 | 15.700, 15.727, 16.004, 15.221, 15.875 | 15.727 | 15.221 | 16.004 | 5.0 | 25 |  |
| linux-arm64 | 2160p sdk | 5 | 19.816, 19.671, 20.243, 17.751, 20.081 | 19.816 | 17.751 | 20.243 | 12.6 | 25 |  |
| linux-x64 | 1440p cv | 5 | 7.449, 5.118, 5.185, 4.103, 4.003 | 5.118 | 4.003 | 7.449 | 67.3 | 78 | 离散>40%，须附调查记录 |
| linux-x64 | 1440p sdk | 5 | 8.190, 5.716, 5.744, 4.437, 4.268 | 5.716 | 4.268 | 8.190 | 68.6 | 79 | 离散>40%，须附调查记录 |
| linux-x64 | 2160p cv | 5 | 16.572, 10.901, 10.940, 8.775, 8.509 | 10.901 | 8.509 | 16.572 | 74.0 | 84 | 离散>40%，须附调查记录 |
| linux-x64 | 2160p sdk | 5 | 15.465, 11.104, 11.259, 8.845, 8.502 | 11.104 | 8.502 | 15.465 | 62.7 | 73 | 离散>40%，须附调查记录 |
| windows-x64 | 1440p cv | 5 | 8.406, 6.811, 8.383, 8.660, 8.327 | 8.383 | 6.811 | 8.660 | 22.1 | 33 |  |
| windows-x64 | 1440p sdk | 5 | 8.428, 7.082, 8.268, 9.233, 8.225 | 8.268 | 7.082 | 9.233 | 26.0 | 37 |  |
| windows-x64 | 2160p cv | 5 | 17.724, 14.226, 17.616, 18.061, 17.568 | 17.616 | 14.226 | 18.061 | 21.8 | 32 |  |
| windows-x64 | 2160p sdk | 5 | 16.698, 13.636, 16.260, 18.045, 16.298 | 16.298 | 13.636 | 18.045 | 27.1 | 38 |  |

noisy 轮（照常进计算）：windows-x64:run1；windows-x64:run3


## 有效性与标记

- 15 轮全部有效：同一次运行、受测提交与工具提交一致、两门退出码全 0、负载读数全部 3/3、输入图哈希三平台一致。
- Windows 第 1、3 轮计时后负载读数超安静线（32%、36%），已打 `noisy:after` 标：数值与其余安静轮同量级，照常计入，不构成剔除理由。
- 无点名剔除轮。

## 调查说明（linux-x64 离散 62.7%–74.0%）

五轮计时前后负载均在安静线内（before 0.2–0.5、after 0.2–3.1），数值呈前三轮慢、后两轮快的两簇，与共享检查机机型差异的已知情况一致；播种原始文件未记录处理器型号，无法从数据直接归因。后果：两臂各自的容差为 73%–79%（1440p）与 73%–84%（2160p）；按一格一容差、取两臂较大者落值后，两格容差为 79% 与 84%，判据偏宽，只能拦住粗粒度回退。后续改进：播种原始文件补记处理器型号，供下次重新建立参考记录时归因。

## 作废运行登记

- 首次正式播种（运行 52169799641）因工作流缺陷作废：Linux 十次计时作业的负载读数文件格式损坏（采样输出缺换行），原始数据文件未能生成、作业失败；两道计时门本身已执行完成。Windows 五次虽成功一并重采；其数据未采用。
- 其后一次演练（运行 52173099668）因缺计时前采样不作数；其数据未采用。
- 二者的数据均未采用，也未进入任何记录文件。

## 维护纪律

参考记录与既有 `recorded*.json` 同纪律：改值须登记原因，不为过门重算；计时门判红时只有作业自带负载记录显示不安静才允许作废重跑一次。

## 局限

托管检查机是共享资源，容差据此偏宽（尤其 linux-x64）；本记录只在托管检查机环境内自比，不与开发机或设备读数互比。

## 三个记录文件的内容

### ci-recorded.json

```json
{
  "schema": "framebraid.baselines.v1",
  "recorded_at": "2026-12-27T21:54:14Z",
  "platform": "windows-x64",
  "dll": "托管运行器构建（ref 见 build_ref，构建提交见 build_commit）",
  "runtime": "BtbN LGPL 取件钉值（fetch-ci-runtime-ffmpeg.py 现行），托管运行器",
  "decode": {
    "warmup": 5,
    "samples": 30,
    "cells": [
      {
        "height": 1440,
        "jpeg_sha256": "ba5d54b6b5088d8b7c918c7de504697f36d8d7267083d60e0442a4b52c76cb3d",
        "sdk_p50_ms": 8.268,
        "sdk_p95_ms": 8.483,
        "cv_p50_ms": 8.383,
        "cv_p95_ms": 8.947,
        "tolerance_pct": 37,
        "abs_floor_ms": 2.0
      },
      {
        "height": 2160,
        "jpeg_sha256": "b9ef4c5cd7c58bf99faf0fc37e087795d8f4622a9fdc2617362e0bffbe216bb9",
        "sdk_p50_ms": 16.298,
        "sdk_p95_ms": 16.462,
        "cv_p50_ms": 17.616,
        "cv_p95_ms": 18.023,
        "tolerance_pct": 38,
        "abs_floor_ms": 2.0
      }
    ]
  },
  "exemptions": []
}
```

### ci-recorded.linux-x64.json

```json
{
  "schema": "framebraid.baselines.v1",
  "recorded_at": "2026-12-27T21:54:14Z",
  "platform": "linux-x64",
  "dll": "托管运行器构建（ref 见 build_ref，构建提交见 build_commit）",
  "runtime": "随版 ffmpeg-decode 档包（发布页钉哈希），托管运行器",
  "decode": {
    "warmup": 5,
    "samples": 30,
    "cells": [
      {
        "height": 1440,
        "jpeg_sha256": "ba5d54b6b5088d8b7c918c7de504697f36d8d7267083d60e0442a4b52c76cb3d",
        "sdk_p50_ms": 5.716,
        "sdk_p95_ms": 5.799,
        "cv_p50_ms": 5.118,
        "cv_p95_ms": 5.403,
        "tolerance_pct": 79,
        "abs_floor_ms": 2.0
      },
      {
        "height": 2160,
        "jpeg_sha256": "b9ef4c5cd7c58bf99faf0fc37e087795d8f4622a9fdc2617362e0bffbe216bb9",
        "sdk_p50_ms": 11.104,
        "sdk_p95_ms": 11.345,
        "cv_p50_ms": 10.901,
        "cv_p95_ms": 11.02,
        "tolerance_pct": 84,
        "abs_floor_ms": 2.0
      }
    ]
  },
  "exemptions": []
}
```

### ci-recorded.linux-arm64.json

```json
{
  "schema": "framebraid.baselines.v1",
  "recorded_at": "2026-12-27T21:54:14Z",
  "platform": "linux-arm64",
  "dll": "托管运行器交叉构建（ref 见 build_ref，构建提交见 build_commit）",
  "runtime": "随版 ffmpeg-decode 档包（发布页钉哈希），托管运行器",
  "decode": {
    "warmup": 5,
    "samples": 30,
    "cells": [
      {
        "height": 1440,
        "jpeg_sha256": "ba5d54b6b5088d8b7c918c7de504697f36d8d7267083d60e0442a4b52c76cb3d",
        "sdk_p50_ms": 10.823,
        "sdk_p95_ms": 10.918,
        "cv_p50_ms": 7.469,
        "cv_p95_ms": 7.544,
        "tolerance_pct": 26,
        "abs_floor_ms": 2.0
      },
      {
        "height": 2160,
        "jpeg_sha256": "b9ef4c5cd7c58bf99faf0fc37e087795d8f4622a9fdc2617362e0bffbe216bb9",
        "sdk_p50_ms": 19.816,
        "sdk_p95_ms": 19.914,
        "cv_p50_ms": 15.727,
        "cv_p95_ms": 15.843,
        "tolerance_pct": 25.0,
        "abs_floor_ms": 2.0
      }
    ]
  },
  "exemptions": []
}
```
