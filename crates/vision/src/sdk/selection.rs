//! 有序允许列表只在加载时选择；不测速、不重放运行中的请求。
use crate::{Error, Result};
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BackendTarget {
    pub backend: u32,
    pub device_id: u32,
}
#[derive(Clone, Debug)]
pub struct BackendSelectionPolicy {
    pub priority: Vec<BackendTarget>,
    pub allow_fallback: bool,
    pub budget_ms: u32,
    /// 设备定向选择器（ABI 1.6 §3.5b）：None=默认策略零变化；Some 时在 selection
    /// 消费点按候选匹配域解析（零命中/实例越界=sdk.invalidArgument 同步拒绝）。
    pub device: Option<super::device::DeviceSelector>,
    /// ABI 2.3：CPU 会话收尾停转（amv_load_options_t.cpu_idle_stop）；false=默认自旋零变化。
    pub cpu_idle_stop: bool,
}
impl BackendSelectionPolicy {
    pub fn validate(&self) -> Result<()> {
        if self.priority.is_empty()
            || self.priority.len() > 3
            || self.budget_ms == 0
            || self.budget_ms > 5000
        {
            return Err(Error("sdk.invalidArgument".into()));
        }
        for (i, target) in self.priority.iter().enumerate() {
            if target.backend > 5
                || target.device_id > i32::MAX as u32
                || target.backend != 2 && target.device_id != 0
                || self.priority[..i].contains(target)
            {
                return Err(Error("sdk.invalidArgument".into()));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct BackendAttempt {
    pub target: BackendTarget,
    pub stage: &'static str,
    pub error: Option<String>,
    pub native_code: Option<i32>,
    pub elapsed_us: u64,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct BackendSelectionReport {
    pub candidates: Vec<BackendTarget>,
    pub allow_fallback: bool,
    pub budget_ms: Option<u32>,
    pub selected: Option<BackendTarget>,
    pub attempts: Vec<BackendAttempt>,
    pub elapsed_ms: u64,
    pub soft_budget_exceeded: bool,
    pub model_accepted: bool,
    pub native_runs: u64,
    pub delivered_runs: u64,
    pub native_failures: u64,
    pub last_native_run_succeeded: Option<bool>,
    pub last_native_error_code: Option<i32>,
    pub placement_verified: bool,
}
#[derive(Debug, thiserror::Error)]
#[error("{error}")]
pub struct BackendSelectionError {
    pub error: Error,
    pub report: Box<BackendSelectionReport>,
}
pub type SelectionResult<T> = std::result::Result<T, BackendSelectionError>;
pub(super) struct AttemptError {
    pub error: Error,
    pub stage: &'static str,
    pub native_code: Option<i32>,
}
impl AttemptError {
    pub fn key(key: &'static str, stage: &'static str) -> Self {
        Self {
            error: Error(key.into()),
            stage,
            native_code: None,
        }
    }
    pub fn native<R>(error: ort::Error<R>, key: &'static str, stage: &'static str) -> Self {
        let code: ort::sys::OrtErrorCode = error.code().into();
        // 原生消息可能含模型路径；诊断只保存稳定键和代码。
        Self {
            error: Error(key.into()),
            stage,
            native_code: Some(code as i32),
        }
    }
}
pub(super) fn report(policy: &BackendSelectionPolicy, legacy: bool) -> BackendSelectionReport {
    BackendSelectionReport {
        candidates: policy.priority.clone(),
        allow_fallback: policy.allow_fallback,
        budget_ms: (!legacy).then_some(policy.budget_ms),
        ..Default::default()
    }
}
pub(super) fn choose<T>(
    policy: &BackendSelectionPolicy,
    legacy: bool,
    report: &mut BackendSelectionReport,
    mut create: impl FnMut(BackendTarget) -> std::result::Result<T, AttemptError>,
) -> Result<T> {
    let start = Instant::now();
    let budget = Duration::from_millis(u64::from(policy.budget_ms));
    for target in &policy.priority {
        if !legacy && start.elapsed() >= budget {
            report.soft_budget_exceeded = true;
            return Err(Error("sdk.deadlineExceeded".into()));
        }
        let at = Instant::now();
        let result = create(*target);
        report.elapsed_ms = start.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
        report.soft_budget_exceeded = !legacy && start.elapsed() > budget;
        let elapsed_us = at.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
        match result {
            Ok(value) => {
                report.selected = Some(*target);
                report.attempts.push(BackendAttempt {
                    target: *target,
                    stage: "session_created",
                    error: None,
                    native_code: None,
                    elapsed_us,
                });
                return Ok(value);
            }
            Err(failure) => {
                let resource = !legacy
                    && failure.stage == "resource_admission"
                    && failure.error.0 == "sdk.resourceExhausted";
                // 有序候选在引擎平台或模型类型不适配时可转下一候选；
                // 旧式单后端入口不适用（requested=5 维持确定性 sdk.notSupported）。
                let engine_unsupported =
                    !legacy && failure.stage == "engine" && failure.error.0 == "sdk.notSupported";
                let stop = !policy.allow_fallback
                    || failure.error.0 != "vision.backendStrictUnavailable"
                        && !(failure.error.0 == "vision.backendConflict" && !legacy)
                        && !resource
                        && !engine_unsupported;
                report.attempts.push(BackendAttempt {
                    target: *target,
                    stage: failure.stage,
                    error: Some(failure.error.0.clone()),
                    native_code: failure.native_code,
                    elapsed_us,
                });
                if stop || report.attempts.len() == policy.priority.len() {
                    return Err(failure.error);
                }
            }
        }
    }
    Err(Error("sdk.invalidArgument".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn policy() -> BackendSelectionPolicy {
        BackendSelectionPolicy {
            priority: vec![
                BackendTarget {
                    backend: 2,
                    device_id: 0,
                },
                BackendTarget {
                    backend: 0,
                    device_id: 0,
                },
            ],
            allow_fallback: true,
            budget_ms: 1000,
            device: None,
            cpu_idle_stop: false,
        }
    }
    #[test]
    fn directml_backend_value_accepted_with_zero_device() {
        // E2：backend=3 合法；device_id 非 0 拒绝（合同：DirectML 忽略 device_id）。
        let mut p = policy();
        p.priority[0] = BackendTarget {
            backend: 3,
            device_id: 0,
        };
        assert!(p.validate().is_ok());
        p.priority[0] = BackendTarget {
            backend: 3,
            device_id: 1,
        };
        assert!(p.validate().is_err());
        p.priority[0] = BackendTarget {
            backend: 4,
            device_id: 0,
        };
        assert!(p.validate().is_ok());
        p.priority[0] = BackendTarget {
            backend: 4,
            device_id: 1,
        };
        assert!(p.validate().is_err());
    }
    #[test]
    fn rknn_backend_value_accepted_with_zero_device() {
        // ABI 2.1：backend=5（RKNN）进入合法值域；device_id 仍仅 CUDA 可非零（§3.5b）。
        let mut p = policy();
        p.priority[0] = BackendTarget {
            backend: 5,
            device_id: 0,
        };
        assert!(p.validate().is_ok());
        p.priority[0] = BackendTarget {
            backend: 5,
            device_id: 1,
        };
        assert!(p.validate().is_err());
        p.priority[0] = BackendTarget {
            backend: 6,
            device_id: 0,
        };
        assert!(p.validate().is_err());
    }

    #[test]
    fn allowlist_strict_errors_and_legacy_conflicts_are_distinct() {
        let mut p = policy();
        let mut r = report(&p, false);
        let value = choose(&p, false, &mut r, |t| {
            if t.backend == 0 {
                Ok(42)
            } else {
                Err(AttemptError::key("vision.backendConflict", "domain"))
            }
        })
        .unwrap();
        assert_eq!(value, 42);
        assert_eq!(r.attempts.len(), 2);
        let mut r = report(&p, true);
        assert_eq!(
            choose::<()>(&p, true, &mut r, |_| Err(AttemptError::key(
                "vision.backendConflict",
                "domain"
            )))
            .unwrap_err()
            .0,
            "vision.backendConflict"
        );
        p.allow_fallback = false;
        let mut r = report(&p, false);
        assert!(choose::<()>(&p, false, &mut r, |_| Err(AttemptError::key(
            "vision.backendStrictUnavailable",
            "provider"
        )))
        .is_err());
        assert_eq!(r.attempts.len(), 1);
        p.allow_fallback = true;
        let mut r = report(&p, false);
        assert!(choose::<()>(&p, false, &mut r, |_| Err(AttemptError::key(
            "vision.modelLoadFailed",
            "model"
        )))
        .is_err());
        assert_eq!(r.attempts.len(), 1);
        p.priority.truncate(1);
        let mut r = report(&p, false);
        assert!(choose::<()>(&p, false, &mut r, |_| Err(AttemptError::key(
            "vision.backendStrictUnavailable",
            "provider"
        )))
        .is_err());
        assert!(r.attempts.iter().all(|a| a.target.backend != 0));
    }
    #[test]
    fn rknn_engine_gap_falls_through_but_other_not_supported_sources_stop() {
        // ABI 2.1 过渡：非 legacy 下仅「RKNN 平台或格式不支持」（engine 段 sdk.notSupported）
        // 可转下一候选；其他 stage 的 notSupported 与 legacy 入口一律即停。
        let mut p = policy();
        p.priority[0] = BackendTarget {
            backend: 5,
            device_id: 0,
        };
        let mut r = report(&p, false);
        let value = choose(&p, false, &mut r, |target| {
            if target.backend == 5 {
                Err(AttemptError::key("sdk.notSupported", "engine"))
            } else {
                Ok(42)
            }
        })
        .unwrap();
        assert_eq!(value, 42);
        assert_eq!(
            r.selected,
            Some(BackendTarget {
                backend: 0,
                device_id: 0,
            })
        );
        assert_eq!(r.attempts.len(), 2);
        assert_eq!(r.attempts[0].stage, "engine");
        assert_eq!(r.attempts[0].error.as_deref(), Some("sdk.notSupported"));
        let mut r = report(&p, false);
        let error = choose::<()>(&p, false, &mut r, |_| {
            Err(AttemptError::key("sdk.notSupported", "provider"))
        })
        .unwrap_err();
        assert_eq!(error.0, "sdk.notSupported");
        assert_eq!(r.attempts.len(), 1);
        let mut r = report(&p, true);
        let error = choose::<()>(&p, true, &mut r, |_| {
            Err(AttemptError::key("sdk.notSupported", "engine"))
        })
        .unwrap_err();
        assert_eq!(error.0, "sdk.notSupported");
        assert_eq!(r.attempts.len(), 1);
    }

    #[test]
    fn openvino_candidate_failure_falls_through_to_next_priority() {
        // E1：backend=4 原生构造失败（缺运行库/模型不支持）按候选语义落下一优先级。
        let mut p = policy();
        p.priority[0] = BackendTarget {
            backend: 4,
            device_id: 0,
        };
        let mut r = report(&p, false);
        let value = choose(&p, false, &mut r, |target| {
            if target.backend == 4 {
                Err(AttemptError::key(
                    "vision.backendStrictUnavailable",
                    "runtime",
                ))
            } else {
                Ok(42)
            }
        })
        .unwrap();
        assert_eq!(value, 42);
        assert_eq!(
            r.selected,
            Some(BackendTarget {
                backend: 0,
                device_id: 0,
            })
        );
        assert_eq!(r.attempts.len(), 2);
        assert_eq!(r.attempts[0].stage, "runtime");
    }

    #[test]
    fn only_candidate_admission_exhaustion_can_fall_through_resource_errors() {
        let mut p = policy();
        let mut r = report(&p, false);
        assert_eq!(
            choose(&p, false, &mut r, |target| {
                if target.backend == 0 {
                    Ok(42)
                } else {
                    Err(AttemptError::key(
                        "sdk.resourceExhausted",
                        "resource_admission",
                    ))
                }
            })
            .unwrap(),
            42
        );
        assert_eq!(r.attempts.len(), 2);
        for (legacy, stage) in [(true, "resource_admission"), (false, "model_session")] {
            let mut r = report(&p, legacy);
            assert!(choose::<()>(&p, legacy, &mut r, |_| {
                Err(AttemptError::key("sdk.resourceExhausted", stage))
            })
            .is_err());
            assert_eq!(r.attempts.len(), 1);
        }
        p.allow_fallback = false;
        let mut r = report(&p, false);
        assert!(choose::<()>(&p, false, &mut r, |_| {
            Err(AttemptError::key(
                "sdk.resourceExhausted",
                "resource_admission",
            ))
        })
        .is_err());
        assert_eq!(r.attempts.len(), 1);
    }
    #[test]
    fn invalid_and_duplicate_targets_fail_before_native_work() {
        let mut p = policy();
        p.priority.push(p.priority[0]);
        assert!(p.validate().is_err());
        p = policy();
        p.priority[1].device_id = 1;
        assert!(p.validate().is_err());
        p = policy();
        p.budget_ms = 0;
        assert!(p.validate().is_err());
        p = policy();
        p.priority.clear();
        assert!(p.validate().is_err());
    }
    #[test]
    fn soft_budget_stops_before_another_candidate_and_never_claims_hard_timeout() {
        let mut p = policy();
        p.budget_ms = 1;
        let mut r = report(&p, false);
        let result = choose::<()>(&p, false, &mut r, |_| {
            std::thread::sleep(Duration::from_millis(10));
            Err(AttemptError::key(
                "vision.backendStrictUnavailable",
                "provider_registration",
            ))
        });
        assert_eq!(result.unwrap_err().0, "sdk.deadlineExceeded");
        assert_eq!(r.attempts.len(), 1);
        assert!(r.soft_budget_exceeded);
        assert!(r.selected.is_none());
    }
}
