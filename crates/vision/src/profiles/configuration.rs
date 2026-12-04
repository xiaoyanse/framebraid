use super::{Layout, Profile, Task};
use crate::{Error, Result};
use serde::{Deserialize, Deserializer};
use sha2::{Digest, Sha256};
use std::ffi::CString;

pub const CONFIG_KEY: &[u8] = b"framebraid.profile_config.v1";
pub const DIGEST_KEY: &[u8] = b"framebraid.profile_config.sha256";

pub struct Configuration {
    pub profile: Profile,
    pub confidence: Option<f32>,
    pub labels: Vec<CString>,
    pub fingerprint: String,
}

pub(crate) fn rejected(reason: &'static str) -> Error {
    Error(format!("vision.profileUnsupported|profileConfig.{reason}"))
}

fn some<'de, D, T>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Wire {
    profile_id: String,
    #[serde(default, deserialize_with = "some")]
    class_count: Option<usize>,
    #[serde(default, deserialize_with = "some")]
    class_names: Option<Vec<String>>,
    #[serde(default, deserialize_with = "some")]
    input_size: Option<usize>,
    #[serde(default, deserialize_with = "some")]
    confidence: Option<f32>,
}

impl Configuration {
    pub(crate) fn parse(base: &Profile, json: &[u8], digest: &[u8]) -> Result<Self> {
        if json.len() > 65536 || digest.len() != 64 {
            return Err(rejected("metadataSize"));
        }
        let fingerprint = format!("{:x}", Sha256::digest(json));
        if fingerprint.as_bytes() != digest {
            return Err(rejected("digestMismatch"));
        }
        let wire: Wire = serde_json::from_slice(json).map_err(|_| rejected("invalidJson"))?;
        if wire.profile_id != base.id {
            return Err(rejected("profileIdMismatch"));
        }
        if !matches!(
            base.id.as_str(),
            "pose-yolo26-e2e-coco17-v1"
                | "detect-yolo11n-nms-v1"
                | "classify-yolo11n-prob-v1"
                | "segment-yolo11n-nms-v1"
                | "obb-yolo11n-nms-v1"
        ) {
            return Err(rejected("unsupportedProfile"));
        }
        if wire.class_count.is_none()
            && wire.class_names.is_none()
            && wire.input_size.is_none()
            && wire.confidence.is_none()
        {
            return Err(rejected("emptyConfiguration"));
        }
        let default_count = match base.task {
            Task::Pose => 1,
            Task::Detect | Task::Classify | Task::Segment | Task::Obb => {
                base.classes.ok_or_else(|| rejected("unsupportedProfile"))?
            }
            Task::TextEncoder => return Err(rejected("unsupportedProfile")),
        };
        let count = wire.class_count.unwrap_or(default_count);
        if !(1..=1000).contains(&count) || (base.task == Task::Pose && count != 1) {
            return Err(rejected("classCountRange"));
        }
        if wire
            .confidence
            .is_some_and(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
        {
            return Err(rejected("confidenceRange"));
        }
        let mut labels = Vec::new();
        if let Some(names) = wire.class_names {
            if names.len() != count {
                return Err(rejected("classNamesCount"));
            }
            for name in names {
                if name.len() > 128 || name.trim().is_empty() || name.chars().any(char::is_control)
                {
                    return Err(rejected("invalidClassName"));
                }
                labels.push(CString::new(name).map_err(|_| rejected("invalidClassName"))?);
            }
        }
        let size = wire.input_size.unwrap_or(base.input.shape[2]);
        if !(32..=2048).contains(&size) || !size.is_multiple_of(32) {
            return Err(rejected("inputSizeRange"));
        }
        let mut profile = base.clone();
        profile.input.shape = vec![1, 3, size, size];
        profile.inputs[0].shape.clone_from(&profile.input.shape);
        profile.classes = Some(count);
        match base.task {
            Task::Pose => {}
            Task::Classify => profile.outputs[0].shape = vec![1, count],
            Task::Detect | Task::Segment | Task::Obb => {
                let anchors = [8, 16, 32]
                    .into_iter()
                    .map(|stride| (size / stride).pow(2))
                    .sum();
                let extras = match base.task {
                    Task::Segment => 32,
                    Task::Obb => 1,
                    _ => 0,
                };
                let rows = 4 + count + extras;
                profile.outputs[0].shape = match base.postprocess.layout {
                    Layout::Transposed => vec![1, rows, anchors],
                    Layout::RowMajor => vec![1, anchors, rows],
                };
                if base.task == Task::Segment {
                    profile.outputs[1].shape = vec![1, 32, size / 4, size / 4];
                }
            }
            Task::TextEncoder => unreachable!("rejected before constructing a configured profile"),
        }
        Ok(Self {
            profile,
            confidence: wire.confidence,
            labels,
            fingerprint,
        })
    }
}
