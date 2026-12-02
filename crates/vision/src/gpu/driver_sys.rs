//! CUDA driver API 最小 FFI（M2b 3.4）：模块 JIT 加载/kernel launch/显存管理。
//! nvcuda.dll 由 NVIDIA 驱动提供（系统加载）；PTX 经 cuModuleLoadData JIT。
use std::ffi::c_void;
use std::sync::Arc;

pub type CuResult = i32;
const CUDA_SUCCESS: CuResult = 0;

/// NVIDIA 驱动库文件名：Windows=nvcuda.dll；Linux/安卓=libcuda.so.1。
const DRIVER_LIBRARY: &str = if cfg!(windows) {
    "nvcuda.dll"
} else {
    "libcuda.so.1"
};

/// kernel 参数块（cuLaunchKernel 的 void**）。
pub struct KernelParams {
    slots: Vec<usize>,
}

impl Default for KernelParams {
    fn default() -> Self {
        Self::new()
    }
}

impl KernelParams {
    pub fn new() -> Self {
        Self { slots: Vec::new() }
    }
    pub fn push_u32(&mut self, value: u32) {
        self.slots.push(value as usize);
    }
    pub fn push_f32(&mut self, value: f32) {
        self.slots.push(value.to_bits() as usize);
    }
    pub fn push_u64(&mut self, value: u64) {
        self.slots.push(value as usize);
    }
    /// 组装参数指针数组：每个槽是值的地址。
    pub fn pointers(&self) -> Vec<*const c_void> {
        self.slots
            .iter()
            .map(|s| s as *const _ as *const c_void)
            .collect()
    }
}

pub struct DriverApi {
    pub cu_init: unsafe extern "C" fn(u32) -> CuResult,
    pub ctx_get_current: unsafe extern "C" fn(*mut *mut c_void) -> CuResult,
    pub primary_ctx_retain: unsafe extern "C" fn(i32, *mut *mut c_void) -> CuResult,
    pub device_get: unsafe extern "C" fn(*mut i32, i32) -> CuResult,
    pub ctx_create: unsafe extern "C" fn(*mut *mut c_void, u32, i32) -> CuResult,
    pub ctx_set_current: unsafe extern "C" fn(*mut c_void) -> CuResult,
    pub ctx_synchronize: unsafe extern "C" fn() -> CuResult,
    /// kernel 完成事件（A 线三靶点优化）：细粒度同步替代全上下文等待。
    pub event_create: unsafe extern "C" fn(*mut *mut c_void, u32) -> CuResult,
    pub event_record: unsafe extern "C" fn(*mut c_void, *mut c_void) -> CuResult,
    pub event_synchronize: unsafe extern "C" fn(*mut c_void) -> CuResult,
    #[allow(dead_code)]
    pub event_destroy: unsafe extern "C" fn(*mut c_void) -> CuResult,
    pub module_load_data: unsafe extern "C" fn(*mut *mut c_void, *const c_void) -> CuResult,
    pub module_get_function:
        unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *const u8) -> CuResult,
    pub launch_kernel: unsafe extern "C" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        *mut c_void,
        *mut *mut c_void,
        *mut c_void,
    ) -> CuResult,
    pub mem_alloc: unsafe extern "C" fn(*mut *mut c_void, usize) -> CuResult,
    pub mem_free: unsafe extern "C" fn(*mut c_void) -> CuResult,
    pub memcpy_dtoh: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> CuResult,
    pub memcpy_htod: unsafe extern "C" fn(*mut c_void, *const c_void, usize) -> CuResult,
}

impl DriverApi {
    /// 建立 GPU 管线上下文：**primary context**（与 runtime API 互操作注册/拷贝、
    /// ORT CUDA EP 同一 primary）。路径：cuInit → runtime cudaSetDevice 激活
    /// primary → cuCtxGetCurrent 取句柄（本机 cuDevicePrimaryCtxRetain 直调
    /// 报 INVALID_DEVICE 的驱动行为，2026-10-29 实测；runtime 激活等价）。
    /// 上下文生命周期由 primary 引用计数管理，不显式销毁。
    /// ordinal 为目标 CUDA 设备（F03：随会话定向接线；此前恒 0 与非 0 定向脱节）。
    pub fn establish_context(self: &Arc<Self>, ordinal: u32) -> Result<*mut c_void, crate::Error> {
        // primary 版：与 runtime API / ORT CUDA EP 同一 primary（管线用）
        self.check(unsafe { (self.cu_init)(0) }, "cuInit")?;
        let runtime =
            super::cuda_sys::CudaApi::load().map_err(|_| crate::Error("cudart 不可用".into()))?;
        self.check(
            unsafe { (runtime.set_device)(ordinal.min(i32::MAX as u32) as i32) },
            "runtime设备激活",
        )?;
        let mut context: *mut c_void = std::ptr::null_mut();
        let code = unsafe { (self.ctx_get_current)(&mut context) };
        if code != 0 || context.is_null() {
            return Err(crate::Error(
                "primary上下文获取失败（runtime 激活后 current 为空）".into(),
            ));
        }
        Ok(context)
    }

    /// 自建 driver 上下文（纯 driver 路径：kernel 对拍测试用；与 runtime/ORT
    /// 混用时自建 ctx 的 cuMemAlloc 会报 INVALID_CONTEXT，见 establish_context）。
    pub fn establish_context_driver(self: &Arc<Self>) -> Result<*mut c_void, crate::Error> {
        self.check(unsafe { (self.cu_init)(0) }, "cuInit")?;
        let mut device: i32 = 0;
        self.check(unsafe { (self.device_get)(&mut device, 0) }, "cuDeviceGet")?;
        let mut context: *mut c_void = std::ptr::null_mut();
        self.check(
            unsafe { (self.ctx_create)(&mut context, 0, device) },
            "cuCtxCreate",
        )?;
        Ok(context)
    }
    #[allow(clippy::missing_transmute_annotations)]
    pub fn load() -> Result<Arc<Self>, &'static str> {
        let library =
            unsafe { libloading::Library::new(DRIVER_LIBRARY).map_err(|_| "nvcuda 加载失败")? };
        macro_rules! cast {
            ($name:expr) => {
                unsafe { std::mem::transmute::<*mut c_void, _>(sym($name)?) }
            };
        }
        fn sym(name: &[u8]) -> Result<*mut c_void, &'static str> {
            unsafe {
                // nvcuda 进程内常驻（驱动加载），符号查后库句柄保活。
                let library = libloading::Library::new(DRIVER_LIBRARY).map_err(|_| "nvcuda")?;
                let address = library.get(name).map(|s| *s).map_err(|_| "驱动符号缺失")?;
                std::mem::forget(library);
                Ok(address)
            }
        }
        let api = Self {
            cu_init: cast!(b"cuInit\0"),
            ctx_get_current: cast!(b"cuCtxGetCurrent\0"),
            primary_ctx_retain: cast!(b"cuDevicePrimaryCtxRetain\0"),
            device_get: cast!(b"cuDeviceGet\0"),
            ctx_create: cast!(b"cuCtxCreate\0"),
            ctx_set_current: cast!(b"cuCtxSetCurrent\0"),
            ctx_synchronize: cast!(b"cuCtxSynchronize\0"),
            event_create: cast!(b"cuEventCreate\0"),
            event_record: cast!(b"cuEventRecord\0"),
            event_synchronize: cast!(b"cuEventSynchronize\0"),
            event_destroy: cast!(b"cuEventDestroy\0"),
            module_load_data: cast!(b"cuModuleLoadData\0"),
            module_get_function: cast!(b"cuModuleGetFunction\0"),
            launch_kernel: cast!(b"cuLaunchKernel\0"),
            // 本机驱动上 _v2 符号在纯 driver context 下报 INVALID_CONTEXT（2026-10-29
            // 实测：同 context 非 v2 符号成功）；与探针验证一致使用旧符号。
            mem_alloc: cast!(b"cuMemAlloc\0"),
            mem_free: cast!(b"cuMemFree\0"),
            memcpy_dtoh: cast!(b"cuMemcpyDtoH\0"),
            memcpy_htod: cast!(b"cuMemcpyHtoD\0"),
        };
        std::mem::forget(library);
        Ok(Arc::new(api))
    }

    pub fn check(&self, code: CuResult, context: &str) -> Result<(), crate::Error> {
        if code == CUDA_SUCCESS {
            Ok(())
        } else {
            Err(crate::Error(format!("CUDA驱动 {context} 失败({code})")))
        }
    }
}

/// JIT 加载 PTX 文本并取 kernel 句柄。
pub struct KernelModule {
    pub api: Arc<DriverApi>,
    /// CUmodule 句柄：function 的生命周期依赖它存活（进程内保活，不显式卸载）。
    #[allow(dead_code)]
    module: *mut c_void,
    function: *mut c_void,
}

impl KernelModule {
    pub fn load_bgra_letterbox(api: Arc<DriverApi>) -> Result<Self, crate::Error> {
        const PTX: &str = include_str!("bgra_letterbox.ptx");
        let mut module: *mut c_void = std::ptr::null_mut();
        // PTX 文本需 NUL 结尾。
        let text = format!("{PTX}\0");
        unsafe {
            api.check(
                (api.module_load_data)(&mut module, text.as_ptr().cast()),
                "模块JIT加载",
            )?
        };
        let mut function: *mut c_void = std::ptr::null_mut();
        let name = b"bgra_letterbox\0";
        unsafe {
            api.check(
                (api.module_get_function)(&mut function, module, name.as_ptr()),
                "kernel句柄获取",
            )?
        };
        Ok(Self {
            api,
            module,
            function,
        })
    }

    /// 启动 BGRA letterbox kernel；grid 覆盖 dst 全像素（block 16x16）。
    /// 参数与 PTX 入口一一对应（内核入口签名决定，非 SDK 公开接口）。
    #[allow(clippy::too_many_arguments)]
    pub fn launch(
        &self,
        bgra_ptr: u64,
        src_w: u32,
        src_h: u32,
        dst_w: u32,
        dst_h: u32,
        rw: u32,
        rh: u32,
        out_ptr: u64,
    ) -> Result<(), crate::Error> {
        self.launch_region(
            bgra_ptr, src_w, src_h, dst_w, dst_h, rw, rh, out_ptr, src_w, 0, 0, 0, 1.0, 0, 0.0,
            0.0, 1.0,
        )
    }

    /// 完整参数面（含 classify center-crop 四参数，F02）：crop 非 0 时 kernel
    /// 以 (d+0.5)/crop_scale - 0.5 + crop_{x,y} 重写采样映射（源域窗口偏移），
    /// letterbox/ROI 调用方传 crop=0 保持原行为。P1 修复起采样源为 VP 转换的
    /// BGRA 平面（pitch 单位=像素，字节距在 kernel 内 ×4）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn launch_region(
        &self,
        bgra_ptr: u64,
        src_w: u32,
        src_h: u32,
        dst_w: u32,
        dst_h: u32,
        rw: u32,
        rh: u32,
        out_ptr: u64,
        pitch: u32,
        x: u32,
        y: u32,
        sampling: u32,
        roi_scale: f32,
        crop: u32,
        crop_x: f32,
        crop_y: f32,
        crop_scale: f32,
    ) -> Result<(), crate::Error> {
        let mut params = KernelParams::new();
        params.push_u64(bgra_ptr);
        params.push_u32(src_w);
        params.push_u32(src_h);
        params.push_u32(dst_w);
        params.push_u32(dst_h);
        params.push_u32(rw);
        params.push_u32(rh);
        params.push_u64(out_ptr);
        params.push_u32(pitch);
        params.push_u32(x);
        params.push_u32(y);
        params.push_u32(sampling);
        params.push_f32(roi_scale);
        params.push_u32(crop);
        params.push_f32(crop_x);
        params.push_f32(crop_y);
        params.push_f32(crop_scale);
        let mut pointers: Vec<*mut c_void> = params
            .pointers()
            .into_iter()
            .map(|p| p as *mut c_void)
            .collect();
        let blocks_x = dst_w.div_ceil(16);
        let blocks_y = dst_h.div_ceil(16);
        let code = unsafe {
            (self.api.launch_kernel)(
                self.function,
                blocks_x,
                blocks_y,
                1,
                16,
                16,
                1,
                0,
                std::ptr::null_mut(),
                pointers.as_mut_ptr(),
                std::ptr::null_mut(),
            )
        };
        self.api.check(code, "kernel启动")
    }
}

impl Drop for KernelModule {
    fn drop(&mut self) {
        // 模块卸载省略：进程生命周期内复用，cuModuleUnload 非必需。
    }
}
