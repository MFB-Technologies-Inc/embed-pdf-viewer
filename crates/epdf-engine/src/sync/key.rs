//! The one string form of a key (`core/src/sync/key.ts`).
//!
//! `{ kind: 'named', page: 3, name: 'abc' }` is `named:3:abc`;
//! `{ kind: 'base', ref: { page: 3, objectNumber: 42 } }` is `base:3:obj:42`;
//! `{ kind: 'base', ref: { page: 3, baseIndex: 2 } }` is `base:3:base:2`.
//! The page is its object number. A name is the rest of the string, so it
//! may hold any character, a colon included.
//!
//! Numbers are read as JavaScript's `Number.isInteger` reads them, within
//! the `u32` an object number is in this engine: a page or annotation number
//! past it names nothing a file can hold, and is no key here (CU-C5-D1).

use serde_json::{Map, Value};

use super::types::SyncKey;
use crate::identity::{AnnotationRef, PageObjectNumber, PageRef};

/// The one string form of `key`, what an app indexes its rows by
/// (`encodeSyncKey`).
///
/// A base key names its annotation by object number or base index; the
/// other two kinds of [`AnnotationRef`] never reach a key (the wire refuses
/// them), and are written as [`AnnotationRef::key`] writes them, which
/// [`decode_sync_key`] refuses.
pub fn encode_sync_key(key: &SyncKey) -> String {
    match key {
        SyncKey::Named { page, name } => format!("named:{}:{name}", page.object_number()),
        SyncKey::Base { annotation_ref } => {
            format!("base:{}:{}", annotation_ref.page(), encode_annot_key(annotation_ref))
        }
    }
}

/// `encodeAnnotKey`: `obj:<n>` or `base:<i>`.
fn encode_annot_key(reference: &AnnotationRef) -> String {
    match reference {
        AnnotationRef::ObjectNumber { annot, .. } => format!("obj:{annot}"),
        AnnotationRef::BaseIndex { base_index, .. } => format!("base:{base_index}"),
        other => other.key(),
    }
}

/// The key `text` is the string form of, or `None` when it is none
/// (`decodeSyncKey`).
pub fn decode_sync_key(text: &str) -> Option<SyncKey> {
    let kind_end = text.find(':')?;
    let page_end = kind_end + 1 + text[kind_end + 1..].find(':')?;
    let page = page_of(&text[kind_end + 1..page_end])?;
    let rest = &text[page_end + 1..];
    match &text[..kind_end] {
        "named" => Some(SyncKey::Named { page, name: rest.to_owned() }),
        "base" => {
            decode_annot_key(page, rest).map(|annotation_ref| SyncKey::Base { annotation_ref })
        }
        _ => None,
    }
}

/// `decodeAnnotKey`.
fn decode_annot_key(page: PageRef, key: &str) -> Option<AnnotationRef> {
    let page = page.object_number();
    if let Some(annot) = key.strip_prefix("obj:").and_then(|rest| canonical_whole(rest, 1)) {
        return Some(AnnotationRef::ObjectNumber { page, annot });
    }
    let base_index = key.strip_prefix("base:").and_then(|rest| canonical_whole(rest, 0))?;
    Some(AnnotationRef::BaseIndex { page, base_index })
}

/// A whole number written as `String(n)` writes it, from `min`:
/// `Number.parseInt(text, 10)` with `String(n) === text`.
fn canonical_whole(text: &str, min: u32) -> Option<u32> {
    let canonical = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    if !canonical {
        return None;
    }
    text.parse::<u32>().ok().filter(|n| *n >= min)
}

fn page_of(text: &str) -> Option<PageRef> {
    let number = canonical_whole(text, 1)?;
    PageObjectNumber::new(number).ok().map(PageRef::new)
}

/// The page a key's annotation is on (`pageOfSyncKey`).
pub fn page_of_sync_key(key: &SyncKey) -> PageRef {
    match key {
        SyncKey::Named { page, .. } => *page,
        SyncKey::Base { annotation_ref } => PageRef::new(annotation_ref.page()),
    }
}

/// Whether `value` is a key: the shape a parsed record must have before
/// anything reads it (`isSyncKey`). No field a key has not; a page that is a
/// `PageRef`; a base key's ref by object number or base index, which
/// encodes and decodes back.
pub fn is_sync_key(value: &Value) -> bool {
    SyncKey::from_value(value).is_some()
}

fn only_fields(map: &Map<String, Value>, fields: &[&str]) -> bool {
    map.keys().all(|field| fields.contains(&field.as_str()))
}

/// `Number.isInteger(n) && n >= min`, within a `u32`.
fn whole(value: Option<&Value>, min: u32) -> Option<u32> {
    let n = value?.as_f64()?;
    if !n.is_finite() || n.fract() != 0.0 || n < f64::from(min) || n > f64::from(u32::MAX) {
        return None;
    }
    Some(n as u32)
}

/// `isPageRef`: `{ kind: 'objectNumber', objectNumber }` and nothing else.
fn page_ref_of(value: Option<&Value>) -> Option<PageRef> {
    let page = value?.as_object()?;
    if !only_fields(page, &["kind", "objectNumber"])
        || page.get("kind").and_then(Value::as_str) != Some("objectNumber")
    {
        return None;
    }
    let number = whole(page.get("objectNumber"), 1)?;
    PageObjectNumber::new(number).ok().map(PageRef::new)
}

impl SyncKey {
    /// The key `value` is, by [`is_sync_key`]'s rules; `None` when it is
    /// none.
    pub fn from_value(value: &Value) -> Option<Self> {
        let key = value.as_object()?;
        match key.get("kind").and_then(Value::as_str) {
            Some("named") => {
                if !only_fields(key, &["kind", "page", "name"]) {
                    return None;
                }
                let name = key.get("name")?.as_str()?.to_owned();
                let page = page_ref_of(key.get("page"))?;
                Some(Self::Named { page, name })
            }
            Some("base") => {
                if !only_fields(key, &["kind", "ref"]) {
                    return None;
                }
                let reference = key.get("ref")?.as_object()?;
                let page = page_ref_of(reference.get("page"))?.object_number();
                let annotation_ref = match reference.get("kind").and_then(Value::as_str) {
                    Some("objectNumber") => {
                        if !only_fields(reference, &["kind", "page", "objectNumber"]) {
                            return None;
                        }
                        AnnotationRef::ObjectNumber {
                            page,
                            annot: whole(reference.get("objectNumber"), 1)?,
                        }
                    }
                    Some("baseIndex") => {
                        if !only_fields(reference, &["kind", "page", "baseIndex"]) {
                            return None;
                        }
                        AnnotationRef::BaseIndex {
                            page,
                            base_index: whole(reference.get("baseIndex"), 0)?,
                        }
                    }
                    _ => return None,
                };
                Some(Self::Base { annotation_ref })
            }
            _ => None,
        }
    }

    /// The key as JSON: `{ kind: 'named', page, name }` or
    /// `{ kind: 'base', ref }`, in that order.
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        match self {
            Self::Named { page, name } => {
                map.insert("kind".into(), Value::String("named".into()));
                map.insert("page".into(), serde_json::to_value(page).unwrap_or(Value::Null));
                map.insert("name".into(), Value::String(name.clone()));
            }
            Self::Base { annotation_ref } => {
                map.insert("kind".into(), Value::String("base".into()));
                map.insert(
                    "ref".into(),
                    serde_json::to_value(annotation_ref).unwrap_or(Value::Null),
                );
            }
        }
        Value::Object(map)
    }

    /// The page the key's annotation is on.
    pub fn page(&self) -> PageRef {
        page_of_sync_key(self)
    }
}
