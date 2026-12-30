//! Records applied as an author's writes: checked against the author's
//! scope, stamped with the author's identity, and kept with it while they
//! wait (`packages/engine/main/test/sync-author.test.ts`). The file's page
//! is turned 90 degrees, as upstream's is.
//!
//! Upstream's `{ author: undefined }` and `{ author: null }` are one case
//! here: a Rust option has no `undefined` beside `null`. Upstream's input
//! changed while its apply is queued is a value the caller owns in Rust.

mod common;

use common::sync_network::*;
use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::features::sync::client::{SyncApplyOptions, SyncChangeInput};
use epdf_engine::sync::encode_sync_key;
use epdf_engine::sync::types::{SyncChange, SyncDrop, SyncDropReason, SyncRecord, SyncSnapshot};
use serde_json::{Value, json};

struct Fixture {
    engine: Engine,
    file: SyncFile,
}

fn fixture() -> Fixture {
    let engine = Engine::default();
    let file = sync_file_turned(&engine, 90);
    Fixture { engine, file }
}

/// `{ sync: 'client', scope: ['*'], ...options }`.
#[derive(Default)]
struct Open {
    user: Option<(&'static str, &'static str)>,
    scope: Option<Vec<&'static str>>,
    prefix: Option<&'static str>,
    sync: Option<Option<SyncOrder>>,
}

impl Fixture {
    fn try_open(&self, options: Open) -> Result<Doc, EngineError> {
        let open = OpenOptions {
            sync: options.sync.unwrap_or(Some(SyncOrder::Client)),
            user_id: options.user.map(|(user, _)| user.to_owned()),
            display_name: options.user.map(|(_, name)| name.to_owned()),
            scope: options.scope.map(|scope| scope.iter().map(|s| s.to_string()).collect()),
            prefix: options.prefix.map(str::to_owned),
        };
        self.engine.open("sync-author", Source::Bytes(&self.file.bytes), &open)
    }

    fn open(&self, options: Open) -> Doc {
        self.try_open(options).expect("open")
    }

    /// A real annotation record, submitted with someone else's attribution.
    fn submission(&self) -> SyncSnapshot {
        let mut source = self.open(Open { user: Some(("impostor", "Forged")), ..Open::default() });
        source.create(&self.file.page, note()).unwrap();
        let mut snapshot = source.snapshot().unwrap();
        let key = json!({ "kind": "named", "page": self.file.page, "name": "alice:note" });
        snapshot.records = vec![snapshot.records[0].with("key", key)];
        snapshot
    }
}

const RECEIVE_SCOPE: [&str; 4] =
    ["doc.open", "doc.annotate.read", "doc.annotate.modify", "doc.annotate.import"];
const REVIEWER_SCOPE: [&str; 3] =
    ["annotations:create:self", "annotations:update:self", "annotations:delete:self"];

/// `reviewer(userId)`.
fn reviewer(user: &str) -> Value {
    json!({ "identity": { "userId": user, "displayName": user.to_uppercase() },
        "scope": REVIEWER_SCOPE, "namePrefix": format!("{user}:") })
}

fn alice() -> Value {
    reviewer("alice")
}

fn bob() -> Value {
    reviewer("bob")
}

fn admin() -> Value {
    let mut admin = reviewer("admin");
    admin["scope"] = json!(["*"]);
    admin
}

fn by(author: Value) -> SyncApplyOptions {
    SyncApplyOptions { author: Some(author), ..SyncApplyOptions::default() }
}

fn note() -> Value {
    json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "original" })
}

fn edit(record: &SyncRecord, n: u32, contents: Option<&str>) -> SyncRecord {
    let data = match contents {
        None => Value::Null,
        Some(contents) => {
            let mut data = record.data().cloned().unwrap();
            data.insert("contents".into(), json!(contents));
            Value::Object(data)
        }
    };
    record.with("rev", json!({ "n": n, "session": "remote" })).with("data", data)
}

fn with_records(change: &SyncSnapshot, records: Vec<SyncRecord>) -> SyncChangeInput {
    SyncChangeInput::Snapshot(SyncSnapshot { records, ..change.clone() })
}

fn key_of(record: &SyncRecord) -> String {
    encode_sync_key(record.key().unwrap())
}

/// `toMatchObject`, a number by its value.
fn assert_matches(actual: &Value, expected: &Value) {
    for (field, value) in expected.as_object().unwrap() {
        let shown = actual.get(field).unwrap_or(&Value::Null);
        if value.is_object() && shown.is_object() {
            assert_matches(shown, value);
        } else {
            assert_semantic_eq(shown, value, &format!("{field} of {actual}"));
        }
    }
}

fn reasons(result: &epdf_engine::sync::types::SyncApplyResult) -> Vec<String> {
    result.dropped.iter().map(|drop| drop.reason.as_str().to_owned()).collect()
}

fn forbidden(error: EngineError) {
    assert_eq!(error.code, EngineErrorCode::Forbidden, "{error:?}");
}

#[test]
fn the_checked_identity_reaches_the_pdf_remote_event_and_snapshot_leaving_the_input_unchanged() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.open(Open::default());
    let change = f.submission();
    let options = SyncApplyOptions { origin: Some(json!({ "sessionId": "relay" })), ..by(alice()) };
    let result = doc.apply_input(&SyncChangeInput::Snapshot(change.clone()), &options).unwrap();
    assert_eq!(result.applied, change.records);
    assert_eq!(change.records[0].data().unwrap()["userId"], "impostor");
    let owner = json!({ "author": "ALICE", "userId": "alice", "createdBy": "alice", "modifiedBy": "alice" });
    assert_matches(&doc.shown_at(page, &key_of(&change.records[0])).unwrap(), &owner);
    assert_matches(
        &Value::Object(doc.snapshot().unwrap().records[0].data().cloned().unwrap()),
        &owner,
    );
    let created = doc.events_of("annotations.created");
    let event = created.first().expect("an annotations.created event");
    assert_matches(
        event,
        &json!({ "origin": { "kind": "remote", "sessionId": "relay" }, "annotation": owner }),
    );
}

#[test]
fn a_reviewer_cannot_edit_delete_or_resurrect_another_authors_annotation() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.open(Open::default());
    let change = f.submission();
    let record = change.records[0].clone();
    doc.apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(alice())).unwrap();
    let apply = |doc: &mut Doc, author: Value, records: Vec<SyncRecord>| {
        doc.apply_input(&with_records(&change, records), &by(author)).unwrap()
    };
    let denied =
        apply(&mut doc, bob(), vec![edit(&record, 2, Some("forged")), edit(&record, 3, None)]);
    assert_eq!(reasons(&denied), vec!["permission-denied", "permission-denied"]);
    assert_eq!(doc.snapshot().unwrap().records[0].data().unwrap()["contents"], "original");
    let deleted = edit(&record, 2, None).with(
        "owner",
        json!({ "userId": "bob", "author": null, "createdBy": "bob", "groupId": null }),
    );
    assert_eq!(apply(&mut doc, admin(), vec![deleted.clone()]).applied, vec![deleted]);
    assert_eq!(doc.snapshot().unwrap().records[0].as_value()["owner"]["userId"], "alice");
    let refused = apply(&mut doc, bob(), vec![edit(&record, 3, Some("mine"))]);
    assert_eq!(reasons(&refused), vec!["permission-denied"]);
    assert_eq!(doc.ref_of(record.key().unwrap()).unwrap(), None);
    apply(&mut doc, admin(), vec![edit(&record, 3, Some("restored"))]);
    assert_matches(
        &doc.shown_at(page, &key_of(&record)).unwrap(),
        &json!({ "contents": "restored", "userId": "alice", "modifiedBy": "admin" }),
    );
}

#[test]
fn only_generated_names_get_the_prefix_and_every_new_sync_key_keeps_it_through_a_rename() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.open(Open { prefix: Some("alice:"), ..Open::default() });
    for nm in [None, Some(json!("picked")), Some(Value::Null)] {
        let mut data = note();
        if let Some(nm) = &nm {
            data["nm"] = nm.clone();
        }
        let made = doc.create(page, data).unwrap();
        let reference = made["annotation"]["ref"].clone();
        let key = doc.key_of(&reference).unwrap().unwrap().to_value();
        assert_eq!(key["kind"], "named");
        assert!(
            key["name"].as_str().unwrap().starts_with("alice:")
                && key["name"].as_str().unwrap().len() > 6,
            "{key}"
        );
        match &nm {
            None => assert_eq!(key["name"], made["annotation"]["nm"]),
            Some(nm) => assert_eq!(&made["annotation"]["nm"], nm),
        }
        let renamed = format!(
            "renamed-{}",
            nm.as_ref()
                .map_or("undefined".to_owned(), |nm| nm.as_str().unwrap_or("null").to_owned())
        );
        doc.update(&reference, json!({ "nm": renamed })).unwrap();
        assert_eq!(doc.key_of(&reference).unwrap().unwrap().to_value(), key);
    }
    let mut peer = f.open(Open::default());
    let snapshot = doc.snapshot().unwrap();
    assert_eq!(
        peer.apply_input(&SyncChangeInput::Snapshot(snapshot), &by(alice())).unwrap().applied.len(),
        3
    );
}

#[test]
fn creating_a_popup_needs_update_rights_on_the_note_only_when_its_open_flag_changes() {
    let f = fixture();
    let page = &f.file.page;
    let scope: Vec<&str> =
        RECEIVE_SCOPE.iter().copied().chain(["doc.download"]).chain(REVIEWER_SCOPE).collect();
    let mut doc =
        f.open(Open { user: Some(("bob", "BOB")), scope: Some(scope), ..Open::default() });
    let change = f.submission();
    doc.apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(alice())).unwrap();
    let parent = doc.ref_of(change.records[0].key().unwrap()).unwrap().unwrap();
    let popup = |open: bool| json!({ "subtype": "popup", "rect": { "x": 200, "y": 200, "width": 120, "height": 60 }, "parent": parent, "open": open });
    let before = doc.snapshot().unwrap();
    forbidden(doc.create(page, popup(true)).unwrap_err());
    assert_eq!(doc.snapshot().unwrap(), before);
    let made = doc.create(page, popup(false)).unwrap();
    assert_matches(&made["annotation"], &json!({ "parent": parent, "open": false }));
    assert!(doc.snapshot().unwrap().records.contains(&before.records[0]));
}

#[test]
fn a_reviewer_receives_another_users_note_and_can_reply_and_edit_only_their_own_work() {
    let f = fixture();
    let page = &f.file.page;
    let mut writer =
        f.open(Open { user: Some(("alice", "ALICE")), prefix: Some("alice:"), ..Open::default() });
    let scope: Vec<&str> =
        RECEIVE_SCOPE.iter().copied().chain(["doc.download"]).chain(REVIEWER_SCOPE).collect();
    let mut reader = f.open(Open {
        user: Some(("bob", "BOB")),
        prefix: Some("bob:"),
        scope: Some(scope),
        ..Open::default()
    });
    writer.create(page, note()).unwrap();
    let change = writer.snapshot().unwrap();
    let applied =
        reader.apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(alice())).unwrap();
    assert_eq!(applied.applied, change.records);
    let parent = reader.ref_of(change.records[0].key().unwrap()).unwrap().expect("the note");
    forbidden(reader.update(&parent, json!({ "contents": "overwrite" })).unwrap_err());
    forbidden(reader.delete(&parent).unwrap_err());

    let replies = reader.listen();
    let mut reply = note();
    reply["contents"] = json!("reply");
    reply["reply"] = json!({ "to": parent });
    let made = reader.create(page, reply).unwrap();
    reader.update(&made["annotation"]["ref"], json!({ "contents": "edited" })).unwrap();
    assert_eq!(replies.borrow().len(), 2);
    let sent: Vec<SyncChange> = replies.borrow().clone();
    for reply in &sent {
        let result =
            writer.apply_input(&SyncChangeInput::Change(reply.clone()), &by(bob())).unwrap();
        assert_eq!(result.applied, reply.records);
    }
    assert_eq!(reader.annotations_by_key(page), writer.annotations_by_key(page));
    assert_eq!(
        sorted_snapshot(&reader.snapshot().unwrap()),
        sorted_snapshot(&writer.snapshot().unwrap())
    );
    reader.delete(&made["annotation"]["ref"]).unwrap();
    assert_eq!(replies.borrow().len(), 3);
    let deletion = replies.borrow()[2].clone();
    let result =
        writer.apply_input(&SyncChangeInput::Change(deletion.clone()), &by(bob())).unwrap();
    assert_eq!(result.applied, deletion.records);
    assert_eq!(reader.ref_of(change.records[0].key().unwrap()).unwrap(), Some(parent));
    assert_eq!(reader.annotations_by_key(page), writer.annotations_by_key(page));
}

#[test]
fn a_watch_only_handle_can_receive_changes_with_all_three_local_actions_restricted() {
    let f = fixture();
    let page = &f.file.page;
    let scope: Vec<&str> = RECEIVE_SCOPE
        .iter()
        .copied()
        .chain([
            "annotations:create:group=unused",
            "annotations:update:group=unused",
            "annotations:delete:group=unused",
        ])
        .collect();
    let mut doc =
        f.open(Open { user: Some(("bob", "BOB")), scope: Some(scope), ..Open::default() });
    let change = f.submission();
    let applied =
        doc.apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(alice())).unwrap();
    assert_eq!(applied.applied, change.records);
    let reference = doc.ref_of(change.records[0].key().unwrap()).unwrap().expect("a ref");
    forbidden(doc.create(page, note()).unwrap_err());
    let mut grouped = note();
    grouped["groupId"] = json!("unused");
    forbidden(doc.create(page, grouped).unwrap_err());
    forbidden(doc.update(&reference, json!({ "contents": "overwrite" })).unwrap_err());
    forbidden(doc.delete(&reference).unwrap_err());
}

#[test]
fn peers_agree_on_the_owner_of_an_import() {
    for attribution in ["restore", "stamp"] {
        let f = fixture();
        let page = &f.file.page;
        let mut source = f.open(Open { user: Some(("alice", "ALICE")), ..Open::default() });
        let made = source.create(page, note()).unwrap();
        let bundle = source.export(Some(&[made["annotation"]["ref"].clone()]));
        let mut importer =
            f.open(Open { user: Some(("bob", "BOB")), prefix: Some("bob:"), ..Open::default() });
        let mut peer = f.open(Open::default());
        importer.import(bundle, attribution).unwrap();
        let snapshot = importer.snapshot().unwrap();
        assert_eq!(snapshot.records.len(), 1);
        let options = if attribution == "stamp" { by(bob()) } else { SyncApplyOptions::default() };
        let result =
            peer.apply_input(&SyncChangeInput::Snapshot(snapshot.clone()), &options).unwrap();
        assert_eq!(result.applied, snapshot.records);
        let owner = if attribution == "restore" { "alice" } else { "bob" };
        let imported_by = if attribution == "restore" { json!("bob") } else { Value::Null };
        for doc in [&mut importer, &mut peer] {
            assert_matches(
                &doc.shown_at(page, &key_of(&snapshot.records[0])).unwrap(),
                &json!({ "userId": owner, "createdBy": owner, "modifiedBy": owner, "importedBy": imported_by }),
            );
        }
        assert_eq!(peer.snapshot().unwrap(), snapshot, "{attribution}");
    }
}

#[test]
fn a_create_without_the_writers_agreed_prefix_waits_for_an_owner() {
    let f = fixture();
    let mut writer = f.open(Open { user: Some(("alice", "ALICE")), ..Open::default() });
    writer.create(&f.file.page, note()).unwrap();
    let change = writer.snapshot().unwrap();
    let mut peer = f.open(Open::default());
    let result =
        peer.apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(alice())).unwrap();
    assert_eq!(result.waiting, change.records);
    assert_eq!(peer.ref_of(change.records[0].key().unwrap()).unwrap(), None);
}

#[test]
fn only_an_app_authorized_receiver_can_import_even_with_a_privileged_author() {
    let f = fixture();
    let change = f.submission();
    for grant in ["doc.annotate.modify", "doc.annotate.import"] {
        let mut doc = f.open(Open {
            scope: Some(vec!["doc.open", "doc.annotate.read", grant]),
            ..Open::default()
        });
        for options in [SyncApplyOptions::default(), by(admin())] {
            forbidden(
                doc.apply_input(&SyncChangeInput::Snapshot(change.clone()), &options).unwrap_err(),
            );
        }
        assert_eq!(doc.ref_of(change.records[0].key().unwrap()).unwrap(), None);
    }
}

#[test]
fn bad_author_options_fail_the_call_without_falling_back_to_a_trusted_restore() {
    let f = fixture();
    let mut doc = f.open(Open::default());
    let change = f.submission();
    let mut no_identity = alice();
    no_identity["identity"] = json!({});
    let mut bad_scope = alice();
    bad_scope["scope"] = json!(["doc.invalid"]);
    let mut empty_prefix = alice();
    empty_prefix["namePrefix"] = json!("");
    // What a relay sends that looked the sender's prefix up and found none.
    let mut null_prefix = alice();
    null_prefix["namePrefix"] = Value::Null;
    let mut no_scope = alice();
    no_scope.as_object_mut().unwrap().remove("scope");
    for author in [no_identity, bad_scope, empty_prefix, null_prefix, no_scope, Value::Null] {
        let error = doc
            .apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(author.clone()))
            .unwrap_err();
        assert_eq!(error.code, EngineErrorCode::InvalidArg, "{author}: {error:?}");
    }
    assert!(doc.snapshot().unwrap().records.is_empty());
    doc.apply_snapshot(&change).unwrap();
    assert_eq!(doc.snapshot().unwrap().records[0].data().unwrap()["userId"], "impostor");
}

// ts: packages/engine/main/test/sync-author.test.ts:351
#[test]
fn a_later_edit_arriving_before_the_create_uses_the_captured_identity_and_scope_when_released() {
    let f = fixture();
    let page = &f.file.page;
    let change = f.submission();
    let record = change.records[0].clone();
    let mut doc = f.open(Open::default());
    let edited = edit(&record, 2, Some("moderated"));
    let forged = edit(&record, 3, Some("forged"));
    let mut authority = admin();
    authority["identity"] = json!({ "userId": "moderator" });
    authority["scope"] = json!(["annotations:update:all"]);
    let held = doc
        .apply_input(&with_records(&change, vec![edited.clone()]), &by(authority.clone()))
        .unwrap();
    // The caller's value changes after the call: the held record keeps
    // what the call took.
    authority["identity"]["userId"] = json!("changed");
    authority["scope"] = json!([]);
    assert_eq!(held.waiting, vec![edited.clone()]);
    let waiting =
        doc.apply_input(&with_records(&change, vec![forged.clone()]), &by(bob())).unwrap();
    assert_eq!(waiting.waiting, vec![forged.clone()]);
    assert!(doc.snapshot().unwrap().records.is_empty());
    let result = doc.apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(alice())).unwrap();
    assert_eq!(result.applied, vec![edited]);
    let refused = SyncDrop {
        record: forged,
        reason: SyncDropReason::PermissionDenied,
        author_id: Some("bob".into()),
    };
    assert_eq!(result.dropped, vec![refused]);
    assert_matches(
        &doc.shown_at(page, &key_of(&record)).unwrap(),
        &json!({ "contents": "moderated", "userId": "alice", "modifiedBy": "moderator" }),
    );
}

// ts: packages/engine/main/test/sync-author.test.ts:382
#[test]
fn a_moderators_delete_waits_beside_someone_elses_change_with_the_same_revision() {
    let f = fixture();
    let change = f.submission();
    let record = change.records[0].clone();
    let mut doc = f.open(Open::default());
    let copied = edit(&record, 2, Some("forged"));
    let removal = edit(&record, 2, None);
    let mut send = |author: Value, row: &SyncRecord| {
        doc.apply_input(&with_records(&change, vec![row.clone()]), &by(author)).unwrap()
    };
    assert_eq!(send(bob(), &copied).waiting, vec![copied.clone()]);
    assert_eq!(send(admin(), &removal).waiting, vec![removal.clone()]);
    // Sent again while it waits, it is still one change.
    assert_eq!(send(admin(), &removal).superseded, vec![removal]);
    let result = doc.apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(alice())).unwrap();
    let dropped: Vec<SyncRecord> = result.dropped.into_iter().map(|drop| drop.record).collect();
    assert_eq!(dropped, vec![copied]);
    assert_eq!(doc.ref_of(record.key().unwrap()).unwrap(), None);
    let records = doc.snapshot().unwrap().records;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].key(), record.key());
    assert!(records[0].is_delete());
}

#[test]
fn reviewers_cannot_claim_a_different_group_or_delete_an_unseen_key_without_delete_rights() {
    let f = fixture();
    let mut doc = f.open(Open::default());
    let change = f.submission();
    let record = change.records[0].clone();
    let mut data = record.data().cloned().unwrap();
    data.insert("groupId".into(), json!("legal"));
    let other_group = record.with("data", Value::Object(data));
    let mut create_only = alice();
    create_only["scope"] = json!(["annotations:create:self"]);
    let result = doc
        .apply_input(
            &with_records(&change, vec![other_group, edit(&record, 2, None)]),
            &by(create_only),
        )
        .unwrap();
    assert_eq!(reasons(&result), vec!["permission-denied", "permission-denied"]);
    assert!(doc.snapshot().unwrap().records.is_empty());
    assert_eq!(
        doc.apply_input(&SyncChangeInput::Snapshot(change), &by(alice())).unwrap().applied.len(),
        1
    );
}

#[test]
fn a_key_prefix_does_not_enable_tracking_or_rename_an_annotation_from_the_original_file() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.open(Open { sync: Some(None), prefix: Some("reviewer:"), ..Open::default() });
    assert!(doc.list(page).iter().any(|a| a["nm"] == "file-note"));
    let made = doc.create(page, note()).unwrap();
    assert!(made["annotation"]["nm"].as_str().unwrap().starts_with("reviewer:"));
    let disabled = doc.snapshot().unwrap_err();
    assert_eq!(disabled.details.unwrap()["reason"], "sync-disabled");
    let refused = f.try_open(Open { prefix: Some(""), ..Open::default() }).err().expect("refused");
    assert_eq!(refused.code, EngineErrorCode::InvalidArg);
}

#[test]
fn a_checked_stamp_can_wait_for_its_parent_with_the_accepted_identity_and_bytes_intact() {
    let f = fixture();
    let page = &f.file.page;
    let mut source = f.open(Open { prefix: Some("alice:"), ..Open::default() });
    let parent = source.create(page, note()).unwrap();
    source
        .create_with(
            page,
            json!({ "subtype": "stamp", "name": "Approved", "rect": { "x": 120, "y": 200, "width": 140, "height": 80 },
                "reply": { "to": parent["annotation"]["ref"] } }),
            &[("appearance", &tiny_png())],
            None,
        )
        .unwrap();
    let saved = source.snapshot().unwrap();
    let stamp = saved
        .records
        .iter()
        .find(|r| r.data().is_some_and(|d| d["subtype"] == "stamp"))
        .unwrap()
        .clone();
    let mut doc = f.open(Open::default());
    let held = doc.apply_input(&with_records(&saved, vec![stamp.clone()]), &by(alice())).unwrap();
    assert_eq!(held.waiting, vec![stamp.clone()]);
    let waiting = doc.snapshot().unwrap();
    assert_eq!(waiting.resources, saved.resources);
    assert_eq!(waiting.records[0].data().unwrap()["userId"], "alice");
    let rest: Vec<SyncRecord> = saved.records.iter().filter(|r| **r != stamp).cloned().collect();
    let without = SyncSnapshot { records: rest, resources: Default::default(), ..saved.clone() };
    doc.apply_input(&SyncChangeInput::Snapshot(without), &by(alice())).unwrap();
    assert_matches(&doc.shown_at(page, &key_of(&stamp)).unwrap(), &json!({ "userId": "alice" }));
    assert_eq!(doc.snapshot().unwrap().resources, saved.resources);
}

#[test]
fn reordered_and_repeated_edits_from_owners_reviewers_and_moderators_converge_on_a_rotated_page() {
    let f = fixture();
    let page = &f.file.page;
    let submitted = f.submission();
    let original = submitted.records[0].clone();
    let mut ordered = f.open(Open::default());
    let mut messages: Vec<(Value, SyncRecord)> = Vec::new();
    for (index, owner) in [alice(), bob()].into_iter().enumerate() {
        let name = format!("{}key", owner["namePrefix"].as_str().unwrap());
        let mut data = original.data().cloned().unwrap();
        data.insert("nm".into(), json!(format!("name-{index}")));
        let record = original
            .with("key", json!({ "kind": "named", "page": page, "name": name }))
            .with("data", Value::Object(data));
        let other = if index == 1 { alice() } else { bob() };
        messages.extend([
            (owner.clone(), record.clone()),
            (owner.clone(), edit(&record, 2, Some("second"))),
            (admin(), edit(&record, 3, None)),
            (admin(), edit(&record, 4, Some("restored"))),
            (other.clone(), edit(&record, 5, Some("forged"))),
            (other, edit(&record, 6, None)),
        ]);
    }
    let receive = |doc: &mut Doc, (author, record): &(Value, SyncRecord)| {
        doc.apply_input(&with_records(&submitted, vec![record.clone()]), &by(author.clone()))
            .unwrap();
    };
    for message in &messages {
        receive(&mut ordered, message);
    }
    let expected = sorted_snapshot(&ordered.snapshot().unwrap());
    let summary: Vec<Value> = expected["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!([r["data"]["userId"], r["data"]["modifiedBy"], r["data"]["contents"]]))
        .collect();
    assert_eq!(
        summary,
        vec![json!(["alice", "admin", "restored"]), json!(["bob", "admin", "restored"])]
    );
    let visible = ordered.annotations_by_key(page);
    let seeds: Vec<u32> = match std::env::var("SYNC_REAL_SEED") {
        Ok(one) => vec![one.parse().unwrap()],
        Err(_) => (1..=8).collect(),
    };
    for seed in seeds {
        let mut random = Random::new(seed);
        let mut doc = f.open(Open::default());
        let mut pending = messages.clone();
        pending.push(random.pick(&messages));
        pending.push(random.pick(&messages));
        while !pending.is_empty() {
            let at = random.int(pending.len());
            let message = pending.remove(at);
            receive(&mut doc, &message);
        }
        assert_eq!(sorted_snapshot(&doc.snapshot().unwrap()), expected, "seed {seed}");
        assert_eq!(doc.annotations_by_key(page), visible, "seed {seed}");
    }
}

#[test]
fn a_certified_document_rejects_even_an_administrator_before_changing_any_annotation() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.open(Open::default());
    doc.call(json!({ "kind": "forms.createField", "draft": { "kind": "signature", "name": "approval",
        "widgets": [{ "page": page, "rect": { "x": 50, "y": 500, "width": 200, "height": 70 } }] } }))
        .unwrap();
    let prepared = doc
        .call(json!({ "kind": "signatures.prepare", "input": { "field": { "kind": "fqn", "name": "approval" },
            "certify": { "permission": 2 } } }))
        .unwrap();
    let prepared = &prepared["result"];
    doc.raw(
        json!({ "kind": "signatures.complete", "input": { "signingId": prepared["signingId"],
            "expectedVersion": prepared["expectedVersion"] } }),
        vec![vec![0x30, 3, 2, 1, 1]],
    )
    .unwrap();
    let change = f.submission();
    let before = doc.snapshot().unwrap();
    let rebased = SyncSnapshot { base: before.base.clone(), ..change };
    let refused = doc.apply_input(&SyncChangeInput::Snapshot(rebased), &by(admin())).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::ProtectedDocument, "{refused:?}");
    assert_eq!(doc.snapshot().unwrap(), before);
}

#[test]
fn a_checked_import_verifies_resource_ids_before_a_stamp_can_enter_the_document() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.open(Open::default());
    let mut source = f.open(Open { prefix: Some("alice:"), ..Open::default() });
    source
        .create_with(
            page,
            json!({ "subtype": "stamp", "name": "Approved", "rect": { "x": 120, "y": 200, "width": 140, "height": 80 } }),
            &[("appearance", &tiny_png())],
            None,
        )
        .unwrap();
    let input = source.snapshot().unwrap();
    let id = input.records[0].resources()["appearance"].as_str().unwrap().to_owned();
    let mut wrong = input.clone();
    wrong.resources = [(id.clone(), vec![1u8, 2, 3])].into_iter().collect();
    let refused = doc.apply_input(&SyncChangeInput::Snapshot(wrong), &by(alice())).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::InvalidArg);
    assert_eq!(refused.details.unwrap()["id"], id);
    assert!(doc.snapshot().unwrap().records.is_empty());
    assert_eq!(
        doc.apply_input(&SyncChangeInput::Snapshot(input), &by(alice())).unwrap().applied.len(),
        1
    );
}

#[test]
fn a_live_change_keeps_the_writers_prefixed_key_and_cannot_be_changed_while_queued() {
    let f = fixture();
    let page = &f.file.page;
    let mut source =
        f.open(Open { user: Some(("alice", "ALICE")), prefix: Some("alice:"), ..Open::default() });
    let mut doc = f.open(Open::default());
    let outgoing = source.listen();
    source.create(page, note()).unwrap();
    let change = outgoing.borrow()[0].clone();
    let record = change.records[0].clone();
    let first = doc.apply_input(&SyncChangeInput::Change(change.clone()), &by(alice())).unwrap();
    assert_eq!(first.applied[0].data().unwrap()["contents"], "original");
    let snapshot = doc.snapshot().unwrap();
    assert_matches(
        &Value::Object(snapshot.records[0].data().cloned().unwrap()),
        &json!({ "contents": "original", "userId": "alice" }),
    );
    assert_eq!(snapshot.records[0].key(), record.key());
    let mut empty_op = change.clone();
    empty_op.op_id = String::new();
    let refused = doc.apply_input(&SyncChangeInput::Change(empty_op), &by(alice())).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::InvalidArg);
    assert_eq!(doc.snapshot().unwrap(), snapshot);
}

// ts: packages/engine/main/test/sync-author.test.ts:616
#[test]
fn one_batch_can_reject_a_forged_edit_and_commit_an_authorized_create() {
    let f = fixture();
    let page = &f.file.page;
    let change = f.submission();
    let mut doc = f.open(Open::default());
    doc.apply_input(&SyncChangeInput::Snapshot(change.clone()), &by(alice())).unwrap();
    let denied = edit(&change.records[0], 2, Some("forged"));
    let mut data = change.records[0].data().cloned().unwrap();
    data.insert("nm".into(), json!("bob:note"));
    data.insert("contents".into(), json!("mine"));
    let allowed = change.records[0]
        .with("key", json!({ "kind": "named", "page": page, "name": "bob:note" }))
        .with("data", Value::Object(data));
    let result = doc
        .apply_input(&with_records(&change, vec![denied.clone(), allowed.clone()]), &by(bob()))
        .unwrap();
    assert_eq!(result.applied, vec![allowed]);
    let refused = SyncDrop {
        record: denied,
        reason: SyncDropReason::PermissionDenied,
        author_id: Some("bob".into()),
    };
    assert_eq!(result.dropped, vec![refused]);
    let rows: Vec<Value> = sorted_snapshot(&doc.snapshot().unwrap())["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!([r["data"]["contents"], r["data"]["userId"]]))
        .collect();
    assert_eq!(rows, vec![json!(["original", "alice"]), json!(["mine", "bob"])]);
}

#[test]
fn a_malformed_reply_cannot_block_its_parent() {
    for checked in [false, true] {
        let f = fixture();
        let page = &f.file.page;
        let change = f.submission();
        let parent = change.records[0].clone();
        let mut data = parent.data().cloned().unwrap();
        data.insert("nm".into(), json!("bob:reply"));
        data.insert(
            "reply".into(),
            json!({ "type": "reply", "to": parent.key().unwrap().to_value() }),
        );
        data.insert("rect".into(), json!({ "x": 10, "y": 10, "width": -5, "height": 20 }));
        let reply = parent
            .with("key", json!({ "kind": "named", "page": page, "name": "bob:reply" }))
            .with("data", Value::Object(data));
        let mut doc = f.open(Open::default());
        let (as_bob, as_alice) = if checked {
            (by(bob()), by(alice()))
        } else {
            (SyncApplyOptions::default(), SyncApplyOptions::default())
        };
        let refused = doc.apply_input(&with_records(&change, vec![reply]), &as_bob).unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::InvalidArg, "{refused:?}");
        assert!(doc.snapshot().unwrap().records.is_empty());
        let result = doc.apply_input(&SyncChangeInput::Snapshot(change), &as_alice).unwrap();
        assert_eq!(result.applied, vec![parent]);
    }
}

#[test]
fn a_waiting_popup_links_to_the_real_parent_when_it_arrives() {
    let f = fixture();
    let page = &f.file.page;
    let mut source = f.open(Open { prefix: Some("alice:"), ..Open::default() });
    let parent = source.create(page, note()).unwrap();
    source
        .create(
            page,
            json!({ "subtype": "popup", "rect": { "x": 120, "y": 200, "width": 140, "height": 80 },
            "parent": parent["annotation"]["ref"] }),
        )
        .unwrap();
    let saved = source.snapshot().unwrap();
    let popup = saved
        .records
        .iter()
        .find(|r| r.data().is_some_and(|d| d["subtype"] == "popup"))
        .unwrap()
        .clone();
    let main = saved
        .records
        .iter()
        .find(|r| r.data().is_some_and(|d| d["subtype"] == "text"))
        .unwrap()
        .clone();
    let mut doc = f.open(Open::default());
    let held = doc.apply_input(&with_records(&saved, vec![popup.clone()]), &by(alice())).unwrap();
    assert_eq!(held.waiting, vec![popup.clone()]);
    assert_eq!(doc.ref_of(popup.key().unwrap()).unwrap(), None);
    doc.apply_input(&with_records(&saved, vec![main.clone()]), &by(alice())).unwrap();
    let reference = doc.ref_of(popup.key().unwrap()).unwrap();
    let main_ref = doc.ref_of(main.key().unwrap()).unwrap();
    let listed = doc.list(page);
    let shown = listed
        .iter()
        .find(|a| a["subtype"] == "popup" && a["userId"] == "alice")
        .expect("the popup");
    assert_eq!(Some(shown["ref"].clone()), reference);
    assert_eq!(Some(shown["parent"].clone()), main_ref);
}
