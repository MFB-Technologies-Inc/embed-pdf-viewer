//! The server-order jobs of the engine, apart from the public handle
//! (`packages/engine/main/test/sync-server-worker.test.ts`).
//!
//! Upstream drives its worker host directly with a `LocalSyncTable` and
//! counts the buffers each answer transfers. Here a [`Doc`] makes the same
//! requests over the host, and an answer's payloads are its transfers. The
//! host answers each job before the next, so every job is synchronous, as
//! upstream's are. Upstream runs each case on wasm and native; there is one
//! engine here.

mod common;

use common::sync_network::*;
use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::sync::types::{SyncAnswer, SyncBase, SyncSubmission};
use serde_json::{Value, json};

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 3 })
}

fn rect() -> Value {
    json!({ "x": 20, "y": 30, "width": 60, "height": 40 })
}

fn bytes() -> Vec<u8> {
    mini_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Rotate 90 /Resources <<>> /Annots [] >>",
    ])
}

/// One document opened in `order` as the writer `ann`, and its jobs.
struct Worker {
    doc: Doc,
    /// The payloads the last job answered with.
    transfers: usize,
}

fn worker(order: SyncOrder) -> Worker {
    let engine = Engine::default();
    let options = OpenOptions {
        sync: Some(order),
        user_id: Some("ann".into()),
        scope: Some(vec!["*".into()]),
        ..OpenOptions::default()
    };
    let doc = engine.open("room", Source::Bytes(&bytes()), &options).expect("open");
    Worker { doc, transfers: 0 }
}

impl Worker {
    fn send(&mut self, request: Value, payloads: Vec<Vec<u8>>) -> Result<Value, EngineError> {
        let (result, payloads) = self.doc.raw(request, payloads)?;
        self.transfers = payloads.len();
        Ok(result)
    }

    fn pending(&mut self) -> Vec<SyncSubmission> {
        self.doc.pending().expect("sync.pending")
    }

    /// `sync.answer` as its own job, under `op_id`: its answer.
    fn answer(&mut self, answer: &SyncAnswer, op_id: &str) -> Result<Value, EngineError> {
        let mut resources = serde_json::Map::new();
        let mut payloads = Vec::new();
        for (id, bytes) in &answer.resources {
            resources.insert(id.clone(), json!({ "payload": payloads.len() }));
            payloads.push(bytes.clone());
        }
        let request = json!({
            "kind": "sync.answer",
            "opId": op_id,
            "answer": {
                "format": answer.format,
                "version": answer.version,
                "base": serde_json::to_value(&answer.base).unwrap(),
                "submissionId": answer.submission_id,
                "records": answer.records.iter().map(|r| r.as_value().clone()).collect::<Vec<_>>(),
                "none": answer.none.iter().map(|key| key.to_value()).collect::<Vec<_>>(),
                "resources": resources,
            },
        });
        self.send(request, payloads)
    }

    fn create(&mut self, op_id: &str, drawing: Option<&[u8]>) -> Value {
        let mut request = json!({ "kind": "annotations.create", "opId": op_id, "page": page() });
        let mut payloads = Vec::new();
        match drawing {
            Some(drawing) => {
                request["draft"] =
                    json!({ "subtype": "stamp", "rect": rect(), "name": "Approved" });
                request["resources"] = json!({ "appearance": { "payload": 0 } });
                payloads.push(drawing.to_vec());
            }
            None => {
                request["draft"] =
                    json!({ "subtype": "square", "rect": rect(), "contents": "local" });
            }
        }
        self.send(request, payloads).expect("annotations.create")
    }

    /// The events published as other sessions' (`origin.kind: 'remote'`):
    /// upstream's hub hears only those, as its jobs publish no local event.
    fn remote_events(&self) -> Vec<Value> {
        self.doc
            .events
            .borrow()
            .iter()
            .filter(|event| event["origin"]["kind"] == "remote")
            .cloned()
            .collect()
    }
}

/// The server's row for each key, as `submission` sent it.
fn confirm(submission: &SyncSubmission) -> SyncAnswer {
    let mut answer = refuse(submission);
    answer.records = submission.change.records.clone();
    answer.none.clear();
    answer
}

#[test]
fn a_replay_queues_nothing_a_correction_emits_one_remote_event_and_no_undo_entry() {
    // ts: packages/engine/main/test/sync-server-worker.test.ts:124
    let mut doc = worker(SyncOrder::Server);
    let created = doc.create("retry", None);
    assert_eq!(created["sync"]["enqueued"], true, "{created}");
    assert_eq!(created["sync"]["records"], json!([]));
    assert_eq!(created["sync"]["resources"], json!({}));
    assert_eq!(doc.transfers, 0);
    let replayed = doc.create("retry", None);
    assert!(replayed.get("sync").is_none_or(Value::is_null), "{replayed}");
    let pending = doc.pending();
    assert_eq!(pending.len(), 1);
    let submission = &pending[0];
    let mut row = submission.change.records[0].as_value().clone();
    row["rev"] = json!({ "n": 1, "session": "server" });
    row["data"]["contents"] = json!("corrected");
    let corrected = epdf_engine::sync::types::SyncRecord::from_value(row);
    let mut answer = refuse(submission);
    answer.records = vec![corrected.clone()];
    answer.none.clear();
    let mut both = answer.clone();
    both.none = vec![corrected.key().unwrap().clone()];
    assert!(doc.answer(&both, "both").is_err());
    assert!(doc.remote_events().is_empty());
    assert_eq!(doc.pending(), pending);
    let result = doc.answer(&answer, "correction").unwrap();
    assert_eq!(result["status"], "settled");
    let written = result["written"].as_array().unwrap();
    assert_eq!(written.len(), 1, "{result}");
    assert_eq!(written[0]["item"]["type"], "annotations.update");
    let shown = &written[0]["item"]["annotation"]["rect"];
    for field in ["x", "y", "width", "height"] {
        assert_eq!(shown[field].as_f64(), rect()[field].as_f64(), "{field}: {shown}");
    }
    assert_eq!(written[0]["item"]["annotation"]["contents"], "corrected");
    assert!(result.get("sync").is_none_or(Value::is_null), "{result}");
    let again = doc.answer(&answer, "again").unwrap();
    assert_eq!(again["status"], "ignored");
    assert_eq!(again["written"], json!([]));
    let remote = doc.remote_events();
    assert_eq!(remote.len(), 1, "{remote:?}");
    assert_eq!(remote[0]["type"], "annotations.updated");
    assert_eq!(remote[0]["origin"]["sessionId"], "server");
    assert!(doc.pending().is_empty());
    let undo = doc
        .send(json!({ "kind": "document.apply", "opId": "undo", "change": { "undoOf": "correction" } }), Vec::new())
        .unwrap_err();
    assert_eq!(undo.code, EngineErrorCode::UndoUnavailable, "{undo:?}");
}

#[test]
fn a_shared_drawing_transfers_once_per_read_and_a_confirmed_answer_has_no_event() {
    // ts: packages/engine/main/test/sync-server-worker.test.ts:172
    let mut doc = worker(SyncOrder::Server);
    let drawing = make_png(8, 4, [255, 0, 0, 255]);
    doc.create("a", Some(&drawing));
    doc.create("b", Some(&drawing));
    let submissions = doc.pending();
    let mut host = doc.doc.engine.host.borrow_mut();
    let mut request = json!({ "kind": "sync.pending", "docId": doc.doc.id });
    host.fill_envelope(&mut request);
    let response = host.call(&request.to_string(), Vec::new());
    drop(host);
    assert_eq!(response.payloads.len(), 1, "one buffer for the shared drawing");
    assert_eq!(doc.pending(), submissions);
    for submission in &submissions {
        let result = doc
            .answer(&confirm(submission), &format!("settle-{}", submission.submission_id))
            .unwrap();
        assert_eq!(result["status"], "settled");
        assert_eq!(result["written"], json!([]));
    }
    assert!(doc.pending().is_empty());
    assert!(doc.remote_events().is_empty());
    let snapshot = doc.doc.snapshot().unwrap();
    assert_eq!(snapshot.records.len(), 2);
    assert_eq!(snapshot.resources.len(), 1);
}

#[test]
fn an_answer_from_a_previous_open_is_ignored_and_cannot_settle_a_new_write_using_the_same_id() {
    // ts: packages/engine/main/test/sync-server-worker.test.ts:197
    let engine = Engine::default();
    let options = OpenOptions {
        sync: Some(SyncOrder::Server),
        user_id: Some("ann".into()),
        scope: Some(vec!["*".into()]),
        ..OpenOptions::default()
    };
    let file = bytes();
    let mut first = Worker {
        doc: engine.open("room", Source::Bytes(&file), &options).expect("open"),
        transfers: 0,
    };
    first.create("same", None);
    let old = refuse(&first.pending()[0]);
    first.doc.close();
    let mut doc = Worker {
        doc: engine.open("room", Source::Bytes(&file), &options).expect("reopen"),
        transfers: 0,
    };
    doc.create("same", None);
    assert_eq!(doc.answer(&old, "old").unwrap()["status"], "ignored");
    let current = doc.pending().remove(0);
    assert_ne!(current.submission_id, old.submission_id);
    let result = doc.answer(&refuse(&current), "current").unwrap();
    assert_eq!(result["status"], "settled");
    let written = result["written"].as_array().unwrap();
    assert_eq!(written.len(), 1, "{result}");
    assert_eq!(written[0]["item"]["type"], "annotations.delete");
    let remote = doc.remote_events();
    assert_eq!(remote.len(), 1, "{remote:?}");
    assert_eq!(remote[0]["type"], "annotations.deleted");
    assert!(doc.pending().is_empty());
}

#[test]
fn a_client_session_rejects_both_server_jobs() {
    // ts: packages/engine/main/test/sync-server-worker.test.ts:221
    let mut doc = worker(SyncOrder::Client);
    let pending = doc.send(json!({ "kind": "sync.pending" }), Vec::new()).unwrap_err();
    assert_eq!(pending.code, EngineErrorCode::InvalidArg, "{pending:?}");
    assert_eq!(pending.message, "sync: this document uses client ordering");
    let base = SyncBase { sha256: "a".repeat(64), size_bytes: 1, layer_sha256: None };
    let answer = SyncAnswer::new(base, "x".into(), Vec::new(), Vec::new(), Default::default());
    let refused = doc.answer(&answer, "answer").unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::InvalidArg, "{refused:?}");
    assert_eq!(refused.message, "sync: this document uses client ordering");
}
