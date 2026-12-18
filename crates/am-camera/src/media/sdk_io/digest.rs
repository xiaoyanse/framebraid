use super::IoError;
use crate::credentials::Secret;
use sha2::{Digest, Sha256};
use std::collections::HashMap;

fn parse_challenge(challenge: &str) -> Result<HashMap<String, String>, IoError> {
    let (scheme, rest) = challenge.split_once(' ').ok_or(IoError::Unsupported)?;
    if !scheme.eq_ignore_ascii_case("digest") || challenge.len() > 16 * 1024 {
        return Err(IoError::Unsupported);
    }
    let mut parts = Vec::new();
    let (mut start, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' && quoted {
            escaped = true;
            continue;
        }
        if c == '"' {
            quoted = !quoted;
        }
        if c == ',' && !quoted {
            parts.push(&rest[start..i]);
            start = i + 1;
        }
    }
    if quoted || escaped {
        return Err(IoError::Unsupported);
    }
    parts.push(&rest[start..]);
    let mut fields = HashMap::new();
    for part in parts {
        let (key, raw) = part.trim().split_once('=').ok_or(IoError::Unsupported)?;
        let raw = raw.trim();
        let value = if let Some(raw) = raw.strip_prefix('"') {
            let raw = raw.strip_suffix('"').ok_or(IoError::Unsupported)?;
            let mut text = String::new();
            let mut chars = raw.chars();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => text.push(chars.next().ok_or(IoError::Unsupported)?),
                    '"' => return Err(IoError::Unsupported),
                    _ => text.push(c),
                }
            }
            text
        } else {
            if raw.contains('"') {
                return Err(IoError::Unsupported);
            }
            raw.to_owned()
        };
        if value.chars().any(char::is_control)
            || fields
                .insert(key.trim().to_ascii_lowercase(), value)
                .is_some()
        {
            return Err(IoError::Unsupported);
        }
    }
    Ok(fields)
}

/// 供 challenge 缓存判「同一 nonce」：与授权头共用同一解析，nonce 缺省或空得 None。
pub(super) fn challenge_nonce(challenge: &str) -> Result<Option<String>, IoError> {
    Ok(parse_challenge(challenge)?
        .get("nonce")
        .filter(|s| !s.is_empty())
        .cloned())
}

pub(super) fn authorization(
    challenge: &str,
    secret: &Secret,
    uri: &str,
    nc: u32,
) -> Result<String, IoError> {
    let cnonce = uuid::Uuid::new_v4().simple().to_string();
    compute("GET", uri, secret, challenge, nc, &cnonce)
}

/// Builds an HTTP Digest Authorization field value without I/O or shared state.
///
/// Pass the exact method and request target (including query), a single Digest
/// challenge, a positive per-nonce counter and a fresh random ASCII token.
/// The caller owns nonce tracking and must only send the result to the intended
/// origin. Do not log the returned value. Supports auth or absent qop, not auth-int.
pub fn digest_authorization(
    method: &str,
    uri: &str,
    secret: &Secret,
    challenge: &str,
    nc: u32,
    cnonce: &str,
) -> Result<String, IoError> {
    let token = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
    };
    if !token(method)
        || !token(cnonce)
        || nc == 0
        || uri.is_empty()
        || !uri
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\' | b'#'))
        || challenge.chars().any(char::is_control)
    {
        return Err(IoError::Invalid);
    }
    compute(method, uri, secret, challenge, nc, cnonce)
}

fn compute(
    method: &str,
    uri: &str,
    secret: &Secret,
    challenge: &str,
    nc: u32,
    cnonce: &str,
) -> Result<String, IoError> {
    let fields = parse_challenge(challenge)?;
    if secret
        .username
        .chars()
        .chain(secret.password.chars())
        .any(char::is_control)
    {
        return Err(IoError::Invalid);
    }
    let realm = fields.get("realm").ok_or(IoError::Unsupported)?;
    let nonce = fields
        .get("nonce")
        .filter(|s| !s.is_empty())
        .ok_or(IoError::Unsupported)?;
    let algorithm = fields.get("algorithm").map(String::as_str).unwrap_or("MD5");
    let (sha, session) = match algorithm.to_ascii_uppercase().as_str() {
        "MD5" => (false, false),
        "MD5-SESS" => (false, true),
        "SHA-256" => (true, false),
        "SHA-256-SESS" => (true, true),
        _ => return Err(IoError::Unsupported),
    };
    let qop = fields.get("qop");
    if qop.is_some_and(|q| !q.split(',').any(|q| q.trim().eq_ignore_ascii_case("auth"))) {
        return Err(IoError::Unsupported);
    }
    let hash = |s: &str| {
        if sha {
            format!("{:x}", Sha256::digest(s.as_bytes()))
        } else {
            format!("{:x}", md5::compute(s))
        }
    };
    let mut ha1 = hash(&format!("{}:{realm}:{}", secret.username, secret.password));
    if session {
        ha1 = hash(&format!("{ha1}:{nonce}:{cnonce}"));
    }
    let ha2 = hash(&format!("{method}:{uri}"));
    let nc = format!("{nc:08x}");
    let response = if qop.is_some() {
        hash(&format!("{ha1}:{nonce}:{nc}:{cnonce}:auth:{ha2}"))
    } else {
        hash(&format!("{ha1}:{nonce}:{ha2}"))
    };
    let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut output = format!("Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{}\", response=\"{response}\", algorithm={algorithm}", quote(&secret.username), quote(realm), quote(nonce), quote(uri));
    if qop.is_some() {
        output.push_str(&format!(", qop=auth, nc={nc}, cnonce=\"{cnonce}\""));
    } else if session {
        output.push_str(&format!(", cnonce=\"{cnonce}\""));
    }
    if let Some(opaque) = fields.get("opaque") {
        output.push_str(&format!(", opaque=\"{}\"", quote(opaque)));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret() -> Secret {
        Secret {
            username: "test".into(),
            password: "secret".into(),
        }
    }

    fn between(text: &str, start: &str, end: &str) -> String {
        text.split_once(start)
            .unwrap()
            .1
            .split_once(end)
            .unwrap()
            .0
            .to_owned()
    }

    #[test]
    fn put_vectors_and_deterministic_nonce() {
        // Independent hashlib vectors for the synthetic credentials in secret().
        for (algorithm, expected) in [
            ("MD5", "278ee8981b120a7c0dc23d695d78c971"),
            ("MD5-sess", "d2043dd21cd1a65cedfd2c2236d28990"),
            (
                "SHA-256",
                "03d2e70c4e1b5682644b7516e6a49e932682942abde56d7900699df1dae29252",
            ),
            (
                "SHA-256-sess",
                "05b7fee6defd959d5a5d90cc875178edcb3b8f6c6a346d61460e1c2eaf8528ab",
            ),
        ] {
            let challenge =
                format!("Digest realm=\"r\", nonce=\"n\", qop=\"auth\", algorithm={algorithm}");
            let build = |method| {
                digest_authorization(method, "/a?b=1", &secret(), &challenge, 10, "abc").unwrap()
            };
            let value = build("PUT");
            assert_eq!(between(&value, "response=\"", "\""), expected);
            assert_eq!(value, build("PUT"));
            assert_ne!(value, build("GET"));
            assert!(value.contains("nc=0000000a"));
        }
    }

    #[test]
    fn pure_api_rejects_invalid_header_inputs() {
        let challenge = "Digest realm=\"r\",nonce=\"n\"";
        for (method, uri, nc, client) in [
            ("G ET", "/", 1, "abc"),
            ("GET", "/\r\n", 1, "abc"),
            ("GET", "/", 0, "abc"),
            ("GET", "/", 1, "a\"b"),
        ] {
            assert_eq!(
                digest_authorization(method, uri, &secret(), challenge, nc, client),
                Err(IoError::Invalid)
            );
        }
        assert_eq!(
            digest_authorization("GET", "/", &secret(), &format!("{challenge}\r\n"), 1, "abc"),
            Err(IoError::Invalid)
        );
    }

    #[test]
    fn qop_digest_and_header_use_request_count() {
        let secret = secret();
        for algorithm in ["MD5", "SHA-256"] {
            let challenge =
                format!("Digest realm=\"r\", nonce=\"n\", qop=\"auth\", algorithm={algorithm}");
            let hash = |s: &str| {
                if algorithm == "SHA-256" {
                    format!("{:x}", Sha256::digest(s.as_bytes()))
                } else {
                    format!("{:x}", md5::compute(s))
                }
            };
            let ha1 = hash("test:r:secret");
            let ha2 = hash("GET:/a?b=1");
            for (nc, text) in [(1u32, "00000001"), (0xa, "0000000a")] {
                let header = authorization(&challenge, &secret, "/a?b=1", nc).unwrap();
                assert!(header.contains(&format!("nc={text}")));
                let cnonce = between(&header, "cnonce=\"", "\"");
                let expected = hash(&format!("{ha1}:n:{text}:{cnonce}:auth:{ha2}"));
                assert_eq!(between(&header, "response=\"", "\""), expected);
            }
        }
    }

    #[test]
    fn no_qop_ignores_request_count() {
        let secret = secret();
        let header = authorization(
            "Digest realm=\"r\", nonce=\"n\", algorithm=MD5",
            &secret,
            "/",
            7,
        )
        .unwrap();
        assert!(!header.contains("nc="));
        assert!(!header.contains("cnonce"));
        let ha1 = format!("{:x}", md5::compute("test:r:secret"));
        let ha2 = format!("{:x}", md5::compute("GET:/"));
        let expected = format!("{:x}", md5::compute(format!("{ha1}:n:{ha2}")));
        assert_eq!(between(&header, "response=\"", "\""), expected);
    }

    #[test]
    fn challenge_nonce_matches_parse() {
        assert_eq!(
            challenge_nonce("Digest realm=\"r\", nonce=\"abc\", qop=auth").unwrap(),
            Some("abc".to_owned())
        );
        assert_eq!(challenge_nonce("Digest realm=\"r\"").unwrap(), None);
    }

    #[test]
    fn algorithms_and_quoted_qop() {
        let secret = secret();
        for algorithm in ["MD5", "MD5-sess", "SHA-256", "SHA-256-sess"] {
            let header = authorization(
                &format!(
                    "Digest realm=\"r\", nonce=\"n\", qop=\"auth,auth-int\", algorithm={algorithm}"
                ),
                &secret,
                "/a?b=1",
                1,
            )
            .unwrap();
            assert!(header.contains("qop=auth"));
            assert!(header.contains(&format!("algorithm={algorithm}")));
        }
        assert_eq!(
            authorization(
                "Digest realm=\"r\",nonce=\"n\",qop=\"auth-int\"",
                &secret,
                "/",
                1
            )
            .err(),
            Some(IoError::Unsupported)
        );
    }
}
