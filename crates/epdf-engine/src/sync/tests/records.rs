//! Port of `packages/engine/core/test/sync/records.test.ts`.

use std::cell::Cell;
use std::collections::HashSet;

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use crate::identity::AnnotationRef;
use crate::sync::records::{
    Annotation, SyncKeyAssignment, SyncKeyContext, SyncLocalContext, records_of,
};
use crate::sync::state::{SyncOrdering, SyncServerState, SyncUnansweredWrite, empty_sync_state};
use crate::sync::{SyncKey, SyncRecord, SyncRevision, encode_sync_key};

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 3 })
}

fn reference(object_number: u32) -> Value {
    json!({ "kind": "objectNumber", "page": page(), "objectNumber": object_number })
}

fn typed_ref(object_number: u32) -> AnnotationRef {
    serde_json::from_value(reference(object_number)).unwrap()
}

fn named(name: &str) -> SyncKey {
    SyncKey::from_value(&json!({ "kind": "named", "page": page(), "name": name })).unwrap()
}

fn spread(map: &mut Map<String, Value>, fields: Value) {
    for (field, value) in fields.as_object().unwrap() {
        map.insert(field.clone(), value.clone());
    }
}

fn annotation(object_number: u32, fields: Value) -> Annotation {
    let mut annotation = json!({
        "subtype": "square", "ref": reference(object_number), "page": page(), "nm": null,
        "reply": null, "popup": null, "contents": "",
    })
    .as_object()
    .unwrap()
    .clone();
    spread(&mut annotation, fields);
    annotation
}

fn ref_string(annotation: &Annotation) -> String {
    serde_json::from_value::<AnnotationRef>(annotation["ref"].clone()).unwrap().key()
}

/// A document: what it holds, what is gone, and the key of each ref.
#[derive(Default)]
struct Document {
    held: IndexMap<String, Annotation>,
    gone: IndexMap<String, Annotation>,
    keys: IndexMap<String, SyncKey>,
    /// By ref string, the annotations made with a `/NM` the engine minted.
    minted_names: HashSet<String>,
    minted: Cell<u32>,
}

impl Document {
    fn add(&mut self, item: Annotation, key: Option<SyncKey>) -> Annotation {
        self.held.insert(ref_string(&item), item.clone());
        if let Some(key) = key {
            self.keys.insert(ref_string(&item), key);
        }
        item
    }

    fn drop_refs(&mut self, refs: &[u32]) {
        for object_number in refs {
            let at = typed_ref(*object_number).key();
            let item = self.held.shift_remove(&at).unwrap();
            self.gone.insert(at, item);
        }
    }

    fn held_at(&self, object_number: u32) -> Annotation {
        self.held[&typed_ref(object_number).key()].clone()
    }
}

impl SyncKeyContext for Document {
    fn key_of(&self, item: &AnnotationRef) -> Option<SyncKey> {
        self.keys.get(&item.key()).cloned()
    }

    fn engine_minted_name(&self, item: &AnnotationRef, _name: &str) -> bool {
        self.minted_names.contains(&item.key())
    }

    fn mint_name(&self) -> String {
        self.minted.set(self.minted.get() + 1);
        format!("minted-{}", self.minted.get())
    }
}

impl SyncLocalContext for Document {
    fn session(&self) -> String {
        "s".into()
    }

    fn annotation_of(&self, item: &AnnotationRef) -> Option<Annotation> {
        self.held.get(&item.key()).or_else(|| self.gone.get(&item.key())).cloned()
    }

    fn resources_of(&self, item: &Annotation) -> Map<String, Value> {
        if item.get("subtype").and_then(Value::as_str) == Some("stamp") {
            json!({ "appearance": format!("sha256-{}", "a".repeat(64)) })
                .as_object()
                .unwrap()
                .clone()
        } else {
            Map::new()
        }
    }
}

fn event(event_type: &str, fields: Value) -> Value {
    let mut event = json!({
        "type": event_type, "page": page(),
        "origin": { "kind": "local", "sessionId": "s", "subject": null, "at": "" },
    });
    spread(event.as_object_mut().unwrap(), fields);
    event
}

fn created(item: &Annotation) -> Value {
    event(
        "annotations.created",
        json!({ "annotation": item, "meta": { "changedRefs": [item["ref"]] } }),
    )
}

fn updated(item: &Annotation, changed_refs: Option<Vec<Value>>) -> Value {
    let changed_refs = changed_refs.unwrap_or_else(|| vec![item["ref"].clone()]);
    event(
        "annotations.updated",
        json!({ "annotation": item, "meta": { "changedRefs": changed_refs } }),
    )
}

fn deleted(refs: &[u32]) -> Value {
    let refs: Vec<Value> = refs.iter().map(|object_number| reference(*object_number)).collect();
    event("annotations.deleted", json!({ "deleted": refs, "meta": { "changedRefs": refs } }))
}

fn restored(items: &[Annotation]) -> Value {
    let refs: Vec<Value> = items.iter().map(|item| item["ref"].clone()).collect();
    event("annotations.restored", json!({ "annotations": items, "meta": { "changedRefs": refs } }))
}

/// Ann's attribution, as a read returns it.
fn anns() -> Value {
    json!({ "author": "Ann", "userId": "ann", "createdBy": "ann", "modifiedBy": "bob", "groupId": "g1" })
}

fn with_anns(fields: Value) -> Value {
    let mut fields = fields;
    spread(fields.as_object_mut().unwrap(), anns());
    fields
}

/// Ann's note with a popup and a reply, each under its own name.
fn thread() -> Document {
    let mut document = Document::default();
    document.add(
        annotation(
            10,
            with_anns(
                json!({ "subtype": "text", "nm": "note", "popup": reference(11), "open": true }),
            ),
        ),
        Some(named("note")),
    );
    document.add(
        annotation(11, json!({ "subtype": "popup", "parent": reference(10), "open": true })),
        Some(named("popup")),
    );
    document.add(
        annotation(
            12,
            json!({ "subtype": "text", "nm": "reply", "reply": { "to": reference(10), "type": "reply" }, "open": false }),
        ),
        Some(named("reply")),
    );
    document
}

fn peer() -> crate::sync::state::SyncState {
    empty_sync_state(SyncOrdering::Client)
}

fn data_of(record: &SyncRecord) -> &Map<String, Value> {
    record.data().expect("data")
}

fn key_texts(records: &[SyncRecord]) -> Vec<String> {
    records.iter().map(|record| encode_sync_key(record.key().unwrap())).collect()
}

fn keys(records: &[SyncRecord]) -> Vec<SyncKey> {
    records.iter().map(|record| record.key().unwrap().clone()).collect()
}

// ts: packages/engine/core/test/sync/records.test.ts:108
#[test]
fn sends_an_annotation_made_as_one_record_under_the_name_the_engine_minted_linked_by_keys_without_its_ref()
 {
    let mut document = thread();
    let reply = document.add(
        annotation(13, json!({ "subtype": "text", "nm": "second", "reply": { "to": reference(10), "type": "reply" } })),
        None,
    );
    document.minted_names.insert(ref_string(&reply));
    let change = records_of(&[created(&reply)], &peer(), &document);
    assert_eq!(change.records.len(), 1);
    let record = &change.records[0];
    assert_eq!(record.key(), Some(&named("second")));
    assert_eq!(record.rev(), Some(&SyncRevision { n: 1.0, session: "s".into() }));
    assert_eq!(
        data_of(record)["reply"],
        json!({ "to": named("note").to_value(), "type": "reply" })
    );
    assert!(!data_of(record).contains_key("ref"));
    assert!(!data_of(record).contains_key("popup"));
    assert_eq!(
        change.keys,
        vec![SyncKeyAssignment { reference: typed_ref(13), key: Some(named("second")) }]
    );
}

// ts: packages/engine/core/test/sync/records.test.ts:126
#[test]
fn gives_an_annotation_made_without_a_name_a_key_name_that_stays_in_the_records_only() {
    let mut document = Document::default();
    let square = document.add(annotation(20, json!({})), None);
    let change = records_of(&[created(&square)], &peer(), &document);
    assert_eq!(change.records[0].key(), Some(&named("minted-1")));
    assert_eq!(data_of(&change.records[0])["nm"], Value::Null);
}

// ts: packages/engine/core/test/sync/records.test.ts:134
#[test]
fn sends_a_notes_popup_with_its_link_and_no_open_flag_and_a_note_without_its_popup() {
    let document = thread();
    let change = records_of(
        &[updated(&document.held_at(10), None), updated(&document.held_at(11), None)],
        &peer(),
        &document,
    );
    let (note, popup) = (&change.records[0], &change.records[1]);
    assert!(!data_of(note).contains_key("popup"));
    assert_eq!(data_of(note).get("open"), Some(&json!(true)));
    assert_eq!(data_of(popup).get("parent"), Some(&named("note").to_value()));
    assert!(!data_of(popup).contains_key("open"));
}

// ts: packages/engine/core/test/sync/records.test.ts:151
#[test]
fn keeps_the_open_flag_of_a_popup_whose_annotation_is_not_a_note() {
    let mut document = Document::default();
    document.add(annotation(20, json!({ "popup": reference(21) })), Some(named("square")));
    let popup = document.add(
        annotation(21, json!({ "subtype": "popup", "parent": reference(20), "open": true })),
        None,
    );
    let change = records_of(&[created(&popup)], &peer(), &document);
    assert_eq!(data_of(&change.records[0]).get("open"), Some(&json!(true)));
}

// ts: packages/engine/core/test/sync/records.test.ts:162
#[test]
fn sends_the_note_too_when_a_popups_update_wrote_the_open_flag_they_share() {
    let document = thread();
    let popup = document.held_at(11);
    let change = records_of(
        &[updated(&popup, Some(vec![reference(11), reference(10)]))],
        &peer(),
        &document,
    );
    assert_eq!(key_texts(&change.records), vec!["named:3:popup", "named:3:note"]);
    let alone = records_of(&[updated(&popup, None)], &peer(), &document);
    assert_eq!(alone.records.len(), 1);
}

// ts: packages/engine/core/test/sync/records.test.ts:178
#[test]
fn sends_one_record_for_an_annotation_a_change_wrote_twice_its_last_state() {
    let document = thread();
    let first = annotation(10, json!({ "subtype": "text", "nm": "note", "contents": "first" }));
    let last = annotation(10, json!({ "subtype": "text", "nm": "note", "contents": "last" }));
    let change = records_of(&[updated(&first, None), updated(&last, None)], &peer(), &document);
    assert_eq!(change.records.len(), 1);
    assert_eq!(data_of(&change.records[0])["contents"], json!("last"));
}

// ts: packages/engine/core/test/sync/records.test.ts:187
#[test]
fn sends_a_delete_for_the_annotation_it_names_and_lists_what_went_with_it_with_its_data() {
    let mut document = thread();
    document.drop_refs(&[10, 11, 12]);
    let change = records_of(&[deleted(&[10, 12, 11])], &peer(), &document);
    let expected = SyncRecord::from_value(json!({
        "type": "annotation",
        "key": named("note").to_value(),
        "rev": { "n": 1, "session": "s" },
        "owner": { "author": "Ann", "userId": "ann", "createdBy": "ann", "groupId": "g1" },
        "data": null,
        "resources": {},
    }));
    assert_eq!(change.records, vec![expected]);
    let removed: Vec<SyncKey> = change.removed.iter().map(|removed| removed.key.clone()).collect();
    assert_eq!(removed, vec![named("reply"), named("popup")]);
    assert_eq!(
        change.removed[0].data["reply"],
        json!({ "to": named("note").to_value(), "type": "reply" })
    );
    assert!(!change.removed[1].data.contains_key("open"));
    assert_eq!(
        change.keys,
        [10, 12, 11]
            .into_iter()
            .map(|object_number| SyncKeyAssignment {
                reference: typed_ref(object_number),
                key: None
            })
            .collect::<Vec<_>>()
    );
    assert!(change.unlinked.is_empty());
}

// ts: packages/engine/core/test/sync/records.test.ts:216
#[test]
fn lists_the_annotation_a_deleted_popup_showed_whose_place_another_popup_may_take() {
    let mut document = thread();
    document.drop_refs(&[11]);
    let change = records_of(&[deleted(&[11])], &peer(), &document);
    assert_eq!(change.unlinked, vec![named("note")]);
}

// ts: packages/engine/core/test/sync/records.test.ts:223
#[test]
fn sends_an_undo_of_a_delete_as_a_record_for_the_annotation_it_names_and_lists_what_came_back() {
    let document = thread();
    let items: Vec<Annotation> =
        [10, 12, 11].into_iter().map(|object_number| document.held_at(object_number)).collect();
    let change = records_of(&[restored(&items)], &peer(), &document);
    assert_eq!(keys(&change.records), vec![named("note")]);
    assert_eq!(change.restored, vec![named("reply"), named("popup")]);
    let assigned: Vec<Option<SyncKey>> =
        change.keys.iter().map(|assignment| assignment.key.clone()).collect();
    assert_eq!(assigned, vec![Some(named("note")), Some(named("reply")), Some(named("popup"))]);
}

// ts: packages/engine/core/test/sync/records.test.ts:238
#[test]
fn sends_a_new_name_as_one_record_under_the_same_key_and_nothing_for_its_popup_or_its_reply() {
    let mut document = thread();
    let renamed = annotation(
        10,
        with_anns(
            json!({ "subtype": "text", "nm": "renamed", "popup": reference(11), "open": true }),
        ),
    );
    document.add(renamed.clone(), Some(named("note")));
    let change = records_of(&[updated(&renamed, None)], &peer(), &document);
    assert_eq!(key_texts(&change.records), vec!["named:3:note"]);
    let data = data_of(&change.records[0]);
    assert_eq!(
        (data.get("nm"), data.get("userId")),
        (Some(&json!("renamed")), Some(&json!("ann")))
    );
    assert!(change.keys.is_empty());
}

// ts: packages/engine/core/test/sync/records.test.ts:254
#[test]
fn keys_an_annotation_made_with_a_name_the_caller_gave_by_a_name_of_its_own_keeping_its_nm() {
    let mut document = thread();
    // A name nobody has, a name another annotation has, and one name twice
    // in one change.
    let free = document.add(annotation(20, json!({ "nm": "given" })), None);
    let taken = document.add(annotation(21, json!({ "nm": "note" })), None);
    let first = document.add(annotation(22, json!({ "nm": "twice" })), None);
    let second = document.add(annotation(23, json!({ "nm": "twice" })), None);
    let change = records_of(
        &[created(&free), created(&taken), created(&first), created(&second)],
        &peer(),
        &document,
    );
    let minted: Vec<SyncKey> =
        ["minted-1", "minted-2", "minted-3", "minted-4"].into_iter().map(named).collect();
    assert_eq!(keys(&change.records), minted);
    let names: Vec<Value> =
        change.records.iter().map(|record| data_of(record)["nm"].clone()).collect();
    assert_eq!(names, vec![json!("given"), json!("note"), json!("twice"), json!("twice")]);
}

// ts: packages/engine/core/test/sync/records.test.ts:277
#[test]
fn keeps_the_key_of_an_annotation_whose_name_is_removed() {
    let mut document = thread();
    let unnamed = annotation(
        10,
        json!({ "subtype": "text", "nm": null, "popup": reference(11), "open": true }),
    );
    document.add(unnamed.clone(), Some(named("note")));
    let change = records_of(&[updated(&unnamed, None)], &peer(), &document);
    assert_eq!(keys(&change.records), vec![named("note")]);
    assert_eq!(data_of(&change.records[0])["nm"], Value::Null);
}

// ts: packages/engine/core/test/sync/records.test.ts:286
#[test]
fn keeps_a_base_key_when_the_annotation_gets_a_name() {
    let mut document = Document::default();
    let base = SyncKey::Base { annotation_ref: typed_ref(30) };
    let square = document.add(annotation(30, json!({ "nm": "given" })), Some(base.clone()));
    let change = records_of(&[updated(&square, None)], &peer(), &document);
    assert_eq!(keys(&change.records), vec![base]);
}

// ts: packages/engine/core/test/sync/records.test.ts:294
#[test]
fn sends_a_stamps_resources_beside_its_data() {
    let mut document = Document::default();
    let stamp = document.add(annotation(40, json!({ "subtype": "stamp", "nm": "stamp" })), None);
    let change = records_of(&[created(&stamp)], &peer(), &document);
    assert_eq!(
        Value::Object(change.records[0].resources()),
        json!({ "appearance": format!("sha256-{}", "a".repeat(64)) })
    );
}

// ts: packages/engine/core/test/sync/records.test.ts:301
#[test]
fn sends_nothing_for_widgets_stacking_order_or_whole_document_changes() {
    let mut document = Document::default();
    let widget = document.add(annotation(50, json!({ "subtype": "widget" })), None);
    let change = records_of(
        &[
            created(&widget),
            updated(&widget, None),
            event("annotations.reordered", json!({ "order": [] })),
            event("pages.rotated", json!({ "pages": [page()] })),
        ],
        &peer(),
        &document,
    );
    assert!(change.records.is_empty());
    assert!(change.keys.is_empty());
}

// ts: packages/engine/core/test/sync/records.test.ts:318
#[test]
fn numbers_each_record_one_past_the_highest_n_the_device_has_seen_for_its_key() {
    let document = thread();
    let mut state = peer();
    let stored = SyncRecord::from_value(json!({
        "type": "annotation", "key": named("note").to_value(), "rev": { "n": 4, "session": "x" },
        "data": null, "resources": {},
    }));
    state.records.insert("named:3:note".into(), std::rc::Rc::new(stored));
    state.server = Some(SyncServerState {
        kept_aside: IndexMap::new(),
        unanswered: IndexMap::from([(
            "named:3:note".to_owned(),
            vec![SyncUnansweredWrite {
                submission_id: "op".into(),
                rev: SyncRevision { n: 7.0, session: "s".into() },
            }],
        )]),
    });
    let note = document.held_at(10);
    let records = records_of(&[updated(&note, None)], &state, &document).records;
    assert_eq!(records[0].rev(), Some(&SyncRevision { n: 8.0, session: "s".into() }));
}
