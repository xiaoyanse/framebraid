//! GPU 能力位平台门（enable-jetson-cuda-inference）：非 Windows 构建上两个 GPU
//! 能力位必须不置位——门在 `GpuPipeline::available()` 源头生效；Windows 读数零
//! 变化由发布库改动前后对照读数承载（`.local/tests/jetson-cuda-*/before/after-readout.json`）。
//! Linux 臂的先红后绿只能在装有 CUDA 运行库的设备上呈现（cudart 可载时旧判定会
//! 误置位）；设备上的能力位读数与级联入口、CUDA 会话 GPU 帧输入的入口级「不支持」
//! 读数已写成下方 aarch64 设备用例（cfg 门控、#[ignore] 显式跑）。

#[cfg(test)]
mod gpu_platform_gate {
    use crate::domain;
    use am_sdk_support::{abi::*, context};
    use std::mem::size_of;

    fn params() -> amv_init_params_t {
        amv_init_params_t {
            struct_size: size_of::<amv_init_params_t>() as u32,
            abi_version: AM_ABI_VERSION,
            infer_threads: 2,
            ..Default::default()
        }
    }

    #[test]
    fn gpu_capability_bits_follow_platform_gate() {
        let mut admitted = None;
        for _ in 0..600 {
            match unsafe { context::initialize_vision(domain(), &params()) } {
                Ok(key) => {
                    admitted = Some(key);
                    break;
                }
                Err(AM_ERR_SDK_RESOURCE_EXHAUSTED) => {
                    std::thread::sleep(std::time::Duration::from_millis(5))
                }
                Err(other) => panic!("vision ctx init: {other}"),
            }
        }
        let ctx = admitted.expect("vision ctx admission");
        let mut capability = amv_capability_t::default();
        assert_eq!(
            unsafe { crate::amv_query_capability(ctx as _, &mut capability) },
            AM_ERR_SDK_OK
        );
        if cfg!(windows) {
            // Windows 读数零变化不在此断言位值（发布库前后对照承载）；查询本身必须成功。
        } else {
            assert_eq!(
                capability.feature_bits & (AMV_CAP_GPU_FRAME_INPUT | AMV_CAP_GPU_CASCADE) as u32,
                0,
                "Linux 构建上两个 GPU 能力位必须不置位（平台门源头判定，不依赖 D3D11 运行时探测）"
            );
        }
        domain().close(ctx, 5000).unwrap();
        domain().destroy(ctx).unwrap();
    }

    // 仅编译目标自检：本文件 aarch64 臂只在 Linux aarch64 构建编译，此用例只锁定
    // 构建目标本身，不承载下方设备读数。
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    fn aarch64_build_target_self_check() {
        assert!(cfg!(target_os = "linux") && !cfg!(windows));
    }

    // 设备用例：Jetson 真机（有 cudart/nvcuda + GPU 包）——能力位先红后绿的设备臂
    // 与入口级「不支持」读数。路径经环境变量注入：AM_SDK_ORT_DIR=GPU 运行库目录
    //（onnxruntime capi），AM_SDK_RAW_MODEL=detect-yolo11n-nms-v1 档案匹配的 ONNX。

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    fn device_ctx(ort_dir: &str) -> usize {
        use std::ffi::{c_char, CString};
        let names = vec![CString::new(ort_dir).unwrap()];
        let pointers: Vec<*const c_char> = names.iter().map(|d| d.as_ptr()).collect();
        let mut init = params();
        init.runtime_dirs_utf8 = pointers.as_ptr();
        init.runtime_dir_count = pointers.len() as u32;
        unsafe { context::initialize_vision(domain(), &init) }.expect("vision ctx")
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    struct DeviceGuard {
        ctx: usize,
        models: Vec<usize>,
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    impl DeviceGuard {
        fn track(&mut self, key: usize) {
            self.models.push(key);
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    impl Drop for DeviceGuard {
        fn drop(&mut self) {
            for key in self.models.iter() {
                let _ = domain().close(*key, 5000);
                let _ = domain().destroy(*key);
            }
            let _ = domain().close(self.ctx, 5000);
            let _ = domain().destroy(self.ctx);
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    fn env_path(name: &str) -> String {
        std::env::var(name).unwrap_or_else(|_| panic!("缺少环境变量 {name}"))
    }

    /// 严格 CUDA 定向装载 detect 档案会话；装载成功且真落 backend 2 本身即
    /// GPU 包 FFI 级装载自检证据（不容静默回落冒充）。
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    fn load_detect_cuda(ctx: usize, path: &str) -> usize {
        use std::ffi::CString;
        let cpath = CString::new(path).unwrap();
        let cprofile = CString::new("detect-yolo11n-nms-v1").unwrap();
        let candidates = [am_backend_candidate_t {
            backend: AM_BACKEND_CUDA as u32,
            device_id: 0,
        }];
        let selection = am_backend_selection_t {
            struct_size: size_of::<am_backend_selection_t>() as u32,
            candidate_count: 1,
            candidates: candidates.as_ptr(),
            allow_fallback: 0,
            budget_ms: 5000,
            device: std::ptr::null(),
            options: std::ptr::null(),
        };
        let desc = am_model_desc_t {
            struct_size: size_of::<am_model_desc_t>() as u32,
            path_utf8: cpath.as_ptr(),
            load_mode: AM_LOAD_PROFILE,
            profile_id: cprofile.as_ptr(),
            backend: std::ptr::null(),
            intra_threads: 2,
        };
        let mut out: *mut amv_model_t = std::ptr::null_mut();
        let mut id = 0u64;
        let rc = unsafe {
            crate::inference::selected_exports::amv_model_load_selected(
                ctx as _, &desc, &selection, &mut out, &mut id,
            )
        };
        if rc != AM_ERR_SDK_OK {
            let mut info = am_error_info_t::default();
            let _ = unsafe { crate::amv_get_last_error(ctx as _, &mut info) };
            let detail = if info.message_utf8.is_null() {
                String::new()
            } else {
                unsafe { std::ffi::CStr::from_ptr(info.message_utf8) }
                    .to_string_lossy()
                    .into_owned()
            };
            panic!("CUDA 会话装载失败 rc={rc} detail={detail}");
        }
        let mut info = am_model_info_t::default();
        assert_eq!(
            unsafe { crate::inference::exports::amv_model_get_info(out as _, &mut info) },
            AM_ERR_SDK_OK
        );
        assert_eq!(
            info.execution.actual, AM_BACKEND_CUDA as u32,
            "严格 CUDA 定向必须真落在 CUDA EP"
        );
        out as usize
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    #[ignore = "待设备：Jetson 真机有 CUDA 驱动时能力位仍不置位（先红后绿的设备臂）"]
    fn aarch64_capability_bits_stay_unset_with_cuda_driver_on_device() {
        let report =
            am_vision_core::sdk::runtime::devices::probe(std::time::Duration::from_secs(2))
                .expect("设备探测应成功");
        assert!(
            report.cuda_driver_present,
            "设备前置：libcuda.so.1 必须在场（{report:?}）"
        );
        let mut admitted = None;
        for _ in 0..600 {
            match unsafe { context::initialize_vision(domain(), &params()) } {
                Ok(key) => {
                    admitted = Some(key);
                    break;
                }
                Err(AM_ERR_SDK_RESOURCE_EXHAUSTED) => {
                    std::thread::sleep(std::time::Duration::from_millis(5))
                }
                Err(other) => panic!("vision ctx init: {other}"),
            }
        }
        let ctx = admitted.expect("vision ctx admission");
        let mut capability = amv_capability_t::default();
        assert_eq!(
            unsafe { crate::amv_query_capability(ctx as _, &mut capability) },
            AM_ERR_SDK_OK
        );
        assert_eq!(
            capability.feature_bits & (AMV_CAP_GPU_FRAME_INPUT | AMV_CAP_GPU_CASCADE) as u32,
            0,
            "有 CUDA 驱动的 Linux 构建上两个 GPU 能力位仍必须不置位（平台门源头判定）"
        );
        domain().close(ctx, 5000).unwrap();
        domain().destroy(ctx).unwrap();
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    #[ignore = "待设备：Jetson 真机 CUDA 会话 GPU 帧直传入口返回 notSupported（平台门源头拒绝）"]
    fn aarch64_cuda_session_gpu_frame_image_entry_unsupported_on_device() {
        let ort_dir = env_path("AM_SDK_ORT_DIR");
        let model_path = env_path("AM_SDK_RAW_MODEL");
        let ctx = device_ctx(&ort_dir);
        let mut guard = DeviceGuard {
            ctx,
            models: Vec::new(),
        };
        let model = load_detect_cuda(ctx, &model_path);
        guard.track(model);
        let gpu_ref = am_gpu_frame_ref_t {
            width: 640,
            height: 640,
            d3d_format: 103,
            // 平台门在接受段即拒绝，capture 前不触纹理，占位非空指针即可过校验。
            texture: 1usize as *mut std::ffi::c_void,
            ..Default::default()
        };
        let mut input = am_image_input_t {
            kind: AM_IMG_GPU_FRAME,
            ..Default::default()
        };
        input.gpu = &gpu_ref;
        let mut out = std::ptr::null_mut();
        let mut id = 0u64;
        let rc = unsafe {
            crate::inference::exports::amv_infer_image_sync(
                model as _,
                &input,
                std::ptr::null(),
                &mut out,
                &mut id,
            )
        };
        assert_eq!(
            rc, AM_ERR_SDK_NOT_SUPPORTED,
            "CUDA 会话 GPU 帧直传必须返回 notSupported"
        );
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    #[ignore = "待设备：Jetson 真机两 CUDA 会话级联 GPU 帧入口返回 notSupported（平台门源头拒绝）"]
    fn aarch64_two_cuda_sessions_cascade_gpu_frame_entry_unsupported_on_device() {
        let ort_dir = env_path("AM_SDK_ORT_DIR");
        let model_path = env_path("AM_SDK_RAW_MODEL");
        let ctx = device_ctx(&ort_dir);
        let mut guard = DeviceGuard {
            ctx,
            models: Vec::new(),
        };
        let primary = load_detect_cuda(ctx, &model_path);
        guard.track(primary);
        let secondary = load_detect_cuda(ctx, &model_path);
        guard.track(secondary);
        let gpu_ref = am_gpu_frame_ref_t {
            width: 640,
            height: 640,
            d3d_format: 103,
            // 平台门在接受段即拒绝，capture 前不触纹理，占位非空指针即可过校验。
            texture: 1usize as *mut std::ffi::c_void,
            ..Default::default()
        };
        let mut input = am_image_input_t {
            kind: AM_IMG_GPU_FRAME,
            ..Default::default()
        };
        input.gpu = &gpu_ref;
        let request = am_cascade_request_t::default();
        let infer_params = am_infer_params_t::default();
        let mut out = std::ptr::null_mut();
        let mut id = 0u64;
        let rc = unsafe {
            crate::inference::exports::amv_infer_cascade_sync(
                primary as _,
                secondary as _,
                &input,
                &request,
                &infer_params,
                &mut out,
                &mut id,
            )
        };
        assert_eq!(
            rc, AM_ERR_SDK_NOT_SUPPORTED,
            "两 CUDA 会话级联 GPU 帧必须返回 notSupported"
        );
    }
}
