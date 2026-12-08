use crate::Error;
use crate::Result;
use std::path::Path;

pub struct CheckedLibrary {
    #[cfg(windows)]
    module: *mut std::ffi::c_void,
    // 句柄仅为持有到ort装载完成；非Windows由libloading的Drop卸载，无读取点。
    #[allow(dead_code)]
    #[cfg(not(windows))]
    library: libloading::Library,
}
impl Drop for CheckedLibrary {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            FreeLibrary(self.module);
        }
    }
}
pub fn preflight(path: &Path) -> Result<CheckedLibrary> {
    #[cfg(windows)]
    {
        let filename = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect::<Vec<_>>();
        let module = unsafe { LoadLibraryExW(filename.as_ptr(), std::ptr::null_mut(), 0x1100) };
        if module.is_null() {
            let code = unsafe { GetLastError() };
            return Err(load_failed_error(path, Some(code)));
        }
        let library = CheckedLibrary { module };
        let symbol = unsafe { GetProcAddress(module, c"OrtGetApiBase".as_ptr()) };
        if symbol.is_null() {
            let code = unsafe { GetLastError() };
            return Err(load_failed_error(path, Some(code)));
        }
        let getter: unsafe extern "system" fn() -> *const ort::sys::OrtApiBase =
            unsafe { std::mem::transmute(symbol) };
        let base = unsafe { getter() };
        if base.is_null() {
            return Err(load_failed_error(path, None));
        }
        let version = unsafe { ((*base).GetVersionString)() };
        if version.is_null() {
            return Err(load_failed_error(path, None));
        }
        let version = unsafe { std::ffi::CStr::from_ptr(version) }.to_string_lossy();
        let mut parts = version.split('.');
        if parts.next() != Some("1")
            || parts
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .is_none_or(|v| v < ort::sys::ORT_API_VERSION)
            || unsafe { ((*base).GetApi)(ort::sys::ORT_API_VERSION) }.is_null()
        {
            return Err(load_failed_error(path, None));
        }
        // 在ort初始化前拒绝损坏/缺符号/旧API；持有句柄至其加载完成，防止失败污染一次槽。
        Ok(library)
    }
    #[cfg(not(windows))]
    {
        let library = unsafe { libloading::Library::new(path) }
            .map_err(|_| Error("vision.runtimeLoadFailed".into()))?;
        let getter: libloading::Symbol<unsafe extern "C" fn() -> *const ort::sys::OrtApiBase> =
            unsafe { library.get(b"OrtGetApiBase") }
                .map_err(|_| Error("vision.runtimeLoadFailed".into()))?;
        let base = unsafe { getter() };
        if base.is_null() {
            return Err(Error("vision.runtimeLoadFailed".into()));
        }
        let version = unsafe { ((*base).GetVersionString)() };
        if version.is_null() {
            return Err(Error("vision.runtimeLoadFailed".into()));
        }
        let version = unsafe { std::ffi::CStr::from_ptr(version) }.to_string_lossy();
        let mut parts = version.split('.');
        if parts.next() != Some("1")
            || parts
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .is_none_or(|v| v < ort::sys::ORT_API_VERSION)
            || unsafe { ((*base).GetApi)(ort::sys::ORT_API_VERSION) }.is_null()
        {
            return Err(Error("vision.runtimeLoadFailed".into()));
        }
        // 在ort初始化前拒绝损坏/缺符号/旧API；持有句柄至其加载完成，防止失败污染一次槽。
        Ok(CheckedLibrary { library })
    }
}

#[cfg(windows)]
// 失败详情只回显调用方传入的路径，不做 canonicalize 放大；仅 126/127 探测 VC 四件——
// 其余系统码与缺件无关联，点名会变成无依据推断。只查存在、不装载。
const VC_RUNTIME_FILES: [&str; 4] = [
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "msvcp140.dll",
    "msvcp140_1.dll",
];

#[cfg(windows)]
fn load_failed_error(path: &Path, os_code: Option<u32>) -> Error {
    let mut detail = String::from("vision.runtimeLoadFailed");
    if let Some(code) = os_code {
        detail.push_str(&format!("|os_error={code}"));
    }
    detail.push_str(&format!("|path={}", path.display()));
    if matches!(os_code, Some(126 | 127)) {
        if let Some(hint) = vc_missing_hint(path.parent()) {
            detail.push('|');
            detail.push_str(&hint);
        }
    }
    Error(detail)
}

#[cfg(windows)]
fn vc_missing_hint(runtime_dir: Option<&Path>) -> Option<String> {
    let system = system_dir()?;
    let mut dirs: Vec<&Path> = Vec::new();
    if let Some(dir) = runtime_dir.filter(|dir| !dir.as_os_str().is_empty()) {
        dirs.push(dir);
    }
    let exe = exe_dir();
    if let Some(dir) = exe.as_deref() {
        dirs.push(dir);
    }
    dirs.push(system.as_path());
    let missing = missing_vc_files(&dirs);
    (!missing.is_empty()).then(|| vc_hint_text(&missing))
}

#[cfg(windows)]
fn exe_dir() -> Option<std::path::PathBuf> {
    // 应用本地随带是下游实际部署形态：探测点=运行库目录＋调用方可执行文件目录＋系统目录。
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
}

#[cfg(windows)]
fn missing_vc_files(dirs: &[&Path]) -> Vec<&'static str> {
    VC_RUNTIME_FILES
        .iter()
        .copied()
        .filter(|file| dirs.iter().all(|dir| !dir.join(file).is_file()))
        .collect()
}

#[cfg(windows)]
fn vc_hint_text(missing: &[&str]) -> String {
    format!(
        "VC runtime files not found: {}; install Microsoft Visual C++ 2015-2022 Redistributable x64 (https://aka.ms/vs/17/release/vc_redist.x64.exe)",
        missing.join(", ")
    )
}

#[cfg(windows)]
fn system_dir() -> Option<std::path::PathBuf> {
    let mut buffer = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    Some(std::path::PathBuf::from(String::from_utf16_lossy(
        &buffer[..len],
    )))
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
    fn GetModuleFileNameW(module: *mut std::ffi::c_void, path: *mut u16, size: u32) -> u32;
    fn LoadLibraryExW(
        path: *const u16,
        file: *mut std::ffi::c_void,
        flags: u32,
    ) -> *mut std::ffi::c_void;
    fn GetLastError() -> u32;
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    fn GetProcAddress(
        module: *mut std::ffi::c_void,
        name: *const std::ffi::c_char,
    ) -> *mut std::ffi::c_void;
    fn FreeLibrary(module: *mut std::ffi::c_void) -> i32;
}
pub fn check_loaded(path: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        let name = "onnxruntime.dll\0".encode_utf16().collect::<Vec<_>>();
        let module = unsafe { GetModuleHandleW(name.as_ptr()) };
        if !module.is_null() {
            let mut buffer = [0u16; 32768];
            let count =
                unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32) }
                    as usize;
            if count == 0 || count == buffer.len() {
                return Err(Error("vision.backendConflict".into()));
            }
            let loaded = std::path::PathBuf::from(String::from_utf16_lossy(&buffer[..count]))
                .canonicalize()
                .map_err(|_| Error("vision.backendConflict".into()))?;
            if loaded != path {
                return Err(Error("vision.backendConflict".into()));
            }
        }
    }
    #[cfg(not(windows))]
    {
        super::loaded::check_loaded_runtime(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod preflight_tests {
    use super::*;

    // Windows 预检失败详情带「键|os_error=…|path=…」；非 Windows 臂维持裸键不变（零变化对照）。
    fn assert_rejected(error: &Error) {
        #[cfg(windows)]
        assert!(
            error.0.starts_with("vision.runtimeLoadFailed|"),
            "detail={}",
            error.0
        );
        #[cfg(not(windows))]
        assert_eq!(error.0, "vision.runtimeLoadFailed");
    }

    #[test]
    fn missing_runtime_path_is_rejected() {
        let dir =
            std::env::temp_dir().join(format!("amv-preflight-missing-{}", std::process::id()));
        let path = dir.join(super::super::library_name());
        let error = preflight(&path).err().expect("preflight should fail");
        assert_rejected(&error);
        // 真实读数（Windows 11 26300，四形态探针在案）：DLL 装载路径缺文件一律 126，
        // 不产生 2（os_error=2 属 std::fs 层，如相机 FILE 源校验）。
        #[cfg(windows)]
        assert!(error.0.contains("os_error=126"), "detail={}", error.0);
        #[cfg(windows)]
        assert!(
            error.0.contains(&format!("path={}", path.display())),
            "detail={}",
            error.0
        );
        // 目录在场、文件缺失的最近真实形态同码，一并留档。
        #[cfg(windows)]
        {
            std::fs::create_dir_all(&dir).unwrap();
            let error = preflight(&path).err().expect("preflight should fail");
            assert_rejected(&error);
            assert!(error.0.contains("os_error=126"), "detail={}", error.0);
            std::fs::remove_dir(&dir).unwrap();
        }
    }

    #[test]
    fn missing_dependency_reports_system_code_and_path() {
        let Some(dir) = std::env::var_os("AMV_PREFLIGHT_FIXTURE_DIR").map(std::path::PathBuf::from)
        else {
            // 缺依赖夹具不入仓：由验证脚本指向证据目录的 deploy/（仅 main.dll，dep.dll 缺位）。
            eprintln!("skip: fixture dir not provided (AMV_PREFLIGHT_FIXTURE_DIR)");
            return;
        };
        let path = dir.join("main.dll");
        let error = preflight(&path).err().expect("preflight should fail");
        assert_rejected(&error);
        #[cfg(windows)]
        assert!(error.0.contains("os_error=126"), "detail={}", error.0);
        #[cfg(windows)]
        assert!(
            error.0.contains(&format!("path={}", path.display())),
            "detail={}",
            error.0
        );
        // 缺件点名只跟随文件级探测的真实结果（运行库目录＋exe 目录＋系统目录三探测点）；
        // 探测全在场时不得乱猜。
        #[cfg(windows)]
        {
            let system = system_dir().expect("GetSystemDirectoryW should resolve");
            let runtime_dir = path.parent().expect("fixture path has a parent");
            let mut dirs: Vec<&Path> = vec![runtime_dir];
            let exe = exe_dir();
            if let Some(dir) = exe.as_deref() {
                dirs.push(dir);
            }
            dirs.push(system.as_path());
            let missing = missing_vc_files(&dirs);
            if missing.is_empty() {
                assert!(!error.0.contains("aka.ms"), "detail={}", error.0);
            } else {
                for file in &missing {
                    assert!(error.0.contains(file), "detail={}", error.0);
                }
                assert!(
                    error.0.contains("aka.ms/vs/17/release/vc_redist.x64.exe"),
                    "detail={}",
                    error.0
                );
            }
        }
    }

    #[test]
    fn invalid_content_is_rejected() {
        let dir =
            std::env::temp_dir().join(format!("amv-preflight-invalid-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(super::super::library_name());
        std::fs::write(&path, b"amv preflight probe: not a shared library").unwrap();
        let error = preflight(&path).err().expect("preflight should fail");
        assert_rejected(&error);
        #[cfg(windows)]
        assert!(error.0.contains("os_error=193"), "detail={}", error.0);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn loadable_library_without_api_base_is_rejected() {
        let Some(path) = loadable_fixture() else {
            // 本机没有可装载的夹具共享库：按既有惯例跳过本场景并写明原因。
            eprintln!("skip: no loadable fixture library without OrtGetApiBase");
            return;
        };
        let error = preflight(&path).err().expect("preflight should fail");
        assert_rejected(&error);
        #[cfg(windows)]
        assert!(error.0.contains("os_error=127"), "detail={}", error.0);
    }

    #[cfg(windows)]
    #[test]
    fn vc_probe_reports_only_absent_files() {
        let dir = std::env::temp_dir().join(format!("amv-preflight-vc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("vcruntime140.dll"), b"x").unwrap();
        std::fs::write(dir.join("msvcp140.dll"), b"x").unwrap();
        let dirs = [dir.as_path()];
        let missing = missing_vc_files(&dirs);
        assert_eq!(missing, ["vcruntime140_1.dll", "msvcp140_1.dll"]);
        let hint = vc_hint_text(&missing);
        assert!(hint.contains("vcruntime140_1.dll, msvcp140_1.dll"));
        assert!(hint.contains("Microsoft Visual C++ 2015-2022 Redistributable x64"));
        assert!(hint.contains("aka.ms/vs/17/release/vc_redist.x64.exe"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn vc_probe_empty_when_all_four_present() {
        let dir = std::env::temp_dir().join(format!("amv-preflight-vc-all-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for file in VC_RUNTIME_FILES {
            std::fs::write(dir.join(file), b"x").unwrap();
        }
        let dirs = [dir.as_path()];
        assert!(missing_vc_files(&dirs).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(windows)]
    fn loadable_fixture() -> Option<std::path::PathBuf> {
        let path = std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .map(|root| root.join("System32").join("user32.dll"))?;
        path.is_file().then_some(path)
    }

    #[cfg(not(windows))]
    fn loadable_fixture() -> Option<std::path::PathBuf> {
        // 系统libc可装载且无OrtGetApiBase；路径随发行版与目标三联变，逐个候选探测。
        [
            "/lib/x86_64-linux-gnu/libc.so.6",
            "/lib/aarch64-linux-gnu/libc.so.6",
            "/lib64/libc.so.6",
            "/usr/lib/libc.so.6",
            "/system/lib64/libc.so",
        ]
        .iter()
        .map(std::path::PathBuf::from)
        .find(|path| path.is_file())
    }
}
