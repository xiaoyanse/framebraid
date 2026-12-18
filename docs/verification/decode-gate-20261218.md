# 第 65 项解码验收复测 · 2026-12-18

Refs #94、#77。旧脚本对时间差取绝对值，18.49 ms 相对 27.181 ms 被判超限，提前中止。历史记录保持原判。复测按 [MET-2](../PERFORMANCE_ACCEPTANCE.md) 只阻断显著变慢，保留异常变快提示。recorded*.json 未变，原始两侧阈值 25% 和 2 ms 未变。SDK 计时包含回环 HTTP、解码及 RGBA 拷贝，OpenCV 单独计时 imdecode。

| 实测 | SDK 1440p p50 / p95 ms | SDK 2160p p50 / p95 ms | OpenCV p50 1440p / 2160p ms |
| --- | --- | --- | --- |
| Windows x64 Release DLL | 8.49 / 9.35 | 16.03 / 18.11 | 9.26 / 19.32 |
| Orin NX，v0.10.0 | 18.73 / 19.58 | 33.64 / 33.93 | 16.02 / 34.56 |
| Orin NX，1c59f48 | 18.55 / 19.36 | 33.56 / 34.27 | 15.99 / 34.61 |
| Orin Nano，v0.10.0 | 26.88 / 27.03 | 49.27 / 49.50 | 23.04 / 49.79 |

两台 Jetson 均为 6 核在线，配 v0.10.0 FFmpeg 与 #82 的 ORT CPU 1.27.0。三组均重新跑完 37/37。NX 同时观察到两条路径耗时下降，Nano 接近基线，两组 SDK 在 NX 上接近，不能据此推断运行库或 SDK 优化带来相应收益。四核在线未在此轮复测。

Windows 双 DLL 执行 lifecycle.c、inference.c，CPU Identity 数值、释放、销毁和平台不支持的 RKNN 返回码 6 正常。用隔离记录将 1440p SDK 参照改为 0.01 ms 触发回退，结果退出 1 且保留两个分辨率数据。另将输入摘要改为全零，退出 1。单元测试见 scripts/sdk/test_baseline_record.py。
