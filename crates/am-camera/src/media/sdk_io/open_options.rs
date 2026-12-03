//! avformat_open_input 打开选项单源：按源类型给出探测期选项清单。

use std::ffi::CStr;

/// nobuffer 会让探测流信息时读掉的包不再回放：FILE 源要完整时间轴所以不带它，
/// RTSP 低延迟照旧；两份清单除 fflags 外逐项逐序相同。
pub fn open_options(file: bool) -> &'static [(&'static CStr, &'static CStr)] {
    if file {
        &FILE_OPTIONS
    } else {
        &RTSP_OPTIONS
    }
}

const RTSP_OPTIONS: [(&CStr, &CStr); 6] = [
    (c"rtsp_transport", c"tcp"),
    (c"fflags", c"nobuffer"),
    (c"probesize", c"32768"),
    (c"analyzeduration", c"500000"),
    (c"max_delay", c"0"),
    (c"reorder_queue_size", c"0"),
];

const FILE_OPTIONS: [(&CStr, &CStr); 5] = [
    (c"rtsp_transport", c"tcp"),
    (c"probesize", c"32768"),
    (c"analyzeduration", c"500000"),
    (c"max_delay", c"0"),
    (c"reorder_queue_size", c"0"),
];

#[cfg(test)]
mod open_options_tests {
    use super::*;

    #[test]
    fn rtsp_list_matches_previous_inline_order() {
        let expected = [
            (c"rtsp_transport", c"tcp"),
            (c"fflags", c"nobuffer"),
            (c"probesize", c"32768"),
            (c"analyzeduration", c"500000"),
            (c"max_delay", c"0"),
            (c"reorder_queue_size", c"0"),
        ];
        assert_eq!(open_options(false), expected.as_slice());
    }

    #[test]
    fn file_list_is_rtsp_without_fflags() {
        let expected = [
            (c"rtsp_transport", c"tcp"),
            (c"probesize", c"32768"),
            (c"analyzeduration", c"500000"),
            (c"max_delay", c"0"),
            (c"reorder_queue_size", c"0"),
        ];
        let file = open_options(true);
        assert_eq!(file, expected.as_slice());
        assert!(file
            .iter()
            .all(|(key, _)| key.to_bytes() != c"fflags".to_bytes()));
    }

    #[test]
    fn lists_differ_only_by_fflags() {
        let without_fflags: Vec<_> = open_options(false)
            .iter()
            .copied()
            .filter(|(key, _)| key.to_bytes() != c"fflags".to_bytes())
            .collect();
        assert_eq!(without_fflags.as_slice(), open_options(true));
    }
}
