// 由scripts/sdk/generate-rust-abi.mjs生成；与公开C头文件同源，勿手改。
use super::*;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct am_image_input_t {
    pub struct_size: u32,
    pub kind: u32,
    pub encoded: *const u8,
    pub encoded_size: u64,
    pub view: *const am_pixel_view_t,
    pub assoc: *const am_frame_assoc_t,
    pub flags: u32,
    pub gpu: *const am_gpu_frame_ref_t,
}
impl Default for am_image_input_t {
    fn default() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            kind: Default::default(),
            encoded: Default::default(),
            encoded_size: Default::default(),
            view: Default::default(),
            assoc: Default::default(),
            flags: Default::default(),
            gpu: Default::default(),
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct am_cascade_rule_t {
    pub struct_size: u32,
    pub source_class_id: i32,
    pub expand: f32,
    pub min_roi_size: f32,
}
impl Default for am_cascade_rule_t {
    fn default() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            source_class_id: Default::default(),
            expand: Default::default(),
            min_roi_size: Default::default(),
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct am_cascade_request_t {
    pub struct_size: u32,
    pub static_rois: *const f32,
    pub static_roi_count: u32,
    pub rules: *const am_cascade_rule_t,
    pub rule_count: u32,
    pub secondary_confidence: f32,
}
impl Default for am_cascade_request_t {
    fn default() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            static_rois: Default::default(),
            static_roi_count: Default::default(),
            rules: Default::default(),
            rule_count: Default::default(),
            secondary_confidence: Default::default(),
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct am_cascade_hit_t {
    pub primary_index: i32,
    pub roi: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct am_cascade_result_t {
    pub struct_size: u32,
    pub secondary_count: u32,
    pub secondary: *const am_detect_box_t,
    pub hits: *const am_cascade_hit_t,
    pub skipped_count: u32,
}
impl Default for am_cascade_result_t {
    fn default() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            secondary_count: Default::default(),
            secondary: Default::default(),
            hits: Default::default(),
            skipped_count: Default::default(),
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct am_device_filter_t {
    pub enabled: u32,
    pub class_id: i32,
    pub min_confidence: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct am_infer_params_t {
    pub struct_size: u32,
    pub confidence_threshold: f32,
    pub nms_iou_threshold: f32,
    pub max_det: u32,
    pub sync_deadline_ms: u32,
    pub slot_key: u64,
    pub raw_preprocess: *const am_raw_preprocess_t,
    pub reserved: [u32; 2],
    pub device_resident_outputs: u32,
    pub device_filter: am_device_filter_t,
}
impl Default for am_infer_params_t {
    fn default() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            confidence_threshold: Default::default(),
            nms_iou_threshold: Default::default(),
            max_det: Default::default(),
            sync_deadline_ms: Default::default(),
            slot_key: Default::default(),
            raw_preprocess: Default::default(),
            reserved: [Default::default(); 2],
            device_resident_outputs: Default::default(),
            device_filter: Default::default(),
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct am_tensor_in_t {
    pub name: *const c_char,
    pub dtype: u32,
    pub shape: *const i64,
    pub shape_len: u32,
    pub data: *const c_void,
    pub data_size: u64,
    pub flags: u32,
    pub assoc: *const am_frame_assoc_t,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct am_batch_item_t {
    pub struct_size: u32,
    pub image: *const am_image_input_t,
    pub tensor_count: u32,
    pub tensors: *const am_tensor_in_t,
    pub slot_key: u64,
    pub raw_preprocess: *const am_raw_preprocess_t,
}
impl Default for am_batch_item_t {
    fn default() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            image: Default::default(),
            tensor_count: Default::default(),
            tensors: Default::default(),
            slot_key: Default::default(),
            raw_preprocess: Default::default(),
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct am_batch_options_t {
    pub struct_size: u32,
    pub batch_mode: u32,
    pub wait_deadline_ms: u32,
}
impl Default for am_batch_options_t {
    fn default() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            batch_mode: Default::default(),
            wait_deadline_ms: Default::default(),
        }
    }
}
