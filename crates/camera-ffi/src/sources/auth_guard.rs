//! 受管 RTSP 认证守卫（managed-rtsp-auth-guard）：STRICT 判定、凭据代终态锁存与两入口接线。
//! 锁存只绑定凭据版本：version 仅经 replace/invalidate/新内容 fetch 前进，代变即自动解除。
use super::*;
use am_camera_core::media::sdk_io::IoError;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Strict { forbidden_final: bool },
}
impl Mode {
    /// 0=OFF；1=STRICT；3=STRICT|FORBIDDEN_FINAL（合同只允许这三值，其余在入口校验拒绝）。
    pub fn from_raw(raw: u64) -> Self {
        match raw {
            1 => Self::Strict {
                forbidden_final: false,
            },
            3 => Self::Strict {
                forbidden_final: true,
            },
            _ => Self::Off,
        }
    }
}

/// 打开证据与当前会话的三元组；hub 循环的 current() 门先行丢弃旧代证据。
#[derive(Clone, Copy)]
pub struct Stamp {
    pub revision: u64,
    pub generation: u32,
    pub credentials: u32,
}

struct Latch {
    credentials: u32,
}

pub struct Guard {
    mode: Mode,
    latch: Mutex<Option<Latch>>,
}
impl Guard {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            latch: Mutex::new(None),
        }
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn latched(&self, credentials: u32) -> bool {
        self.latch.lock().is_ok_and(|latch| {
            latch
                .as_ref()
                .is_some_and(|latch| latch.credentials == credentials)
        })
    }
    pub fn latch(&self, stamp: Stamp) {
        if let Ok(mut slot) = self.latch.lock() {
            *slot = Some(Latch {
                credentials: stamp.credentials,
            });
        }
    }
}

pub enum Outcome {
    Terminal,
    Forbidden,
    Other,
}
pub(crate) fn report_rtsp_reconnect_failure(
    source: &SharedSource,
    error: IoError,
    expected: Option<u32>,
) {
    use am_sdk_support::diagnostics::Detail;

    let (code, fault) = match error {
        IoError::Auth | IoError::AuthRejected | IoError::AuthForbidden => {
            (AM_ERR_CAMERA_AUTH_FAILED, AM_FAULT_AUTH)
        }
        IoError::Resource => (AM_ERR_SDK_RESOURCE_EXHAUSTED, AM_FAULT_RESOURCE),
        IoError::Unsupported => (AM_ERR_CAMERA_CODEC_UNSUPPORTED, AM_FAULT_DECODE),
        IoError::Invalid => (AM_ERR_CAMERA_URL_INVALID, AM_FAULT_DECODE),
        IoError::Timeout => (AM_ERR_CAMERA_TIMEOUT, AM_FAULT_NETWORK),
        IoError::Network => (AM_ERR_CAMERA_UNREACHABLE, AM_FAULT_NETWORK),
        IoError::Closed => (AM_ERR_SDK_HANDLE_CLOSED, AM_FAULT_NETWORK),
    };
    let message = status_name(code).unwrap_or(c"sdk.unknownStatus");
    source.record_failure(
        code,
        Detail {
            message,
            source: c"camera.rtsp",
            fault_class: fault as u32,
        },
    );
    let (state, reason) = if error.is_auth() {
        (AM_SRC_AUTH_WAITING, c"camera.authenticationRejected")
    } else {
        (AM_SRC_RECONNECT_WAIT, c"camera.streamInterrupted")
    };
    if state == AM_SRC_AUTH_WAITING {
        source.report_auth_waiting(fault as u32, reason, expected);
    } else {
        source.report(state as u32, fault as u32, reason);
    }
}

pub fn outcome(mode: Mode, error: &IoError, secret: &Secret) -> Outcome {
    let provided = !secret.username.is_empty() || !secret.password.is_empty();
    match error {
        IoError::AuthRejected if mode != Mode::Off && provided => Outcome::Terminal,
        IoError::AuthForbidden if provided => match mode {
            Mode::Strict {
                forbidden_final: true,
            } => Outcome::Terminal,
            Mode::Strict {
                forbidden_final: false,
            } => Outcome::Forbidden,
            Mode::Off => Outcome::Other,
        },
        _ => Outcome::Other,
    }
}

/// 打开失败分类上报：终态锁存并发出专用事件；403 未开标志走既有有限退避。
/// 返回 true 表示此后等待凭据代变化（终态或既有认证等待），false 走退避重连。
pub fn report_outcome(
    source: &Arc<SharedSource>,
    stamp: Stamp,
    secret: &Secret,
    error: IoError,
) -> bool {
    use am_sdk_support::diagnostics::Detail;
    match outcome(source.guard.mode(), &error, secret) {
        Outcome::Terminal => {
            source.guard.latch(stamp);
            source.record_failure(
                AM_ERR_CAMERA_AUTH_FINAL_FAILED,
                Detail {
                    message: c"camera.credentialsRejectedFinal",
                    source: c"camera.rtsp",
                    fault_class: AM_FAULT_AUTH as u32,
                },
            );
            source.report_auth_waiting(
                AM_FAULT_AUTH as u32,
                c"camera.credentialsRejectedFinal",
                Some(stamp.credentials),
            );
            source.event(
                AM_EVENT_AUTH_REJECTED,
                AM_EVENT_SCOPE_ALL_CONSUMERS,
                0,
                AM_FAULT_AUTH as u32,
                c"camera.credentialsRejectedFinal",
            );
            true
        }
        Outcome::Forbidden => {
            source.record_failure(
                AM_ERR_CAMERA_AUTH_FAILED,
                Detail {
                    message: c"camera.authForbidden",
                    source: c"camera.rtsp",
                    fault_class: AM_FAULT_AUTH as u32,
                },
            );
            source.report(
                AM_SRC_RECONNECT_WAIT as u32,
                AM_FAULT_AUTH as u32,
                c"camera.authForbidden",
            );
            false
        }
        Outcome::Other => {
            report_rtsp_reconnect_failure(source, error, Some(stamp.credentials));
            error.is_auth()
        }
    }
}

/// 探测入口锁存查询：同上下文同地址的任一在册源处于锁存期、且探测凭据正是被拒
/// 内容时拦截（不限于 reuse=1；不同内容凭据是恢复路径，不得误拦）。
pub fn latched_for(ctx_key: usize, url: &str, secret: &Secret) -> bool {
    super::registry().lock().is_ok_and(|registry| {
        registry
            .sources
            .iter()
            .filter_map(Weak::upgrade)
            .any(|source| {
                let shared = &source.shared;
                shared.state.ctx_key == ctx_key
                    && shared.url == url
                    && shared.guard.latched(shared.credential_version())
                    && shared.credentials.rejected_digest_matches(secret)
            })
    })
}
