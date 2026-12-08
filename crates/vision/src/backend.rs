//! 推理后端抽象：枚举、执行路径定位与可用性探测（P09 R1/R2）。
use super::Error;
use am_vision_types::{GpuStatus, InferenceBackend};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// 后端字符串协议值：跨 worker 参数与设置存储共用。
pub fn backend_key(backend: InferenceBackend) -> &'static str {
    match backend {
        InferenceBackend::Cpu => "cpu",
        InferenceBackend::OpenVINO => "openvino",
        InferenceBackend::Cuda => "cuda",
        InferenceBackend::DirectML => "directml",
    }
}
/// 解析后端字符串；未知值报错，禁止静默映射到任一后端。
pub fn parse_backend(value: &str) -> Result<InferenceBackend, Error> {
    match value {
        "cpu" => Ok(InferenceBackend::Cpu),
        "openvino" => Ok(InferenceBackend::OpenVINO),
        "cuda" => Ok(InferenceBackend::Cuda),
        "directml" => Ok(InferenceBackend::DirectML),
        _ => Err(Error("vision.backendUnsupported".into())),
    }
}

fn library_name() -> &'static str {
    if cfg!(windows) {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    }
}
/// ONNX Runtime vendor 探测叶子目录；与相机核心的 FFmpeg vendor 叶子目录约定一致；
/// 两个核心 crate 互不依赖，各留一份。macos 仅保留既有字符串，不代表支持 macOS。
fn vendor_subdir() -> &'static str {
    vendor_subdir_for(
        cfg!(windows),
        cfg!(target_os = "macos"),
        cfg!(target_os = "android"),
        cfg!(target_arch = "aarch64"),
    )
}
const fn vendor_subdir_for(
    windows: bool,
    macos: bool,
    android: bool,
    aarch64: bool,
) -> &'static str {
    if windows {
        "win-x64"
    } else if macos {
        "macos"
    } else if android {
        "android-arm64"
    } else if aarch64 {
        "linux-arm64"
    } else {
        "linux-x64"
    }
}

/// CPU/OpenVINO 线搜索列表：环境变量 → exe 旁 → vendor/onnxruntime 向上五级。
/// CUDA 用独立 GPU 包目录（vendor/onnxruntime-gpu），两线 DLL 同名不能混放。
/// 环境变量与 exe 旁候选既可能是 DLL 文件全路径，也可能是目录（DEL-15）。
fn candidate_dirs(gpu: bool) -> Vec<PathBuf> {
    let mut list = Vec::new();
    let env_key = if gpu {
        "AM_RT_ORT_GPU_LIBRARY"
    } else {
        "AM_RT_ORT_LIBRARY"
    };
    if let Some(from_env) = std::env::var_os(env_key) {
        list.push(PathBuf::from(from_env));
    }
    if let Ok(exe) = std::env::current_exe() {
        let exe_dir = exe.with_file_name("");
        if gpu {
            list.push(exe_dir.join("onnxruntime-gpu"));
        } else {
            list.push(exe.with_file_name(library_name()));
        }
        let vendor = if gpu {
            "onnxruntime-gpu"
        } else {
            "onnxruntime"
        };
        for ancestor in exe.ancestors().skip(1).take(5) {
            list.push(ancestor.join("vendor").join(vendor).join(vendor_subdir()));
        }
    }
    list
}
/// 候选路径解析：候选本身是 DLL 文件直接用，是目录才拼库名。
/// 修复对文件路径再 join 生成 "onnxruntime.dll/onnxruntime.dll" 的语义回归（DEL-15）。
fn resolve_runtime(candidates: Vec<PathBuf>, name: &str) -> Option<PathBuf> {
    candidates.into_iter().find_map(|candidate| {
        if candidate.is_file() {
            Some(candidate)
        } else {
            let joined = candidate.join(name);
            joined.is_file().then_some(joined)
        }
    })
}
/// 定位 onnxruntime 核心 DLL（只做文件探测，不加载）。
pub fn locate_runtime() -> Option<PathBuf> {
    resolve_runtime(candidate_dirs(false), library_name())
}
/// 定位 GPU 包核心 DLL；目录独立于 CPU 线，缺包返回 None。
pub fn locate_gpu_runtime() -> Option<PathBuf> {
    resolve_runtime(candidate_dirs(true), library_name())
}

/// 按后端取定位线（探测与装载的唯一分线）：CUDA 查 GPU 包线，其余后端走 CPU 包线。
pub(crate) fn locate_for(backend: InferenceBackend) -> Option<PathBuf> {
    if matches!(backend, InferenceBackend::Cuda) {
        locate_gpu_runtime()
    } else {
        locate_runtime()
    }
}

/// 运行库在场探测（文件级，不装载、不改状态）：与装载共用 locate_for 同一条定位分线（议题 #38）。
pub fn runtime_present(backend: InferenceBackend) -> bool {
    locate_for(backend).is_some()
}

/// OpenVINO 提供器伴随文件名（与核心 DLL 同目录）。
fn provider_files() -> &'static [&'static str] {
    if cfg!(windows) {
        &["onnxruntime_providers_openvino.dll", "openvino.dll"]
    } else if cfg!(target_os = "linux") {
        &[
            "libonnxruntime_providers_openvino.so",
            "libopenvino.so",
            "libopenvino.so.2510",
        ]
    } else {
        // macOS 无官方 OpenVINO EP 分发
        &[]
    }
}

/// OpenVINO 可用性文件级探测：核心 DLL 旁提供器与 openvino 运行库齐全才可选。
/// 真正的运行时校验发生在会话构建（注册失败自动回退并标注），探测只决定 UI 是否放行。
pub fn openvino_available() -> bool {
    if provider_files().is_empty() {
        return false;
    }
    let Some(dir) = locate_runtime().and_then(|p| p.parent().map(Path::to_path_buf)) else {
        return false;
    };
    provider_files().iter().all(|name| dir.join(name).is_file())
}

/// GPU 包伴随文件（与 GPU 核心 DLL 同目录）；cudnn 前缀匹配 cuDNN 9 线任一小版本。
fn cuda_package_files(dir: &Path) -> (bool, bool) {
    let has_cuda_provider = dir
        .join(if cfg!(windows) {
            "onnxruntime_providers_cuda.dll"
        } else {
            "libonnxruntime_providers_cuda.so"
        })
        .is_file();
    // cuDNN 9.x 运行库文件名（cudnn64_9.dll / libcudnn.so.9）
    let has_cudnn = std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(if cfg!(windows) {
                    "cudnn64_9"
                } else {
                    "libcudnn.so.9"
                })
        })
    });
    (has_cuda_provider, has_cudnn)
}

/// CUDA 可选 = NVIDIA GPU 检测到 + GPU 包提供器在场 + cuDNN 可发现。
/// Linux 判据（enable-jetson-cuda-inference）：三条件同时满足——libcuda.so.1
/// 文件级在场（probe_gpu 检测的前置，多架构与 JetPack 候选路径）、GPU 包提供器
/// 随核心库同目录在场（仿 openvino_available 样板）、libcudnn.so.9 可发现（系统
/// 装载器解析域 dlopen 按 soname 命中为准，GPU 包同目录为补充）。同 OpenVINO：
/// 探测只决定 UI 放行，运行时注册失败自动回退并标注。
pub fn cuda_available() -> bool {
    probe_gpu().detected
        && cuda_package_conditions_met(
            locate_gpu_runtime()
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .as_deref(),
            cudnn_loader_domain_hit(),
        )
}

/// GPU 包两条件纯判定（注入 loader 命中值）：提供器在场为硬条件，cuDNN 同目录
/// 文件或装载域命中任一满足。cuda_available 与后端矩阵 deps 对齐复用。
pub(crate) fn cuda_package_conditions_met(dir: Option<&Path>, cudnn_via_loader: bool) -> bool {
    let Some(dir) = dir else {
        return false;
    };
    let (provider, cudnn) = cuda_package_files(dir);
    provider && (cudnn || cudnn_via_loader)
}

/// cuDNN 装载域判定：Linux dlopen 按 soname（libcudnn.so.9，JetPack 6 提供 9.x
/// 系统库），进程内只判一次（结果缓存，命中后句柄不卸载）；非 Linux 恒否——
/// Windows 判定保持只用 GPU 包同目录文件（读数零变化）。
#[cfg(target_os = "linux")]
fn cudnn_loader_domain_hit() -> bool {
    static CACHED: OnceLock<bool> = OnceLock::new();
    *CACHED.get_or_init(|| {
        // dlopen 只判命中与否，不调用任何符号；失败（无 cuDNN/依赖缺）返回 false。
        match unsafe { libloading::Library::new("libcudnn.so.9") } {
            Ok(handle) => {
                std::mem::forget(handle);
                true
            }
            Err(_) => false,
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn cudnn_loader_domain_hit() -> bool {
    false
}

/// Linux 后端矩阵 deps_present 的系统库判据（合同 CUDA 行补充）：libcuda.so.1
/// 文件级在场 + 提供器 + cuDNN 可发现，与 cuda_available 同一套条件（不含硬件
/// 检测——deps 列只看库在场，不触发探测缓存）。
pub(crate) fn cuda_deps_present_linux(package_dir: &Path) -> bool {
    driver_library_present()
        && cuda_package_conditions_met(Some(package_dir), cudnn_loader_domain_hit())
}

/// OpenVINO remote 直传可用（GPU 帧直传 ABI 1.8 能力位）：openvino_c 可载 + remote
/// 符号齐 + 设备域含 GPU；进程级缓存，不建上下文不触发推理编译。
pub fn openvino_remote_available() -> bool {
    crate::engine::openvino::remote_available()
}

/// TensorRT 可选 EP 的文件级探测：GPU 目录旁需有 nvinfer 运行库（GPU 包不含，缺则显式禁用）。
pub fn trt_available() -> bool {
    if !cfg!(windows) {
        return false;
    }
    locate_gpu_runtime()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .is_some_and(|dir| dir.join("nvinfer64_12.dll").is_file())
}

/// NVIDIA GPU 硬件探测（进程级缓存）：驱动文件存在性兜底 + nvidia-smi 补充详情。
/// 缓存原因：子进程探测有百毫秒级开销，且硬件在进程生命周期内不变。
pub fn probe_gpu() -> GpuStatus {
    static CACHED: OnceLock<GpuStatus> = OnceLock::new();
    CACHED.get_or_init(detect_gpu).clone()
}

fn detect_gpu() -> GpuStatus {
    if !driver_library_present() {
        return GpuStatus {
            detected: false,
            name: None,
            driver_version: None,
            cuda_version: None,
        };
    }
    let query = query_smi("--query-gpu=name,driver_version --format=csv,noheader");
    // CSV 行：name, driver_version；含逗号的显卡名不带引号（NVIDIA 命名无逗号）
    let (name, driver_version) = query
        .and_then(|output| {
            let mut parts = output.lines().next()?.split(',');
            Some((
                parts.next()?.trim().to_owned(),
                parts.next()?.trim().to_owned(),
            ))
        })
        .map(|(name, driver)| (Some(name), Some(driver)))
        .unwrap_or((None, None));
    let cuda_version = parse_cuda_version();
    GpuStatus {
        detected: true,
        name,
        driver_version,
        cuda_version,
    }
}

/// 驱动存在性：Windows 看 System32\nvcuda.dll，Linux 看 libcuda.so.1
/// （多架构目录按目标架构取：x86_64 → x86_64-linux-gnu，aarch64 → aarch64-linux-gnu；
/// aarch64 另收 JetPack 的 tegra/nvidia 驱动包子目录——仍只做文件级存在性检查）。
fn driver_library_present() -> bool {
    if cfg!(windows) {
        std::env::var_os("SystemRoot")
            .map(|root| PathBuf::from(root).join(r"System32\nvcuda.dll").is_file())
            .unwrap_or(false)
    } else if cfg!(target_os = "linux") {
        let multiarch = if cfg!(target_arch = "aarch64") {
            "aarch64-linux-gnu"
        } else {
            "x86_64-linux-gnu"
        };
        let mut candidates: Vec<PathBuf> = ["/usr/lib", "/lib"]
            .iter()
            .map(|root| Path::new(root).join(multiarch).join("libcuda.so.1"))
            .collect();
        if cfg!(target_arch = "aarch64") {
            candidates.extend(
                [
                    "/usr/lib/aarch64-linux-gnu/tegra",
                    "/usr/lib/aarch64-linux-gnu/nvidia/current",
                ]
                .iter()
                .map(|base| PathBuf::from(base).join("libcuda.so.1")),
            );
        }
        candidates.iter().any(|path| path.is_file())
    } else {
        false
    }
}

/// nvidia-smi 子进程输出（3 秒超时轮询：std Command 无原生超时）。
fn query_smi(args: &str) -> Option<String> {
    let mut child = std::process::Command::new("nvidia-smi")
        .args(args.split_whitespace())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                use std::io::Read;
                let mut text = String::new();
                child.stdout?.read_to_string(&mut text).ok()?;
                return Some(text);
            }
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
}

/// 默认输出首屏含 "CUDA Version : 12.x"；驱动不支持时字段缺失返回 None。
fn parse_cuda_version() -> Option<String> {
    let output = query_smi("")?;
    let marker = "CUDA Version";
    let rest = output.split(marker).nth(1)?;
    let after_colon = rest.split(':').nth(1)?;
    let token = after_colon.split_whitespace().next()?;
    token
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.')
        .then(|| token.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// 进程内唯一临时目录（无外部测试依赖）。
    fn temp_dir(tag: &str) -> PathBuf {
        static SEQ: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "am-vision-ort-{tag}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// 在目录内落一个占位文件并返回其路径。
    fn touch(dir: &Path, name: &str) -> PathBuf {
        let file = dir.join(name);
        std::fs::write(&file, b"stub").unwrap();
        file
    }

    #[test]
    fn probe_never_panics_without_driver() {
        // 探测只做文件/子进程检查；无 GPU 机器返回 false 而非报错。
        let _ = probe_gpu();
        let _ = cuda_available();
        let _ = trt_available();
    }

    /// Linux CUDA 三判据的包条件纯判定：提供器在场为硬条件，cuDNN 可装载载域命中
    /// 或 GPU 包同目录文件任一满足；两态覆盖（注入 loader 命中值，不依赖真 cuDNN）。
    #[test]
    fn cuda_package_conditions_require_provider_and_cudnn() {
        let provider = if cfg!(windows) {
            "onnxruntime_providers_cuda.dll"
        } else {
            "libonnxruntime_providers_cuda.so"
        };
        let cudnn = if cfg!(windows) {
            "cudnn64_9.dll"
        } else {
            "libcudnn.so.9"
        };
        let dir = temp_dir("cuda-cond");
        assert!(
            !cuda_package_conditions_met(Some(&dir), false),
            "空目录不命中"
        );
        assert!(
            !cuda_package_conditions_met(None, true),
            "无 GPU 包目录不命中"
        );
        touch(&dir, cudnn);
        assert!(
            !cuda_package_conditions_met(Some(&dir), false),
            "只有 cuDNN、缺提供器不命中"
        );
        touch(&dir, provider);
        assert!(
            cuda_package_conditions_met(Some(&dir), false),
            "提供器+同目录 cuDNN 命中"
        );
        let dir2 = temp_dir("cuda-cond-loader");
        touch(&dir2, provider);
        assert!(
            cuda_package_conditions_met(Some(&dir2), true),
            "提供器+装载域 cuDNN 命中（同目录缺件）"
        );
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(dir2);
    }

    /// cuDNN 装载域探测只做按 soname 的 dlopen 判定，无库机器返回 false 不 panic。
    #[test]
    fn cudnn_loader_probe_never_panics() {
        let hit = cudnn_loader_domain_hit();
        let _ = hit;
    }

    /// Linux 构建上无驱动文件时 cuda_available 恒否（三判据第一条不满足）。
    #[cfg(target_os = "linux")]
    #[test]
    fn cuda_available_is_false_without_driver_file() {
        if probe_gpu().detected {
            return;
        }
        assert!(!cuda_available());
    }

    #[test]
    fn vendor_subdir_matches_platform_table() {
        assert_eq!(vendor_subdir_for(true, false, false, false), "win-x64");
        assert_eq!(vendor_subdir_for(false, true, false, false), "macos");
        assert_eq!(vendor_subdir_for(false, true, false, true), "macos");
        assert_eq!(vendor_subdir_for(false, false, true, true), "android-arm64");
        assert_eq!(vendor_subdir_for(false, false, false, true), "linux-arm64");
        assert_eq!(vendor_subdir_for(false, false, false, false), "linux-x64");
    }

    // 以下四类覆盖 DEL-15：文件路径 / 目录路径 / exe 相邻 DLL / 缺库。

    #[test]
    fn file_candidate_used_directly_without_rejoin() {
        let dir = temp_dir("file");
        let dll = touch(&dir, library_name());
        // 环境变量传 DLL 文件全路径：原样命中，不得再拼一层库名
        let resolved = resolve_runtime(vec![dll.clone()], library_name()).unwrap();
        assert_eq!(resolved, dll);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn directory_candidate_joins_library_name() {
        let dir = temp_dir("dir");
        let dll = touch(&dir, library_name());
        // 目录候选：目录 + 库名命中
        assert_eq!(
            resolve_runtime(vec![dir.clone()], library_name()).as_deref(),
            Some(dll.as_path())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn exe_adjacent_dll_file_resolves() {
        let dir = temp_dir("exe");
        // exe 旁候选 = exe.with_file_name(库名)，本身是文件路径（DEL-15 语义回归点）
        let exe = dir.join("am-server.exe");
        let adjacent = touch(&dir, library_name());
        let candidate = exe.with_file_name(library_name());
        assert_eq!(
            resolve_runtime(vec![candidate], library_name()).as_deref(),
            Some(adjacent.as_path())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_library_candidates_return_none() {
        let dir = temp_dir("missing");
        // 文件不存在 + 空目录都不命中 → None
        let absent_file = dir.join(library_name());
        assert!(resolve_runtime(vec![absent_file, dir.clone()], library_name()).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// 议题 #38：在场探测「在/不在」两态、分线映射（CUDA 走 GPU 线、其余走 CPU 线）
    /// 与装载同源锁定（覆盖当前全部枚举值，逐一断言 runtime_present 与 locate_for
    /// 同值）。ORT 定位变量为进程级：取 crate::test_env 共享锁互斥，各臂串行，
    /// 结束恢复进程启动时的原始值。
    #[test]
    fn runtime_present_two_states_and_line_mapping() {
        let _guard = crate::test_env::env_lock();
        crate::test_env::restore_ort_env();
        let cpu_dir = temp_dir("present-cpu");
        let gpu_dir = temp_dir("present-gpu");
        std::env::set_var("AM_RT_ORT_LIBRARY", &cpu_dir);
        std::env::set_var("AM_RT_ORT_GPU_LIBRARY", &gpu_dir);
        let all = [
            InferenceBackend::Cpu,
            InferenceBackend::OpenVINO,
            InferenceBackend::Cuda,
            InferenceBackend::DirectML,
        ];
        for backend in all {
            assert!(!runtime_present(backend), "{backend:?} 空目录不应在场");
            assert_eq!(
                runtime_present(backend),
                locate_for(backend).is_some(),
                "{backend:?} 的探测与装载定位线应同源"
            );
        }
        touch(&cpu_dir, library_name());
        for backend in [
            InferenceBackend::Cpu,
            InferenceBackend::OpenVINO,
            InferenceBackend::DirectML,
        ] {
            assert!(runtime_present(backend), "{backend:?} CPU 包在场应点亮");
            assert_eq!(
                runtime_present(backend),
                locate_for(backend).is_some(),
                "{backend:?} 的探测与装载定位线应同源"
            );
        }
        assert!(
            !runtime_present(InferenceBackend::Cuda),
            "CPU 包在场不应点亮 CUDA 线"
        );
        touch(&gpu_dir, library_name());
        assert!(runtime_present(InferenceBackend::Cuda));
        crate::test_env::restore_ort_env();
        let _ = std::fs::remove_dir_all(cpu_dir);
        let _ = std::fs::remove_dir_all(gpu_dir);
    }
}

#[test]
fn directml_key_round_trip() {
    assert_eq!(backend_key(InferenceBackend::DirectML), "directml");
    assert!(matches!(
        parse_backend("directml"),
        Ok(InferenceBackend::DirectML)
    ));
}
