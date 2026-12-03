use std::{
    env,
    error::Error,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub const PRODUCT_NAME: &str = "FrameBraid SDK";

const RC_CONSTANTS: &str = r#"#ifndef VOS_NT_WINDOWS32
#define VOS_NT_WINDOWS32 0x00040004L
#endif
#ifndef VFT_DLL
#define VFT_DLL 0x00000002L
#endif
#ifndef VS_FFI_FILEFLAGSMASK
#define VS_FFI_FILEFLAGSMASK 0x0000003fL
#endif
#ifndef VS_FFI_FILEFLAGS
#define VS_FFI_FILEFLAGS 0x00000000L
#endif
"#;

const REGISTRY_KEYS: [&str; 2] = [
    "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows Kits\\Installed Roots",
    "HKLM\\SOFTWARE\\Microsoft\\Windows Kits\\Installed Roots",
];

pub struct Fields {
    pub file_description: &'static str,
    pub internal_name: &'static str,
    pub original_filename: &'static str,
}

pub fn numeric_version(package_version: &str) -> Result<[u32; 4], String> {
    let core = package_version.split(['-', '+']).next().unwrap_or("");
    let mut parts: Vec<u32> = Vec::new();
    for segment in core.split('.') {
        let value = segment
            .parse::<u32>()
            .map_err(|_| format!("版本段不是数字：{package_version:?}"))?;
        parts.push(value);
    }
    if parts.is_empty() || parts.len() > 4 {
        return Err(format!("版本段数不在 1~4：{package_version:?}"));
    }
    parts.resize(4, 0);
    Ok([parts[0], parts[1], parts[2], parts[3]])
}

pub fn copyright_line(notice: &str) -> Result<&str, String> {
    let line = notice
        .lines()
        .find(|line| line.trim_start().starts_with("Copyright "))
        .ok_or_else(|| "NOTICE 中没有以 Copyright 开头的行".to_string())?;
    let trimmed = line.trim();
    let holder = trimmed.get("Copyright ".len()..).unwrap_or("").trim();
    if holder.is_empty() {
        return Err("Copyright 行的版权主体为空".to_string());
    }
    Ok(trimmed)
}

fn validate_string(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{label} 为空"));
    }
    if !value.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
        return Err(format!("{label} 含非可打印 ASCII 字符"));
    }
    if value.contains('"') {
        return Err(format!("{label} 含双引号"));
    }
    if value.contains('\\') {
        return Err(format!("{label} 含反斜杠"));
    }
    Ok(())
}

fn validate_fields(fields: &Fields) -> Result<(), String> {
    validate_string("file_description", fields.file_description)?;
    validate_string("internal_name", fields.internal_name)?;
    validate_string("original_filename", fields.original_filename)?;
    let stem = Path::new(fields.original_filename)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| "original_filename 不是有效的文件名".to_string())?;
    if stem != fields.internal_name {
        return Err("internal_name 必须等于 original_filename 去掉扩展名".to_string());
    }
    Ok(())
}

fn value_line(name: &str, value: &str) -> String {
    format!("      VALUE \"{name}\", \"{value}\\0\"\n")
}

fn numeric_strings(numeric: [u32; 4]) -> Vec<String> {
    numeric.iter().map(|value| value.to_string()).collect()
}

pub fn rc_text(
    fields: &Fields,
    product_name: &str,
    legal_copyright: &str,
    numeric: [u32; 4],
) -> Result<String, String> {
    validate_fields(fields)?;
    validate_string("product_name", product_name)?;
    validate_string("legal_copyright", legal_copyright)?;
    let numeric_text = numeric_strings(numeric).join(", ");
    let version_text = numeric_strings(numeric).join(".");
    let values = [
        value_line("FileDescription", fields.file_description),
        value_line("FileVersion", &version_text),
        value_line("InternalName", fields.internal_name),
        value_line("OriginalFilename", fields.original_filename),
        value_line("ProductName", product_name),
        value_line("ProductVersion", &version_text),
        value_line("LegalCopyright", legal_copyright),
    ]
    .concat();
    Ok(format!(
        r#"{RC_CONSTANTS}1 VERSIONINFO
FILEVERSION {numeric_text}
PRODUCTVERSION {numeric_text}
FILEOS VOS_NT_WINDOWS32
FILETYPE VFT_DLL
FILEFLAGSMASK VS_FFI_FILEFLAGSMASK
FILEFLAGS VS_FFI_FILEFLAGS
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
{values}    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    ))
}

pub fn kits_root_from_reg_output(text: &str) -> Option<PathBuf> {
    // 路径含空格（Program Files），只能取 REG_SZ 之后的整段，不能按空白切分。
    text.lines()
        .find(|line| line.contains("KitsRoot10"))?
        .split_once("REG_SZ")
        .map(|(_, value)| value.trim())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub fn rc_on_path(path: Option<&OsStr>, is_file: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    env::split_paths(path?)
        .map(|dir| dir.join("rc.exe"))
        .find(|candidate| is_file(candidate))
}

fn version_dir_key(name: &str) -> Option<Vec<u64>> {
    if name.is_empty() {
        return None;
    }
    let mut key = Vec::new();
    for part in name.split('.') {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        key.push(part.parse::<u64>().ok()?);
    }
    Some(key)
}

pub fn newest_rc(
    version_dirs: impl Iterator<Item = PathBuf>,
    is_file: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let mut versions: Vec<(Vec<u64>, PathBuf)> = version_dirs
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            version_dir_key(name).map(|key| (key, path))
        })
        .collect();
    versions.sort_by(|left, right| left.0.cmp(&right.0));
    versions.into_iter().rev().find_map(|(_, dir)| {
        let candidate = dir.join("x64").join("rc.exe");
        is_file(&candidate).then_some(candidate)
    })
}

fn read_registry_kits_root(key: &str) -> Option<PathBuf> {
    let output = Command::new("reg")
        .args(["query", key, "/v", "KitsRoot10"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    kits_root_from_reg_output(&String::from_utf8_lossy(&output.stdout))
}

pub fn find_rc_exe() -> Option<PathBuf> {
    let is_file = |path: &Path| path.is_file();
    if let Some(found) = rc_on_path(env::var_os("PATH").as_deref(), is_file) {
        return Some(found);
    }
    for key in REGISTRY_KEYS {
        let Some(root) = read_registry_kits_root(key) else {
            continue;
        };
        let Ok(entries) = fs::read_dir(root.join("bin")) else {
            continue;
        };
        if let Some(found) = newest_rc(entries.flatten().map(|entry| entry.path()), is_file) {
            return Some(found);
        }
    }
    let bin = env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .map(|root| root.join("Windows Kits").join("10").join("bin"))?;
    let entries = fs::read_dir(bin).ok()?;
    newest_rc(entries.flatten().map(|entry| entry.path()), is_file)
}

fn workspace_root() -> Result<PathBuf, Box<dyn Error>> {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    manifest
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| "SDK workspace root missing".into())
}

pub fn embed(fields: &Fields) -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../sdk-support/build-support/version_info.rs");
    println!("cargo:rerun-if-env-changed=PATH");
    let root = workspace_root()?;
    for input in [
        Path::new(&env::var("CARGO_MANIFEST_DIR")?).join("Cargo.toml"),
        root.join("Cargo.toml"),
        root.join("NOTICE"),
    ] {
        if input.exists() {
            println!("cargo:rerun-if-changed={}", input.display());
        }
    }
    let target_is_windows = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let on_windows_msvc = cfg!(windows)
        && target_is_windows
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if matches!(
        env::var("CARGO_CFG_TARGET_OS").as_deref(),
        Ok("android" | "linux")
    ) {
        // bionic 不回收动态库卸载后遗留的线程局部存储键，反复装卸会耗尽线程键；
        // glibc 复用卸载留下的模块编号时沿用旧代次（BZ 29039），ARM64 上新线程首次访问即崩。
        // 两边都在链接期固定不卸载。
        println!("cargo:rustc-link-arg-cdylib=-Wl,-z,nodelete");
    }
    if !on_windows_msvc {
        // 版本资源是 Windows 专有概念：其余平台无资源可嵌，属正常形态，不告警。
        if target_is_windows {
            println!("cargo:warning=版本资源未嵌入：仅支持 Windows MSVC 目标");
        }
        return Ok(());
    }
    let version = env::var("CARGO_PKG_VERSION")?;
    let numeric = numeric_version(&version)?;
    let notice = fs::read_to_string(root.join("NOTICE"))?;
    let copyright = copyright_line(&notice)?;
    let text = rc_text(fields, PRODUCT_NAME, copyright, numeric)?;
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let rc = out_dir.join("version.rc");
    let res = out_dir.join("version.res");
    fs::write(&rc, text)?;
    let Some(rc_exe) = find_rc_exe() else {
        return Err("未找到资源编译器 rc.exe，需要 Windows SDK".into());
    };
    let output = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(&rc)
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = if stderr.trim().is_empty() {
            String::from_utf8_lossy(&output.stdout)
        } else {
            stderr
        };
        return Err(format!("rc.exe 编译失败：{}", detail.trim()).into());
    }
    println!("cargo:rustc-link-arg={}", res.display());
    Ok(())
}
