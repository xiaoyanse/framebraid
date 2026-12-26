# CI 安卓目标编译检查作业（#130 第三批）验证记录

- 日期：2026-12-26
- 分支：`pm/ci-android-check`（基于 origin/main e64a48d）
- 改动：`.github/workflows/ci-integration.yml` 末尾追加 `android-check` 作业；新增本验证记录。现有作业逐行未动。

## 做了什么

在集成检查工作流末尾追加独立作业 `android-check`（`runs-on: ubuntu-latest`，超时 30 分钟）：
检出 → `dtolnay/rust-toolchain` 钉 1.97.1（照 ci.yml 与本文件现有写法）→ `rustup target add aarch64-linux-android` → `Swatinem/rust-cache` → `cargo check --workspace --target aarch64-linux-android --locked`。检查输出重定向取真实退出码（`set +e; …; code=$?; exit "$code"`，照本文件现有门步骤写法）。触发、权限、文件级 concurrency 与整文件一致，无需在作业级另设。

## 保证级别与边界

- check 级只证明「aarch64-linux-android 目标下类型检查与编译单元通过」，且**只查默认特性**；不引 NDK、不链接出 .so，**不证明设备端可装载、可运行**——运行库（ORT/FFmpeg 安卓档）、NDK 版本 ABI 与真机行为仍归设备渠道。
- 安卓不随版发布，本作业是「能编译」这一级的检查内证据，不是发布门。

## 本机等价验证

- 开发机（Windows x64）已装 `aarch64-linux-android` 目标（rustup target list --installed 确认，rustc 1.97.1）。
- 在本分支工作树内运行（30 分钟硬时限，`CARGO_BUILD_JOBS=4`，编译目录限定在本分支工作树内）：
  `cargo check --workspace --target aarch64-linux-android --locked`

## 结果

- 2026-12-26 本机实测（Windows x64 交叉 check）：`cargo check --workspace --target aarch64-linux-android --locked` **退出码 0**，冷编译耗时 28 秒（30 个外部依赖＋workspace 全部成员，`Finished` 于 27.73s）。产物目录实际生成 `aarch64-linux-android` 目标子目录，确认确为该目标编译而非缓存误命中。
- workspace 内 `target_os = "android"` 分支（rknn 等）在 check 下全绿，无平台门控缺行。
- 检查机首次实跑前，本机等价验证为 check 级的可用证据。

## 未验项

- 检查机（ubuntu-latest）首次实跑的耗时与 30 分钟上限的余量；缓存命中后的增量耗时。
- 环境差异：检查机冷环境无 rustup target 缓存，首跑含目标 std 下载。
