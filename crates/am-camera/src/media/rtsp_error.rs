//! RTSP/文件源打开与读取的结构化错误：下游消费类别，Display 与既有失败文案逐字一致。

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

/// 失败类别：401/403 与通用 Auth 分立；Cancelled 为 stop 置位的中止。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenCategory {
    Invalid,
    Unsupported,
    Timeout,
    Network,
    Cancelled,
    AuthRejected,
    AuthForbidden,
    Auth,
    Resource,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenError {
    category: OpenCategory,
    message: String,
}

impl OpenError {
    pub(crate) fn new(category: OpenCategory, message: impl Into<String>) -> Self {
        Self {
            category,
            message: message.into(),
        }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new(OpenCategory::Invalid, message)
    }

    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Self::new(OpenCategory::Unsupported, message)
    }

    pub(crate) fn network(message: impl Into<String>) -> Self {
        Self::new(OpenCategory::Network, message)
    }

    pub(crate) fn resource(message: impl Into<String>) -> Self {
        Self::new(OpenCategory::Resource, message)
    }

    pub(crate) fn other(message: impl Into<String>) -> Self {
        Self::new(OpenCategory::Other, message)
    }

    /// io 错误按 ErrorKind 归类（超时/其余网络），文案 "{prefix}: {error}"。
    pub(crate) fn from_io(prefix: &str, error: &std::io::Error) -> Self {
        let category = match error.kind() {
            std::io::ErrorKind::TimedOut => OpenCategory::Timeout,
            _ => OpenCategory::Network,
        };
        Self::new(category, format!("{prefix}: {error}"))
    }

    /// 长文案竖排的解法：文案 = 前缀 + Display 值，调用点保持单行。
    pub(crate) fn unsupported_value(prefix: &str, value: impl std::fmt::Display) -> Self {
        Self::new(OpenCategory::Unsupported, format!("{prefix}{value}"))
    }

    pub(crate) fn resource_value(prefix: &str, value: impl std::fmt::Display) -> Self {
        Self::new(OpenCategory::Resource, format!("{prefix}{value}"))
    }

    pub fn category(&self) -> OpenCategory {
        self.category
    }

    pub fn is_auth(&self) -> bool {
        matches!(
            self.category,
            OpenCategory::AuthRejected | OpenCategory::AuthForbidden | OpenCategory::Auth
        )
    }

    /// 会话侧认证终态判据：仅 401 等价类；403 与其余认证类别不终态，由调用方走退避。
    pub(crate) fn is_auth_terminal(&self) -> bool {
        self.category == OpenCategory::AuthRejected
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for OpenError {}

// FFERRTAG('E','X','I','T')：interrupt 回调中止（stop 或 deadline）后的原生返回码。
const RC_AVERROR_EXIT: i32 = -0x5449_5845;

/// 原生返回码优先分类，未知码回退文本匹配（过渡期兜底，与 classify_open_failure 同表）。
pub(crate) fn open_error_from_rc(rc: i32, message: String, stop: *const AtomicBool) -> OpenError {
    let cancelled = !stop.is_null()
        // SAFETY：与 interrupt_cb 同一有效性契约（stop 生命周期覆盖本次同步调用）。
        && unsafe { (*stop).load(Ordering::Relaxed) };
    let category = match rc {
        -825242872 => OpenCategory::AuthRejected,
        -858797304 => OpenCategory::AuthForbidden,
        -110 | -10060 => OpenCategory::Timeout,
        RC_AVERROR_EXIT if cancelled => OpenCategory::Cancelled,
        RC_AVERROR_EXIT => OpenCategory::Timeout,
        _ => fallback_category(&message),
    };
    OpenError::new(category, message)
}

pub(super) fn fallback_category(message: &str) -> OpenCategory {
    // Match complete status fields, never URL fragments or bare channel numbers.
    let detail = message
        .rsplit_once(": ")
        .map_or(message, |(_, tail)| tail)
        .trim();
    let status = [
        "Server returned ",
        "RTSP/1.0 ",
        "RTSP/2.0 ",
        "HTTP/1.1 ",
        "HTTP/1.0 ",
    ]
    .iter()
    .find_map(|prefix| detail.strip_prefix(prefix))
    .unwrap_or(detail);
    if status.eq_ignore_ascii_case("401 Unauthorized")
        || status.eq_ignore_ascii_case("401 (Unauthorized)")
        || status.eq_ignore_ascii_case("401 Unauthorized (authorization failed)")
        || status.eq_ignore_ascii_case("Unauthorized")
    {
        return OpenCategory::AuthRejected;
    }
    if status.eq_ignore_ascii_case("403 Forbidden")
        || status.eq_ignore_ascii_case("403 (Forbidden)")
        || status.eq_ignore_ascii_case("403 Forbidden (access denied)")
        || status.eq_ignore_ascii_case("Forbidden")
    {
        return OpenCategory::AuthForbidden;
    }
    const TIMEOUT_MARKERS: [&str; 6] = [
        "timed out",
        "timeout",
        "超时",
        "Immediate exit",
        "period of time",
        "10060",
    ];
    const UNREACHABLE_MARKERS: [&str; 6] = [
        "refused",
        "拒绝",
        "unreachable",
        "No route",
        "主机解析失败",
        "预连接失败",
    ];
    if TIMEOUT_MARKERS.iter().any(|m| message.contains(m)) {
        return OpenCategory::Timeout;
    }
    if UNREACHABLE_MARKERS.iter().any(|m| message.contains(m)) {
        return OpenCategory::Network;
    }
    OpenCategory::Other
}

#[cfg(test)]
mod auth_terminal_tests {
    use super::{open_error_from_rc, OpenCategory};

    #[test]
    fn native_status_wins_and_channel_paths_never_stop_retries() {
        for (rc, expected) in [
            (-110, OpenCategory::Timeout),
            (-858797304, OpenCategory::AuthForbidden),
            (-10060, OpenCategory::Timeout),
        ] {
            let error = open_error_from_rc(
                rc,
                "Server returned 401 Unauthorized".into(),
                std::ptr::null(),
            );
            assert_eq!(error.category(), expected);
            assert!(!error.is_auth_terminal());
        }
        for text in [
            "/Streaming/Channels/401",
            "/unauthorized/stream",
            "not unauthorized",
            "4030",
            "x401 Unauthorized",
            "401 Unauthorized/stream",
        ] {
            let error = open_error_from_rc(-1, text.into(), std::ptr::null());
            assert!(!error.is_auth(), "{text}");
            assert!(!error.is_auth_terminal());
        }
        for text in [
            "RTSP/1.0 401 Unauthorized",
            "401 Unauthorized",
            "打开输入失败: Unauthorized",
            "Server returned 401 Unauthorized",
        ] {
            assert!(
                open_error_from_rc(-1, text.into(), std::ptr::null()).is_auth_terminal(),
                "{text}"
            );
        }
    }

    #[test]
    fn legacy_ffmpeg_status_includes_parenthetical_detail() {
        for (message, category) in [
            (
                "method OPTIONS failed: 401 (Unauthorized)",
                OpenCategory::AuthRejected,
            ),
            (
                "method DESCRIBE failed: 403 (Forbidden)",
                OpenCategory::AuthForbidden,
            ),
            (
                "打开输入失败: Server returned 401 Unauthorized (authorization failed)",
                OpenCategory::AuthRejected,
            ),
            (
                "Server returned 403 Forbidden (access denied)",
                OpenCategory::AuthForbidden,
            ),
            (
                "not 401 Unauthorized (authorization failed)",
                OpenCategory::Other,
            ),
            (
                "/stream/401 Unauthorized (authorization failed)",
                OpenCategory::Other,
            ),
        ] {
            let err = open_error_from_rc(-1, message.into(), std::ptr::null());
            assert_eq!(err.category(), category);
            assert_eq!(
                err.is_auth_terminal(),
                category == OpenCategory::AuthRejected
            );
        }
    }

    #[test]
    fn only_the_401_equivalence_class_is_terminal() {
        let rc_401 = open_error_from_rc(
            -825242872,
            "打开输入失败: Server returned 401 Unauthorized".to_string(),
            std::ptr::null(),
        );
        assert!(rc_401.is_auth_terminal());
        let text_401 = open_error_from_rc(
            -1,
            "打开输入失败: Server returned 401 Unauthorized".to_string(),
            std::ptr::null(),
        );
        assert!(text_401.is_auth_terminal());
        let rc_403 = open_error_from_rc(
            -858797304,
            "打开输入失败: method DESCRIBE failed: 403 Forbidden".to_string(),
            std::ptr::null(),
        );
        assert!(!rc_403.is_auth_terminal());
        let text_403 = open_error_from_rc(
            -1,
            "打开输入失败: method DESCRIBE failed: 403 Forbidden".to_string(),
            std::ptr::null(),
        );
        assert!(!text_403.is_auth_terminal());
        let refused = open_error_from_rc(
            -1,
            "打开输入失败: Connection refused".to_string(),
            std::ptr::null(),
        );
        assert!(!refused.is_auth_terminal());
    }
}
