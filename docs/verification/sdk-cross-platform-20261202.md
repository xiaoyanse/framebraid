# 跨平台探路与验证记录（2026-12-02 起）

来源：决策人 2026-12-02 定方向——视频 SDK 需要支持 RK3588 与 Linux，硬件由决策人提供、可自行测试。立项与任务见 `openspec/changes/sdk-cross-platform-delivery/`。本文按平台登记探路与验证读数；设备地址、口令与本地脚本只放仓内忽略目录，不写进公开记录。

## 结论

- 第一批（编译打通与回归）已在四个环境上验证：Windows x64、Linux ARM64 真机、Linux x86_64 容器、安卓 ARM64（交叉编译后在 RK3588 平板实跑），格式、静态检查、工作区测试与发布构建的真实退出码全部为 0，Windows 行为零变化。
- 第二轮验证查出并修复一个真实缺口：非 Windows 的单调时钟原是占位值，过期与计时在新平台全不生效。
- 功能层只有探针读数：两个新平台上装载、初始化、查询、关闭各两轮通过，官方 C 推理示例各完成一次 CPU 推理。运行库文件名仍是 Windows 名（FFmpeg 靠软链过渡），软解、抓拍、并发等正式读数要等第二批完成后按交付形态重取。
- 安卓版 FFmpeg 尚未构建；Jetson 的 CUDA 推理与硬解、RK3588 的 NPU 推理不在本包。

## 硬件与环境

| 对象 | 实测 | 用途 |
| --- | --- | --- |
| Linux ARM64 真机两台 | 英伟达 Jetson Orin，Ubuntu 22.04，内核 5.15，6 核，7.4GB 内存；系统 FFmpeg 为 libavcodec 58（旧主版本） | 主探路与功能验证 |
| RK3588 平板 | 安卓 12（arm64-v8a，SDK 32，userdebug），8 核，7.7GB 内存；固件带 NPU 运行库（`librknnrt.so` 与 `rknn_server` 在运行） | 安卓交叉编译产物的实跑 |
| x86_64 Linux 容器 | 本机 Docker，Debian bookworm 镜像，Rust 1.97.1 | Linux x86_64 编译与 CPU 路径检查 |
| 网络 | 两台 Linux 真机访问不到 GitHub；Rust 工具链与 crate 经国内镜像获取（Cargo.lock 没有 git 依赖） | — |

本机没有 x86_64 Linux 真机：Linux x86_64 的显卡路径没有设备可验。

## 第一批：编译打通与回归（入库版本）

每一步都重定向落日志后单独取真实退出码，不经管道。测试口径：Windows 跑受影响的五个 crate，其余环境跑全工作区且不中断；忽略项是需要真实运行库或现场设备的门，各环境相同为 92 项。

| 步骤 | Windows x64（本机） | Linux ARM64 真机 | Linux x86_64 容器 | 安卓 ARM64 |
| --- | --- | --- | --- | --- |
| 格式检查 | 0 | 0 | 0 | 不单独跑（与左侧同一份源码） |
| 静态检查（全工作区、全目标、`-D warnings`） | 0 | 0 | 0 | — |
| 测试 | 513 通过 / 0 失败 / 92 忽略（13 个套件） | 497 / 0 / 92（19 个套件） | 497 / 0 / 92（19 个套件） | 13 个测试可执行文件在平板上运行：497 / 0 / 92，逐个退出码 0 |
| 发布构建（两个动态库） | 0，产出 `am_camera.dll` 与 `am_vision.dll` | 0，无告警；`libam_camera.so` 6,562,544 字节，`libam_vision.so` 2,855,456 字节 | 0；`libam_camera.so` 7,126,240 字节，`libam_vision.so` 3,013,488 字节 | 0；`libam_camera.so` 6,896,192 字节，`libam_vision.so` 3,077,760 字节 |
| 静态门与动态库层门 | 来源指纹、ABI 冻结、绑定、零值语义、文档覆盖、接口生成一致性、许可清单全部 0；对重建的两个 DLL 跑版本门（4 项）、文件属性回读、发布冒烟、生命周期（400 轮并发，导出 104 与 67）、真实模型推理、解码、绑定装载，全部 0 | — | — | — |

安卓的构建方式：本机用 NDK r27c 交叉编译到 aarch64-linux-android（按 API 30 链接），`cargo check --workspace --all-targets` 0，`cargo test --workspace --no-run` 0，两个动态库构建 0；测试可执行文件逐个推到平板运行，不经 cargo。

Windows 与其余环境的通过数不同（513 对 497、141 对 139 等）是因为 Windows 多出只在 Windows 有意义的用例（如资源编译器相关），不是新平台漏跑。

### 第二轮验证查出的问题

第一轮修复后四路验证各跑一遍，新平台暴露出下面几处，已一并修复并重跑全绿：

1. **非 Windows 的单调时钟是占位值**。`crates/sdk-support/src/clock.rs` 在非 Windows 分支直接返回极小值，49 处调用点里的过期清理、采样间隔、耗时统计因此全部失效；两条过期清理测试首先失败。改为系统单调时钟（`CLOCK_MONOTONIC` 毫秒，同机各进程时基一致，与 Windows 分支的 QPC 原始时基同义），为此在非 Windows 目标上给 `am-sdk-support` 加了 `libc` 直接依赖（它本来就在依赖图里；`Cargo.lock` 只多一行，Windows 包不变，许可清单经生成器重生成）。
2. 一条测试把 OpenVINO 运行库文件名写死为 Windows 名，改为按平台取值；临时目录名带进程号，上一轮异常退出留下的旧文件不再让收尾失败。
3. ARM64 的 `c_char` 是无符号，一处测试的多余转换触发静态检查错误，改按 C 字符串读取。
4. 共享帧特性在非 Windows x64 上调用的是安全的不支持分支，7 处 `unsafe` 块被判多余；多余的告警按平台条件放行。
5. 构建脚本在非 Windows 目标上每次都提示「版本资源未嵌入」。版本资源是 Windows 专有概念，其余平台无资源可嵌属正常形态，不再告警；Windows 目标的判定不变。

## 功能探路读数（探针，未入库构建）

以下读数采于第一批源码的工作区构建，运行库文件名尚未按平台取值（FFmpeg 目录以 Windows 风格文件名的软链提供），属探路性质，不替代第 3 组的正式验证。

| 检查 | Linux ARM64 真机 | RK3588 平板 |
| --- | --- | --- |
| 装载→版本查询→初始化→能力与后端查询→关闭，两轮 | 通过，0 失败；目标名 `aarch64-unknown-linux-gnu`，共享帧状态为「平台不支持」 | 通过，0 失败；目标名 `aarch64-linux-android`，共享帧状态为「平台不支持」 |
| 官方 C 推理示例 `sdk/examples/inference.c` | 本机编译器带 `-Wall -Wextra -Werror` 编译通过，用 Linux aarch64 的 ONNX Runtime 1.24.1 完成一次 CPU 推理（输出逐值等于输入），退出码 0 | NDK 编译器同口径编译通过，用安卓版 ONNX Runtime 1.24.1 完成一次 CPU 推理，退出码 0 |
| 相对路径的运行库目录 | — | 初始化返回 `sdk.invalidArgument`（合同要求绝对路径），属预期 |

ONNX Runtime 的来源：Linux aarch64 取自官方 PyPI wheel 的 1.24.1；安卓取自 Maven Central 的官方包 `onnxruntime-android-1.24.1.aar`（公布的 SHA-1 与下载件一致）。

官方 C 生命周期示例 `sdk/examples/lifecycle.c` 两个新平台都能编译，但按现状跑不通，原因在示例而不在库：它请求了共享帧，而新平台按合同对这一请求返回不支持码（6）；另外它断言初始化错误消息整串等于状态名，而消息早已附带详情文本——这条断言在 Windows 上对重建的 DLL 同样失败，属既有缺陷。两项登记在任务清单第 4 组。

## 未验与边界

- 软解、抓拍、节拍、并发装载与关闭、不支持能力的明确返回码：新平台均未取正式读数。
- Linux x86_64 只有容器，没有真机；显卡路径无设备可验。
- 安卓版 FFmpeg 未构建，安卓上的相机功能未验。
- Jetson 的 CUDA 推理与硬解、RK3588 的 NPU 推理不在本包。
- 本机没有 OpenSpec 命令行工具，立项文件未经 `openspec validate` 校验。

## 文档核对

第一批不涉及对外交付物变化：双语 README、`sdk/INTEGRATION.md`、`docs/SUPPORT.md` 的平台支持口径不变（仍是 Windows x64，其他平台另验），本批不改；CHANGELOG 的 Unreleased 与交付状态页已登记。绑定、示例与接入文档的改动排在第 2、4 组。

## 证据位置

`.local/hardware/probe/`（本地，不入库）：设备清单读数、探路脚本、各轮检查与测试日志；`.local/hardware/probe/functional/` 与 `android/functional/` 为功能探针源码与读数；Windows 动态库层门读数在 `.local/hardware/probe/host-dll/`。
