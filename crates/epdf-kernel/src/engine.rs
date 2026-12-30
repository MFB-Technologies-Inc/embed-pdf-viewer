//! The plugins' engine: `engine-core`'s `Engine` and `DocumentHandle`
//! contract, as one JSON envelope per operation.
//!
//! A call names its service path the way the TypeScript spells the member
//! chain: `metadata.read`, `pages.list`, `render.getPolicy`, and for a page
//! handle `page.render.render` with the page's object number alongside.
//! Arguments and results are JSON; binary members travel as
//! `{"$bytes": "<base64>"}`, which [`crate::bytes::Bytes`] reads and writes.
//!
//! This is the same move `crates/epdf-engine/src/host.rs` made for the worker
//! wire, and for the same reason: three implementations (the local engine,
//! the cloud engine, the conformance fake) sit behind one contract, and a
//! typed trait per service would be sixty signatures checked against nothing.
//! Each plugin wraps the calls it makes in typed functions over its own DTOs.

use std::rc::Rc;

use serde_json::Value;

use crate::error::Error;
use crate::rt::Promise;
use crate::store::Unsubscribe;

/// An engine call in flight: an `AbortablePromise`.
pub type EngineCall<T> = Promise<T>;

/// `CallPriority`: how much a call matters, with `fetch`'s words. `High` is
/// the main thing a view shows of a page (its picture), `Auto` everything
/// else (the default), `Low` background work about nothing the views show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CallPriority {
    High,
    Auto,
    Low,
}

/// `CallFacts`: what is true about a call for as long as it waits
/// (`doc.with(facts)`). `view` names the view whose own result the call is
/// (a render layer's pixels), so the engine ranks it by where its page is in
/// that view; absent, the result is shared by every view.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CallFacts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<CallPriority>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
}

pub trait Engine {
    fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>>;
    fn destroy(&self) -> EngineCall<()>;
    /// `isLocalEngine(engine)`: the engine carries the local brand
    /// (`LOCAL_ENGINE_BRAND`), so a plugin may open scratch documents on it
    /// (stamp's library imports, `services/asset-engine.ts:56`). A cloud or
    /// fake engine is unbranded. The native host (`epdf-viewer-host`'s
    /// `NativeEngine`) answers true, and epdf-web's `JsEngine` forwards the
    /// bridge's `isLocal` (Task 14.1).
    fn is_local(&self) -> bool {
        false
    }
    /// `engine.canOpenFiles`: whether `open` takes a file's bytes. True for a
    /// local engine and for the scripted ones; a cloud engine opens only what
    /// its server holds.
    fn can_open_files(&self) -> bool {
        true
    }
    /// `engine.fonts.list()` (`FontService.ts`): a local engine's registered
    /// fonts, each a `FontHandle` (`key`, `familyName`, `weight`, `italic`,
    /// `embeddingPermission`, `editingAuthorized`, `instanced`), in
    /// registration order. A cloud engine has no `fonts`; readers ask only an
    /// engine whose `is_local` is true, as `isLocalEngine` guards it. The
    /// default is none, which is what the native host registers and what
    /// epdf-web's `JsEngine` answers until the bridge has a font member.
    fn list_fonts(&self) -> Vec<Value> {
        Vec::new()
    }
}

/// A document's security service: what the session may do with it.
///
/// Invariant: an answer changes only with a store write, a document event
/// ([`DocumentHandle::subscribe`]) or a successful [`Self::unlock`]. A
/// plugin context keeps each `allows*` answer until one of those moves
/// (`PermissionMemo` in `plugin.rs`), where TypeScript asks the service on
/// every check, so an engine whose rights change some other way must emit
/// an event when they do, or plugins keep the old answer until something
/// else moves. The native host and epdf-web's bridge change rights only
/// by an unlock or with an event (a signing's new protection). A cloud
/// engine is unverified; a change it makes without an event is the
/// accepted divergence that `allows_keeps_an_answer_changed_without_an_event`
/// (`crates/epdf-kernel/tests/runtime.rs`) pins.
pub trait DocumentSecurity {
    fn allows(&self, capability: &str) -> bool;
    /// `allowsField(action, target)`: whether the session may `fill` or
    /// `sign` the field in `target.groupId`, or `set-group` a field to it.
    /// Required, not defaulted: a host that forgot it would refuse every
    /// field, which is how epdf-web's `JsSecurity` once disabled every
    /// widget of an unrestricted file.
    fn allows_field(&self, action: &str, target: &Value) -> bool;
    fn allows_annotation(&self, action: &str, target: &Value) -> bool {
        if action == "create" {
            self.allows_annotation_create()
        } else {
            self.allows_annotation_mutation(action, target)
        }
    }
    fn allows_annotation_create(&self) -> bool;
    /// [`Self::allows`], or `None` when the read failed (the document is
    /// gone) and answered the refusing default. A memo keeps only answers.
    fn try_allows(&self, capability: &str) -> Option<bool> {
        Some(self.allows(capability))
    }
    /// [`Self::allows_field`], or `None` when the read failed.
    fn try_allows_field(&self, action: &str, target: &Value) -> Option<bool> {
        Some(self.allows_field(action, target))
    }
    /// [`Self::allows_annotation_create`], or `None` when the read failed.
    fn try_allows_annotation_create(&self) -> Option<bool> {
        Some(self.allows_annotation_create())
    }
    fn allows_annotation_mutation(&self, action: &str, target: &Value) -> bool;
    fn allows_annotation_group_assignment(&self, group_id: &str) -> bool;
    fn effective_scope(&self) -> Vec<String>;
    /// `fieldRights()`: the rules of [`Self::allows_field`] as lists, for
    /// filling in, signing and putting a field in a group: every field
    /// (`{ all: true }`) or the groups the session's scope names
    /// (`{ all: false, groups }`). A courtesy for UI. Without a scope: every
    /// field by `doc.forms.fill` and `doc.sign`, and no group to put a field
    /// in.
    fn field_rights(&self) -> Value {
        serde_json::json!({
            "fill": { "all": self.allows("doc.forms.fill") },
            "sign": { "all": self.allows("doc.sign") },
            "setGroup": { "all": false, "groups": [] },
        })
    }
    fn identity(&self) -> Value;
    /// `DocumentSecurityState`.
    fn current(&self) -> Value;
    /// `PasswordPrompt`: `{state: 'none' | 'required' | ...}`.
    fn password_prompt(&self) -> Value;
    fn unlock(&self, input: Value) -> EngineCall<Value>;
}

/// `ObjectNumbersLost`: numbers this session can no longer use, and why.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ObjectNumbersLost {
    pub numbers: Vec<u32>,
    pub reason: ObjectNumbersLostReason,
}

/// `'reclaimed'`: the session expired and its numbers went to another one.
/// `'versioned'`: a new version was published, which numbers objects anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ObjectNumbersLostReason {
    Reclaimed,
    Versioned,
}

pub trait DocumentHandle {
    /// Whether writes remain in this tab until downloaded. Cloud documents return false.
    fn is_local(&self) -> bool {
        false
    }
    fn held_object_numbers(&self) -> usize {
        0
    }
    fn take_object_number(&self) -> Result<Option<u32>, Error> {
        Ok(None)
    }
    /// `objectNumbers.onLost(listener)`: called with numbers this session
    /// took or held that it can no longer use (creates naming them are
    /// refused). Returns the unsubscriber. A handle whose pool never loses
    /// numbers keeps the default, which never calls the listener.
    fn on_lost_object_numbers(&self, listener: Rc<dyn Fn(&ObjectNumbersLost)>) -> Unsubscribe {
        let _ = listener;
        Unsubscribe::noop()
    }
    fn reserve_object_numbers(&self, count: u32) -> EngineCall<()> {
        self.call("objectNumbers.reserve", None, vec![Value::from(count)]).convert(|_| Ok(()))
    }
    /// `objectNumbers.reserve(count)` for a count as JavaScript passes it:
    /// a whole number in range goes to [`Self::reserve_object_numbers`],
    /// and any other is refused as `LocalObjectNumberPool.reserve` refuses
    /// it, before the engine hears of it.
    fn reserve_object_number_count(&self, count: f64) -> EngineCall<()> {
        if count.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&count) {
            return self.reserve_object_numbers(count as u32);
        }
        Promise::rejected(
            Error::engine(
                "InvalidArg",
                format!("cannot reserve {} object numbers", crate::js::number_to_string(count)),
            )
            .with("details", serde_json::json!({ "field": "count" })),
        )
    }
    fn id(&self) -> String;
    /// `DocumentCapabilities`.
    fn capabilities(&self) -> Value;
    fn security(&self) -> Rc<dyn DocumentSecurity>;
    /// Whether an optional member exists: `render`, `actions`,
    /// `attachments`, `pieceInfo`, `redaction`, `signatures`, `fonts`,
    /// `version`, `downloadLayer`, `page.pieceInfo`, `page.measure`, and
    /// the members every shipped engine has but the
    /// contract leaves optional (`forms.applyEffects`, `pages.flatten`,
    /// `pages.extract`). The TypeScript feature-detects with
    /// `doc.render !== undefined`.
    fn has(&self, member: &str) -> bool;
    /// An asynchronous service call on the document, or on one of its pages
    /// when `pon` is given.
    fn call(&self, path: &str, pon: Option<u32>, args: Vec<Value>) -> EngineCall<Value>;
    /// `doc.with(facts)` then the call: [`call`](Self::call), carrying the
    /// facts the engine ranks queued work by. They change the queue order,
    /// never the answer, so a host that does not rank work (the cloud
    /// engine, the conformance fake, whose `with` returns the handle
    /// unchanged) keeps this default and ignores them.
    fn call_with(
        &self,
        _facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Value> {
        self.call(path, pon, args)
    }
    /// [`call`](Self::call), with the answer as the host has it, for a caller
    /// that reads it into its own type with [`Answer::decode`]. Settles in
    /// the turn `call` would, and keeps its abort. A host whose answers
    /// arrive as JSON text hands the text over unparsed.
    fn call_answer(&self, path: &str, pon: Option<u32>, args: Vec<Value>) -> EngineCall<Answer> {
        self.call(path, pon, args).convert_owned(|value| Ok(Answer::Value(value)))
    }
    /// [`call_with`](Self::call_with), with the answer as the host has it,
    /// as [`call_answer`](Self::call_answer) gives it. A host that ranks
    /// work by the facts and holds answers as JSON text overrides both.
    fn call_answer_with(
        &self,
        facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Answer> {
        self.call_with(facts, path, pon, args).convert_owned(|value| Ok(Answer::Value(value)))
    }
    /// `page(ref)` for the page whose `PageRef` names object number `pon`:
    /// the page's display index, or `EngineError(NotFound)`.
    fn page_index(&self, pon: u32) -> Result<u32, Error>;
    /// `events.subscribe(listener)`.
    fn subscribe(&self, listener: Rc<dyn Fn(&Value)>) -> Unsubscribe;
    /// `events.lastServerSequence()`.
    fn last_server_sequence(&self) -> Option<String> {
        None
    }
    /// `setWorkingSet(view, pages)`: what `view` shows of the document, a
    /// `WorkingSetPage[]` as JSON. A scheduling hint that changes no result;
    /// each call replaces the view's last set. A host that does not rank
    /// work ignores it, as the cloud engine does.
    fn set_working_set(&self, _view: &str, _pages: Value) {}
    /// `doc.sync.onChange(handler)`: `listener` gets each change a write of
    /// this document sends from now on, as JSON (`SyncChange`, its
    /// `resources` as `{"$bytes"}` values). Answers the unsubscriber. An
    /// engine refuses it as `doc.sync` does: `Conflict` with reason
    /// `sync-disabled` for a document opened without sync. A host with no
    /// `doc.sync` keeps this default, `unsupported`. The other members
    /// (`sync.apply`, `sync.snapshot`, `sync.keyOf`, `sync.refOf`) are
    /// [`call`](Self::call)s.
    fn on_sync_change(&self, listener: Rc<dyn Fn(&Value)>) -> Result<Unsubscribe, Error> {
        let _ = listener;
        Err(Error::new("[engine] this engine has no doc.sync").with("code", "unsupported"))
    }
    /// `doc.sync.order`: who orders the document's records, or `None` for a
    /// document opened without sync, and for a host with no `doc.sync`.
    fn sync_order(&self) -> Option<SyncOrder> {
        None
    }
    /// `doc.sync.onPending(handler)`, server order: `listener` is called
    /// after each local submission commits, and once soon after it is added
    /// when a submission already waits. Answers the unsubscriber. An engine
    /// refuses it as `doc.sync` does (`sync-disabled`, `wrong-sync-order`).
    /// A host with no `doc.sync` keeps this default, `unsupported`.
    /// `sync.pending` and `sync.answer` are [`call`](Self::call)s.
    fn on_sync_pending(&self, listener: Rc<dyn Fn()>) -> Result<Unsubscribe, Error> {
        let _ = listener;
        Err(Error::new("[engine] this engine has no doc.sync").with("code", "unsupported"))
    }
    /// `doc.sync.recovery`, server order: the `SyncRecovery` as JSON, or
    /// `null` for a document whose sync keeps nothing in storage.
    fn sync_recovery(&self) -> Value {
        Value::Null
    }
}

/// Who orders a document's sync records (`DocumentSync['order']`): each
/// device for itself, or a server that answers every edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncOrder {
    Client,
    Server,
}

impl SyncOrder {
    /// As `OpenInput.sync` spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            SyncOrder::Client => "client",
            SyncOrder::Server => "server",
        }
    }
}

impl dyn DocumentHandle {
    /// A typed call, awaited: `await doc.metadata.read()`. Costs the one turn
    /// the TypeScript `await` does; deserializing is synchronous.
    pub fn request<R: serde::de::DeserializeOwned + 'static>(
        &self,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> impl std::future::Future<Output = Result<R, Error>> + 'static {
        let call = self.call(path, pon, args);
        async move { decode(call.await?) }
    }
}

/// Read an engine answer into a plugin's DTO.
pub fn decode<R: serde::de::DeserializeOwned>(value: Value) -> Result<R, Error> {
    serde_json::from_value(value).map_err(|e| Error::new(format!("[engine] malformed answer: {e}")))
}

/// An engine answer before anyone reads it: the JSON text a host received,
/// or a value it already holds parsed. A large answer read into a plugin's
/// DTO from the text is parsed once, without a `Value` in between.
#[derive(Clone)]
pub enum Answer {
    Text(Rc<str>),
    Value(Value),
}

impl Answer {
    /// Read the answer into a plugin's DTO. A malformed answer reads the
    /// same as [`decode`]'s, without the text's line and column, so a host
    /// that answers with text and one that answers with a value refuse it
    /// in the same words.
    pub fn decode<R: serde::de::DeserializeOwned>(self) -> Result<R, Error> {
        match self {
            Answer::Text(text) => serde_json::from_str(&text).map_err(|e| {
                let message = e.to_string();
                let at = format!(" at line {} column {}", e.line(), e.column());
                let message = message.strip_suffix(&at).unwrap_or(&message);
                Error::new(format!("[engine] malformed answer: {message}"))
            }),
            Answer::Value(value) => decode(value),
        }
    }
}
