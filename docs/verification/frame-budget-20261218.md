# Frame budget · 2026-12-18

#39，核心提交 baf286a，合入 #98 后测试 acf127c。Rust 1.100.1 最小复现中 fetch_update 在 -D deprecated 下报错。仓库声明 Rust 1.90，钉住 1.97.1。Clippy 的 incompatible_msrv 探针显示 try_update 自 1.95 稳定。改用 compare_exchange_weak 循环，保留成功 AcqRel、失败 Acquire，保留 checked_add 与 32 MiB 生产上限。Windows x64 rustc 1.97.1 -O 抽取两种等价布尔预留函数，观察到相同溢出、上限和 lock cmpxchgq 重试指令序列。只覆盖本议题指定的 am-camera，不声明全部 crate 已迁移。

- Rust 1.100.1 以 -D deprecated 运行 am-camera 的 frame_budget 两项测试通过。首轮编译 image 分配失败，串行复跑通过。Cargo 另报 workspace.package.license 未使用。未在 1.90 实编。
- 1.97.1 的 am-camera 132 通过（含 #69 四项），全库 lib 702 通过、122 忽略。8 个线程争抢最后 1 字节，仅 1 个成功，满额、零字节及溢出检查通过。格式、Clippy、ABI 生成及边界检查通过。
- Windows x64 Release 相机 SHA-256 `3c69b0387abcad89fd5f5511e03416f1142300172bfbafe3c23eb9c15c623dce`，视觉 `d8b0d9e126e2e10491f6237e080f7548a595421e9856b79b215cc81ad8652a23`。test-camera-capture.py 的 JPEG 字节、RGBA8、取消、订阅与关闭检查通过。check-mjpeg-reconnect.py 三场景通过。生命周期、CPU Identity、严格 RKNN 拒绝、矩阵和显式回退通过。
- baseline_decode.py 初次平台键缺架构，退出 3。随后正确识别，1440p OpenCV 超限退出 1。使用 #31 记录的旧相机库和本次构建在同一主机交替各 3 轮，按原输入、原阈值、每轮预热 5 次测 30 次。旧库退出 0/0/0，新库 0/1/1，第二轮 2160p OpenCV 超限，第三轮 1440p SDK 与 OpenCV 均超限。三轮 p50 中位数，1440p SDK 10.31 → 10.37 ms，2160p 17.33 → 17.04 ms。随后主机 CPU 读数 97–100%，不能据此确定当时单次波动原因。保留红项，不宣称性能提升。
- 内部工具链兼容修复，未改 ABI、支持范围、示例或接入方式，双语入口、集成指南和支持矩阵无需变更。未发布。
