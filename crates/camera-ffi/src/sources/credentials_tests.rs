use super::tests::{status_of, wait, Fixture};
use super::{api::*, *};
use std::{
    ffi::CStr,
    sync::{atomic::AtomicUsize, Weak},
    time::Duration,
};

type Step = (&'static CStr, &'static CStr, u32);

struct Script {
    calls: AtomicUsize,
    steps: Mutex<Vec<Step>>,
}

unsafe extern "C" fn scripted_fetch(
    user: *mut c_void,
    known: u32,
    out: *mut am_credential_data_t,
    version: *mut u32,
) -> i32 {
    let script = unsafe { &*(user as *const Script) };
    let step = script.calls.fetch_add(1, Ordering::AcqRel);
    let plan = script.steps.lock().unwrap();
    let (username, password, next) = plan
        .get(step)
        .or_else(|| plan.last())
        .copied()
        .unwrap_or((c"", c"", known));
    unsafe {
        out.write(am_credential_data_t {
            username_utf8: username.as_ptr(),
            password_utf8: password.as_ptr(),
            ..Default::default()
        });
        version.write(next);
    }
    AM_OK as i32
}

fn open_scripted(f: &mut Fixture, steps: Vec<Step>) -> (Box<Script>, usize) {
    let script = Box::new(Script {
        calls: AtomicUsize::new(0),
        steps: Mutex::new(steps),
    });
    let provider = am_credential_provider_t {
        fetch: Some(scripted_fetch),
        user_data: (&*script as *const Script).cast_mut().cast(),
        fetch_timeout_ms: 5000,
        ..Default::default()
    };
    let source = f.open(std::ptr::null(), &provider, 0);
    (script, source)
}

fn shared_of(source: usize) -> Arc<SharedSource> {
    get(source)
        .unwrap()
        .data::<Source>()
        .unwrap()
        .shared
        .clone()
}

fn reject_auth(shared: &SharedSource) {
    shared.report(
        AM_SRC_AUTH_WAITING as u32,
        AM_FAULT_AUTH as u32,
        c"camera.authenticationRejected",
    );
}

fn unchanged_detail(source: usize) -> bool {
    am_sdk_support::diagnostics::snapshot(domain(), source)
        .ok()
        .and_then(|(_, detail)| detail)
        .is_some_and(|detail| detail.message == c"camera.credentialUnchanged")
}

#[test]
fn auth_failed_expected_version_skips_newer_generation_and_match_consumes() {
    let credentials = std::sync::Arc::new(Credentials::default());
    credentials
        .replace(
            Weak::new(),
            Some(Secret {
                username: "u".to_string(),
                password: "p".to_string(),
            }),
            None,
        )
        .unwrap();
    let version = credentials.version();
    assert_ne!(version, 0);
    assert!(!credentials.auth_failed(Some(version.wrapping_add(1))));
    assert!(
        credentials.secret().is_ok(),
        "版本不匹配时不得消费或写被拒锁存"
    );
    assert!(credentials.auth_failed(Some(version)));
    assert!(matches!(
        credentials.secret(),
        Err(AM_ERR_CAMERA_AUTH_FINAL_FAILED)
    ));
}

#[test]
fn provider_same_content_after_rejection_parks_without_refetch() {
    let mut f = Fixture::new();
    let (script, source) =
        open_scripted(&mut f, vec![(c"test", c"pass", 1), (c"test", c"pass", 2)]);
    let shared = shared_of(source);
    wait(|| script.calls.load(Ordering::Acquire) == 1);
    wait(|| shared.secret().is_ok());
    reject_auth(&shared);
    wait(|| unchanged_detail(source));
    assert_eq!(status_of(source).state, AM_SRC_AUTH_WAITING);
    assert!(matches!(
        shared.secret(),
        Err(AM_ERR_CAMERA_AUTH_FINAL_FAILED)
    ));
    assert_eq!(
        shared.credential_version(),
        1,
        "内容未变的更高版本号更新不得写入凭据"
    );
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        script.calls.load(Ordering::Acquire),
        2,
        "被拒锁存命中后不得再触发提供方取数或重连"
    );
    let (code, detail) = am_sdk_support::diagnostics::snapshot(domain(), source).unwrap();
    assert_eq!(code, AM_ERR_CAMERA_AUTH_FAILED);
    assert_eq!(detail.unwrap().message, c"camera.credentialUnchanged");
}

#[test]
fn provider_new_content_after_rejection_applies_and_reconnects() {
    let mut f = Fixture::new();
    let (script, source) =
        open_scripted(&mut f, vec![(c"test", c"pass", 1), (c"test2", c"pass2", 2)]);
    let shared = shared_of(source);
    wait(|| script.calls.load(Ordering::Acquire) == 1);
    wait(|| shared.secret().is_ok());
    reject_auth(&shared);
    wait(|| script.calls.load(Ordering::Acquire) == 2);
    wait(|| shared.secret().is_ok());
    wait(|| status_of(source).state == AM_SRC_CONNECTING);
    let secret = shared.secret().unwrap();
    assert_eq!(
        (secret.username.as_str(), secret.password.as_str()),
        ("test2", "pass2")
    );
    assert_eq!(shared.credential_version(), 2);
    assert_eq!(status_of(source).state, AM_SRC_CONNECTING);
    assert_eq!(
        shared.generation.load(Ordering::Acquire),
        3,
        "有效更新沿用既有恢复语义：拒绝代与恢复代各递增一次"
    );
}

#[test]
fn explicit_invalidate_restores_rejected_content_once_then_relatches() {
    let mut f = Fixture::new();
    let (script, source) = open_scripted(
        &mut f,
        vec![
            (c"test", c"pass", 1),
            (c"test", c"pass", 2),
            (c"test", c"pass", 3),
            (c"test", c"pass", 4),
        ],
    );
    let shared = shared_of(source);
    wait(|| script.calls.load(Ordering::Acquire) == 1);
    wait(|| shared.secret().is_ok());
    reject_auth(&shared);
    wait(|| unchanged_detail(source));
    assert_eq!(status_of(source).state, AM_SRC_AUTH_WAITING);
    assert_eq!(shared.credential_version(), 1);
    assert_eq!(
        unsafe { amc_credentials_invalidate(source as *mut _, shared.credential_version()) },
        AM_OK as i32
    );
    wait(|| script.calls.load(Ordering::Acquire) == 3);
    wait(|| shared.secret().is_ok());
    wait(|| status_of(source).state == AM_SRC_CONNECTING);
    assert_eq!(
        shared.credential_version(),
        3,
        "显式失效后相同内容恰好恢复一次"
    );
    reject_auth(&shared);
    wait(|| unchanged_detail(source));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        script.calls.load(Ordering::Acquire),
        4,
        "再次被拒后重新上锁存并驻留"
    );
    assert_eq!(status_of(source).state, AM_SRC_AUTH_WAITING);
    assert!(matches!(
        shared.secret(),
        Err(AM_ERR_CAMERA_AUTH_FINAL_FAILED)
    ));
}
