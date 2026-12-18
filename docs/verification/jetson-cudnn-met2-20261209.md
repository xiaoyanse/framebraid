# Jetson（Orin Nano）v0.10.0 cuDNN 错配臂与 MET-2 对照验证记录（2026-12-09）

> 第二批设备验证登记。受验提交 `7620eed18d7d2d5ddd75ab4bc2e358957fe9b50e`（v0.10.0 定版）。设备：第一台 Jetson（Orin Nano Engineering Reference Developer Kit Super，Ubuntu 22.04.5，L4T R36.4.7）。证据：`.local/evidence/issue42-batchB-20261209/`（README.md 逐项命令/退出码/读数/判定；device-evidence 原字节包＋脱敏副本）。专用目录 `~/v0100-jetsonb-20261209/` 保留到收尾统一清理。

## 1. 设备基线（OpenSpec §4-1 前半）

nvpmodel=25W（模式 1）、`jetson_clocks` inactive（只读读数，未改）、CPU present=0-5／online=0-5（6 核全在线）、libcuda.so.1 三路在场、系统 cuDNN **9.20.0.48-1**（cuda-12.9 包；与 tb15 批的 9.3.0.75 不同，设备侧外部升级，时点与原因不在本批信息内）、CUDA 工具包 12.6.11、负载 0.00（开工）。依赖复核：providers_cuda `NEEDED libcudnn.so.9` 等六件全部系统装载域解析（ldconfig/ldd 在案）。逐项命令与真实退出码见证据 README §0–§3。

## 2. cuDNN 错配臂（OpenSpec §4-3「版本错配」首次实测）

错配件：cuDNN 8.9.4.25 aarch64（NVIDIA Jetson 公共池 deb，SHA-256 `e6cbd1c4…3593da`；PyPI nvidia-cudnn-cu12 8.x 无 aarch64 轮子已核查留档），解包进专用目录不装系统；经 `LD_LIBRARY_PATH`（SDK 文档认可的发现路径）以 `libcudnn.so.9 → libcudnn.so.8` 符号链接先于系统 9.20 被发现。正控臂先绿：cargo 严格 CUDA 定向用例 EXIT=0（tb15 同款用例复现一致）；MET-2 CUDA 三轮 actual_backend=2／CUDA:0。

三情形实测（独立进程，真实退出码在案）：

| 情形 | 实际行为 | 对照 | 结论 |
| --- | --- | --- | --- |
| 三判据探测（错配在先） | 矩阵 row[2] hw=1 deps=1，与干净环境相同（判据只判 `libcudnn.so.9` 可发现，不判版本） | 与设计口径相符 | 探测按设计放行，错配由装载层捕获 |
| 严格 CUDA 定向 | rc=1025 `vision.backendStrictUnavailable`，stage=**provider_registration**（非文档推演的 model_session），native_code=1，无崩溃、不静默 | 错误键/人话/不静默/无崩溃相符；**失败阶段与 INTEGRATION.md 措辞不一致** | 部分相符——文档「会话提交阶段 model_session」需按实测改为「提供器装载阶段（provider_registration）」，归主线程裁决 |
| allow_fallback=1（[cuda,cpu]） | rc=0、CPU 当选、CUDA 失败如实带原因、fallback=true、不冒充 CUDA | 相符 | 回退语义按合同工作 |

装载器级机理：RTLD_NOW 下 providers_cuda 因 cuDNN 8 二进制缺 `libcudnn.so.9` 版本节点被拒（`version 'libcudnn.so.9' not found`），错配在 provider 装载阶段即暴露、到不了会话提交。cargo 交叉臂同款失败（EXIT=101）。

## 3. MET-2 时延与正确性对照（OpenSpec §4-2／§2，同模型同输入）

目标卡测前立（原值随证据 rounds.json identity 留档）：主目标＝CUDA 对 CPU 同步推理墙钟 p50/p95 改善测量、如实记录；保护指标＝CPU 线身份/返回码/输出指纹/时延量级可重复；每轮独立子进程、20 样本、3 轮交替、带负载采样。

| 后端 | 轮 | p50 ms | p95 ms | actual_backend | 负载（1 分钟线，前后） |
| --- | --- | --- | --- | --- | --- |
| CPU | 1/2/3 | 319.663／318.063／320.770 | 347.088／341.070／349.350 | 0／0／0 | 0.13→0.76 |
| CUDA | 1/2/3 | 87.758／84.049／97.130 | 112.620／111.174／111.349 | 2／2／2（CUDA:0） | 同窗口 |

- 主目标：CUDA 每轮 p50/p95 均优于 CPU（约 3.1–3.8x），三轮方向一致——登记为**带负载采样的参考读数**（设备桌面在用、非安静窗口，不冒充正式计时口径）。
- CUDA max 内 2499–2919ms 尾巴＝每进程首样本 EP/cuDNN 预热（每轮独立进程设计），p50/p95 不受影响，如实登记。
- 正确性（结构化对照，三轮全同）：CPU 与 CUDA 检测集合 18＝18 全匹配（conf≥0.25、中心距≤8px 匹配），bbox 最大差 0.192px、关键点最大差 0.193、置信度最大差 0.0015——数值一致性成立（fp32 跨 EP 量级）；输出指纹两后端各自三轮逐位稳定（CPU `c5172f86…`、CUDA `7a824a25…`），跨 EP 不逐位一致（槽位顺序差异，结构化口径对照为准）。
- 保护指标：CPU 三轮 p50 极差 2.7ms（<1%）、返回码 0、身份一致；两后端 actual_backend 如实回填（0/2），无冒充。
- CPU 与 GPU 运行库补丁号差异（1.24.1 对 1.24.0）：两线各自正常建会话与推理（同模型同输入同后端策略面），本批在同一设备同批实测两线并存行为，OpenSpec §2 的「同输入 CPU 与 CUDA 输出数值对照未做」由本节闭合。

## 4. 环境事件（如实登记）

- 本批 GPU 运行库解包初版漏拷 `libonnxruntime_providers_shared.so`，正控臂首跑红（provider_registration）；经 ort-diag 取 ORT 原生错误串定位后补件复绿，错配臂全部重跑。判据未放宽、产品代码零改动、检出全程 clean。
- 脚手架自错三处（fb_probe 输出结构 struct_size、MET-2 脚本模块路径与子进程参数）同批修正，均有失败轮记录。

## 5. 未验项

1. 错配臂「cuDNN 8 能过 RTLD_NOW 装载」形态（无版本节点构造件）下 ORT 层错误形态未取——本批错配件在装载器层即被拒。
2. cuDNN 9.20 与 GPU wheel 构建基线的长窗稳定性未测（本批单进程 20 样本量级）。
3. MET-2 读数为带负载参考口径；正式计时归发版门/安静窗口线。
4. 系统 cuDNN 9.3→9.20 升级的时点与原因属设备侧外部变化，未在案。
