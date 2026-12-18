# 外部语言示例

开发版 C# 支持 `ContinuousJpeg` 拉取连续快照、`SubmitEncodedBatch` 提交 JPEG/PNG 批次，以及双库 `GetStats()` 和 `GetLimits()`。

```csharp
using (var sub = source.ContinuousJpeg(40))
using (var frame = sub.Pull(5000)) {
    var jpeg = frame.CopyJpeg();
    var items = model.SubmitEncodedBatch(new[] { jpeg }, false, prep, BatchMode.Split);
    // 对成功项取回并确认结果，失败项检查 RejectCode。
}
```

完整生命周期见仓库 `scripts/sdk/csharp-capture-batch.cs`。

开发版 C# 绑定可在初始化前分别查询双库。示例中两个调用各自只装载所查询的库。

```csharp
foreach (var info in new[] { AmrtSdk.SdkVersion.Camera(), AmrtSdk.SdkVersion.Vision() })
    System.Console.WriteLine("{0} ABI {1}.{2} {3}", info.PackageVersion,
        info.AbiMajor, info.AbiMinor, info.BuildTarget);
```

当前 FrameBraid 源码的完整接入见 [INTEGRATION.md](../INTEGRATION.md)，英文用户先读 [Getting started](../../docs/GETTING_STARTED.md)。当前仓库的 `include/bindings/examples` 均在 `sdk/` 下；旧平铺包是另一种布局。尚未公开发布 FrameBraid Windows 包。

本页令 `$SDK_ROOT` 指向含 `include/bindings/examples` 的那层。以下按仓库根目录及已构建的 DLL 演示，运行库目录由调用方准备。SDK 不附权重，inference 示例使用固定 `1×3×2×2` FLOAT Identity 模型，不能直接换成 YOLO；业务模型的真实图像入口见接入说明。

```powershell
$SDK_ROOT = Join-Path (Get-Location).Path 'sdk'
$DLL_DIR = 'D:\FrameBraid-build\release'
$LIB_DIR = $DLL_DIR
$ORT_DIR = 'C:\FrameBraid-runtime\onnxruntime-cpu'
$FFMPEG_DIR = 'C:\FrameBraid-runtime\ffmpeg'
$WORK = 'C:\MyFrameBraidApp'
$MODEL = 'C:\Models\image-identity.onnx'
New-Item -ItemType Directory -Path $WORK -Force | Out-Null
python "$SDK_ROOT/examples/inference.py" --dll-dir "$DLL_DIR" --runtime-dir "$ORT_DIR" --model "$MODEL"
```

若需自行生成 Identity 测试模型，源码包含 `scripts/sdk/generate-tensor-samples.py`，该生成工具需要 onnx Python 包，SDK 正常运行本身不需要安装它。模型名称、形状及输出语义与调用代码必须一致。

## C#

```powershell
$sources = (Get-ChildItem "$SDK_ROOT/bindings/csharp/*.cs").FullName
$csc = Join-Path $env:WINDIR 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
& $csc /nologo /platform:x64 /warnaserror "/out:$WORK/Inference.exe" $sources "$SDK_ROOT/examples/Inference.cs"
$env:PATH = "$DLL_DIR;" + $env:PATH
& "$WORK/Inference.exe" "$ORT_DIR" "$MODEL"
```

封装可纳入自己的 .NET 项目，无 NuGet 依赖。SafeHandle/using 不代替正常关闭屏障；父资源在子资源之后释放，长期数据须复制，不使用失效指针。

## C / C++17

在 x64 Native Tools 环境中设置同名环境变量，再执行：

```bat
cl /nologo /utf-8 /W4 /WX /I "%SDK_ROOT%\include" "%SDK_ROOT%\examples\inference.c" /Fe:"%WORK%\inference_c.exe" /Fo:"%WORK%\inference_c.obj" /link /LIBPATH:"%LIB_DIR%" am_vision.dll.lib
cl /nologo /utf-8 /std:c++17 /EHsc /W4 /WX /I "%SDK_ROOT%\include" "%SDK_ROOT%\examples\inference.cpp" /Fe:"%WORK%\inference_cpp.exe" /Fo:"%WORK%\inference_cpp.obj" /link /LIBPATH:"%LIB_DIR%" am_camera.dll.lib am_vision.dll.lib
set PATH=%DLL_DIR%;%PATH%
"%WORK%\inference_c.exe" "%ORT_DIR%" "%MODEL%"
"%WORK%\inference_cpp.exe" "%ORT_DIR%" "%MODEL%"
```

C 示例检查返回码；C++ 示例用 RAII 保持所有权和依赖顺序。同一个 C ABI 供各语言调用，不引入编译器专属 C++ ABI。运行库目录通过初始化显式传入，不能装到 System32 或依赖开发机 PATH 隐式补齐。

## Linux 与安卓

Linux 直接链两个 `.so`，告警口径与 Windows 相同，运行期用 rpath 定位，不装进系统目录。`$DLL_DIR` 为两个 `.so` 所在目录，`$WORK` 为编译输出目录，`$ORT_DIR` 为 ONNX Runtime 目录（`libonnxruntime.so` 所在目录），`$MODEL` 为 Identity 模型路径：

```bash
gcc -std=c11 -Wall -Wextra -Werror -I"$SDK_ROOT/include" "$SDK_ROOT/examples/lifecycle.c" -o "$WORK/lifecycle" -L"$DLL_DIR" -lam_camera -lam_vision -Wl,-rpath,"$DLL_DIR"
gcc -std=c11 -Wall -Wextra -Werror -I"$SDK_ROOT/include" "$SDK_ROOT/examples/shared_frame.c" -o "$WORK/shared_frame" -L"$DLL_DIR" -lam_camera -lam_vision -Wl,-rpath,"$DLL_DIR"
g++ -std=c++17 -Wall -Wextra -Werror -I"$SDK_ROOT/include" "$SDK_ROOT/examples/inference.cpp" -o "$WORK/inference_cpp" -L"$DLL_DIR" -lam_camera -lam_vision -Wl,-rpath,"$DLL_DIR"
"$WORK/lifecycle"                        # 仅共享帧路径，不需要 ONNX Runtime
"$WORK/lifecycle" "$ORT_DIR"             # 带运行库目录跑完整生命周期检查
"$WORK/shared_frame"
"$WORK/inference_cpp" "$ORT_DIR" "$MODEL"
```

共享帧池只在 Windows x64 实现：`lifecycle` 不带参数在 Linux 与安卓以 3 退出并打印说明，`shared_frame` 与 `inference_cpp` 以 3 退出；带运行库目录的初始化各平台一致。安卓用 NDK 的 clang 同口径编译，`adb push` 后在设备 `/data/local/tmp` 下运行，初始化传入的运行库目录必须是设备上的绝对路径。安卓可执行文件默认只在系统目录找共享库：链接时用 `-Wl,-rpath` 写入设备上两个 `.so` 的部署目录（`$RT_DIR`），不需要把库装进系统目录；C++ 示例另加 `-static-libstdc++`，因为 NDK 的 clang++ 默认要求 `libc++_shared.so`，用户目录同样找不到，静态链入可去掉这份运行期依赖。安卓命令：

```bash
aarch64-linux-android30-clang -std=c11 -Wall -Wextra -Werror -I"$SDK_ROOT/include" "$SDK_ROOT/examples/lifecycle.c" -o "$WORK/lifecycle" -L"$DLL_DIR" -lam_camera -lam_vision -Wl,-rpath,"$RT_DIR"
aarch64-linux-android30-clang++ -std=c++17 -Wall -Wextra -Werror -static-libstdc++ -I"$SDK_ROOT/include" "$SDK_ROOT/examples/inference.cpp" -o "$WORK/inference_cpp" -L"$DLL_DIR" -lam_camera -lam_vision -Wl,-rpath,"$RT_DIR"
adb push "$WORK/lifecycle" "$WORK/inference_cpp" /data/local/tmp/
adb shell /data/local/tmp/lifecycle /data/local/tmp/onnxruntime
```

`$DLL_DIR` 是链接用的本地 `.so` 目录（与推到设备的那一批同源），`$RT_DIR` 是这批 `.so` 在设备上的绝对目录。

安卓与 Linux 上随包的两个库带不可卸载标记：`dlclose` 只递减引用计数、不真正卸载，一个进程里装载一次即可；需要彻底重置时重启进程。安卓的原因是系统不回收动态库卸载后留下的线程键（每个进程只有一百多个），不带标记时反复卸载重装十几次后进程中止；Linux 的原因是系统 C 库的一个已知缺陷（2023 年底已在上游修复，实测的 Ubuntu 22.04 版本不含），ARM64 上卸载后重新装载，新线程第一次访问即进程中止。

平台范围与退出码（四个平台各条均为实测读数；Linux 两列同为按合同的共享帧拒绝分支）：

| 用例 | Windows x64 | Linux x86_64 | Linux ARM64 | 安卓 |
| --- | --- | --- | --- | --- |
| `lifecycle`（不带参数） | 0 | 3 | 3 | 3 |
| `lifecycle <运行库目录>` | 0 | 0 | 0 | 0 |
| `lifecycle a b` | 2 | 2 | 2 | 2 |
| `shared_frame` | 0 | 3 | 3 | 3 |
| `inference_cpp <运行库目录> <模型>` | 0 | 3 | 3 | 3 |
| `inference.c`、`lifecycle.cpp` | 0 | 0 | 0 | 0 |

编译器：Windows x64 为 MSVC cl（`/W4 /WX`，C 加 `/std:c11`）；Linux x86_64 容器为 gcc/g++ 12.2（Debian），Linux ARM64 真机为 gcc/g++ 11.4.0（Ubuntu 22.04）；安卓为 NDK r27 的 `aarch64-linux-android30-clang`，实测机型为 RK3588 平板（Android 12，aarch64）。

## 相机与所有权

`camera.py` 默认单次 ISAPI 抓图，`--rtsp` 拉一张真实解码帧。凭据由调用方安全注入 `AM_SDK_SOURCE_URL/AM_SDK_USERNAME/AM_SDK_PASSWORD`，不写进地址或脚本，不由 SDK 持久化。连续抓图/完整 AU 解码/编码包订阅见低层 `amrt_sdk.py`。

推理同步和异步均需处理请求 ID；异步 `wait → fetch → ack` 后，每个外持结果仍须 release。`ack` 释放缓存责任，不替代外持拥有者释放。共享帧须保持 publication/源/帧/代次身份；显式仅共享帧且无运行库目录可不安装 ORT，不能据此执行模型。

## 依赖错误

SDK 尚未加载时由 Python `SdkLoadError`、C# `SdkLoadException` 或调用方原生加载层报告；保留原始异常/系统码，不能调用尚未加载的 SDK。Windows 126 不直接等于 VC++ 缺失。SDK 已加载后的初始化或异步失败用既有结构化错误接口查消息、来源和重试属性。

独立源码另附验证脚本，按 `--help` 显式提供自有样本与输出目录。示例、有限 SDK 测试和真实相机/现场验收分别记录，不用静态编译通过代替实际调用。
