use super::*;
use crate::credentials::Secret;
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const REALM: &str = "gate";
const USERNAME: &str = "sample-user";
const PASSWORD: &str = "sample-password";
const URI: &str = "/picture";

fn secret() -> Secret {
    Secret {
        username: USERNAME.into(),
        password: PASSWORD.into(),
    }
}

fn png() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        3,
        2,
        image::Rgba([8, 32, 96, 255]),
    ))
    .write_to(&mut bytes, image::ImageFormat::Png)
    .unwrap();
    bytes.into_inner()
}

/// SOI/EOI 夹芯的最小 JPEG（解析器只做魔数双校验，不解码）。
fn jpeg_frame() -> Vec<u8> {
    vec![0xff, 0xd8, 0x01, 0x02, 0x03, 0xff, 0xd9]
}

fn bind() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    (listener, port)
}

fn accept(listener: &TcpListener, deadline: Instant) -> TcpStream {
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                return stream;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "fixture accept timeout");
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("{error}"),
        }
    }
}

fn read_head(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        assert_eq!(stream.read(&mut byte).unwrap(), 1);
        request.push(byte[0]);
        assert!(request.len() < 16 * 1024);
    }
    String::from_utf8(request).unwrap()
}

fn challenge(nonce: &str, stale: bool) -> String {
    let stale = if stale { ", stale=true" } else { "" };
    format!(
        "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"{REALM}\", nonce=\"{nonce}\"{stale}, qop=\"auth\", algorithm=MD5\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
}

fn image_response(len: usize) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
    )
}

fn multipart_response() -> String {
    "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=fb\r\nConnection: close\r\n\r\n"
        .to_owned()
}

fn multipart_part(body: &[u8]) -> Vec<u8> {
    let mut part = format!(
        "--fb\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    part.extend_from_slice(body);
    part.extend_from_slice(b"\r\n");
    part
}

fn write_all(stream: &mut TcpStream, head: &str, body: &[u8]) {
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    stream.flush().unwrap();
}

/// 校验授权请求的路径、凭据名、qop、nc 形制并独立重算摘要；授权请求返回
/// (nonce, nc)，匿名请求返回 None。摘要重算不采信头部值以外任何预置数。
fn check_authorized(request: &str) -> Option<(String, String)> {
    let auth = request
        .lines()
        .find(|line| line.to_ascii_lowercase().starts_with("authorization:"))?;
    let fields: HashMap<String, String> = auth
        .split_once(':')
        .unwrap()
        .1
        .trim()
        .strip_prefix("Digest ")
        .unwrap()
        .split(", ")
        .map(|part| {
            let (key, value) = part.split_once('=').unwrap();
            (
                key.trim().to_ascii_lowercase(),
                value.trim().trim_matches('"').to_owned(),
            )
        })
        .collect();
    assert!(request.contains(&format!("uri=\"{URI}\"")));
    assert_eq!(fields.get("qop").map(String::as_str), Some("auth"));
    assert_eq!(fields.get("username").map(String::as_str), Some(USERNAME));
    assert_eq!(fields.get("realm").map(String::as_str), Some(REALM));
    assert_eq!(fields.get("algorithm").map(String::as_str), Some("MD5"));
    let nc = fields.get("nc").unwrap();
    assert_eq!(nc.len(), 8);
    assert!(nc
        .chars()
        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    let nonce = fields.get("nonce").unwrap().clone();
    let ha1 = format!(
        "{:x}",
        md5::compute(format!("{USERNAME}:{REALM}:{PASSWORD}"))
    );
    let ha2 = format!("{:x}", md5::compute(format!("GET:{URI}")));
    let expected = format!(
        "{:x}",
        md5::compute(format!(
            "{ha1}:{nonce}:{}:{}:auth:{ha2}",
            nc, fields["cnonce"]
        ))
    );
    assert_eq!(
        fields.get("response").map(String::as_str),
        Some(expected.as_str()),
        "digest mismatch for nc={nc}"
    );
    Some((nonce, nc.to_owned()))
}

/// 同一 nonce 连续抓图 3 次：nc 依次 00000001/2/3，三次都返回同一图片。
#[test]
fn same_nonce_capture_sequence_increments_nc() {
    let bytes = png();
    let (listener, port) = bind();
    let seen = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let seen_server = seen.clone();
    let expected = bytes.clone();
    let server = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(20);
        for index in 0..4 {
            let mut stream = accept(&listener, deadline);
            let request = read_head(&mut stream);
            match check_authorized(&request) {
                None => {
                    assert_eq!(index, 0, "fast-path captures must not probe anonymously");
                    write_all(&mut stream, &challenge("nonce-a", false), &[]);
                }
                Some((nonce, nc)) => {
                    assert_eq!(nonce, "nonce-a");
                    seen_server.lock().unwrap().push((nonce, nc));
                    write_all(&mut stream, &image_response(expected.len()), &expected);
                }
            }
        }
    });
    let url = format!("http://127.0.0.1:{port}{URI}");
    for _ in 0..3 {
        let image = capture(&url, &secret(), Duration::from_secs(3), 4096, 16, true).unwrap();
        assert_eq!(image.encoded, bytes);
    }
    server.join().unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen.iter()
            .map(|(n, c)| format!("{n}:{c}"))
            .collect::<Vec<_>>()
            .join(","),
        "nonce-a:00000001,nonce-a:00000002,nonce-a:00000003"
    );
}

/// 第 3 次抓图服务端以 stale=true 换发新 nonce：客户端在原请求期限内重试一次、
/// 以新 nonce 的 nc=00000001 成功；之后从新 nonce 的 00000002 继续。
#[test]
fn new_nonce_retries_once_from_one_then_continues() {
    let bytes = png();
    let (listener, port) = bind();
    let seen = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let seen_server = seen.clone();
    let rejected = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let rejected_server = rejected.clone();
    let expected = bytes.clone();
    let server = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut rotated = false;
        for _ in 0..6 {
            let mut stream = accept(&listener, deadline);
            let request = read_head(&mut stream);
            match check_authorized(&request) {
                None => write_all(&mut stream, &challenge("nonce-one", false), &[]),
                Some((nonce, nc)) => {
                    if !rotated && nc == "00000003" {
                        rotated = true;
                        rejected_server.lock().unwrap().push((nonce, nc));
                        write_all(&mut stream, &challenge("nonce-two", true), &[]);
                    } else {
                        seen_server.lock().unwrap().push((nonce, nc));
                        write_all(&mut stream, &image_response(expected.len()), &expected);
                    }
                }
            }
        }
    });
    let url = format!("http://127.0.0.1:{port}{URI}");
    let secret = secret();
    for _ in 0..4 {
        let image = capture(&url, &secret, Duration::from_secs(3), 4096, 16, true).unwrap();
        assert_eq!(image.encoded, bytes);
    }
    server.join().unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen.iter()
            .map(|(n, c)| format!("{n}:{c}"))
            .collect::<Vec<_>>()
            .join(","),
        "nonce-one:00000001,nonce-one:00000002,nonce-two:00000001,nonce-two:00000002"
    );
    let rejected = rejected.lock().unwrap();
    assert_eq!(
        rejected
            .iter()
            .map(|(n, c)| format!("{n}:{c}"))
            .collect::<Vec<_>>()
            .join(","),
        "nonce-one:00000003"
    );
}

/// 4 线程各抓 3 次（同 origin、同 nonce）：12 个授权请求 nc 互不相同。
#[test]
fn concurrent_captures_allocate_distinct_nc() {
    let bytes = png();
    let (listener, port) = bind();
    let seen = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let seen_server = seen.clone();
    let expected = bytes.clone();
    let server = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(30);
        while seen_server.lock().unwrap().len() < 12 {
            let mut stream = accept(&listener, deadline);
            let request = read_head(&mut stream);
            match check_authorized(&request) {
                None => write_all(&mut stream, &challenge("nonce-shared", false), &[]),
                Some((nonce, nc)) => {
                    assert_eq!(nonce, "nonce-shared");
                    seen_server.lock().unwrap().push((nonce, nc));
                    write_all(&mut stream, &image_response(expected.len()), &expected);
                }
            }
        }
    });
    let url = Arc::new(format!("http://127.0.0.1:{port}{URI}"));
    let secret = Arc::new(secret());
    let workers: Vec<_> = (0..4)
        .map(|_| {
            let url = url.clone();
            let secret = secret.clone();
            let bytes = bytes.clone();
            std::thread::spawn(move || {
                for _ in 0..3 {
                    let image =
                        capture(&url, &secret, Duration::from_secs(5), 4096, 16, true).unwrap();
                    assert_eq!(image.encoded, bytes);
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    server.join().unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 12);
    let mut ncs: Vec<&str> = seen.iter().map(|(_, nc)| nc.as_str()).collect();
    ncs.sort_unstable();
    let total = ncs.len();
    ncs.dedup();
    assert_eq!(ncs.len(), total, "nc values must be pairwise distinct");
}

/// 抓图与 MJPEG 建连共用同一计数入口：MJPEG 的 authorized_retry 从既有计数
/// （00000002）继续，不重置。
#[test]
fn mjpeg_authorized_retry_shares_nonce_counter() {
    let bytes = png();
    let frame = jpeg_frame();
    let sent = frame.clone();
    let (listener, port) = bind();
    let seen = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let seen_server = seen.clone();
    let expected = bytes.clone();
    let server = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(20);
        for index in 0..4 {
            let mut stream = accept(&listener, deadline);
            let request = read_head(&mut stream);
            match check_authorized(&request) {
                None => write_all(&mut stream, &challenge("nonce-m", false), &[]),
                Some((nonce, nc)) => {
                    assert_eq!(nonce, "nonce-m");
                    seen_server.lock().unwrap().push((nonce, nc));
                    if index == 3 {
                        let mut part = multipart_part(&sent);
                        part.extend_from_slice(b"--fb--\r\n");
                        write_all(&mut stream, &multipart_response(), &part);
                    } else {
                        write_all(&mut stream, &image_response(expected.len()), &expected);
                    }
                }
            }
        }
    });
    let url = format!("http://127.0.0.1:{port}{URI}");
    let secret = secret();
    let image = capture(&url, &secret, Duration::from_secs(3), 4096, 16, true).unwrap();
    assert_eq!(image.encoded, bytes);
    let mut stream =
        crate::media::mjpeg::MjpegStream::open(&url, &secret, Duration::from_secs(3)).unwrap();
    let delivered = stream.next_frame(Duration::from_secs(2)).unwrap().unwrap();
    assert_eq!(delivered, frame);
    drop(stream);
    server.join().unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen.iter()
            .map(|(n, c)| format!("{n}:{c}"))
            .collect::<Vec<_>>()
            .join(","),
        "nonce-m:00000001,nonce-m:00000002"
    );
}
