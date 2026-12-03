//! 缺组件（编码器/封装器）的调用方可读详情：合同定稿文案，经 amc_get_last_error 送达。
use super::*;
use am_camera_core::media::mux::{MuxError, MuxFormat};

/// 缺编码器的调用方可读详情（合同定稿文案）。
pub(crate) fn missing_encoder_detail() -> am_sdk_support::diagnostics::Detail {
    am_sdk_support::diagnostics::Detail {
        message: c"FFmpeg encoder is not available in the loaded runtime: libx264. Deploy the encode runtime through runtime_dirs_utf8.",
        source: c"avcodec",
        fault_class: AM_FAULT_RESOURCE as u32,
    }
}

/// 缺封装器的调用方可读详情（格式名随存档/推流入口不同）。
pub(crate) fn missing_muxer_detail(format: MuxFormat) -> am_sdk_support::diagnostics::Detail {
    let message = match format {
        MuxFormat::Mp4 => c"FFmpeg muxer is not available in the loaded runtime: mp4. Deploy the encode runtime through runtime_dirs_utf8.",
        MuxFormat::Flv => c"FFmpeg muxer is not available in the loaded runtime: flv. Deploy the encode runtime through runtime_dirs_utf8.",
    };
    am_sdk_support::diagnostics::Detail {
        message,
        source: c"avformat",
        fault_class: AM_FAULT_RESOURCE as u32,
    }
}

/// 缺组件错误把合同文案挂进错误作用域（无作用域时直写域账）；其它错误不记。
pub(crate) fn record_missing_component_detail(
    key: usize,
    error: &MuxError,
    detail: am_sdk_support::diagnostics::Detail,
) {
    if matches!(
        error,
        MuxError::Library(_) | MuxError::Encode(EncodeError::Library(_))
    ) {
        am_sdk_support::diagnostics::record(domain(), key, AM_ERR_SDK_NOT_SUPPORTED, detail);
    }
}

/// 编码器创建入口的缺组件记录：与推流/存档共用上面的同一条判定与记录路径。
pub(crate) fn record_missing_encoder_detail(key: usize, error: &EncodeError) {
    let wrapped = MuxError::Encode(*error);
    record_missing_component_detail(key, &wrapped, missing_encoder_detail());
}

#[cfg(test)]
mod detail_tests {
    use super::*;

    #[test]
    fn missing_component_details_carry_contract_text() {
        let encoder = missing_encoder_detail();
        assert_eq!(encoder.source.to_str().unwrap(), "avcodec");
        assert_eq!(encoder.fault_class, AM_FAULT_RESOURCE as u32);
        assert_eq!(
            encoder.message.to_str().unwrap(),
            "FFmpeg encoder is not available in the loaded runtime: libx264. Deploy the encode runtime through runtime_dirs_utf8."
        );
        for (detail, name) in [
            (missing_muxer_detail(MuxFormat::Flv), "flv"),
            (missing_muxer_detail(MuxFormat::Mp4), "mp4"),
        ] {
            assert_eq!(detail.source.to_str().unwrap(), "avformat");
            assert_eq!(detail.fault_class, AM_FAULT_RESOURCE as u32);
            assert_eq!(
                detail.message.to_str().unwrap(),
                format!("FFmpeg muxer is not available in the loaded runtime: {name}. Deploy the encode runtime through runtime_dirs_utf8.")
            );
        }
    }
}
