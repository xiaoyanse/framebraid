//! 订阅终态读数单测：未终态 None；认证/编码终态带类型可见且关闭消息入队；
//! 正常停流不置终态；排空与线程退出清理后读数稳定。
use super::*;

fn subscription(url: &str) -> (Arc<SessionCore>, Arc<ClientFan>, H264Subscription) {
    let hub = H264Hub::new(Arc::new(|_| None), GOP_CACHE_MAX_BYTES);
    let core = Arc::new(SessionCore::new(
        url,
        GOP_CACHE_MAX_BYTES,
        SESSION_STARTUP_LIMIT,
    ));
    let fan = Arc::new(ClientFan::new());
    core.lock_clients().insert(1, fan.clone());
    let subscription = H264Subscription {
        hub,
        core: core.clone(),
        client_id: 1,
        queue: fan.queue.clone(),
    };
    (core, fan, subscription)
}

#[test]
fn terminal_is_none_before_terminal_state() {
    let (_core, _fan, subscription) = subscription("rtsp://127.0.0.1:9/terminal-none");
    assert_eq!(subscription.terminal(), None);
}

#[test]
fn auth_terminal_reads_typed_and_pushes_closed_message() {
    let (core, fan, subscription) = subscription("rtsp://127.0.0.1:9/terminal-auth");
    assert_eq!(subscription.terminal(), None);
    mark_terminal(&core, DenyReason::AuthFailed);
    assert_eq!(subscription.terminal(), Some(DenyReason::AuthFailed));
    assert!(matches!(
        fan.queue.lock_for_test().front(),
        Some(H264Message::Closed(1008, reason)) if reason.as_ref() == "media.sourceAuthFailed"
    ));
}

#[test]
fn codec_terminal_reads_detected_codec() {
    let (core, _fan, subscription) = subscription("rtsp://127.0.0.1:9/terminal-codec");
    mark_terminal(&core, DenyReason::CodecNotSupported("mpeg4".into()));
    assert_eq!(
        subscription.terminal(),
        Some(DenyReason::CodecNotSupported("mpeg4".to_string()))
    );
}

#[test]
fn normal_stop_stream_keeps_terminal_none() {
    let (_core, fan, subscription) = subscription("rtsp://127.0.0.1:9/terminal-stop");
    fan.queue
        .close(H264Message::Closed(1001, Arc::from("media.sourceStopped")));
    assert!(matches!(
        fan.queue.lock_for_test().front(),
        Some(H264Message::Closed(1001, _))
    ));
    assert_eq!(subscription.terminal(), None);
}

#[tokio::test]
async fn terminal_readable_and_stable_after_auth_close_drained() {
    let (core, _fan, subscription) = subscription("rtsp://127.0.0.1:9/terminal-drain-auth");
    mark_terminal(&core, DenyReason::AuthFailed);
    while let Some(_message) = subscription.recv().await {}
    assert_eq!(subscription.terminal(), Some(DenyReason::AuthFailed));
    assert_eq!(subscription.terminal(), Some(DenyReason::AuthFailed));
}

#[tokio::test]
async fn terminal_none_after_normal_stop_drained() {
    let (_core, fan, subscription) = subscription("rtsp://127.0.0.1:9/terminal-drain-stop");
    fan.queue
        .close(H264Message::Closed(1001, Arc::from("media.sourceStopped")));
    while let Some(_message) = subscription.recv().await {}
    assert_eq!(subscription.terminal(), None);
    assert_eq!(subscription.terminal(), None);
}

#[test]
fn old_handle_keeps_terminal_after_worker_teardown() {
    let hub = H264Hub::new(Arc::new(|_| None), GOP_CACHE_MAX_BYTES);
    let core = Arc::new(SessionCore::new(
        "rtsp://127.0.0.1:9/terminal-teardown",
        GOP_CACHE_MAX_BYTES,
        SESSION_STARTUP_LIMIT,
    ));
    let fan = Arc::new(ClientFan::new());
    core.lock_clients().insert(1, fan.clone());
    let subscription = H264Subscription {
        hub: hub.clone(),
        core: core.clone(),
        client_id: 1,
        queue: fan.queue.clone(),
    };
    mark_terminal(&core, DenyReason::AuthFailed);
    drop(SessionWorker {
        hub,
        core: core.clone(),
    });
    assert!(core.stop.load(Ordering::Acquire));
    assert!(!core.ready.load(Ordering::Acquire));
    assert!(core.config.lock().unwrap().is_none());
    assert_eq!(subscription.terminal(), Some(DenyReason::AuthFailed));
}
