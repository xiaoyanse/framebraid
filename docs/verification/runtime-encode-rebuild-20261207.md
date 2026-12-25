# FFmpeg Windows 编码档运行库重出登记（2026-12-07）

OpenSpec change `remove-encrypted-input` 请求二（Windows 运行库重出与登记）的验证记录。执行分支 `pm/runtime-rebuild-register`（自主干 `5b78fb6` 切出）。重出产物与门清单对照的原始读数由运行库重出线（tb-11）产出、经独立核对后在此登记；本批完成登记入库、材料锁换新、构建说明现行化与构建脚本开工自检；交付候选打包验证实跑未通过（真实退出码 1，受阻于两个既有材料对账缺口，待主线程裁决后修复匹配关系并复跑，见第 4 节）。证据目录：本机留档 `.local/tests/tb11-20261207-092819/`（重出产物与门清单）与 `.local/tests/tb12-20261207-121219/`（本批登记证据）。

## 1. 重出产物核对

归档 `.local/runtimes/ffmpeg-win-x64-encode-20261207/`：顶层 12 件（两份 COPYING、LICENSE.md、SHA256SUMS.txt、build-record.json、build.log、config.h、configure.args.json、configure.log、install.log、run.sh、x264-license/COPYING）加 `runtime/` 六个 DLL，与 SHA256SUMS.txt 全件一致。

| 文件 | SHA-256 | 字节 | 材料锁（换新后） |
| --- | --- | --- | --- |
| runtime/avcodec-63.dll | `f9ee483f9007e4b148773ea41bdf059e148dade4b116a36bc201cc82ce673fbe` | 4,318,208 | 一致 |
| runtime/avformat-63.dll | `d64fcd606efa233aba65d8134b8c424dc8a9353b3e38c28d67949317da153d5e` | 1,274,880 | 一致 |
| runtime/avutil-61.dll | `5a7eaa924a2fdba85c50239862d794fb65d0917b34f9c9ac6176ecaa3ab60b74` | 1,131,520 | 一致 |
| runtime/swresample-7.dll | `6972b45500ffe2a005d4db01cbcb407d6b94e3d048a158b039f09ef20cae0033` | 184,320 | 一致 |
| runtime/swscale-10.dll | `293163f4dc757b34f30903de0f59fd8a3fc30c16b59cac3c2b79fa3466455ef8` | 2,339,840 | 一致 |
| runtime/libx264-165.dll | `3cda80e1c872fe1aae0bc8cd62cec6bb729a0bac6365697488783ab48e7651d7` | 2,026,726 | 一致（未变） |

构建配置要点（构建记录 `encode-20261207.json`，与归档 build-record.json 逐字节一致，SHA-256 `7b744cecc85257bb96cff89e6e16b61770a0a4410a79a9a05484259612929e38`；入库前脱敏核对通过——记录内路径均为本仓公开路径，无账号名与设备信息）：GPL-2.0-or-later，协议 file、tcp、udp、rtp、http、rtmp（无 https/tls/schannel），编码器 libx264,aac，封装 mp4/mov/flv/rtmp，w32threads，x86 汇编开启，gcc 15.2.0-9（MSYS2），源码提交 `303510f9d1`（SHA-256 `5a106344…`）。`minimal-20261026.json` 原字节保留为历史记录（旧配方含 Schannel 与 https/tls）。

FFmpeg 五件的原生装载读数（与打包脚本 native 元数据同款代码实测，`tb12-20261207-121219/ffmpeg-native-metadata.json`）：五 DLL 全部装载成功，license 声明均为「GPL version 2 or later」，configuration 与构建记录一致、无 nonfree。

## 2. 材料锁换新映射（旧值→新值）

`sdk/third-party/materials-lock.json` 五件换新，换因为**重出去传输加密组件**（配方去 Schannel 与 https/tls 协议，新构建记录 `encode-20261207.json` 为凭据），非为过检查重算哈希：

| 文件 | 旧 SHA-256（上一批编码档构建） | 新 SHA-256（本次重出） |
| --- | --- | --- |
| avcodec-63.dll | `d88503190ff00e66288b4941bcc0ed7bd31dc445077a8bafbfe0417b2c3521e5` | `f9ee483f9007e4b148773ea41bdf059e148dade4b116a36bc201cc82ce673fbe` |
| avformat-63.dll | `81a35c8262cba94cf330943aa19754ef39865f7a6e32299c5ccf6a560fce95a6` | `d64fcd606efa233aba65d8134b8c424dc8a9353b3e38c28d67949317da153d5e` |
| avutil-61.dll | `dbad7b693f514af6490b6c20b69e2df3f7f83dcc8d216d8e087c19276073d47e` | `5a7eaa924a2fdba85c50239862d794fb65d0917b34f9c9ac6176ecaa3ab60b74` |
| swscale-10.dll | `929012a0a4866aa1b703e6fb809ca033b003929ea512a46832b125098ce4fa2b` | `293163f4dc757b34f30903de0f59fd8a3fc30c16b59cac3c2b79fa3466455ef8` |
| swresample-7.dll | `2550145ba1389c427430ac9e2c182dd495fd9c31b0ccf3c439bf7456b6af4bb5` | `6972b45500ffe2a005d4db01cbcb407d6b94e3d048a158b039f09ef20cae0033` |

`libx264-165.dll`（`3cda80e1…`）为 MSYS2 `mingw-w64-x86_64-libx264-0.165.r3222.b35605a-2` 软件包成员，字节不变、登记不变。scope 字段同步注明重出与构建记录位置。换新先例与结构沿用 v0.3.0 GPL 化提交 `1f8b8bf` 的口径（binaries 哈希直改、artifact 引用不变）。

## 3. 门清单对照（官方读数）

同一对发布库（`am_camera.dll` SHA-256 `20b7e230…`、`am_vision.dll` SHA-256 `ffaea7f5…`，受验提交 `ec8556e`），FF 与 ENC 同指新运行库 `ffmpeg-win-x64-encode-20261207`，34 道门与请求一验证批对照轮（旧 s5 编码档，`.local/tests/remove-encrypted-d2-20261207-111838/windows-gates.tsv`）**逐门退出码相同：33 道为 0，`67-archive` 两侧同为 1**。该红为编码档口径下门脚本固有：`scripts/sdk/test-archive.py` 的 `--read-runtime-dir` 按定义只收解码档，读回子进程先断言写入入口不支持；失败前读数两侧一致。基线口径（解码档做读回）该门通过（请求一验证批已登记）。主机当时有外部负载，计时类读数仅作参考。逐门对照表与命令见 `.local/tests/tb11-20261207-092819/gates-final/`（`comparison-table.md`、`out/exits.txt`、`out/*.log`）。**本对照不是「34 门全绿」，如实为逐门同码。**

## 4. 交付候选打包验证

照 `docs/RELEASE_CHECKLIST.md` 本地候选命令实跑（工作树内，`tb12-20261207-121219/package-run.log`）：

```
node scripts/sdk/package-delivery.mjs --dll-dir <工作树>/.local/build/current/release \
  --ffmpeg-dir .local/runtimes/ffmpeg-win-x64-encode-20261207/runtime \
  --ort-dir .local/runtimes/ort-ov-124-final --output <工作树>/.local/tests/tb12-package-20261207-122500
```

真实退出码 **1**，报错原文：`第三方运行库与固定发行材料不匹配：onnxruntime-directml/onnxruntime.dll`。前置步骤（SDK 双 DLL 与 FFmpeg 六件的 PE 检查、native 元数据装载）全部通过后，在对账第一步受阻。

**受阻原因为与本批改动无关的两个既有登记缺口**（主干 `5b78fb6` 上即如此，非本次换新引入）：

1. 材料锁 `binaries` 含 `onnxruntime-directml` 组三件（提交 `009d085` 登记），而 `scripts/sdk/package-delivery.mjs` 的 Windows 打包清单只有 `onnxruntime-cpu` 组一件（`package-delivery.mjs:254-259`），对账函数对锁内每条 binaries 硬性要求提供实件（`scripts/sdk/third-party-materials.mjs:94-98`），该组必然缺件报错。
2. 材料锁 `onnxruntime-cpu/onnxruntime.dll` 登记哈希 `66e62f7b…` 的实件在本机 `.local/runtimes/` 各目录均不存在（各 `onnxruntime.dll` 实测哈希均不符），完整对账无法在本机走完。

**FFmpeg 部分的等价对账证据**（打包脚本真实导出函数＋同口径复算，`tb12-20261207-121219/` 探针与读数）：

- `verifyThirdPartyMaterials`（`scripts/sdk/third-party-materials.mjs` 导出，与打包入口同一函数）以「DML 三件实件（哈希与锁一致）＋FFmpeg 前五件新实件」输入实跑：锁内许可文本指纹核验全过、DML 三件对账过、FFmpeg 前五件对账过，唯一失败点为 `onnxruntime-cpu` 缺实件（上述缺口 2）。
- FFmpeg 全六件（含 `libx264-165.dll`）对换新后材料锁逐件 SHA-256 复算：六件全部一致。
- FFmpeg 五件 native 元数据（license/configuration，见第 1 节）：license 全为「GPL version 2 or later」，不触发打包脚本 GPLv3/LGPLv3/LGPLv2.1 三个许可缺口检查；configuration 无 `--enable-nonfree`。

**待主线程裁决**：修复 Windows 打包入口与材料锁 DML/ORT 登记的匹配关系（打包清单补 DML 组与实件来源，或 DML 登记移出对账强制范围），修复后用本批换新的材料锁与归档运行库完整复跑打包。本批不改打包脚本（任务书写边界外）。

**裁决与复跑结果（2026-12-08 追记）**：主线程裁定走「DML 组验证专用豁免（packagingScope=verification-only）＋ORT CPU 改用 cp312 wheel 解包目录」组合，复跑已通过（真实退出码 0，五判据读数与 staging 偏离登记见 [complete-candidate-20261208.md](complete-candidate-20261208.md)）；本节上述两缺口定性维持原记录。

## 5. 构建脚本开工自检验证

`scripts/sdk/build-ffmpeg-runtime.py` 在参数解析后、任何下载/解压之前检查 `<msys-root>/mingw64/bin/pkg-config.exe`，缺失即失败并给补装指引（`pacman -S mingw-w64-x86_64-pkgconf`）。两场景实测（`tb12-20261207-121219/selfcheck-*.log`）：

| 场景 | 输入 | 真实退出码 | 读数 |
| --- | --- | --- | --- |
| 缺失环境 | 假 msys 根（无 pkg-config.exe） | 1 | `ValueError: MSYS2 MinGW64 缺少 pkg-config（未找到 …）；configure 需要它探测 libx264，缺失会导致构建白跑。请先在 MSYS2 MinGW64 shell 执行 pacman -S mingw-w64-x86_64-pkgconf 补装后再运行本脚本` |
| 在场环境 | 本仓 `.local/tools/msys64`（pkg-config.exe 在场）＋不存在的源码归档 | 1 | 报错为归档不存在（`FileNotFoundError … nonexistent-archive.tar.gz`），未触发 pkg-config 提示——证明自检通过并走到后续步骤 |

未真跑 configure、未做完整构建。

## 6. 静态门禁读数（全部真实退出码，日志在 `.local/tests/tb12-20261207-121219/`）

| 门 | 命令 | 退出码 | 读数 |
| --- | --- | --- | --- |
| fmt | `cargo fmt --all -- --check` | 0 | 干净 |
| clippy | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | 0 | 无警告（dev profile 4m53s） |
| 受影响测试 | — | 不适用 | 本批零 Rust 代码改动（只动 Python 构建脚本一处自检、JSON、Markdown）；Python 构建脚本无单测先例，按任务书不新建测试文件，自检逻辑以第 5 节两场景实测代替 |
| 生成器 | `generate-abi.mjs --check` | 0 | 无漂移 |
| 生成器 | `generate-rust-abi.mjs --check` | 0 | 无漂移 |
| 生成器 | `generate-python-abi.mjs --check` | 0 | 无漂移 |
| 生成器 | `generate-csharp-types.py --check` | 0 | 无漂移 |
| 冻结 | `freeze-abi.mjs --check` | 0 | 通过 |
| 边界 | `check-boundary.mjs` | 0 | 通过 |
| 许可清单 | `collect-rust-licenses.py --check` | 0 | 通过 |
| 空白 | `git diff --check` | 0 | 干净 |

材料对账（third-party-materials 口径）：见第 4 节——锁内许可文本指纹核验与 FFmpeg 六件对账全部通过；完整入口受阻于两个既有登记缺口（非本批引入），无独立 CI 门禁条目，以打包入口的同一对账函数实证。

## 7. 「重出前」句全仓复检清单

| 位置 | 处置 |
| --- | --- |
| `docs/design/dual-dll-abi.md`（运行库档说明） | 改为「已按去除传输加密的配方重出并登记（2026-12-07，构建记录 encode-20261207.json）」 |
| `docs/MIGRATION.md`（ABI 1.9→2.0 未验项段，中英两句） | 改为「已按去除传输加密的配方重出并登记」 |
| `docs/RELEASE_STATUS.md`（顶部「加密接入已移除」条目） | 改为「已按去除传输加密的配方重出并登记，见下段与构建记录」 |
| `sdk/runtime/ffmpeg-build/README.md`（输入行） | 删「重出前仍含…」句，改为重出事实与构建记录引用 |
| `docs/RELEASE_STATUS.md`（请求一验证登记段末「重出与登记在另一批进行」） | **不改写**：该句是请求一合并当时（`5b78fb6`）的验证登记原文，属历史记录；重出完成状态由本批新增「运行库重出登记」段承接 |
| `docs/verification/sdk-dll-version-info-20261202.md` | **不改写**：历史验证记录按原字节原则保留 |
| `openspec/changes/archive/2026-12-25-remove-encrypted-input/design.md` | **不改写**：记录请求一当时的交付拆分决策（「本批不重出」与事实一致），重出完成状态由 tasks.md 第 6 节登记 |
| `openspec/changes/archive/2026-12-25-remove-encrypted-input/specs/camera-address-schemes/spec.md` | **不改写**：条件性需求条款（「重出前 SHALL 在合同与交付说明中写明」），条件已消失且需求已满足；改写规格文本超出本批范围，留主线程在归档时定夺 |

## 8. 未验项与范围边界

- Linux ARM64 与安卓：照旧未测（设备占用、基线缺失），沿请求一登记。
- 本批未修改 Rust 代码、公开接口与合同语义；两个 DLL 与六件运行库的二进制身份见上文各哈希。
- 交付候选包完整生成待第 4 节两个既有缺口裁决后复跑；候选包产物目录（`tb12-package-20261207-122500`，仅建目录未产出）批结回收。
