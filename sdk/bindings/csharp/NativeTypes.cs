// 从公开 ctypes ABI 选取生成；运行 scripts/sdk/generate-csharp-types.py 更新。
using System;
using System.Runtime.InteropServices;
namespace AmrtSdk {
    [StructLayout(LayoutKind.Sequential)]
    public struct am_capture_continuous_desc_t {
        public uint @struct_size;
        public uint @target_interval_ms;
        public uint @max_inflight;
        public uint @request_timeout_ms;
        public uint @output_kind;
        public uint @mode;
        public uint @queue_max_items;
        public ulong @queue_max_bytes;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_capture_stats_t {
        public uint @struct_size;
        public double @actual_fps;
        public long @last_received_at_ms;
        public uint @consecutive_failures;
        public long @newest_age_ms;
        public ulong @skipped_beats;
        public ulong @shared_consumers;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_batch_item_t {
        public uint @struct_size;
        public IntPtr @image;
        public uint @tensor_count;
        public IntPtr @tensors;
        public ulong @slot_key;
        public IntPtr @raw_preprocess;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_batch_options_t {
        public uint @struct_size;
        public uint @batch_mode;
        public uint @wait_deadline_ms;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_batch_receipt_t {
        public uint @struct_size;
        public uint @accepted_count;
        public IntPtr @request_ids;
        public IntPtr @rejects;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_limits_t {
        public uint @struct_size;
        public uint @max_sources;
        public uint @max_subscribers_per_source;
        public uint @max_decoders;
        public uint @max_capture_continuous;
        public ulong @frame_budget_bytes;
        public uint @external_hold_max_frames;
        public ulong @external_hold_max_bytes;
        public uint @max_models;
        public uint @infer_parallelism;
        public uint @realtime_max_inflight;
        public ulong @result_budget_bytes;
        public uint @result_max_items;
        public uint @control_max_items;
        public ulong @preprocess_budget_bytes;
        public uint @shared_pool_max_slots;
        public uint @shared_pool_max_frame_bytes;
        public ulong @shared_pool_max_total_bytes;
        public uint @shared_pool_max_consumers;
        public uint @shared_pool_max_outstanding_borrows;
        public uint @shared_pool_max_pools;
        public ulong @shared_pool_metadata_bytes;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 8)]
        public uint[] @reserved;
        public ulong @device_resident_budget_bytes;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_stats_t {
        public uint @struct_size;
        public IntPtr @scope_utf8;
        public ulong @queue_items;
        public ulong @queue_bytes;
        public ulong @external_held_items;
        public ulong @external_held_bytes;
        public ulong @accepted;
        public ulong @rejected_backpressure;
        public ulong @replaced;
        public ulong @expired;
        public ulong @dropped;
        public ulong @frames_decoded;
        public ulong @frames_dropped;
        public long @newest_frame_age_ms;
        public ulong @reconnect_count;
        public ulong @resync_count;
        public ulong @infer_executed;
        public ulong @infer_failed;
        public long @infer_queue_wait_avg_ms;
        public long @infer_exec_avg_ms;
        public double @actual_capture_fps;
        public ulong @native_rss_estimate_bytes;
        public uint @threads_active;
        public uint @threads_peak;
        public ulong @shared_mapped_bytes;
        public ulong @shared_metadata_bytes;
        public uint @shared_pool_count;
        public uint @shared_outstanding_borrows;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 6)]
        public uint[] @reserved;
        public ulong @gpu_inputs;
        public ulong @gpu_copies_per_frame;
        public ulong @device_resident_bytes;
        public ulong @device_resident_peak_bytes;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_version_info_t {
        public uint @struct_size;
        public uint @abi_major;
        public uint @abi_minor;
        public IntPtr @package_version_utf8;
        public IntPtr @build_target_utf8;
        public IntPtr @runtime_notes_utf8;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct amc_init_params_t {
        public uint @struct_size;
        public uint @abi_version;
        public IntPtr @runtime_dirs_utf8;
        public uint @runtime_dir_count;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @reserved;
        public ulong @feature_flags;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct amv_init_params_t {
        public uint @struct_size;
        public uint @abi_version;
        public IntPtr @runtime_dirs_utf8;
        public uint @runtime_dir_count;
        public uint @infer_threads;
        public ulong @domain_infer_slots;
        public uint @total_thread_budget;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 3)]
        public uint[] @reserved;
        public ulong @feature_flags;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_model_desc_t {
        public uint @struct_size;
        public IntPtr @path_utf8;
        public uint @load_mode;
        public IntPtr @profile_id;
        public IntPtr @backend;
        public uint @intra_threads;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_backend_policy_t {
        public uint @struct_size;
        public uint @requested;
        public uint @strict;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_image_input_t {
        public uint @struct_size;
        public uint @kind;
        public IntPtr @encoded;
        public ulong @encoded_size;
        public IntPtr @view;
        public IntPtr @assoc;
        public uint @flags;
        public IntPtr @gpu;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_infer_params_t {
        public uint @struct_size;
        public float @confidence_threshold;
        public float @nms_iou_threshold;
        public uint @max_det;
        public uint @sync_deadline_ms;
        public ulong @slot_key;
        public IntPtr @raw_preprocess;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 2)]
        public uint[] @reserved;
        public uint @device_resident_outputs;
        public am_device_filter_t @device_filter;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_device_filter_t {
        public uint @enabled;
        public int @class_id;
        public float @min_confidence;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_raw_preprocess_t {
        public uint @struct_size;
        public uint @resize;
        public uint @target_w;
        public uint @target_h;
        public float @fill_value;
        public uint @color_order;
        public uint @normalize;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 3)]
        public float[] @mean;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 3)]
        public float[] @std;
        public uint @layout;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_tensor_out_t {
        public IntPtr @name;
        public uint @dtype;
        public IntPtr @shape;
        public uint @shape_len;
        public IntPtr @data;
        public ulong @data_size;
        public uint @is_contiguous;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct amv_result_t {
        public uint @struct_size;
        public ulong @request_id;
        public int @task;
        public IntPtr @frame;
        public am_model_identity_t @model;
        public am_backend_actual_t @execution;
        public IntPtr @transform;
        public am_pose_result_t @pose;
        public am_detect_result_t @detect;
        public am_classify_result_t @classify;
        public am_segment_result_t @segment;
        public am_obb_result_t @obb;
        public uint @raw_output_count;
        public IntPtr @raw_outputs;
        public long @infer_start_ms;
        public long @infer_end_ms;
        public IntPtr @vocab_hits;
        public IntPtr @cascade;
        public uint @device_resident;
        public ulong @device_outputs_token;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_model_identity_t {
        public ulong @model_uid;
        public uint @model_version;
        public IntPtr @profile_id;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_backend_actual_t {
        public uint @actual;
        public IntPtr @device_utf8;
        public int @subgraph_cpu_nodes;
        public IntPtr @fallback_reason_utf8;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_pose_result_t {
        public uint @count;
        public IntPtr @detections;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_detect_result_t {
        public uint @count;
        public IntPtr @boxes;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_classify_result_t {
        public uint @count;
        public IntPtr @entries;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_segment_result_t {
        public uint @count;
        public IntPtr @instances;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_obb_result_t {
        public uint @count;
        public IntPtr @instances;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_pose_detection_t {
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public float[] @bounds;
        public float @confidence;
        public uint @kpt_count;
        public IntPtr @keypoints;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_keypoint_t {
        public float @x;
        public float @y;
        public float @confidence;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_detect_box_t {
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public float[] @bounds;
        public float @confidence;
        public int @class_id;
        public IntPtr @class_name_utf8;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_classify_entry_t {
        public int @class_id;
        public IntPtr @class_name_utf8;
        public float @logit;
        public float @probability;
        public uint @has_probability;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_segment_instance_t {
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public float[] @bounds;
        public float @confidence;
        public int @class_id;
        public uint @mask_width;
        public uint @mask_height;
        public uint @mask_stride_bytes;
        public IntPtr @mask_bits;
        public am_roi_map_t @roi_map;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_roi_map_t {
        public float @scale_x;
        public float @scale_y;
        public float @offset_x;
        public float @offset_y;
        public uint @valid;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_obb_instance_t {
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 8)]
        public float[] @vertices_xy;
        public float @center_x;
        public float @center_y;
        public float @width;
        public float @height;
        public float @angle;
        public float @confidence;
        public int @class_id;
        public uint @angle_normalized;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_request_snapshot_t {
        public uint @struct_size;
        public uint @state;
        public uint @terminal;
        public IntPtr @error;
        public long @created_at_ms;
        public long @finished_at_ms;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_error_info_t {
        public uint @struct_size;
        public int @code;
        public IntPtr @message_utf8;
        public IntPtr @source_utf8;
        public uint @retryable;
        public uint @fault_class;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_frame_view_t {
        public uint @struct_size;
        public uint @width;
        public uint @height;
        public uint @format;
        public uint @plane_count;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public IntPtr[] @planes;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @strides;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public ulong[] @plane_size_bytes;
        public uint @color_matrix;
        public uint @color_range;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_frame_meta_t {
        public uint @struct_size;
        public ulong @source_id;
        public ulong @frame_id;
        public ulong @seq;
        public uint @source_generation;
        public uint @config_generation;
        public long @pts;
        public uint @time_base_num;
        public uint @time_base_den;
        public long @received_at_ms;
        public long @captured_at_ms;
        public uint @clock_mask;
        public uint @clock_quality;
        public am_spatial_transform_t @transform;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_spatial_transform_t {
        public float @scale_x;
        public float @scale_y;
        public int @offset_x;
        public int @offset_y;
        public uint @rotation;
        public uint @valid;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_pixel_view_t {
        public uint @struct_size;
        public uint @magic;
        public IntPtr @owner_handle;
        public IntPtr @retain_owner;
        public IntPtr @release_owner;
        public IntPtr @view;
        public IntPtr @assoc;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_frame_assoc_t {
        public uint @struct_size;
        public ulong @source_id;
        public ulong @frame_id;
        public uint @source_generation;
        public uint @config_generation;
        public long @pts;
        public uint @time_base_num;
        public uint @time_base_den;
        public long @captured_at_ms;
        public long @received_at_ms;
        public uint @clock_mask;
        public uint @clock_quality;
        public uint @valid;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_source_desc_t {
        public uint @struct_size;
        public uint @kind;
        public IntPtr @url_utf8;
        public IntPtr @stream_kind_utf8;
        public IntPtr @creds;
        public IntPtr @provider;
        public uint @reuse;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @reserved;
        public ulong @auth_guard;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_credential_data_t {
        public uint @struct_size;
        public IntPtr @username_utf8;
        public IntPtr @password_utf8;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_capture_request_t {
        public uint @struct_size;
        public uint @output_kind;
        public uint @deadline_ms;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_captured_image_t {
        public uint @struct_size;
        public ulong @request_id;
        public uint @output_kind;
        public IntPtr @encoded;
        public ulong @encoded_size;
        public IntPtr @view;
        public IntPtr @meta;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_frame_sub_desc_t {
        public uint @struct_size;
        public uint @pixel_format;
        public uint @sampling_max_fps;
        public uint @preset_count;
        public IntPtr @presets;
        public uint @mode;
        public uint @queue_max_items;
        public ulong @queue_max_bytes;
        public uint @frame_kind;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_shared_pool_config_t {
        public uint @struct_size;
        public uint @slot_count;
        public uint @max_frame_bytes;
        public ulong @total_bytes;
        public uint @max_consumers;
        public uint @max_outstanding_borrows;
        public uint @drop_policy;
        public uint @publish_wait_ms;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_shared_pool_attach_desc_t {
        public uint @struct_size;
        public uint @protocol_version;
        public ulong @pool_id;
        public ulong @owner_pid;
        public ulong @owner_started_at_100ns;
        public uint @pool_generation;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 32)]
        public byte[] @identity_tag;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_shared_frame_view_t {
        public uint @struct_size;
        public am_shared_frame_desc_t @desc;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public IntPtr[] @plane_data;
        public ulong @borrow_id;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_shared_frame_desc_t {
        public uint @protocol_version;
        public uint @pixel_format;
        public uint @width;
        public uint @height;
        public uint @plane_count;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @stride_bytes;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @offset_bytes;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @plane_valid_bytes;
        public uint @color_matrix;
        public uint @color_range;
        public ulong @publication_id;
        public ulong @frame_id;
        public ulong @source_id;
        public uint @source_generation;
        public uint @config_generation;
        public uint @assoc_valid;
        public uint @pool_generation;
        public uint @time_flags;
        public long @pts;
        public uint @time_base_num;
        public uint @time_base_den;
        public long @captured_at_ms;
        public long @received_at_ms;
        public uint @clock_quality;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 4)]
        public uint[] @reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_backend_candidate_t {
        public uint @backend;
        public uint @device_id;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_backend_selection_t {
        public uint @struct_size;
        public uint @candidate_count;
        public IntPtr @candidates;
        public uint @allow_fallback;
        public uint @budget_ms;
        public IntPtr @device;
        public IntPtr @options;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_pool_desc_t {
        public uint @struct_size;
        public IntPtr @model;
        public IntPtr @model_memory;
        public uint @shards;
        public uint @lanes;
        public IntPtr @batching;
        public uint @reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_batching_options_t {
        public uint @struct_size;
        public uint @abi_minor;
        public uint @max_batch_items;
        public uint @max_wait_ms;
        public uint @flags;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct am_model_memory_desc_t {
        public uint @struct_size;
        public IntPtr @bytes;
        public ulong @size;
        public uint @load_mode;
        public IntPtr @profile_id;
        public IntPtr @backend;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct amv_capability_t {
        public uint @struct_size;
        public uint @abi_minor;
        public uint @feature_bits;
        public uint @dtype_bits;
        public uint @max_batch_items;
        public uint @max_models;
        public uint @infer_parallelism;
        public ulong @result_retention_default_ms;
        public uint @shared_pool_state;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct amc_capability_t {
        public uint @struct_size;
        public uint @abi_minor;
        public uint @feature_bits;
        public uint @pixel_formats;
        public uint @max_sources;
        public uint @max_decoders;
        public uint @max_subscribers_per_source;
        public ulong @frame_budget_bytes;
        public uint @shared_pool_state;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct amv_load_options_t {
        public uint @struct_size;
        public uint @cpu_idle_stop;
        public uint @reserved;
    }

    public enum am_probe_status_e : int {
        AM_PROBE_OK = 0,
        AM_PROBE_TIMEOUT = 1,
        AM_PROBE_AUTH_FAILED = 2,
        AM_PROBE_UNREACHABLE = 3,
        AM_PROBE_UNSUPPORTED = 4,
        AM_PROBE_PENDING = 5,
    }

    public static class AbiConstants {
        public const uint AbiVersion = 131075U;
        public const uint PixelViewMagic = 1095585880U;
        public const uint SubscriptionPull = 1U;
    }
    public static class VisionCapabilities {
        public const uint OrderedSelection = 512U;
        public const uint GpuCascade = 2048U;
    }
}
