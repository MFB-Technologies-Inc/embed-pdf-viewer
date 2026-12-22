//! Changes, snapshots and answers as JSON, each resource in base64, for a
//! relay, a server or a database (`core/src/sync/codec.ts`). Input may be
//! hostile, so a parse checks the shape, the limits and every resource
//! against its id before anything uses it, the cheapest checks first.
//!
//! The text is the text upstream's codec writes, byte for byte, both ways
//! (Review Focus 1): records are kept as the JSON they came in, and
//! [`json_text`] writes JSON as `JSON.stringify` does, numbers and the order
//! of an object's fields included.

use indexmap::IndexSet;
use serde_json::{Map, Value};

use super::answer_keys::answer_keys_of;
use super::key::is_sync_key;
use super::owner::is_sync_owner;
use super::revision::{MAX_SAFE_INTEGER, is_valid_sync_revision};
use super::types::{
    SYNC_ANSWER_FORMAT, SYNC_ANSWER_VERSION, SYNC_CHANGE_FORMAT, SYNC_CHANGE_VERSION, SyncAnswer,
    SyncBase, SyncChange, SyncKey, SyncRecord, SyncResources, SyncSnapshot,
};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::subtype::{ANNOTATION_SUBTYPES, AnnotationSubtype};
use crate::features::annotation::write::prepare::{DraftResources, assert_resources};
use crate::features::measure::derive::js_string;
use crate::features::transfer::annotation_bundle::ANNOTATION_RESOURCE_ROLES;
use crate::features::transfer::bundle::{is_resource_id, resource_id_of};
use crate::features::transfer::codec::{from_base64, to_base64};
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};

/// The limits a change, a snapshot or an answer is written and read under;
/// the bundles' otherwise (`SyncTransferOptions`).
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
            Self::Answer => {
                &["format", "version", "base", "submissionId", "records", "none", "resources"]
            }
        }
    }
}

/// Only snapshot JSON carries these fields. A server can build a
/// [`SyncSnapshot`] directly from its rows.
const SYNC_SNAPSHOT_FORMAT: &str = "embedpdf/sync-snapshot";
const SYNC_SNAPSHOT_VERSION: u32 = 1;

const RECORD_FIELDS: &[&str] = &["type", "key", "rev", "data", "owner", "resources"];
/// A resource's entry in the text besides its base64: its id, quotes and
/// separators.
const RESOURCE_ENTRY_CHARACTERS: u64 = 81;
/// The text's own keys and punctuation.
const ENVELOPE_CHARACTERS: u64 = 512;
const BASE_FIELDS: &[&str] = &["sha256", "sizeBytes", "layerSha256"];

/// Resource sizes by id, in the order the payload names them.
type Sizes = indexmap::IndexMap<String, u64>;

/// How much of an input [`assert_sync_input`] checks (`'manifest' |
/// 'envelope'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyncInputCheck {
    /// The whole transfer: checked and server imports.
    Manifest,
    /// Its envelope and limits only: a trusted client snapshot, whose
    /// records the planner decides one by one.
    Envelope,
}

/// Check a change or a snapshot before its resources are copied to the
/// worker (`assertSyncInput`). Checked and server imports validate the
/// whole transfer. A trusted client snapshot can already be in memory
/// without ever having been encoded: [`SyncInputCheck::Envelope`] keeps its
/// row and resource limits and lets the planner decide individual records.
///
/// `input` is the change or snapshot without its bytes, which are
/// `resources`: `None` when it has none. A change is an input with any of
/// `format`, `version` or `opId`, and must then be whole.
pub(crate) fn assert_sync_input(
    input: &Value,
    resources: Option<&SyncResources>,
    check: SyncInputCheck,
) -> Result<(), EngineError> {
    let Some(map) = input.as_object() else {
        return Err(invalid(Payload::Change, "it is not an object"));
    };
    if map.get("format").and_then(Value::as_str) == Some(SYNC_SNAPSHOT_FORMAT) {
        return Err(invalid(
            Payload::Snapshot,
            "use parseSyncSnapshot(text) before calling apply()",
        ));
    }
    let payload = if ["format", "version", "opId"].iter().any(|field| map.contains_key(*field)) {
        Payload::Change
    } else {
        Payload::Snapshot
    };
    assert_envelope(payload, input, resources.is_some())?;
    let empty = SyncResources::new();
    let sizes = sizes_of(resources.unwrap_or(&empty));
    if check == SyncInputCheck::Envelope {
        let Some(records) = map.get("records").and_then(Value::as_array) else {
            return Err(invalid(payload, "records is not a list"));
        };
        // A snapshot's manifest is not measured.
        let manifest = (payload == Payload::Change).then(|| rows_value(records, &[]));
        transfer_bytes(payload, records.len(), manifest.as_ref(), &sizes, &DEFAULT_BUNDLE_LIMITS)?;
        return Ok(());
    }
    assert_manifest(payload, input, &sizes, &DEFAULT_BUNDLE_LIMITS, None)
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

/// A snapshot as JSON without its bytes: `{ base, records }`.
fn snapshot_envelope(snapshot: &SyncSnapshot) -> Value {
    let mut map = Map::new();
    map.insert("base".into(), base_value(&snapshot.base));
    map.insert("records".into(), records_value(&snapshot.records));
    Value::Object(map)
}

/// An answer as JSON without its bytes: `{ format, version, base,
/// submissionId, records, none }`, the order [`parse_sync_answer`] gives.
fn answer_envelope(answer: &SyncAnswer) -> Value {
    let mut map = Map::new();
    map.insert("format".into(), Value::String(answer.format.clone()));
    map.insert("version".into(), Value::from(answer.version));
    map.insert("base".into(), base_value(&answer.base));
    map.insert("submissionId".into(), Value::String(answer.submission_id.clone()));
    map.insert("records".into(), records_value(&answer.records));
    map.insert("none".into(), Value::Array(answer.none.iter().map(SyncKey::to_value).collect()));
    Value::Object(map)
}

pub(crate) fn base_value(base: &SyncBase) -> Value {
    serde_json::to_value(base).unwrap_or(Value::Null)
}

fn records_value(records: &[SyncRecord]) -> Value {
    Value::Array(records.iter().map(|record| record.as_value().clone()).collect())
}

/// `{ records, none }`, the manifest a transfer's rows are measured as.
fn rows_value(records: &[Value], none: &[Value]) -> Value {
    let mut rows = Map::new();
    rows.insert("records".into(), Value::Array(records.to_vec()));
    rows.insert("none".into(), Value::Array(none.to_vec()));
    Value::Object(rows)
}

/// `value` with `resources` added as base64.
fn with_resources(mut value: Value, resources: &SyncResources) -> Value {
    if let Value::Object(map) = &mut value {
        map.insert("resources".into(), encode(resources));
    }
    value
}

/// The JSON of `change` (`stringifySyncChange`). Its shape and limits are
/// checked first, so no text is written that [`parse_sync_change`] refuses
/// for them.
pub fn stringify_sync_change(
    change: &SyncChange,
    options: SyncTransferOptions,
) -> Result<String, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let value = change_envelope(change);
    assert_envelope(Payload::Change, &value, true)?;
    assert_manifest(Payload::Change, &value, &sizes_of(&change.resources), &limits, None)?;
    Ok(json_text(&with_resources(value, &change.resources)))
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
    assert_manifest(Payload::Change, &value, &sizes, &limits, None)?;
    let resources = decode(Payload::Change, encoded_of(&value))?;
    Ok(SyncChange {
        format: SYNC_CHANGE_FORMAT.to_owned(),
        version: SYNC_CHANGE_VERSION,
        base: base_of(&value["base"]),
        op_id: value["opId"].as_str().unwrap_or_default().to_owned(),
        records: records_of(&value["records"]),
        resources,
    })
}

/// Split a snapshot into ordered, self-contained transfers for
/// [`stringify_sync_snapshot`] or apply (`splitSyncSnapshot`). Each part
/// holds the original records and bytes (upstream shares them; here each
/// part owns a copy). An empty snapshot gives one empty part. If one record
/// and its resources cannot fit, the call fails with `PayloadTooLarge`
/// before returning any parts.
pub fn split_sync_snapshot(
    snapshot: &SyncSnapshot,
    options: SyncTransferOptions,
) -> Result<Vec<SyncSnapshot>, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let envelope = snapshot_envelope(snapshot);
    assert_envelope(Payload::Snapshot, &envelope, true)?;
    assert_fields(Payload::Snapshot, &envelope)?;
    let sizes = sizes_of(&snapshot.resources);
    let mut named = IndexSet::new();
    let mut parts = Vec::new();
    let empty_bytes = manifest_bytes_of(&rows_value(&[], &[]));
    let mut records: Vec<SyncRecord> = Vec::new();
    let mut resources = SyncResources::new();
    let mut manifest = empty_bytes;
    let mut files = 0;
    let mut count = 0;

    for (index, record) in snapshot.records.iter().enumerate() {
        assert_record(Payload::Snapshot, record.as_value(), index, &sizes, &mut named)?;
        let ids: IndexSet<&str> = record
            .field("resources")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|roles| roles.values().filter_map(Value::as_str))
            .collect();
        let bytes = manifest_bytes_of(record.as_value());
        let mut additional = 0;
        let mut new_files = 0;
        for id in &ids {
            let size = sizes[*id];
            within_limit(Payload::Snapshot, &limits, "resourceBytes", size)?;
            if !resources.contains_key(*id) {
                additional += 1;
                new_files += size;
            }
        }
        // A nonempty array gains a comma as well as the new row.
        let next = manifest + 1 + bytes;
        if !records.is_empty()
            && (records.len() as u64 + 1 > limits.items
                || count + additional > limits.resources
                || next > limits.manifest_bytes
                || next + files + new_files > limits.bundle_bytes)
        {
            parts.push(SyncSnapshot {
                base: snapshot.base.clone(),
                records: std::mem::take(&mut records),
                resources: std::mem::take(&mut resources),
            });
            manifest = empty_bytes;
            files = 0;
            count = 0;
        }
        manifest += bytes + u64::from(!records.is_empty());
        records.push(record.clone());
        for id in ids {
            if resources.contains_key(id) {
                continue;
            }
            let held = snapshot.resources[id].clone();
            files += held.len() as u64;
            count += 1;
            resources.insert(id.to_owned(), held);
        }
        if records.len() == 1 {
            within_limit(Payload::Snapshot, &limits, "items", 1)?;
            within_limit(Payload::Snapshot, &limits, "resources", count)?;
            within_limit(Payload::Snapshot, &limits, "manifestBytes", manifest)?;
            within_limit(Payload::Snapshot, &limits, "bundleBytes", manifest + files)?;
        }
    }
    assert_named_resources(Payload::Snapshot, &sizes, &named)?;
    if records.is_empty() {
        transfer_bytes(Payload::Snapshot, 0, Some(&rows_value(&[], &[])), &sizes, &limits)?;
    }
    parts.push(SyncSnapshot { base: snapshot.base.clone(), records, resources });
    Ok(parts)
}

/// Encode a full snapshot or a server broadcast as versioned JSON with all
/// referenced bytes (`stringifySyncSnapshot`).
pub fn stringify_sync_snapshot(
    snapshot: &SyncSnapshot,
    options: SyncTransferOptions,
) -> Result<String, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let envelope = snapshot_envelope(snapshot);
    assert_envelope(Payload::Snapshot, &envelope, true)?;
    assert_manifest(Payload::Snapshot, &envelope, &sizes_of(&snapshot.resources), &limits, None)?;
    let mut map = Map::new();
    map.insert("format".into(), Value::String(SYNC_SNAPSHOT_FORMAT.to_owned()));
    map.insert("version".into(), Value::from(SYNC_SNAPSHOT_VERSION));
    map.insert("base".into(), envelope["base"].clone());
    map.insert("records".into(), envelope["records"].clone());
    map.insert("resources".into(), encode(&snapshot.resources));
    Ok(json_text(&Value::Object(map)))
}

/// Check the snapshot version, manifest, limits and resource hashes, then
/// return the rows for apply (`parseSyncSnapshot`).
pub fn parse_sync_snapshot(
    text: &str,
    options: SyncTransferOptions,
) -> Result<SyncSnapshot, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let (value, sizes) = read_text(Payload::Snapshot, text, &limits)?;
    assert_manifest(Payload::Snapshot, &value, &sizes, &limits, None)?;
    let resources = decode(Payload::Snapshot, encoded_of(&value))?;
    Ok(SyncSnapshot {
        base: base_of(&value["base"]),
        records: records_of(&value["records"]),
        resources,
    })
}

/// Check a direct answer (`assertSyncAnswer`). Only the matching
/// submission, `submitted`, can supply omitted bytes.
pub(crate) fn assert_sync_answer(
    answer: &SyncAnswer,
    limits: &BundleLimits,
    submitted: Option<&SyncResources>,
) -> Result<(), EngineError> {
    let value = answer_envelope(answer);
    assert_envelope(Payload::Answer, &value, true)?;
    assert_manifest(Payload::Answer, &value, &sizes_of(&answer.resources), limits, submitted)
}

/// The answer a request carries: `value` without its bytes, which are
/// `resources`, checked as [`assert_sync_answer`] checks it against the
/// bytes of the submission it answers, `submitted`.
pub fn sync_answer_of(
    value: &Value,
    resources: SyncResources,
    limits: &BundleLimits,
    submitted: Option<&SyncResources>,
) -> Result<SyncAnswer, EngineError> {
    assert_envelope(Payload::Answer, value, true)?;
    assert_manifest(Payload::Answer, value, &sizes_of(&resources), limits, submitted)?;
    let none = value["none"].as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(SyncAnswer {
        format: SYNC_ANSWER_FORMAT.to_owned(),
        version: SYNC_ANSWER_VERSION,
        base: base_of(&value["base"]),
        submission_id: value["submissionId"].as_str().unwrap_or_default().to_owned(),
        records: records_of(&value["records"]),
        none: none.iter().filter_map(SyncKey::from_value).collect(),
        resources,
    })
}

/// The JSON of `answer` (`stringifySyncAnswer`). Resources already in this
/// submission need not travel twice.
pub fn stringify_sync_answer(
    answer: &SyncAnswer,
    options: SyncTransferOptions,
) -> Result<String, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    assert_sync_answer(answer, &limits, None)?;
    Ok(json_text(&with_resources(answer_envelope(answer), &answer.resources)))
}

/// The answer a text holds (`parseSyncAnswer`): the envelope decoded and
/// the bytes it supplies verified. Settlement checks omitted bytes against
/// the submission.
pub fn parse_sync_answer(
    text: &str,
    options: SyncTransferOptions,
) -> Result<SyncAnswer, EngineError> {
    let limits = options.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let (value, sizes) = read_text(Payload::Answer, text, &limits)?;
    assert_manifest(Payload::Answer, &value, &sizes, &limits, None)?;
    let resources = decode(Payload::Answer, encoded_of(&value))?;
    let none = value["none"].as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(SyncAnswer {
        format: SYNC_ANSWER_FORMAT.to_owned(),
        version: SYNC_ANSWER_VERSION,
        base: base_of(&value["base"]),
        submission_id: value["submissionId"].as_str().unwrap_or_default().to_owned(),
        records: records_of(&value["records"]),
        none: none.iter().filter_map(SyncKey::from_value).collect(),
        resources,
    })
}

/// A base [`assert_base`] passed, as its fields read.
pub(crate) fn base_of(base: &Value) -> SyncBase {
    let text = |field: &str| base.get(field).and_then(Value::as_str).map(str::to_owned);
    SyncBase {
        sha256: text("sha256").unwrap_or_default(),
        size_bytes: base.get("sizeBytes").and_then(Value::as_f64).unwrap_or_default() as u64,
        layer_sha256: text("layerSha256"),
    }
}

pub(crate) fn records_of(value: &Value) -> Vec<SyncRecord> {
    value
        .as_array()
        .map(|records| records.iter().cloned().map(SyncRecord::from_value).collect())
        .unwrap_or_default()
}

/// The base64 resources of a payload [`read_text`] passed.
fn encoded_of(value: &Value) -> &Map<String, Value> {
    static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);
    value.get("resources").and_then(Value::as_object).unwrap_or(&EMPTY)
}

/// Parse the text once its length allows it, and size each resource from
/// its base64 (`readText`). A snapshot's header is checked and left out of
/// what it gives.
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
    // Upstream passes the parse error as `cause`, which its serialized error
    // leaves out (`EngineError.toJSON`): the error carries no detail.
    let mut value: Value = serde_json::from_str(text).map_err(|_| {
        EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("the text is not a sync {}", payload.as_str()),
        )
    })?;
    if payload == Payload::Snapshot {
        let Some(map) = value.as_object_mut() else {
            return Err(invalid(payload, "it is not an object"));
        };
        let format = map.shift_remove("format");
        let version = map.shift_remove("version");
        if format.as_ref().and_then(Value::as_str) != Some(SYNC_SNAPSHOT_FORMAT) {
            return Err(invalid(payload, "unknown format"));
        }
        assert_sync_version(payload.as_str(), SYNC_SNAPSHOT_VERSION, version.as_ref())?;
    }
    let has_resources = value.get("resources").is_some_and(Value::is_object);
    assert_envelope(payload, &value, has_resources)?;
    let mut sizes = Sizes::new();
    for (id, base64) in encoded_of(&value) {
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

/// Check this before reading any fields specific to a version of a stored
/// or transmitted value (`assertSyncVersion`). `payload` is `change`,
/// `answer`, `snapshot` or `checkpoint`; `received` is `None` when the
/// value has no version.
pub(crate) fn assert_sync_version(
    payload: &str,
    expected: u32,
    received: Option<&Value>,
) -> Result<(), EngineError> {
    // `Number.isSafeInteger(received)`.
    let Some(number) = received
        .and_then(Value::as_f64)
        .filter(|n| n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER)
    else {
        let error = EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("sync {payload}: missing or malformed version"),
        );
        return Err(if payload == "checkpoint" {
            error.with_details(serde_json::json!({ "reason": "invalid-checkpoint" }))
        } else {
            error
        });
    };
    if number == f64::from(expected) {
        return Ok(());
    }
    Err(EngineError::with_message(
        EngineErrorCode::InvalidArg,
        format!("sync {payload}: unsupported version {}", js_string(number)),
    )
    .with_details(serde_json::json!({
        "reason": "unsupported-version", "expected": expected, "received": number as i64,
    })))
}

/// The envelope, checked before any field specific to a version is read
/// (`assertEnvelope`): an object; a change's or an answer's format and
/// version; `resources` a record (`has_resources`, as the caller holds the
/// bytes); a change's operation id and an answer's submission id.
fn assert_envelope(
    payload: Payload,
    value: &Value,
    has_resources: bool,
) -> Result<(), EngineError> {
    let Some(map) = value.as_object() else {
        return Err(invalid(payload, "it is not an object"));
    };
    if payload != Payload::Snapshot {
        let (format, expected) = if payload == Payload::Change {
            (SYNC_CHANGE_FORMAT, SYNC_CHANGE_VERSION)
        } else {
            (SYNC_ANSWER_FORMAT, SYNC_ANSWER_VERSION)
        };
        if map.get("format").and_then(Value::as_str) != Some(format) {
            return Err(invalid(payload, "unknown format"));
        }
        assert_sync_version(payload.as_str(), expected, map.get("version"))?;
    }
    if !has_resources {
        return Err(invalid(payload, "missing resources"));
    }
    let is_id =
        |field: &str| map.get(field).and_then(Value::as_str).is_some_and(|id| !id.is_empty());
    if payload == Payload::Change && !is_id("opId") {
        return Err(invalid(payload, "missing operation id"));
    }
    if payload == Payload::Answer && !is_id("submissionId") {
        return Err(invalid(payload, "missing submission id"));
    }
    Ok(())
}

/// The limits of a transfer (`transferBytes`): its rows (`items`), its
/// resources, its manifest when measured (`manifest`; `None` counts it as
/// nothing), each resource and the whole. The bytes it holds.
fn transfer_bytes(
    payload: Payload,
    items: usize,
    manifest: Option<&Value>,
    sizes: &Sizes,
    limits: &BundleLimits,
) -> Result<u64, EngineError> {
    within_limit(payload, limits, "items", items as u64)?;
    within_limit(payload, limits, "resources", sizes.len() as u64)?;
    let mut bytes = manifest.map_or(0, manifest_bytes_of);
    within_limit(payload, limits, "manifestBytes", bytes)?;
    for size in sizes.values() {
        within_limit(payload, limits, "resourceBytes", *size)?;
        bytes += size;
    }
    within_limit(payload, limits, "bundleBytes", bytes)?;
    Ok(bytes)
}

/// Everything but the resources' bytes, given their sizes by id: the
/// fields, the limits, each record's shape, and that records and resources
/// name each other exactly (`assertManifest`). An answer may name bytes it
/// leaves out; with `submitted`, those must be in the submission and count
/// toward the limits.
fn assert_manifest(
    payload: Payload,
    value: &Value,
    sizes: &Sizes,
    limits: &BundleLimits,
    submitted: Option<&SyncResources>,
) -> Result<(), EngineError> {
    let (records, none) = assert_fields(payload, value)?;
    let manifest = if payload == Payload::Answer {
        // The envelope counts toward an answer's manifest.
        let mut map = Map::new();
        for field in ["format", "version", "base", "submissionId"] {
            if let Some(field_value) = value.get(field) {
                map.insert(field.into(), field_value.clone());
            }
        }
        map.insert("records".into(), Value::Array(records.to_vec()));
        map.insert("none".into(), Value::Array(none.to_vec()));
        Value::Object(map)
    } else {
        rows_value(records, none)
    };
    let mut bytes =
        transfer_bytes(payload, records.len() + none.len(), Some(&manifest), sizes, limits)?;

    let mut named = IndexSet::new();
    for (index, record) in records.iter().enumerate() {
        assert_record(payload, record, index, sizes, &mut named)?;
    }
    if payload == Payload::Answer {
        answer_keys_of(
            records.iter().map(|record| record.get("key")),
            none.iter().map(Some),
            None,
        )?;
        within_limit(payload, limits, "resources", named.len() as u64)?;
        if let Some(submitted) = submitted {
            // Verify the fully resolved size, counting each referenced
            // buffer once.
            for id in &named {
                if sizes.contains_key(id) {
                    continue;
                }
                let Some(held) = submitted.get(id) else {
                    return Err(invalid(
                        payload,
                        &format!("missing resource {id} in this submission"),
                    ));
                };
                within_limit(payload, limits, "resourceBytes", held.len() as u64)?;
                bytes += held.len() as u64;
            }
            within_limit(payload, limits, "bundleBytes", bytes)?;
        }
    }
    assert_named_resources(payload, sizes, &named)
}

/// `assertFields`: no field the payload doesn't have, a base, `records` a
/// list and an answer's `none` a list.
fn assert_fields(payload: Payload, value: &Value) -> Result<(&[Value], &[Value]), EngineError> {
    let Some(map) = value.as_object() else {
        return Err(invalid(payload, "it is not an object"));
    };
    if let Some(field) = map.keys().find(|field| !payload.fields().contains(&field.as_str())) {
        return Err(invalid(payload, &format!("it has an unknown field '{field}'")));
    }
    assert_base(payload, map.get("base"))?;
    let Some(records) = map.get("records").and_then(Value::as_array) else {
        return Err(invalid(payload, "records is not a list"));
    };
    let none = if payload == Payload::Answer {
        let Some(none) = map.get("none").and_then(Value::as_array) else {
            return Err(invalid(payload, "none is not a list"));
        };
        none.as_slice()
    } else {
        &[]
    };
    Ok((records, none))
}

/// `assertNamedResources`: each resource has an id and a record that names
/// it.
fn assert_named_resources(
    payload: Payload,
    sizes: &Sizes,
    named: &IndexSet<String>,
) -> Result<(), EngineError> {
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
fn assert_base(payload: Payload, base: Option<&Value>) -> Result<(), EngineError> {
    let is_hash =
        |value: &Value| value.as_str().is_some_and(|hex| hex.len() == 64 && is_lower_hex(hex));
    let valid = base.and_then(Value::as_object).is_some_and(|base| {
        base.keys().all(|field| BASE_FIELDS.contains(&field.as_str()))
            && base.get("sha256").is_some_and(is_hash)
            && base.get("sizeBytes").and_then(Value::as_f64).is_some_and(|size| {
                size.fract() == 0.0 && size.abs() <= MAX_SAFE_INTEGER && size >= 0.0
            })
            // The saved layer the file was opened with: left out, or a hash.
            && base.get("layerSha256").is_none_or(is_hash)
    });
    if valid {
        Ok(())
    } else {
        Err(invalid(payload, "its base is not a file version: { sha256, sizeBytes, layerSha256? }"))
    }
}

fn is_lower_hex(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A record's shape (`assertRecord`): the fields of a record, a key, a
/// revision of a number and a session, data that is an annotation or
/// `null`, an owner on a delete only, and resources by role that the payload
/// holds. An answer's record has a valid revision, may name bytes the
/// submission holds, and must be a row the server can confirm
/// ([`assert_sync_record_resources`]).
fn assert_record(
    payload: Payload,
    record: &Value,
    index: usize,
    sizes: &Sizes,
    named: &mut IndexSet<String>,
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
    let rev = record.get("rev");
    let rev_valid = rev.and_then(Value::as_object).is_some_and(|rev| {
        rev.keys().all(|field| field == "n" || field == "session")
            && rev.get("n").is_some_and(Value::is_number)
            && rev.get("session").is_some_and(Value::is_string)
    });
    if !rev_valid {
        return Err(invalid(payload, &format!("{place} has no revision: {{ n, session }}")));
    }
    if payload == Payload::Answer && !rev.is_some_and(is_valid_sync_revision) {
        return Err(invalid(payload, &format!("{place} has an invalid revision")));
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
        if payload != Payload::Answer && !sizes.contains_key(id) {
            return Err(invalid(
                payload,
                &format!("{place} names {id}, which the {} doesn't hold", payload.as_str()),
            ));
        }
        named.insert(id.to_owned());
    }
    if payload == Payload::Answer {
        assert_sync_record_resources(data, resources, payload.as_str(), &place)?;
    }
    Ok(())
}

/// The server must be able to return each submitted record as a confirmed
/// row (`assertSyncRecordResources`): a deletion names no resources, and
/// data is a kind this build writes, with the resources by role its create
/// takes. `payload` names the payload in a message, `place` the record.
pub(crate) fn assert_sync_record_resources(
    data: Option<&Value>,
    resources: &Map<String, Value>,
    payload: &str,
    place: &str,
) -> Result<(), EngineError> {
    if !data.is_some_and(is_truthy) {
        if !resources.is_empty() {
            return Err(invalid_in(payload, &format!("{place} is a deletion with resources")));
        }
        return Ok(());
    }
    let subtype = data
        .and_then(|data| data.get("subtype"))
        .and_then(Value::as_str)
        .and_then(|text| ANNOTATION_SUBTYPES.into_iter().find(|kind| kind.as_str() == text))
        .filter(|kind| !matches!(kind, AnnotationSubtype::Unsupported | AnnotationSubtype::Widget));
    let Some(subtype) = subtype else {
        return Err(invalid_in(payload, &format!("{place} has an unsupported kind")));
    };
    // Presence is all `assertAnnotationResources` reads of a role.
    let present = |role: &str| resources.contains_key(role).then_some(&[][..]);
    let given = DraftResources { appearance: present("appearance"), file: present("file") };
    assert_resources(subtype, &given, true)
}

/// A value JavaScript reads as true: anything but `null`, `false`, `0` and
/// `""`.
fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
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

/// `sizesOf`. Upstream refuses a resource that is not bytes; a
/// [`SyncResources`] holds nothing else.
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
    invalid_in(payload.as_str(), message)
}

fn invalid_in(payload: &str, message: &str) -> EngineError {
    EngineError::with_message(EngineErrorCode::InvalidArg, format!("sync {payload}: {message}"))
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
