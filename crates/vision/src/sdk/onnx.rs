use crate::{Error, Result};
use std::collections::HashSet;
use std::path::{Component, Path};

// 仅遍历ONNX已知消息中的external_data；不以字符串匹配猜模型是否含外部权重。
fn varint(b: &[u8], at: &mut usize) -> Result<u64> {
    let mut value = 0;
    for shift in (0..70).step_by(7) {
        let v = *b.get(*at).ok_or_else(invalid)?;
        *at += 1;
        if shift == 63 && v > 1 {
            return Err(invalid());
        }
        value |= u64::from(v & 127) << shift;
        if v & 128 == 0 {
            return Ok(value);
        }
    }
    Err(invalid())
}
fn invalid() -> Error {
    Error("vision.modelLoadFailed".into())
}
enum Field<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
}

fn fields<'a>(b: &'a [u8], mut f: impl FnMut(u64, &'a [u8]) -> Result<()>) -> Result<()> {
    wire_fields(b, |number, field| match field {
        Field::Bytes(bytes) => f(number, bytes),
        Field::Varint(_) => Ok(()),
    })
}

fn wire_fields<'a>(mut b: &'a [u8], mut f: impl FnMut(u64, Field<'a>) -> Result<()>) -> Result<()> {
    while !b.is_empty() {
        let mut at = 0;
        let key = varint(b, &mut at)?;
        if key >> 3 == 0 {
            return Err(invalid());
        }
        match key & 7 {
            0 => {
                let value = varint(b, &mut at)?;
                f(key >> 3, Field::Varint(value))?;
            }
            1 => at += 8,
            5 => at += 4,
            2 => {
                let len = usize::try_from(varint(b, &mut at)?).map_err(|_| invalid())?;
                let end = at.checked_add(len).ok_or_else(invalid)?;
                f(key >> 3, Field::Bytes(b.get(at..end).ok_or_else(invalid)?))?;
                at = end;
            }
            _ => return Err(invalid()),
        }
        b = b.get(at..).ok_or_else(invalid)?;
    }
    Ok(())
}
fn visit(kind: u8, b: &[u8], depth: usize, base: Option<&Path>) -> Result<()> {
    if depth > 64 {
        return Err(invalid());
    }
    fields(b, |field, bytes| {
        let next = match (kind, field) {
            (0, 7) => Some(1),
            (0, 20) => Some(6),
            (0, 25) => Some(7),
            (1, 1) | (7, 7) => Some(2),
            (1, 5) => Some(4),
            (1, 15) => Some(5),
            (2, 5) => Some(3),
            (3, 5 | 10) | (5, 1 | 2) => Some(4),
            (3, 6 | 11) | (6, 1 | 2) => Some(1),
            (3, 22 | 23) => Some(5),
            (4, 13) => {
                let mut key = None;
                let mut value = None;
                fields(bytes, |n, b| {
                    if n == 1 {
                        key = Some(b);
                    }
                    if n == 2 {
                        value = Some(b);
                    }
                    Ok(())
                })?;
                let Some(base) = base else {
                    return Err(Error("vision.externalDataUnsupported".into()));
                };
                if key == Some(b"location".as_slice()) {
                    let location =
                        std::str::from_utf8(value.ok_or_else(invalid)?).map_err(|_| invalid())?;
                    let path = Path::new(location);
                    if location.is_empty()
                        || location.contains(':')
                        || !path.components().all(|c| matches!(c, Component::Normal(_)))
                    {
                        return Err(Error("vision.externalDataUnsupported".into()));
                    }
                    let target = base
                        .join(path)
                        .canonicalize()
                        .map_err(|_| Error("vision.externalDataUnsupported".into()))?;
                    if !target.starts_with(base) {
                        return Err(Error("vision.externalDataUnsupported".into()));
                    }
                }
                None
            }
            _ => None,
        };
        if let Some(next) = next {
            visit(next, bytes, depth + 1, base)?;
        }
        Ok(())
    })
}
pub fn validate_external(bytes: &[u8], path: Option<&Path>) -> Result<()> {
    let directory = path
        .and_then(Path::parent)
        .map(|p| {
            if p.as_os_str().is_empty() {
                Path::new(".")
            } else {
                p
            }
        })
        .map(Path::canonicalize)
        .transpose()
        .map_err(|_| invalid())?;
    visit(0, bytes, 0, directory.as_deref())
}

pub(super) fn profile_configuration(bytes: &[u8]) -> Result<Option<(&[u8], &[u8])>> {
    use crate::profiles::configuration::{rejected, CONFIG_KEY, DIGEST_KEY};
    let mut config = None;
    let mut digest = None;
    fields(bytes, |field, entry| {
        if field == 14 {
            let mut entry_keys = 0;
            let mut entry_values = 0;
            let mut key = None;
            let mut value = None;
            fields(entry, |field, data| {
                match field {
                    1 => {
                        entry_keys += 1;
                        if data == CONFIG_KEY {
                            key = Some(true);
                        } else if data == DIGEST_KEY {
                            key = Some(false);
                        }
                    }
                    2 => {
                        entry_values += 1;
                        value = Some(data);
                    }
                    _ => {}
                }
                Ok(())
            })?;
            if let Some(is_config) = key {
                let slot = if is_config { &mut config } else { &mut digest };
                if entry_keys != 1 || entry_values != 1 || slot.is_some() {
                    return Err(rejected("duplicateOrInvalidMetadata"));
                }
                *slot = value;
            }
        }
        Ok(())
    })?;
    match (config, digest) {
        (None, None) => Ok(None),
        (Some(config), Some(digest)) => Ok(Some((config, digest))),
        _ => Err(rejected("missingMetadataPair")),
    }
}

// Native compilation may change or drop a port. Only the declaration embedded in
// the original ONNX can establish a mismatch independently of that backend.
pub(super) fn validate_profile_ports(
    bytes: &[u8],
    profile: &crate::profiles::Profile,
) -> Result<()> {
    let mut graph = None;
    fields(bytes, |number, data| {
        if number == 7 {
            graph = Some(data);
        }
        Ok(())
    })?;
    let Some(graph) = graph else {
        return Err(invalid());
    };
    let mut initializers = HashSet::new();
    let mut initializer_name = |tensor| {
        if let Some(name) = bytes_field(tensor, 8)? {
            initializers.insert(name);
        }
        Ok(())
    };
    fields(graph, |number, data| match number {
        5 => initializer_name(data),
        15 => {
            if let Some(values) = bytes_field(data, 1)? {
                initializer_name(values)?;
            }
            Ok(())
        }
        _ => Ok(()),
    })?;
    let mut inputs = HashSet::new();
    let mut outputs = HashSet::new();
    fields(graph, |number, data| {
        let (specs, seen) = match number {
            11 => (&profile.inputs, &mut inputs),
            12 => (&profile.outputs, &mut outputs),
            _ => return Ok(()),
        };
        let name = bytes_field(data, 1)?.ok_or_else(invalid)?;
        // ONNX can list stored weights among GraphProto inputs. The runtime
        // exposes them separately from the inputs supplied during inference.
        if number == 11 && initializers.contains(name) {
            return Ok(());
        }
        let spec = specs
            .iter()
            .find(|spec| spec.name.as_bytes() == name)
            .ok_or_else(port_mismatch)?;
        if !seen.insert(name) {
            return Err(invalid());
        }
        if let Some(ty) = bytes_field(data, 2)? {
            validate_port_type(ty, &spec.shape)?;
        }
        Ok(())
    })?;
    if inputs.len() != profile.inputs.len() || outputs.len() != profile.outputs.len() {
        return Err(port_mismatch());
    }
    Ok(())
}

fn bytes_field(bytes: &[u8], field: u64) -> Result<Option<&[u8]>> {
    let mut value = None;
    fields(bytes, |number, data| {
        if number == field {
            value = Some(data);
        }
        Ok(())
    })?;
    Ok(value)
}

fn validate_port_type(ty: &[u8], expected: &[usize]) -> Result<()> {
    let mut kind = None;
    fields(ty, |number, data| {
        if matches!(number, 1 | 4 | 5 | 7..=9) {
            kind = Some((number, data));
        }
        Ok(())
    })?;
    let Some((1, tensor)) = kind else {
        return if kind.is_some() {
            Err(port_mismatch())
        } else {
            Ok(())
        };
    };
    let mut dtype = None;
    let mut shape = None;
    wire_fields(tensor, |number, field| {
        match (number, field) {
            (1, Field::Varint(value)) => dtype = Some(value),
            (2, Field::Bytes(value)) => shape = Some(value),
            _ => {}
        }
        Ok(())
    })?;
    if dtype.is_some_and(|value| value != 1) {
        return Err(port_mismatch());
    }
    if let Some(shape) = shape {
        let mut expected = expected.iter();
        fields(shape, |number, dim| {
            if number == 1 {
                let size = *expected.next().ok_or_else(port_mismatch)?;
                let mut fixed = None;
                wire_fields(dim, |number, field| {
                    match (number, field) {
                        (1, Field::Varint(value)) => fixed = Some(value),
                        (2, Field::Bytes(_)) => fixed = None,
                        _ => {}
                    }
                    Ok(())
                })?;
                // Unspecified or symbolic dimensions still get checked against
                // the actual session I/O after backend shape inference.
                if fixed.is_some_and(|value| value != size as u64) {
                    return Err(port_mismatch());
                }
            }
            Ok(())
        })?;
        if expected.next().is_some() {
            return Err(port_mismatch());
        }
    }
    Ok(())
}

fn port_mismatch() -> Error {
    crate::profiles::configuration::rejected("tensorContractMismatch")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_wire_is_rejected() {
        assert!(validate_external(&[0xff; 20], None).is_err());
        assert!(validate_external(&[0x3a, 50, 1], None).is_err());
    }
    #[test]
    fn relative_model_name_uses_working_directory() {
        assert!(validate_external(&[], Some(Path::new("model.onnx"))).is_ok());
    }
    #[test]
    fn memory_external_weights_are_rejected() {
        let entry = b"\x0a\x08location\x12\x01x";
        let tensor = [vec![0x6a, entry.len() as u8], entry.to_vec()].concat();
        let graph = [vec![0x2a, tensor.len() as u8], tensor].concat();
        let model = [vec![0x3a, graph.len() as u8], graph].concat();
        assert_eq!(
            validate_external(&model, None).unwrap_err().0,
            "vision.externalDataUnsupported"
        );
    }
}
