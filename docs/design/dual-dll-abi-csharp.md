# C# 版本读取

对现有 [C ABI](dual-dll-abi.md) 的兼容封装，沿用 am_version_info_t 和两库的 get_version_info，不增加导出，不变更 ABI 或包版本。

SdkVersion.Camera() 与 SdkVersion.Vision() 分别同步查询当前进程加载的相机库与视觉库。无参数，无需创建上下文，不启动工作线程、队列或回调。每次调用填写本绑定的 struct_size，返回 ABI 主次版本、包版本、构建目标及原始运行库说明。DLL 拥有的 UTF-8 字符串复制到托管字符串，不释放原指针，不缓存或自动补载另一库。

装载、架构和入口错误抛出 SdkLoadException，保留原始异常。非零状态抛出 SdkException。应用修复部署后重新启动进程查询。查询成功不能证明运行库或设备可用，仍按功能检查能力和依赖。
