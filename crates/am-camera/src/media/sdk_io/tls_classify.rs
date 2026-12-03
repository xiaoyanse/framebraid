//! reqwest 错误 → IoError 归类（Issue #14 线 A）：rustls 证书失败细分为
//! Tls(TlsReason)，其余仍归 Timeout/Network。文案由 TlsReason::message 提供。
use super::{IoError, TlsReason};
use std::error::Error;

pub(crate) fn classify(error: &reqwest::Error) -> IoError {
    if error.is_timeout() {
        return IoError::Timeout;
    }
    classify_source(Error::source(error))
}

/// 沿 `source()` 链判别；`std::io::Error` 层必须经 `get_ref()` 穿透——
/// `io::Error::new(kind, inner)` 的 `source()` 委托给 inner 的 source 而非
/// inner 本身，纯 source 链会断在 kind=Other 的 io 层（Issue #14 取证实测）。
fn classify_source(mut source: Option<&(dyn Error + 'static)>) -> IoError {
    while let Some(err) = source {
        if let Some(rustls_error) = err.downcast_ref::<rustls::Error>() {
            return IoError::Tls(tls_reason(rustls_error));
        }
        if let Some(io) = err.downcast_ref::<std::io::Error>() {
            if let Some(inner) = io.get_ref() {
                source = Some(inner as &(dyn Error + 'static));
                continue;
            }
        }
        source = err.source();
    }
    IoError::Network
}

fn tls_reason(error: &rustls::Error) -> TlsReason {
    match error {
        rustls::Error::InvalidCertificate(certificate) => match certificate {
            rustls::CertificateError::UnknownIssuer => TlsReason::UntrustedIssuer,
            rustls::CertificateError::NotValidForName
            | rustls::CertificateError::NotValidForNameContext { .. } => {
                TlsReason::HostnameMismatch
            }
            rustls::CertificateError::Expired
            | rustls::CertificateError::ExpiredContext { .. }
            | rustls::CertificateError::NotValidYet
            | rustls::CertificateError::NotValidYetContext { .. } => TlsReason::CertExpiredOrNotYet,
            _ => TlsReason::CertOther,
        },
        _ => TlsReason::Handshake,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::pki_types::{ServerName, UnixTime};
    use std::fmt;

    #[derive(Debug)]
    struct Layered(std::io::Error);
    impl fmt::Display for Layered {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "layered")
        }
    }
    impl Error for Layered {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(&self.0)
        }
    }

    fn tls(source: rustls::Error) -> std::io::Error {
        std::io::Error::other(source)
    }

    #[test]
    fn untrusted_issuer_and_hostname_mismatch_map_distinctly() {
        assert_eq!(
            classify_source(Some(&tls(rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer
            )))),
            IoError::Tls(TlsReason::UntrustedIssuer)
        );
        assert_eq!(
            classify_source(Some(&tls(rustls::Error::InvalidCertificate(
                rustls::CertificateError::NotValidForName
            )))),
            IoError::Tls(TlsReason::HostnameMismatch)
        );
        assert_eq!(
            classify_source(Some(&tls(rustls::Error::InvalidCertificate(
                rustls::CertificateError::NotValidForNameContext {
                    expected: ServerName::try_from("localhost".to_owned()).unwrap(),
                    presented: Vec::new(),
                }
            )))),
            IoError::Tls(TlsReason::HostnameMismatch)
        );
    }

    #[test]
    fn expired_and_not_yet_valid_share_one_reason() {
        let expired = rustls::Error::InvalidCertificate(rustls::CertificateError::ExpiredContext {
            time: UnixTime::since_unix_epoch(std::time::Duration::from_secs(1000)),
            not_after: UnixTime::since_unix_epoch(std::time::Duration::from_secs(999)),
        });
        assert_eq!(
            classify_source(Some(&tls(expired))),
            IoError::Tls(TlsReason::CertExpiredOrNotYet)
        );
        let early =
            rustls::Error::InvalidCertificate(rustls::CertificateError::NotValidYetContext {
                time: UnixTime::since_unix_epoch(std::time::Duration::from_secs(1000)),
                not_before: UnixTime::since_unix_epoch(std::time::Duration::from_secs(1001)),
            });
        assert_eq!(
            classify_source(Some(&tls(early))),
            IoError::Tls(TlsReason::CertExpiredOrNotYet)
        );
    }

    #[test]
    fn other_certificate_faults_reject_without_detail() {
        assert_eq!(
            classify_source(Some(&tls(rustls::Error::InvalidCertificate(
                rustls::CertificateError::InvalidPurpose
            )))),
            IoError::Tls(TlsReason::CertOther)
        );
    }

    #[test]
    fn non_certificate_rustls_faults_are_handshake() {
        assert_eq!(
            classify_source(Some(&tls(rustls::Error::General("bad record".into())))),
            IoError::Tls(TlsReason::Handshake)
        );
    }

    #[test]
    fn io_layer_requires_get_ref_to_reach_rustls() {
        // rustls 错误藏在 io::Error::new 的 inner 里：经 get_ref 穿透必须命中。
        let chain = Layered(tls(rustls::Error::InvalidCertificate(
            rustls::CertificateError::UnknownIssuer,
        )));
        assert_eq!(
            classify_source(Some(&chain)),
            IoError::Tls(TlsReason::UntrustedIssuer)
        );
        // 无 inner 的纯 io 层（source 链为空）归 Network。
        assert_eq!(
            classify_source(Some(&std::io::Error::other("refused"))),
            IoError::Network
        );
    }

    #[test]
    fn empty_chain_is_network() {
        assert_eq!(classify_source(None), IoError::Network);
    }

    #[test]
    fn messages_are_fixed_and_sanitized() {
        assert_eq!(
            TlsReason::UntrustedIssuer.message(),
            "tls: certificate issuer not trusted"
        );
        assert_eq!(
            TlsReason::HostnameMismatch.message(),
            "tls: certificate hostname mismatch"
        );
        assert_eq!(
            TlsReason::CertExpiredOrNotYet.message(),
            "tls: certificate expired or not yet valid"
        );
        assert_eq!(TlsReason::CertOther.message(), "tls: certificate rejected");
        assert_eq!(TlsReason::Handshake.message(), "tls: handshake failed");
    }

    #[test]
    fn io_error_stays_copy() {
        fn assert_copy<T: Copy>() {}
        assert_copy::<IoError>();
        assert_copy::<TlsReason>();
    }
}
