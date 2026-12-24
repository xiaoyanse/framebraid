// 由scripts/sdk/generate-rust-abi.mjs生成；与公开C头文件同源，勿手改。
use crate::*;
#[test]
fn am_backend_row_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_backend_row_t>(), 32);
    assert_eq!(core::mem::align_of::<am_backend_row_t>(), 8);
    assert_eq!(
        core::mem::offset_of!(am_backend_row_t, backend),
        0,
        "am_backend_row_t.backend"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_row_t, hw_detected),
        4,
        "am_backend_row_t.hw_detected"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_row_t, deps_present),
        8,
        "am_backend_row_t.deps_present"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_row_t, provider_loadable),
        12,
        "am_backend_row_t.provider_loadable"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_row_t, verified),
        16,
        "am_backend_row_t.verified"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_row_t, note_utf8),
        24,
        "am_backend_row_t.note_utf8"
    );
}
#[test]
fn am_backend_matrix_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_backend_matrix_t>(), 16);
    assert_eq!(core::mem::align_of::<am_backend_matrix_t>(), 8);
    assert_eq!(
        core::mem::offset_of!(am_backend_matrix_t, struct_size),
        0,
        "am_backend_matrix_t.struct_size"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_matrix_t, row_count),
        4,
        "am_backend_matrix_t.row_count"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_matrix_t, rows),
        8,
        "am_backend_matrix_t.rows"
    );
}
#[test]
fn am_backend_candidate_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_backend_candidate_t>(), 8);
    assert_eq!(core::mem::align_of::<am_backend_candidate_t>(), 4);
    assert_eq!(
        core::mem::offset_of!(am_backend_candidate_t, backend),
        0,
        "am_backend_candidate_t.backend"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_candidate_t, device_id),
        4,
        "am_backend_candidate_t.device_id"
    );
}
#[test]
fn am_device_selector_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_device_selector_t>(), 32);
    assert_eq!(core::mem::align_of::<am_device_selector_t>(), 8);
    assert_eq!(
        core::mem::offset_of!(am_device_selector_t, struct_size),
        0,
        "am_device_selector_t.struct_size"
    );
    assert_eq!(
        core::mem::offset_of!(am_device_selector_t, match_utf8),
        8,
        "am_device_selector_t.match_utf8"
    );
    assert_eq!(
        core::mem::offset_of!(am_device_selector_t, match_bytes),
        16,
        "am_device_selector_t.match_bytes"
    );
    assert_eq!(
        core::mem::offset_of!(am_device_selector_t, instance),
        20,
        "am_device_selector_t.instance"
    );
    assert_eq!(
        core::mem::offset_of!(am_device_selector_t, reserved),
        24,
        "am_device_selector_t.reserved"
    );
}
#[test]
fn amv_load_options_t_matches_c() {
    assert_eq!(core::mem::size_of::<amv_load_options_t>(), 12);
    assert_eq!(core::mem::align_of::<amv_load_options_t>(), 4);
    assert_eq!(
        core::mem::offset_of!(amv_load_options_t, struct_size),
        0,
        "amv_load_options_t.struct_size"
    );
    assert_eq!(
        core::mem::offset_of!(amv_load_options_t, cpu_idle_stop),
        4,
        "amv_load_options_t.cpu_idle_stop"
    );
    assert_eq!(
        core::mem::offset_of!(amv_load_options_t, reserved),
        8,
        "amv_load_options_t.reserved"
    );
}
#[test]
fn am_backend_selection_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_backend_selection_t>(), 40);
    assert_eq!(core::mem::align_of::<am_backend_selection_t>(), 8);
    assert_eq!(
        core::mem::offset_of!(am_backend_selection_t, struct_size),
        0,
        "am_backend_selection_t.struct_size"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_selection_t, candidate_count),
        4,
        "am_backend_selection_t.candidate_count"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_selection_t, candidates),
        8,
        "am_backend_selection_t.candidates"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_selection_t, allow_fallback),
        16,
        "am_backend_selection_t.allow_fallback"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_selection_t, budget_ms),
        20,
        "am_backend_selection_t.budget_ms"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_selection_t, device),
        24,
        "am_backend_selection_t.device"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_selection_t, options),
        32,
        "am_backend_selection_t.options"
    );
}
#[test]
fn am_backend_policy_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_backend_policy_t>(), 12);
    assert_eq!(core::mem::align_of::<am_backend_policy_t>(), 4);
    assert_eq!(
        core::mem::offset_of!(am_backend_policy_t, struct_size),
        0,
        "am_backend_policy_t.struct_size"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_policy_t, requested),
        4,
        "am_backend_policy_t.requested"
    );
    assert_eq!(
        core::mem::offset_of!(am_backend_policy_t, strict),
        8,
        "am_backend_policy_t.strict"
    );
}
#[test]
fn am_raw_preprocess_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_raw_preprocess_t>(), 56);
    assert_eq!(core::mem::align_of::<am_raw_preprocess_t>(), 4);
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, struct_size),
        0,
        "am_raw_preprocess_t.struct_size"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, resize),
        4,
        "am_raw_preprocess_t.resize"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, target_w),
        8,
        "am_raw_preprocess_t.target_w"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, target_h),
        12,
        "am_raw_preprocess_t.target_h"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, fill_value),
        16,
        "am_raw_preprocess_t.fill_value"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, color_order),
        20,
        "am_raw_preprocess_t.color_order"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, normalize),
        24,
        "am_raw_preprocess_t.normalize"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, mean),
        28,
        "am_raw_preprocess_t.mean"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, std),
        40,
        "am_raw_preprocess_t.std"
    );
    assert_eq!(
        core::mem::offset_of!(am_raw_preprocess_t, layout),
        52,
        "am_raw_preprocess_t.layout"
    );
}
#[test]
fn am_model_desc_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_model_desc_t>(), 48);
    assert_eq!(core::mem::align_of::<am_model_desc_t>(), 8);
    assert_eq!(
        core::mem::offset_of!(am_model_desc_t, struct_size),
        0,
        "am_model_desc_t.struct_size"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_desc_t, path_utf8),
        8,
        "am_model_desc_t.path_utf8"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_desc_t, load_mode),
        16,
        "am_model_desc_t.load_mode"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_desc_t, profile_id),
        24,
        "am_model_desc_t.profile_id"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_desc_t, backend),
        32,
        "am_model_desc_t.backend"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_desc_t, intra_threads),
        40,
        "am_model_desc_t.intra_threads"
    );
}
#[test]
fn am_model_memory_desc_t_matches_c() {
    assert_eq!(core::mem::size_of::<am_model_memory_desc_t>(), 48);
    assert_eq!(core::mem::align_of::<am_model_memory_desc_t>(), 8);
    assert_eq!(
        core::mem::offset_of!(am_model_memory_desc_t, struct_size),
        0,
        "am_model_memory_desc_t.struct_size"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_memory_desc_t, bytes),
        8,
        "am_model_memory_desc_t.bytes"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_memory_desc_t, size),
        16,
        "am_model_memory_desc_t.size"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_memory_desc_t, load_mode),
        24,
        "am_model_memory_desc_t.load_mode"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_memory_desc_t, profile_id),
        32,
        "am_model_memory_desc_t.profile_id"
    );
    assert_eq!(
        core::mem::offset_of!(am_model_memory_desc_t, backend),
        40,
        "am_model_memory_desc_t.backend"
    );
}
