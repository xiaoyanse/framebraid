# C# 版本读取与托管封装

对现有 [C ABI](dual-dll-abi.md) 的兼容封装，沿用 am_version_info_t 和两库的 get_version_info，不增加导出，不变更 ABI 或包版本。

SdkVersion.Camera() 与 SdkVersion.Vision() 分别同步查询当前进程加载的相机库与视觉库。无参数，无需创建上下文，不启动工作线程、队列或回调。每次调用填写本绑定的 struct_size，返回 ABI 主次版本、包版本、构建目标及原始运行库说明。DLL 拥有的 UTF-8 字符串复制到托管字符串，不释放原指针，不缓存或自动补载另一库。

装载、架构和入口错误抛出 SdkLoadException，保留原始异常。非零状态抛出 SdkException。应用修复部署后重新启动进程查询。查询成功不能证明运行库或设备可用，仍按功能检查能力和依赖。

## 连续抓图、批推理与诊断（#108）

这些方法只封装既有 C ABI 2.2，调用线程同步提交，未新增回调或工作线程。非零原生状态抛出 SdkException。先释放子资源再关父资源，关闭超时可重试。

- CameraSource.ContinuousJpeg(intervalMs, requestTimeoutMs=1000, queueItems=2, queueBytes=8388608) 订阅 JPEG PULL，单路最大在途 1。队列上限、跳拍和超时沿用原生规则。Pull(timeoutMs) 交付独立的 CapturedImage，由调用者 Dispose。订阅的 GetStats() 复制统计。Close(timeoutMs) 或 Dispose 停止并销毁订阅。订阅在用时不能关源，持有的图片在订阅关闭后仍可读，关闭相机上下文前须释放。
- Model.SubmitEncodedBatch(images, png, preprocessing, mode=Auto, waitDeadlineMs=0) 接受 1 到 64 项 JPEG 或 PNG，共用前处理配置，每项使用默认槽。提交不等待推理完成。Native、Split、Auto 沿用原生批处理语义。托管层拒绝空数组、空项和非法模式。回执按输入顺序复制，RequestId 为零时检查 RejectCode。成功项由调用者逐个 Wait、Fetch、Dispose 和 Acknowledge，或按旧合同取消并回收。回执原生内存在方法返回前释放。
- CameraContext 和 VisionContext 的 GetLimits()、GetStats() 同步读取当前上下文。统计使用默认范围，复制 Scope 文本与计数后立即释放原生快照，Counters 中的 scope_utf8 始终为零。无须调用者释放快照。
