//! `doc.sync` over a [`Host`]
//! (`packages/engine/main/src/document/LocalDocumentSync.ts`): the client
//! half that asks for each job with the sync's facts, turns each write's
//! `SyncWriteFacts` into `onChange` calls, and publishes what a sync wrote
//! as the events of the sessions whose records it showed.
//!
//! The host keeps the sync itself, beside the document; this keeps the
//! `onChange` handlers. A host answers each call before the next starts, so
//! a write's change goes out as soon as its answer's events are published:
//! [`LocalDocumentSync::call`] publishes them to the caller's sink, then
//! sends the change.

use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::cancel::CancelToken;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use crate::host::{Host, HostResponse};
use crate::sync::codec::SyncInputCheck;
use crate::sync::types::{
    SyncAnswer, SyncApplyResult, SyncBase, SyncChange, SyncKey, SyncRecord, SyncResources,
    SyncSnapshot, SyncSubmission,
};

/// One `onChange` handler.
pub type SyncChangeHandler = Box<dyn FnMut(&SyncChange)>;

/// One `onPending` handler: called when a submission may wait.
pub type SyncPendingHandler = Box<dyn FnMut()>;

/// Who decides the order of a document's records (`'client' | 'server'`):
/// each device for itself, or a server that answers every edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOrder {
    Client,
    Server,
}

impl SyncOrder {
    /// As the wire spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Server => "server",
        }
    }

    /// The open option `sync` as an app gives it: absent or `null` opens
    /// without sync (`LocalEngine.open`). Anything but `'client'`,
    /// `'server'` or `null` is refused before the document opens.
    pub fn from_option(sync: Option<&Value>) -> Result<Option<Self>, EngineError> {
        match sync {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(order)) if order == "client" => Ok(Some(Self::Client)),
            Some(Value::String(order)) if order == "server" => Ok(Some(Self::Server)),
            Some(_) => Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                "sync must be 'client', 'server' or null when specified",
            )),
        }
    }
}

/// Whether a server's answer settled a submission (`'settled' |
/// 'ignored'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncAnswerStatus {
    /// The answer settled its submission.
    Settled,
    /// No submission waited under its id: one already answered, or one of
    /// an earlier open.
    Ignored,
}

impl SyncAnswerStatus {
    /// As the wire spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Settled => "settled",
            Self::Ignored => "ignored",
        }
    }
}

/// Where a call's events go: each one as a listener of the document gets it.
pub type EventSink<'a> = &'a mut dyn FnMut(&Value);

/// The job's place in the line and whether it has a listener (`SyncAsk`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncAsk {
    /// Jobs are numbered in the order they are asked for.
    pub number: u64,
    /// No `onChange` handler listened.
    pub sends_nothing: bool,
}

/// Who a `sync.apply` checks, and the origin its events carry
/// (`SyncApplyOptions`).
#[derive(Debug, Clone, Default)]
pub struct SyncApplyOptions {
    /// The author whose rights the records are checked against
    /// (`SyncAuthor`: `identity`, `scope`, `namePrefix`); the session's
    /// permission flags and protection go with it. `Some(Value::Null)` is
    /// an unsuccessful lookup, refused.
    pub author: Option<Value>,
    /// The events' origin: `sessionId`, `at`, `serverSequence`.
    pub origin: Option<Value>,
    /// The `limits` the request carries: a transport's, as upstream's tests
    /// set them on the message. Not part of `SyncApplyOptions`.
    #[doc(hidden)]
    pub limits: Option<Value>,
    /// Cancels the apply (`AbortablePromise.abort`): an apply cancelled
    /// before it answers writes nothing.
    pub cancel: CancelToken,
}

/// What every handle of one open document shares of its sync
/// (`LocalSyncTable`): its order, the handlers, each with the number of the
/// first job asked for after it was added, and the `onPending` handlers.
pub struct LocalSyncTable {
    order: SyncOrder,
    handlers: Vec<(u64, u64, SyncChangeHandler)>,
    senders: Vec<(u64, SyncPendingHandler)>,
    next_handler: u64,
    asked: u64,
    /// A submission may wait (`hasPending`).
    has_pending: bool,
}

impl Default for LocalSyncTable {
    fn default() -> Self {
        Self::new(SyncOrder::Client)
    }
}

impl std::fmt::Debug for LocalSyncTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalSyncTable")
            .field("order", &self.order)
            .field("handlers", &self.handlers.len())
            .field("senders", &self.senders.len())
            .field("asked", &self.asked)
            .field("has_pending", &self.has_pending)
            .finish()
    }
}

impl LocalSyncTable {
    /// The table of a document opened in `order`.
    pub fn new(order: SyncOrder) -> Self {
        Self {
            order,
            handlers: Vec::new(),
            senders: Vec::new(),
            next_handler: 0,
            asked: 0,
            has_pending: false,
        }
    }

    /// Who decides the order of the records.
    pub fn order(&self) -> SyncOrder {
        self.order
    }

    /// `handler` is called each time a submission commits, and at once when
    /// one waits already (`onPending`). Answers its id, for
    /// [`LocalSyncTable::off`]. Upstream calls it on a later microtask; a
    /// host answers each call before the next, so here it runs before this
    /// returns.
    pub fn on_pending(&mut self, handler: SyncPendingHandler) -> u64 {
        let id = self.next_handler;
        self.next_handler += 1;
        self.senders.push((id, handler));
        if self.has_pending
            && let Some((_, notify)) = self.senders.last_mut()
        {
            notify_pending(notify);
        }
        id
    }

    /// A submission committed: every `onPending` handler hears it
    /// (`wakeSenders`).
    fn wake_senders(&mut self) {
        for (_, notify) in &mut self.senders {
            notify_pending(notify);
        }
    }

    /// `handler` gets the records of each write asked for from now on.
    /// Answers its id, for [`LocalSyncTable::off`].
    pub fn on_change(&mut self, handler: SyncChangeHandler) -> u64 {
        let id = self.next_handler;
        self.next_handler += 1;
        self.handlers.push((id, self.asked, handler));
        id
    }

    /// The handler `id` gets nothing more.
    pub fn off(&mut self, id: u64) {
        self.handlers.retain(|(held, _, _)| *held != id);
        self.senders.retain(|(held, _)| *held != id);
    }

    /// A job is asked for: its number, and where the sync stands (`ask`).
    pub fn ask(&mut self) -> SyncAsk {
        let number = self.asked;
        self.asked += 1;
        SyncAsk { number, sends_nothing: self.handlers.is_empty() }
    }

    /// Send what write `number` sent to each handler added before it was
    /// asked for (`send`).
    fn send(&mut self, change: &SyncChange, number: u64) {
        for (_, since, handler) in &mut self.handlers {
            // A write asked for before the handler was added is not its to
            // get.
            if number < *since {
                continue;
            }
            // A handler that fails is reported (the panic hook prints it);
            // the write stands and the other handlers get the change
            // (`send`'s `queueMicrotask` rethrow).
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(change)));
        }
    }
}

/// `doc.sync` for one open document (`LocalDocumentSync`): `table` is
/// `None` when it was opened without sync.
#[derive(Debug)]
pub struct LocalDocumentSync {
    doc_id: String,
    layer_name: Option<String>,
    table: Option<LocalSyncTable>,
    /// Every reply's `checkpoint`, once [`Self::record_checkpoints`] asked
    /// for them: what storage would commit, for tests that stand in for it.
    checkpoints: Option<Vec<(Value, Vec<Vec<u8>>)>>,
}

impl LocalDocumentSync {
    /// The sync of `doc_id`, opened in `order`, or without sync for `None`.
    pub fn new(
        doc_id: impl Into<String>,
        layer_name: Option<String>,
        order: Option<SyncOrder>,
    ) -> Self {
        Self {
            doc_id: doc_id.into(),
            layer_name,
            table: order.map(LocalSyncTable::new),
            checkpoints: None,
        }
    }

    /// Keep the `checkpoint` of every reply from now on, for
    /// [`Self::take_checkpoints`]. For tests that stand in for storage.
    #[doc(hidden)]
    pub fn record_checkpoints(&mut self) {
        self.checkpoints.get_or_insert_with(Vec::new);
    }

    /// The `checkpoint` of each reply since the last take, in order, each
    /// with the bytes it names as its own payloads from 0; `null` for a
    /// write that ended the document's storage claim.
    #[doc(hidden)]
    pub fn take_checkpoints(&mut self) -> Vec<(Value, Vec<Vec<u8>>)> {
        self.checkpoints.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// The order the document opened in, `None` without sync (`order`).
    pub fn order(&self) -> Option<SyncOrder> {
        self.table.as_ref().map(LocalSyncTable::order)
    }

    /// The open fields a document opened with sync sends: a session id
    /// `local:<uuid>` per open (`LocalEngine.open`), and its order.
    pub fn open_fields(
        ids: &dyn crate::ids::IdSource,
        order: SyncOrder,
    ) -> Result<Value, EngineError> {
        Ok(json!({ "session": format!("local:{}", ids.next_uuid_v4()?), "order": order.as_str() }))
    }

    /// The table, of the order `expected` asks for if any (`requireTable`).
    fn require_table(
        &mut self,
        expected: Option<SyncOrder>,
    ) -> Result<&mut LocalSyncTable, EngineError> {
        let Some(table) = self.table.as_mut() else {
            return Err(EngineError::with_message(
                EngineErrorCode::Conflict,
                "open with sync: 'client' or 'server' to exchange annotations",
            )
            .with_details(json!({ "reason": "sync-disabled" })));
        };
        if let Some(expected) = expected
            && table.order != expected
        {
            return Err(EngineError::with_message(
                EngineErrorCode::Conflict,
                format!("sync: this operation requires {} ordering", expected.as_str()),
            )
            .with_details(json!({
                "reason": "wrong-sync-order",
                "expected": expected.as_str(),
                "actual": table.order.as_str(),
            })));
        }
        Ok(table)
    }

    /// `handler` gets the records of each write asked for from now on.
    pub fn on_change(
        &mut self,
        host: &Host,
        handler: SyncChangeHandler,
    ) -> Result<u64, EngineError> {
        self.require_table(Some(SyncOrder::Client))?;
        host.require_sync_listener(&self.doc_id, self.layer_name.as_deref())?;
        Ok(self.require_table(None)?.on_change(handler))
    }

    /// `handler` is called when a submission may wait for
    /// [`Self::pending`] (`onPending`).
    pub fn on_pending(
        &mut self,
        host: &Host,
        handler: SyncPendingHandler,
    ) -> Result<u64, EngineError> {
        self.require_table(Some(SyncOrder::Server))?;
        host.require_sync_listener(&self.doc_id, self.layer_name.as_deref())?;
        Ok(self.require_table(None)?.on_pending(handler))
    }

    /// The handler `id` gets nothing more.
    pub fn off(&mut self, id: u64) {
        if let Some(table) = self.table.as_mut() {
            table.off(id);
        }
    }

    /// A copy of every submission the server has not answered, in commit
    /// order (`pending`).
    pub fn pending(&mut self, host: &mut Host) -> Result<Vec<SyncSubmission>, EngineError> {
        self.require_table(Some(SyncOrder::Server))?;
        host.require_sync_listener(&self.doc_id, self.layer_name.as_deref())?;
        let (result, payloads) =
            self.call(host, json!({ "kind": "sync.pending" }), Vec::new(), &mut |_| {})?;
        let listed = result.get("submissions").and_then(Value::as_array).ok_or_else(|| {
            EngineError::with_message(EngineErrorCode::WireFormat, "'submissions' is not a list")
        })?;
        listed
            .iter()
            .map(|submission| {
                let change = &submission["change"];
                Ok(SyncSubmission {
                    submission_id: submission["submissionId"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                    change: SyncChange {
                        format: change["format"].as_str().unwrap_or_default().to_owned(),
                        version: change["version"].as_u64().unwrap_or_default() as u32,
                        base: serde_json::from_value(change["base"].clone()).map_err(wire)?,
                        op_id: change["opId"].as_str().unwrap_or_default().to_owned(),
                        records: records_of(change.get("records"))?,
                        resources: bytes_of(change.get("resources"), &payloads)?,
                    },
                })
            })
            .collect()
    }

    /// The server's answer to one submission (`answer`): what it writes
    /// goes to `events` as the remote sessions'. One for no waiting
    /// submission is ignored.
    pub fn answer(
        &mut self,
        host: &mut Host,
        answer: &SyncAnswer,
        events: EventSink<'_>,
    ) -> Result<SyncAnswerStatus, EngineError> {
        self.answer_with_cancel(host, answer, &CancelToken::never(), events)
    }

    /// [`Self::answer`] under the caller's cancellation
    /// (`AbortablePromise.abort`): an answer cancelled before it is taken
    /// settles nothing, and its submission stays for a retry.
    pub fn answer_with_cancel(
        &mut self,
        host: &mut Host,
        answer: &SyncAnswer,
        cancel: &CancelToken,
        events: EventSink<'_>,
    ) -> Result<SyncAnswerStatus, EngineError> {
        self.require_table(Some(SyncOrder::Server))?;
        host.require_sync_receiver(&self.doc_id, self.layer_name.as_deref())?;
        crate::sync::codec::assert_sync_answer(answer, &DEFAULT_BUNDLE_LIMITS, None)?;
        let mut named = serde_json::Map::new();
        let mut payloads = Vec::new();
        for (id, bytes) in &answer.resources {
            named.insert(id.clone(), json!({ "payload": payloads.len() }));
            payloads.push(bytes.clone());
        }
        let request = json!({
            "kind": "sync.answer",
            "opId": host_uuid(host)?,
            "answer": {
                "format": answer.format,
                "version": answer.version,
                "base": serde_json::to_value(&answer.base).map_err(wire)?,
                "submissionId": answer.submission_id,
                "records": answer.records.iter().map(|r| r.as_value().clone()).collect::<Vec<_>>(),
                "none": answer.none.iter().map(SyncKey::to_value).collect::<Vec<_>>(),
                "resources": named,
            },
        });
        let (result, _) = self.call_with_cancel(host, request, payloads, cancel, events)?;
        match result.get("status").and_then(Value::as_str) {
            Some("settled") => Ok(SyncAnswerStatus::Settled),
            Some("ignored") => Ok(SyncAnswerStatus::Ignored),
            other => Err(EngineError::with_message(
                EngineErrorCode::WireFormat,
                format!("unexpected answer status: {other:?}"),
            )),
        }
    }

    fn envelope(&self, mut request: Value) -> Value {
        request["docId"] = json!(self.doc_id);
        if let Some(layer) = &self.layer_name {
            request["layerName"] = json!(layer);
        }
        request
    }

    /// Any job on the document (`noticingSyncChanges`): asked for with the
    /// sync's facts, its events published to `events`, then the change its
    /// write sent handed to each handler. A refused job says nothing of the
    /// sync.
    pub fn call(
        &mut self,
        host: &mut Host,
        request: Value,
        payloads: Vec<Vec<u8>>,
        events: EventSink<'_>,
    ) -> Result<(Value, Vec<Vec<u8>>), EngineError> {
        self.call_with_cancel(host, request, payloads, &CancelToken::never(), events)
    }

    /// [`Self::call`] under the caller's cancellation: a job cancelled
    /// before it answers is refused, and sends nothing.
    pub fn call_with_cancel(
        &mut self,
        host: &mut Host,
        request: Value,
        payloads: Vec<Vec<u8>>,
        cancel: &CancelToken,
        events: EventSink<'_>,
    ) -> Result<(Value, Vec<Vec<u8>>), EngineError> {
        let mut request = self.envelope(request);
        host.fill_envelope(&mut request);
        let ask = self.table.as_mut().map(LocalSyncTable::ask);
        // A listener added while a write is queued receives only later
        // writes.
        if ask.is_some_and(|ask| ask.sends_nothing) && request.get("opId").is_some() {
            request["syncSendsNothing"] = json!(true);
        }
        let (result, event, payloads, checkpoint) =
            answer_of(host.call_with_cancel(&request.to_string(), payloads, cancel))?;
        if let (Some(kept), Some(checkpoint)) = (self.checkpoints.as_mut(), checkpoint) {
            kept.push(own_payloads(checkpoint, &payloads));
        }
        // An answer carries its events as `events`, or one as `event`.
        let one = result.get("event").filter(|event| !event.is_null());
        let many = result.get("events").and_then(Value::as_array).into_iter().flatten();
        for event in event.iter().chain(one).chain(many) {
            events(event);
        }
        if let (Some(ask), Some(facts)) = (ask, result.get("sync").filter(|s| !s.is_null())) {
            self.send(host, facts, &payloads, ask.number, events)?;
        }
        // A restore that left a submission waiting wakes the senders, as
        // the open or unlock it completes does (`resumePending`).
        if request["kind"] == "sync.restore"
            && result.get("hasPending") == Some(&Value::Bool(true))
            && let Some(table) = self.table.as_mut()
        {
            table.has_pending = true;
            table.wake_senders();
        }
        // Only a committed answer reaches here. It has no local write to
        // publish (`notice`).
        if request["kind"] == "sync.answer"
            && let Some(table) = self.table.as_mut()
        {
            table.has_pending = result.get("hasPending") == Some(&Value::Bool(true));
            let written =
                result.get("written").and_then(Value::as_array).cloned().unwrap_or_default();
            if !written.is_empty() {
                publish_remote(&host_uuid(host)?, &written, None, events)?;
            }
        }
        Ok((result, payloads))
    }

    /// What write `number` sent: what waited for an annotation it brought
    /// back is shown now, as the sessions' that wrote it, then each handler
    /// gets its records.
    fn send(
        &mut self,
        host: &Host,
        facts: &Value,
        payloads: &[Vec<u8>],
        number: u64,
        events: EventSink<'_>,
    ) -> Result<(), EngineError> {
        let settled = facts.get("settled").and_then(Value::as_array).cloned().unwrap_or_default();
        if !settled.is_empty() {
            let id = host_uuid(host)?;
            publish_remote(&id, &settled, None, events)?;
        }
        // A submission waits for `pending` instead of going to a handler.
        if facts.get("enqueued") == Some(&Value::Bool(true)) {
            if let Some(table) = self.table.as_mut() {
                table.has_pending = true;
                table.wake_senders();
            }
            return Ok(());
        }
        // No base: no handler listened as the write was asked for.
        let Some(base) = facts.get("base").filter(|base| !base.is_null()) else { return Ok(()) };
        let records = records_of(facts.get("records"))?;
        if records.is_empty() {
            return Ok(());
        }
        let change = SyncChange::new(
            serde_json::from_value::<SyncBase>(base.clone()).map_err(wire)?,
            facts["opId"].as_str().unwrap_or_default().to_owned(),
            records,
            bytes_of(facts.get("resources"), payloads)?,
        );
        if let Some(table) = self.table.as_mut() {
            table.send(&change, number);
        }
        Ok(())
    }

    /// The key of the annotation `reference` names (`keyOf`).
    pub fn key_of(
        &mut self,
        host: &mut Host,
        reference: &Value,
    ) -> Result<Option<SyncKey>, EngineError> {
        self.require_table(None)?;
        let request = json!({ "kind": "sync.keyOf", "page": reference["page"], "ref": reference });
        let (result, _) = self.call(host, request, Vec::new(), &mut |_| {})?;
        Ok(result.get("key").and_then(SyncKey::from_value))
    }

    /// The annotation the document shows under `key` (`refOf`).
    pub fn ref_of(&mut self, host: &mut Host, key: &SyncKey) -> Result<Option<Value>, EngineError> {
        self.require_table(None)?;
        let page = crate::sync::key::page_of_sync_key(key);
        let request = json!({ "kind": "sync.refOf", "page": page, "key": key.to_value() });
        let (result, _) = self.call(host, request, Vec::new(), &mut |_| {})?;
        Ok(result.get("ref").filter(|r| !r.is_null()).cloned())
    }

    /// Records from elsewhere, applied in one write (`apply`): the events of
    /// what it wrote go to `events` as the remote sessions'.
    pub fn apply(
        &mut self,
        host: &mut Host,
        change: &SyncChangeInput,
        options: &SyncApplyOptions,
        events: EventSink<'_>,
    ) -> Result<SyncApplyResult, EngineError> {
        let server = self.require_table(None)?.order == SyncOrder::Server;
        if server && options.author.is_some() {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                "sync: server rows must be authoritative",
            ));
        }
        let author = match &options.author {
            // An unsuccessful lookup must never turn a checked apply into a
            // trusted restore.
            Some(Value::Null) => {
                return Err(EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    "missing sync author",
                ));
            }
            Some(author) => {
                crate::sync::codec::assert_sync_input(
                    &change.envelope(),
                    Some(change.resources()),
                    SyncInputCheck::Manifest,
                )?;
                let context = host
                    .sync_author_context(&self.doc_id, self.layer_name.as_deref(), author)
                    .ok_or_else(|| {
                        EngineError::with_message(
                            EngineErrorCode::NotFound,
                            "the document is not open",
                        )
                    })?;
                Some(context)
            }
            // Server rows are checked whole: they are the server's word.
            None if server => {
                crate::sync::codec::assert_sync_input(
                    &change.envelope(),
                    Some(change.resources()),
                    SyncInputCheck::Manifest,
                )?;
                None
            }
            None => {
                // PERF: `envelope()` deep-clones every record into a new JSON
                // value on each trusted apply, only to check it; a snapshot
                // replay of thousands of rows pays that copy once more on top
                // of the request below. Checking a borrowed view of the
                // records would avoid it.
                crate::sync::codec::assert_sync_input(
                    &change.envelope(),
                    Some(change.resources()),
                    SyncInputCheck::Envelope,
                )?;
                assert_every_resource(change.records(), change.resources())?;
                None
            }
        };
        let op_id = match change {
            SyncChangeInput::Change(change) => change.op_id.clone(),
            SyncChangeInput::Snapshot(_) => host_uuid(host)?,
        };
        let mut named = serde_json::Map::new();
        let mut payloads = Vec::new();
        for (id, bytes) in change.resources() {
            named.insert(id.clone(), json!({ "payload": payloads.len() }));
            payloads.push(bytes.clone());
        }
        let mut request = json!({
            "kind": "sync.apply",
            "opId": op_id,
            "base": serde_json::to_value(change.base()).map_err(wire)?,
            "records": change.records().iter().map(|r: &SyncRecord| r.as_value().clone()).collect::<Vec<_>>(),
            "resources": named,
        });
        if let Some(author) = author {
            request["author"] = author;
        }
        if let Some(limits) = &options.limits {
            request["limits"] = limits.clone();
        }
        let (result, _) =
            self.call_with_cancel(host, request, payloads, &options.cancel, events)?;
        let written = result.get("written").and_then(Value::as_array).cloned().unwrap_or_default();
        publish_remote(&op_id, &written, options.origin.as_ref(), events)?;
        serde_json::from_value(result.get("result").cloned().unwrap_or_default()).map_err(wire)
    }

    /// Everything that differs from the file as opened (`snapshot`).
    pub fn snapshot(&mut self, host: &mut Host) -> Result<SyncSnapshot, EngineError> {
        self.require_table(None)?;
        let (result, payloads) =
            self.call(host, json!({ "kind": "sync.snapshot" }), Vec::new(), &mut |_| {})?;
        Ok(SyncSnapshot {
            base: serde_json::from_value(result["base"].clone()).map_err(wire)?,
            records: records_of(result.get("records"))?,
            resources: bytes_of(result.get("resources"), &payloads)?,
        })
    }
}

/// What `apply` takes: a change, or a snapshot loaded from rows.
#[derive(Debug, Clone)]
pub enum SyncChangeInput {
    Change(SyncChange),
    Snapshot(SyncSnapshot),
}

impl SyncChangeInput {
    /// The file the records belong to.
    pub fn base(&self) -> &SyncBase {
        match self {
            Self::Change(change) => &change.base,
            Self::Snapshot(snapshot) => &snapshot.base,
        }
    }

    /// The records to apply.
    pub fn records(&self) -> &[SyncRecord] {
        match self {
            Self::Change(change) => &change.records,
            Self::Snapshot(snapshot) => &snapshot.records,
        }
    }

    /// The bytes the records name, by id.
    pub fn resources(&self) -> &SyncResources {
        match self {
            Self::Change(change) => &change.resources,
            Self::Snapshot(snapshot) => &snapshot.resources,
        }
    }

    /// What `apply` checks of its input before anything runs, for a client
    /// that builds the `sync.apply` request itself (a native engine): an
    /// author given as `null` (an unsuccessful lookup) is refused, an
    /// author's input and a server-ordered document's rows are checked whole
    /// (`assertSyncInput`), and a trusted client apply has only its envelope
    /// and limits checked, and every resource a record names must be in the
    /// input (`assertEveryResource`). `server`: the document's order is
    /// `'server'` (`LocalDocumentSync.apply`).
    pub fn check(&self, author: Option<&Value>, server: bool) -> Result<(), EngineError> {
        match author {
            Some(Value::Null) => {
                Err(EngineError::with_message(EngineErrorCode::InvalidArg, "missing sync author"))
            }
            Some(_) => crate::sync::codec::assert_sync_input(
                &self.envelope(),
                Some(self.resources()),
                SyncInputCheck::Manifest,
            ),
            None if server => crate::sync::codec::assert_sync_input(
                &self.envelope(),
                Some(self.resources()),
                SyncInputCheck::Manifest,
            ),
            None => {
                crate::sync::codec::assert_sync_input(
                    &self.envelope(),
                    Some(self.resources()),
                    SyncInputCheck::Envelope,
                )?;
                assert_every_resource(self.records(), self.resources())
            }
        }
    }

    /// The input as JSON without its bytes, as `assertSyncInput` reads it.
    fn envelope(&self) -> Value {
        match self {
            Self::Change(change) => crate::sync::codec::change_envelope(change),
            Self::Snapshot(snapshot) => json!({
                "base": serde_json::to_value(&snapshot.base).unwrap_or_default(),
                "records": snapshot.records.iter().map(|r: &SyncRecord| r.as_value().clone()).collect::<Vec<_>>(),
            }),
        }
    }
}

/// Publish writes made for records from elsewhere (`publishRemote`): the
/// events their items fire, as the sessions' that wrote the records
/// (`origin.kind: 'remote'`), all in one transaction.
pub fn publish_remote(
    transaction_id: &str,
    written: &[Value],
    origin: Option<&Value>,
    events: EventSink<'_>,
) -> Result<(), EngineError> {
    let mut fired = Vec::new();
    for written in written {
        let item: crate::features::changes::item::ChangeItem =
            serde_json::from_value(written["item"].clone()).map_err(wire)?;
        let session = written["session"].as_str().unwrap_or_default().to_owned();
        for event in item.events()? {
            fired.push((event, session.clone()));
        }
    }
    let origin = origin.cloned().unwrap_or_else(|| json!({}));
    let at = origin
        .get("at")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| crate::clock::format_iso_instant(now_millis()));
    let count = fired.len();
    for (index, (mut event, session)) in fired.into_iter().enumerate() {
        event["origin"] = json!({
            "kind": "remote",
            "sessionId": origin.get("sessionId").and_then(Value::as_str).unwrap_or(&session),
            "subject": null,
            "at": at,
            "serverSequence": origin.get("serverSequence").cloned().unwrap_or(Value::Null),
            "transaction": { "id": transaction_id, "index": index, "count": count },
        });
        events(&event);
    }
    Ok(())
}

/// Call one `onPending` handler. A handler that fails is reported (the
/// panic hook prints it); the others still hear the submission.
fn notify_pending(notify: &mut SyncPendingHandler) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(notify));
}

fn now_millis() -> i64 {
    use crate::clock::Clock;
    crate::clock::SystemClock.now().epoch_millis
}

fn host_uuid(_host: &Host) -> Result<String, EngineError> {
    use crate::ids::IdSource;
    crate::ids::SystemIdSource.next_uuid_v4()
}

/// Every resource a record names is in the change: refused before anything
/// runs (`assertEveryResource`).
fn assert_every_resource(
    records: &[SyncRecord],
    resources: &SyncResources,
) -> Result<(), EngineError> {
    for record in records {
        for id in record.resources().values().filter_map(Value::as_str) {
            if !id.is_empty() && !resources.contains_key(id) {
                let key = record.key().map(crate::sync::key::encode_sync_key).unwrap_or_default();
                return Err(EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    format!(
                        "sync: the record of {key} names resource {id}, which the change doesn't carry"
                    ),
                )
                .with_details(json!({ "field": "resources", "id": id })));
            }
        }
    }
    Ok(())
}

/// A reply's result, its event, its payloads and its checkpoint, if any.
type Answer = (Value, Option<Value>, Vec<Vec<u8>>, Option<Value>);

fn answer_of(response: HostResponse) -> Result<Answer, EngineError> {
    let mut envelope: Value = serde_json::from_str(&response.json).map_err(wire)?;
    if let Some(error) = envelope.get_mut("error").filter(|e| !e.is_null()) {
        return Err(serde_json::from_value(error.take()).map_err(wire)?);
    }
    let event = envelope.get_mut("event").map(Value::take).filter(|e| !e.is_null());
    let checkpoint = envelope.as_object_mut().and_then(|envelope| envelope.remove("checkpoint"));
    Ok((envelope["result"].take(), event, response.payloads, checkpoint))
}

/// A reply's `checkpoint` with the bytes it names as its own payloads from
/// 0.
fn own_payloads(mut checkpoint: Value, payloads: &[Vec<u8>]) -> (Value, Vec<Vec<u8>>) {
    let mut own = Vec::new();
    if let Some(resources) = checkpoint.get_mut("resources").and_then(Value::as_object_mut) {
        for named in resources.values_mut() {
            let index = named.get("payload").and_then(Value::as_u64).unwrap_or(u64::MAX);
            if let Some(bytes) = payloads.get(index as usize) {
                named["payload"] = json!(own.len());
                own.push(bytes.clone());
            }
        }
    }
    (checkpoint, own)
}

fn records_of(records: Option<&Value>) -> Result<Vec<SyncRecord>, EngineError> {
    Ok(records
        .and_then(Value::as_array)
        .map(|records| records.iter().cloned().map(SyncRecord::from_value).collect())
        .unwrap_or_default())
}

/// Bytes by id from the payloads each id names.
fn bytes_of(resources: Option<&Value>, payloads: &[Vec<u8>]) -> Result<SyncResources, EngineError> {
    let mut found = IndexMap::new();
    for (id, named) in resources.and_then(Value::as_object).into_iter().flatten() {
        let index = named.get("payload").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
        let bytes = payloads.get(index).ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::WireFormat,
                format!("resource {id} names no payload"),
            )
        })?;
        found.insert(id.clone(), bytes.clone());
    }
    Ok(found)
}

fn wire(error: impl std::fmt::Display) -> EngineError {
    EngineError::with_message(EngineErrorCode::WireFormat, error.to_string())
}
