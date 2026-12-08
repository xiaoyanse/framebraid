//! 假相机摘要认证（整文件 test-only，声明处 test/testkit 特性门控）：
//! RFC 7616 MD5 校验与 RFC 2069 回退；仅在本模块栈内解析 Authorization，
//! 不落任何认证材料。

pub const DEFAULT_USERNAME: &str = "sdk";
pub const DEFAULT_PASSWORD: &str = "loopback-pass";
pub const DEFAULT_REALM: &str = "am-test";
pub const NONCE_PRIMARY: &str = "amfake-nonce-a-4f3b";
pub const NONCE_STALE: &str = "amfake-nonce-b-91cd";

#[derive(Clone, Debug)]
pub struct AuthConfig {
    pub username: String,
    pub password: String,
    pub realm: String,
    pub nonces: Vec<String>,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            username: DEFAULT_USERNAME.into(),
            password: DEFAULT_PASSWORD.into(),
            realm: DEFAULT_REALM.into(),
            nonces: vec![NONCE_PRIMARY.into(), NONCE_STALE.into()],
        }
    }
}

pub fn digest_challenge(nonce: &str, stale: bool) -> String {
    let stale_part = if stale { ", stale=true" } else { "" };
    format!(
        "Digest realm=\"{DEFAULT_REALM}\", nonce=\"{nonce}\", qop=\"auth\", algorithm=MD5{stale_part}"
    )
}

pub fn ntlm_challenge() -> String {
    "NTLM TlRMTVNTUAACAAAAHAAcADAAAAAoAwACASBJAAkBCgAAAAA=".to_string()
}

pub fn md5_hex(input: &str) -> String {
    format!("{:x}", md5::compute(input.as_bytes()))
}

/// 校验 Authorization: Digest 响应（RFC 7616 MD5 / RFC 2069 回退）。
pub fn verify_digest(header_value: &str, method: &str, cfg: &AuthConfig) -> bool {
    let trimmed = header_value.trim();
    let Some(rest) = trimmed
        .strip_prefix("Digest ")
        .or_else(|| trimmed.strip_prefix("digest "))
    else {
        return false;
    };
    let mut username = None;
    let mut realm = None;
    let mut nonce = None;
    let mut uri = None;
    let mut response = None;
    let mut qop = None;
    let mut nc = None;
    let mut cnonce = None;
    for part in rest.split(',') {
        let Some((key, raw)) = part.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let raw = raw.trim();
        let value = raw
            .strip_prefix('"')
            .and_then(|stripped| stripped.strip_suffix('"'))
            .unwrap_or(raw)
            .to_owned();
        match key.as_str() {
            "username" => username = Some(value),
            "realm" => realm = Some(value),
            "nonce" => nonce = Some(value),
            "uri" => uri = Some(value),
            "response" => response = Some(value),
            "qop" => qop = Some(value),
            "nc" => nc = Some(value),
            "cnonce" => cnonce = Some(value),
            _ => {}
        }
    }
    let (Some(username), Some(realm), Some(nonce), Some(uri), Some(response)) =
        (username, realm, nonce, uri, response)
    else {
        return false;
    };
    if username != cfg.username
        || realm != cfg.realm
        || !cfg.nonces.iter().any(|issued| issued == &nonce)
    {
        return false;
    }
    let ha1 = md5_hex(&format!("{}:{}:{}", username, realm, cfg.password));
    let ha2 = md5_hex(&format!("{}:{}", method, uri));
    let expected = match qop.as_deref() {
        Some("auth") => {
            let (Some(nc), Some(cnonce)) = (nc.as_deref(), cnonce.as_deref()) else {
                return false;
            };
            md5_hex(&format!("{ha1}:{nonce}:{nc}:{cnonce}:auth:{ha2}"))
        }
        None => md5_hex(&format!("{ha1}:{nonce}:{ha2}")),
        _ => return false,
    };
    expected == response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rfc2617_config() -> AuthConfig {
        AuthConfig {
            username: "Mufasa".into(),
            password: "Circle Of Life".into(),
            realm: "testrealm@host.com".into(),
            nonces: vec!["dcd98b6102dd2f0e8b11d0f600bfb0c094".into()],
        }
    }

    fn rfc2617_header(password: &str) -> String {
        let ha1 = md5_hex(&format!("Mufasa:testrealm@host.com:{password}"));
        let ha2 = md5_hex("GET:/dir/index.html");
        let response = md5_hex(&format!(
            "{ha1}:dcd98b6102dd2f0e8b11d0f600bfb0c094:00000001:0a4f113b:auth:{ha2}"
        ));
        format!(
            "Digest username=\"Mufasa\", realm=\"testrealm@host.com\", nonce=\"dcd98b6102dd2f0e8b11d0f600bfb0c094\", uri=\"/dir/index.html\", qop=auth, nc=00000001, cnonce=\"0a4f113b\", response=\"{response}\""
        )
    }

    #[test]
    fn md5_hash_matches_rfc2617_example_inputs() {
        // 钉值经独立工具（python hashlib）核对：RFC 2617 示例输入串的实算 MD5。
        assert_eq!(
            md5_hex("Mufasa:testrealm@host.com:Circle Of Life"),
            "939e7578ed9e3c518a452acee763bce9"
        );
        assert_eq!(
            md5_hex("GET:/dir/index.html"),
            "39aff3a2bab6126f332b942af96d3366"
        );
    }

    #[test]
    fn digest_verification_accepts_only_correct_password_and_issued_nonce() {
        let cfg = rfc2617_config();
        assert!(verify_digest(
            &rfc2617_header("Circle Of Life"),
            "GET",
            &cfg
        ));
        assert!(!verify_digest(
            &rfc2617_header("wrong-password"),
            "GET",
            &cfg
        ));
        let tampered = rfc2617_header("Circle Of Life").replace("00000001", "00000002");
        assert!(!verify_digest(&tampered, "GET", &cfg));
    }

    #[test]
    fn digest_verification_rejects_unknown_nonce_other_qop_and_basic() {
        let cfg = AuthConfig::default();
        let forged_nonce = format!(
            "Digest username=\"{DEFAULT_USERNAME}\", realm=\"{DEFAULT_REALM}\", nonce=\"forged\", uri=\"/\", response=\"00\", qop=auth, nc=00000001, cnonce=\"ab\""
        );
        assert!(!verify_digest(&forged_nonce, "OPTIONS", &cfg));
        let qop_mismatch = format!(
            "Digest username=\"{DEFAULT_USERNAME}\", realm=\"{DEFAULT_REALM}\", nonce=\"{NONCE_PRIMARY}\", uri=\"/\", response=\"00\", qop=auth-int, nc=00000001, cnonce=\"ab\""
        );
        assert!(!verify_digest(&qop_mismatch, "OPTIONS", &cfg));
        assert!(!verify_digest("Basic dXNlcjpwYXNz", "OPTIONS", &cfg));
        assert!(!verify_digest("", "OPTIONS", &cfg));
    }

    #[test]
    fn digest_verification_supports_no_qop_fallback() {
        let cfg = AuthConfig::default();
        let ha1 = md5_hex(&format!(
            "{DEFAULT_USERNAME}:{DEFAULT_REALM}:{DEFAULT_PASSWORD}"
        ));
        let ha2 = md5_hex("OPTIONS:rtsp://127.0.0.1/x");
        let response = md5_hex(&format!("{ha1}:{NONCE_PRIMARY}:{ha2}"));
        let header = format!(
            "Digest username=\"{DEFAULT_USERNAME}\", realm=\"{DEFAULT_REALM}\", nonce=\"{NONCE_PRIMARY}\", uri=\"rtsp://127.0.0.1/x\", response=\"{response}\""
        );
        assert!(verify_digest(&header, "OPTIONS", &cfg));
    }

    #[test]
    fn digest_challenge_includes_stale_flag_only_when_requested() {
        assert!(digest_challenge(NONCE_STALE, true).contains("stale=true"));
        assert!(!digest_challenge(NONCE_PRIMARY, false).contains("stale"));
    }
}
