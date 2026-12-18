//! RKNPU2 synchronous ABI. No vendor headers or link-time dependencies.
use crate::{
    sdk::{byte_count, TensorData, TensorInfo},
    Error, Result,
};
use libloading::Library;
use std::{
    ffi::c_void,
    path::PathBuf,
    ptr::null_mut,
    sync::{Mutex, OnceLock},
};

#[repr(C)]
struct Attr {
    index: u32,
    rank: u32,
    dims: [u32; 16],
    name: [u8; 256],
    elements: u32,
    size: u32,
    format: i32,
    kind: i32,
    quant: i32,
    fl: i8,
    zp: i32,
    scale: f32,
    width_stride: u32,
    padded: u32,
    pass: u8,
    height_stride: u32,
}
#[repr(C)]
struct Input {
    index: u32,
    data: *mut c_void,
    size: u32,
    pass: u8,
    kind: i32,
    format: i32,
}
#[repr(C)]
struct Output {
    float: u8,
    prealloc: u8,
    index: u32,
    data: *mut c_void,
    size: u32,
}
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(size_of::<Attr>() == 376 && size_of::<Input>() == 32 && size_of::<Output>() == 24);
};

struct Api {
    init: unsafe extern "C" fn(*mut u64, *mut c_void, u32, u32, *mut c_void) -> i32,
    destroy: unsafe extern "C" fn(u64) -> i32,
    query: unsafe extern "C" fn(u64, u32, *mut c_void, u32) -> i32,
    inputs: unsafe extern "C" fn(u64, u32, *mut Input) -> i32,
    run: unsafe extern "C" fn(u64, *mut c_void) -> i32,
    get: unsafe extern "C" fn(u64, u32, *mut Output, *mut c_void) -> i32,
    release: unsafe extern "C" fn(u64, u32, *mut Output) -> i32,
    path: PathBuf,
    _library: Library,
}
pub(crate) fn locate(dirs: &[String]) -> Option<PathBuf> {
    let platform = if cfg!(target_os = "android") {
        "android-arm64"
    } else {
        "linux-arm64"
    };
    let vendor = std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.join("vendor/rknpu").join(platform)));
    dirs.iter()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .chain(
            std::env::var_os("AM_SDK_RKNN_DIR")
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
        )
        .chain(vendor)
        .map(|p| p.join("librknnrt.so"))
        .find(|p| p.is_file())
}
impl Api {
    fn load(path: PathBuf) -> std::result::Result<Self, libloading::Error> {
        // SAFETY: explicit canonical library path, signatures from the 64-bit runtime ABI.
        // The process singleton keeps every function pointer live.
        unsafe {
            let lib = Library::new(&path)?;
            Ok(Self {
                init: *lib.get(b"rknn_init")?,
                destroy: *lib.get(b"rknn_destroy")?,
                query: *lib.get(b"rknn_query")?,
                inputs: *lib.get(b"rknn_inputs_set")?,
                run: *lib.get(b"rknn_run")?,
                get: *lib.get(b"rknn_outputs_get")?,
                release: *lib.get(b"rknn_outputs_release")?,
                path,
                _library: lib,
            })
        }
    }
}
type Load<T> = std::result::Result<T, &'static str>;
static API: OnceLock<Api> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());
pub(crate) static VERSIONS: OnceLock<(String, Option<String>)> = OnceLock::new();
fn api(dirs: &[String]) -> Load<&'static Api> {
    let path = locate(dirs)
        .and_then(|p| p.canonicalize().ok())
        .ok_or(MISSING)?;
    let _guard = LOCK
        .lock()
        .map_err(|_| "RKNN initialization lock unavailable")?;
    if let Some(api) = API.get() {
        return if api.path == path {
            Ok(api)
        } else {
            Err("RKNN runtime already loaded from another directory")
        };
    }
    let api = Api::load(path).map_err(|_| "cannot load librknnrt.so or required RKNN symbols")?;
    Ok(API.get_or_init(|| api))
}
pub(crate) const MISSING: &str = "librknnrt.so missing; set runtime_dirs or AM_SDK_RKNN_DIR";
fn string(bytes: &[u8]) -> Load<&str> {
    std::str::from_utf8(bytes.split(|&b| b == 0).next().unwrap_or_default())
        .map_err(|_| "invalid RKNN string")
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .split('.');
    Some([
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts
            .next()?
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()?,
    ])
}
pub(crate) const RUNTIME_VERSION: &str = "RKNN runtime version missing or below 1.4.0";
pub(crate) const DRIVER_VERSION: &str = "RKNPU driver below 0.8.2; update device firmware";
fn check_versions(runtime: &str, driver: &str) -> Load<()> {
    if version(runtime).is_none_or(|v| v < [1, 4, 0]) {
        return Err(RUNTIME_VERSION);
    }
    if version(driver).is_some_and(|v| v < [0, 8, 2]) {
        return Err(DRIVER_VERSION);
    }
    Ok(())
}
pub(crate) struct Engine {
    api: &'static Api,
    ctx: u64,
    pub(crate) inputs: Vec<TensorInfo>,
    pub(crate) outputs: Vec<TensorInfo>,
}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe {
            (self.api.destroy)(self.ctx);
        }
    }
}
const IO: &str = "unsupported RKNN tensor layout, name or dimensions";
fn port(a: &Attr, input: bool) -> Load<TensorInfo> {
    let dims = a.dims.get(..a.rank as usize).ok_or(IO)?;
    let name = string(&a.name)?;
    if dims.is_empty()
        || dims.contains(&0)
        || name.is_empty()
        || !matches!(a.format, 0 | 1 | 3)
        || !matches!(a.kind, 0..=3)
    {
        return Err(IO);
    }
    let mut shape: Vec<_> = dims.iter().map(|&n| i64::from(n)).collect();
    if input && a.format == 1 {
        if shape.len() != 4 {
            return Err(IO);
        }
        shape[1..].rotate_right(1);
    }
    let size = byte_count(0, &shape).map_err(|_| IO)?;
    if size > u32::MAX as usize || size / 4 != a.elements as usize {
        return Err(IO);
    }
    Ok(TensorInfo {
        name: name.into(),
        shape,
        dtype: 0,
    })
}
fn output_sizes(outputs: &[TensorInfo], mut remaining: usize) -> Result<Vec<usize>> {
    let mut sizes = Vec::new();
    for out in outputs {
        let n = byte_count(0, &out.shape)?;
        remaining = remaining
            .checked_sub(n.next_multiple_of(8))
            .ok_or_else(|| Error("sdk.resourceExhausted".into()))?;
        sizes.push(n);
    }
    Ok(sizes)
}
impl Engine {
    fn query<T>(&self, cmd: u32, out: &mut T) -> Load<()> {
        // Only called with the fixed-size query records matching cmd below.
        if unsafe {
            (self.api.query)(
                self.ctx,
                cmd,
                std::ptr::from_mut(out).cast(),
                size_of::<T>() as u32,
            )
        } != 0
        {
            return Err("RKNN model query failed");
        }
        Ok(())
    }
    fn ports(&self, cmd: u32, count: u32) -> Load<Vec<TensorInfo>> {
        if !(1..=32).contains(&count) {
            return Err(IO);
        }
        let mut ports = Vec::<TensorInfo>::new();
        for index in 0..count {
            let mut attr: Attr = unsafe { std::mem::zeroed() };
            attr.index = index;
            self.query(cmd, &mut attr)?;
            let info = port(&attr, cmd == 1)?;
            if ports.iter().any(|p| p.name == info.name) {
                return Err(IO);
            }
            ports.push(info);
        }
        Ok(ports)
    }
    pub(crate) fn create(bytes: &[u8], dirs: &[String]) -> Load<Self> {
        if bytes.len() < 16 || !bytes.starts_with(b"RKNN") {
            return Err("truncated or invalid RKNN model");
        }
        let size = u32::try_from(bytes.len()).map_err(|_| "RKNN model too large")?;
        let api = api(dirs)?;
        let mut ctx = 0;
        let mut model = bytes.to_vec();
        if unsafe { (api.init)(&mut ctx, model.as_mut_ptr().cast(), size, 0, null_mut()) } != 0 {
            return Err("rknn_init failed; check model, runtime and device firmware compatibility");
        }
        let mut engine = Self {
            api,
            ctx,
            inputs: vec![],
            outputs: vec![],
        };
        let mut versions = [[0u8; 256]; 2];
        engine.query(5, &mut versions)?;
        let runtime = string(&versions[0])?;
        let driver = string(&versions[1])?;
        VERSIONS.get_or_init(|| {
            (
                runtime.to_owned(),
                (!driver.is_empty()).then(|| driver.to_owned()),
            )
        });
        check_versions(runtime, driver)?;
        let mut counts = [0u32; 2];
        engine.query(0, &mut counts)?;
        engine.inputs = engine.ports(1, counts[0])?;
        engine.outputs = engine.ports(2, counts[1])?;
        Ok(engine)
    }
    pub(crate) fn infer(
        &mut self,
        inputs: &[&TensorData],
        remaining: usize,
        native: &mut Option<i32>,
    ) -> Result<Vec<TensorData>> {
        let fail = || Error("vision.inferenceFailed".into());
        let sizes = output_sizes(&self.outputs, remaining)?;
        let mut args = Vec::new();
        for (i, port) in self.inputs.iter().enumerate() {
            let tensor = inputs
                .iter()
                .find(|t| t.info.name == port.name)
                .ok_or_else(fail)?;
            args.push(Input {
                index: i as u32,
                data: tensor.bytes().as_ptr().cast_mut().cast(),
                size: tensor.bytes().len() as u32,
                pass: 0,
                kind: 0,
                format: 0,
            });
        }
        let mut outputs: Vec<_> = (0..self.outputs.len())
            .map(|i| Output {
                float: 1,
                prealloc: 0,
                index: i as u32,
                data: null_mut(),
                size: 0,
            })
            .collect();
        let n = outputs.len() as u32;
        // SAFETY: exclusive synchronous context, validated read-only input buffers
        // outlive run. Every successful get is paired with release, including copy errors.
        unsafe {
            let rc = (self.api.inputs)(self.ctx, args.len() as u32, args.as_mut_ptr());
            if rc != 0 {
                *native = Some(rc);
                return Err(fail());
            }
            let rc = (self.api.run)(self.ctx, null_mut());
            *native = Some(rc);
            if rc != 0 {
                return Err(fail());
            }
            if (self.api.get)(self.ctx, n, outputs.as_mut_ptr(), null_mut()) != 0 {
                return Err(fail());
            }
            let result = outputs
                .iter()
                .zip(&self.outputs)
                .zip(sizes)
                .map(|((out, info), size)| {
                    if out.data.is_null() || out.size as usize != size {
                        return Err(fail());
                    }
                    TensorData::new(
                        info.clone(),
                        std::slice::from_raw_parts(out.data.cast(), size),
                    )
                })
                .collect();
            if (self.api.release)(self.ctx, n, outputs.as_mut_ptr()) != 0 {
                return Err(fail());
            }
            result
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_floor() {
        assert!(check_versions("2.5.0 (build)", "0.8.2").is_ok());
        assert!(check_versions("1.4.0", "unknown").is_ok());
        assert!(check_versions("1.3.9", "0.9.8").is_err());
        assert!(check_versions("2.5.0", "v0.8.1").is_err());
        assert!(Engine::create(b"RKNN", &[]).is_err());
    }
    #[test]
    fn aligned_budget_precedes_native_execution() {
        let outputs = vec![
            TensorInfo {
                name: "a".into(),
                shape: vec![1],
                dtype: 0,
            },
            TensorInfo {
                name: "b".into(),
                shape: vec![3],
                dtype: 0,
            },
        ];
        assert_eq!(output_sizes(&outputs, 24).unwrap(), [4, 12]);
        assert_eq!(
            output_sizes(&outputs, 23).unwrap_err().0,
            "sdk.resourceExhausted"
        );
    }
    #[test]
    fn static_io() {
        let mut a: Attr = unsafe { std::mem::zeroed() };
        a.rank = 4;
        a.dims[..4].copy_from_slice(&[1, 8, 8, 3]);
        a.format = 1;
        a.kind = 2;
        a.elements = 192;
        a.name[0] = b'x';
        assert_eq!(port(&a, true).unwrap().shape, [1, 3, 8, 8]);
        a.elements = 193;
        assert!(port(&a, true).is_err());
        a.rank = 17;
        assert!(port(&a, true).is_err());
    }
}
