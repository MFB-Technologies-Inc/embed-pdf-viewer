//! Port of `packages/engine/core/test/helpers/syncDevices.ts`.
//!
//! Devices that sync one file through the sync code, each with a small
//! stand-in for an engine document: its annotations by ref, its table of
//! keys, the file it opened, and the writes a plan asks of it. Local edits
//! give the events an engine publishes. A network carries the records
//! between the devices, with or without a server that sets `n` and answers,
//! and checks that every device ends the same.
//!
//! An annotation is the JSON a read returns, as upstream's helper holds it.
//! Upstream sets a field to `undefined` in two places (an undo of an update
//! that added the field, and a note's `modifiedBy` put back to what it was);
//! here the field is taken away, which is what `JSON.stringify` makes of
//! both.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value, json};

use super::support::answer_of;
use crate::error::EngineError;
use crate::features::annotation::read::relationship::deleted_with;
use crate::features::annotation::write::appearance::semantic_equal;
use crate::features::transfer::limits::BundleLimits;
use crate::identity::{AnnotationRef, PageObjectNumber, PageRef};
use crate::sync::answer::{SyncAnswerInput, plan_sync_answer};
use crate::sync::codec::json_text;
use crate::sync::key::{decode_sync_key, encode_sync_key, page_of_sync_key};
use crate::sync::local::{SyncLocalChangeInput, plan_local_change};
use crate::sync::plan::{SyncApplyInput, SyncPlan, SyncWrite, commit_sync_plan, plan_sync_apply};
use crate::sync::record_checks::sync_links_of;
use crate::sync::records::{
    Annotation, SyncKeyContext, SyncLocalContext, records_of, sync_annotation_of,
};
use crate::sync::revision::{compare_sync_revisions, file_revision, utf16_cmp};
use crate::sync::rights::SyncAuthorContext;
use crate::sync::state::{SyncDocumentView, SyncOrdering, SyncShown, SyncState, empty_sync_state};
use crate::sync::types::{
    SyncAnswer, SyncAnswerRows, SyncApplyResult, SyncKey, SyncRecord, SyncRevision,
};

/// A seeded source of numbers, so a failing run can be run again: upstream's
/// mulberry32, bit for bit, so a seed gives the same numbers in both.
#[derive(Debug, Clone)]
pub(crate) struct Random {
    value: u32,
}

impl Random {
    pub fn new(seed: u32) -> Self {
        Self { value: seed }
    }

    /// A number in [0, 1).
    pub fn next(&mut self) -> f64 {
        self.value = self.value.wrapping_add(0x6d2b_79f5);
        let mut mixed = self.value;
        mixed = (mixed ^ (mixed >> 15)).wrapping_mul(mixed | 1);
        mixed ^= mixed.wrapping_add((mixed ^ (mixed >> 7)).wrapping_mul(mixed | 61));
        f64::from(mixed ^ (mixed >> 14)) / 4_294_967_296.0
    }

    pub fn int(&mut self, below: usize) -> usize {
        (self.next() * below as f64).floor() as usize
    }

    pub fn chance(&mut self, probability: f64) -> bool {
        self.next() < probability
    }

    pub fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        let at = self.int(items.len());
        items[at].clone()
    }
}

/// Run `body` for `seed`, naming the seed in any failure.
pub(crate) fn with_seed(seed: u32, body: impl FnOnce(&mut Random)) {
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        body(&mut Random::new(seed));
    }));
    if let Err(payload) = outcome {
        let message = payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string()))
            .unwrap_or_else(|| "a panic".into());
        panic!("seed {seed}: {message}");
    }
}

pub(crate) fn page_ref(number: u32) -> PageRef {
    PageRef::new(PageObjectNumber::new(number).unwrap())
}

pub(crate) fn page_a() -> PageRef {
    page_ref(3)
}

pub(crate) fn page_b() -> PageRef {
    page_ref(7)
}

pub(crate) fn page_json(page: PageRef) -> Value {
    serde_json::to_value(page).unwrap()
}

/// An annotation as the stand-in document holds it: as a read returns it,
/// linked by refs (`SimAnnotation`).
pub(crate) type SimAnnotation = Map<String, Value>;

fn object_ref(page: &Value, object_number: u32) -> Value {
    json!({ "kind": "objectNumber", "page": page, "objectNumber": object_number })
}

pub(crate) fn rect_at(offset: u64) -> Value {
    json!({ "x": offset, "y": offset, "width": 20, "height": 10 })
}

/// JavaScript's truthiness of an optional field.
pub(crate) fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

fn parse_ref(value: &Value) -> AnnotationRef {
    serde_json::from_value(value.clone()).unwrap_or_else(|_| panic!("not a ref: {value}"))
}

/// `annotationKey(ref)` of a ref as JSON.
pub(crate) fn ref_key(value: &Value) -> String {
    parse_ref(value).key()
}

/// The ref string of an annotation.
fn key_of_annotation(annotation: &SimAnnotation) -> String {
    ref_key(&annotation["ref"])
}

/// `sameRef`: both there, naming one annotation.
fn same_ref(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (left.filter(|v| truthy(Some(v))), right.filter(|v| truthy(Some(v)))) {
        (Some(left), Some(right)) => ref_key(left) == ref_key(right),
        _ => false,
    }
}

fn field_text<'a>(annotation: &'a SimAnnotation, field: &str) -> Option<&'a str> {
    annotation.get(field).and_then(Value::as_str)
}

fn subtype_of(annotation: &SimAnnotation) -> &str {
    field_text(annotation, "subtype").unwrap_or_default()
}

/// An annotation's attribution when nobody is named in it, as a read
/// returns it.
fn no_attribution() -> Vec<(&'static str, Value)> {
    ["author", "userId", "createdBy", "modifiedBy", "groupId", "importedBy"]
        .into_iter()
        .map(|field| (field, Value::Null))
        .collect()
}

/// `{ ...map, ...fields }`: a field the map has keeps its place.
fn spread(map: &mut SimAnnotation, fields: impl IntoIterator<Item = (impl Into<String>, Value)>) {
    for (field, value) in fields {
        map.insert(field.into(), value);
    }
}

/// The file every device opens: a note with its popup and a reply, a square
/// and a popup without a name, two annotations that share a name, a named
/// square on another page, and an inline note with no object number.
pub(crate) fn file_annotations() -> Vec<SimAnnotation> {
    let a = page_json(page_a());
    let b = page_json(page_b());
    let note = object_ref(&a, 10);
    let note_popup = object_ref(&a, 11);
    let base = || {
        let mut base = Map::new();
        spread(
            &mut base,
            [("reply", Value::Null), ("popup", Value::Null), ("contents", json!("from the file"))],
        );
        spread(&mut base, no_attribution());
        base
    };
    let make = |fields: Value| {
        let mut annotation = base();
        spread(&mut annotation, fields.as_object().unwrap().clone());
        annotation
    };
    vec![
        make(
            json!({ "subtype": "text", "ref": note, "page": a, "nm": "file-note", "popup": note_popup, "open": false, "rect": rect_at(10) }),
        ),
        make(
            json!({ "subtype": "popup", "ref": note_popup, "page": a, "nm": null, "parent": note, "open": false, "rect": rect_at(11) }),
        ),
        make(
            json!({ "subtype": "square", "ref": object_ref(&a, 12), "page": a, "nm": null, "rect": rect_at(12) }),
        ),
        make(
            json!({ "subtype": "text", "ref": object_ref(&a, 13), "page": a, "nm": "file-reply", "reply": { "to": note, "type": "reply" }, "open": false, "rect": rect_at(13) }),
        ),
        make(
            json!({ "subtype": "square", "ref": object_ref(&a, 14), "page": a, "nm": "shared", "rect": rect_at(14) }),
        ),
        make(
            json!({ "subtype": "circle", "ref": object_ref(&a, 15), "page": a, "nm": "shared", "rect": rect_at(15) }),
        ),
        make(
            json!({ "subtype": "square", "ref": object_ref(&b, 20), "page": b, "nm": "file-square", "rect": rect_at(20) }),
        ),
        make(
            json!({ "subtype": "text", "ref": { "kind": "baseIndex", "page": b, "baseIndex": 0 }, "page": b, "nm": null, "open": false, "rect": rect_at(21) }),
        ),
    ]
}

/// The file as opened: its annotations, the key each has, and each as a
/// record carries it (`SimFile`).
#[derive(Debug)]
pub(crate) struct SimFile {
    pub annotations: Vec<SimAnnotation>,
    /// By ref string, the key string.
    pub keys: IndexMap<String, String>,
    /// By key string.
    pub shown: IndexMap<String, SyncShown>,
}

impl SimFile {
    pub fn new(annotations: Option<Vec<SimAnnotation>>) -> Self {
        let annotations = annotations.unwrap_or_else(file_annotations);
        let mut keys = IndexMap::new();
        for (at, annotation) in annotations.iter().enumerate() {
            let nm = annotation.get("nm").filter(|nm| !nm.is_null());
            let shares_name = nm.is_none()
                || annotations.iter().enumerate().any(|(other_at, other)| {
                    other_at != at && other["page"] == annotation["page"] && other.get("nm") == nm
                });
            let key = if shares_name {
                SyncKey::Base { annotation_ref: parse_ref(&annotation["ref"]) }
            } else {
                let page: PageRef = serde_json::from_value(annotation["page"].clone()).unwrap();
                SyncKey::Named { page, name: nm.and_then(Value::as_str).unwrap().to_owned() }
            };
            keys.insert(key_of_annotation(annotation), encode_sync_key(&key));
        }
        let by_ref: IndexMap<String, &SimAnnotation> = annotations
            .iter()
            .map(|annotation| (key_of_annotation(annotation), annotation))
            .collect();
        let mut shown = IndexMap::new();
        for annotation in &annotations {
            let data = sync_annotation_of(
                annotation,
                &|reference| decode_sync_key(keys.get(&reference.key()).map_or("", String::as_str)),
                &|reference| by_ref.get(&reference.key()).map(|found| (*found).clone()),
            );
            shown.insert(
                keys[&key_of_annotation(annotation)].clone(),
                SyncShown { data, resources: Map::new() },
            );
        }
        Self { annotations, keys, shown }
    }

    pub fn key_of(&self, annotation: &SimAnnotation) -> String {
        self.keys[&key_of_annotation(annotation)].clone()
    }

    /// The file's state of `key` as a record.
    pub fn record_of(&self, key: &str) -> Option<SyncRecord> {
        let shown = self.shown.get(key)?;
        Some(SyncRecord::new(
            &decode_sync_key(key).unwrap(),
            &file_revision(),
            Some(shown.data.clone()),
            shown.resources.clone(),
        ))
    }
}

/// Fields as an update wrote them or as they were; `None` for a field that
/// wasn't there.
type Fields = Vec<(String, Option<Value>)>;

#[derive(Debug, Clone)]
struct LinkedNote {
    reference: Value,
    before: Option<Value>,
    after: Option<Value>,
}

/// A step a device can undo and redo (`SimStep`): a delete, with what it
/// took as it was and each annotation a popup it took showed, as the delete
/// left it; or an update, with the fields it wrote as they were and as it
/// wrote them.
// A test's undo stack holds a few steps; boxing them buys nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
enum SimStep {
    Delete { key: String, members: Vec<SimAnnotation>, parents: Vec<SimAnnotation> },
    Update { key: String, linked_note: Option<LinkedNote>, before: Fields, after: Fields },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Before,
    After,
}

/// What a device's own edit sends (`SimChange`).
#[derive(Debug, Clone)]
pub(crate) struct SimChange {
    pub op_id: String,
    pub records: Vec<SyncRecord>,
}

/// A new annotation's spec (`SimDevice.create`).
#[derive(Debug, Clone, Default)]
pub(crate) struct CreateSpec {
    pub subtype: Option<String>,
    pub page: Option<PageRef>,
    pub named: Option<bool>,
    pub nm: Option<String>,
    pub reply_to: Option<String>,
    pub popup_of: Option<String>,
}

/// The length of a buffer by id, as a device's engine would know it.
pub(crate) type ResourceBytes = Box<dyn Fn(&str) -> Option<u64>>;

/// One device: a document, the sync state beside it, and the edits a person
/// makes in it (`SimDevice`).
pub(crate) struct SimDevice {
    pub session: String,
    pub file: Rc<SimFile>,
    pub answered: bool,
    pub author: Option<SyncAuthorContext>,
    /// The start of every name this device mints.
    pub prefix: String,
    pub annotations: IndexMap<String, SimAnnotation>,
    /// By ref string, the key the annotation has, or had when it was last in
    /// the document.
    ref_keys: IndexMap<String, String>,
    /// By key string, the ref of the annotation the document shows under it.
    key_refs: IndexMap<String, Value>,
    /// Annotations that are gone, as they were when last in the document.
    last_known: IndexMap<String, SimAnnotation>,
    undo_stack: Vec<SimStep>,
    redo_stack: Vec<SimStep>,
    /// By key string, the revision of the last record an undo or a redo of
    /// this device sent.
    own_undo_revisions: IndexMap<String, SyncRevision>,
    /// By ref string, the annotations made with a `/NM` this device minted.
    minted_names: HashSet<String>,
    pub state: SyncState,
    /// The keys of each change a server hasn't answered.
    pub unanswered_ops: IndexMap<String, Vec<SyncKey>>,
    /// What each apply, answer or edit planned, newest last.
    pub plans: Vec<SyncPlan>,
    /// The length of a buffer the engine holds, by id (upstream sets
    /// `device.view.resourceBytesOf`); `None` holds none.
    pub resource_bytes: Option<ResourceBytes>,
    next_object_number: u32,
    minted: Cell<u32>,
    edits: u32,
    ticks: u64,
}

impl SimDevice {
    pub fn new(
        session: &str,
        file: Rc<SimFile>,
        answered: bool,
        author: Option<SyncAuthorContext>,
        prefix: Option<String>,
    ) -> Self {
        let mut device = Self {
            session: session.to_owned(),
            answered,
            author,
            prefix: prefix.unwrap_or_else(|| format!("{session}-")),
            annotations: IndexMap::new(),
            ref_keys: IndexMap::new(),
            key_refs: IndexMap::new(),
            last_known: IndexMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            own_undo_revisions: IndexMap::new(),
            minted_names: HashSet::new(),
            state: empty_sync_state(if answered {
                SyncOrdering::Server
            } else {
                SyncOrdering::Client
            }),
            unanswered_ops: IndexMap::new(),
            plans: Vec::new(),
            resource_bytes: None,
            next_object_number: 1000,
            minted: Cell::new(0),
            edits: 0,
            ticks: 0,
            file: file.clone(),
        };
        for annotation in &file.annotations {
            let key = file.key_of(annotation);
            let ref_string = key_of_annotation(annotation);
            device.annotations.insert(ref_string.clone(), annotation.clone());
            device.ref_keys.insert(ref_string, key.clone());
            device.key_refs.insert(key, annotation["ref"].clone());
        }
        device
    }

    /// A device on the file as opened, as upstream's plan tests make one.
    pub fn me() -> Self {
        Self::new("me", Rc::new(SimFile::new(None)), false, None, None)
    }

    // --- the document as the sync code reads it

    pub fn annotation_at(&self, key: &str) -> Option<&SimAnnotation> {
        let reference = self.key_refs.get(key)?;
        self.annotations.get(&ref_key(reference))
    }

    fn ref_string_at(&self, key: &str) -> Option<String> {
        self.key_refs.get(key).map(ref_key).filter(|at| self.annotations.contains_key(at))
    }

    pub fn key_of(&self, annotation: &SimAnnotation) -> String {
        self.ref_keys[&key_of_annotation(annotation)].clone()
    }

    /// The keys the document shows, sorted.
    pub fn shown_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.key_refs.keys().cloned().collect();
        keys.sort_by(|left, right| utf16_cmp(left, right));
        keys
    }

    fn key_of_ref(&self, reference: &AnnotationRef) -> Option<SyncKey> {
        self.ref_keys.get(&reference.key()).and_then(|key| decode_sync_key(key))
    }

    fn annotation_of_ref(&self, reference: &AnnotationRef) -> Option<Annotation> {
        let at = reference.key();
        self.annotations.get(&at).or_else(|| self.last_known.get(&at)).cloned()
    }

    fn shown_of_annotation(&self, annotation: &SimAnnotation) -> SyncShown {
        SyncShown {
            data: sync_annotation_of(
                annotation,
                &|reference| self.key_of_ref(reference),
                &|reference| self.annotation_of_ref(reference),
            ),
            resources: Map::new(),
        }
    }

    fn mint(&self) -> String {
        self.minted.set(self.minted.get() + 1);
        format!("{}{}", self.prefix, self.minted.get())
    }

    /// Whether another annotation on `page` has the `/NM` `nm`: the engine
    /// refuses it to a local write.
    fn name_taken(&self, page: &Value, nm: &str, except: Option<&str>) -> bool {
        self.annotations.iter().any(|(at, annotation)| {
            Some(at.as_str()) != except
                && annotation.get("nm").and_then(Value::as_str) == Some(nm)
                && &annotation["page"] == page
        })
    }

    fn new_ref(&mut self, page: &Value) -> Value {
        self.next_object_number += 1;
        object_ref(page, self.next_object_number)
    }

    // --- records from elsewhere

    /// Apply records another device sent, checked as `author`'s writes when
    /// one is given.
    pub fn receive(
        &mut self,
        records: &[SyncRecord],
        author: Option<&SyncAuthorContext>,
    ) -> SyncApplyResult {
        self.try_receive(records, author, None)
            .unwrap_or_else(|error| panic!("{}: an apply failed: {error:?}", self.session))
    }

    /// [`Self::receive`] within `limits`, refused as upstream's `receive`
    /// throws: a refused apply changes nothing.
    pub fn try_receive(
        &mut self,
        records: &[SyncRecord],
        author: Option<&SyncAuthorContext>,
        limits: Option<BundleLimits>,
    ) -> Result<SyncApplyResult, EngineError> {
        let plan = plan_sync_apply(SyncApplyInput {
            state: &self.state,
            records,
            document: &*self,
            author,
            limits,
        })?;
        let result = plan.result.clone();
        self.carry_out(plan);
        Ok(result)
    }

    /// Take a server's answer to one of this device's changes.
    pub fn answer(&mut self, op_id: &str, answer: SyncAnswerRows<'_>) -> SyncApplyResult {
        let Some(keys) = self.unanswered_ops.shift_remove(op_id) else {
            panic!("{}: an answer to {op_id}, which isn't waiting for one", self.session);
        };
        let plan = plan_sync_answer(SyncAnswerInput {
            state: &self.state,
            submission_id: op_id,
            keys: &keys,
            answer,
            document: &*self,
            limits: None,
        })
        .unwrap_or_else(|error| panic!("{}: an answer failed: {error:?}", self.session));
        let result = plan.result.clone();
        self.carry_out(plan);
        result
    }

    fn carry_out(&mut self, plan: SyncPlan) {
        for write in &plan.writes {
            match write {
                SyncWrite::Remove { key, members } => self.remove_for(key, members),
                SyncWrite::Create(record) => self.write_record(record, "create"),
                SyncWrite::Update(record) => self.write_record(record, "update"),
                SyncWrite::Revert(record) => self.write_record(record, "revert"),
            }
        }
        commit_sync_plan(&mut self.state, &plan);
        self.plans.push(plan);
        self.check_document();
    }

    fn all_annotations(&self) -> Vec<Value> {
        self.annotations.values().cloned().map(Value::Object).collect()
    }

    /// The ref strings of the annotation at `reference` and what the engine
    /// deletes with it, in `deletedWith`'s order.
    fn closure_of(&self, reference: &Value) -> Vec<String> {
        deleted_with(&self.all_annotations(), &parse_ref(reference))
            .iter()
            .map(|annotation| ref_key(&annotation["ref"]))
            .collect()
    }

    /// A plan's `remove`: the annotation and what the engine deletes with
    /// it, which must be its members.
    fn remove_for(&mut self, key: &SyncKey, members: &[SyncKey]) {
        let key = encode_sync_key(key);
        let Some(reference) = self.key_refs.get(&key).cloned() else {
            panic!("{}: a remove of {key}, which the document doesn't show", self.session);
        };
        let closure = self.closure_of(&reference);
        let mut expected: Vec<String> =
            closure.iter().map(|at| self.key_of(&self.annotations[at])).collect();
        expected.sort_by(|left, right| utf16_cmp(left, right));
        let members: Vec<String> = members.iter().map(encode_sync_key).collect();
        let mut sorted = members.clone();
        sorted.sort_by(|left, right| utf16_cmp(left, right));
        if members.first() != Some(&key) || sorted.join("|") != expected.join("|") {
            panic!(
                "{}: remove of {key} names {}; the engine deletes {}",
                self.session,
                members.join(", "),
                expected.join(", ")
            );
        }
        for at in closure {
            self.take(&at);
        }
    }

    /// A plan's `create`, `update` or `revert`: the record's state under its
    /// key.
    fn write_record(&mut self, record: &SyncRecord, write_type: &str) {
        let key = record.key_text().unwrap().to_owned();
        let data = record.data().unwrap().clone();
        let shown_ref = self.key_refs.get(&key).cloned();
        if write_type == "create" && shown_ref.is_some() {
            panic!("{}: a create of {key}, which is shown", self.session);
        }
        if write_type == "update" && shown_ref.is_none() {
            panic!("{}: an update of {key}, which isn't shown", self.session);
        }
        let existing =
            shown_ref.as_ref().map(|reference| self.annotations[&ref_key(reference)].clone());
        let reference = match shown_ref {
            Some(reference) => reference,
            None => self.new_ref(&page_json(page_of_sync_key(record.key().unwrap()))),
        };
        let ref_string = ref_key(&reference);
        let link_of = |device: &Self, to: &Value| -> Value {
            let to = encode_sync_key(&SyncKey::from_value(to).unwrap());
            match device.key_refs.get(&to) {
                Some(target) => target.clone(),
                None => panic!("{}: {key} links to {to}, which isn't shown", device.session),
            }
        };
        let mut fields = data.clone();
        let reply = fields.shift_remove("reply");
        fields.shift_remove("parent");
        let mut annotation = fields;
        annotation.insert("ref".into(), reference.clone());
        let reply_value = match reply.filter(|reply| truthy(Some(reply))) {
            Some(reply) => json!({ "to": link_of(self, &reply["to"]), "type": reply["type"] }),
            None => Value::Null,
        };
        annotation.insert("reply".into(), reply_value);
        let popup = existing
            .as_ref()
            .and_then(|existing| existing.get("popup").cloned())
            .unwrap_or(Value::Null);
        annotation.insert("popup".into(), popup);
        if let Some(existing) = &existing
            && subtype_of(existing) == "popup"
            && truthy(existing.get("parent"))
        {
            self.leave_slot(existing);
        }
        if data.get("subtype").and_then(Value::as_str) == Some("popup") {
            let parent_ref = link_of(self, &data["parent"]);
            let parent_at = ref_key(&parent_ref);
            let parent = self.annotations.get_mut(&parent_at).unwrap();
            if truthy(parent.get("popup")) && !same_ref(parent.get("popup"), Some(&reference)) {
                panic!(
                    "{}: {key} would be a second popup of {}",
                    self.session,
                    encode_sync_key(&SyncKey::from_value(&data["parent"]).unwrap())
                );
            }
            annotation.insert("parent".into(), parent_ref);
            parent.insert("popup".into(), reference.clone());
            if subtype_of(parent) == "text" {
                set_or_remove(&mut annotation, "open", parent.get("open").cloned());
            }
        }
        if subtype_of(&annotation) == "text" && truthy(annotation.get("popup")) {
            let open = annotation.get("open").cloned();
            if let Some(popup) = self.annotations.get_mut(&ref_key(&annotation["popup"])) {
                set_or_remove(popup, "open", open);
            }
        }
        self.annotations.insert(ref_string.clone(), annotation);
        self.key_refs.insert(key.clone(), reference);
        self.ref_keys.insert(ref_string, key);
    }

    /// Take one annotation out of the document.
    fn take(&mut self, at: &str) {
        let annotation = self.annotations.shift_remove(at).unwrap();
        self.last_known.insert(at.to_owned(), annotation.clone());
        if let Some(key) = self.ref_keys.get(at).cloned()
            && same_ref(self.key_refs.get(&key), annotation.get("ref"))
        {
            self.key_refs.shift_remove(&key);
        }
        if subtype_of(&annotation) == "popup" {
            self.leave_slot(&annotation);
        }
    }

    /// A popup no longer shows its parent: the parent's popup slot is free.
    fn leave_slot(&mut self, popup: &SimAnnotation) {
        let Some(parent) = popup.get("parent").filter(|parent| truthy(Some(parent))) else {
            return;
        };
        if let Some(parent) = self.annotations.get_mut(&ref_key(parent))
            && same_ref(parent.get("popup"), popup.get("ref"))
        {
            parent.insert("popup".into(), Value::Null);
        }
    }

    /// What an engine keeps true: links reach shown annotations, one popup
    /// each, a note's open shared.
    fn check_document(&self) {
        let session = &self.session;
        for (link, keys) in &self.state.waiting_by_link {
            for key in keys {
                let ok = self
                    .state
                    .waiting
                    .get(key)
                    .and_then(|waiting| waiting.data())
                    .is_some_and(|data| sync_links_of(data).contains(link));
                assert!(ok, "{session}: stale waiting link from {key} to {link}");
            }
        }
        for (key, record) in &self.state.waiting {
            let same = self.state.records.get(key).is_some_and(|stored| Rc::ptr_eq(stored, record));
            assert!(
                same && record.data().is_some() && self.annotation_at(key).is_none(),
                "{session}: inconsistent waiting record for {key}"
            );
            for link in sync_links_of(record.data().unwrap()) {
                assert!(
                    self.state.waiting_by_link.get(&link).is_some_and(|keys| keys.contains(key)),
                    "{session}: missing waiting link from {key} to {link}"
                );
            }
        }
        for (key, record) in &self.state.records {
            if self.state.waiting.contains_key(key) {
                continue;
            }
            let shown = self.shown_of(key);
            let differs = match record.data() {
                None => shown.is_some(),
                Some(data) => !shown.is_some_and(|shown| {
                    semantic_equal(
                        Some(&Value::Object(data.clone())),
                        Some(&Value::Object(shown.data)),
                    )
                }),
            };
            assert!(!differs, "{session}: stored record differs from the document for {key}");
        }
        for (at, annotation) in &self.annotations {
            let key = self.ref_keys.get(at);
            let ok = key.is_some_and(|key| same_ref(self.key_refs.get(key), annotation.get("ref")));
            assert!(ok, "{session}: an annotation without its key: {at}");
            let key = key.unwrap();
            let reply_to = annotation.get("reply").and_then(|reply| reply.get("to"));
            for link in [reply_to, annotation.get("parent")].into_iter().flatten() {
                if truthy(Some(link)) && !self.annotations.contains_key(&ref_key(link)) {
                    panic!("{session}: {key} links to {}, which isn't there", ref_key(link));
                }
            }
            if subtype_of(annotation) == "popup" && truthy(annotation.get("parent")) {
                let parent = self.annotations.get(&ref_key(&annotation["parent"]));
                if let Some(parent) = parent {
                    assert!(
                        same_ref(parent.get("popup"), annotation.get("ref")),
                        "{session}: {key} is not its parent's popup"
                    );
                    if subtype_of(parent) == "text" {
                        assert!(
                            parent.get("open") == annotation.get("open"),
                            "{session}: {key} and its note disagree on open"
                        );
                    }
                }
            }
        }
    }

    // --- local edits; each returns what it sends, or `None` when it can't
    // be made

    fn commit(&mut self, events: Vec<Value>) -> SimChange {
        self.edits += 1;
        let op_id = format!("{}-op{}", self.session, self.edits);
        let change = records_of(&events, &self.state, &*self);
        for assignment in &change.keys {
            let ref_string = assignment.reference.key();
            let reference = serde_json::to_value(&assignment.reference).unwrap();
            if let Some(previous) = self.ref_keys.get(&ref_string).cloned()
                && same_ref(self.key_refs.get(&previous), Some(&reference))
            {
                self.key_refs.shift_remove(&previous);
            }
            let Some(key) = &assignment.key else { continue };
            let key = encode_sync_key(key);
            self.ref_keys.insert(ref_string.clone(), key.clone());
            if self.annotations.contains_key(&ref_string) {
                self.key_refs.insert(key, reference);
            }
        }
        let plan = plan_local_change(SyncLocalChangeInput {
            state: &self.state,
            change: &change,
            submission_id: Some(&op_id),
            document: &*self,
            limits: None,
        })
        .unwrap_or_else(|error| panic!("{}: a local change failed: {error:?}", self.session));
        if self.answered && !change.records.is_empty() {
            let keys = change.records.iter().map(|record| record.key().unwrap().clone()).collect();
            self.unanswered_ops.insert(op_id.clone(), keys);
        }
        self.carry_out(plan);
        SimChange { op_id, records: change.records }
    }

    fn attribution(&self) -> Vec<(&'static str, Value)> {
        let Some(author) = &self.author else { return no_attribution() };
        let identity = &author.author.identity;
        let text = |value: &Option<String>| value.clone().map_or(Value::Null, Value::String);
        vec![
            ("author", text(&identity.display_name)),
            ("userId", text(&identity.user_id)),
            ("createdBy", text(&identity.user_id)),
            ("modifiedBy", text(&identity.user_id)),
            ("groupId", text(&identity.group_id)),
            ("importedBy", Value::Null),
        ]
    }

    /// The user id this device writes as.
    fn user_id(&self) -> Option<String> {
        self.author.as_ref().and_then(|author| author.author.identity.user_id.clone())
    }

    /// A date later than the last this device wrote: 2026-12-06 plus a
    /// second a tick, as `Date.toISOString` writes it.
    fn now(&mut self) -> String {
        self.ticks += 1;
        let seconds = self.ticks;
        assert!(seconds < 86_400 * 25, "the dates stay in December 2026");
        let day = 6 + seconds / 86_400;
        let rest = seconds % 86_400;
        format!("2026-12-{day:02}T{:02}:{:02}:{:02}.000Z", rest / 3600, rest % 3600 / 60, rest % 60)
    }

    fn event(&self, event_type: &str, page: &Value, fields: Value) -> Value {
        let mut event = json!({
            "type": event_type,
            "page": page,
            "origin": { "kind": "local", "sessionId": self.session, "subject": null, "at": "2026-12-06T00:00:00Z" },
        });
        spread(event.as_object_mut().unwrap(), fields.as_object().unwrap().clone());
        event
    }

    /// A new annotation; `reply_to` makes it a reply, `popup_of` a popup. Its
    /// `/NM` is `nm` when given, else one the engine mints unless `named` is
    /// false. Not made under a `/NM` another annotation on its page has.
    pub fn create(&mut self, spec: CreateSpec) -> Option<SimChange> {
        let reply_to = spec.reply_to.as_deref().and_then(|key| self.annotation_at(key)).cloned();
        let parent_at = spec.popup_of.as_deref().and_then(|key| self.ref_string_at(key));
        let parent = parent_at.as_ref().map(|at| self.annotations[at].clone());
        if (spec.reply_to.is_some() && reply_to.is_none())
            || (spec.popup_of.is_some()
                && parent.as_ref().is_none_or(|parent| truthy(parent.get("popup"))))
        {
            return None;
        }
        let page = reply_to
            .as_ref()
            .map(|reply_to| reply_to["page"].clone())
            .or_else(|| parent.as_ref().map(|parent| parent["page"].clone()))
            .unwrap_or_else(|| page_json(spec.page.unwrap_or_else(page_a)));
        if let Some(nm) = &spec.nm
            && self.name_taken(&page, nm, None)
        {
            return None;
        }
        let subtype = if parent.is_some() {
            "popup".to_owned()
        } else if reply_to.is_some() {
            "text".to_owned()
        } else {
            spec.subtype.clone().unwrap_or_else(|| "square".into())
        };
        let reference = self.new_ref(&page);
        let ref_string = ref_key(&reference);
        let minted = spec.nm.is_none() && spec.named != Some(false);
        if minted {
            self.minted_names.insert(ref_string.clone());
        }
        let nm = match &spec.nm {
            Some(nm) => Value::String(nm.clone()),
            None if minted => Value::String(self.mint()),
            None => Value::Null,
        };
        let mut annotation = Map::new();
        spread(
            &mut annotation,
            [
                ("subtype", Value::String(subtype.clone())),
                ("ref", reference.clone()),
                ("page", page.clone()),
                ("nm", nm),
                (
                    "reply",
                    reply_to.as_ref().map_or(
                        Value::Null,
                        |reply_to| json!({ "to": reply_to["ref"], "type": "reply" }),
                    ),
                ),
                ("popup", Value::Null),
                ("rect", rect_at(u64::from(self.next_object_number))),
                ("contents", Value::String(format!("{} made it", self.session))),
            ],
        );
        if subtype == "text" || subtype == "popup" {
            annotation.insert("open".into(), Value::Bool(false));
        }
        spread(&mut annotation, self.attribution());
        let now = self.now();
        annotation.insert("modifiedAt".into(), Value::String(now));
        if let Some(parent_at) = &parent_at {
            let parent = self.annotations.get_mut(parent_at).unwrap();
            annotation.insert("parent".into(), parent["ref"].clone());
            parent.insert("popup".into(), reference.clone());
            if subtype_of(parent) == "text" {
                set_or_remove(&mut annotation, "open", parent.get("open").cloned());
            }
        }
        self.annotations.insert(ref_string, annotation.clone());
        self.redo_stack.clear();
        let event = self.event(
            "annotations.created",
            &page,
            json!({ "annotation": annotation, "meta": { "changedRefs": [reference] } }),
        );
        Some(self.commit(vec![event]))
    }

    /// A change to an annotation's own fields: its text, its box. As the
    /// engine's update, it says when, and who when the writer has a user id.
    pub fn update(&mut self, key: &str, patch: Vec<(&str, Value)>) -> Option<SimChange> {
        let at = self.ref_string_at(key)?;
        let user_id = self.user_id();
        let mut fields: IndexMap<String, Value> =
            patch.into_iter().map(|(field, value)| (field.to_owned(), value)).collect();
        let now = self.now();
        fields.insert("modifiedAt".into(), Value::String(now));
        if let Some(user_id) = &user_id {
            fields.insert("modifiedBy".into(), Value::String(user_id.clone()));
        }
        let annotation = &self.annotations[&at];
        let before: Fields =
            fields.keys().map(|field| (field.clone(), annotation.get(field).cloned())).collect();
        let note_at = (subtype_of(annotation) == "popup"
            && truthy(annotation.get("parent"))
            && user_id.is_some()
            && fields.contains_key("open"))
        .then(|| ref_key(&annotation["parent"]))
        .filter(|note_at| self.annotations.contains_key(note_at));
        let linked_note = note_at.as_ref().and_then(|note_at| {
            let note = &self.annotations[note_at];
            (subtype_of(note) == "text").then(|| LinkedNote {
                reference: note["ref"].clone(),
                before: note.get("modifiedBy").cloned(),
                after: user_id.clone().map(Value::String),
            })
        });
        if let (Some(_), Some(note_at)) = (&linked_note, &note_at) {
            let note = self.annotations.get_mut(note_at).unwrap();
            set_or_remove(note, "modifiedBy", user_id.clone().map(Value::String));
        }
        let after: Fields =
            fields.iter().map(|(field, value)| (field.clone(), Some(value.clone()))).collect();
        self.undo_stack.push(SimStep::Update {
            key: key.to_owned(),
            linked_note,
            before,
            after: after.clone(),
        });
        self.redo_stack.clear();
        Some(self.write(&at, &after))
    }

    /// Open or close a note or a popup: a note and its popup share the flag,
    /// and the update names both.
    pub fn set_open(&mut self, key: &str, open: bool) -> Option<SimChange> {
        let annotation = self.annotation_at(key)?;
        if !matches!(subtype_of(annotation), "text" | "popup") {
            return None;
        }
        self.update(key, vec![("open", Value::Bool(open))])
    }

    /// Write `fields` to the annotation at `at`, a field `None` taken away,
    /// and the open flag to the note or popup that shares it, and send the
    /// update.
    fn write(&mut self, at: &str, fields: &Fields) -> SimChange {
        let annotation = self.annotations.get_mut(at).unwrap();
        for (field, value) in fields {
            set_or_remove(annotation, field, value.clone());
        }
        let annotation = annotation.clone();
        let mut changed_refs = vec![annotation["ref"].clone()];
        let partner_at = if subtype_of(&annotation) == "text" && truthy(annotation.get("popup")) {
            Some(ref_key(&annotation["popup"]))
        } else if subtype_of(&annotation) == "popup" && truthy(annotation.get("parent")) {
            Some(ref_key(&annotation["parent"]))
        } else {
            None
        };
        let opens = fields.iter().any(|(field, _)| field == "open");
        if let Some(partner) =
            partner_at.and_then(|partner_at| self.annotations.get_mut(&partner_at))
            && opens
            && (subtype_of(&annotation) == "text" || subtype_of(partner) == "text")
        {
            set_or_remove(partner, "open", annotation.get("open").cloned());
            changed_refs.push(partner["ref"].clone());
        }
        let event = self.event(
            "annotations.updated",
            &annotation["page"],
            json!({ "annotation": annotation, "meta": { "changedRefs": changed_refs } }),
        );
        self.commit(vec![event])
    }

    /// Delete an annotation, and with it what the engine deletes with it.
    pub fn delete(&mut self, key: &str) -> Option<SimChange> {
        self.redo_stack.clear();
        self.delete_for(key)
    }

    /// Delete the annotation under `key`, with what goes with it, as one step
    /// on the undo stack.
    fn delete_for(&mut self, key: &str) -> Option<SimChange> {
        let at = self.ref_string_at(key)?;
        let annotation = self.annotations[&at].clone();
        let closure = self.closure_of(&annotation["ref"]);
        let mut ordered = vec![at.clone()];
        ordered.extend(closure.into_iter().filter(|member| *member != at));
        let members: Vec<SimAnnotation> =
            ordered.iter().map(|member| self.annotations[member].clone()).collect();
        for member in &ordered {
            self.take(member);
        }
        let taken: HashSet<&String> = ordered.iter().collect();
        let parents = members
            .iter()
            .filter_map(|member| {
                if subtype_of(member) != "popup" || !truthy(member.get("parent")) {
                    return None;
                }
                let parent_at = ref_key(&member["parent"]);
                if taken.contains(&parent_at) {
                    return None;
                }
                self.annotations.get(&parent_at).cloned()
            })
            .collect();
        self.undo_stack.push(SimStep::Delete {
            key: key.to_owned(),
            members: members.clone(),
            parents,
        });
        let refs: Vec<Value> = members.iter().map(|member| member["ref"].clone()).collect();
        let event = self.event(
            "annotations.deleted",
            &annotation["page"],
            json!({ "deleted": refs, "meta": { "changedRefs": refs } }),
        );
        Some(self.commit(vec![event]))
    }

    /// Undo this device's last delete or update, as the engine does: exactly
    /// what was there comes back, who last changed it and the date included.
    /// It says nothing of who made the undo.
    pub fn undo(&mut self) -> Option<SimChange> {
        let step = self.undo_stack.pop()?;
        let change = match &step {
            SimStep::Delete { members, parents, .. } => self.restore(members, parents),
            SimStep::Update { .. } => self.revert(&step, Side::Before),
        };
        if change.is_some() {
            self.redo_stack.push(step);
        }
        self.own_undo(change)
    }

    /// Redo the step this device undid last: exactly what the step wrote
    /// comes back.
    pub fn redo(&mut self) -> Option<SimChange> {
        let step = self.redo_stack.pop()?;
        if let SimStep::Delete { key, .. } = &step {
            let change = self.delete_for(key);
            return self.own_undo(change);
        }
        let change = self.revert(&step, Side::After);
        if change.is_some() {
            self.undo_stack.push(step);
        }
        self.own_undo(change)
    }

    /// An update's fields back to as they were, or as it wrote them.
    fn revert(&mut self, step: &SimStep, side: Side) -> Option<SimChange> {
        let SimStep::Update { key, linked_note, before, after } = step else { return None };
        let at = self.ref_string_at(key);
        if let (Some(at), Some(linked)) = (&at, linked_note)
            && same_ref(self.annotations[at].get("parent"), Some(&linked.reference))
            && let Some(note) = self.annotations.get_mut(&ref_key(&linked.reference))
        {
            let value =
                if side == Side::Before { linked.before.clone() } else { linked.after.clone() };
            set_or_remove(note, "modifiedBy", value);
        }
        let fields = if side == Side::Before { before } else { after };
        at.map(|at| self.write(&at, fields))
    }

    /// Remember the records an undo or a redo of this device sent.
    fn own_undo(&mut self, change: Option<SimChange>) -> Option<SimChange> {
        for record in change.iter().flat_map(|change| &change.records) {
            self.own_undo_revisions
                .insert(record.key_text().unwrap().to_owned(), record.rev().unwrap().clone());
        }
        change
    }

    /// The keys whose standing record here is one this device's own undo or
    /// redo sent.
    pub fn own_undo_keys(&self) -> HashSet<String> {
        let mut keys = HashSet::new();
        for (key, rev) in &self.own_undo_revisions {
            if let Some(entry) = self.state.records.get(key)
                && compare_sync_revisions(entry.rev().unwrap(), rev) == std::cmp::Ordering::Equal
            {
                keys.insert(key.clone());
            }
        }
        keys
    }

    /// Put back what a delete took, as it was (`restore`). A reply's link to
    /// an annotation that sync has made again since, under another ref, is
    /// made to that ref, by its key. Not made when an annotation of it is back
    /// already, or when an annotation a popup of it showed is not as the
    /// delete left it.
    fn restore(
        &mut self,
        members: &[SimAnnotation],
        parents: &[SimAnnotation],
    ) -> Option<SimChange> {
        for parent in parents {
            let now = self.annotations.get(&key_of_annotation(parent));
            if now != Some(parent) {
                return None;
            }
        }
        let refs: HashSet<String> = members.iter().map(key_of_annotation).collect();
        let relinked = |device: &Self, reference: &Value| -> Value {
            let at = ref_key(reference);
            if refs.contains(&at) || device.annotations.contains_key(&at) {
                return reference.clone();
            }
            device
                .ref_keys
                .get(&at)
                .and_then(|key| device.key_refs.get(key))
                .cloned()
                .unwrap_or_else(|| reference.clone())
        };
        let restored: Vec<SimAnnotation> = members
            .iter()
            .map(|member| {
                let mut copy = member.clone();
                if truthy(copy.get("reply")) {
                    let to = relinked(self, &copy["reply"]["to"]);
                    let mut reply = copy["reply"].as_object().unwrap().clone();
                    reply.insert("to".into(), to);
                    copy.insert("reply".into(), Value::Object(reply));
                }
                copy
            })
            .collect();
        for member in &restored {
            let at = key_of_annotation(member);
            let key = self.ref_keys.get(&at);
            if self.annotations.contains_key(&at)
                || key.is_some_and(|key| self.key_refs.contains_key(key))
            {
                return None;
            }
        }
        let mut order = Vec::new();
        for member in restored {
            let at = key_of_annotation(&member);
            let parent_at = (subtype_of(&member) == "popup" && truthy(member.get("parent")))
                .then(|| ref_key(&member["parent"]))
                .filter(|parent_at| !refs.contains(parent_at));
            let reference = member["ref"].clone();
            self.annotations.insert(at.clone(), member);
            if let Some(parent_at) = parent_at
                && let Some(parent) = self.annotations.get_mut(&parent_at)
            {
                parent.insert("popup".into(), reference);
                let open = (subtype_of(parent) == "text").then(|| parent.get("open").cloned());
                if let Some(open) = open {
                    set_or_remove(self.annotations.get_mut(&at).unwrap(), "open", open);
                }
            }
            order.push(at);
        }
        let annotations: Vec<SimAnnotation> =
            order.iter().map(|at| self.annotations[at].clone()).collect();
        let refs: Vec<Value> = annotations.iter().map(|member| member["ref"].clone()).collect();
        let event = self.event(
            "annotations.restored",
            &annotations[0]["page"],
            json!({ "annotations": annotations, "meta": { "changedRefs": refs } }),
        );
        Some(self.commit(vec![event]))
    }

    /// Give an annotation a new `/NM`: `nm`, or a minted one. Not one another
    /// annotation on its page has. Upstream's default argument mints the name
    /// before anything is looked at, and so does this.
    pub fn rename(&mut self, key: &str, nm: Option<String>) -> Option<SimChange> {
        let nm = nm.unwrap_or_else(|| self.mint());
        let at = self.ref_string_at(key)?;
        if self.name_taken(&self.annotations[&at]["page"].clone(), &nm, Some(&at)) {
            return None;
        }
        self.update(key, vec![("nm", Value::String(nm))])
    }

    /// Take an annotation's `/NM` away.
    pub fn remove_name(&mut self, key: &str) -> Option<SimChange> {
        let annotation = self.annotation_at(key)?;
        if annotation.get("nm") == Some(&Value::Null) {
            return None;
        }
        self.update(key, vec![("nm", Value::Null)])
    }

    /// What a device ends with, to compare (`DeviceSnapshot`, as JSON with
    /// every object's fields sorted).
    pub fn snapshot(&self) -> Value {
        let mut shown = Map::new();
        for key in self.shown_keys() {
            shown.insert(key.clone(), Value::Object(self.shown_of(&key).unwrap().data));
        }
        let mut waiting_keys: Vec<&String> = self.state.waiting.keys().collect();
        waiting_keys.sort_by(|left, right| utf16_cmp(left, right));
        let mut waiting = Map::new();
        for key in waiting_keys {
            let record = &self.state.waiting[key];
            waiting.insert(
                key.clone(),
                json!({ "rev": record.rev().unwrap().to_value(), "data": record.data_value().cloned().unwrap_or(Value::Null) }),
            );
        }
        let mut deleted = Map::new();
        for (key, entry) in &self.state.records {
            if entry.is_delete() {
                deleted.insert(key.clone(), entry.field("owner").cloned().unwrap_or(Value::Null));
            }
        }
        canonical(&json!({ "shown": shown, "waiting": waiting, "deleted": deleted }))
    }
}

/// Set `field` to `value`, or take it away for `None`.
fn set_or_remove(map: &mut SimAnnotation, field: &str, value: Option<Value>) {
    match value {
        Some(value) => {
            map.insert(field.to_owned(), value);
        }
        None => {
            map.shift_remove(field);
        }
    }
}

impl SyncDocumentView for SimDevice {
    fn shown_of(&self, key: &str) -> Option<SyncShown> {
        self.annotation_at(key).map(|annotation| self.shown_of_annotation(annotation))
    }

    fn linked_to(&self, key: &str) -> Vec<String> {
        let Some(reference) = self.key_refs.get(key) else { return Vec::new() };
        self.annotations
            .values()
            .filter(|annotation| {
                same_ref(annotation.get("reply").and_then(|reply| reply.get("to")), Some(reference))
                    || same_ref(annotation.get("parent"), Some(reference))
            })
            .filter_map(|annotation| self.ref_keys.get(&key_of_annotation(annotation)).cloned())
            .collect()
    }

    fn came_with_file(&self, key: &str) -> bool {
        self.file.shown.contains_key(key)
    }

    fn file_of(&self, key: &str) -> Option<SyncShown> {
        self.file.shown.get(key).cloned()
    }

    fn resource_bytes_of(&self, id: &str) -> Option<u64> {
        self.resource_bytes.as_ref().and_then(|bytes_of| bytes_of(id))
    }
}

impl SyncKeyContext for SimDevice {
    fn key_of(&self, reference: &AnnotationRef) -> Option<SyncKey> {
        self.key_of_ref(reference)
    }

    fn engine_minted_name(&self, reference: &AnnotationRef, _name: &str) -> bool {
        self.minted_names.contains(&reference.key())
    }

    fn mint_name(&self) -> String {
        self.mint()
    }
}

impl SyncLocalContext for SimDevice {
    fn session(&self) -> String {
        self.session.clone()
    }

    fn annotation_of(&self, reference: &AnnotationRef) -> Option<Annotation> {
        self.annotation_of_ref(reference)
    }

    fn resources_of(&self, _annotation: &Annotation) -> Map<String, Value> {
        Map::new()
    }
}

/// `value` with every object's fields sorted, so two snapshots compare by
/// what they hold (`normalized`).
pub(crate) fn canonical(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        Value::Object(map) => {
            let mut fields: Vec<&String> = map.keys().collect();
            fields.sort_by(|left, right| utf16_cmp(left, right));
            Value::Object(
                fields.into_iter().map(|field| (field.clone(), canonical(&map[field]))).collect(),
            )
        }
        other => other.clone(),
    }
}

/// What every device should end with, worked out from the records alone
/// (`expectedOf`): for each key the latest record, or the file's state; an
/// annotation is shown when what it links to is, a parent's popup is the one
/// that came with the file, else the one whose key sorts first; the rest
/// wait.
pub(crate) fn expected_of(standing: &IndexMap<String, SyncRecord>, file: &SimFile) -> Value {
    let mut records: IndexMap<String, SyncRecord> = IndexMap::new();
    for key in file.shown.keys() {
        records.insert(key.clone(), file.record_of(key).unwrap());
    }
    for (key, record) in standing {
        records.insert(key.clone(), record.clone());
    }
    let candidates: Vec<(&String, &SyncRecord)> =
        records.iter().filter(|(_, record)| !record.is_delete()).collect();
    let mut shown: IndexSet<String> = IndexSet::new();
    let mut grew = true;
    while grew {
        grew = false;
        for (key, record) in &candidates {
            let data = record.data().unwrap();
            if shown.contains(*key) || data.get("subtype").and_then(Value::as_str) == Some("popup")
            {
                continue;
            }
            if sync_links_of(data).iter().all(|link| shown.contains(link)) {
                shown.insert((*key).clone());
                grew = true;
            }
        }
    }
    let mut popups_by_parent: IndexMap<String, Vec<String>> = IndexMap::new();
    for (key, record) in &candidates {
        let data = record.data().unwrap();
        if data.get("subtype").and_then(Value::as_str) != Some("popup") {
            continue;
        }
        if let Some(parent) = sync_links_of(data).first()
            && shown.contains(parent)
        {
            popups_by_parent.entry(parent.clone()).or_default().push((*key).clone());
        }
    }
    for popups in popups_by_parent.values() {
        let mut from_file: Vec<&String> =
            popups.iter().filter(|key| file.shown.contains_key(*key)).collect();
        from_file.sort_by(|left, right| utf16_cmp(left, right));
        let mut all: Vec<&String> = popups.iter().collect();
        all.sort_by(|left, right| utf16_cmp(left, right));
        let first = if from_file.is_empty() { all[0] } else { from_file[0] };
        shown.insert(first.clone());
    }
    let mut sorted = candidates.clone();
    sorted.sort_by(|(left, _), (right, _)| utf16_cmp(left, right));
    let mut snapshot_shown = Map::new();
    let mut snapshot_waiting = Map::new();
    for (key, record) in sorted {
        if shown.contains(key) {
            snapshot_shown.insert(key.clone(), record.data_value().cloned().unwrap());
        } else {
            snapshot_waiting.insert(
                key.clone(),
                json!({ "rev": record.rev().unwrap().to_value(), "data": record.data_value().cloned().unwrap() }),
            );
        }
    }
    let mut deleted = Map::new();
    for (key, record) in &records {
        if record.is_delete() {
            deleted.insert(key.clone(), record.field("owner").cloned().unwrap_or(Value::Null));
        }
    }
    canonical(&json!({ "shown": snapshot_shown, "waiting": snapshot_waiting, "deleted": deleted }))
}

/// The latest of `records` for each key (`latestOf`).
pub(crate) fn latest_of<'a>(
    records: impl IntoIterator<Item = &'a SyncRecord>,
) -> IndexMap<String, SyncRecord> {
    let mut latest: IndexMap<String, SyncRecord> = IndexMap::new();
    for record in records {
        let key = record.key_text().unwrap().to_owned();
        let later = latest.get(&key).is_none_or(|current| {
            compare_sync_revisions(record.rev().unwrap(), current.rev().unwrap())
                == std::cmp::Ordering::Greater
        });
        if later {
            latest.insert(key, record.clone());
        }
    }
    latest
}

/// A server that keeps one row per key, sets each row's `n`, and answers
/// every change (`SimServer`).
#[derive(Debug, Default)]
pub(crate) struct SimServer {
    pub rows: IndexMap<String, SyncRecord>,
}

impl SimServer {
    /// Take a change, or refuse it; the answer is the rows for its keys
    /// after.
    pub fn take(&mut self, records: &[SyncRecord], refuse: bool) -> (SyncAnswer, Vec<SyncRecord>) {
        let mut stored = Vec::new();
        if !refuse {
            for record in records {
                let key = record.key_text().unwrap().to_owned();
                let n = self.rows.get(&key).map_or(0.0, |row| row.rev().unwrap().n) + 1.0;
                let rev = SyncRevision { n, session: record.rev().unwrap().session.clone() };
                let row = record.with("rev", rev.to_value());
                self.rows.insert(key, row.clone());
                stored.push(row);
            }
        }
        let mut rows = Vec::new();
        let mut none = Vec::new();
        for record in records {
            match self.rows.get(record.key_text().unwrap()) {
                Some(row) => rows.push(row.clone()),
                None => none.push(record.key().unwrap().clone()),
            }
        }
        (answer_of(rows, none), stored)
    }
}

#[derive(Debug, Clone)]
pub(crate) enum MessageKind {
    Records { to: usize, from: usize, records: Rc<Vec<SyncRecord>> },
    Change { from: usize, op_id: String, records: Rc<Vec<SyncRecord>> },
    Answer { to: usize, op_id: String, answer: Rc<SyncAnswer> },
}

/// A message on its way; `id` is what upstream's object identity is.
#[derive(Debug, Clone)]
pub(crate) struct Message {
    pub id: u64,
    pub kind: MessageKind,
}

impl Message {
    pub fn to(&self) -> Option<usize> {
        match &self.kind {
            MessageKind::Records { to, .. } | MessageKind::Answer { to, .. } => Some(*to),
            MessageKind::Change { .. } => None,
        }
    }

    pub fn is_change(&self) -> bool {
        matches!(self.kind, MessageKind::Change { .. })
    }
}

/// How a network is made (`SyncNetworkOptions`).
#[derive(Debug, Clone, Default)]
pub(crate) struct NetworkOptions {
    pub devices: usize,
    /// A server that sets `n`, answers, and forwards what it stores.
    pub server: bool,
    /// Each device's author, its records checked as theirs where they
    /// arrive.
    pub authors: Vec<Option<SyncAuthorContext>>,
    /// Each device's name prefix.
    pub prefixes: Vec<Option<String>>,
    /// The file's annotations, when not [`file_annotations`].
    pub file: Option<Vec<SimAnnotation>>,
}

/// How often a delivery repeats records or refuses a change.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DeliveryOdds {
    pub repeat: f64,
    pub refuse: f64,
}

/// Devices, the messages between them, and the server when there is one
/// (`SyncNetwork`).
pub(crate) struct SyncNetwork {
    pub file: Rc<SimFile>,
    pub devices: Vec<SimDevice>,
    pub server: Option<SimServer>,
    pub pending: Vec<Message>,
    /// Every record a device sent.
    pub sent: Vec<SyncRecord>,
    authors: Vec<Option<SyncAuthorContext>>,
    next_id: u64,
}

impl SyncNetwork {
    pub fn new(options: NetworkOptions) -> Self {
        let file = Rc::new(SimFile::new(options.file));
        let server = options.server.then(SimServer::default);
        let devices = (0..options.devices)
            .map(|index| {
                SimDevice::new(
                    &format!("s{index}"),
                    file.clone(),
                    server.is_some(),
                    options.authors.get(index).cloned().flatten(),
                    options.prefixes.get(index).cloned().flatten(),
                )
            })
            .collect();
        Self {
            file,
            devices,
            server,
            pending: Vec::new(),
            sent: Vec::new(),
            authors: options.authors,
            next_id: 0,
        }
    }

    pub fn with_devices(devices: usize) -> Self {
        Self::new(NetworkOptions { devices, ..NetworkOptions::default() })
    }

    fn push(&mut self, kind: MessageKind) {
        self.next_id += 1;
        self.pending.push(Message { id: self.next_id, kind });
    }

    fn author_of(&self, index: usize) -> Option<SyncAuthorContext> {
        self.authors.get(index).cloned().flatten()
    }

    /// Make an edit on device `index` and send what it wrote.
    pub fn edit(
        &mut self,
        index: usize,
        make: impl FnOnce(&mut SimDevice) -> Option<SimChange>,
    ) -> Option<SimChange> {
        let change = make(&mut self.devices[index])?;
        if change.records.is_empty() {
            return Some(change);
        }
        self.sent.extend(change.records.iter().cloned());
        let records = Rc::new(change.records.clone());
        if self.server.is_some() {
            self.push(MessageKind::Change { from: index, op_id: change.op_id.clone(), records });
        } else {
            for to in 0..self.devices.len() {
                if to != index {
                    self.push(MessageKind::Records { to, from: index, records: records.clone() });
                }
            }
        }
        Some(change)
    }

    /// The messages that can arrive next: a device's changes reach the server
    /// in the order it sent them.
    pub fn deliverable(&self) -> Vec<Message> {
        let mut first_change = HashSet::new();
        self.pending
            .iter()
            .filter(|message| match &message.kind {
                MessageKind::Change { from, .. } => first_change.insert(*from),
                _ => true,
            })
            .cloned()
            .collect()
    }

    /// Deliver one message; `repeat` leaves a copy of records to arrive
    /// again.
    pub fn deliver(
        &mut self,
        message: &Message,
        refuse: bool,
        repeat: bool,
    ) -> Option<SyncApplyResult> {
        let is_records = matches!(message.kind, MessageKind::Records { .. });
        if !repeat || !is_records {
            let at = self.pending.iter().position(|pending| pending.id == message.id).unwrap();
            self.pending.remove(at);
        }
        match &message.kind {
            MessageKind::Records { to, from, records } => {
                // What a server forwards it has checked: its rows are trusted.
                let author = if self.server.is_some() { None } else { self.author_of(*from) };
                Some(self.devices[*to].receive(records, author.as_ref()))
            }
            MessageKind::Answer { to, op_id, answer } => {
                Some(self.devices[*to].answer(op_id, answer.rows()))
            }
            MessageKind::Change { from, op_id, records } => {
                let (answer, stored) = self.server.as_mut().unwrap().take(records, refuse);
                self.push(MessageKind::Answer {
                    to: *from,
                    op_id: op_id.clone(),
                    answer: Rc::new(answer),
                });
                if !stored.is_empty() {
                    let stored = Rc::new(stored);
                    for to in 0..self.devices.len() {
                        if to != *from {
                            self.push(MessageKind::Records {
                                to,
                                from: *from,
                                records: stored.clone(),
                            });
                        }
                    }
                }
                None
            }
        }
    }

    /// Deliver the messages to device `to` in the order given by `pick`
    /// (an index into the messages), oldest first by default.
    pub fn deliver_to(&mut self, to: usize, mut pick: impl FnMut(&[Message]) -> usize) {
        loop {
            let messages: Vec<Message> =
                self.deliverable().into_iter().filter(|message| message.to() == Some(to)).collect();
            if messages.is_empty() {
                return;
            }
            let chosen = messages[pick(&messages)].clone();
            self.deliver(&chosen, false, false);
        }
    }

    pub fn deliver_to_oldest_first(&mut self, to: usize) {
        self.deliver_to(to, |_| 0);
    }

    /// Deliver to the server everything sent to it, oldest first, refusing
    /// the changes `refuse` names.
    pub fn deliver_to_server(&mut self, refuse: impl Fn(&str) -> bool) {
        loop {
            let Some(change) = self.deliverable().into_iter().find(Message::is_change) else {
                return;
            };
            let MessageKind::Change { op_id, .. } = &change.kind else { unreachable!() };
            let refused = refuse(op_id);
            self.deliver(&change, refused, false);
        }
    }

    /// Deliver every message in a random order, some of them twice.
    pub fn deliver_all(&mut self, random: &mut Random, odds: DeliveryOdds) {
        while !self.pending.is_empty() {
            self.deliver_one(random, odds);
        }
    }

    /// Deliver one message chosen at random.
    pub fn deliver_one(&mut self, random: &mut Random, odds: DeliveryOdds) {
        let message = random.pick(&self.deliverable());
        let repeat = random.chance(odds.repeat);
        let refuse = random.chance(odds.refuse);
        self.deliver(&message, refuse, repeat);
    }

    /// The records that stand: the server's rows, or the latest of what every
    /// device sent.
    pub fn standing(&self) -> IndexMap<String, SyncRecord> {
        match &self.server {
            Some(server) => server.rows.clone(),
            None => latest_of(&self.sent),
        }
    }

    /// Panics, naming what differs, unless every device ends as the records
    /// say.
    pub fn expect_converged(&self) {
        if !self.pending.is_empty() {
            panic!("{} messages still pending", self.pending.len());
        }
        let expected = expected_of(&self.standing(), &self.file);
        for device in &self.devices {
            let actual = device.snapshot();
            let mut problems = differences(&expected, &actual);
            if !device.unanswered_ops.is_empty() {
                let ops: Vec<&String> = device.unanswered_ops.keys().collect();
                problems.push(format!("unanswered changes: {}", join(&ops)));
            }
            if let Some(server) = &device.state.server {
                if !server.unanswered.is_empty() {
                    let keys: Vec<&String> = server.unanswered.keys().collect();
                    problems.push(format!("unanswered writes: {}", join(&keys)));
                }
                if !server.kept_aside.is_empty() {
                    let keys: Vec<&String> = server.kept_aside.keys().collect();
                    problems.push(format!("kept aside: {}", join(&keys)));
                }
            }
            if !problems.is_empty() {
                panic!("{} differs from the records:\n  {}", device.session, problems.join("\n  "));
            }
        }
    }
}

fn join(items: &[&String]) -> String {
    items.iter().map(|item| item.as_str()).collect::<Vec<_>>().join(", ")
}

/// `JSON.stringify(value ?? null)`.
fn text_of(value: Option<&Value>) -> String {
    json_text(value.unwrap_or(&Value::Null))
}

/// What differs between two snapshots, one line per key (`differences`).
pub(crate) fn differences(expected: &Value, actual: &Value) -> Vec<String> {
    let mut keys: IndexSet<String> = IndexSet::new();
    for snapshot in [expected, actual] {
        for part in ["shown", "waiting", "deleted"] {
            keys.extend(snapshot[part].as_object().unwrap().keys().cloned());
        }
    }
    let mut keys: Vec<String> = keys.into_iter().collect();
    keys.sort_by(|left, right| utf16_cmp(left, right));
    let mut problems = Vec::new();
    for key in keys {
        let want = text_of(expected["shown"].get(&key));
        let have = text_of(actual["shown"].get(&key));
        if want != have {
            problems.push(format!("shown {key}: expected {want}, got {have}"));
        }
        let want = text_of(expected["waiting"].get(&key));
        let have = text_of(actual["waiting"].get(&key));
        if want != have {
            problems.push(format!("waiting {key}: expected {want}, got {have}"));
        }
        let deleted = |snapshot: &Value| {
            snapshot["deleted"].get(&key).map_or_else(|| "not deleted".to_owned(), json_text)
        };
        let (want, have) = (deleted(expected), deleted(actual));
        if want != have {
            problems.push(format!("deleted {key}: expected {want}, got {have}"));
        }
    }
    problems
}

/// What differs between every two of `devices`, checked as their authors'
/// writes (`disagreements`). An annotation whose standing record on a
/// device is that device's own undo or redo may differ there in
/// `modifiedBy` alone.
pub(crate) fn disagreements(devices: &[SimDevice]) -> Vec<String> {
    disagreements_among(&devices.iter().collect::<Vec<_>>())
}

/// [`disagreements`] among some of a network's devices.
pub(crate) fn disagreements_among(devices: &[&SimDevice]) -> Vec<String> {
    let mut problems = Vec::new();
    for (index, left) in devices.iter().enumerate() {
        for right in &devices[index + 1..] {
            let undone: HashSet<String> =
                left.own_undo_keys().union(&right.own_undo_keys()).cloned().collect();
            let pair = differences(
                &without_modified_by(&left.snapshot(), &undone),
                &without_modified_by(&right.snapshot(), &undone),
            );
            problems.extend(
                pair.into_iter()
                    .map(|problem| format!("{} and {}: {problem}", left.session, right.session)),
            );
        }
    }
    problems
}

/// `snapshot` with `modifiedBy` left out of the annotations under `keys`,
/// shown or waiting.
fn without_modified_by(snapshot: &Value, keys: &HashSet<String>) -> Value {
    let mut snapshot = snapshot.clone();
    for (key, data) in snapshot["shown"].as_object_mut().unwrap() {
        if keys.contains(key)
            && let Some(data) = data.as_object_mut()
        {
            data.shift_remove("modifiedBy");
        }
    }
    for (key, entry) in snapshot["waiting"].as_object_mut().unwrap() {
        if keys.contains(key)
            && let Some(data) = entry.get_mut("data").and_then(Value::as_object_mut)
        {
            data.shift_remove("modifiedBy");
        }
    }
    snapshot
}

/// Names an app may give besides the names of keys the device has, so two
/// annotations may share one (`RANDOM_NAMES`).
pub(crate) const RANDOM_NAMES: [&str; 4] = ["pool-a", "pool-b", "file-note", "file-reply"];

/// The names of the named keys `device` has.
fn held_names_of(device: &SimDevice) -> Vec<String> {
    device
        .state
        .records
        .keys()
        .cloned()
        .chain(device.shown_keys())
        .filter_map(|key| match decode_sync_key(&key) {
            Some(SyncKey::Named { name, .. }) => Some(name),
            _ => None,
        })
        .collect()
}

/// A name an app gives, to a new annotation or as a new `/NM`
/// (`randomName`).
pub(crate) fn random_name(device: &SimDevice, random: &mut Random) -> String {
    let held = held_names_of(device);
    if !held.is_empty() && random.chance(0.5) {
        random.pick(&held)
    } else {
        random.pick(&RANDOM_NAMES).to_owned()
    }
}

/// One random edit on `device`; `None` when the edit it chose can't be made
/// there (`randomEdit`). The numbers are drawn in upstream's order.
pub(crate) fn random_edit(device: &mut SimDevice, random: &mut Random) -> Option<SimChange> {
    let shown = device.shown_keys();
    let target = |device: &SimDevice,
                  random: &mut Random,
                  test: &dyn Fn(&SimAnnotation) -> bool| {
        let keys: Vec<String> =
            shown.iter().filter(|key| test(device.annotation_at(key).unwrap())).cloned().collect();
        (!keys.is_empty()).then(|| random.pick(&keys))
    };
    let any = |_: &SimAnnotation| true;
    let not_popup = |annotation: &SimAnnotation| subtype_of(annotation) != "popup";
    let choice = random.int(100);
    if choice < 14 {
        let page = random.pick(&[page_a(), page_b()]);
        let subtype = random.pick(&["square", "circle", "text", "stamp"]).to_owned();
        let named = random.chance(0.6);
        let nm = random.chance(0.2).then(|| random_name(device, random));
        return device.create(CreateSpec {
            subtype: Some(subtype),
            page: Some(page),
            named: Some(named),
            nm,
            ..CreateSpec::default()
        });
    }
    if choice < 26 {
        let parent = target(device, random, &not_popup)?;
        let named = random.chance(0.6);
        return device.create(CreateSpec {
            reply_to: Some(parent),
            named: Some(named),
            ..CreateSpec::default()
        });
    }
    if choice < 34 {
        let parent = target(device, random, &|annotation| {
            not_popup(annotation) && !truthy(annotation.get("popup"))
        })?;
        let named = random.chance(0.4);
        return device.create(CreateSpec {
            popup_of: Some(parent),
            named: Some(named),
            ..CreateSpec::default()
        });
    }
    if choice < 50 {
        let key = target(device, random, &any)?;
        let contents = format!("{} wrote {}", device.session, random.int(1000));
        return device.update(&key, vec![("contents", Value::String(contents))]);
    }
    if choice < 58 {
        let key = target(device, random, &any)?;
        return device.update(&key, vec![("rect", rect_at(random.int(500) as u64))]);
    }
    if choice < 66 {
        let key = target(device, random, &|annotation| {
            matches!(subtype_of(annotation), "text" | "popup")
        })?;
        let open = random.chance(0.5);
        return device.set_open(&key, open);
    }
    if choice < 80 {
        let key = target(device, random, &any)?;
        return device.delete(&key);
    }
    if choice < 84 {
        return device.undo();
    }
    if choice < 88 {
        return device.redo();
    }
    if choice < 94 {
        let key = target(device, random, &|annotation| annotation.get("nm") != Some(&Value::Null))?;
        return device.remove_name(&key);
    }
    let key = target(device, random, &any)?;
    if random.chance(0.4) {
        let nm = random_name(device, random);
        device.rename(&key, Some(nm))
    } else {
        device.rename(&key, None)
    }
}

/// A run of random edits on random devices, with messages delivered in
/// between, then all of them (`randomRun`).
pub(crate) fn random_run(
    network: &mut SyncNetwork,
    random: &mut Random,
    edits: usize,
    odds: DeliveryOdds,
) {
    for _ in 0..edits {
        let index = random.int(network.devices.len());
        network.edit(index, |device| random_edit(device, random));
        let deliveries = random.int(4);
        let mut delivery = 0;
        while delivery < deliveries && !network.pending.is_empty() {
            network.deliver_one(random, odds);
            delivery += 1;
        }
    }
    network.deliver_all(random, odds);
}
