//! `doc.sync` on the native surface (`LocalDocumentSync`): opt-in annotation
//! sync between copies of one file. A document opened with
//! `OpenDocumentOptions.sync` set to `Client` hands each local change to its
//! `SyncChangeListener`s as a [`SyncChange`]; an app moves the change to the
//! other copies (as records, or as text through [`stringify_sync_change`]
//! and [`parse_sync_change`]) and applies it there with
//! `ViewerHost::sync_apply`. In `Server` order each local change waits as a
//! [`SyncSubmission`] (`ViewerHost::sync_pending`, `subscribe_sync_pending`)
//! until the server's [`SyncAnswer`] settles it (`ViewerHost::sync_answer`).
//! The app owns the transport, as upstream's apps do.
//!
//! An annotation in a record crosses as the engine's JSON text
//! (`SyncRecord.json`), as the annotation plugin's `create` takes its fields;
//! the key, the revision and whether it deletes are read out of it for the
//! app.

use std::collections::HashMap;
use std::sync::Arc;

use epdf_engine::sync::codec::SyncTransferOptions;
use epdf_ffi::{AnnotationRef, CancelToken, HostError, PageRef, Subscription, ViewerError};
use epdf_kernel::bytes::Bytes;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::store::Unsubscribe;
use epdf_kernel::{Error, Promise};
use serde_json::{Map, Value, json};

use crate::ViewerHost;
use crate::session::Session;

/// The file a change belongs to (`SyncBase`): its SHA-256 and size, and the
/// SHA-256 of the saved layer it was opened with, when it was.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncBase {
    /// SHA-256 of the file as opened, in lowercase hex.
    pub sha256: String,
    /// The file's size in bytes.
    pub size_bytes: u64,
    /// SHA-256 of the saved layer the document was opened with, in lowercase hex. Absent when it
    /// was opened with none.
    #[uniffi(default = None)]
    pub layer_sha256: Option<String>,
}

/// The name of an annotation that is the same on every copy of one file (`SyncKey`). It is fixed
/// when the annotation is made and never changes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum SyncKey {
    /// A name on the annotation's page: its `/NM` in the file as opened, or a name the engine
    /// minted for an annotation a session made.
    Named { page: PageRef, name: String },
    /// An annotation that came with the file without a name of its own, by its ref in that file.
    Base { annotation_ref: AnnotationRef },
}

/// One annotation's state as a change or a snapshot carries it (`SyncRecord`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncRecord {
    /// The annotation the record is for. Absent only in a dropped record whose key could not be
    /// read.
    pub key: Option<SyncKey>,
    /// Whether the record deletes the annotation (its `data` is `null`).
    pub deleted: bool,
    /// The whole record as the engine's JSON: `type`, `key`, `rev`, `data` (the annotation, or
    /// `null`), `owner` on a delete, and `resources`. This is what `sync_apply` reads; pass it on
    /// unchanged.
    pub json: String,
}

/// The records one local change wrote, and the bytes they name (`SyncChange`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncChange {
    /// The file the records belong to.
    pub base: SyncBase,
    /// The write that made the change.
    pub op_id: String,
    /// One record per annotation the write changed.
    pub records: Vec<SyncRecord>,
    /// The bytes the records name (an appearance, a file), by their id, `sha256-…`.
    pub resources: HashMap<String, Vec<u8>>,
}

/// Everything that differs from the file as opened, or records an app loads from its rows
/// (`SyncSnapshot`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncSnapshot {
    /// The file the records belong to.
    pub base: SyncBase,
    /// One record per annotation.
    pub records: Vec<SyncRecord>,
    /// The bytes the records name, by their id.
    pub resources: HashMap<String, Vec<u8>>,
}

/// Why `sync_apply` left a record out (`SyncDropReason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SyncDropReason {
    /// Its revision is not a positive whole number, or names no session.
    InvalidRevision,
    /// Its key can't be: a base key the file doesn't hold, or data on another page than its key's.
    InvalidKey,
    /// It links to itself, or to an annotation on another page.
    InvalidLink,
    /// An owner on a record that is no delete, or one that isn't an owner.
    InvalidOwner,
    /// A widget, or a kind the engine doesn't model.
    UnsupportedKind,
    /// Applied as an author whose scope doesn't allow it.
    PermissionDenied,
    /// Applied as an author, and a signature in the document forbids changing annotations.
    ProtectedDocument,
    /// It would wait, and the records waiting already reach the limits.
    WaitingFull,
}

/// A record `sync_apply` left out, and why (`SyncDrop`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncDrop {
    /// The record as it was given.
    pub record: SyncRecord,
    /// Why it was left out.
    pub reason: SyncDropReason,
    /// The user id of the author the record was applied as, in the `sync_apply` that brought it: a
    /// later call can report the refusal, once the annotation arrives. Absent for a record applied
    /// without an author.
    #[uniffi(default = None)]
    pub author_id: Option<String>,
}

/// What one `sync_apply` did with its records (`SyncApplyResult`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncApplyResult {
    /// The records it wrote.
    pub applied: Vec<SyncRecord>,
    /// The records that wait for an annotation they need (a reply's parent, say).
    pub waiting: Vec<SyncRecord>,
    /// The records kept aside for an annotation with a local write not yet answered.
    pub kept_aside: Vec<SyncRecord>,
    /// The records an equal or later record already replaced.
    pub superseded: Vec<SyncRecord>,
    /// The records it left out, with why.
    pub dropped: Vec<SyncDrop>,
}

/// Who a change is applied as (`Identity`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncIdentity {
    /// The author's user id: text that isn't blank.
    pub user_id: String,
    /// The name annotations show for the author. Absent for none.
    #[uniffi(default = None)]
    pub display_name: Option<String>,
    /// The group the author writes in. Absent for none.
    #[uniffi(default = None)]
    pub group_id: Option<String>,
    /// Every group the author belongs to.
    #[uniffi(default = [])]
    pub groups: Vec<String>,
}

/// The person whose rights a change is checked against (`SyncAuthor`). Take it from the app's
/// authenticated session for the sender, never from the incoming records.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncAuthor {
    /// Who they are.
    pub identity: SyncIdentity,
    /// What they may do, in the scope grammar `ViewerConfig.scope` takes.
    pub scope: Vec<String>,
    /// The prefix the names of the annotations they make start with: the `annotationNamePrefix`
    /// they opened the document with. With another value, an annotation they create waits for an
    /// owner that may never arrive. Absent for none.
    #[uniffi(default = None)]
    pub name_prefix: Option<String>,
}

/// Where a change came from, for the events its writes publish (`SyncApplyOrigin`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncApplyOrigin {
    /// The session that wrote it. Absent: each record's own session.
    #[uniffi(default = None)]
    pub session_id: Option<String>,
    /// When it was written, as ISO 8601 text. Absent: now.
    #[uniffi(default = None)]
    pub at: Option<String>,
    /// The server's sequence number for it. Absent for none.
    #[uniffi(default = None)]
    pub server_sequence: Option<i64>,
}

/// How `sync_apply` applies a change (`SyncApplyOptions`).
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SyncApplyOptions {
    /// Check each record as this person's write. Take the person from the app's authenticated
    /// session, never from the incoming records. Absent: apply the records as they are, as a
    /// restore does; that needs the document's `doc.annotate.modify` and `doc.annotate.import`.
    /// A wrapper's public API must not let a `null` author get here: a lookup that found nobody
    /// would grant trust (upstream refuses `author: undefined` for that reason).
    #[uniffi(default = None)]
    pub author: Option<SyncAuthor>,
    /// Where the change came from, for the events it publishes. Absent for none.
    #[uniffi(default = None)]
    pub origin: Option<SyncApplyOrigin>,
}

/// Who orders a document's sync records (`DocumentSync['order']`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SyncOrder {
    /// Each device orders its own edits: changes go to `subscribeSync`'s listeners.
    Client,
    /// A server orders every edit: changes wait as submissions for its answers.
    Server,
}

/// A local change waiting for the server's answer, under the id it is sent with
/// (`SyncSubmission`). A retry sends the same id and the same change, even after later edits.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncSubmission {
    /// The id the server's answer names.
    pub submission_id: String,
    /// What the local edit changed.
    pub change: SyncChange,
}

/// A server's answer to one submission, on this exact file and saved layer (`SyncAnswer`). The
/// server decides every key of the submission exactly once: a record in `records`, or the key in
/// `none`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncAnswer {
    /// The file the rows belong to.
    pub base: SyncBase,
    /// The submission this answers.
    pub submission_id: String,
    /// The server's confirmed record of each key it has a row for.
    pub records: Vec<SyncRecord>,
    /// The submitted keys the server has no row for.
    pub none: Vec<SyncKey>,
    /// The bytes the records name, by their id. Bytes the submission itself carried may be left
    /// out.
    pub resources: HashMap<String, Vec<u8>>,
}

/// What `sync_answer` did with an answer (`'settled' | 'ignored'`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SyncAnswerOutcome {
    /// The answer settled its submission.
    Settled,
    /// No submission waited under its id: one already answered, or one of an earlier open.
    Ignored,
}

/// Where a storage-backed document stands (`SyncRecovery['state']`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SyncRecoveryState {
    /// The open, or the unlock, has not claimed the storage slot yet. A locked document answers
    /// `not-ready` instead, as its other sync calls do.
    Opening,
    /// Every edit is stored before it resolves.
    Active,
    /// A failed store is being tried again.
    Retrying,
    /// A failed store waits for `syncRecoveryRetry`.
    Failed,
    /// The failed edit was refused, or the file changed: open the document again.
    Reopen,
    /// The document closed.
    Closed,
}

/// How a storage-backed document's storage is doing (`SyncRecovery`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncRecoveryStatus {
    /// Where it stands.
    pub state: SyncRecoveryState,
    /// Whether the exact failed update can be stored again (`syncRecoveryRetry`), even after the
    /// edit itself was refused.
    pub can_retry: bool,
    /// Whether this document can export a separate copy of its file after a storage failure
    /// (`syncRecoveryDownloadCopy`).
    pub can_download_copy: bool,
}

/// What a failure listener is told (`'aborted' | 'unknown'`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SyncFailureOutcome {
    /// The last attempt definitely stored nothing.
    Aborted,
    /// Storage gave no answer, failed or timed out: the update may or may not be stored.
    Unknown,
}

/// Hears that an edit's storage failed after its automatic retry (`SyncRecovery.onFailure`).
/// While one listens, the edit waits up to `SyncStorageOptions.retry_decision_timeout_ms` for
/// `syncRecoveryRetry` instead of being refused. Called on the viewer's own thread: return quickly.
#[uniffi::export(with_foreign)]
pub trait SyncFailureListener: Send + Sync {
    /// The edit's storage failed; `syncRecoveryRetry` stores the same update again.
    fn on_failure(&self, outcome: SyncFailureOutcome);
    /// The document closed: no more failures. Called once, and not after a cancel.
    fn on_end(&self);
}

/// Hears that a server-ordered document has submissions to send. Called on the viewer's own
/// thread: return quickly and call `syncPending` from elsewhere.
#[uniffi::export(with_foreign)]
pub trait SyncPendingListener: Send + Sync {
    /// A local edit committed a submission, or one already waited when the listener was added:
    /// read them with `syncPending`.
    fn on_pending(&self);
    /// The document closed: no more hints. Called once, and not after a cancel.
    fn on_end(&self);
}

/// Receives a document's sync changes. Called on the viewer's own thread: return quickly and move
/// work elsewhere. A close does not wait for what the listener sends: a `SyncConnector` whose
/// transport closes when its signal aborts can lose the last change. Use `SyncSendListener` to
/// have the close wait for each send.
#[uniffi::export(with_foreign)]
pub trait SyncChangeListener: Send + Sync {
    /// A local write changed annotations: send `change` to the other copies. Not called while the
    /// exchange is paused, as `syncApply` describes.
    fn on_change(&self, change: SyncChange);
    /// The document closed: no more changes. Called once, and not after a cancel.
    fn on_end(&self);
}

/// Receives a document's sync changes, and says when each is sent (`onChange` with a handler that
/// returns a promise). Called on the viewer's own thread: return quickly and send elsewhere.
#[uniffi::export(with_foreign)]
pub trait SyncSendListener: Send + Sync {
    /// A local write changed annotations: send `change` to the other copies, then answer `sent`.
    /// On a document the viewer's `SyncConnector` connected, its close waits for every
    /// unanswered `sent`, up to the close deadline (10 seconds for the whole close), before the
    /// connection's signal aborts. A throw, `fail_with` or a dropped `sent` is reported
    /// (`a sync handler of "<id>" failed`). Not called while the exchange is paused, as
    /// `syncApply` describes.
    fn on_change(&self, change: SyncChange, sent: Arc<SyncSendCompletion>)
    -> Result<(), HostError>;
    /// The document closed: no more changes. Called once, and not after a cancel.
    fn on_end(&self) -> Result<(), HostError>;
}

/// The answer to one `SyncSendListener::on_change`. The first answer wins.
#[derive(uniffi::Object)]
pub struct SyncSendCompletion {
    settle: epdf_ffi::ForeignSettle<()>,
}

#[uniffi::export]
impl SyncSendCompletion {
    /// The change is sent.
    pub fn finish(&self) {
        self.settle.settle(|| Ok(()));
    }

    /// Sending failed, with your error's name, code and message.
    pub fn fail_with(&self, failure: epdf_ffi::HostFailure) {
        self.settle.fail(failure, "documents");
    }
}

/// The text of `change` (`stringifySyncChange`): the format other copies read with
/// `parse_sync_change`, resources included. `invalid-input` for a change whose records or
/// resources are not of its shape, and for one past the size limits.
#[uniffi::export]
pub fn stringify_sync_change(change: SyncChange) -> Result<String, ViewerError> {
    let change = engine_change(&change).map_err(ViewerError::from)?;
    epdf_engine::sync::codec::stringify_sync_change(&change, SyncTransferOptions::default())
        .map_err(|e| ViewerError::from(crate::native_engine::engine_refusal(e)))
}

/// The change a text holds (`parseSyncChange`), checked whole: `invalid-input` for anything that
/// isn't a change of this format and version.
#[uniffi::export]
pub fn parse_sync_change(text: String) -> Result<SyncChange, ViewerError> {
    let change = epdf_engine::sync::codec::parse_sync_change(&text, SyncTransferOptions::default())
        .map_err(|e| ViewerError::from(crate::native_engine::engine_refusal(e)))?;
    Ok(SyncChange {
        base: base_out(&serde_json::to_value(&change.base).unwrap_or(Value::Null))?,
        op_id: change.op_id,
        records: change.records.iter().map(|r| record_out(r.as_value())).collect(),
        resources: change.resources.into_iter().collect(),
    })
}

/// The text of `snapshot` (`stringifySyncSnapshot`): every record and the bytes they name, in the
/// format `parse_sync_snapshot` reads. `invalid-input` for a snapshot not of its shape, and for one
/// past the size limits: split it first with `split_sync_snapshot`.
#[uniffi::export]
pub fn stringify_sync_snapshot(snapshot: SyncSnapshot) -> Result<String, ViewerError> {
    let snapshot = engine_snapshot(&snapshot).map_err(ViewerError::from)?;
    epdf_engine::sync::codec::stringify_sync_snapshot(&snapshot, SyncTransferOptions::default())
        .map_err(|e| ViewerError::from(crate::native_engine::engine_refusal(e)))
}

/// The snapshot a text holds (`parseSyncSnapshot`), checked whole: `invalid-input` for anything
/// that isn't a snapshot of this format and version.
#[uniffi::export]
pub fn parse_sync_snapshot(text: String) -> Result<SyncSnapshot, ViewerError> {
    let snapshot =
        epdf_engine::sync::codec::parse_sync_snapshot(&text, SyncTransferOptions::default())
            .map_err(|e| ViewerError::from(crate::native_engine::engine_refusal(e)))?;
    snapshot_out(&snapshot)
}

/// `snapshot` as ordered parts that each fit the size limits (`splitSyncSnapshot`), every part
/// holding its records' bytes. An empty snapshot gives one empty part. `invalid-input` when one
/// record and its bytes cannot fit, before any part is returned.
#[uniffi::export]
pub fn split_sync_snapshot(snapshot: SyncSnapshot) -> Result<Vec<SyncSnapshot>, ViewerError> {
    let snapshot = engine_snapshot(&snapshot).map_err(ViewerError::from)?;
    let parts =
        epdf_engine::sync::codec::split_sync_snapshot(&snapshot, SyncTransferOptions::default())
            .map_err(|e| ViewerError::from(crate::native_engine::engine_refusal(e)))?;
    parts.iter().map(snapshot_out).collect()
}

/// The text of `answer` (`stringifySyncAnswer`), in the format `parse_sync_answer` reads. Bytes
/// the submission carried need not travel twice. `invalid-input` for an answer not of its shape.
#[uniffi::export]
pub fn stringify_sync_answer(answer: SyncAnswer) -> Result<String, ViewerError> {
    let answer = engine_answer(&answer).map_err(ViewerError::from)?;
    epdf_engine::sync::codec::stringify_sync_answer(&answer, SyncTransferOptions::default())
        .map_err(|e| ViewerError::from(crate::native_engine::engine_refusal(e)))
}

/// The answer a text holds (`parseSyncAnswer`): `invalid-input` for anything that isn't an answer
/// of this format and version, or whose bytes don't match their ids. Bytes it leaves out are
/// checked against the submission when `sync_answer` settles it.
#[uniffi::export]
pub fn parse_sync_answer(text: String) -> Result<SyncAnswer, ViewerError> {
    let answer = epdf_engine::sync::codec::parse_sync_answer(&text, SyncTransferOptions::default())
        .map_err(|e| ViewerError::from(crate::native_engine::engine_refusal(e)))?;
    Ok(SyncAnswer {
        base: base_out(&serde_json::to_value(&answer.base).unwrap_or(Value::Null))?,
        submission_id: answer.submission_id,
        records: answer.records.iter().map(|r| record_out(r.as_value())).collect(),
        none: answer
            .none
            .iter()
            .map(|key| {
                key_out(&key.to_value())
                    .ok_or_else(|| invalid_state(format!("a sync key that does not read: {key:?}")))
            })
            .collect::<Result<_, _>>()?,
        resources: answer.resources.into_iter().collect(),
    })
}

/// A refusal as it crosses. A sync refusal with a reason (`sync-disabled`, `wrong-sync-order`,
/// and the others of `epdf_ffi::error::SYNC_REASONS`) crosses with the reason as its code.
#[derive(Clone)]
struct Refusal {
    name: String,
    code: Option<String>,
    detail: String,
}

impl From<Refusal> for ViewerError {
    fn from(r: Refusal) -> Self {
        ViewerError::Kernel { name: r.name, code: r.code, detail: r.detail }
    }
}

fn refusal(error: Error) -> Refusal {
    match ViewerError::from(error) {
        ViewerError::Kernel { name, code, detail } => Refusal { name, code, detail },
        ViewerError::Closed => Refusal {
            name: "Closed".into(),
            code: Some(code::INSTANCE_CLOSED.into()),
            detail: "closed".into(),
        },
    }
}

/// A call's answer, or its refusal as it crosses.
type Settled = Result<Value, Refusal>;

fn settled(call: Promise<Value>) -> Promise<Settled> {
    let abort = call.abort_handle();
    let settled = Promise::spawn(async move { Ok(call.await.map_err(refusal)) });
    match abort {
        Some(abort) => settled.with_abort(move |reason| abort(reason)),
        None => settled,
    }
}

/// The document's engine handle, refused as `capability()` refuses a document that isn't there.
fn handle(
    s: &Session,
    document_id: &str,
) -> Result<std::rc::Rc<dyn epdf_kernel::engine::DocumentHandle>, Error> {
    let held = s.kernel.document_handle(document_id);
    // The kernel hands out no document while its connection sets up, nor once its close
    // began; the viewer's `SyncConnector` reaches it then through the connection.
    held.or_else(|| s.connecting.get(document_id)).ok_or_else(|| {
        let refusal =
            if s.kernel.documents().has(document_id) { code::NOT_READY } else { code::NOT_FOUND };
        plugin_error(
            refusal,
            "documents",
            format!("[epdf-viewer-host] no open document {document_id}"),
            None,
            None,
        )
    })
}

fn invalid_state(what: String) -> ViewerError {
    ViewerError::Kernel {
        name: "Error".into(),
        code: Some(epdf_ffi::error::INVALID_STATE.into()),
        detail: format!("[epdf-viewer-host] {what}"),
    }
}

/// What the viewer reports when a change of `document_id` didn't reach its
/// listener.
fn undelivered(document_id: &str, error: &ViewerError) -> Error {
    Error::new(format!(
        "[epdf-viewer-host] a sync change of document {document_id} was not delivered: {error}"
    ))
    .with("code", epdf_ffi::error::INVALID_STATE)
}

fn base_out(value: &Value) -> Result<SyncBase, ViewerError> {
    let base: epdf_engine::sync::types::SyncBase = serde_json::from_value(value.clone())
        .map_err(|e| invalid_state(format!("a sync base that does not read: {e}")))?;
    Ok(SyncBase {
        sha256: base.sha256,
        size_bytes: base.size_bytes,
        layer_sha256: base.layer_sha256,
    })
}

fn base_in(base: &SyncBase) -> Value {
    let mut value = json!({ "sha256": base.sha256, "sizeBytes": base.size_bytes });
    if let Some(layer) = &base.layer_sha256 {
        value["layerSha256"] = json!(layer);
    }
    value
}

fn key_out(value: &Value) -> Option<SyncKey> {
    match value.get("kind").and_then(Value::as_str)? {
        "named" => Some(SyncKey::Named {
            page: PageRef::from_json(value.get("page")?).ok()?,
            name: value.get("name")?.as_str()?.to_owned(),
        }),
        "base" => Some(SyncKey::Base {
            annotation_ref: AnnotationRef::from_json(value.get("ref")?).ok()?,
        }),
        _ => None,
    }
}

fn key_in(key: &SyncKey) -> Value {
    match key {
        SyncKey::Named { page, name } => {
            json!({ "kind": "named", "page": page.to_json(), "name": name })
        }
        SyncKey::Base { annotation_ref } => {
            json!({ "kind": "base", "ref": annotation_ref.to_json() })
        }
    }
}

pub(crate) fn record_out(value: &Value) -> SyncRecord {
    SyncRecord {
        key: value.get("key").and_then(key_out),
        deleted: value.get("data").is_some_and(Value::is_null),
        json: value.to_string(),
    }
}

fn records_out(value: Option<&Value>) -> Vec<SyncRecord> {
    value.and_then(Value::as_array).map(|r| r.iter().map(record_out).collect()).unwrap_or_default()
}

fn record_in(record: &SyncRecord) -> Result<Value, Error> {
    serde_json::from_str(&record.json).map_err(|e| {
        Error::engine("InvalidArg", format!("a sync record that is not JSON: {e}"))
            .with("code", code::INVALID_INPUT)
    })
}

fn resources_out(value: Option<&Value>) -> Result<HashMap<String, Vec<u8>>, ViewerError> {
    let mut out = HashMap::new();
    for (id, bytes) in value.and_then(Value::as_object).into_iter().flatten() {
        let bytes = Bytes::from_json(bytes)
            .ok_or_else(|| invalid_state(format!("sync resource {id} without its bytes")))?;
        out.insert(id.clone(), bytes.0);
    }
    Ok(out)
}

fn resources_in(resources: &HashMap<String, Vec<u8>>) -> Value {
    Value::Object(
        resources.iter().map(|(id, bytes)| (id.clone(), Bytes(bytes.clone()).to_json())).collect(),
    )
}

/// A change as the kernel's JSON (`SyncChange`, resources as `{"$bytes"}`).
fn change_in(change: &SyncChange) -> Result<Value, Error> {
    Ok(json!({
        "format": epdf_engine::sync::types::SYNC_CHANGE_FORMAT,
        "version": epdf_engine::sync::types::SYNC_CHANGE_VERSION,
        "base": base_in(&change.base),
        "opId": change.op_id,
        "records": change.records.iter().map(record_in).collect::<Result<Vec<_>, _>>()?,
        "resources": resources_in(&change.resources),
    }))
}

fn snapshot_in(snapshot: &SyncSnapshot) -> Result<Value, Error> {
    Ok(json!({
        "base": base_in(&snapshot.base),
        "records": snapshot.records.iter().map(record_in).collect::<Result<Vec<_>, _>>()?,
        "resources": resources_in(&snapshot.resources),
    }))
}

/// The kernel's JSON of a change (from a listener) as the record.
fn change_out(value: &Value) -> Result<SyncChange, ViewerError> {
    Ok(SyncChange {
        base: base_out(value.get("base").unwrap_or(&Value::Null))?,
        op_id: value.get("opId").and_then(Value::as_str).unwrap_or_default().to_owned(),
        records: records_out(value.get("records")),
        resources: resources_out(value.get("resources"))?,
    })
}

/// The engine's own snapshot, for the codec. Its bytes go in id order: a
/// `HashMap` keeps none.
fn engine_snapshot(
    snapshot: &SyncSnapshot,
) -> Result<epdf_engine::sync::types::SyncSnapshot, Error> {
    use epdf_engine::sync::types::SyncRecord as EngineRecord;
    let records = snapshot
        .records
        .iter()
        .map(|r| record_in(r).map(EngineRecord::from_value))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(epdf_engine::sync::types::SyncSnapshot {
        base: engine_base(&snapshot.base)?,
        records,
        resources: engine_resources(&snapshot.resources),
    })
}

/// The engine's snapshot as the record.
fn snapshot_out(
    snapshot: &epdf_engine::sync::types::SyncSnapshot,
) -> Result<SyncSnapshot, ViewerError> {
    Ok(SyncSnapshot {
        base: base_out(&serde_json::to_value(&snapshot.base).unwrap_or(Value::Null))?,
        records: snapshot.records.iter().map(|r| record_out(r.as_value())).collect(),
        resources: snapshot.resources.clone().into_iter().collect(),
    })
}

/// The engine's own answer, for the codec.
fn engine_answer(answer: &SyncAnswer) -> Result<epdf_engine::sync::types::SyncAnswer, Error> {
    use epdf_engine::sync::types::{SyncKey as EngineKey, SyncRecord as EngineRecord};
    let records = answer
        .records
        .iter()
        .map(|r| record_in(r).map(EngineRecord::from_value))
        .collect::<Result<Vec<_>, _>>()?;
    let none = answer
        .none
        .iter()
        .map(|key| {
            EngineKey::from_value(&key_in(key)).ok_or_else(|| {
                Error::engine("InvalidArg", format!("not a sync key: {}", key_in(key)))
                    .with("code", code::INVALID_INPUT)
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(epdf_engine::sync::types::SyncAnswer::new(
        engine_base(&answer.base)?,
        answer.submission_id.clone(),
        records,
        none,
        engine_resources(&answer.resources),
    ))
}

fn engine_base(base: &SyncBase) -> Result<epdf_engine::sync::types::SyncBase, Error> {
    serde_json::from_value(base_in(base))
        .map_err(|e| Error::engine("InvalidArg", e.to_string()).with("code", code::INVALID_INPUT))
}

fn engine_resources(
    resources: &HashMap<String, Vec<u8>>,
) -> epdf_engine::sync::types::SyncResources {
    let mut ids: Vec<&String> = resources.keys().collect();
    ids.sort();
    ids.into_iter().map(|id| (id.clone(), resources[id].clone())).collect()
}

/// An answer as the kernel's JSON (`SyncAnswer`, resources as `{"$bytes"}`).
fn answer_in(answer: &SyncAnswer) -> Result<Value, Error> {
    Ok(json!({
        "format": epdf_engine::sync::types::SYNC_ANSWER_FORMAT,
        "version": epdf_engine::sync::types::SYNC_ANSWER_VERSION,
        "base": base_in(&answer.base),
        "submissionId": answer.submission_id,
        "records": answer.records.iter().map(record_in).collect::<Result<Vec<_>, _>>()?,
        "none": answer.none.iter().map(key_in).collect::<Vec<_>>(),
        "resources": resources_in(&answer.resources),
    }))
}

/// `pending()`'s answer: each submission, its change's resources as
/// `{"$bytes"}`.
fn submissions_out(value: &Value) -> Result<Vec<SyncSubmission>, ViewerError> {
    let Some(listed) = value.as_array() else {
        return Err(invalid_state(format!("pending submissions that are not a list: {value}")));
    };
    listed
        .iter()
        .map(|submission| {
            Ok(SyncSubmission {
                submission_id: submission
                    .get("submissionId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        invalid_state(format!("a submission without its id: {submission}"))
                    })?
                    .to_owned(),
                change: change_out(submission.get("change").unwrap_or(&Value::Null))?,
            })
        })
        .collect()
}

fn outcome_out(value: &Value) -> Result<SyncAnswerOutcome, ViewerError> {
    match value.as_str() {
        Some("settled") => Ok(SyncAnswerOutcome::Settled),
        Some("ignored") => Ok(SyncAnswerOutcome::Ignored),
        _ => Err(invalid_state(format!("an answer status the engine does not give: {value}"))),
    }
}

/// The engine's own change, for the codec.
fn engine_change(change: &SyncChange) -> Result<epdf_engine::sync::types::SyncChange, Error> {
    use epdf_engine::sync::types::{SyncBase as EngineBase, SyncRecord as EngineRecord};
    let records = change
        .records
        .iter()
        .map(|r| record_in(r).map(EngineRecord::from_value))
        .collect::<Result<Vec<_>, _>>()?;
    let base: EngineBase = engine_base(&change.base)?;
    let resources = engine_resources(&change.resources);
    Ok(epdf_engine::sync::types::SyncChange::new(base, change.op_id.clone(), records, resources))
}

/// An identity as the engine's JSON (`Identity`): `userId`, and the others
/// it has.
pub(crate) fn identity_in(identity: &SyncIdentity) -> Value {
    let mut id = Map::new();
    id.insert("userId".into(), json!(identity.user_id));
    if let Some(name) = &identity.display_name {
        id.insert("displayName".into(), json!(name));
    }
    if let Some(group) = &identity.group_id {
        id.insert("groupId".into(), json!(group));
    }
    if !identity.groups.is_empty() {
        id.insert("groups".into(), json!(identity.groups));
    }
    Value::Object(id)
}

fn author_in(author: &SyncAuthor) -> Value {
    let mut value = json!({ "identity": identity_in(&author.identity), "scope": author.scope });
    if let Some(prefix) = &author.name_prefix {
        value["namePrefix"] = json!(prefix);
    }
    value
}

fn options_in(options: &SyncApplyOptions) -> Value {
    let mut value = json!({});
    if let Some(author) = &options.author {
        value["author"] = author_in(author);
    }
    if let Some(origin) = &options.origin {
        let mut o = Map::new();
        if let Some(session) = &origin.session_id {
            o.insert("sessionId".into(), json!(session));
        }
        if let Some(at) = &origin.at {
            o.insert("at".into(), json!(at));
        }
        if let Some(sequence) = origin.server_sequence {
            o.insert("serverSequence".into(), json!(sequence));
        }
        value["origin"] = Value::Object(o);
    }
    value
}

fn drop_reason(reason: &str) -> Result<SyncDropReason, ViewerError> {
    Ok(match reason {
        "invalid-revision" => SyncDropReason::InvalidRevision,
        "invalid-key" => SyncDropReason::InvalidKey,
        "invalid-link" => SyncDropReason::InvalidLink,
        "invalid-owner" => SyncDropReason::InvalidOwner,
        "unsupported-kind" => SyncDropReason::UnsupportedKind,
        "permission-denied" => SyncDropReason::PermissionDenied,
        "protected-document" => SyncDropReason::ProtectedDocument,
        "waiting-full" => SyncDropReason::WaitingFull,
        other => {
            return Err(invalid_state(format!(
                "a sync drop reason the engine does not give: {other}"
            )));
        }
    })
}

fn result_out(value: &Value) -> Result<SyncApplyResult, ViewerError> {
    let dropped = value
        .get("dropped")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|d| {
            Ok(SyncDrop {
                record: record_out(d.get("record").unwrap_or(&Value::Null)),
                reason: drop_reason(d.get("reason").and_then(Value::as_str).unwrap_or_default())?,
                author_id: d.get("authorId").and_then(Value::as_str).map(str::to_owned),
            })
        })
        .collect::<Result<Vec<_>, ViewerError>>()?;
    Ok(SyncApplyResult {
        applied: records_out(value.get("applied")),
        waiting: records_out(value.get("waiting")),
        kept_aside: records_out(value.get("keptAside")),
        superseded: records_out(value.get("superseded")),
        dropped,
    })
}

impl ViewerHost {
    /// `doc.sync.<member>(...args)` on `document_id`, its answer read by `read`.
    async fn sync_call<T: Send + 'static>(
        &self,
        document_id: String,
        member: &'static str,
        args: impl FnOnce() -> Result<Vec<Value>, Error> + Send + 'static,
        cancel: Option<Arc<CancelToken>>,
        read: impl FnOnce(Value) -> Result<T, ViewerError> + Send + 'static,
    ) -> Result<T, ViewerError> {
        let start = move |s: &mut Session| {
            let args = args()?;
            Ok(settled(handle(s, &document_id)?.call(member, None, args)))
        };
        let answer = match cancel {
            Some(cancel) => self.call_promise_cancellable(cancel, start).await?,
            None => self.call_promise(start, |settled: Settled| settled).await?,
        };
        read(answer.map_err(ViewerError::from)?)
    }
}

#[uniffi::export]
impl ViewerHost {
    /// `doc.sync.apply(change, options)`: records from another copy of the file, applied in one
    /// write. Refused with code `sync-disabled` when the document was opened without sync,
    /// `other-version` when the change is of another file, which includes the file before a
    /// completed signature, and `needs-new-base` while the exchange is paused. A record the engine
    /// can't take is left out of the write and listed in `dropped`, not refused.
    ///
    /// Inserting, deleting, restoring, reordering or rotating pages, flattening, and applying
    /// redactions pause the exchange until the document is saved and opened again. Undo doesn't
    /// lift it. Meanwhile `syncApply` and `syncSnapshot` refuse and listeners get no changes, but
    /// local editing, `syncKeyOf` and `syncRefOf` go on.
    pub async fn sync_apply(
        &self,
        document_id: String,
        change: SyncChange,
        options: SyncApplyOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<SyncApplyResult, ViewerError> {
        let args = move || Ok(vec![change_in(&change)?, options_in(&options)]);
        self.sync_call(document_id, "sync.apply", args, Some(cancel), |v| result_out(&v)).await
    }

    /// `doc.sync.apply(snapshot, options)`: a snapshot, or records an app loaded from its rows,
    /// applied in one write, as `sync_apply` applies a change.
    pub async fn sync_apply_snapshot(
        &self,
        document_id: String,
        snapshot: SyncSnapshot,
        options: SyncApplyOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<SyncApplyResult, ViewerError> {
        let args = move || Ok(vec![snapshot_in(&snapshot)?, options_in(&options)]);
        self.sync_call(document_id, "sync.apply", args, Some(cancel), |v| result_out(&v)).await
    }

    /// `doc.sync.snapshot()`: every annotation that differs from the file as opened, as records.
    /// Needs `doc.annotate.read` and `doc.download`. Refused with `needs-new-base` while the
    /// exchange is paused, as `sync_apply` describes.
    pub async fn sync_snapshot(
        &self,
        document_id: String,
        cancel: Arc<CancelToken>,
    ) -> Result<SyncSnapshot, ViewerError> {
        self.sync_call(
            document_id,
            "sync.snapshot",
            || Ok(Vec::new()),
            Some(cancel),
            |v| {
                Ok(SyncSnapshot {
                    base: base_out(v.get("base").unwrap_or(&Value::Null))?,
                    records: records_out(v.get("records")),
                    resources: resources_out(v.get("resources"))?,
                })
            },
        )
        .await
    }

    /// `doc.sync.keyOf(ref)`: the key of the annotation `annotation_ref` names, the same on every
    /// copy of the file. Absent when the document has no such annotation.
    pub async fn sync_key_of(
        &self,
        document_id: String,
        annotation_ref: AnnotationRef,
    ) -> Result<Option<SyncKey>, ViewerError> {
        let args = move || Ok(vec![annotation_ref.to_json()]);
        self.sync_call(document_id, "sync.keyOf", args, None, |v| Ok(key_out(&v))).await
    }

    /// `doc.sync.refOf(key)`: the annotation this copy shows under `key`. Absent when it shows
    /// none.
    pub async fn sync_ref_of(
        &self,
        document_id: String,
        key: SyncKey,
    ) -> Result<Option<AnnotationRef>, ViewerError> {
        let args = move || Ok(vec![key_in(&key)]);
        self.sync_call(document_id, "sync.refOf", args, None, |v| {
            if v.is_null() {
                return Ok(None);
            }
            AnnotationRef::from_json(&v).map(Some).map_err(ViewerError::from)
        })
        .await
    }

    /// `doc.sync.onChange(listener)`: `listener` gets each change a write of the document makes
    /// from now on, until the subscription is cancelled or the document closes, which calls its
    /// `on_end`. Refused with code `sync-disabled` when the document was opened without sync, and
    /// `permission-denied` without `doc.annotate.read` and `doc.download`.
    ///
    /// A paused exchange (`sync_apply`) neither refuses this call nor ends a subscription:
    /// the listener gets nothing more. The page and redaction events tell of the edits that pause
    /// it, and `syncSnapshot` refuses with `needs-new-base` while it is.
    ///
    /// Each subscription is its own listening: one listener object subscribed twice hears each
    /// change twice, until both are cancelled. Upstream calls a function added twice once
    /// (`LocalSyncTable.listen`, `LocalDocumentSync.ts:107-110`), but a foreign object crosses
    /// as a new handle each time, so the host cannot tell it is the same one.
    pub async fn subscribe_sync(
        &self,
        document_id: String,
        listener: Arc<dyn SyncChangeListener>,
    ) -> Result<Arc<Subscription>, ViewerError> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        let registered = self
            .call(move |s| {
                let doc = handle(s, &document_id)?;
                let ending = listener.clone();
                let report = crate::reporter(&s.kernel);
                let of = document_id.clone();
                let off = doc.on_sync_change(std::rc::Rc::new(move |change: &Value| {
                    // A change that doesn't read is a bug in the bindings:
                    // reported, since the other copies now miss it. The
                    // listener gets the ones that do.
                    match change_out(change) {
                        Ok(change) => listener.on_change(change),
                        Err(error) => report(&undelivered(&of, &error)),
                    }
                }));
                let off = match off {
                    Ok(off) => off,
                    Err(error) => return Ok(Err(refusal(error))),
                };
                let (closed, watch) = closed_signal(s, document_id);
                slot.fill_until_end(
                    &closed,
                    || {
                        Unsubscribe::new(move || {
                            off.call();
                            watch.iter().for_each(Unsubscribe::call);
                        })
                    },
                    move || ending.on_end(),
                );
                Ok(Ok(()))
            })
            .await?;
        registered.map_err(ViewerError::from)?;
        Ok(subscription)
    }

    /// `doc.sync.onChange(handler)` with a handler whose promise is `sent`: as `subscribe_sync`,
    /// and on a client-order document the viewer's `SyncConnector` connected, the listener is
    /// one of the connection's handlers. The close then waits for every unanswered send, up to
    /// its deadline, before the connection's signal aborts and its `end` runs, and stops the
    /// listener with the connection. On any other document nothing waits for `sent`.
    pub async fn subscribe_sync_sends(
        &self,
        document_id: String,
        listener: Arc<dyn SyncSendListener>,
    ) -> Result<Arc<Subscription>, ViewerError> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        let post = self.post.clone();
        let registered = self
            .call(move |s| {
                let doc = handle(s, &document_id)?;
                let ending = listener.clone();
                let report = crate::reporter(&s.kernel);
                let of = document_id.clone();
                let undelivered_report = report.clone();
                let deliver = move |change: &Value| -> Result<Option<Promise<()>>, Error> {
                    // A change that doesn't read is a bug in the bindings, as in `subscribe_sync`.
                    let change = match change_out(change) {
                        Ok(change) => change,
                        Err(error) => {
                            undelivered_report(&undelivered(&of, &error));
                            return Ok(None);
                        }
                    };
                    let (sent, resolver) = Promise::pending();
                    let what = "a SyncSendListener completion";
                    let settle = epdf_ffi::ForeignSettle::new(resolver, post.clone(), what);
                    listener.on_change(change, Arc::new(SyncSendCompletion { settle }))?;
                    Ok(Some(sent))
                };
                let off = match s.connecting.client(&document_id) {
                    // Through the connection: its close waits for `sent`, and reports failures.
                    Some(view) => view.on_change(std::rc::Rc::new(deliver)),
                    None => {
                        let report = report.clone();
                        doc.on_sync_change(std::rc::Rc::new(move |change: &Value| {
                            if let Err(error) = deliver(change) {
                                report(&error);
                            }
                        }))
                    }
                };
                let off = match off {
                    Ok(off) => off,
                    Err(error) => return Ok(Err(refusal(error))),
                };
                let (closed, watch) = closed_signal(s, document_id);
                slot.fill_until_end(
                    &closed,
                    || {
                        Unsubscribe::new(move || {
                            off.call();
                            watch.iter().for_each(Unsubscribe::call);
                        })
                    },
                    move || {
                        if let Err(error) = ending.on_end() {
                            report(&Error::from(error));
                        }
                    },
                );
                Ok(Ok(()))
            })
            .await?;
        registered.map_err(ViewerError::from)?;
        Ok(subscription)
    }

    /// `doc.sync.order`: who orders the document's records, or absent when it was opened without
    /// sync.
    pub async fn sync_order(&self, document_id: String) -> Result<Option<SyncOrder>, ViewerError> {
        use epdf_kernel::engine::SyncOrder as Order;
        self.call(move |s| {
            Ok(handle(s, &document_id)?.sync_order().map(|order| match order {
                Order::Client => SyncOrder::Client,
                Order::Server => SyncOrder::Server,
            }))
        })
        .await
    }

    /// `doc.sync.pending()`, server order: a copy of every submission the server has not answered,
    /// in the order they were made, edits from before any listener included. Send each and pass
    /// the server's answer to `sync_answer`. Refused with `wrong-sync-order` in client order,
    /// `sync-disabled` without sync, and `permission-denied` without `doc.annotate.read` and
    /// `doc.download`.
    pub async fn sync_pending(
        &self,
        document_id: String,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<SyncSubmission>, ViewerError> {
        let args = || Ok(Vec::new());
        self.sync_call(document_id, "sync.pending", args, Some(cancel), |v| submissions_out(&v))
            .await
    }

    /// `doc.sync.answer(answer)`, server order: the server's answer to one submission, taken in
    /// one write. `Settled` when it settled a waiting submission, `Ignored` when none waited under
    /// its id. Refused with `wrong-sync-order` in client order, `invalid-input` for an answer not of
    /// its shape, and `permission-denied` without `doc.annotate.modify` and `doc.annotate.import`.
    pub async fn sync_answer(
        &self,
        document_id: String,
        answer: SyncAnswer,
        cancel: Arc<CancelToken>,
    ) -> Result<SyncAnswerOutcome, ViewerError> {
        let args = move || Ok(vec![answer_in(&answer)?]);
        self.sync_call(document_id, "sync.answer", args, Some(cancel), |v| outcome_out(&v)).await
    }

    /// `doc.sync.onPending(listener)`, server order: `listener` hears each time a local edit
    /// commits a submission, and once soon after it is added when one already waits, until the
    /// subscription is cancelled or the document closes, which calls its `on_end`. A closing
    /// document sends no more hints. Refused as `sync_pending` is.
    pub async fn subscribe_sync_pending(
        &self,
        document_id: String,
        listener: Arc<dyn SyncPendingListener>,
    ) -> Result<Arc<Subscription>, ViewerError> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        let registered = self
            .call(move |s| {
                let doc = handle(s, &document_id)?;
                let ending = listener.clone();
                let off = doc.on_sync_pending(std::rc::Rc::new(move || listener.on_pending()));
                let off = match off {
                    Ok(off) => off,
                    Err(error) => return Ok(Err(refusal(error))),
                };
                let (closed, watch) = closed_signal(s, document_id);
                slot.fill_until_end(
                    &closed,
                    || {
                        Unsubscribe::new(move || {
                            off.call();
                            watch.iter().for_each(Unsubscribe::call);
                        })
                    },
                    move || ending.on_end(),
                );
                Ok(Ok(()))
            })
            .await?;
        registered.map_err(ViewerError::from)?;
        Ok(subscription)
    }
}

#[uniffi::export]
impl ViewerHost {
    /// `doc.sync.recovery`: how the storage of a document opened with
    /// `OpenDocumentOptions.sync_storage` is doing, or absent for a document that keeps nothing
    /// in storage.
    pub async fn sync_recovery(
        &self,
        document_id: String,
    ) -> Result<Option<SyncRecoveryStatus>, ViewerError> {
        use crate::sync_storage::RecoveryState as State;
        self.call(move |s| {
            let doc = handle(s, &document_id)?;
            Ok(crate::native_engine::sync_recovery(&doc.id()).map(|recovery| SyncRecoveryStatus {
                state: match recovery.state() {
                    State::Opening => SyncRecoveryState::Opening,
                    State::Active => SyncRecoveryState::Active,
                    State::Retrying => SyncRecoveryState::Retrying,
                    State::Failed => SyncRecoveryState::Failed,
                    State::Reopen => SyncRecoveryState::Reopen,
                    State::Closed => SyncRecoveryState::Closed,
                },
                can_retry: recovery.can_retry(),
                can_download_copy: recovery.can_download_copy(),
            }))
        })
        .await
    }

    /// `doc.sync.recovery.retry()`: store the failed update again without repeating the edit. In
    /// `Failed` a success resumes the waiting edit and the document; in `Reopen` it only saves the
    /// update, since the edit was already refused. Refused with `no-storage-retry` when
    /// `can_retry` is false, and `unsupported` for a document that keeps nothing in storage.
    /// Cancelling stops the wait, not the store.
    pub async fn sync_recovery_retry(
        &self,
        document_id: String,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.call_promise_cancellable(cancel, move |s| Ok(recovery_of(s, &document_id)?.retry()))
            .await
    }

    /// `doc.sync.recovery.downloadCopy()`: the local file as a separate copy, unsaved fields and
    /// possibly unconfirmed edits included, after a storage failure left the document to reopen.
    /// It neither retries storage nor publishes the refused edit. Needs `doc.download`; refused
    /// with `no-recovery-copy` when `can_download_copy` is false, and `unsupported` for a document
    /// that keeps nothing in storage.
    pub async fn sync_recovery_download_copy(
        &self,
        document_id: String,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<u8>, ViewerError> {
        self.call_promise_cancellable(cancel, move |s| {
            Ok(recovery_of(s, &document_id)?.download_copy())
        })
        .await
    }

    /// `doc.sync.recovery.onFailure(listener)`: subscribe before editing to keep an edit waiting
    /// after its storage failed twice. Until the subscription is cancelled or the document closes,
    /// which calls `on_end`. Refused with `unsupported` for a document that keeps nothing in
    /// storage.
    pub async fn subscribe_sync_failures(
        &self,
        document_id: String,
        listener: Arc<dyn SyncFailureListener>,
    ) -> Result<Arc<Subscription>, ViewerError> {
        use crate::sync_storage::FailureOutcome;
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.call(move |s| {
            let recovery = recovery_of(s, &document_id)?;
            let ending = listener.clone();
            let (closed, watch) = closed_signal(s, document_id);
            slot.fill_until_end(
                &closed,
                || {
                    let off = recovery.on_failure(std::rc::Rc::new(move |outcome| {
                        listener.on_failure(match outcome {
                            FailureOutcome::Aborted => SyncFailureOutcome::Aborted,
                            FailureOutcome::Unknown => SyncFailureOutcome::Unknown,
                        })
                    }));
                    Unsubscribe::new(move || {
                        off.call();
                        watch.iter().for_each(Unsubscribe::call);
                    })
                },
                move || ending.on_end(),
            );
            Ok(())
        })
        .await?;
        Ok(subscription)
    }
}

/// The recovery of storage-backed document `document_id`, refused as
/// `unsupported` for one that keeps nothing in storage: upstream's
/// `doc.sync.recovery` is `null` there, with nothing to call.
fn recovery_of(s: &Session, document_id: &str) -> Result<crate::sync_storage::SyncRecovery, Error> {
    let doc = handle(s, document_id)?;
    crate::native_engine::sync_recovery(&doc.id()).ok_or_else(|| {
        plugin_error(
            code::UNSUPPORTED,
            "sync",
            format!("[epdf-viewer-host] document {document_id} keeps no sync storage"),
            None,
            None,
        )
    })
}

/// A signal aborted once the kernel tells that `document_id` closed, and
/// what stops watching for it. The end comes once the engine handle has
/// closed, as `LocalSyncTable.close` does: a plugin's lifetime ends earlier,
/// while a write can still be answered.
fn closed_signal(s: &Session, document_id: String) -> (AbortSignal, Option<Unsubscribe>) {
    let closed = AbortSignal::new();
    let watch = s.kernel.documents().events().map(|events| {
        let closed = closed.clone();
        events.closed.on(move |event: &Value| {
            if event.get("documentId").and_then(Value::as_str) == Some(&*document_id) {
                closed.abort(Error::new("the document closed"));
            }
            Ok(())
        })
    });
    (closed, watch)
}

#[cfg(test)]
#[path = "sync_listener_timing.rs"]
mod listener_timing;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use epdf_ffi::{CancelToken, ViewerError};
    use futures::executor::block_on;
    use serde_json::{Value, json};

    use super::{SyncApplyOptions, SyncApplyOrigin, SyncChange, SyncChangeListener, handle};
    use crate::host_table::HostTable;
    use crate::{OpenDocumentOptions, ViewerConfig, ViewerDelegate, ViewerHost};

    struct Quiet;

    impl ViewerDelegate for Quiet {
        fn state_changed(&self, _revision: u64) {}
        fn report(&self, _error: ViewerError) {}
    }

    /// `ViewerConfig.sync` reaches `NativeEngine::open` through the kernel:
    /// a document that names no sync of its own opens with the viewer's
    /// order, and one opened with `Off` keeps none.
    #[test]
    fn a_document_that_names_no_sync_opens_with_the_viewers() {
        let config = ViewerConfig {
            sync: Some(crate::ViewerSyncConfig {
                order: super::SyncOrder::Client,
                connector: None,
            }),
            ..Default::default()
        };
        let host = ViewerHost::new(config, Arc::new(Quiet)).unwrap();
        block_on(host.start()).unwrap();
        let open = |sync| {
            let options = OpenDocumentOptions {
                name: None,
                password: None,
                activate: true,
                sync,
                annotation_name_prefix: None,
                sync_storage: None,
            };
            let bytes = test_support::fixture(test_support::REPORT);
            block_on(host.open_document(bytes, options)).unwrap().id
        };
        let (follows, off) = (open(None), open(Some(crate::OpenSync::Off)));

        assert_eq!(block_on(host.sync_order(follows)).unwrap(), Some(super::SyncOrder::Client));
        assert_eq!(block_on(host.sync_order(off)).unwrap(), None);
    }

    /// The engine event itself, since the annotation plugin's surface drops
    /// the origin (`AnnotationChangedEvent`).
    #[test]
    fn an_applied_origin_reaches_the_published_event() {
        let config = ViewerConfig {
            interaction: true,
            annotation: Some(String::new()),
            ..Default::default()
        };
        let host = ViewerHost::new(config, Arc::new(Quiet)).unwrap();
        block_on(host.start()).unwrap();
        let open = || {
            let options = OpenDocumentOptions {
                name: None,
                password: None,
                activate: true,
                sync: Some(crate::OpenSync::Client),
                annotation_name_prefix: None,
                sync_storage: None,
            };
            let bytes = test_support::fixture(test_support::REPORT);
            block_on(host.open_document(bytes, options)).unwrap().id
        };
        let (first, second) = (open(), open());
        let page = block_on(host.pages(first.clone())).unwrap()[0].page;
        let square = json!({"subtype":"square","box":{"x":30,"y":60,"width":40,"height":20}});
        block_on(block_on(host.annotation(first.clone())).unwrap().create(
            page,
            square.to_string(),
            None,
            None,
            None,
            CancelToken::new(),
        ))
        .unwrap();
        let snapshot = block_on(host.sync_snapshot(first, CancelToken::new())).unwrap();

        let events = Arc::new(Mutex::new(Vec::<Value>::new()));
        let (seen, doc) = (events.clone(), second.clone());
        block_on(host.call(move |s| {
            handle(s, &doc)?
                .subscribe(std::rc::Rc::new(move |event| seen.lock().unwrap().push(event.clone())));
            Ok(())
        }))
        .unwrap();
        let origin = SyncApplyOrigin {
            session_id: Some("peer-1".into()),
            at: Some("2026-12-14T10:00:00.000Z".into()),
            server_sequence: Some(7),
        };
        let options = SyncApplyOptions { author: None, origin: Some(origin) };
        block_on(host.sync_apply_snapshot(second, snapshot, options, CancelToken::new())).unwrap();
        let events = events.lock().unwrap();
        let created: Vec<&Value> =
            events.iter().filter(|e| e["type"] == "annotations.created").collect();
        assert_eq!(created.len(), 1, "{events:?}");
        let origin = &created[0]["origin"];
        assert_eq!(origin["kind"], "remote");
        assert_eq!(origin["sessionId"], "peer-1");
        assert_eq!(origin["at"], "2026-12-14T10:00:00.000Z");
        assert_eq!(origin["serverSequence"].as_i64(), Some(7), "a whole number on the wire");
        // As a plugin's event surface reads it.
        let read = epdf_ffi::document::DocumentEventOrigin::from_json(origin).unwrap();
        assert_eq!(read.server_sequence, Some(7));
    }

    /// The code and detail of each failure reported to the delegate.
    #[derive(Default)]
    struct Reports(Mutex<Vec<(Option<String>, String)>>);

    impl ViewerDelegate for Reports {
        fn state_changed(&self, _revision: u64) {}
        fn report(&self, error: ViewerError) {
            let ViewerError::Kernel { code, detail, .. } = error else { panic!("{error}") };
            self.0.lock().unwrap().push((code, detail));
        }
    }

    #[derive(Default)]
    struct Heard(Mutex<Vec<SyncChange>>);

    impl SyncChangeListener for Heard {
        fn on_change(&self, change: SyncChange) {
            self.0.lock().unwrap().push(change);
        }
        fn on_end(&self) {}
    }

    /// Without the report the copies would differ and nothing would say why.
    #[test]
    fn a_change_that_does_not_read_is_reported_and_the_next_one_still_arrives() {
        let reports = Arc::new(Reports::default());
        let host = ViewerHost::new(ViewerConfig::default(), reports.clone()).unwrap();
        block_on(host.start()).unwrap();
        let options = OpenDocumentOptions {
            name: None,
            password: None,
            activate: true,
            sync: Some(crate::OpenSync::Client),
            annotation_name_prefix: None,
            sync_storage: None,
        };
        let bytes = test_support::fixture(test_support::REPORT);
        let doc = block_on(host.open_document(bytes, options)).unwrap().id;
        let heard = Arc::new(Heard::default());
        let _live = block_on(host.subscribe_sync(doc.clone(), heard.clone())).unwrap();
        // What a write sent, as the engine's answer carries it: the first
        // with a base that isn't one.
        let send = |base: Value| {
            let facts = json!({ "base": base, "opId": "op", "records": [{ "data": null }] });
            let id = doc.clone();
            block_on(host.call(move |s| {
                let id = handle(s, &id)?.id();
                crate::native_engine::sync_send(&id, &facts).unwrap();
                Ok(())
            }))
            .unwrap();
        };
        send(json!({ "sha256": 5 }));
        assert!(heard.0.lock().unwrap().is_empty());
        {
            let reports = reports.0.lock().unwrap();
            assert_eq!(reports.len(), 1, "{reports:?}");
            assert_eq!(reports[0].0.as_deref(), Some("invalid-state"));
            assert!(reports[0].1.contains(&doc), "names the document: {reports:?}");
            assert!(reports[0].1.contains("a sync base that does not read"), "{reports:?}");
        }
        send(json!({ "sha256": "ab", "sizeBytes": 1 }));
        assert_eq!(heard.0.lock().unwrap().len(), 1);
        assert_eq!(reports.0.lock().unwrap().len(), 1);
    }

    /// What a caller that cancels can still see of its write.
    struct Witness {
        host: Arc<ViewerHost>,
        doc: String,
        /// Every engine event of the document, and `sync` for each change
        /// its `onChange` handler gets, in the order they came.
        heard: Arc<Mutex<Vec<Value>>>,
    }

    impl Witness {
        fn of(host: &Arc<ViewerHost>, doc: &str) -> Witness {
            let heard = Arc::new(Mutex::new(Vec::<Value>::new()));
            let (events, changes, id) = (heard.clone(), heard.clone(), doc.to_owned());
            block_on(host.call(move |s| {
                let doc = handle(s, &id)?;
                doc.subscribe(std::rc::Rc::new(move |event: &Value| {
                    events.lock().unwrap().push(event.clone());
                }));
                doc.on_sync_change(std::rc::Rc::new(move |change: &Value| {
                    let records = change["records"].as_array().map_or(0, Vec::len);
                    changes.lock().unwrap().push(json!({ "type": "sync", "records": records }));
                }))
                .map(|_| ())
                .map_err(epdf_ffi::ViewerError::from)
                .unwrap();
                Ok(())
            }))
            .unwrap();
            Witness { host: host.clone(), doc: doc.to_owned(), heard }
        }

        fn types(&self) -> Vec<String> {
            let heard = self.heard.lock().unwrap();
            heard.iter().map(|e| e["type"].as_str().unwrap_or_default().to_owned()).collect()
        }

        /// Everything asked for before this has been answered.
        fn settled(&self) {
            block_on(self.host.sync_snapshot(self.doc.clone(), CancelToken::new())).unwrap();
        }

        /// The refs the annotation plugin shows, and the engine's own.
        fn shown_and_held(&self) -> (Vec<Value>, Vec<Value>) {
            let annotation = block_on(self.host.annotation(self.doc.clone())).unwrap();
            let shown = block_on(annotation.list(None)).unwrap();
            let shown = shown.iter().map(|r| r.annotation_ref.to_json()).collect();
            let snapshot =
                block_on(self.host.sync_snapshot(self.doc.clone(), CancelToken::new())).unwrap();
            let held = snapshot.records.iter().map(|record| {
                let key = record.key.clone().unwrap();
                let held = block_on(self.host.sync_ref_of(self.doc.clone(), key)).unwrap();
                held.expect("in the document").to_json()
            });
            (shown, held.collect())
        }
    }

    /// The host's worker stops as it takes the next call of `kind`: what
    /// says it has, and what lets it go on.
    fn stop_at(
        host: &ViewerHost,
        kind: &'static str,
    ) -> (std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
        let (started_tx, started) = std::sync::mpsc::channel();
        let (go, go_rx) = std::sync::mpsc::channel::<()>();
        block_on(host.call(move |s| {
            s.worker().on_next_start(
                kind,
                Box::new(move || {
                    let _ = started_tx.send(());
                    let _ = go_rx.recv();
                }),
            );
            Ok(())
        }))
        .unwrap();
        (started, go)
    }

    /// Every handle of a document shares one close (`this.doc.closing`): a
    /// second `close` asked for while the first runs sends no second close
    /// job, and both resolve once the worker answers it.
    #[test]
    fn a_second_close_joins_the_close_already_running() {
        let host = annotated_host();
        let doc = open_synced(&host);
        let (started, go) = stop_at(&host, "close");
        let (tx, answered) = std::sync::mpsc::channel();
        let jobs = block_on(host.call(move |s| {
            let doc = handle(s, &doc)?;
            // A call the open left running may still be in the count. Its answer comes in a job
            // of this thread, so it can't leave the count between the two reads here.
            let before = crate::native_engine::pending_calls();
            for _ in 0..2 {
                let tx = tx.clone();
                doc.call("close", None, vec![]).on_settle(move |closed| {
                    let _ = tx.send(closed.is_ok());
                });
            }
            Ok(crate::native_engine::pending_calls() - before)
        }))
        .unwrap();
        assert_eq!(jobs, 1, "one close job for both calls");
        started.recv().unwrap();
        go.send(()).unwrap();
        assert!(answered.recv().unwrap());
        assert!(answered.recv().unwrap());
    }

    fn pending_calls(host: &ViewerHost) -> usize {
        block_on(host.call(|_| Ok(crate::native_engine::pending_calls()))).unwrap()
    }

    fn annotated_host() -> Arc<ViewerHost> {
        let config = ViewerConfig {
            interaction: true,
            annotation: Some(String::new()),
            ..Default::default()
        };
        let host = ViewerHost::new(config, Arc::new(Quiet)).unwrap();
        block_on(host.start()).unwrap();
        host
    }

    fn open_synced(host: &ViewerHost) -> String {
        let options = OpenDocumentOptions {
            name: None,
            password: None,
            activate: true,
            sync: Some(crate::OpenSync::Client),
            annotation_name_prefix: None,
            sync_storage: None,
        };
        let bytes = test_support::fixture(test_support::REPORT);
        block_on(host.open_document(bytes, options)).unwrap().id
    }

    fn square() -> Value {
        json!({"subtype":"square","box":{"x":30,"y":60,"width":40,"height":20}})
    }

    /// A snapshot with one square, from a copy of the file.
    fn a_square_elsewhere(host: &ViewerHost) -> super::SyncSnapshot {
        let doc = open_synced(host);
        let page = block_on(host.pages(doc.clone())).unwrap()[0].page;
        let annotation = block_on(host.annotation(doc.clone())).unwrap();
        let fields = square().to_string();
        block_on(annotation.create(page, fields, None, None, None, CancelToken::new())).unwrap();
        block_on(host.sync_snapshot(doc, CancelToken::new())).unwrap()
    }

    fn assert_cancelled<T: std::fmt::Debug>(answer: Result<T, ViewerError>) {
        match answer {
            Err(ViewerError::Kernel { name, code, .. }) => assert!(
                name == "AbortError" || code.as_deref() == Some("operation-cancelled"),
                "{name} {code:?}"
            ),
            other => panic!("not cancelled: {other:?}"),
        }
    }

    /// A peer's record can hold the keys this process marks its own values
    /// with. Each is an object like any other there: it names no held bytes,
    /// and the engine takes or refuses the record as it was sent.
    #[test]
    fn a_mark_in_a_peers_record_is_read_as_any_other_object() {
        let host = annotated_host();
        let snapshot = a_square_elsewhere(&host);
        let held = block_on(host.call(|_| Ok(HostTable::put(vec![1, 2, 3])))).unwrap();
        let record: Value = serde_json::from_str(&snapshot.records[0].json).unwrap();
        let answer = |path: &str, value: &Value| {
            let mut record = record.clone();
            *record.pointer_mut(path).unwrap() = value.clone();
            let mut sent = snapshot.clone();
            sent.records[0].json = record.to_string();
            let doc = open_synced(&host);
            let options = SyncApplyOptions::default();
            let answer =
                block_on(host.sync_apply_snapshot(doc.clone(), sent, options, CancelToken::new()));
            let shown = block_on(host.sync_snapshot(doc.clone(), CancelToken::new())).unwrap();
            block_on(host.close_document(doc)).unwrap();
            // The value itself may come back in a record, and its key in a message.
            let said = format!("{answer:?} {:?}", shown.records);
            let quoted = format!("{:?}", value.to_string());
            let key = value.as_object().unwrap().keys().next().unwrap();
            said.replace(quoted.trim_matches('"'), "_").replace(&format!("`{key}`"), "_")
        };
        for path in [
            "/type",
            "/key",
            "/rev",
            "/data/subtype",
            "/data/blendMode",
            "/data/rect",
            "/data/contents",
            "/data/author",
            "/data/userId",
        ] {
            let other = answer(path, &json!({ "other": true }));
            for mark in [
                json!({ "$undefined": true }),
                json!({ "$hostBytes": held }),
                json!({ "$host": held }),
                json!({ "$number": "1" }),
                json!({ "payload": 0 }),
            ] {
                assert_eq!(answer(path, &mark), other, "{mark} at {path}");
            }
        }
        let still = block_on(host.call(move |_| Ok(HostTable::get(held).is_some()))).unwrap();
        assert!(still);
    }

    /// The caller is let go at once; the records the document took in are
    /// still told of, or every mirror of it would be stale for good.
    #[test]
    fn an_apply_cancelled_while_it_runs_still_tells_what_it_wrote() {
        let host = annotated_host();
        let snapshot = a_square_elsewhere(&host);
        let doc = open_synced(&host);
        let seen = Witness::of(&host, &doc);
        seen.settled();
        let before = pending_calls(&host);
        let (started, go) = stop_at(&host, "sync.apply");
        let cancel = CancelToken::new();
        let mut apply = Box::pin(host.sync_apply_snapshot(
            doc,
            snapshot,
            SyncApplyOptions::default(),
            cancel.clone(),
        ));
        assert!(futures::FutureExt::now_or_never(&mut apply).is_none());
        started.recv().unwrap();
        cancel.cancel();
        // Answered while the write is still held.
        assert_cancelled(block_on(apply));
        assert!(seen.types().is_empty(), "{:?}", seen.types());
        go.send(()).unwrap();
        seen.settled();
        // Records from elsewhere are no change of this copy's own, so the
        // `onChange` handler gets none, as after an apply that resolves.
        assert_eq!(seen.types(), ["annotations.created"]);
        let event = seen.heard.lock().unwrap()[0].clone();
        assert_eq!(event["origin"]["kind"], "remote", "{event}");
        let (shown, held) = seen.shown_and_held();
        assert_eq!(held.len(), 1);
        assert_eq!(shown, held);
        assert_eq!(pending_calls(&host), before);
    }

    /// The same for a write of this copy's own, whose change goes to the
    /// `onChange` handlers after its event.
    #[test]
    fn a_create_cancelled_while_it_runs_still_tells_what_it_wrote() {
        let host = annotated_host();
        let doc = open_synced(&host);
        let page = block_on(host.pages(doc.clone())).unwrap()[0].page;
        let seen = Witness::of(&host, &doc);
        seen.settled();
        let before = pending_calls(&host);
        let (started, go) = stop_at(&host, "annotations.create");
        let (tx, answered) = std::sync::mpsc::channel();
        let called = block_on(host.call(move |s| {
            let call = handle(s, &doc)?.call(
                "page.annotations.create",
                Some(page.page_object_number),
                vec![square(), json!({})],
            );
            started.recv().unwrap();
            call.abort(Some(json!("gone")));
            let _ = tx.send(call.peek());
            Ok(())
        }));
        called.unwrap();
        let aborted = answered.recv().unwrap().expect("settled by the abort");
        assert!(aborted.unwrap_err().is_abort());
        assert!(seen.types().is_empty(), "{:?}", seen.types());
        go.send(()).unwrap();
        seen.settled();
        assert_eq!(seen.types(), ["annotations.created", "sync"]);
        assert_eq!(seen.heard.lock().unwrap()[1]["records"], 1);
        let (shown, held) = seen.shown_and_held();
        assert_eq!(held.len(), 1);
        assert_eq!(shown, held);
        assert_eq!(pending_calls(&host), before);
    }

    /// A write cancelled before the worker takes it never runs: nothing to
    /// tell, and nothing kept for an answer that won't come.
    #[test]
    fn an_apply_cancelled_in_line_writes_and_tells_nothing() {
        let host = annotated_host();
        let snapshot = a_square_elsewhere(&host);
        let doc = open_synced(&host);
        let seen = Witness::of(&host, &doc);
        seen.settled();
        let before = pending_calls(&host);
        let (release, gate) = std::sync::mpsc::channel();
        block_on(host.call(move |s| {
            s.worker().hold(gate);
            Ok(())
        }))
        .unwrap();
        let cancel = CancelToken::new();
        let mut apply = Box::pin(host.sync_apply_snapshot(
            doc,
            snapshot,
            SyncApplyOptions::default(),
            cancel.clone(),
        ));
        assert!(futures::FutureExt::now_or_never(&mut apply).is_none());
        // Asked for by now: its job ran before this one.
        assert_eq!(pending_calls(&host), before + 1);
        cancel.cancel();
        assert_cancelled(block_on(apply));
        release.send(()).unwrap();
        seen.settled();
        assert!(seen.types().is_empty(), "{:?}", seen.types());
        assert_eq!(seen.shown_and_held(), (Vec::new(), Vec::new()));
        assert_eq!(pending_calls(&host), before);
    }

    /// A signing parked by a prepare nobody waits for any more would keep the
    /// document read-only, so it is cancelled. Its notice still comes, as a
    /// cancelled write's events do, and so does the notice of its end.
    #[test]
    fn a_prepare_cancelled_while_it_runs_still_tells_of_the_parked_signing_and_its_end() {
        let host = annotated_host();
        let bytes =
            test_support::fixture("packages/engine/main/test/fixtures/unsigned_sigfield.pdf");
        let options = OpenDocumentOptions {
            name: None,
            password: None,
            activate: true,
            sync: Some(crate::OpenSync::Client),
            annotation_name_prefix: None,
            sync_storage: None,
        };
        let doc = block_on(host.open_document(bytes, options)).unwrap().id;
        let seen = Witness::of(&host, &doc);
        let (started, go) = stop_at(&host, "signatures.prepare");
        block_on(host.call(move |s| {
            let field = json!({ "kind": "fqn", "name": "sig" });
            let call =
                handle(s, &doc)?.call("signatures.prepare", None, vec![json!({ "field": field })]);
            started.recv().unwrap();
            call.abort(None);
            go.send(()).unwrap();
            Ok(())
        }))
        .unwrap();
        seen.settled();
        assert_eq!(seen.types(), ["signatures.prepared", "signatures.cancelled"]);
    }

    /// A read's late answer is dropped unread, as before: a save's bytes
    /// would otherwise sit in the `HostTable` with nobody to take them.
    #[test]
    fn a_save_cancelled_while_it_runs_leaves_no_bytes_behind() {
        let host = annotated_host();
        let doc = open_synced(&host);
        let seen = Witness::of(&host, &doc);
        let held = block_on(host.call(|_| Ok(HostTable::len()))).unwrap();
        let (started, go) = stop_at(&host, "document.saveBuffer");
        block_on(host.call(move |s| {
            let call = handle(s, &doc)?.call("download", None, vec![]);
            started.recv().unwrap();
            call.abort(None);
            go.send(()).unwrap();
            Ok(())
        }))
        .unwrap();
        seen.settled();
        assert_eq!(block_on(host.call(|_| Ok(HostTable::len()))).unwrap(), held);
    }

    /// Closing a document lets a save that already runs end: its caller gets
    /// the file, and the `HostTable` keeps neither that nor the document's.
    #[test]
    fn a_save_still_running_when_its_document_closes_returns_its_bytes() {
        let host = annotated_host();
        let held = block_on(host.call(|_| Ok(HostTable::len()))).unwrap();
        let doc = open_synced(&host);
        let (started, go) = stop_at(&host, "document.saveBuffer");
        let mut save =
            Box::pin(host.save(doc.clone(), crate::SaveMode::Incremental, CancelToken::new()));
        assert!(futures::FutureExt::now_or_never(&mut save).is_none());
        started.recv().unwrap();
        let mut close = Box::pin(host.close_document(doc));
        assert!(futures::FutureExt::now_or_never(&mut close).is_none());
        // The tab has gone while the worker is still writing the file.
        assert!(block_on(host.documents()).unwrap().is_empty());
        go.send(()).unwrap();
        let bytes = block_on(save).unwrap();
        assert!(bytes.starts_with(b"%PDF-"), "{} bytes", bytes.len());
        block_on(close).unwrap();
        assert_eq!(block_on(host.call(|_| Ok(HostTable::len()))).unwrap(), held);
    }
}
