//! A document whose sync storage is a test (`checkpointStorage`): it opens
//! as a server writer asking for recovery, restores the generation it is
//! given (or none), and from then on keeps the `checkpoint` of every reply
//! for a [`CheckpointRows`] to replay.

use std::collections::BTreeMap;

use epdf_engine::error::EngineError;
use epdf_engine::session::document::CommitFailure;
use epdf_engine::session::registry::SessionKey;
use serde_json::{Map, Value, json};
use test_support::checkpoint_rows::{CheckpointBatch, CheckpointRows};

use super::sync_network::{Doc, Engine, OpenOptions, Source, SyncOrder, fresh_id};

/// A stored generation: the checkpoint as JSON without its bytes, and the
/// bytes by id.
pub type Generation = (Value, BTreeMap<String, Vec<u8>>);

/// Open options as `user_id` opens a server-ordered document, everything
/// in scope.
pub fn server_writer(user_id: &str) -> OpenOptions {
    OpenOptions {
        sync: Some(SyncOrder::Server),
        user_id: Some(user_id.into()),
        scope: Some(vec!["*".into()]),
        ..OpenOptions::default()
    }
}

/// The recovery an open asks for: `user_id` with `options`' scope.
pub fn recovery_of(options: &OpenOptions) -> Value {
    json!({
        "userId": options.user_id.clone().unwrap_or_default(),
        "scope": options.scope.clone().unwrap_or_else(|| vec!["*".into()]),
    })
}

/// `checkpointStorage(checkpoint)`: open `source` asking for recovery,
/// restore `checkpoint` onto it, and keep every reply's checkpoint from
/// then on. Answers the document, the open's result and `hasPending`.
pub fn open_stored(
    engine: &Engine,
    label: &str,
    source: Source<'_>,
    options: &OpenOptions,
    checkpoint: Option<&Generation>,
) -> Result<(Doc, Value, bool), EngineError> {
    open_stored_with(engine, fresh_id(label), source, options, checkpoint, json!({}))
}

/// [`open_stored`] under the document id `id`, with `extra`'s fields
/// (such as `password`) added to the open request. A document still locked
/// restores once it is unlocked ([`unlock_stored`]).
pub fn open_stored_with(
    engine: &Engine,
    id: String,
    source: Source<'_>,
    options: &OpenOptions,
    checkpoint: Option<&Generation>,
    mut extra: Value,
) -> Result<(Doc, Value, bool), EngineError> {
    extra["recovery"] = recovery_of(options);
    let (mut doc, answer) = engine.open_with(id, source, options, extra)?;
    let has_pending = match answer.get("recoveryBase") {
        Some(_) => restore(&mut doc, checkpoint)?,
        None => false,
    };
    doc.sync.record_checkpoints();
    Ok((doc, answer, has_pending))
}

/// `doc.security.unlock({ password, mode })` on a stored document: the
/// unlock restores `checkpoint` when it answers the base to restore onto.
/// Answers the unlock's result and, when it restored, the restore's
/// `hasPending`.
pub fn unlock_stored(
    doc: &mut Doc,
    password: &str,
    mode: Option<&str>,
    checkpoint: Option<&Generation>,
) -> Result<(Value, Option<bool>), EngineError> {
    let mut request = json!({ "kind": "document.checkPasswordPermissions", "password": password });
    if let Some(mode) = mode {
        request["mode"] = json!(mode);
    }
    let (answer, _) = doc.raw(request, Vec::new())?;
    let has_pending = match answer.get("recoveryBase") {
        Some(_) => Some(restore(doc, checkpoint)?),
        None => None,
    };
    Ok((answer, has_pending))
}

/// `sync.restore` with `checkpoint`, or `null`: its `hasPending`.
pub fn restore(doc: &mut Doc, checkpoint: Option<&Generation>) -> Result<bool, EngineError> {
    let (request, payloads) = restore_request(checkpoint);
    let (result, _) = doc.raw(request, payloads)?;
    Ok(result["hasPending"].as_bool().expect("hasPending"))
}

/// The `sync.restore` request for `checkpoint`, its bytes as payloads.
pub fn restore_request(checkpoint: Option<&Generation>) -> (Value, Vec<Vec<u8>>) {
    let Some((checkpoint, bytes)) = checkpoint else {
        return (json!({ "kind": "sync.restore", "checkpoint": null }), Vec::new());
    };
    let mut checkpoint = checkpoint.clone();
    let mut resources = Map::new();
    let mut payloads = Vec::new();
    for (id, held) in bytes {
        resources.insert(id.clone(), json!({ "payload": payloads.len() }));
        payloads.push(held.clone());
    }
    checkpoint["resources"] = Value::Object(resources);
    (json!({ "kind": "sync.restore", "checkpoint": checkpoint }), payloads)
}

/// Every batch `doc` committed since the last call, into `rows`; a write
/// that ended the claim (`checkpoint: null`) commits nothing.
pub fn commit_into(doc: &mut Doc, rows: &mut CheckpointRows) {
    for (batch, payloads) in doc.sync.take_checkpoints() {
        if !batch.is_null() {
            rows.commit(CheckpointBatch::from_wire(&batch, &payloads));
        }
    }
}

/// The session behind `doc`.
pub fn session_key(doc: &Doc) -> SessionKey {
    match &doc.layer_name {
        Some(layer) => SessionKey::layer(doc.id.clone(), layer.clone()),
        None => SessionKey::document(doc.id.clone()),
    }
}

/// `tracker.checkpoint(user_id, generation)`: the whole generation as the
/// engine counts it.
pub fn full_checkpoint(doc: &Doc, user_id: &str, generation: &str) -> Generation {
    let host = doc.engine.host.borrow();
    let session = host.sessions().session(&session_key(doc)).expect("open");
    let (checkpoint, resources) =
        session.sync_checkpoint(user_id, generation).expect("a sync").expect("a checkpoint");
    (checkpoint, resources.into_iter().collect())
}

/// The next commit of `doc` fails before it keeps anything (upstream's
/// `forced rollback`).
pub fn fail_next_commit(doc: &Doc) {
    fail_commit_at(doc, CommitFailure::InTransactionCheck);
}

/// The next commit of `doc` fails where `at` says.
pub fn fail_commit_at(doc: &Doc, at: CommitFailure) {
    let host = doc.engine.host.borrow();
    let session = host.sessions().session(&session_key(doc)).expect("open");
    session.force_commit_failure(at);
}
