# Jetson Orin NX v0.10.0 设备验证记录（2026-12-09，议题 #42 第一批）

v0.10.0（2026-12-09 发布）在第二台 Jetson 设备上的验证数据整理，对应议题 #42「Jetson CUDA 推理与硬解可行性」第一批设备验证的 Orin NX 批。受验提交 `7620eed18d7d2d5ddd75ab4bc2e358957fe9b50e`（＝v0.10.0 定版＝主干合并提交，C ABI 2.2＝131074）。设备代号 **jetson-orinx**（Jetson Orin NX Engineering Reference Developer Kit Super，Ubuntu 22.04.5，L4T R36.4.3，rustc/cargo 1.97.1 专用工具链，本批新装）；对照机代号 **jetson-nano**（Jetson Orin Nano，v0.10.0 读数见 `.local/evidence/sdk-v0100-release-20261209/final/linux-arm64/README.md`，本仓转写见 [v0100 发版门验证记录](v0100-release-20261209.md) §4）。逐门命令、真实退出码与原始日志以证据目录为准（`.local/evidence/issue42-orinx-20261209/`，本地留档不入库），本文为读数转写；与证据冲突时以证据为准。全部命令经脚本经 ssh 执行，每步退出码由设备侧脚本或主机侧单独特取（`echo EXIT=$?`），非管道吃码。

## 1. 设备盘点（只读，开工前基线）

| 项 | 读数 |
| --- | --- |
| 板型 | Jetson Orin NX Engineering Reference Developer Kit Super |
| 系统/内核 | Ubuntu 22.04.5 LTS / 5.15.148-tegra aarch64 |
| L4T | R36 (release), REVISION 4.3 |
| CUDA 驱动/用户态 | `libcuda.so.1` 三路在场；/usr/local/cuda release 12.7（V12.7.0），libcudart/libcublas ldconfig 在册 |
| cuDNN | 9.3.0.75（cuda-12，dpkg 在册） |
| python 环境 | 3.10.12；numpy 1.23.5、cv2 4.10.0、onnxruntime 1.23.0（providers 含 Tensorrt/CUDA/CPU） |
| CPU 拓扑 | present=0-5（6 核）、online=0-3（4 核）、nproc=4、nvpmodel=15W |
| 负载/会话 | load 0.18/0.08/0.01；桌面登录 1 个；无 docker；无 DISPLAY |
| 磁盘 | 116G 总量，开工 75G 空余（32%）；收尾 73G（34%） |

构建工具 gcc 11.4.0 / make 4.3 / pkg-config 0.29.2；开工前无 cargo、无专用工具链目录残留；专用工作目录开工前不存在。盘点证据 `logs/o0-inventory.raw`（EXIT=0）。

## 2. 传输与源码核验

- 传输件主机/设备两侧 sha256 全部一致：v0100-main-7620eed.bundle `0b94deb7…96023d`；FFmpeg 解码档 `bf796f59…445d686`（＝发版附件表 #12）、编码档 `8eeb3615…f50e8`（＝#13）、ORT CPU 档 `0587c377…1d46b`（＝#14）；onnxruntime_gpu-1.24.0-cp310 wheel `d980b934…ce0950`（＝第三方材料登记值，设备侧重算一致）。传输备注：FRP 隧道单连接大文件两次中断，GPU wheel 改 15MB 分片传输后设备侧重拼，重拼哈希与登记值一致。
- 检出核验：clone/checkout EXIT=0/0、HEAD=`7620eed18d7d2d5ddd75ab4bc2e358957fe9b50e`、bundle verify（仓内）EXIT=0、`git status --porcelain` 空、workspace version=0.10.0、CHANGELOG 定版段第 5 行 `[0.10.0] - 2026-12-09`、Cargo.lock SHA-256 `bde234800c9a2327f8c9a9c8b011c8fe2f08dcdc28216d354a38a7673bddac95`（与对照机同值）。
- CLI 资产：ffmpeg/ffprobe 自对照机只读复制（2026-12-09 授权），两侧哈希一致、ldd 无缺件、`--version` 退出码 0；与对照机那轮门清单所用为同一对二进制原件；对照机侧全程只读，中转临时目录已清。

## 3. 工具链与构建（与 Orin Nano 对照）

| 项 | jetson-orinx（本批） | jetson-nano（对照） | 判定 |
| --- | --- | --- | --- |
| rustup/cargo/rustc | 1.97.1（专用 RUSTUP_HOME/CARGO_HOME） | 1.97.1 | 一致 |
| 冷构建 | 133 秒 | 124.5 秒 | 同量级 |
| libam_camera.so | 4,655,992 B／`3a639f05…a04407a` | 4,655,992 B／`7a53c281…fea79234` | 字节数逐位同、哈希不同（构建非逐字节可重现，预期内） |
| libam_vision.so | 3,007,936 B／`b50f0d87…a804e947` | 3,007,936 B／`692608d9…dd82e4ce3` | 字节数逐位同、哈希不同（同上） |
| 导出计数 amc_/amv_ | 104 / 67 | 104 / 67 | 一致 |
| 全哈希提交戳 | camera=1、vision=1；旧提交戳（`70ec88c`/`5b78fb6`/`f1fbb47`/`6019da9`/`d0e36a2`）全 0 | 各 1；全 0 | 一致 |
| 库内 `/home/` 计数 | 0 / 0（路径重映射 `/cargo-home`、`/src` 生效） | 0 / 0 | 一致 |
| build-record | sdkVersion=0.10.0、sourceCommit=`7620eed…`全哈希、exitCode=0、glibc 2.35、shared-frames 特性 | 同 | 一致 |

## 4. 设备用例电池与非忽略套件

| 项 | 退出码 | 关键读数 | 判定 |
| --- | --- | --- | --- |
| 非忽略全量 am-vision（CPU 库环境） | 0 | 50 秒 | 绿 |
| 非忽略全量 am-vision-ffi | 0 | 20 秒 | 绿 |
| a1 驱动探测枚举 | 0 | 枚举到 Jetson CUDA 设备 | 绿 |
| a2 驱动探测诚实缺驱 | 0 | 缺驱动如实上报 | 绿 |
| b2 无驱动恒否 | 0 | 无驱动文件时 `cuda_available` 为否 | 绿 |
| d1 平台门（管线不可用） | 0 | 有 CUDA 运行库时管线仍按平台门不可用 | 绿 |
| c1 严格 CUDA 落位（GPU 包 capi 全套） | 0 | actual_backend=2、无回退（首轮红＝解包只放主库、缺 CUDA 提供器库；补齐全套后绿） | 绿 |
| c2 CPU 包遮蔽上报（CPU 库） | 101／101（复跑） | ORT CPU 运行库装载期即中止——设备条件红（见 §7） | 红-设备条件（对照机同用例绿） |
| c3 CPU 对照臂（预期失败） | 101 | 严格 CUDA 在 CPU-only 运行库按设计不可落位 | 预期负读数（与对照机同读数） |
| d2 平台门（FFI 非忽略） | 0 | 能力位跟随平台门＋aarch64 构建目标自检 | 绿 |
| e1 FFI 三设备用例（串行） | 0 | 能力位不置位＋GPU 帧入口 notSupported＋级联入口 notSupported，3/3（并行轮两红：GPU 包目录不全同 c1 已补；15W 在线 4 核下两 CUDA 会话线程预算 5>4 被拒——串行为门判据外跑法适配，不构成放宽） | 绿 |

## 5. 37 门——GPU 库口径（ORT=GPU wheel capi 全套，FF/ENC=发布档解包，NOENC=1）

首轮 33/37 绿；四红复跑后 **36/37 绿＋1 设备条件红**。

| 口径组 | 读数 |
| --- | --- |
| 基线 31 门＋编码档正向 3 门＋解码档不支持模式 3 门 | 除下述红外逐门退出码全 0 |
| 首轮四红（24a/24b/25/46） | 24a/24b（解码硬件优先/软硬对照）＝样本缺 frame-main.h265/frame-main10.h265，补件后复跑绿；25（相机抓取）＝夹具图片尺寸不合，按门内同款命令现生成夹具后复跑绿；46（通知缓冲）复跑同红＝设备条件红（见 §7） |
| 长耗时门与对照机对读 | 28-camera-transport 20s、29-rtsp-reconfigure 18s、47-rtsp-fault-matrix 26s、53-probe-budget 8s、68-stream 38s——与对照机逐门同秒 |
| 计时门 65-baseline-decode | 退出码 0，读数按参考值记（设备桌面在用、非安静窗口）：1440p SDK p50=25.486ms／p95=25.938ms vs cv 21.822ms／22.029ms；2160p SDK p50=46.750ms／p95=47.126ms vs cv 46.949ms／47.194ms——与对照机（1440p 27.078/28.785、2160p 49.708/50.324）同量级。无计时漂移红门、无复跑 |

运行库身份声明：本口径 ORT 依赖门（34/35/36/37/38/45/46/50）所用运行库为 GPU wheel（jetson-ai-lab 专建 1.24.0）自带 libonnxruntime.so＋全套 capi，与对照机门清单所用发布 CPU 库（SHA-256 `31d6df98…315ee0`）身份不同；替代原因即 §7 设备条件红，判据未放宽。

## 6. 37 门——CPU 库口径（ORT=发布 CPU 运行库；其余同 §5）

| 组 | 退出码 | 数 |
| --- | --- | --- |
| 29 门（非 ORT 依赖，含 24a/24b/25 修复后） | 0 | 29/29 |
| 34/35/36/38/45/46（ORT 依赖） | 134（SIGABRT） | 6 红 |
| 37-backends、50-module-lifecycle（门脚本捕获子进程崩溃后断言失败） | 1 | 2 红 |
| 合计 | — | **28/37 绿、9 红** |

9 红全部为 ORT 依赖门、原因同根（§7 设备条件红）；37-backends 另有两处独立复现（探针臂＋GPU 轮首轮），34-camera-inference 定向复跑退出码 134 同断言。判据未放宽。

## 7. 设备条件红（两条，只陈述事实与证据位置）

本批两条红按设备条件如实登记、判据未放宽；根因分析与处置归诊断线另行登记，本文不下结论。

### 7.1 发布件 ORT CPU 运行库初始化中止

- 事实：v0.10.0 发布件锁定的 ORT CPU 运行库（manylinux wheel 1.24.1，SHA-256 `31d6df98d3a2942ce10472109f988037f330dad6cb1c19e214fd2b1327315ee0`）在本设备运行库装载期（动态装载时的静态初始化，运行库内 CPU 拓扑表的全局构造）即 SIGABRT（退出码 134），早于任何 API 调用；断言文本 `std::vector<unsigned int>::operator[] Assertion '__n < this->size()' failed`，先导 cpuid unknown-vendor 警告；无 SDK 参与（裸复现脚本不经 SDK 直接调用，退出码 134）。2026-12-09 诊断更正：崩点为装载期静态初始化，非环境创建层（详见 [ort-cpu-abort-20261209](ort-cpu-abort-20261209.md)；原始读数不变）。
- 复现与不绕过读数：加 `OMP_NUM_THREADS=1` 同断言、退出码 134（不绕过）；SDK 产品路径 c2 用例带显式线程数仍中止（退出码 101／101）；37-backends 探针臂子进程同断言。
- 跨机对照事实：同一字节库（与对照机门清单所用逐位同哈希，18,559,840 B）在核全在线的对照机上同一探针同调用无中止、无断言、无 cpuid 警告——「同库、异机、异结果」。
- 相关设备拓扑读数：present=0-5（6 核）、online=0-3（4 核）、nproc=4、nvpmodel=15W（只读盘点与拓扑日志在案）。
- 证据位置：`.local/evidence/issue42-orinx-20261209/` 下 `logs/`（裸复现日志两机各一份；另含 `cpu-topology.log`（拓扑）、`c2-omp-summary.log`（产品路径）、`probe-37-backends.log`（探针臂））、`unpacked/work/gates-cpu/`（CPU 库口径逐门日志）。

### 7.2 在线核不足时默认线程预算被拒（门 46）

- 事实：GPU 库口径 37 门中 46-notification-buffers 首轮与复跑同红（退出码 1）：回调线程准入按 `extra+1+parallel(4) > total(4 在线核)` 判据（scheduler.rs add_callback_thread）按设计拒绝；对照机核全在线（total≥6）同门过。FFI 并行轮 e1 两 CUDA 会话线程预算记账 5>4 被拒（scheduler.rs:158 同判据），改串行跑法后绿——串行为门判据外跑法适配，不构成放宽。
- 定性口径：产品判据按设计生效，触发条件为本设备在线核数（4）低于该门并发形状所需；非产品缺陷、非判据放宽。
- 证据位置：`unpacked/work/gates/`（GPU 轮逐门日志，46 门两轮）、`tests-logs/e1-rerun2.log`（FFI 串行轮）。

## 8. 红门与复跑汇总

| 红 | 口径 | 处置 |
| --- | --- | --- |
| 46-notification-buffers | GPU 库轮 | 复跑同红；设备条件红登记（§7.2），不放宽 |
| c2 CPU 包遮蔽上报 | 用例 | 复跑（OMP 臂）同红；设备条件红登记（§7.1） |
| 24a/24b/25 | GPU 库轮首轮 | 我方资产/夹具缺口，修复后复跑全绿 |
| 34/35/36/37/38/45/46/50 | CPU 库口径轮 | 全部 ORT 依赖门，SIGABRT（34 有定向复跑）；设备条件红登记（§7.1） |
| 无计时漂移红门 | — | 计时读数按参考值记 |

## 9. 未验项（如实）

- `jetson_clocks` 状态未记录（本批盘点含 nvpmodel 与负载，未含该项）。
- 同模型 CPU EP 对 CUDA EP 时延对照与正确性容差对照（MET-2 口径）未做；本设备 CPU 运行库无法出数（§7.1），对照排期进行中。
- cuDNN 错配臂未复现（本批设备 cuDNN 9.3.0.75 与 GPU 包兼容，无错配件注入场景）。
- 计时读数均为参考值口径（设备桌面在用、非专用安静窗口），不作性能声明。
- 硬解（NVDEC 路径）不在本批范围；CPU 线与 GPU 线同一输入的数值对照未做。

## 10. 收尾与证据清单

- 本批派生远端进程收尾＝0（瞬照与实时复核、按名残留检查均为 0）；未用 root、未改系统设置、只跑无界面测试；未动对照机既有目录（只读复制两 CLI 原件＋只读探针执行，中转临时目录已清）。一次跑法失误（CPU 轮误用 GPU 轮门目录）当即按自有进程树终止，设备无残留，GPU 轮权威记录在 `logs/o6b-gates-gpu.raw`，被混染目录原样留档。
- 设备专用目录保留到本批收尾统一清理（检出与构建产物 1004M、工具链 715M、GPU wheel 解包 165M、样本资产 80M、运行库 12M）。
- 证据目录 `.local/evidence/issue42-orinx-20261209/`：`scripts/`（o0–o8＋h1-transfer 等）、`logs/`（各步真实退出码与原始输出）、`build/`（两库与构建记录）、`bundle/`（受验提交 bundle）、`samples/`、命令行工具中转副本目录、`device-evidence/evidence.tgz`（设备侧原字节包，SHA-256 `56550fa5…f276`，88,932 B，含家目录路径只留忽略目录）、`device-evidence/unpacked/`（脱敏副本，46 处替换、残余 0）。
