# 测试夹具模型来源登记（NOTICE）

本目录为 SDK 自动化测试夹具用的真实模型权重，上游为 Ultralytics YOLO 系（https://github.com/ultralytics/ultralytics ），按 **AGPL-3.0** 许可，许可证全文随目录 `LICENSE`（与 GNU 官方文本逐字节一致）。哈希冻结与出身链见 `docs/verification/sample-refreeze-20261227.md`；文件名与五类固定推理档案一一配对（`crates/vision/resources/profiles.json`）。

| 文件 | SHA-256 | 对应推理档案 | 出身与导出工具 |
|---|---|---|---|
| yolo26n-pose.onnx | 80fb5f58a3f6ec18909427ecc74fec0910196c2d2e924659eaae6dea5857b957 | pose-yolo26-e2e-coco17-v1 | 2026-10-25 冻结样本原件；ultralytics 8.4.23 / opset 20 / simplify=true |
| yolo11n.onnx | 72df2d565d3b87e5b2a70d0db38cb2ba337ab09bfc8745d53b7b75a45eb82c3e | detect-yolo11n-nms-v1 | 2026-11-18 自官方 `yolo11n.pt`（pt SHA-256 0ebbc80d4a7680d14987a577cd21342b65ecfd94632bd9a8da63ae6417644ee1）以 ultralytics 8.4.163 / onnx 1.23.2 / torch 2.15.0+cpu 导出，opset 17 / batch=1 静态 / simplify=false |
| yolo11n-cls.onnx | f09e6d9a5aa89888b3a5689fbcfb919480c0d8853d66432b7b61d2ff6ee571da | classify-yolo11n-prob-v1 | 2026-11-19 自官方 `.pt` 以 ultralytics 8.4.163 / opset 17 / imgsz 224 导出，batch=1 静态 / simplify=false |
| yolo11n-seg.onnx | af5d7a2071055ec4d18ed6dce233b5bbd6e98772b7308eeeec85b84b9143a557 | segment-yolo11n-nms-v1 | 同 classify 批导出参数 |
| yolo11n-obb.onnx | 29e5c9296e6059b0dfb2996e712ae2c3e646051ab298cac95154d4bed2428625 | obb-yolo11n-nms-v1 | 同 classify 批导出参数 |

- 入仓：2026-12-27，产品负责人 2026-12-27 决定真实检测模型权重作为测试夹具入公开仓。
- 本目录**仅作自动化测试夹具**；不属于本仓自有代码的 Apache-2.0 许可范围；**不进入任何发布包与源码包**（发布打包经 `--source-exclude` 排除本目录，见 `docs/RELEASE_CHECKLIST.md`）。
- 需要将模型用于自身用途的使用方，请自行向上游取得权重并匹配 AGPL-3.0 许可；本目录入库不改变该义务。
