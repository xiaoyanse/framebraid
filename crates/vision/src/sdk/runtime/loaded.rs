// 进程内已装载的 ONNX Runtime 对象：识别、路径规范化与冲突判定。
#[cfg(not(windows))]
use crate::{Error, Result};
use std::path::{Path, PathBuf};

// Windows 下仅单测使用；非 Windows 由 check_loaded_runtime 的 phdr 枚举路径调用。
#[cfg_attr(windows, allow(dead_code))]
fn is_runtime_object_name(file_name: &str) -> bool {
    file_name.starts_with("libonnxruntime.so")
}
#[cfg_attr(windows, allow(dead_code))]
fn loaded_runtime_conflicts(loaded: &[Option<PathBuf>], requested: &Path) -> bool {
    loaded
        .iter()
        .any(|object| !object.as_ref().is_some_and(|path| path == requested))
}
#[cfg_attr(windows, allow(dead_code))]
fn normalize_loaded_paths(
    loaded: Vec<Option<PathBuf>>,
    mut canonicalize: impl FnMut(&Path) -> Option<PathBuf>,
) -> Vec<Option<PathBuf>> {
    loaded
        .into_iter()
        .map(|path| path.and_then(|recorded| canonicalize(&recorded)))
        .collect()
}

#[cfg(not(windows))]
pub(super) fn check_loaded_runtime(path: &Path) -> Result<()> {
    // 与 Windows 分支同口径：已装载路径先规范化再与请求路径比较，经符号链接装载的同一份不算冲突。
    let loaded = normalize_loaded_paths(enumerate_loaded_runtime_paths(), |loaded| {
        loaded.canonicalize().ok()
    });
    if loaded_runtime_conflicts(&loaded, path) {
        return Err(Error("vision.backendConflict".into()));
    }
    Ok(())
}

#[cfg(not(windows))]
fn enumerate_loaded_runtime_paths() -> Vec<Option<PathBuf>> {
    let mut loaded: Vec<Option<PathBuf>> = Vec::new();
    unsafe {
        libc::dl_iterate_phdr(
            Some(collect_loaded_runtime_object),
            (&mut loaded as *mut Vec<_>).cast::<libc::c_void>(),
        );
    }
    loaded
}

#[cfg(not(windows))]
unsafe extern "C" fn collect_loaded_runtime_object(
    info: *mut libc::dl_phdr_info,
    _size: usize,
    data: *mut libc::c_void,
) -> libc::c_int {
    let loaded = unsafe { &mut *(data as *mut Vec<Option<PathBuf>>) };
    let info = unsafe { &*info };
    let recorded = unsafe { std::ffi::CStr::from_ptr(info.dlpi_name) }.to_string_lossy();
    let file = recorded.rsplit('/').next().unwrap_or("");
    if is_runtime_object_name(file) {
        loaded.push(loaded_runtime_path(info));
    }
    0
}

#[cfg(not(windows))]
fn loaded_runtime_path(info: &libc::dl_phdr_info) -> Option<PathBuf> {
    let recorded = unsafe { std::ffi::CStr::from_ptr(info.dlpi_name) }.to_string_lossy();
    let recorded = PathBuf::from(recorded.into_owned());
    if recorded.is_absolute() {
        return Some(recorded);
    }
    // dlpi_name 常只记 soname；按首个 PT_LOAD 的装载地址反查真实路径。
    if info.dlpi_phdr.is_null() || info.dlpi_phnum == 0 {
        return None;
    }
    let headers =
        unsafe { std::slice::from_raw_parts(info.dlpi_phdr, usize::from(info.dlpi_phnum)) };
    let load_address = headers
        .iter()
        .find(|header| header.p_type == libc::PT_LOAD)
        .map(|header| info.dlpi_addr + header.p_vaddr)?;
    let mut image = libc::Dl_info {
        dli_fname: std::ptr::null(),
        dli_fbase: std::ptr::null_mut(),
        dli_sname: std::ptr::null(),
        dli_saddr: std::ptr::null_mut(),
    };
    if unsafe { libc::dladdr(load_address as usize as *const libc::c_void, &mut image) } == 0 {
        return None;
    }
    if image.dli_fname.is_null() {
        return None;
    }
    let resolved = unsafe { std::ffi::CStr::from_ptr(image.dli_fname) }.to_string_lossy();
    let resolved = PathBuf::from(resolved.into_owned());
    resolved.is_absolute().then_some(resolved)
}

#[cfg(test)]
mod loaded_runtime_tests {
    use super::{is_runtime_object_name, loaded_runtime_conflicts, normalize_loaded_paths};
    use std::path::{Path, PathBuf};

    const REQUESTED: &str = "/opt/am-rt/lib/libonnxruntime.so.1";

    #[test]
    fn same_path_loaded_is_not_conflict() {
        let loaded = [Some(PathBuf::from(REQUESTED))];
        assert!(!loaded_runtime_conflicts(&loaded, Path::new(REQUESTED)));
    }

    #[test]
    fn different_path_loaded_is_conflict() {
        let loaded = [Some(PathBuf::from("/usr/lib/libonnxruntime.so.1"))];
        assert!(loaded_runtime_conflicts(&loaded, Path::new(REQUESTED)));
    }

    #[test]
    fn unresolvable_loaded_path_is_conflict() {
        assert!(loaded_runtime_conflicts(&[None], Path::new(REQUESTED)));
    }

    #[test]
    fn conflict_wins_over_matching_object() {
        let loaded = [Some(PathBuf::from(REQUESTED)), None];
        assert!(loaded_runtime_conflicts(&loaded, Path::new(REQUESTED)));
    }

    #[test]
    fn provider_library_names_do_not_match() {
        assert!(!is_runtime_object_name(
            "libonnxruntime_providers_openvino.so"
        ));
        assert!(!is_runtime_object_name(
            "libonnxruntime_providers_shared.so"
        ));
        assert!(is_runtime_object_name("libonnxruntime.so"));
        assert!(is_runtime_object_name("libonnxruntime.so.1"));
        assert!(is_runtime_object_name("libonnxruntime.so.1.24.1"));
    }

    #[test]
    fn no_loaded_object_is_not_conflict() {
        assert!(!loaded_runtime_conflicts(&[], Path::new(REQUESTED)));
    }

    #[test]
    fn same_file_loaded_through_another_path_is_not_conflict() {
        let linked = PathBuf::from("/opt/link/libonnxruntime.so.1");
        let real = PathBuf::from(REQUESTED);
        let normalized = normalize_loaded_paths(vec![Some(linked.clone())], |recorded| {
            (recorded == linked).then(|| real.clone())
        });
        assert_eq!(normalized, vec![Some(real.clone())]);
        assert!(!loaded_runtime_conflicts(&normalized, &real));
    }

    #[test]
    fn path_that_cannot_be_canonicalized_is_conflict() {
        let normalized = normalize_loaded_paths(
            vec![Some(PathBuf::from("/gone/libonnxruntime.so.1"))],
            |_| None,
        );
        assert_eq!(normalized, vec![None]);
        assert!(loaded_runtime_conflicts(&normalized, Path::new(REQUESTED)));
    }
}
