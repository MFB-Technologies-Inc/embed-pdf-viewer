//! Checked delivery when a writer's waiting allowance is full, and whom a
//! refusal names (`packages/engine/main/test/sync-capacity.test.ts`). The
//! file's page is turned 90 degrees, as upstream's is.
//!
//! Upstream's transport puts small limits on every `sync.apply` message;
//! here [`Fixture::apply`] does.

mod common;

use common::sync_network::*;
use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::features::sync::client::{SyncApplyOptions, SyncChangeInput};
use epdf_engine::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use epdf_engine::sync::encode_sync_key;
use epdf_engine::sync::types::{
    SyncApplyResult, SyncDrop, SyncDropReason, SyncRecord, SyncSnapshot,
};
use serde_json::{Value, json};

struct Fixture {
    engine: Engine,
    file: SyncFile,
    source: SyncSnapshot,
    items: u64,
}

/// `reviewer(userId)`.
fn reviewer(user: &str) -> Value {
    json!({ "identity": { "userId": user, "displayName": user }, "namePrefix": format!("{user}:"),
        "scope": ["annotations:create:self", "annotations:update:self", "annotations:delete:self"] })
}

fn fixture() -> Fixture {
    let engine = Engine::default();
    let file = sync_file_turned(&engine, 90);
    let mut seed = engine.open_copy("sync-capacity", &file.bytes, "forged");
    let note = json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0) });
    seed.create(&file.page, note).unwrap();
    let attachment = json!({ "subtype": "file-attachment", "rect": icon_rect(120.0, 110.0),
        "file": { "name": "review.bin" } });
    seed.create_with(&file.page, attachment, &[("file", &[19, 53, 201])], None).unwrap();
    let source = seed.snapshot().unwrap();
    seed.close();
    Fixture { engine, file, source, items: 2 }
}

impl Fixture {
    fn open(&self, user: &str) -> Doc {
        self.engine.open_copy("sync-capacity", &self.file.bytes, user)
    }

    fn key(&self, name: &str) -> Value {
        json!({ "kind": "named", "page": self.file.page, "name": name })
    }

    fn row_of(&self, subtype: &str, name: &str, parent: Option<&str>) -> SyncRecord {
        let of = |r: &&SyncRecord| r.data().is_some_and(|data| data["subtype"] == subtype);
        let sample = self.source.records.iter().find(of).expect("a sample");
        let mut data = sample.data().cloned().unwrap();
        data.insert("nm".into(), json!(name));
        data.insert("contents".into(), json!(name));
        let reply = parent.map(|parent| json!({ "to": self.key(parent), "type": "reply" }));
        data.insert("reply".into(), json!(reply));
        sample.with("key", self.key(name)).with("data", Value::Object(data))
    }

    /// `row(name, parent)`.
    fn row(&self, name: &str, parent: Option<&str>) -> SyncRecord {
        self.row_of("text", name, parent)
    }

    /// `row(name, parent, true)`.
    fn attachment(&self, name: &str, parent: Option<&str>) -> SyncRecord {
        self.row_of("file-attachment", name, parent)
    }

    fn apply(
        &self,
        doc: &mut Doc,
        author: Option<&Value>,
        input: SyncChangeInput,
    ) -> Result<SyncApplyResult, EngineError> {
        let mut limits = serde_json::to_value(DEFAULT_BUNDLE_LIMITS).unwrap();
        limits["items"] = json!(self.items);
        let options = SyncApplyOptions {
            author: author.cloned(),
            limits: Some(limits),
            ..SyncApplyOptions::default()
        };
        doc.apply_input(&input, &options)
    }

    fn change(&self, records: &[SyncRecord]) -> SyncChangeInput {
        let files = records.iter().any(|record| record.resources().contains_key("file"));
        SyncChangeInput::Snapshot(SyncSnapshot {
            base: self.source.base.clone(),
            records: records.to_vec(),
            resources: if files { self.source.resources.clone() } else { Default::default() },
        })
    }

    fn send(&self, doc: &mut Doc, author: &Value, records: &[SyncRecord]) -> SyncApplyResult {
        self.apply(doc, Some(author), self.change(records)).expect("an apply")
    }
}

fn drop_of(record: &SyncRecord, reason: SyncDropReason, author_id: Option<&str>) -> SyncDrop {
    SyncDrop { record: record.clone(), reason, author_id: author_id.map(str::to_owned) }
}

/// `record` as `session` changes it at revision `n`: its contents, or its
/// delete for `None`.
fn changed(record: &SyncRecord, n: u32, session: &str, contents: Option<&str>) -> SyncRecord {
    let data = contents.map(|contents| {
        let mut data = record.data().cloned().unwrap();
        data.insert("contents".into(), json!(contents));
        data
    });
    record.with("rev", json!({ "n": n, "session": session })).with("data", json!(data))
}

/// `record` one revision later, under its own session.
fn next(record: &SyncRecord) -> SyncRecord {
    let mut rev = record.as_value()["rev"].clone();
    rev["n"] = json!(record.rev().unwrap().n as u64 + 1);
    record.with("rev", rev)
}

fn shows(doc: &mut Doc, record: &SyncRecord) -> bool {
    doc.ref_of(record.key().unwrap()).unwrap().is_some()
}

/// `attributes a refused %s to its sender in either delivery order`.
fn attributes_a_refused_change_to_its_sender(contents: Option<&str>) {
    let f = fixture();
    let original = f.row("Ben:note", None);
    let change = changed(&original, 2, "other", contents);
    for early in [true, false] {
        let mut doc = f.open("Reader");
        if early {
            let held = f.send(&mut doc, &reviewer("Carol"), std::slice::from_ref(&change));
            assert_eq!(held.waiting, vec![change.clone()]);
            assert_eq!(held.dropped, vec![]);
        }
        let created = f.send(&mut doc, &reviewer("Ben"), std::slice::from_ref(&original));
        assert_eq!(created.applied, vec![original.clone()]);
        let result = if early {
            created
        } else {
            f.send(&mut doc, &reviewer("Carol"), std::slice::from_ref(&change))
        };
        assert_eq!(
            result.dropped,
            vec![drop_of(&change, SyncDropReason::PermissionDenied, Some("Carol"))]
        );
        let key = encode_sync_key(original.key().unwrap());
        let shown = doc.shown_at(&f.file.page, &key).expect("shown");
        assert_eq!((&shown["contents"], &shown["userId"]), (&json!("Ben:note"), &json!("Ben")));
    }
}

// ts: packages/engine/main/test/sync-capacity.test.ts:106
#[test]
fn attributes_a_refused_edit_to_its_sender_in_either_delivery_order() {
    attributes_a_refused_change_to_its_sender(Some("changed"));
}

// ts: packages/engine/main/test/sync-capacity.test.ts:106
#[test]
fn attributes_a_refused_delete_to_its_sender_in_either_delivery_order() {
    attributes_a_refused_change_to_its_sender(None);
}

// ts: packages/engine/main/test/sync-capacity.test.ts:136
#[test]
fn a_trusted_snapshot_can_resolve_checks_for_two_different_senders() {
    let f = fixture();
    let mut owner = f.open("Ben");
    let original = f.row("Ben:note", None);
    f.send(&mut owner, &reviewer("Ben"), std::slice::from_ref(&original));
    let mut doc = f.open("Reader");
    let edit = changed(&original, 2, "first", Some("changed"));
    let removal = changed(&original, 3, "second", None);
    let held = f.send(&mut doc, &reviewer("Carol"), std::slice::from_ref(&edit));
    assert_eq!(held.waiting, vec![edit.clone()]);
    let held = f.send(&mut doc, &reviewer("Dana"), std::slice::from_ref(&removal));
    assert_eq!(held.waiting, vec![removal.clone()]);

    let snapshot = owner.snapshot().unwrap();
    let result = f.apply(&mut doc, None, SyncChangeInput::Snapshot(snapshot.clone())).unwrap();
    assert_eq!(
        result.dropped,
        vec![
            drop_of(&edit, SyncDropReason::PermissionDenied, Some("Carol")),
            drop_of(&removal, SyncDropReason::PermissionDenied, Some("Dana")),
        ]
    );
    assert_eq!(doc.snapshot().unwrap(), snapshot);
}

// ts: packages/engine/main/test/sync-capacity.test.ts:159
#[test]
fn an_invalid_link_identifies_the_checked_sender_and_has_no_author_on_trusted_input() {
    let f = fixture();
    let mut doc = f.open("Reader");
    let invalid = f.row("Carol:reply", Some("Carol:reply"));
    let checked = f.send(&mut doc, &reviewer("Carol"), std::slice::from_ref(&invalid));
    let trusted = f.apply(&mut doc, None, f.change(std::slice::from_ref(&invalid))).unwrap();
    let reason = SyncDropReason::InvalidLink;
    assert_eq!(checked.dropped, vec![drop_of(&invalid, reason, Some("Carol"))]);
    assert_eq!(trusted.dropped, vec![drop_of(&invalid, reason, None)]);
    // The wire names the missing author: `authorId` is there and `null`.
    assert_eq!(
        serde_json::to_value(&trusted.dropped).unwrap(),
        json!([{ "record": invalid.as_value(), "reason": "invalid-link", "authorId": null }])
    );
}

// ts: packages/engine/main/test/sync-capacity.test.ts:174
#[test]
fn a_full_allowance_and_a_deferred_refusal_in_the_same_result_keep_their_own_authors() {
    let f = fixture();
    let mut doc = f.open("Reader");
    let ben = reviewer("Ben");
    let waits = [f.row("Ben:one", Some("missing")), f.row("Ben:two", Some("missing"))];
    assert_eq!(f.send(&mut doc, &ben, &waits).waiting.len(), 2);
    let note = f.row("Ben:note", None);
    let removal = changed(&note, 2, "other", None);
    let held = f.send(&mut doc, &reviewer("Carol"), std::slice::from_ref(&removal));
    assert_eq!(held.waiting, vec![removal.clone()]);

    let extra = f.row("Ben:three", Some("missing"));
    let result = f.send(&mut doc, &ben, &[note.clone(), extra.clone()]);
    assert_eq!(result.applied, vec![note.clone()]);
    assert_eq!(result.dropped.len(), 2);
    let full = drop_of(&extra, SyncDropReason::WaitingFull, Some("Ben"));
    let denied = drop_of(&removal, SyncDropReason::PermissionDenied, Some("Carol"));
    for drop in [&full, &denied] {
        assert!(result.dropped.contains(drop), "missing {drop:?}");
    }
    assert_eq!(f.send(&mut doc, &ben, &[note, extra]).dropped, vec![full]);
}

// ts: packages/engine/main/test/sync-capacity.test.ts:215
#[test]
fn a_complex_checked_transfer_fails_atomically_and_can_be_delivered_in_smaller_batches() {
    let f = Fixture { items: 9, ..fixture() };
    let page = &f.file.page;
    let mut doc = f.open("Reader");
    let ana = reviewer("Ana");
    let names: Vec<String> = (0..8).map(|i| format!("Ana:note-{i}")).collect();
    let deleted: Vec<SyncRecord> = std::iter::once("Ana:gone")
        .chain(names.iter().map(String::as_str))
        .map(|name| f.row(name, None).with("data", Value::Null))
        .collect();
    assert_eq!(f.send(&mut doc, &ana, &deleted).applied.len(), 9);
    let held: Vec<SyncRecord> =
        (0..9).map(|i| f.row(&format!("Ana:wait-{i}"), Some("Ana:missing"))).collect();
    assert_eq!(f.send(&mut doc, &ana, &held).waiting.len(), 9);
    let chain: Vec<SyncRecord> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let parent = if i > 0 { names[i - 1].as_str() } else { "Ana:gone" };
            next(&f.row(name, Some(parent)))
        })
        .collect();
    let visible = f.attachment("Ana:visible", None);

    let before = doc.snapshot().unwrap();
    let shown = doc.annotations_by_key(page);
    let events = doc.events.borrow().len();
    let with_visible = |chain: &[SyncRecord]| [std::slice::from_ref(&visible), chain].concat();
    let error = f.apply(&mut doc, Some(&ana), f.change(&with_visible(&chain))).unwrap_err();
    assert_eq!(error.code, EngineErrorCode::PayloadTooLarge);
    let details = error.details.expect("details");
    assert_eq!(details["reason"], "sync-too-complex");
    assert_eq!(details["limit"], "planningPasses");
    assert_eq!(doc.events.borrow().len(), events);
    assert_eq!(doc.snapshot().unwrap(), before);
    assert!(!shows(&mut doc, &visible));
    assert_eq!(doc.annotations_by_key(page), shown);

    let first = f.send(&mut doc, &ana, &with_visible(&chain[..4]));
    let second = f.send(&mut doc, &ana, &chain[4..]);
    assert_eq!(first.applied, vec![visible.clone()]);
    let full = |record| drop_of(record, SyncDropReason::WaitingFull, Some("Ana"));
    assert_eq!(
        [first.dropped, second.dropped].concat(),
        chain.iter().map(full).collect::<Vec<_>>()
    );
    assert!(shows(&mut doc, &visible));
    assert_eq!(doc.snapshot().unwrap().resources, f.source.resources);
}

// ts: packages/engine/main/test/sync-capacity.test.ts:288
#[test]
fn loads_a_trusted_client_snapshot_larger_than_the_encoded_manifest_limit() {
    let f = fixture();
    let mut doc = f.open("Reader");
    let contents = "x".repeat(DEFAULT_BUNDLE_LIMITS.manifest_bytes as usize / 2);
    let records: Vec<SyncRecord> = ["Ana:one", "Ana:two"]
        .iter()
        .map(|name| {
            let reply = f.row(name, Some("Ana:missing"));
            let mut data = reply.data().cloned().unwrap();
            data.insert("contents".into(), json!(contents));
            reply.with("data", Value::Object(data))
        })
        .collect();
    let refused = |doc: &mut Doc, author: Option<&Value>| {
        let error = f.apply(doc, author, f.change(&records)).unwrap_err();
        assert_eq!(error.code, EngineErrorCode::PayloadTooLarge);
        assert_eq!(error.details.expect("details")["limit"], "manifestBytes");
    };
    refused(&mut doc, Some(&reviewer("Ana")));
    let options = OpenOptions { sync: Some(SyncOrder::Server), ..OpenOptions::default() };
    let source = Source::Bytes(&f.file.bytes);
    let mut server = f.engine.open("sync-capacity", source, &options).expect("open");
    refused(&mut server, None);
    assert_eq!(f.apply(&mut doc, None, f.change(&records)).unwrap().waiting.len(), 2);
    assert_eq!(doc.snapshot().unwrap().records.len(), 2);
}

// ts: packages/engine/main/test/sync-capacity.test.ts:310
#[test]
fn two_full_writers_different_drops_and_authenticated_replay_converge_through_delete_and_undo() {
    let f = fixture();
    let page = &f.file.page;
    let [ben, ana, dave, carol] = ["Ben", "Ana", "Dave", "Carol"].map(reviewer);
    let mut docs = [f.open("Ben"), f.open("Reader")];
    let sent = docs[0].listen();
    let root = f.row("Ben:root", None);
    let reply = f.attachment("Carol:early", Some("Ben:root"));
    let other = f.attachment("Ana:visible", Some("Ben:root"));
    let lost: Vec<SyncRecord> =
        (0..3).map(|i| f.row(&format!("Ana:{i}"), Some("Ana:later"))).collect();
    let mut regrouped = ana.clone();
    regrouped["identity"]["groupId"] = json!("other");
    let mut restored: Vec<SyncRecord> = Vec::new();
    for (at, doc) in docs.iter_mut().enumerate() {
        let mut rows = lost.clone();
        if at == 1 {
            rows.reverse();
        }
        assert_eq!(f.send(doc, &ana, &rows[..2]).waiting.len(), 2);
        let result = f.send(doc, &regrouped, &rows[2..]);
        assert_eq!(
            result.dropped,
            vec![drop_of(&rows[2], SyncDropReason::WaitingFull, Some("Ana"))]
        );
        restored.push(result.dropped[0].record.clone());
        let daves = [f.row("Dave:1", Some("Dave:later")), f.row("Dave:2", Some("Dave:later"))];
        assert_eq!(f.send(doc, &dave, &daves).waiting.len(), 2);
        let early = f.send(doc, &carol, std::slice::from_ref(&reply));
        assert_eq!(early.waiting, vec![reply.clone()]);
        f.send(doc, &ben, std::slice::from_ref(&root));
        assert!(shows(doc, &reply));
        let applied = f.send(doc, &ana, std::slice::from_ref(&other)).applied;
        assert_eq!(applied, vec![other.clone()]);
    }
    let before = docs[0].annotations_by_key(page);
    let deliver = |doc: &mut Doc, at: usize| {
        let change = SyncChangeInput::Change(sent.borrow()[at].clone());
        assert_eq!(f.apply(doc, Some(&ben), change).unwrap().dropped, vec![]);
    };
    let at = docs[0].ref_of(root.key().unwrap()).unwrap().expect("the root is shown");
    let removal = docs[0].delete(&at).unwrap();
    assert_eq!(sent.borrow().len(), 1);
    deliver(&mut docs[1], 0);
    for doc in &mut docs {
        for record in [&root, &reply, &other] {
            assert!(!shows(doc, record));
        }
        assert_eq!(doc.snapshot().unwrap().resources, f.source.resources);
        // The first thread's hidden children cannot prevent an unrelated
        // delete.
        let second = f.row("Ben:second", None);
        f.send(doc, &ben, std::slice::from_ref(&second));
        f.send(doc, &ana, &[f.row("Ana:second", Some("Ben:second"))]);
        let session = second.rev().unwrap().session.clone();
        let deletion = changed(&second, 2, &session, None);
        let applied = f.send(doc, &ben, std::slice::from_ref(&deletion)).applied;
        assert_eq!(applied, vec![deletion]);
    }
    docs[0].undo(removal["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(sent.borrow().len(), 2);
    deliver(&mut docs[1], 1);
    for (doc, replay) in docs.iter_mut().zip(&restored) {
        let visible = doc.annotations_by_key(page);
        for record in [&root, &reply, &other] {
            let name = encode_sync_key(record.key().unwrap());
            assert!(visible.contains_key(&name), "{name} is shown");
            assert_eq!(visible.get(&name), before.get(&name));
        }
        assert_eq!(doc.snapshot().unwrap().resources, f.source.resources);
        f.send(doc, &ana, &[f.row("Ana:later", None)]);
        let replay = std::slice::from_ref(replay);
        assert_eq!(f.send(doc, &ana, replay).applied, replay);
        assert_eq!(f.send(doc, &ana, replay).superseded, replay);
        f.send(doc, &dave, &[f.row("Dave:later", None)]);
    }
    let [local, remote] = &mut docs;
    expect_same(&mut [local, remote], page, "after the replay");
}
