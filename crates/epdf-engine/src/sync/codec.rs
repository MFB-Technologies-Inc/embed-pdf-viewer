//! Changes and answers as JSON, each resource in base64, for a relay, a
//! server or a database (`core/src/sync/codec.ts`). Input may be hostile, so
//! a parse checks the shape, the limits and every resource against its id
//! before anything uses it, the cheapest checks first.
//!
//! The text is the text upstream's codec writes, byte for byte, both ways
//! (Review Focus 1): records are kept as the JSON they came in, and
//! [`json_text`] writes JSON as `JSON.stringify` does, numbers and the order
//! of an object's fields included.

use serde_json::{Map, Value};

use super::key::is_sync_key;
use super::owner::is_sync_owner;
use super::types::{
    SYNC_ANSWER_FORMAT, SYNC_ANSWER_VERSION, SYNC_CHANGE_FORMAT, SYNC_CHANGE_VERSION, SyncAnswer,
    SyncBase, SyncChange, SyncKey, SyncRecord, SyncResources,
};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::measure::derive::js_string;
use crate::features::transfer::annotation_bundle::ANNOTATION_RESOURCE_ROLES;
use crate::features::transfer::bundle::{is_resource_id, resource_id_of};
use crate::features::transfer::codec::{from_base64, to_base64};
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};

/// The limits a change or an answer is written and read under; the
/// bundles' otherwise (`SyncTransferOptions`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SyncTransferOptions {
    pub limits: Option<BundleLimits>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Payload {
    Change,
    Answer,
    Snapshot,
}

impl Payload {
    fn as_str(self) -> &'static str {
        match self {
            Self::Change => "change",
            Self::Answer => "answer",
            Self::Snapshot => "snapshot",
        }
    }

    fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Change => &["format", "version", "base", "opId", "records", "resources"],
            Self::Snapshot => &["base", "records", "resources"],
            Self::Answer => &["records", "none", "resources"],
        }
    }
}

const RECORD_FIELDS: &[&str] = &["type", "key", "rev", "data", "owner", "resources"];
/// A resource's entry in the text besides its base64: its id, quotes and
/// separators.
const RESOURCE_ENTRY_CHARACTERS: u64 = 81;
/// The text's own keys and punctuation.
const ENVELOPE_CHARACTERS: u64 = 512;
const BASE_FIELDS: &[&str] = &["sha256", "sizeBytes", "layerSha256"];

/// Resource sizes by id, in the order the payload names them.
type Sizes = indexmap::IndexMap<String, u64>;

/// Check an author's change or snapshot before its resources are copied to
/// the worker (`assertSyncInput`). `input` is the change or snapshot without
/// its bytes, which are `resources`: `None` when it has none. A change is an
/// input with any of `format`, `version` or `opId`, and must then be whole.
pub(crate) fn assert_sync_input(
    input: &Value,
    resources: Option<&SyncResources>,
) -> Result<(), EngineError> {
    let (Some(map), Some(resources)) = (input.as_object(), resources) else {
        return Err(invalid(Payload::Change, "missing resources"));
    };
    let payload = if ["format", "version", "opId"].iter().any(|field| map.contains_key(*field)) {
        Payload::Change
    } else {
        Payload::Snapshot
    };
    assert_manifest(payload, input, &sizes_of(resources), &DEFAULT_BUNDLE_LIMITS)
}

/// A change as JSON without its bytes: `{ format, version, base, opId,
/// records }`.
pub(crate) fn change_envelope(change: &SyncChange) -> Value {
    let mut map = Map::new();
    map.insert("format".into(), Value::String(change.format.clone()));
    map.insert("version".into(), Value::from(change.version));
    map.insert("base".into(), base_value(&change.base));
    map.insert("opId".into(), Value::String(change.op_id.clone()));
    map.insert("records".into(), records_value(&change.records));
    Value::Object(map)
}

fn base_value(base: &SyncBase) -> Value {
    serde_json::to_value(base).unwrap_or(Value::Null)
}

fn records_value(records: &[SyncRecord]) -> Value {
    Value::Array(records.iter().map(|record| record.as_value().clone()).collect())
}

/// The JSON of `change` (`stringifySyncChange`). Its shape and limits are
/// checked first, so no text is written that [`parse_sync_change`] refuses
/// for them.
pub fn stringify_sync_change(
    change: &SyncChange,
    options: SyncTransferOptions,
) -> Result<String, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let mut value = change_envelope(change);
    assert_manifest(Payload::Change, &value, &sizes_of(&change.resources), &limits)?;
    if let Value::Object(map) = &mut value {
        map.insert("resources".into(), encode(&change.resources));
    }
    Ok(json_text(&value))
}

/// The change a text holds, checked whole (`parseSyncChange`): `InvalidArg`
/// for anything that isn't a change of this format and version, a record of
/// the wrong shape, a resource that doesn't match its id, a record naming a
/// resource that isn't there, or a resource no record names;
/// `PayloadTooLarge` past a limit, before anything is decoded. A record's
/// revision and data are checked when it is applied.
pub fn parse_sync_change(
    text: &str,
    options: SyncTransferOptions,
) -> Result<SyncChange, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let (value, sizes) = read_text(Payload::Change, text, &limits)?;
    assert_manifest(Payload::Change, &value, &sizes, &limits)?;
    let encoded = value.get("resources").and_then(Value::as_object).cloned().unwrap_or_default();
    let resources = decode(Payload::Change, &encoded)?;
    let field = |name: &str| value.get(name).cloned().unwrap_or(Value::Null);
    let base = base_of(&field("base"));
    Ok(SyncChange {
        format: SYNC_CHANGE_FORMAT.to_owned(),
        version: SYNC_CHANGE_VERSION,
        base,
        op_id: field("opId").as_str().unwrap_or_default().to_owned(),
        records: records_of(&field("records")),
        resources,
    })
}

/// A base [`assert_base`] passed, as its fields read.
fn base_of(base: &Value) -> SyncBase {
    let text = |field: &str| base.get(field).and_then(Value::as_str).map(str::to_owned);
    SyncBase {
        sha256: text("sha256").unwrap_or_default(),
        size_bytes: base.get("sizeBytes").and_then(Value::as_f64).unwrap_or_default() as u64,
        layer_sha256: text("layerSha256"),
    }
}

fn records_of(value: &Value) -> Vec<SyncRecord> {
    value
        .as_array()
        .map(|records| records.iter().cloned().map(SyncRecord::from_value).collect())
        .unwrap_or_default()
}

/// The JSON of `answer`, as a server written in JavaScript gives it
/// (`stringifySyncAnswer`).
pub fn stringify_sync_answer(
    answer: &SyncAnswer,
    options: SyncTransferOptions,
) -> Result<String, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let resources = &answer.resources;
    let mut map = Map::new();
    map.insert("records".into(), records_value(&answer.records));
    map.insert("none".into(), Value::Array(answer.none.iter().map(SyncKey::to_value).collect()));
    map.insert("resources".into(), Value::Object(Map::new()));
    let mut value = Value::Object(map);
    assert_manifest(Payload::Answer, &value, &sizes_of(resources), &limits)?;
    if let Value::Object(map) = &mut value {
        map.insert("resources".into(), encode(resources));
    }
    Ok(json_text(&value))
}

/// The answer a text holds, checked as [`parse_sync_change`] checks a change
/// (`parseSyncAnswer`): `{ records, none, resources? }`, every key in `none`
/// a key.
pub fn parse_sync_answer(
    text: &str,
    options: SyncTransferOptions,
) -> Result<SyncAnswer, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let (value, sizes) = read_text(Payload::Answer, text, &limits)?;
    assert_manifest(Payload::Answer, &value, &sizes, &limits)?;
    let encoded = match value.get("resources") {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    };
    let resources = decode(Payload::Answer, &encoded)?;
    let none = value
        .get("none")
        .and_then(Value::as_array)
        .map(|keys| keys.iter().filter_map(SyncKey::from_value).collect())
        .unwrap_or_default();
    // Until answers are written with their envelope, what the text carries
    // is taken as it is, and what it leaves out reads as this format on a
    // base nothing names.
    let base = value
        .get("base")
        .and_then(|base| serde_json::from_value(base.clone()).ok())
        .unwrap_or(SyncBase { sha256: String::new(), size_bytes: 0, layer_sha256: None });
    Ok(SyncAnswer {
        format: value
            .get("format")
            .and_then(Value::as_str)
            .unwrap_or(SYNC_ANSWER_FORMAT)
            .to_owned(),
        version: value
            .get("version")
            .and_then(Value::as_u64)
            .and_then(|version| u32::try_from(version).ok())
            .unwrap_or(SYNC_ANSWER_VERSION),
        base,
        submission_id: value
            .get("submissionId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        records: records_of(value.get("records").unwrap_or(&Value::Null)),
        none,
        resources,
    })
}

/// Parse the text once its length allows it, and size each resource from
/// its base64 (`readText`).
fn read_text(
    payload: Payload,
    text: &str,
    limits: &BundleLimits,
) -> Result<(Value, Sizes), EngineError> {
    let max_length = (limits.bundle_bytes * 4).div_ceil(3)
        + limits.resources * RESOURCE_ENTRY_CHARACTERS
        + ENVELOPE_CHARACTERS;
    // `text.length`: UTF-16 code units, as JavaScript counts them.
    let length = text.encode_utf16().count() as u64;
    if length > max_length {
        return Err(EngineError::with_message(
            EngineErrorCode::PayloadTooLarge,
            format!(
                "the sync {} is {length} characters, more than one within {} bytes can be",
                payload.as_str(),
                limits.bundle_bytes
            ),
        )
        .with_details(serde_json::json!({
            "limit": "bundleBytes", "max": limits.bundle_bytes, "fileLength": length,
        })));
    }
    let value: Value = serde_json::from_str(text).map_err(|error| {
        EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("the text is not a sync {}", payload.as_str()),
        )
        .with_details(serde_json::json!({ "cause": error.to_string() }))
    })?;
    let Some(map) = value.as_object() else {
        return Err(invalid(payload, "it is not an object"));
    };
    // `value.resources ?? (payload === 'answer' ? {} : undefined)`.
    let empty = Map::new();
    let encoded = match map.get("resources") {
        None | Some(Value::Null) if payload == Payload::Answer => &empty,
        Some(Value::Object(encoded)) => encoded,
        _ => return Err(invalid(payload, "it has no resources")),
    };
    let mut sizes = Sizes::new();
    for (id, base64) in encoded {
        let Some(size) = base64.as_str().and_then(decoded_length_of) else {
            return Err(invalid(payload, &format!("resource {id} is not base64")));
        };
        sizes.insert(id.clone(), size);
    }
    Ok((value, sizes))
}

/// `decodedLengthOf`, over UTF-16 code units as JavaScript counts a
/// string's length.
fn decoded_length_of(encoded: &str) -> Option<u64> {
    let end = encoded.trim_end_matches('=').encode_utf16().count() as u64;
    (end % 4 != 1).then_some(end * 3 / 4)
}

/// Everything but the resources' bytes, given their sizes by id: the
/// envelope, the limits, each record's shape, and that records and
/// resources name each other exactly (`assertManifest`).
fn assert_manifest(
    payload: Payload,
    value: &Value,
    sizes: &Sizes,
    limits: &BundleLimits,
) -> Result<(), EngineError> {
    let Some(map) = value.as_object() else {
        return Err(invalid(payload, "it is not an object"));
    };
    if let Some(field) = map.keys().find(|field| !payload.fields().contains(&field.as_str())) {
        return Err(invalid(payload, &format!("it has an unknown field '{field}'")));
    }
    if payload == Payload::Change {
        if map.get("format").and_then(Value::as_str) != Some(SYNC_CHANGE_FORMAT) {
            return Err(invalid(
                payload,
                &format!("unknown format {}", stringified(map.get("format"))),
            ));
        }
        if map.get("version").and_then(Value::as_f64) != Some(f64::from(SYNC_CHANGE_VERSION)) {
            return Err(invalid(
                payload,
                &format!("unknown version {}", stringified(map.get("version"))),
            ));
        }
        if map.get("opId").and_then(Value::as_str).is_none_or(str::is_empty) {
            return Err(invalid(payload, "its opId is not a string"));
        }
    }
    if payload != Payload::Answer {
        assert_base(map.get("base"))?;
    }
    let Some(records) = map.get("records").and_then(Value::as_array) else {
        return Err(invalid(payload, "records is not a list"));
    };
    let no_keys = Vec::new();
    let none = if payload == Payload::Answer {
        let Some(none) = map.get("none").and_then(Value::as_array) else {
            return Err(invalid(payload, "none is not a list"));
        };
        none
    } else {
        &no_keys
    };

    within_limit(payload, limits, "items", (records.len() + none.len()) as u64)?;
    within_limit(payload, limits, "resources", sizes.len() as u64)?;
    let mut rows = Map::new();
    rows.insert("records".into(), Value::Array(records.clone()));
    rows.insert("none".into(), Value::Array(none.clone()));
    let mut bytes = json_text(&Value::Object(rows)).len() as u64;
    within_limit(payload, limits, "manifestBytes", bytes)?;
    for size in sizes.values() {
        within_limit(payload, limits, "resourceBytes", *size)?;
        bytes += size;
    }
    within_limit(payload, limits, "bundleBytes", bytes)?;

    let mut named = std::collections::HashSet::new();
    for (index, record) in records.iter().enumerate() {
        assert_record(payload, record, index, sizes, &mut named)?;
    }
    for (index, key) in none.iter().enumerate() {
        if !is_sync_key(key) {
            return Err(invalid(payload, &format!("none {index} is not a key")));
        }
    }
    for id in sizes.keys() {
        if !is_resource_id(id) {
            return Err(invalid(
                payload,
                &format!("{} is not a resource id", json_text(&Value::String(id.clone()))),
            ));
        }
        if !named.contains(id) {
            return Err(invalid(payload, &format!("resource {id} is named by no record")));
        }
    }
    Ok(())
}

/// `assertBase`: `{ sha256, sizeBytes, layerSha256? }`.
fn assert_base(base: Option<&Value>) -> Result<(), EngineError> {
    let is_hash =
        |value: &Value| value.as_str().is_some_and(|hex| hex.len() == 64 && is_lower_hex(hex));
    let valid = base.and_then(Value::as_object).is_some_and(|base| {
        base.keys().all(|field| BASE_FIELDS.contains(&field.as_str()))
            && base.get("sha256").is_some_and(is_hash)
            && base.get("sizeBytes").and_then(Value::as_f64).is_some_and(|size| {
                size.fract() == 0.0 && size.abs() <= super::revision::MAX_SAFE_INTEGER && size >= 0.0
            })
            // The saved layer the file was opened with: left out, or a hash.
            && base.get("layerSha256").is_none_or(is_hash)
    });
    if valid {
        Ok(())
    } else {
        Err(invalid(
            Payload::Change,
            "its base is not a file version: { sha256, sizeBytes, layerSha256? }",
        ))
    }
}

fn is_lower_hex(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A record's shape (`assertRecord`): the fields of a record, a key, a
/// revision of a number and a session, data that is an annotation or
/// `null`, an owner on a delete only, and resources by role that the payload
/// holds.
fn assert_record(
    payload: Payload,
    record: &Value,
    index: usize,
    sizes: &Sizes,
    named: &mut std::collections::HashSet<String>,
) -> Result<(), EngineError> {
    let place = format!("record {index}");
    let Some(record) = record.as_object() else {
        return Err(invalid(payload, &format!("{place} is not an object")));
    };
    if let Some(field) = record.keys().find(|field| !RECORD_FIELDS.contains(&field.as_str())) {
        return Err(invalid(payload, &format!("{place} has an unknown field '{field}'")));
    }
    if record.get("type").and_then(Value::as_str) != Some("annotation") {
        return Err(invalid(
            payload,
            &format!("{place} is of an unknown type {}", stringified(record.get("type"))),
        ));
    }
    if !record.get("key").is_some_and(is_sync_key) {
        return Err(invalid(payload, &format!("{place} has no key")));
    }
    let rev_valid = record.get("rev").and_then(Value::as_object).is_some_and(|rev| {
        rev.keys().all(|field| field == "n" || field == "session")
            && rev.get("n").is_some_and(Value::is_number)
            && rev.get("session").is_some_and(Value::is_string)
    });
    if !rev_valid {
        return Err(invalid(payload, &format!("{place} has no revision: {{ n, session }}")));
    }
    let data = record.get("data");
    let is_null = data.is_some_and(Value::is_null);
    if !is_null
        && !data
            .and_then(Value::as_object)
            .is_some_and(|data| data.get("subtype").is_some_and(Value::is_string))
    {
        return Err(invalid(payload, &format!("{place} has data that is no annotation")));
    }
    if let Some(owner) = record.get("owner") {
        if !is_null {
            return Err(invalid(
                payload,
                &format!("{place} has an owner, which only a delete has"),
            ));
        }
        if !is_sync_owner(owner) {
            return Err(invalid(
                payload,
                &format!(
                    "{place} has an owner that is not {{ author, userId, createdBy, groupId }}"
                ),
            ));
        }
    }
    let Some(resources) = record.get("resources").and_then(Value::as_object) else {
        return Err(invalid(payload, &format!("{place} has no resources")));
    };
    for (role, id) in resources {
        if !ANNOTATION_RESOURCE_ROLES.contains(&role.as_str()) {
            return Err(invalid(
                payload,
                &format!("{place} names an unknown resource role '{role}'"),
            ));
        }
        let Some(id) = id.as_str().filter(|id| is_resource_id(id)) else {
            return Err(invalid(
                payload,
                &format!("{place} names {}, which is not a resource id", json_text(id)),
            ));
        };
        if !sizes.contains_key(id) {
            return Err(invalid(
                payload,
                &format!("{place} names {id}, which the {} doesn't hold", payload.as_str()),
            ));
        }
        named.insert(id.to_owned());
    }
    Ok(())
}

/// Decode each resource and check it against its id (`decode`).
fn decode(payload: Payload, encoded: &Map<String, Value>) -> Result<SyncResources, EngineError> {
    let mut resources = SyncResources::new();
    for (id, base64) in encoded {
        let Some(bytes) = base64.as_str().and_then(from_base64) else {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                format!("sync {}: resource {id} is not base64", payload.as_str()),
            ));
        };
        if resource_id_of(&bytes)? != *id {
            return Err(invalid(payload, &format!("resource {id} doesn't match its id")));
        }
        resources.insert(id.clone(), bytes);
    }
    Ok(resources)
}

fn encode(resources: &SyncResources) -> Value {
    Value::Object(
        resources.iter().map(|(id, bytes)| (id.clone(), Value::String(to_base64(bytes)))).collect(),
    )
}

fn sizes_of(resources: &SyncResources) -> Sizes {
    resources.iter().map(|(id, bytes)| (id.clone(), bytes.len() as u64)).collect()
}

/// Refuse `value` past the limit named `limit`, as a bundle past it is
/// refused (`withinLimit`).
fn within_limit(
    payload: Payload,
    limits: &BundleLimits,
    limit: &str,
    value: u64,
) -> Result<(), EngineError> {
    let max = match limit {
        "items" => limits.items,
        "resources" => limits.resources,
        "manifestBytes" => limits.manifest_bytes,
        "resourceBytes" => limits.resource_bytes,
        _ => limits.bundle_bytes,
    };
    if value <= max {
        return Ok(());
    }
    Err(EngineError::with_message(
        EngineErrorCode::PayloadTooLarge,
        format!("the sync {} is past its {limit} limit: {value} > {max}", payload.as_str()),
    )
    .with_details(serde_json::json!({ "limit": limit, "max": max, "value": value })))
}

fn invalid(payload: Payload, message: &str) -> EngineError {
    EngineError::with_message(
        EngineErrorCode::InvalidArg,
        format!("sync {}: {message}", payload.as_str()),
    )
}

/// `JSON.stringify(value)` of a field that may be absent: `undefined` then.
fn stringified(value: Option<&Value>) -> String {
    value.map_or_else(|| "undefined".to_owned(), json_text)
}

/// `JSON.stringify(value)`: what JavaScript writes for the value
/// `JSON.parse` would make of this JSON.
///
/// Three things differ from `serde_json`'s writer. A number is written as
/// `String(n)` writes the double it is (`1`, `0.1`, `1e+21`), never `1.0`.
/// An object's fields whose names are array indices come first, in
/// ascending order, as a JavaScript object orders them; the others keep
/// their order. And a string escapes what `JSON.stringify` escapes: `"`,
/// `\` and the control characters, nothing else.
pub(crate) fn json_text(value: &Value) -> String {
    let mut out = String::new();
    write_json(&mut out, value);
    out
}

fn write_json(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => match number.as_f64() {
            Some(n) if n.is_finite() => out.push_str(&js_string(n)),
            _ => out.push_str("null"),
        },
        Value::String(text) => write_string(out, text),
        Value::Array(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                write_json(out, item);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            let mut indices: Vec<(u32, &String)> =
                map.keys().filter_map(|key| array_index(key).map(|index| (index, key))).collect();
            indices.sort_unstable();
            let ordered = indices
                .iter()
                .map(|(_, key)| *key)
                .chain(map.keys().filter(|key| array_index(key).is_none()));
            for (at, key) in ordered.enumerate() {
                if at > 0 {
                    out.push(',');
                }
                write_string(out, key);
                out.push(':');
                write_json(out, &map[key.as_str()]);
            }
            out.push('}');
        }
    }
}

/// A canonical array index, `0` to `2^32 - 2`: the names a JavaScript
/// object lists first.
fn array_index(key: &str) -> Option<u32> {
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if key.len() > 1 && key.starts_with('0') {
        return None;
    }
    key.parse::<u32>().ok().filter(|index| *index != u32::MAX)
}

fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The UTF-8 bytes of `value` as JSON (`manifestBytesOf`).
pub(crate) fn manifest_bytes_of(value: &Value) -> u64 {
    json_text(value).len() as u64
}
