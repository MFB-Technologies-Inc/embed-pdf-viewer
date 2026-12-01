//! What the recorded change vectors (`vectors/changes/*.json`) share
//! between their runners: the masks the generator applies, the worker's
//! payload as the `Host` answers it, the members only the `Host` adds, the
//! difference report, and bytes as `{ "$hex" }` sent as payloads.
//! `tests/change_ops.rs` and `tests/signing_flow.rs` replay through them.

use serde_json::{Map, Value, json};

/// The distinct made-up names in `value`, before they are masked.
pub fn distinct_uuids(value: &Value, found: &mut std::collections::BTreeSet<String>) {
    match value {
        Value::String(s) if is_uuid_v7(s) => {
            found.insert(s.clone());
        }
        Value::Array(items) => items.iter().for_each(|v| distinct_uuids(v, found)),
        Value::Object(fields) => fields.values().for_each(|v| distinct_uuids(v, found)),
        _ => {}
    }
}

/// An event the `Host` published, as `changeEvents` reads it: without the
/// `origin` the host stamps on it.
pub fn event_init(event: &Value) -> Value {
    let mut event = event.clone();
    if let Some(fields) = event.as_object_mut() {
        fields.remove("origin");
    }
    event
}

pub fn is_uuid_v7(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && [8, 13, 18, 23].iter().all(|&i| b[i] == b'-')
        && b.iter().enumerate().all(|(i, c)| {
            [8, 13, 18, 23].contains(&i) || c.is_ascii_digit() || (b'a'..=b'f').contains(c)
        })
        && b[14] == b'7'
        && matches!(b[19], b'8' | b'9' | b'a' | b'b')
}

/// An ISO 8601 timestamp from 2025 on, which only the clock writes here.
pub fn is_clock_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    let shaped = b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[..4].iter().all(u8::is_ascii_digit);
    shaped && s[..4].parse::<u32>().is_ok_and(|year| year >= 2025)
}

pub fn mask(value: &Value) -> Value {
    match value {
        Value::String(s) if is_uuid_v7(s) => json!("<uuid>"),
        Value::String(s) if is_clock_timestamp(s) => json!("<now>"),
        Value::Array(items) => Value::Array(items.iter().map(mask).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| match k.as_str() {
                    "jobId" => (k.clone(), json!("<job>")),
                    "docId" => (k.clone(), json!("<doc>")),
                    _ => (k.clone(), mask(v)),
                })
                .collect(),
        ),
        _ => value.clone(),
    }
}

/// The worker's payload as the `Host` answers it: without its `tag`, and a
/// read whose one field is its `snapshot` or `list` as that value, when the
/// `Host` answers the value itself (`pages.list`, `annotations.list`).
pub fn expected_result(resolve: &Value, actual: &Value) -> Value {
    let mut payload: Map<String, Value> = resolve.as_object().cloned().unwrap_or_default();
    payload.remove("tag");
    for wrapper in ["snapshot", "list"] {
        if payload.len() == 1 && payload.contains_key(wrapper) && actual.get(wrapper).is_none() {
            return payload.remove(wrapper).unwrap();
        }
    }
    Value::Object(payload)
}

/// What the `Host` adds to `document.apply`'s answer beside the worker's
/// payload: the events it publishes and the mutation sequence, the events
/// envelope this port keeps (not part of the TypeScript worker's answer). A
/// single verb (`forms.createField`, `forms.updateField`) carries its one
/// event as `event`.
pub const HOST_ONLY: [&str; 3] = ["events", "event", "mutationSequence"];

/// The paths where `actual` and `expected` differ, up to `limit`.
pub fn differences(
    actual: &Value,
    expected: &Value,
    at: &str,
    out: &mut Vec<String>,
    limit: usize,
) {
    if out.len() >= limit || actual == expected {
        return;
    }
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            for key in a.keys().chain(e.keys().filter(|k| !a.contains_key(*k))) {
                let path = format!("{at}/{key}");
                match (a.get(key), e.get(key)) {
                    (Some(x), Some(y)) => differences(x, y, &path, out, limit),
                    (Some(x), None) => out.push(format!("{path}: only in Rust: {x}")),
                    (None, Some(y)) => out.push(format!("{path}: missing, expected {y}")),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(a), Value::Array(e)) if a.len() == e.len() => {
            for (i, (x, y)) in a.iter().zip(e).enumerate() {
                differences(x, y, &format!("{at}/{i}"), out, limit);
            }
        }
        _ => out.push(format!("{at}: {actual} expected {expected}")),
    }
}

pub fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

/// `recorded` with each `{ "$hex": ... }` in it as a payload the request
/// names `{ "payload": n }`, as `wirePack`'s transfer list sends bytes.
pub fn with_payloads(recorded: &Value) -> (Value, Vec<Vec<u8>>) {
    fn walk(value: &mut Value, payloads: &mut Vec<Vec<u8>>) {
        match value {
            Value::Object(map) if map.len() == 1 && map.contains_key("$hex") => {
                let bytes = unhex(map["$hex"].as_str().expect("hex"));
                *value = json!({ "payload": payloads.len() });
                payloads.push(bytes);
            }
            Value::Object(map) => map.values_mut().for_each(|v| walk(v, payloads)),
            Value::Array(items) => items.iter_mut().for_each(|v| walk(v, payloads)),
            _ => {}
        }
    }
    let mut request = recorded.clone();
    let mut payloads = Vec::new();
    walk(&mut request, &mut payloads);
    (request, payloads)
}
