//! The kernel's `Engine` over `EngineWorker`: upstream's local engine
//! (`packages/engine/main/src/LocalEngine.ts`, `LocalDocumentHandle.ts`)
//! on this host. Lives on the kernel thread. An engine call becomes a
//! pending `Promise`; the worker's reply comes back as a kernel job that
//! settles it from `PENDING`.
//!
//! A write's reply carries the document events the host published. They go
//! to the document's `subscribe` listeners before the call resolves, as the
//! local engine publishes a write's facts once the worker confirms it. They
//! go out for a write its caller cancelled while it ran, too: the document
//! has changed, and only the caller stopped waiting (`settle`).
//!
//! What an answer hands out and nobody took is given back
//! (`WorkerQueue.giveBack`): a document opened for a caller that is gone is
//! closed (`open`), and a signing prepared for one is cancelled
//! ([`GiveBack`]).
//!
//! Document security is enforced from `ViewerConfig.scope`: `NativeSecurity`
//! answers from the same scope and permission bits the engine checks with,
//! and each write carries that authority (`guard.changeAuthority()`).
//!
//! A document opened with `syncStorage` keeps its server-ordered sync in
//! the app's storage (`WorkerQueue`'s writers): the open restores the stored
//! checkpoint before the first read, each call of the document waits in its
//! line (`sync_storage::gate`), and a write's caller hears of it once what it
//! changed is stored.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use epdf_engine::auth::scope::{
    CollabAction, CollabFilter, CollabTarget, DocCapability, FieldWriteAction, IdentityClaims,
    ParsedScope, parse_scope, permission_flags_of, plugin_of_permission,
};
use epdf_engine::cancel::CancelToken;
use epdf_engine::error::EngineError;
use epdf_engine::features::render::raster::{
    PageLayerRights, PagePictureRights, RenderOptions, check_render_usage_for, resolve_page_layers,
};
use epdf_engine::features::signature::protection::{describe_protection, protected_capabilities};
use epdf_engine::host::RequestEffect;
use epdf_engine::session::authority::SessionAuthority;
use epdf_ffi::KernelPost;
use epdf_kernel::engine::{
    CallFacts, DocumentHandle, DocumentSecurity, Engine, EngineCall, ObjectNumbersLost,
    ObjectNumbersLostReason, SyncOrder,
};
use epdf_kernel::geometry::PageRef;
use epdf_kernel::rt::{self, Resolver, TimerId};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Promise, Unsubscribe};
use serde_json::{Value, json};

use crate::engine_worker::EngineWorker;
use crate::host_table::HostTable;
use crate::sync_storage::binding::RecoveryCopy;
use crate::sync_storage::{self, RecoveryState, StorageBinding, SyncRecovery, gate, unavailable};
use crate::translate::{self, Client, Decode, Decoded, Reply, WireCall};

/// Who gets each call's answer, until the answer comes or the caller aborts.
type Pending = (u64, HashMap<u64, Resolver<Value>>);

/// A call on the worker: its document, and how to read the answer. Its
/// reply owns it, so one the worker drops unanswered leaves nothing behind.
struct Sent {
    doc: String,
    decode: Decode,
    /// The request's `kind`.
    kind: String,
    /// It waits in its document's storage line, which hears its answer
    /// even when its caller stopped waiting.
    lined: bool,
}

impl Sent {
    /// Whether the answer can tell of something the host now holds: a
    /// write's events and sync change, or the notice beside a signing it
    /// parked or let go. The others are reads, and session requests nobody
    /// is told of. None of these puts bytes in the `HostTable`, so one read
    /// with nobody to take its value leaves none there.
    fn tells(&self) -> bool {
        matches!(
            self.decode,
            Decode::Mutation | Decode::SyncApply { .. } | Decode::SyncAnswer | Decode::Inner
        )
    }
}
type Listener = Rc<dyn Fn(&Value)>;
type Listeners = (u64, HashMap<String, Vec<(u64, Listener)>>);
type LostListener = Rc<dyn Fn(&ObjectNumbersLost)>;

thread_local! {
    static PENDING: RefCell<Pending> = RefCell::new((0, HashMap::new()));
    /// `events.subscribe` listeners, by document id.
    static LISTENERS: RefCell<Listeners> = RefCell::new((0, HashMap::new()));
    /// Who listened to its document's sync as each call that can tell of a
    /// write was asked for, by job id, until its answer is read. A call's
    /// `Sent` crosses to the engine's client thread, and this does not.
    static ASKS: RefCell<HashMap<u64, SyncAsk>> = RefCell::new(HashMap::new());
    /// `destroy` calls waiting for the worker to drain, by id.
    static DRAINED: RefCell<(u64, HashMap<u64, Resolver<()>>)> = RefCell::new((0, HashMap::new()));
    /// Each open document's current `PageListSnapshot`: the one its open
    /// loaded, then the `layout` of every page write's event.
    static LAYOUTS: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
    /// Each open document's state, so a completed signature's event can
    /// hand it the new protection and its pool can drop its numbers.
    static STATES: RefCell<HashMap<String, std::rc::Weak<NativeDocumentState>>> =
        RefCell::new(HashMap::new());
    /// Each storage-backed document's binding (`WorkerQueue.writers`), from
    /// its open's answer until its close's.
    static BINDINGS: RefCell<HashMap<String, Rc<StorageBinding>>> = RefCell::new(HashMap::new());
    /// Each storage-backed document, by id, for as long as a handle of it
    /// lives: a closed document's recovery answers `closed`. The state
    /// keeps the recovery; an entry whose state is gone is dropped as the
    /// next one goes in, so the map never outgrows the live handles.
    static RECOVERIES: RefCell<HashMap<String, std::rc::Weak<NativeDocumentState>>> =
        RefCell::new(HashMap::new());
    /// What a storage line keeps of each call it sent, by job id.
    static LINED: RefCell<HashMap<u64, LinedCall>> = RefCell::new(HashMap::new());
    /// Calls whose reply timer fired: a late answer is dropped whole.
    static TIMED_OUT: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    /// The unlock checks a document's line holds until their restore is
    /// done: each check's job, and its document.
    static HELD: RefCell<HashMap<u64, String>> = RefCell::new(HashMap::new());
    /// The restore each open or unlock waits for, by document: a shutdown,
    /// or the open's abort, stops it (`job.restoring`).
    static RESTORES: RefCell<HashMap<String, AbortSignal>> = RefCell::new(HashMap::new());
    /// A test's look at each reply before it is read.
    static INTERCEPT: RefCell<Option<Interceptor>> = const { RefCell::new(None) };
}

/// A test's hook on replies: it keeps a reply by answering `None`.
type Interceptor = Rc<dyn Fn(HeldReply) -> Option<HeldReply>>;

/// What a storage line keeps of a call it sent.
struct LinedCall {
    doc: String,
    kind: String,
    /// A mutation, the restore or the unlock check (`waitsForReads`).
    waits_for_reads: bool,
    /// The line is released by the unlock that sent it, not by its answer.
    held: bool,
    /// A recovery copy: its end lets retries run again (`endCopy`).
    end_copy: Option<Box<dyn FnOnce()>>,
    /// `replyTimer`.
    timer: Option<TimerId>,
    /// Its answer is given back when its caller does not get it.
    give_back: Option<GiveBack>,
}

impl LinedCall {
    /// Call `id`, taken out of the calls a line keeps.
    fn take(id: u64) -> Option<LinedCall> {
        LINED.with(|calls| calls.borrow_mut().remove(&id))
    }

    /// Its reply timer stops and a copy ends.
    fn halt(&mut self) {
        if let Some(timer) = self.timer.take() {
            rt::clear_timer(timer);
        }
        if let Some(end) = self.end_copy.take() {
            end();
        }
    }

    /// Call `id` is done: it halts, its ask goes, and its line lets what
    /// waited go unless the unlock that sent it holds it.
    fn end(mut self, id: u64) {
        self.halt();
        ASKS.with(|asks| asks.borrow_mut().remove(&id));
        if !self.held {
            finish_lined(&self.doc, id);
        }
    }
}

/// A recovery copy's check, run again when its turn comes.
type CopyCheck = Rc<dyn Fn() -> Result<(), Error>>;

/// `WorkerQueue.giveBack` for a prepared signing (`releaseOf`): what it
/// takes to cancel one whose id nobody has. The document would refuse every
/// write while it is pending.
///
/// Every prepare waits in its document's line, and holds it until its answer
/// is read. The cancel goes ahead of what waits there, so it has the
/// prepare's own place: whatever was asked after the prepare finds the
/// document free. An abandoned open needs none of this, as no call can name
/// its document before the open hands it out: `open` closes it.
struct GiveBack {
    worker: EngineWorker,
    post: KernelPost,
}

impl GiveBack {
    fn cancel_signing(self, doc: &str, signing_id: &str) {
        let id = next_job();
        let call = translate::cancel_signing_request(doc, signing_id, id);
        let outgoing = Outgoing {
            id,
            request: call.request.to_string(),
            payloads: call.payloads,
            cancel: CancelToken::never(),
            stops_mid_call: false,
            sent: Sent {
                doc: doc.to_owned(),
                decode: call.decode,
                kind: "signatures.cancel".to_owned(),
                lined: true,
            },
        };
        let turn = Turn { gives_back: true, ..Turn::default() };
        if dispatch(&self.worker, &self.post, outgoing, turn) {
            gate::sent_ahead(doc, id);
        }
    }
}

/// How a call goes to the worker.
enum Route {
    /// In its document's line, if it has one.
    Queued,
    /// Ahead of everything waiting in line, holding it until answered: the
    /// restore an open or unlock inserts (`enqueueAt(indexOf(job))`).
    Ahead,
    /// In line, holding it until the unlock that sent it lets go.
    Held,
    /// A recovery copy, `check` run again when its turn comes
    /// (`checkRecoveryCopy`).
    Copy(CopyCheck),
}

/// A reply as it arrives, before it is read: a test can change it, keep
/// it, or let it go on.
#[doc(hidden)]
pub struct HeldReply {
    id: u64,
    sent: Sent,
    reply: Reply,
}

impl HeldReply {
    /// The request's `kind`.
    pub fn kind(&self) -> &str {
        &self.sent.kind
    }

    /// The envelope as the worker sent it.
    pub fn envelope(&mut self) -> Option<&mut Value> {
        self.reply.envelope_mut()
    }

    /// Make the envelope one that does not parse, as a reply garbled on
    /// the way.
    pub fn garble(&mut self) {
        self.reply.garble();
    }

    /// Read it now, as if it had just arrived.
    pub fn deliver(self) {
        settle(self.id, self.sent, self.reply);
    }
}

/// Look at every reply of this thread's engines before it is read, until
/// `None` is set again. For tests that lose, hold or change a reply.
#[doc(hidden)]
pub fn intercept_replies(hook: Option<Rc<dyn Fn(HeldReply) -> Option<HeldReply>>>) {
    INTERCEPT.with(|intercept| *intercept.borrow_mut() = hook);
}

/// `doc`'s storage binding, while it has one.
fn binding_of(doc: &str) -> Option<Rc<StorageBinding>> {
    BINDINGS.with(|bindings| bindings.borrow().get(doc).cloned())
}

/// The recovery of storage-backed document `doc` (`doc.sync.recovery`):
/// `None` for a document whose sync keeps nothing in storage.
pub fn sync_recovery(doc: &str) -> Option<SyncRecovery> {
    let state = RECOVERIES.with(|recoveries| recoveries.borrow().get(doc).cloned())?;
    state.upgrade()?.recovery.borrow().clone()
}

/// `noRecoveryCopy()`.
fn no_recovery_copy() -> Error {
    Error::engine("Conflict", "sync: no recovery copy available")
        .with("details", json!({ "reason": "no-recovery-copy" }))
}

/// Refuse call `id` with `error`, if its caller still waits.
fn refuse(id: u64, error: Error) {
    ASKS.with(|asks| asks.borrow_mut().remove(&id));
    if let Some(resolver) = PENDING.with(|p| p.borrow_mut().1.remove(&id)) {
        resolver.reject(error);
    }
}

/// `OBJECT_NUMBER_POOL_SIZE`: how many numbers the pool keeps; it gets them
/// as the document opens, and tops up to it (`LocalObjectNumberPool.ts`).
const OBJECT_NUMBER_POOL_SIZE: u32 = 64;
/// `REFILL_BELOW`: below this many, the pool asks for more in the
/// background.
const REFILL_BELOW: usize = 32;

pub struct NativeEngine {
    inner: Rc<Inner>,
}

struct Inner {
    worker: EngineWorker,
    post: KernelPost,
    documents: Cell<u64>,
    /// The asset engine: renders answer encoded bytes, not raw pixels.
    encoded_renders: bool,
    /// What its document ids start with. `PENDING`, `LISTENERS` and
    /// `LAYOUTS` are per kernel thread and keyed by id, and the asset engine
    /// shares the thread with the viewer's engine, so their ids must differ.
    prefix: &'static str,
    /// The scope every `open.fatMem` carries. What the file allows
    /// (`DEFAULT_LOCAL_SCOPE`) when none was set.
    scope: Vec<String>,
    /// The identity every open carries (`OpenInput.identity`), unless the
    /// open names its own: `ViewerConfig.identity` (P-1).
    identity: Option<Value>,
    /// The one shutdown every `destroy` shares, once one asked for it.
    destroying: RefCell<Option<Promise<()>>>,
}

impl NativeEngine {
    pub fn new(worker: EngineWorker, post: KernelPost, scope: Option<Vec<String>>) -> NativeEngine {
        NativeEngine::with(worker, post, false, scope)
    }

    /// The stamp plugin's asset engine: its own engine thread (PDFium's
    /// globals are per thread), with a PNG encoder, opening library bytes
    /// and answering previews as encoded bytes. The caller joins the worker
    /// when the session ends.
    pub fn assets(post: KernelPost) -> (NativeEngine, EngineWorker) {
        let worker = EngineWorker::spawn_with(|| {
            epdf_engine::host::Host::new().with_encoder(Box::new(crate::png_encoder::PngEncoder))
        });
        // Library bytes open with every permission, as upstream's asset
        // engine opens them (`asset-engine.ts`, `{ scope: ['*'] }`): a
        // library file's flags are no reason to refuse an import.
        let every = Some(vec!["*".to_string()]);
        (NativeEngine::with(worker.clone(), post, true, every), worker)
    }

    fn with(
        worker: EngineWorker,
        post: KernelPost,
        encoded_renders: bool,
        scope: Option<Vec<String>>,
    ) -> NativeEngine {
        let prefix = if encoded_renders { "asset" } else { "doc" };
        let documents = Cell::new(0);
        let scope = scope.unwrap_or_else(|| {
            epdf_engine::session::authority::DEFAULT_LOCAL_SCOPE
                .iter()
                .map(|s| s.to_string())
                .collect()
        });
        NativeEngine {
            inner: Rc::new(Inner {
                worker,
                post,
                documents,
                encoded_renders,
                prefix,
                scope,
                identity: None,
                destroying: RefCell::new(None),
            }),
        }
    }

    /// The engine with `identity` (an `Identity` as JSON) for every open
    /// that names none of its own. Called on the engine `new` returned,
    /// before anything shares it: a shared engine panics rather than open
    /// documents without the identity.
    pub fn identified(mut self, identity: Option<Value>) -> NativeEngine {
        let Some(inner) = Rc::get_mut(&mut self.inner) else {
            panic!("NativeEngine::identified on an engine already shared");
        };
        inner.identity = identity.filter(|identity| !identity.is_null());
        self
    }
}

/// The next job id: the `PENDING` key, and the request's `jobId`.
fn next_job() -> u64 {
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        p.0 += 1;
        p.0
    })
}

/// How many calls of this kernel thread wait for an answer.
#[cfg(test)]
pub(crate) fn pending_calls() -> usize {
    PENDING.with(|p| p.borrow().1.len())
}

impl Inner {
    /// Reserve a job id, build the call for document `doc` with it, and send
    /// it. Aborting rejects with an `AbortError` and cancels the call: one
    /// still in line never runs, a running read stops at the host's next
    /// check or completes, and its reply is dropped. A running write
    /// completes, and what it wrote is still told of, though its caller is
    /// gone (`settle`). The reply is read on the engine's client thread; the
    /// kernel thread only decodes it.
    fn send(
        &self,
        doc: &str,
        build: impl FnOnce(u64) -> Result<WireCall, Error>,
    ) -> Promise<Value> {
        self.send_as(doc, Route::Queued, build)
    }

    /// [`send`](Self::send), by `route`. A storage-backed document's calls
    /// wait in its line (`WorkerQueue.enqueue`): a call from inside its
    /// storage's own commit is refused, as is a recovery copy the binding
    /// does not allow, and a close stops the binding taking decisions.
    fn send_as(
        &self,
        doc: &str,
        route: Route,
        build: impl FnOnce(u64) -> Result<WireCall, Error>,
    ) -> Promise<Value> {
        let (promise, resolver) = Promise::pending();
        let id = next_job();
        let mut call = match build(id) {
            Ok(call) => call,
            Err(error) => return Promise::rejected(error),
        };
        let kind = call.request.get("kind").and_then(Value::as_str).unwrap_or_default().to_owned();
        let binding = binding_of(doc);
        if binding.as_ref().is_some_and(|binding| binding.calling_store()) {
            return Promise::rejected(Error::engine(
                "Conflict",
                "sync: storage cannot call its own document",
            ));
        }
        if matches!(route, Route::Copy(_))
            && !binding.as_ref().is_some_and(|binding| binding.can_download_copy())
        {
            return Promise::rejected(no_recovery_copy());
        }
        if kind == "close"
            && let Some(binding) = &binding
        {
            binding.begin_close();
        }
        // `noticingSyncChanges`: on a document opened with sync, each job
        // keeps the handlers listening as it is asked for, and a write no
        // handler listens to tells the host to send nothing.
        let ask = sync_ask(doc, &mut call.request);
        PENDING.with(|p| p.borrow_mut().1.insert(id, resolver));
        // A prepare holds its document's line, one opened for it if need be:
        // see `GiveBack`.
        let prepares = kind == "signatures.prepare";
        if prepares {
            gate::open_brief_line(doc);
        }
        let lined = prepares || gate::lined(doc);
        let sent = Sent { doc: doc.to_owned(), decode: call.decode, kind: kind.clone(), lined };
        if let Some(ask) = ask.filter(|_| sent.tells()) {
            ASKS.with(|asks| asks.borrow_mut().insert(id, ask));
        }
        // `WorkerHost` runs a write in one go: an abort after it has started
        // never stops half of it.
        let effect = RequestEffect::of(&kind);
        let stops_mid_call = !matches!(
            effect,
            Some(RequestEffect::Write | RequestEffect::ContentWrite | RequestEffect::RuntimeWrite)
        );
        let incremental = kind == "document.saveBuffer"
            && call.request.get("mode").and_then(Value::as_str) == Some("incremental");
        let cancel = CancelToken::default();
        let outgoing = Outgoing {
            id,
            request: call.request.to_string(),
            payloads: call.payloads,
            cancel: cancel.clone(),
            stops_mid_call,
            sent,
        };
        if lined {
            // `waitsForReads`: a mutation, the restore and the unlock check
            // wait for the reads before them and hold back what follows; a
            // close waits for everything before it. In a brief line only a
            // prepare holds anything back.
            let waits_for_reads = kind == "sync.restore"
                || kind == "document.checkPasswordPermissions"
                || matches!(effect, Some(RequestEffect::Write | RequestEffect::ContentWrite));
            let barrier =
                prepares || (!gate::is_brief(doc) && (waits_for_reads || kind == "close"));
            let (held, ahead) = (matches!(route, Route::Held), matches!(route, Route::Ahead));
            let copy = match route {
                Route::Copy(check) => Some((check, incremental)),
                _ => None,
            };
            let (worker, post) = (self.worker.clone(), self.post.clone());
            let turn = Turn { waits_for_reads, held, copy, gives_back: false };
            let send = move || dispatch(&worker, &post, outgoing, turn);
            if ahead {
                if send() {
                    gate::sent_ahead(doc, id);
                }
            } else {
                if held {
                    HELD.with(|h| h.borrow_mut().insert(id, doc.to_owned()));
                }
                gate::enqueue(doc, id, barrier, cancel.clone(), Box::new(send));
            }
        } else {
            dispatch(&self.worker, &self.post, outgoing, Turn::default());
        }
        promise.with_abort(move |reason| {
            if let Some(resolver) = PENDING.with(|p| p.borrow_mut().1.remove(&id)) {
                cancel.cancel();
                resolver.reject(Error::abort(reason));
            }
        })
    }

    /// Close `doc` on the host, answering nobody: the cleanup for an open
    /// that will not hand out a document.
    fn close(&self, doc: &str) {
        let _ = self.send(doc, |job| Ok(translate::close_request(doc, job)));
    }
}

/// A call ready for the worker.
struct Outgoing {
    id: u64,
    request: String,
    payloads: Vec<Vec<u8>>,
    cancel: CancelToken,
    stops_mid_call: bool,
    sent: Sent,
}

/// What a call's turn in its document's line depends on.
#[derive(Default)]
struct Turn {
    /// [`LinedCall::waits_for_reads`].
    waits_for_reads: bool,
    /// [`LinedCall::held`].
    held: bool,
    /// A recovery copy's check, and whether it asks for an incremental save.
    copy: Option<(CopyCheck, bool)>,
    /// It gives back what an abandoned call left ([`GiveBack`]).
    gives_back: bool,
}

/// Send `call` to the worker, answering whether it went. A call of a
/// storage-backed document is checked again as its turn comes
/// (`WorkerQueue.tick`): one aborted while it waited never goes, a stopped
/// binding refuses everything but a close, a recovery copy and what gives a
/// signing back, and a copy checks it may still be made. A mutation, the
/// restore and a copy get a reply timer (`workerTimeoutMs`).
fn dispatch(worker: &EngineWorker, post: &KernelPost, call: Outgoing, turn: Turn) -> bool {
    let Turn { waits_for_reads, held, copy, gives_back } = turn;
    let Outgoing { id, request, payloads, cancel, stops_mid_call, sent } = call;
    if cancel.is_cancelled() {
        ASKS.with(|asks| asks.borrow_mut().remove(&id));
        return false;
    }
    let mut end_copy = None;
    let mut timer = None;
    if sent.lined {
        let binding = binding_of(&sent.doc);
        if let Some(failure) = binding.as_ref().and_then(|binding| binding.failure())
            && sent.kind != "close"
            && copy.is_none()
            && !gives_back
        {
            refuse(id, failure);
            return false;
        }
        if let Some((check, incremental)) = copy {
            let began = match &binding {
                Some(binding) if binding.can_download_copy() && incremental => {
                    check().map(|()| binding.begin_copy())
                }
                _ => Err(no_recovery_copy()),
            };
            match began {
                Ok(end) => end_copy = Some(end),
                Err(error) => {
                    refuse(id, error);
                    return false;
                }
            }
        }
        if let Some(binding) = binding.filter(|_| waits_for_reads || end_copy.is_some()) {
            let ms = binding.timeouts().worker_timeout_ms;
            timer = Some(rt::set_timeout(ms, move || timed_out(id)));
        }
        let lined = LinedCall {
            doc: sent.doc.clone(),
            kind: sent.kind.clone(),
            waits_for_reads,
            held,
            end_copy,
            timer,
            give_back: (sent.kind == "signatures.prepare")
                .then(|| GiveBack { worker: worker.clone(), post: post.clone() }),
        };
        LINED.with(|calls| calls.borrow_mut().insert(id, lined));
    }
    // A call the worker drops unanswered, aborted before it ran, still
    // leaves its document's line.
    let dropped = sent.lined.then(|| Unanswered { post: post.clone(), id, armed: true });
    let post = post.clone();
    let aborted = cancel.clone();
    worker.submit(
        request,
        payloads,
        cancel,
        stops_mid_call,
        Box::new(move |response| {
            if let Some(mut answered) = dropped {
                answered.armed = false;
            }
            // The abort settled it, and a read has nothing else to tell,
            // unless its document's line waits for it.
            if aborted.is_cancelled() && !sent.tells() && !sent.lined {
                return;
            }
            let reply = Reply::parse(response);
            post(Box::new(move || arrive(id, sent, reply)));
        }),
    );
    true
}

/// Dropped with a lined call's reply closure if the worker never calls
/// it: the call leaves its line on the kernel thread.
struct Unanswered {
    post: KernelPost,
    id: u64,
    armed: bool,
}

impl Drop for Unanswered {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let id = self.id;
        (self.post)(Box::new(move || {
            // A call whose timer fired keeps its id until its answer; one
            // never coming lets it go here.
            TIMED_OUT.with(|timed| timed.borrow_mut().remove(&id));
            if let Some(call) = LinedCall::take(id) {
                call.end(id);
            }
        }));
    }
}

/// `workerTimeout(job, writer)`: the worker did not answer call `id` in
/// time. A copy's caller hears so; a restore's open fails before anything
/// is claimed; a mutation's may have committed, so the binding stops. Its
/// answer, should it come, is dropped.
fn timed_out(id: u64) {
    let Some(mut call) = LinedCall::take(id) else { return };
    TIMED_OUT.with(|timed| timed.borrow_mut().insert(id));
    // The timer has fired.
    call.timer = None;
    let copy = call.end_copy.is_some();
    call.halt();
    let error = if copy {
        Error::engine("Conflict", "sync: recovery copy timed out")
            .with("details", json!({ "reason": "recovery-copy-timeout" }))
    } else if call.kind == "sync.restore" {
        Error::engine("Conflict", "sync: timed out restoring the checkpoint")
            .with("details", json!({ "reason": "restore-timeout" }))
    } else {
        binding_of(&call.doc).map_or_else(|| unavailable("recovery-required"), |b| b.stop())
    };
    refuse(id, error);
    call.end(id);
}

/// Call `id` of `doc` is done: its line lets what waited go, and a
/// document no binding is left for stops waiting in line once it is empty.
fn finish_lined(doc: &str, id: u64) {
    gate::finish(doc, id);
    if binding_of(doc).is_none() {
        gate::close_line(doc);
    }
}

/// A reply arrived: a test's hook sees it first.
fn arrive(id: u64, sent: Sent, reply: Reply) {
    let hook = INTERCEPT.with(|intercept| intercept.borrow().clone());
    let held = HeldReply { id, sent, reply };
    let held = match hook {
        Some(hook) => hook(held),
        None => Some(held),
    };
    if let Some(held) = held {
        held.deliver();
    }
}

/// Read call `id`'s reply. For a storage-backed document first
/// (`WorkerQueue.handleResponse`): a late reply after its timer is dropped;
/// a checkpoint of `null` releases the claim for a reopen; changes are
/// stored before the caller, or anyone listening, hears of the write, and a
/// failed store refuses it with the binding's failure; a write that
/// enqueued or settled a submission without changes, which would wake a
/// sender for nothing stored, stops the binding, as does a write whose
/// reply or checkpoint does not read; and a close releases the slot before
/// it resolves.
fn settle(id: u64, sent: Sent, mut reply: Reply) {
    if !sent.lined {
        return settle_now(id, &sent, reply, None);
    }
    if TIMED_OUT.with(|timed| timed.borrow_mut().remove(&id)) {
        return;
    }
    let mut call = LinedCall::take(id);
    if let Some(timer) = call.as_mut().and_then(|call| call.timer.take()) {
        rt::clear_timer(timer);
    }
    let give_back = call.as_mut().and_then(|call| call.give_back.take());
    // What waits for reads and is neither the restore nor the unlock check.
    let write = call.as_ref().is_some_and(|call| call.waits_for_reads)
        && !matches!(sent.kind.as_str(), "sync.restore" | "document.checkPasswordPermissions");
    let doc = sent.doc.clone();
    let finish = move || match call {
        Some(call) => call.end(id),
        None => finish_lined(&doc, id),
    };
    let binding = binding_of(&sent.doc);
    // A write's reply that does not read may stand for a commit storage
    // never gets: fence the binding, as upstream does with any uncertain
    // write (`WorkerQueue.ts:417-421`, `:719-720`).
    let fenced = binding.as_ref().filter(|_| write);
    if !reply.reads()
        && let Some(binding) = fenced
    {
        refuse(id, binding.stop());
        return finish();
    }
    match reply.take_checkpoint() {
        Some(Err(error)) => {
            refuse(id, fenced.map_or(error, |binding| binding.stop()));
            return finish();
        }
        Some(Ok(None)) => {
            if let Some(binding) = &binding {
                binding.release(RecoveryState::Reopen);
            }
        }
        Some(Ok(Some(changes))) => {
            let Some(binding) = binding else {
                refuse(id, Error::engine("WireFormat", "sync: unexpected checkpoint"));
                return finish();
            };
            // The sent job stays a barrier until its batch is stored.
            let stored = binding.write(changes);
            rt::spawn(async move {
                match stored.await {
                    Ok(()) => settle_now(id, &sent, reply, give_back),
                    Err(_) => refuse(id, binding.stop()),
                }
                finish();
            });
            return;
        }
        None => {}
    }
    if let Some(binding) = binding {
        let result = reply.result();
        let enqueued =
            result.and_then(|result| result.get("sync")).and_then(|facts| facts.get("enqueued"))
                == Some(&Value::Bool(true));
        let settled = sent.kind == "sync.answer"
            && result.and_then(|result| result.get("status")).and_then(Value::as_str)
                == Some("settled");
        if enqueued || settled {
            refuse(id, binding.stop());
            return finish();
        }
        if reply.refusal_reason() == Some("recovery-required") {
            binding.stop();
        }
        if sent.kind == "close" {
            BINDINGS.with(|bindings| bindings.borrow_mut().remove(&sent.doc));
            let closed = binding.close();
            rt::spawn(async move {
                match closed.await {
                    Ok(()) => settle_now(id, &sent, reply, give_back),
                    Err(error) => refuse(id, error),
                }
                finish();
            });
            return;
        }
    }
    settle_now(id, &sent, reply, give_back);
    finish();
}

/// Answer call `id`. One aborted has no resolver left: its caller got the
/// `AbortError`. If it wrote all the same, the document has changed, so its
/// events and its sync change still go out, as for any write; otherwise
/// every mirror of the document, and every copy it exchanges annotations
/// with, would be stale for good. Upstream's local engine tells nobody
/// (`WorkerQueue.handleResponse` rejects an aborted job): ER-D1.
///
/// A prepared signing whose caller does not get it is then given back, and
/// its cancel is told of too: whoever heard of the signing hears it is gone.
fn settle_now(id: u64, sent: &Sent, reply: Reply, give_back: Option<GiveBack>) {
    let signing = give_back.and_then(|give_back| {
        let prepared = reply.result()?.get("result")?;
        Some((give_back, prepared.get("signingId")?.as_str()?.to_owned()))
    });
    if !answer_call(id, sent, reply)
        && let Some((give_back, signing_id)) = signing
    {
        give_back.cancel_signing(&sent.doc, &signing_id);
    }
}

/// [`settle_now`]'s answer: whether the caller got its value.
fn answer_call(id: u64, sent: &Sent, reply: Reply) -> bool {
    let resolver = PENDING.with(|p| p.borrow_mut().1.remove(&id));
    let ask = ASKS.with(|asks| asks.borrow_mut().remove(&id));
    if resolver.is_none() && !sent.tells() {
        return false;
    }
    let delivered = match translate::decode(&sent.decode, reply) {
        Ok(decoded) => deliver(sent, ask.as_ref(), decoded).map_err(engine_refusal),
        Err(error) => {
            // With no caller: refused, or it never ran. Nothing was written.
            if let Some(resolver) = resolver {
                resolver.reject(error);
            }
            return false;
        }
    };
    match (resolver, delivered) {
        (Some(resolver), Ok(value)) => {
            resolver.resolve(value);
            return true;
        }
        (Some(resolver), Err(error)) => resolver.reject(error),
        (None, Ok(_)) => {}
        // Written, but what was written doesn't read: a bug in the host,
        // and no caller is left to hear of it. Printed, as a panicking
        // `onChange` handler is (`sync_send`).
        (None, Err(error)) => eprintln!(
            "[epdf-viewer-host] a cancelled write of document {} was not told of: {error:?}",
            sent.doc
        ),
    }
    false
}

/// Publish what an answer tells of its document, then hand back its value
/// for the caller (`LocalDocumentSync.call`: the write's events, then its
/// change to the handlers, then the answer).
fn deliver(sent: &Sent, ask: Option<&SyncAsk>, mut decoded: Decoded) -> Result<Value, EngineError> {
    let doc = &sent.doc;
    for event in &decoded.events {
        publish(doc, event);
    }
    if let (Some(ask), Some(facts)) = (ask, decoded.sync.take()) {
        // Its events are out, so its records go now (`published`).
        let op_id = facts.get("opId").and_then(Value::as_str).unwrap_or_default().to_owned();
        ask.table.notice(facts, ask);
        ask.table.published(&op_id)?;
    }
    if let Decode::SyncApply { op_id, origin } = &sent.decode {
        let written =
            decoded.value.get("written").and_then(Value::as_array).cloned().unwrap_or_default();
        epdf_engine::features::sync::client::publish_remote(
            op_id,
            &written,
            origin.as_ref(),
            &mut |event| publish(doc, event),
        )?;
        return Ok(decoded.value.get_mut("result").map(Value::take).unwrap_or_default());
    }
    if let Decode::SyncAnswer = &sent.decode {
        // `notice` of a `sync.answer`: whether a submission still waits, and
        // the events of what the answer wrote, as the server's.
        let written =
            decoded.value.get("written").and_then(Value::as_array).cloned().unwrap_or_default();
        let has_pending = decoded.value.get("hasPending") == Some(&Value::Bool(true));
        if let Some(ask) = ask {
            ask.table.answered(&written, has_pending)?;
        }
        return Ok(decoded.value.get_mut("status").map(Value::take).unwrap_or_default());
    }
    Ok(decoded.value)
}

/// Who listens as a job is asked for (`SyncAsk`): the `onChange` handlers
/// listening then, whose the job's records are, also after they stop.
struct SyncAsk {
    table: Rc<SyncTable>,
    listeners: Rc<[Listener]>,
}

/// A local write the worker answered: its `SyncWriteFacts`, and the
/// handlers listening as it was asked for (`AnsweredWrite`).
struct AnsweredWrite {
    facts: Value,
    listeners: Rc<[Listener]>,
}

/// What every handle of one open document shares of its sync
/// (`LocalSyncTable`): its order, the change and pending handlers, and each
/// local write the worker answered until its records are sent.
pub(crate) struct SyncTable {
    doc: String,
    order: SyncOrder,
    state: RefCell<TableState>,
}

#[derive(Default)]
struct TableState {
    /// One entry for each `onChange` call still listening, by its own id.
    listenings: Vec<(u64, Listener)>,
    /// The handlers listening now, each once. A new list replaces it when
    /// one joins or stops, so a job keeps the handlers that listened as it
    /// was asked for.
    listeners: Option<Rc<[Listener]>>,
    next: u64,
    /// The local writes answered and not sent yet, by `opId`, in the order
    /// they were answered.
    unsent: Vec<(String, AnsweredWrite)>,
    /// The `onPending` handlers, by their own id.
    senders: Vec<(u64, Rc<dyn Fn()>)>,
    /// A submission may wait (`hasPending`).
    has_pending: bool,
}

impl SyncTable {
    fn new(doc: String, order: SyncOrder) -> SyncTable {
        SyncTable { doc, order, state: RefCell::default() }
    }

    /// `onChange(handler)`: `handler` gets the records of each write asked
    /// for from now until it stops. The stop ends this call's listening
    /// alone: the same function may be listening again by then, from another
    /// call, and keeps listening.
    fn on_change(self: &Rc<Self>, handler: Listener) -> Unsubscribe {
        let id = {
            let mut state = self.state.borrow_mut();
            let id = state.next;
            state.next += 1;
            state.listenings.push((id, handler));
            state.listeners = None;
            id
        };
        let table = Rc::downgrade(self);
        Unsubscribe::new(move || {
            if let Some(table) = table.upgrade() {
                let mut state = table.state.borrow_mut();
                let before = state.listenings.len();
                state.listenings.retain(|(each, _)| *each != id);
                if state.listenings.len() != before {
                    state.listeners = None;
                }
            }
        })
    }

    /// The handlers listening now: a function that listens more than once
    /// is called once for a write (`listen`, P-8: the same `Rc`).
    fn listeners(&self) -> Rc<[Listener]> {
        let mut state = self.state.borrow_mut();
        if let Some(listeners) = &state.listeners {
            return listeners.clone();
        }
        let mut once: Vec<Listener> = Vec::new();
        for (_, handler) in &state.listenings {
            if !once.iter().any(|held| Rc::ptr_eq(held, handler)) {
                once.push(handler.clone());
            }
        }
        let listeners: Rc<[Listener]> = once.into();
        state.listeners = Some(listeners.clone());
        listeners
    }

    /// `onPending(handler)`: registered before checking for work already
    /// waiting, so a commit cannot fall between. A submission that waits now
    /// is told of on a later turn, if it still waits and `handler` still
    /// listens then.
    fn on_pending(self: &Rc<Self>, handler: Rc<dyn Fn()>) -> Unsubscribe {
        let (id, waiting) = {
            let mut state = self.state.borrow_mut();
            let id = state.next;
            state.next += 1;
            state.senders.push((id, handler.clone()));
            (id, state.has_pending)
        };
        if waiting {
            let table = Rc::downgrade(self);
            rt::spawn(async move {
                rt::tick().await;
                let Some(table) = table.upgrade() else { return };
                let still = {
                    let state = table.state.borrow();
                    state.has_pending && state.senders.iter().any(|(each, _)| *each == id)
                };
                if still {
                    notify_pending(&handler);
                }
            });
        }
        let table = Rc::downgrade(self);
        Unsubscribe::new(move || {
            if let Some(table) = table.upgrade() {
                table.state.borrow_mut().senders.retain(|(each, _)| *each != id);
            }
        })
    }

    /// Every `onPending` handler hears that a submission waits
    /// (`wakeSenders`); one a handler removed is not called.
    fn wake_senders(&self) {
        let senders: Vec<(u64, Rc<dyn Fn()>)> = self.state.borrow().senders.clone();
        for (id, notify) in senders {
            let listening = self.state.borrow().senders.iter().any(|(each, _)| *each == id);
            if listening {
                notify_pending(&notify);
            }
        }
    }

    /// `resumePending()`: a restore left a submission waiting, so a sender
    /// listening now hears of it.
    fn resume_pending(&self) {
        self.state.borrow_mut().has_pending = true;
        self.wake_senders();
    }

    /// A job is asked for: who listens now (`ask`).
    fn ask(self: &Rc<Self>) -> SyncAsk {
        SyncAsk { table: self.clone(), listeners: self.listeners() }
    }

    /// What a local write's answer says of the sync (`notice`): its facts,
    /// for those of its `ask`, wait for its events to be published.
    fn notice(&self, facts: Value, ask: &SyncAsk) {
        let op_id = facts.get("opId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let write = AnsweredWrite { facts, listeners: ask.listeners.clone() };
        let mut state = self.state.borrow_mut();
        state.unsent.retain(|(each, _)| *each != op_id);
        state.unsent.push((op_id, write));
    }

    /// `notice` of a `sync.answer`: whether a submission still waits, and
    /// what the answer wrote, published as the server's.
    fn answered(&self, written: &[Value], has_pending: bool) -> Result<(), EngineError> {
        self.state.borrow_mut().has_pending = has_pending;
        if written.is_empty() {
            return Ok(());
        }
        use epdf_engine::ids::IdSource;
        let id = epdf_engine::ids::SystemIdSource.next_uuid_v4()?;
        let doc = &self.doc;
        epdf_engine::features::sync::client::publish_remote(&id, written, None, &mut |event| {
            publish(doc, event)
        })
    }

    /// The last event of write `op_id` is out (`published`): its records go
    /// now, unless the close sent them first.
    fn published(&self, op_id: &str) -> Result<(), EngineError> {
        let write = {
            let mut state = self.state.borrow_mut();
            let at = state.unsent.iter().position(|(each, _)| each == op_id);
            at.map(|at| state.unsent.remove(at).1)
        };
        match write {
            Some(write) => self.send(&write),
            None => Ok(()),
        }
    }

    /// What a published write sent (`send`): what waited for an annotation
    /// it brought back is shown now, as the sessions' that wrote it; a
    /// submission wakes the `onPending` handlers; any other write's records
    /// go to its handlers.
    fn send(&self, write: &AnsweredWrite) -> Result<(), EngineError> {
        use epdf_engine::features::sync::client::publish_remote;
        use epdf_engine::ids::IdSource;
        let settled =
            write.facts.get("settled").and_then(Value::as_array).cloned().unwrap_or_default();
        if !settled.is_empty() {
            let id = epdf_engine::ids::SystemIdSource.next_uuid_v4()?;
            let doc = &self.doc;
            publish_remote(&id, &settled, None, &mut |event| publish(doc, event))?;
        }
        if write.facts.get("enqueued") == Some(&Value::Bool(true)) {
            self.state.borrow_mut().has_pending = true;
            self.wake_senders();
            return Ok(());
        }
        self.deliver(write);
        Ok(())
    }

    /// Hand a write's records to each handler that listened as it was asked
    /// for (`deliver`): one that stopped since still gets them.
    fn deliver(&self, write: &AnsweredWrite) {
        let facts = &write.facts;
        // No base: no handler listened as the write was asked for.
        let Some(base) = facts.get("base").filter(|base| !base.is_null()) else { return };
        let records = facts.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
        if facts.get("enqueued") == Some(&Value::Bool(true)) || records.is_empty() {
            return;
        }
        let change = json!({
            "format": epdf_engine::sync::types::SYNC_CHANGE_FORMAT,
            "version": epdf_engine::sync::types::SYNC_CHANGE_VERSION,
            "base": base,
            "opId": facts.get("opId").and_then(Value::as_str).unwrap_or_default(),
            "records": records,
            "resources": facts.get("resources").cloned().unwrap_or_else(|| json!({})),
        });
        for handler in write.listeners.iter() {
            // A handler that fails is reported by the panic hook; the write
            // stands and the other handlers get the change (CU-C6-D7).
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(&change)));
        }
    }

    /// The document is closing (`closing`): `pending()` refuses from now on,
    /// so no hint of pending work is sent. The writes asked for before still
    /// send their records.
    fn closing(&self) {
        self.state.borrow_mut().senders.clear();
    }

    /// The close was answered, after every write asked for before it
    /// (`close`): the records of one not sent yet go out now, in the order
    /// the writes were answered. Nothing more is sent.
    fn close(&self) {
        let unsent = {
            let mut state = self.state.borrow_mut();
            state.senders.clear();
            std::mem::take(&mut state.unsent)
        };
        for (_, write) in &unsent {
            self.deliver(write);
        }
        let mut state = self.state.borrow_mut();
        state.listenings.clear();
        state.listeners = None;
        drop(state);
        // Every call asked for before the close was answered before it; one
        // the worker dropped unanswered leaves its ask here.
        ASKS.with(|asks| asks.borrow_mut().retain(|_, ask| !std::ptr::eq(&*ask.table, self)));
    }
}

/// Call one `onPending` handler. A handler that fails is reported by the
/// panic hook; the others still hear the submission.
fn notify_pending(notify: &Rc<dyn Fn()>) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| notify()));
}

/// The sync of `doc`, when it was opened with sync and is open.
fn sync_table(doc: &str) -> Option<Rc<SyncTable>> {
    STATES
        .with(|s| s.borrow().get(doc).and_then(std::rc::Weak::upgrade))
        .and_then(|state| state.sync.clone())
}

/// Who listens to `doc`'s sync as a job is asked for, and a write no
/// handler listens to marked `syncSendsNothing`. `None` for a document
/// without sync.
fn sync_ask(doc: &str, request: &mut Value) -> Option<SyncAsk> {
    let ask = sync_table(doc)?.ask();
    if ask.listeners.is_empty() && request.get("opId").is_some() {
        request["syncSendsNothing"] = json!(true);
    }
    Some(ask)
}

/// Send `facts` as a write of `doc` answered now, to the handlers listening
/// now: what a write's answer hands its table.
#[cfg(test)]
pub(crate) fn sync_send(doc: &str, facts: &Value) -> Result<(), EngineError> {
    let Some(table) = sync_table(doc) else { return Ok(()) };
    let write = AnsweredWrite { facts: facts.clone(), listeners: table.listeners() };
    table.send(&write)
}

/// `doc.sync` on a document opened without it (`requireTable`).
fn sync_disabled() -> Error {
    Error::engine("Conflict", "open with sync: 'client' or 'server' to exchange annotations")
        .with("details", json!({ "reason": "sync-disabled" }))
}

/// `doc.sync` called for the order the document was not opened in
/// (`requireTable(expected)`).
fn wrong_sync_order(expected: SyncOrder, actual: SyncOrder) -> Error {
    Error::engine(
        "Conflict",
        format!("sync: this operation requires {} ordering", expected.as_str()),
    )
    .with(
        "details",
        json!({
            "reason": "wrong-sync-order",
            "expected": expected.as_str(),
            "actual": actual.as_str(),
        }),
    )
}

/// The layout a page write's event carries, as `kernel.rs` reads it.
fn page_layout(event: &Value) -> Option<&Value> {
    match event.get("type").and_then(Value::as_str)? {
        "pages.reordered" | "pages.rotated" | "pages.deleted" | "pages.inserted"
        | "pages.restored" | "pages.named" => event.get("layout"),
        _ => None,
    }
}

/// Hand `event` to `doc`'s listeners. A listener added or removed by one of
/// them takes effect from the next event.
fn publish(doc: &str, event: &Value) {
    // A write can be answered after its document closed, which dropped the
    // layout for good.
    if let Some(layout) = page_layout(event)
        && STATES.with(|s| s.borrow().contains_key(doc))
    {
        LAYOUTS.with(|l| l.borrow_mut().insert(doc.to_owned(), layout.clone()));
    }
    let listeners: Vec<Listener> = LISTENERS.with(|l| {
        l.borrow().1.get(doc).map_or_else(Vec::new, |v| v.iter().map(|(_, f)| f.clone()).collect())
    });
    let state = STATES.with(|s| s.borrow().get(doc).and_then(std::rc::Weak::upgrade));
    // `LocalDocumentSignaturesService.complete`: a completed signing moved
    // the document to new saved bytes. What its signatures forbid applies
    // from the next call on (`setProtection`), and the write's second fact
    // is `document.versioned`: byte-level facts must be re-read.
    if event.get("type").and_then(Value::as_str) == Some("signatures.completed") {
        if let Some(state) = &state {
            state.take_protection(event.get("protection").unwrap_or(&Value::Null));
        }
        for listener in listeners.iter() {
            listener(event);
        }
        let mut origin = event.get("origin").cloned().unwrap_or(Value::Null);
        if let Some(tx) = origin.get_mut("transaction").filter(|tx| tx.is_object()) {
            tx["index"] = json!(1);
        }
        let versioned = json!({
            "type": "document.versioned",
            "version": event.get("version").cloned().unwrap_or(Value::Null),
            "origin": origin,
        });
        publish(doc, &versioned);
        return;
    }
    // `LocalObjectNumberPool`: a new version numbers objects anew.
    if event.get("type").and_then(Value::as_str) == Some("document.versioned")
        && let Some(state) = &state
    {
        state.pool.versioned(state);
    }
    for listener in listeners {
        listener(event);
    }
}

impl Engine for NativeEngine {
    /// `isLocalEngine`: this is upstream's local engine, on this host.
    fn is_local(&self) -> bool {
        true
    }

    /// `input` names the document's bytes as `{"$host": id}` in the
    /// `HostTable`; the open takes them out of it.
    ///
    /// Once `open.fatMem` has landed the host holds a session, so an open
    /// that then fails (`pages.list`) or is aborted closes it rather than
    /// leaving the bytes parked on the host.
    fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        // The host's own opens name their bytes in the `HostTable`. A plugin
        // opening a document of its own (page edit's subset insert, the
        // stamp plugin's asset libraries) sends them as `Bytes` JSON under
        // `bytes`.
        let bytes = match input
            .get("$host")
            .or_else(|| input.get("bytes").and_then(|bytes| bytes.get("$host")))
            .and_then(Value::as_u64)
        {
            Some(id) => HostTable::take(id),
            None => input.get("bytes").and_then(epdf_kernel::bytes::Bytes::from_json).map(|b| b.0),
        };
        let Some(bytes) = bytes else {
            return Promise::rejected(
                Error::new(
                    "[epdf-viewer-host] open needs {\"$host\": id} or {\"bytes\": ...} naming the bytes",
                )
                .with("code", "invalid-input"),
            );
        };
        let artifact = match input.get("layer") {
            None => None,
            Some(layer) => {
                match layer.get("$host").and_then(Value::as_u64).and_then(HostTable::take) {
                    Some(bytes) => Some(bytes),
                    None => {
                        return Promise::rejected(
                            Error::new("[epdf-viewer-host] the layer artifact has no bytes")
                                .with("code", "invalid-input"),
                        );
                    }
                }
            }
        };
        let password = options.as_ref().and_then(|o| o.get("password")).cloned();
        let option = |name: &str| {
            options
                .as_ref()
                .and_then(|o| o.get(name))
                .filter(|v| !epdf_kernel::is_undefined(v))
                .cloned()
        };
        // `LocalEngine.open`: `sync: 'client' | 'server'` keeps a sync,
        // under a session id of its own; absent or `null` keeps none, and
        // anything else is refused before the document opens. The host
        // checks `annotationNamePrefix`.
        use epdf_engine::features::sync::client::SyncOrder as EngineOrder;
        let order = match EngineOrder::from_option(option("sync").as_ref()) {
            Ok(order) => order,
            Err(error) => return Promise::rejected(engine_refusal(error)),
        };
        // `LocalEngine.open`'s `identity`: one the open names, or the
        // viewer's (P-1).
        let identity = option("identity")
            .filter(|identity| !identity.is_null())
            .or_else(|| self.inner.identity.clone());
        // `LocalEngine.open`'s `scope`: one the open names, as a plugin's
        // own source document asks for `['*']`, or the viewer's.
        let scope: Vec<String> = option("scope")
            .and_then(|scope| serde_json::from_value(scope).ok())
            .unwrap_or_else(|| self.inner.scope.clone());
        let prefix = option("annotationNamePrefix");
        // `LocalEngine.open`'s `syncStorage`: a server-ordered open by a
        // named user, its deadlines checked before any slot is acquired.
        let storage = match option("syncStorage") {
            None => None,
            Some(handle) => {
                let user_id = identity
                    .as_ref()
                    .and_then(|identity| identity.get("userId"))
                    .and_then(Value::as_str)
                    .filter(|user_id| !user_id.trim().is_empty())
                    .map(str::to_owned);
                let storage = sync_storage::storage_of(&handle);
                let (Some(storage), Some(user_id), Some(EngineOrder::Server)) =
                    (storage, user_id, order)
                else {
                    return Promise::rejected(Error::engine(
                        "InvalidArg",
                        "syncStorage requires server order and identity.userId",
                    ));
                };
                match StorageBinding::new(storage, user_id.clone()) {
                    Ok(binding) => Some((Rc::new(binding), user_id)),
                    Err(error) => return Promise::rejected(error),
                }
            }
        };
        let session = match order {
            Some(order) => {
                match epdf_engine::features::sync::client::LocalDocumentSync::open_fields(
                    &epdf_engine::ids::SystemIdSource,
                    order,
                ) {
                    Ok(fields) => Some(fields),
                    Err(error) => return Promise::rejected(engine_refusal(error)),
                }
            }
            None => None,
        };
        let order = order.map(|order| match order {
            EngineOrder::Client => SyncOrder::Client,
            EngineOrder::Server => SyncOrder::Server,
        });
        let n = self.inner.documents.get() + 1;
        self.inner.documents.set(n);
        let doc = format!("{}-{n}", self.inner.prefix);
        let opened = self.inner.send(&doc, |job| {
            let mut request = json!({
                "kind": if artifact.is_some() { "open.layerMemBase" } else { "open.fatMem" },
                "effect": "open",
                "jobId": job,
                "docId": doc,
                "password": password.unwrap_or(Value::Null),
                "scope": scope,
                "reserveObjectNumbers": OBJECT_NUMBER_POOL_SIZE,
            });
            if let Some(session) = session {
                request["sync"] = session;
            }
            if let Some((_, user_id)) = &storage {
                request["sync"]["recovery"] = json!({ "userId": user_id, "scope": scope });
            }
            if let Some(identity) = &identity {
                request["identity"] = identity.clone();
            }
            if let Some(prefix) = prefix {
                request["annotationNamePrefix"] = prefix;
            }
            let mut payloads = vec![bytes];
            if let Some(artifact) = artifact {
                request["baseKey"] = doc.clone().into();
                request["layer"] = json!({ "kind": "artifact" });
                payloads.push(artifact);
            }
            Ok(WireCall { request, payloads, decode: Decode::Result })
        });
        let (promise, resolver) = Promise::<Rc<dyn DocumentHandle>>::pending();
        let aborted = Rc::new(Cell::new(false));
        let inner = self.inner.clone();
        let (settled, stopped) = (resolver.clone(), aborted.clone());
        let binding = storage.map(|(binding, _)| binding);
        let restoring = AbortSignal::new();
        let stop_restoring = restoring.clone();
        rt::spawn(async move {
            let mut answer = match opened.await {
                Ok(answer) => answer,
                Err(error) => return settled.reject(error),
            };
            if stopped.get() {
                return inner.close(&doc);
            }
            if let Some(refusal) = missing_identity(&scope, identity.as_ref()) {
                inner.close(&doc);
                return settled.reject(refusal);
            }
            // A document that needs a password stays open, parked on the
            // host, and comes up as a locked tab: `password_prompt` says
            // so, `incorrect` when the open's password was wrong
            // (`markPasswordRejected`), and `NativeSecurity::unlock` loads
            // it.
            let security = answer.get_mut("security").map(Value::take).unwrap_or(Value::Null);
            let mut state = NativeDocumentState::with_scope(
                doc.clone(),
                inner.clone(),
                &scope,
                identity.unwrap_or(Value::Null),
                security,
            );
            state.sync = order.map(|order| Rc::new(SyncTable::new(doc.clone(), order)));
            let state = Rc::new(state);
            state.take_protection(answer.get("protection").unwrap_or(&Value::Null));
            // The open asked for numbers: a range it cannot hold is the
            // host's malformed answer, and the open fails rather than
            // handing out fewer numbers than it reserved.
            if let Some(range) = answer.get("objectNumbers")
                && !state.pool.add(Some(range))
            {
                inner.close(&doc);
                return settled.reject(malformed_range(range));
            }
            if answer["passwordRejected"] == Value::Bool(true) {
                state.password_rejected.set(true);
            }
            STATES.with(|s| s.borrow_mut().insert(doc.clone(), Rc::downgrade(&state)));
            if let Some(binding) = &binding {
                // `writers.set(docId, binding)`: its calls wait in line
                // from now on.
                BINDINGS.with(|b| b.borrow_mut().insert(doc.clone(), binding.clone()));
                gate::open_line(&doc);
                let copy = Rc::new(NativeCopy { state: Rc::downgrade(&state) });
                let recovery = SyncRecovery::new(binding.clone(), copy);
                *state.recovery.borrow_mut() = Some(recovery);
                RECOVERIES.with(|r| {
                    let mut recoveries = r.borrow_mut();
                    recoveries.retain(|_, state| state.strong_count() > 0);
                    recoveries.insert(doc.clone(), Rc::downgrade(&state));
                });
            }
            if state.locked.get() {
                let pages = json!({ "pages": [] });
                return settled.resolve(Rc::new(NativeDocument { id: doc, inner, pages, state }));
            }
            if let Some(binding) = &binding {
                RESTORES.with(|r| r.borrow_mut().insert(doc.clone(), restoring.clone()));
                let recovered = recover(&inner, &doc, binding, &answer, restoring.clone()).await;
                RESTORES.with(|r| r.borrow_mut().remove(&doc));
                match recovered {
                    Ok(has_pending) => {
                        if has_pending && let Some(table) = &state.sync {
                            table.resume_pending();
                        }
                    }
                    Err(error) => {
                        // A failed restore releases what it acquired, and
                        // the document it opened closes.
                        binding.abandon();
                        BINDINGS.with(|b| b.borrow_mut().remove(&doc));
                        gate::close_line(&doc);
                        STATES.with(|s| s.borrow_mut().remove(&doc));
                        LAYOUTS.with(|l| l.borrow_mut().remove(&doc));
                        inner.close(&doc);
                        return settled.reject(error);
                    }
                }
            }
            let listed =
                inner.send(&doc, |job| state.translate("pages.list", None, &[], job)).await;
            match listed {
                Err(error) => {
                    inner.close(&doc);
                    settled.reject(error);
                }
                Ok(_) if stopped.get() => inner.close(&doc),
                Ok(pages) => {
                    LAYOUTS.with(|l| l.borrow_mut().insert(doc.clone(), pages.clone()));
                    settled.resolve(Rc::new(NativeDocument { id: doc, inner, pages, state }))
                }
            }
        });
        promise.with_abort(move |reason| {
            aborted.set(true);
            // A committed write must still be stored; a restore not
            // claimed yet stops.
            stop_restoring.abort(Error::dom_abort());
            resolver.reject(Error::abort(reason));
        })
    }

    /// Resolves once the worker has answered every call queued before it.
    /// Later calls are refused; `Session::drop` joins the thread.
    ///
    /// With storage-backed documents (`WorkerQueue.shutdown`): no binding
    /// takes a decision any more, a restore not claimed yet stops, and a
    /// call still waiting in line is refused. Once the worker has answered,
    /// every store a write waits for runs to its end, a mutation the worker
    /// never answered stops its binding, and every slot is released. Rejects
    /// with the first failure among them. Every call shares one shutdown.
    fn destroy(&self) -> EngineCall<()> {
        if let Some(destroying) = self.inner.destroying.borrow().clone() {
            return destroying;
        }
        let own = format!("{}-", self.inner.prefix);
        let docs: Vec<String> =
            gate::documents().into_iter().filter(|doc| doc.starts_with(&own)).collect();
        let bindings: Vec<(String, Rc<StorageBinding>)> = BINDINGS.with(|b| {
            b.borrow()
                .iter()
                .filter(|(doc, _)| doc.starts_with(&own))
                .map(|(doc, binding)| (doc.clone(), binding.clone()))
                .collect()
        });
        for (_, binding) in &bindings {
            binding.begin_close();
        }
        let restores: Vec<AbortSignal> = RESTORES.with(|r| {
            r.borrow()
                .iter()
                .filter(|(doc, _)| doc.starts_with(&own))
                .map(|(_, s)| s.clone())
                .collect()
        });
        for restore in restores {
            restore.abort(Error::dom_abort());
        }
        for doc in &docs {
            for id in gate::take_parked(doc) {
                refuse(id, Error::engine("RuntimeUnavailable", "engine destroyed"));
            }
        }
        let drained = self.drain();
        let destroying = Promise::spawn(async move {
            drained.await?;
            for (_, binding) in &bindings {
                if let Some(saving) = binding.saving() {
                    let _ = saving.await;
                }
            }
            for doc in &docs {
                for id in gate::out(doc) {
                    let Some(mut call) = LinedCall::take(id) else { continue };
                    call.halt();
                    let binding = binding_of(doc).filter(|_| call.waits_for_reads);
                    refuse(
                        id,
                        binding.map_or_else(
                            || Error::engine("RuntimeUnavailable", "engine destroyed"),
                            |binding| binding.stop(),
                        ),
                    );
                    gate::finish(doc, id);
                }
            }
            let mut failure = None;
            for (doc, binding) in bindings {
                BINDINGS.with(|b| b.borrow_mut().remove(&doc));
                if let Err(error) = binding.close().await {
                    failure.get_or_insert(error);
                }
                gate::close_line(&doc);
            }
            match failure {
                Some(error) => Err(error),
                None => Ok(()),
            }
        });
        *self.inner.destroying.borrow_mut() = Some(destroying.clone());
        destroying
    }
}

impl NativeEngine {
    /// Resolves once the worker has answered every call queued before it.
    fn drain(&self) -> Promise<()> {
        let (promise, resolver) = Promise::pending();
        let id = DRAINED.with(|d| {
            let mut d = d.borrow_mut();
            d.0 += 1;
            let id = d.0;
            d.1.insert(id, resolver);
            id
        });
        let post = self.inner.post.clone();
        self.inner.worker.shutdown_after(Box::new(move || {
            post(Box::new(move || {
                if let Some(resolver) = DRAINED.with(|d| d.borrow_mut().1.remove(&id)) {
                    resolver.resolve(());
                }
            }));
        }));
        promise
    }
}

/// `WorkerQueue.recover`: restore what storage holds for the base the
/// worker answered, ahead of every call waiting for the document, then
/// claim the slot. Answers whether a submission waits.
fn recover(
    inner: &Rc<Inner>,
    doc: &str,
    binding: &Rc<StorageBinding>,
    answer: &Value,
    restoring: AbortSignal,
) -> Promise<bool> {
    let base = answer
        .get("recoveryBase")
        .and_then(|base| serde_json::from_value::<epdf_engine::sync::SyncBase>(base.clone()).ok());
    let Some(base) = base else {
        return Promise::rejected(Error::engine(
            "WireFormat",
            "sync: worker did not identify the opening base",
        ));
    };
    let (inner, doc, signal) = (inner.clone(), doc.to_owned(), restoring.clone());
    let opened = binding.open(base, restoring.clone(), move |checkpoint| {
        if signal.aborted() {
            return Promise::rejected(Error::abort(None));
        }
        let (checkpoint, payloads) = sync_storage::restore_checkpoint(checkpoint.as_ref());
        let restored = inner.send_as(&doc, Route::Ahead, |job| {
            Ok(WireCall {
                request: json!({ "kind": "sync.restore", "effect": "open", "jobId": job,
                                 "docId": doc, "checkpoint": checkpoint }),
                payloads,
                decode: Decode::Result,
            })
        });
        Promise::spawn(async move {
            let restored = restored.await?;
            restored
                .get("hasPending")
                .and_then(Value::as_bool)
                .ok_or_else(|| Error::engine("WireFormat", "sync: unexpected restore result"))
        })
    });
    Promise::spawn(async move {
        let has_pending = opened.await?;
        if restoring.aborted() {
            return Err(Error::abort(restoring.reason_value()));
        }
        Ok(has_pending)
    })
}

/// What a recovery copy needs from its document: it is open, and its
/// handle may download (`downloadBuffer(…, 'incremental', true)`).
struct NativeCopy {
    state: std::rc::Weak<NativeDocumentState>,
}

impl NativeCopy {
    /// `DocNotOpen` once the document closed, then `doc.download`.
    fn check(state: &std::rc::Weak<NativeDocumentState>) -> Result<Rc<NativeDocumentState>, Error> {
        let open =
            state.upgrade().filter(|state| STATES.with(|s| s.borrow().contains_key(&state.id)));
        let Some(state) = open else {
            let id = state.upgrade().map(|state| state.id.clone()).unwrap_or_default();
            return Err(Error::engine("DocNotOpen", format!("document not open: {id}")));
        };
        state.assert_capability(DocCapability::DocDownload)?;
        Ok(state)
    }
}

impl RecoveryCopy for NativeCopy {
    fn allowed(&self) -> bool {
        NativeCopy::check(&self.state).is_ok()
    }

    fn download(&self) -> Promise<Vec<u8>> {
        let state = match NativeCopy::check(&self.state) {
            Ok(state) => state,
            Err(error) => return Promise::rejected(error),
        };
        let weak = self.state.clone();
        let check: CopyCheck = Rc::new(move || NativeCopy::check(&weak).map(|_| ()));
        let options = [json!({ "mode": "incremental" })];
        let saved = state.inner.send_as(&state.id, Route::Copy(check), |job| {
            state.translate("download", None, &options, job)
        });
        let abort = saved.abort_handle();
        let copied = Promise::spawn(async move {
            let saved = saved.await?;
            saved
                .get("$hostBytes")
                .and_then(Value::as_u64)
                .and_then(HostTable::take)
                .ok_or_else(|| Error::engine("WireFormat", "a recovery copy without its bytes"))
        });
        // The caller stops waiting; the copy stays out until the worker
        // answers, and retries wait for it (`endCopy`).
        match abort {
            Some(abort) => copied.with_abort(move |reason| abort(reason)),
            None => copied,
        }
    }
}

/// One opened document. `pages` is the `pages.list` snapshot the open
/// loaded; `page_index` reads the live one in `LAYOUTS`, which every page
/// write's event replaces.
struct NativeDocument {
    id: String,
    inner: Rc<Inner>,
    pages: Value,
    /// What `security()` answers from, shared with every `NativeSecurity`
    /// it hands out so an unlock is seen by all of them.
    state: Rc<NativeDocumentState>,
}

/// `LocalObjectNumberPool`: the numbers the host reserved for this session
/// and not taken yet, in order, topped up in the background when fewer
/// than half are left.
#[derive(Default)]
struct ObjectNumberPool {
    numbers: RefCell<Vec<u32>>,
    refilling: Cell<bool>,
    lost: RefCell<Vec<(u64, LostListener)>>,
    next_listener: Cell<u64>,
}

/// A host range the pool refused (`ObjectNumberPool::add`): the answer is
/// malformed, as any unreadable answer is.
fn malformed_range(range: &Value) -> Error {
    Error::engine("WireFormat", format!("the host reserved a malformed range {range}"))
}

/// `objectNumbers.reserve`'s continuation: the host's range goes into the
/// pool through `add`, and one `add` refuses rejects the reserve, which
/// would otherwise resolve holding fewer numbers than it promised.
fn reserved_from(
    request: Promise<Value>,
    add: impl FnOnce(&Value) -> bool + 'static,
) -> Promise<()> {
    Promise::spawn(async move {
        let range = request.await?;
        if add(&range) { Ok(()) } else { Err(malformed_range(&range)) }
    })
}

impl ObjectNumberPool {
    /// `add(range)`: `objectNumbersIn([range])`. A range whose `first` or
    /// `count` is not a whole number, or that runs past `u32::MAX`, is
    /// refused and the pool is left as it was: the host only hands out
    /// whole ranges, so reading a malformed one as object 0 would hand a
    /// write a number it does not hold.
    fn add(&self, range: Option<&Value>) -> bool {
        let Some(range) = range else { return false };
        let whole = |key: &str| range.get(key).and_then(Value::as_u64);
        let (Some(first), Some(count)) = (whole("first"), whole("count")) else {
            return false;
        };
        let (Ok(first), Ok(count)) = (u32::try_from(first), u32::try_from(count)) else {
            return false;
        };
        if count > 0 && first.checked_add(count - 1).is_none() {
            return false;
        }
        self.numbers.borrow_mut().extend((0..count).map(|i| first + i));
        true
    }

    /// `topUp()`: fill the pool to its size in the background, once at a
    /// time. A refusal leaves it as it is.
    fn top_up(&self, state: &Rc<NativeDocumentState>) {
        let held = self.numbers.borrow().len() as u32;
        if self.refilling.get() || held >= OBJECT_NUMBER_POOL_SIZE {
            return;
        }
        self.refilling.set(true);
        let request = state.request_numbers(OBJECT_NUMBER_POOL_SIZE - held);
        let weak = Rc::downgrade(state);
        rt::spawn(async move {
            let range = request.await;
            if let Some(state) = weak.upgrade() {
                state.pool.refilling.set(false);
                if let Ok(range) = range {
                    state.pool.add(Some(&range));
                }
            }
        });
    }

    /// `document.versioned`: the host dropped what the session held, and so
    /// does the pool, telling `onLost` listeners; then it tops up.
    fn versioned(&self, state: &Rc<NativeDocumentState>) {
        let numbers = std::mem::take(&mut *self.numbers.borrow_mut());
        if !numbers.is_empty() {
            let lost = ObjectNumbersLost { numbers, reason: ObjectNumbersLostReason::Versioned };
            let listeners: Vec<_> = self.lost.borrow().iter().map(|(_, l)| l.clone()).collect();
            for listener in listeners {
                listener(&lost);
            }
        }
        self.top_up(state);
    }
}

/// One document's authority, security state and object numbers.
struct NativeDocumentState {
    id: String,
    inner: Rc<Inner>,
    /// Built from the same scope the open sent, with the permission bits the
    /// engine's probe reported, so it answers as the engine enforces.
    authority: RefCell<SessionAuthority>,
    /// The `DocumentSecurityState` the open, or the unlock, reported.
    security: RefCell<Value>,
    /// Parked on the host until a password unlocks it.
    locked: Cell<bool>,
    /// Whether the last password tried was wrong (the prompt's
    /// `incorrect`).
    password_rejected: Cell<bool>,
    pool: ObjectNumberPool,
    /// The identity it was opened with, as given (`security.identity`).
    identity: Value,
    /// `doc.sync`'s table, when the document was opened with sync.
    sync: Option<Rc<SyncTable>>,
    /// The one close every caller shares, once one asked for it.
    closing: RefCell<Option<Promise<Value>>>,
    /// `doc.sync.recovery`, when the document keeps its sync in storage.
    recovery: RefCell<Option<SyncRecovery>>,
}

impl NativeDocumentState {
    #[cfg(test)]
    fn new(id: String, inner: Rc<Inner>, security: Value) -> NativeDocumentState {
        let scope = inner.scope.clone();
        NativeDocumentState::with_scope(id, inner, &scope, Value::Null, security)
    }

    /// The state of a document opened with `scope` as `identity`.
    fn with_scope(
        id: String,
        inner: Rc<Inner>,
        scope: &[String],
        identity: Value,
        security: Value,
    ) -> NativeDocumentState {
        // A scope the engine refused fails the open before this runs; the
        // default grants nothing, should one get here anyway.
        let authority =
            SessionAuthority::new(scope, identity_claims(&identity), Default::default())
                .unwrap_or_default();
        let state = NativeDocumentState {
            id,
            inner,
            authority: RefCell::new(authority),
            security: RefCell::new(Value::Null),
            locked: Cell::new(false),
            password_rejected: Cell::new(false),
            pool: ObjectNumberPool::default(),
            identity,
            sync: None,
            closing: RefCell::new(None),
            recovery: RefCell::new(None),
        };
        state.take_probe(security);
        state
    }

    /// `guard.can(capability)`, or for a plugin's permission
    /// (`LocalDocumentSecurityService.allows`), whether the scope names it or
    /// holds `*`: nothing here knows which plugins are installed, and the
    /// plugin checks its own.
    fn allows(&self, capability: &str) -> bool {
        if self.locked.get() {
            return false;
        }
        let authority = self.authority.borrow();
        match plugin_of_permission(capability) {
            Some(_) => authority.allows_plugin_permission(capability),
            None => DocCapability::parse(capability).is_some_and(|c| authority.allows(c)),
        }
    }

    /// `LocalPageRenderService.raw`'s guards, for `page.render.image`: each
    /// kind of picture needs its own right and no other (`doc.render` on
    /// screen, `doc.render.thumbnail` for a thumbnail, the print right of
    /// its DPI), and the picture draws the annotations and form fields the
    /// caller may read, resolved into the options it sends. Options the
    /// engine can't read go as they are, for its own refusal.
    fn guard_render(&self, args: &[Value]) -> Result<Vec<Value>, Error> {
        let mut args = args.to_vec();
        let given = args.first().cloned().unwrap_or_else(|| json!({}));
        let Ok(options) = serde_json::from_value::<RenderOptions<Value>>(given.clone()) else {
            return Ok(args);
        };
        let authority = self.authority.borrow();
        let can = |c: DocCapability| authority.allows(c);
        let rights = PagePictureRights {
            render: can(DocCapability::DocRender),
            thumbnail: can(DocCapability::DocRenderThumbnail),
            print: can(DocCapability::DocPrint),
            print_high: can(DocCapability::DocPrintHigh),
        };
        check_render_usage_for(&options, Some(rights)).map_err(engine_refusal)?;
        let layers = resolve_page_layers(
            options.include_annotations,
            options.include_form_fields,
            PageLayerRights {
                annotations: can(DocCapability::DocAnnotateRead),
                form_fields: can(DocCapability::DocFormsRead),
            },
        )
        .map_err(engine_refusal)?;
        let mut resolved = match given {
            Value::Object(map) => map,
            _ => serde_json::Map::new(),
        };
        resolved.insert("includeAnnotations".into(), layers.include_annotations.into());
        resolved.insert("includeFormFields".into(), layers.include_form_fields.into());
        if args.is_empty() {
            args.push(Value::Object(resolved));
        } else {
            args[0] = Value::Object(resolved);
        }
        Ok(args)
    }

    /// The handle's side of a request: its authority, and what it may do.
    fn client(self: &Rc<Self>) -> Client {
        let state = self.clone();
        Client {
            authority: self.authority.borrow().to_wire(),
            allows: Box::new(move |capability| state.allows(capability)),
        }
    }

    fn translate(
        self: &Rc<Self>,
        path: &str,
        pon: Option<u32>,
        args: &[Value],
        job: u64,
    ) -> Result<WireCall, Error> {
        self.check_before_op_id(path)?;
        let call = translate::translate(&self.id, path, pon, args, job, &self.client())?;
        // The handle's own checks, after `opIdOf` as the TypeScript makes
        // them, and before anything is sent.
        match path {
            "page.annotations.create" => {
                let group = args.first().and_then(|draft| draft.get("groupId"));
                self.assert_may_create([group.and_then(Value::as_str).map(str::to_owned)])?;
            }
            // The annotations and the bytes beside them.
            "annotations.export" => {
                self.assert_capability(DocCapability::DocAnnotateRead)?;
                self.assert_capability(DocCapability::DocDownload)?;
            }
            "annotations.import" => self.assert_may_import(args)?,
            // Both rewrite page content and remove annotations; destroying
            // information is a granted power of its own besides.
            "pages.flatten" => {
                self.assert_capability(DocCapability::DocPagesModify)?;
                self.assert_capability(DocCapability::DocAnnotateModify)?;
            }
            "redaction.apply" => {
                self.assert_capability(DocCapability::DocPagesModify)?;
                self.assert_capability(DocCapability::DocAnnotateModify)?;
                self.assert_capability(DocCapability::DocRedact)?;
            }
            _ => {}
        }
        Ok(call)
    }

    /// What a write's `Local*Service` checks before `opIdOf` gives it an
    /// `opId`, which `translate` does. Every write refuses a closed
    /// document first. The forms and signature writes then check the
    /// handle's right (`beginWrite`, `beginFieldWrite`, the signatures'
    /// `gate`), so a refused one draws no `opId`; the other writes take
    /// their `opId` before their right. The handle checks that right after
    /// `translate` for `page.annotations.create`, `annotations.import`,
    /// `pages.flatten` and `redaction.apply`; the host checks it for `apply`
    /// and the metadata writes.
    fn check_before_op_id(&self, path: &str) -> Result<(), Error> {
        if !translate::writes(path) {
            return Ok(());
        }
        if !STATES.with(|s| s.borrow().contains_key(&self.id)) {
            return Err(Error::engine("DocNotOpen", format!("document not open: {}", self.id)));
        }
        match path {
            "forms.import" | "forms.repair" => {
                self.assert_capability(DocCapability::DocFormsModify)
            }
            "forms.setSignatureAppearance" | "signatures.complete" => {
                self.assert_some_field_write(FieldWriteAction::Sign)
            }
            "signatures.addValidationInfo" => self.assert_capability(DocCapability::DocSign),
            _ => Ok(()),
        }
    }

    /// `ScopeGuard.assertSomeFieldWrite`: the handle may write some field
    /// for `action`, else it needs the capability that covers every field.
    fn assert_some_field_write(&self, action: FieldWriteAction) -> Result<(), Error> {
        if self.authority.borrow().allows_some_field_write(action) {
            return Ok(());
        }
        self.assert_capability(match action {
            FieldWriteAction::Fill => DocCapability::DocFormsFill,
            FieldWriteAction::Sign => DocCapability::DocSign,
        })
    }

    /// `ScopeGuard.assertCapability`: a capability the signatures forbid is
    /// `ProtectedDocument`, one the scope doesn't grant `PermissionDenied`.
    fn assert_capability(&self, capability: DocCapability) -> Result<(), Error> {
        let authority = self.authority.borrow();
        if authority.allows(capability) {
            return Ok(());
        }
        match authority
            .protection()
            .filter(|p| protected_capabilities(Some(p)).contains(&capability))
        {
            Some(protection) => {
                Err(Error::engine("ProtectedDocument", describe_protection(capability, protection)))
            }
            None => Err(Error::permission_denied(capability.as_str(), Some("engine-local"))),
        }
    }

    /// `LocalPageAnnotationsService.create`'s and `assertMayCreate`'s
    /// checks, for each group an annotation is made in (`None`: the
    /// caller's own): putting it in another group than the caller's takes
    /// `assertSetGroup`, and making it takes `assertCollab('create')`
    /// against the caller in that group (`targetForSelfCreate`).
    fn assert_may_create(
        &self,
        groups: impl IntoIterator<Item = Option<String>>,
    ) -> Result<(), Error> {
        let authority = self.authority.borrow();
        let identity = authority.identity();
        for group in groups {
            if let Some(group) = &group
                && identity.group_id.as_ref() != Some(group)
                && !authority.allows_set_group(group)
            {
                return Err(Error::permission_denied(
                    format!("annotations:set-group:group={group}"),
                    Some("engine-local"),
                ));
            }
            // `assertAnnotationsUnprotected`, then the collab check.
            if let Some(protection) = authority.protection().filter(|p| {
                protected_capabilities(Some(p)).contains(&DocCapability::DocAnnotateModify)
            }) {
                return Err(Error::engine(
                    "ProtectedDocument",
                    describe_protection(DocCapability::DocAnnotateModify, protection),
                ));
            }
            let target = CollabTarget {
                user_id: identity.user_id.clone(),
                group_id: group.or_else(|| identity.group_id.clone()),
            };
            if !authority.allows_collab(CollabAction::Create, &target) {
                return Err(Error::permission_denied("annotations:create", Some("engine-local")));
            }
        }
        Ok(())
    }

    /// `LocalDocumentAnnotationsService.import`'s checks: a restoring import
    /// writes attribution that isn't the session's, so it takes
    /// `doc.annotate.modify` and `doc.annotate.import`; one that stamps the
    /// session makes each annotation as `create` would, for every group its
    /// items name (an empty bundle still takes the authority to create).
    fn assert_may_import(&self, args: &[Value]) -> Result<(), Error> {
        // `options.attribution ?? 'restore'`, then `=== 'restore'`: only an
        // absent or `null` attribution, or the string itself, restores; any
        // other value stamps.
        let attribution = args
            .get(1)
            .and_then(|options| options.get("attribution"))
            .filter(|v| !v.is_null() && !epdf_kernel::is_undefined(v));
        if attribution.is_none_or(|a| a.as_str() == Some("restore")) {
            self.assert_capability(DocCapability::DocAnnotateModify)?;
            return self.assert_capability(DocCapability::DocAnnotateImport);
        }
        // A `Set` of groups, in the order the items first name them.
        let mut groups: Vec<Option<String>> = Vec::new();
        let items = args.first().and_then(|bundle| bundle.get("items")).and_then(Value::as_array);
        for item in items.into_iter().flatten() {
            let group = item["data"].get("groupId").and_then(Value::as_str).map(str::to_owned);
            if !groups.contains(&group) {
                groups.push(group);
            }
        }
        if groups.is_empty() {
            groups.push(None);
        }
        self.assert_may_create(groups)
    }

    /// `request(count)`: `objectNumbers.reserve`, answering the range.
    fn request_numbers(&self, count: u32) -> Promise<Value> {
        let id = self.id.clone();
        self.inner.send(&self.id, move |job| Ok(translate::reserve_request(&id, job, count)))
    }

    /// `LocalDocumentHandle.download`'s guards: the scope must grant
    /// `doc.download`, and a signed document refuses a rewrite, which would
    /// void every signature.
    fn may_download(&self, options: Option<&Value>) -> Result<(), Error> {
        let authority = self.authority.borrow();
        if self.locked.get() || !authority.allows(DocCapability::DocDownload) {
            return Err(Error::permission_denied("doc.download", None));
        }
        let rewrite = options
            .and_then(|o| o.get("mode"))
            .and_then(Value::as_str)
            .is_some_and(|mode| mode == "rewrite");
        if rewrite && authority.protection().is_some() {
            return Err(Error::engine(
                "ProtectedDocument",
                "the document is signed: a rewrite save would void every signature (use an incremental save)",
            ));
        }
        Ok(())
    }

    /// Adopt the document's signature protection (`ScopeGuard.setProtection`):
    /// what it forbids, no scope grants. `null` or unreadable is none.
    fn take_protection(&self, protection: &Value) {
        let protection = serde_json::from_value::<
            epdf_engine::features::signature::types::DocumentProtection,
        >(protection.clone())
        .ok()
        .filter(|p| p.judged.is_some());
        self.authority.borrow_mut().set_protection(protection);
    }

    /// The security state the probe gives (`securityStateFromProbe`), or
    /// `None` when the host's probe doesn't read as one.
    fn security_state(&self) -> Option<epdf_engine::features::security::state::SecurityState> {
        use epdf_engine::features::security::state::{
            SecurityProbeInfo, StateOptions, security_state_from_probe,
        };
        let probe: SecurityProbeInfo =
            serde_json::from_value(self.security.borrow().clone()).ok()?;
        Some(security_state_from_probe(&probe, &StateOptions::default()))
    }

    /// Adopt a security probe: the permission bits for `pdf.permissions`,
    /// and whether the document is still waiting for a password (it needs
    /// one and has not been opened as anybody).
    fn take_probe(&self, security: Value) {
        let bits = security.get("pdfPermissionsBits").and_then(Value::as_i64);
        self.authority.borrow_mut().set_permission_flags(permission_flags_of(bits));
        let needs_password = security.get("encryptionRequiresPassword") == Some(&Value::Bool(true));
        let opened = security.get("pdfOpenedAs").is_some_and(|v| !v.is_null());
        self.locked.set(needs_password && !opened);
        *self.security.borrow_mut() = security;
    }
}

impl NativeDocument {
    /// `requireTable(expected)`: the document's sync table, refused with
    /// `DocNotOpen` once it closed, `sync-disabled` when it was opened
    /// without sync, and `wrong-sync-order` when `expected` is not its order.
    fn require_table(&self, expected: Option<SyncOrder>) -> Result<Rc<SyncTable>, Error> {
        if !STATES.with(|s| s.borrow().contains_key(&self.id)) {
            return Err(Error::engine("DocNotOpen", format!("document not open: {}", self.id)));
        }
        let table = self.state.sync.clone().ok_or_else(sync_disabled)?;
        match expected {
            Some(expected) if expected != table.order => {
                Err(wrong_sync_order(expected, table.order))
            }
            _ => Ok(table),
        }
    }

    /// `assertOutgoing`: what a change carries may leave the document.
    fn assert_outgoing(&self) -> Result<(), Error> {
        self.state.assert_capability(DocCapability::DocAnnotateRead)?;
        self.state.assert_capability(DocCapability::DocDownload)
    }

    /// `assertIncoming`: another person's edits may come in.
    fn assert_incoming(&self) -> Result<(), Error> {
        self.state.assert_capability(DocCapability::DocAnnotateModify)?;
        self.state.assert_capability(DocCapability::DocAnnotateImport)
    }

    /// `doc.sync`'s calls (`LocalDocumentSync`): `apply(change, options)`,
    /// `snapshot()`, `keyOf(ref)`, `refOf(key)`, and in server order
    /// `pending()` and `answer(answer)`. Resources cross as `{"$bytes"}`
    /// values both ways.
    fn sync_call(&self, path: &str, args: &[Value]) -> EngineCall<Value> {
        let expected = matches!(path, "sync.pending" | "sync.answer").then_some(SyncOrder::Server);
        let table = match self.require_table(expected) {
            Ok(table) => table,
            Err(error) => return Promise::rejected(error),
        };
        let arg = |i: usize| {
            args.get(i).filter(|v| !v.is_null() && !epdf_kernel::is_undefined(v)).cloned()
        };
        let doc = self.id.clone();
        let call = match path {
            "sync.snapshot" => Ok((json!({ "kind": "sync.snapshot" }), Vec::new(), Decode::Result)),
            // A submission carries what a change does.
            "sync.pending" => self.assert_outgoing().map(|()| {
                (json!({ "kind": "sync.pending" }), Vec::new(), Decode::Field("submissions"))
            }),
            "sync.answer" => {
                self.assert_incoming().and_then(|()| sync_answer_request(arg(0).as_ref()))
            }
            "sync.keyOf" => {
                let reference = arg(0).unwrap_or(Value::Null);
                let request = json!({ "kind": "sync.keyOf", "page": reference.get("page").cloned().unwrap_or(Value::Null), "ref": reference });
                Ok((request, Vec::new(), Decode::Field("key")))
            }
            "sync.refOf" => sync_ref_of_request(arg(0)),
            _ => self.sync_apply_request(table.order, arg(0), args.get(1).cloned()),
        };
        let (mut request, payloads, decode) = match call {
            Ok(call) => call,
            Err(error) => return Promise::rejected(error),
        };
        let answer = self.inner.send(&self.id, move |job| {
            let kind = request["kind"].as_str().unwrap_or_default().to_owned();
            if let Some(effect) = RequestEffect::of(&kind) {
                request["effect"] = effect.as_str().into();
            }
            request["jobId"] = job.into();
            request["docId"] = doc.into();
            // The records came from another person: what reads as a marker of
            // this process in them is data, and the engine judges them whole.
            let mut records = request.get_mut("records").map(Value::take);
            let answer = request.get_mut("answer").map(Value::take);
            translate::whole_numbers(&mut request);
            if let Some(records) = &mut records {
                translate::whole_numbers_in_data(records);
                request["records"] = records.take();
            }
            if let Some(answer) = answer {
                request["answer"] = answer;
            }
            Ok(WireCall { request, payloads, decode })
        });
        if path != "sync.snapshot" {
            return answer;
        }
        // `{base, records, resources}`, without the host's tag.
        answer.map(|mut snapshot| {
            if let Some(map) = snapshot.as_object_mut() {
                map.shift_remove("tag");
            }
            Ok(snapshot)
        })
    }

    /// `apply(change, options)`'s request: checked as `LocalDocumentSync
    /// .apply` checks it, with the author's context from this handle's
    /// authority (`ScopeGuard.syncAuthorContext`) and the change's resources
    /// as payloads.
    fn sync_apply_request(
        &self,
        order: SyncOrder,
        change: Option<Value>,
        options: Option<Value>,
    ) -> Result<(Value, Vec<Vec<u8>>, Decode), Error> {
        use epdf_engine::features::sync::client::SyncChangeInput;
        // `assertIncoming` first, as `LocalDocumentSync.apply` checks: a
        // handle that may not take another person's edits is refused before
        // its input is read.
        self.assert_incoming()?;
        let options = options.unwrap_or(Value::Null);
        // A server's rows are the record: no author is checked against them.
        if order == SyncOrder::Server && options.get("author").is_some() {
            return Err(Error::engine("InvalidArg", "sync: server rows must be authoritative"));
        }
        let change = change.unwrap_or(Value::Null);
        let input = sync_input(&change).map_err(engine_refusal)?;
        let member =
            |name: &str| options.get(name).filter(|v| !epdf_kernel::is_undefined(v)).cloned();
        let author = member("author");
        input.check(author.as_ref(), order == SyncOrder::Server).map_err(engine_refusal)?;
        let op_id = match &input {
            SyncChangeInput::Change(change) => change.op_id.clone(),
            SyncChangeInput::Snapshot(_) => {
                use epdf_engine::ids::IdSource;
                epdf_engine::ids::SystemIdSource.next_uuid_v4().map_err(engine_refusal)?
            }
        };
        let mut named = serde_json::Map::new();
        let mut payloads = Vec::new();
        for (id, bytes) in input.resources() {
            named.insert(id.clone(), json!({ "payload": payloads.len() }));
            payloads.push(bytes.clone());
        }
        let mut request = json!({
            "kind": "sync.apply",
            "opId": op_id,
            "base": serde_json::to_value(input.base()).unwrap_or(Value::Null),
            "records": input.records().iter().map(|r| r.as_value().clone()).collect::<Vec<_>>(),
            "resources": named,
        });
        if let Some(author) = author {
            let authority = self.state.authority.borrow();
            request["author"] = json!({
                "author": author,
                "permissionFlags": serde_json::to_value(authority.permission_flags()).unwrap_or(Value::Null),
                "protection": serde_json::to_value(authority.protection()).unwrap_or(Value::Null),
            });
        }
        let origin = member("origin").filter(|origin| !origin.is_null());
        Ok((request, payloads, Decode::SyncApply { op_id, origin }))
    }

    /// `close()` (`LocalDocumentHandle.close`): every caller shares one
    /// close. The worker answers the writes asked for before it first, so
    /// what they sent reaches the sync's handlers before the close resolves.
    /// A caller that stops waiting leaves it running: no write is left
    /// without its handlers, and a later call resolves when it does.
    fn close(&self) -> EngineCall<Value> {
        // Storage waiting on a commit it is making would wait on itself.
        if binding_of(&self.id).is_some_and(|binding| binding.calling_store()) {
            return Promise::rejected(Error::engine(
                "Conflict",
                "sync: storage cannot close its own document",
            ));
        }
        let shared = self.state.closing.borrow().clone();
        let closing = match shared {
            Some(closing) => closing,
            None => {
                LAYOUTS.with(|l| l.borrow_mut().remove(&self.id));
                STATES.with(|s| s.borrow_mut().remove(&self.id));
                if let Some(table) = &self.state.sync {
                    table.closing();
                }
                let sent =
                    self.inner.send(&self.id, |job| self.state.translate("close", None, &[], job));
                let table = self.state.sync.clone();
                let closing = Promise::spawn(async move {
                    let answered = sent.await;
                    if let Some(table) = table {
                        table.close();
                    }
                    answered
                });
                *self.state.closing.borrow_mut() = Some(closing.clone());
                closing
            }
        };
        let (waiter, resolver) = Promise::pending();
        let settle = resolver.clone();
        rt::spawn(async move { settle.settle(closing.await) });
        waiter.with_abort(move |reason| resolver.reject(Error::abort(reason)))
    }

    /// `pageVerbs`' `one(op, options, answer)`: a page-structure verb as a
    /// one-op `apply`, answering the item's members it names.
    fn page_verb(&self, path: &str, args: &[Value]) -> EngineCall<Value> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
        let absent = |v: &Value| v.is_null() || epdf_kernel::is_undefined(v);
        let (op, options, members): (Value, Value, &[&str]) = match path {
            "pages.reorder" => (
                json!({ "type": "pages.reorder", "pages": arg(0), "position": arg(1) }),
                arg(2),
                &["pages", "layout", "meta"],
            ),
            "pages.rotate" => (
                json!({ "type": "pages.rotate", "pages": arg(0), "rotation": arg(1) }),
                arg(2),
                &["layout", "meta"],
            ),
            "pages.delete" => {
                (json!({ "type": "pages.delete", "pages": arg(0) }), arg(1), &["layout", "meta"])
            }
            "pages.insert" | "pages.insertBlank" | "pages.copy" => {
                let mut op = match path {
                    "pages.insert" => json!({ "type": "pages.insert", "source": arg(0) }),
                    "pages.copy" => json!({ "type": "pages.copy", "pages": arg(0) }),
                    _ => json!({ "type": "pages.insertBlank", "spec": arg(0) }),
                };
                if !absent(&arg(1)) {
                    op["position"] = arg(1);
                }
                let options = arg(2);
                // Each takes the numbers its pages are born at (`pageVerbs`).
                if let Some(numbers) = options.get("objectNumbers").filter(|v| !absent(v)) {
                    op["objectNumbers"] = numbers.clone();
                }
                (op, options, &["insertedPages", "layout", "meta"])
            }
            _ => unreachable!("only page verbs reach here"),
        };
        let mut write = json!({});
        if let Some(op_id) = options.get("opId").filter(|v| !absent(v)) {
            write["opId"] = op_id.clone();
        }
        let ty = op["type"].as_str().unwrap_or_default().to_string();
        let applied = self.call("apply", None, vec![json!({ "ops": [op] }), write]);
        let abort = applied.abort_handle();
        let answered = Promise::spawn(async move {
            let result = applied.await?;
            let item = result.get("items").and_then(|items| items.get(0)).cloned();
            // A fresh op is never skipped: only an undo leaves one alone.
            let Some(item) = item.filter(|item| item["type"].as_str() == Some(ty.as_str())) else {
                return Err(Error::engine("Unknown", format!("{ty} wrote nothing")));
            };
            let mut answer = serde_json::Map::new();
            for member in members {
                answer.insert((*member).into(), item.get(*member).cloned().unwrap_or(Value::Null));
            }
            Ok(Value::Object(answer))
        });
        match abort {
            Some(abort) => answered.with_abort(move |reason| abort(reason)),
            None => answered,
        }
    }
}

impl DocumentHandle for NativeDocument {
    /// `isLocalDocument`: changes stay in this tab until downloaded.
    fn is_local(&self) -> bool {
        true
    }

    fn held_object_numbers(&self) -> usize {
        self.state.pool.numbers.borrow().len()
    }

    /// `objectNumbers.take()`: one held number, removed from the pool, and
    /// a top-up when fewer than half are left.
    fn take_object_number(&self) -> Result<Option<u32>, Error> {
        let number = {
            let mut numbers = self.state.pool.numbers.borrow_mut();
            (!numbers.is_empty()).then(|| numbers.remove(0))
        };
        if self.state.pool.numbers.borrow().len() < REFILL_BELOW {
            self.state.pool.top_up(&self.state);
        }
        Ok(number)
    }

    /// `objectNumbers.reserve(count)`: one request, only when the pool is
    /// short.
    fn reserve_object_numbers(&self, count: u32) -> EngineCall<()> {
        if count < 1 {
            return Promise::rejected(
                Error::engine("InvalidArg", format!("cannot reserve {count} object numbers"))
                    .with("details", json!({ "field": "count" })),
            );
        }
        let held = self.state.pool.numbers.borrow().len() as u32;
        if held >= count {
            return Promise::resolved(());
        }
        let request = self.state.request_numbers(count - held);
        let abort = request.abort_handle();
        let state = self.state.clone();
        let reserved = reserved_from(request, move |range| state.pool.add(Some(range)));
        match abort {
            Some(abort) => reserved.with_abort(move |reason| abort(reason)),
            None => reserved,
        }
    }

    fn on_lost_object_numbers(&self, listener: Rc<dyn Fn(&ObjectNumbersLost)>) -> Unsubscribe {
        let pool = &self.state.pool;
        let id = pool.next_listener.get() + 1;
        pool.next_listener.set(id);
        pool.lost.borrow_mut().push((id, listener));
        let state = Rc::downgrade(&self.state);
        Unsubscribe::new(move || {
            if let Some(state) = state.upgrade() {
                state.pool.lost.borrow_mut().retain(|(each, _)| *each != id);
            }
        })
    }

    fn id(&self) -> String {
        self.id.clone()
    }

    fn capabilities(&self) -> Value {
        json!({})
    }

    fn security(&self) -> Rc<dyn DocumentSecurity> {
        Rc::new(NativeSecurity { state: self.state.clone() })
    }

    fn has(&self, member: &str) -> bool {
        translate::maps(member)
    }

    fn call(&self, path: &str, pon: Option<u32>, args: Vec<Value>) -> EngineCall<Value> {
        match path {
            "close" => return self.close(),
            // `render: { getPolicy: () => resolveValue(renderPolicy) }`, the
            // local engine's default `CONTINUOUS_RENDER_POLICY`.
            "render.getPolicy" => return Promise::resolved(json!({ "kind": "continuous" })),
            "sync.apply" | "sync.snapshot" | "sync.keyOf" | "sync.refOf" | "sync.pending"
            | "sync.answer" => {
                return self.sync_call(path, &args);
            }
            "pages.reorder" | "pages.rotate" | "pages.delete" | "pages.insert"
            | "pages.insertBlank" | "pages.copy" => return self.page_verb(path, &args),
            "download" => {
                if let Err(error) = self.state.may_download(args.first()) {
                    return Promise::rejected(error);
                }
            }
            "page.render.image" => {
                let args = match self.state.guard_render(&args) {
                    Ok(args) => args,
                    Err(error) => return Promise::rejected(error),
                };
                if self.inner.encoded_renders {
                    return self.inner.send(&self.id, |job| {
                        translate::translate_encoded_render(&self.id, pon, &args, job)
                    });
                }
                return self
                    .inner
                    .send(&self.id, |job| self.state.translate(path, pon, &args, job));
            }
            _ => {}
        }
        self.inner.send(&self.id, |job| self.state.translate(path, pon, &args, job))
    }

    /// `doc.with(facts)`: the local engine ranks queued work by them; this
    /// host's worker runs calls in order, so they change nothing here.
    fn call_with(
        &self,
        _facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Value> {
        self.call(path, pon, args)
    }

    fn page_index(&self, pon: u32) -> Result<u32, Error> {
        let page = PageRef::new(pon);
        let layout = LAYOUTS.with(|l| l.borrow().get(&self.id).cloned());
        layout
            .as_ref()
            .unwrap_or(&self.pages)
            .get("pages")
            .and_then(Value::as_array)
            .and_then(|pages| pages.iter().find(|p| page.names(p)))
            .and_then(|p| p.get("index").and_then(Value::as_u64))
            .and_then(|i| u32::try_from(i).ok())
            .ok_or_else(|| Error::engine("NotFound", format!("no page {pon}")))
    }

    fn subscribe(&self, listener: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        let doc = self.id.clone();
        let id = LISTENERS.with(|l| {
            let mut l = l.borrow_mut();
            l.0 += 1;
            let id = l.0;
            l.1.entry(doc.clone()).or_default().push((id, listener));
            id
        });
        Unsubscribe::new(move || {
            LISTENERS.with(|l| {
                let mut l = l.borrow_mut();
                if let Some(list) = l.1.get_mut(&doc) {
                    list.retain(|(each, _)| *each != id);
                    if list.is_empty() {
                        l.1.remove(&doc);
                    }
                }
            });
        })
    }

    /// `doc.sync.onChange(handler)` (`LocalDocumentSync.onChange`): client
    /// order only, and refused without `doc.annotate.read` and
    /// `doc.download`, since a change can carry files and drawings. The same
    /// `Rc` added twice gets each write once, and listens until both stop.
    fn on_sync_change(&self, listener: Rc<dyn Fn(&Value)>) -> Result<Unsubscribe, Error> {
        let table = self.require_table(Some(SyncOrder::Client))?;
        self.assert_outgoing()?;
        Ok(table.on_change(listener))
    }

    /// `doc.sync.onPending(handler)` (`LocalDocumentSync.onPending`): server
    /// order only, with the rights `pending()` needs.
    fn on_sync_pending(&self, listener: Rc<dyn Fn()>) -> Result<Unsubscribe, Error> {
        let table = self.require_table(Some(SyncOrder::Server))?;
        self.assert_outgoing()?;
        Ok(table.on_pending(listener))
    }

    /// `doc.sync.order`.
    fn sync_order(&self) -> Option<SyncOrder> {
        self.state.sync.as_ref().map(|table| table.order)
    }

    /// `doc.sync.recovery`: `{state, canRetry, canDownloadCopy}` of a
    /// storage-backed document, `null` for any other.
    fn sync_recovery(&self) -> Value {
        match self.state.recovery.borrow().clone() {
            Some(recovery) => json!({
                "state": recovery.state().as_str(),
                "canRetry": recovery.can_retry(),
                "canDownloadCopy": recovery.can_download_copy(),
            }),
            None => Value::Null,
        }
    }

    /// `setWorkingSet(view, pages)`: what `view` shows of the document, a
    /// scheduling hint the host never answers. It goes on the engine worker
    /// like any other request, so the host takes it in submission order
    /// (the worker is FIFO): after every request submitted before it and
    /// before every one submitted after.
    fn set_working_set(&self, view: &str, pages: Value) {
        if !STATES.with(|s| s.borrow().contains_key(&self.id)) {
            return; // closed
        }
        let request = translate::working_set_request(&self.id, next_job(), view, pages);
        self.inner.worker.submit(
            request.to_string(),
            Vec::new(),
            CancelToken::never(),
            true,
            Box::new(|_| {}),
        );
    }
}

/// What the kernel asks before an action, answered from the same scope and
/// permission bits the engine enforces with (`LocalDocumentSecurityService`).
/// A locked document allows nothing until it unlocks.
struct NativeSecurity {
    state: Rc<NativeDocumentState>,
}

impl NativeSecurity {
    fn open(&self) -> bool {
        !self.state.locked.get()
    }
}

/// A record's owner as the annotation plugin passes it: `{userId, groupId}`.
fn collab_target(target: &Value) -> CollabTarget {
    let text = |key: &str| target.get(key).and_then(Value::as_str).map(str::to_owned);
    CollabTarget { user_id: text("userId"), group_id: text("groupId") }
}

impl DocumentSecurity for NativeSecurity {
    fn allows(&self, capability: &str) -> bool {
        self.state.allows(capability)
    }

    /// `allowsField(action, target)` (`LocalDocumentSecurityService`):
    /// `canSetFieldGroup` for `set-group`; else no, when the target names a
    /// field (`name`) a signed signature's lock refuses the action on
    /// (`fieldLockRefusing`: a signing under any policy, a fill under
    /// `protect`); else `canFieldWrite` on its `assignment`, or its `groupId`
    /// alone (#1166, #1168, #1180).
    fn allows_field(&self, action: &str, target: &Value) -> bool {
        use epdf_engine::features::forms::assignment::FieldAssignment;
        let group = target.get("groupId").and_then(Value::as_str);
        let authority = self.state.authority.borrow();
        if !self.open() {
            return false;
        }
        let write = match action {
            "set-group" => return authority.allows_field_group(group.unwrap_or("")),
            "fill" => FieldWriteAction::Fill,
            "sign" => FieldWriteAction::Sign,
            _ => return false,
        };
        if let Some(name) = target.get("name").and_then(Value::as_str)
            && authority.field_lock_refusing(write, name).is_some()
        {
            return false;
        }
        let field = target
            .get("assignment")
            .and_then(|assignment| serde_json::from_value(assignment.clone()).ok())
            .unwrap_or_else(|| FieldAssignment::of_group(group));
        authority.allows_field_write_for(write, &field)
    }

    /// `fieldRights()` (`LocalDocumentSecurityService`): the guard's field
    /// rights; none on a closed document.
    fn field_rights(&self) -> Value {
        use epdf_engine::auth::scope::FieldGroupRight;
        let right = |right: &FieldGroupRight| match right {
            FieldGroupRight::All => serde_json::json!({ "all": true }),
            FieldGroupRight::Groups(groups) => {
                serde_json::json!({ "all": false, "groups": groups })
            }
        };
        if !self.open() {
            let none = serde_json::json!({ "all": false, "groups": [] });
            return serde_json::json!({ "fill": none, "sign": none, "setGroup": none });
        }
        let rights = self.state.authority.borrow().field_rights();
        serde_json::json!({
            "fill": right(&rights.fill),
            "sign": right(&rights.sign),
            "setGroup": right(&rights.set_group),
        })
    }

    /// `ScopeGuard.targetForSelfCreate`: the caller's own identity.
    fn allows_annotation_create(&self) -> bool {
        let authority = self.state.authority.borrow();
        let identity = authority.identity();
        let target =
            CollabTarget { user_id: identity.user_id.clone(), group_id: identity.group_id.clone() };
        self.open() && authority.allows_collab(CollabAction::Create, &target)
    }

    fn allows_annotation_mutation(&self, action: &str, target: &Value) -> bool {
        let Some(action) = CollabAction::parse(action) else { return false };
        self.open() && self.state.authority.borrow().allows_collab(action, &collab_target(target))
    }

    fn allows_annotation_group_assignment(&self, group_id: &str) -> bool {
        self.open() && self.state.authority.borrow().allows_set_group(group_id)
    }

    /// Sorted, as `ScopeGuard.effectiveScope` answers.
    fn effective_scope(&self) -> Vec<String> {
        let mut scope: Vec<String> = self
            .state
            .authority
            .borrow()
            .expanded()
            .iter()
            .map(|c| c.as_str().to_owned())
            .collect();
        scope.sort();
        scope
    }

    /// The identity the document was opened with, as given, or `null` when
    /// it has none or an empty one.
    fn identity(&self) -> Value {
        match &self.state.identity {
            Value::Object(identity) if !identity.is_empty() => self.state.identity.clone(),
            _ => Value::Null,
        }
    }

    /// `securityStateFromProbe(probe)`, as `LocalDocumentSecurityService`
    /// keeps it: the host answers the probe at open and at unlock. A probe
    /// that doesn't read is handed on as the host gave it.
    fn current(&self) -> Value {
        match self.state.security_state() {
            Some(state) => serde_json::to_value(state).unwrap_or(Value::Null),
            None => self.state.security.borrow().clone(),
        }
    }

    /// `passwordPromptFromState(this.state, this.passwordRejected)`: `hint`
    /// is `null` while the permissions are unknown (a document parked on
    /// its password), and a document opened as its user that has an owner
    /// to upgrade to is `optional`. A probe that doesn't read prompts as a
    /// parked document does, or not at all.
    fn password_prompt(&self) -> Value {
        use epdf_engine::features::security::state::password_prompt_from_state;
        let incorrect = self.state.password_rejected.get();
        match self.state.security_state() {
            Some(state) => serde_json::to_value(password_prompt_from_state(&state, incorrect))
                .unwrap_or(Value::Null),
            None if self.state.locked.get() => {
                json!({ "state": "required", "hint": null, "incorrect": incorrect })
            }
            None => json!({ "state": "none" }),
        }
    }

    /// `document.checkPasswordPermissions`, which on a parked session loads
    /// it with the password, then the page list the open skipped. A wrong
    /// password rejects (`DocPasswordIncorrect`), the tab stays locked and
    /// the prompt says the password was wrong.
    fn unlock(&self, input: Value) -> EngineCall<Value> {
        let state = self.state.clone();
        let password = input.get("password").cloned().unwrap_or(Value::Null);
        let mode = input.get("mode").cloned().unwrap_or_else(|| json!("any"));
        let id = state.id.clone();
        // A storage-backed document's line waits for the check, and for
        // the restore its answer starts, before anything else is sent.
        let check = Rc::new(Cell::new(0));
        let job_of_check = check.clone();
        let checked = state.inner.send_as(&id, Route::Held, |job| {
            job_of_check.set(job);
            Ok(WireCall {
                request: json!({ "kind": "document.checkPasswordPermissions", "effect": "open",
                                 "jobId": job, "docId": id, "password": password, "mode": mode }),
                payloads: Vec::new(),
                decode: Decode::Result,
            })
        });
        let (promise, resolver) = Promise::pending();
        rt::spawn(async move {
            // `{ security, protection, recoveryBase? }`, as `WorkerHost`
            // answers it.
            let (security, protection, answer) = match checked.await {
                Ok(mut answer) => (answer["security"].take(), answer["protection"].take(), answer),
                Err(error) => {
                    release_held(check.get());
                    if error.code() == Some("DocPasswordIncorrect") {
                        state.password_rejected.set(true);
                    }
                    return resolver.reject(error);
                }
            };
            state.password_rejected.set(false);
            // `WorkerQueue.recover` at unlock: the first unlock of a parked
            // storage-backed open restores before the first read. A failed
            // restore leaves the document refusing every call until it
            // closes.
            let opening =
                binding_of(&state.id).filter(|binding| binding.state() == RecoveryState::Opening);
            if let Some(binding) = opening {
                let restoring = AbortSignal::new();
                RESTORES.with(|r| r.borrow_mut().insert(state.id.clone(), restoring.clone()));
                let recovered =
                    recover(&state.inner, &state.id, &binding, &answer, restoring).await;
                RESTORES.with(|r| r.borrow_mut().remove(&state.id));
                match recovered {
                    Ok(has_pending) => {
                        if has_pending && let Some(table) = &state.sync {
                            table.resume_pending();
                        }
                    }
                    Err(error) => {
                        binding.abandon();
                        release_held(check.get());
                        return resolver.reject(error);
                    }
                }
            }
            release_held(check.get());
            let pages = state
                .inner
                .send(&state.id, |job| state.translate("pages.list", None, &[], job))
                .await;
            match pages {
                Ok(pages) => {
                    LAYOUTS.with(|l| l.borrow_mut().insert(state.id.clone(), pages));
                    state.take_probe(security.clone());
                    state.take_protection(&protection);
                    resolver.resolve(json!({ "security": security }));
                }
                Err(error) => resolver.reject(error),
            }
        });
        promise
    }
}

/// Unlock check `id` lets go of its document's line: what waited behind it
/// may go. Keyed by the check's own job, so one unlock refused while
/// another waits never lets go of the other's.
fn release_held(id: u64) {
    if let Some(doc) = HELD.with(|h| h.borrow_mut().remove(&id)) {
        finish_lined(&doc, id);
    }
}

/// An engine refusal made on this side, as the kernel sees one from the
/// engine: a `PermissionDenied` keeps its shape, anything else is an
/// `EngineError` with its code and details.
pub(crate) fn engine_refusal(error: EngineError) -> Error {
    let details = error.details.clone().unwrap_or(Value::Null);
    if error.code == epdf_engine::error::EngineErrorCode::Forbidden
        && let Some(required) = details.get("required").and_then(Value::as_str)
    {
        return Error::permission_denied(required, details.get("context").and_then(Value::as_str));
    }
    let refused = Error::engine(error.code.as_str(), error.message);
    if details.is_null() { refused } else { refused.with("details", details) }
}

/// `assertIdentityForCollabScopes`: a scope for the user's own annotations
/// (`annotations:*:self`) matches nothing without `identity.userId`, so the
/// open that asks for it is refused (`MissingIdentity`), naming the first.
fn missing_identity(scope: &[String], identity: Option<&Value>) -> Option<Error> {
    let claims = identity.map(identity_claims).unwrap_or_default();
    if claims.user_id.is_some_and(|user_id| !user_id.is_empty()) {
        return None;
    }
    let own = scope.iter().find(|entry| {
        matches!(parse_scope(entry), Ok(ParsedScope::Collab { filter: CollabFilter::SelfOnly, .. }))
    })?;
    let message = format!("scope \"{own}\" requires an identity (userId and/or groups)");
    Some(Error::engine("InvalidArg", message).with("details", json!({ "scope": own })))
}

/// The identity claims of an `Identity` as JSON (`OpenInput.identity`):
/// `userId`, `groupId`, `groups` and `displayName`, each one that reads.
fn identity_claims(identity: &Value) -> IdentityClaims {
    let text = |key: &str| identity.get(key).and_then(Value::as_str).map(str::to_owned);
    IdentityClaims {
        user_id: text("userId"),
        group_id: text("groupId"),
        groups: identity
            .get("groups")
            .and_then(Value::as_array)
            .map(|groups| groups.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default(),
        display_name: text("displayName"),
    }
}

/// `answer(answer)`'s request (`LocalDocumentSync.answer`): the answer
/// checked as `assertSyncAnswer` checks it, with a fresh `opId`, its
/// resources as payloads.
fn sync_answer_request(answer: Option<&Value>) -> Result<(Value, Vec<Vec<u8>>, Decode), Error> {
    use epdf_engine::ids::IdSource;
    let mut answer = answer.cloned().unwrap_or(Value::Null);
    let given = answer.as_object_mut().and_then(|map| map.remove("resources"));
    let mut resources = epdf_engine::sync::types::SyncResources::default();
    for (id, bytes) in given.as_ref().and_then(Value::as_object).into_iter().flatten() {
        let bytes = epdf_kernel::bytes::Bytes::from_json(bytes).ok_or_else(|| {
            Error::engine("InvalidArg", format!("sync: resource {id} is not bytes"))
        })?;
        resources.insert(id.clone(), bytes.0);
    }
    translate::whole_numbers_in_data(&mut answer);
    epdf_engine::sync::codec::sync_answer_of(
        &answer,
        resources.clone(),
        &epdf_engine::features::transfer::limits::DEFAULT_BUNDLE_LIMITS,
        None,
    )
    .map_err(engine_refusal)?;
    let mut named = serde_json::Map::new();
    let mut payloads = Vec::new();
    for (id, bytes) in resources {
        named.insert(id, json!({ "payload": payloads.len() }));
        payloads.push(bytes);
    }
    if let Some(map) = answer.as_object_mut() {
        map.insert("resources".into(), Value::Object(named));
    }
    let op_id = epdf_engine::ids::SystemIdSource.next_uuid_v4().map_err(engine_refusal)?;
    let request = json!({ "kind": "sync.answer", "opId": op_id, "answer": answer });
    Ok((request, payloads, Decode::SyncAnswer))
}

/// `refOf(key)`'s request: on the key's page.
fn sync_ref_of_request(key: Option<Value>) -> Result<(Value, Vec<Vec<u8>>, Decode), Error> {
    let key = key.unwrap_or(Value::Null);
    let parsed = epdf_engine::sync::types::SyncKey::from_value(&key)
        .ok_or_else(|| Error::engine("InvalidArg", format!("not a sync key: {key}")))?;
    let page = epdf_engine::sync::key::page_of_sync_key(&parsed);
    let request = json!({ "kind": "sync.refOf", "page": page, "key": key });
    Ok((request, Vec::new(), Decode::Field("ref")))
}

/// What `apply` takes, from the kernel's JSON: a `SyncChange` (it has a
/// `format`) or a `SyncSnapshot`, its resources as `{"$bytes"}` values.
fn sync_input(
    value: &Value,
) -> Result<epdf_engine::features::sync::client::SyncChangeInput, EngineError> {
    use epdf_engine::error::EngineErrorCode;
    use epdf_engine::features::sync::client::SyncChangeInput;
    use epdf_engine::sync::types::{SyncBase, SyncChange, SyncRecord, SyncSnapshot};
    let invalid = |message: String| EngineError::with_message(EngineErrorCode::InvalidArg, message);
    let base: SyncBase = serde_json::from_value(value.get("base").cloned().unwrap_or(Value::Null))
        .map_err(|e| invalid(format!("sync: the change's base is not one: {e}")))?;
    let records = value
        .get("records")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("sync: the change has no records".into()))?
        .iter()
        .cloned()
        .map(SyncRecord::from_value)
        .collect::<Vec<_>>();
    let mut resources = epdf_engine::sync::types::SyncResources::default();
    for (id, bytes) in value.get("resources").and_then(Value::as_object).into_iter().flatten() {
        let bytes = epdf_kernel::bytes::Bytes::from_json(bytes)
            .ok_or_else(|| invalid(format!("sync: resource {id} is not bytes")))?;
        resources.insert(id.clone(), bytes.0);
    }
    Ok(match value.get("format") {
        Some(_) => SyncChangeInput::Change(SyncChange::new(
            base,
            value.get("opId").and_then(Value::as_str).unwrap_or_default().to_owned(),
            records,
            resources,
        )),
        None => SyncChangeInput::Snapshot(SyncSnapshot { base, records, resources }),
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    use epdf_engine::cancel::CancelToken;
    use epdf_ffi::KernelThread;
    use epdf_kernel::engine::{DocumentHandle, Engine, ObjectNumbersLost, ObjectNumbersLostReason};
    use futures::channel::oneshot;
    use serde_json::{Value, json};

    use epdf_kernel::engine::SyncOrder;

    use super::{NativeEngine, ObjectNumberPool, SyncTable, publish, reserved_from};
    use crate::engine_worker::EngineWorker;
    use crate::host_table::HostTable;
    use crate::translate;

    /// A local write's facts as the worker answers them (`SyncWriteFacts`).
    fn facts(op_id: &str) -> Value {
        json!({
            "opId": op_id,
            "base": { "sha256": "file", "sizeBytes": 1 },
            "records": [{ "key": { "name": op_id } }],
            "resources": {},
            "settled": [],
        })
    }

    /// A handler that keeps the `opId` of each change it gets.
    fn op_ids(got: &Rc<RefCell<Vec<String>>>) -> Rc<dyn Fn(&Value)> {
        let got = got.clone();
        Rc::new(move |change: &Value| {
            got.borrow_mut().push(change["opId"].as_str().unwrap_or_default().to_owned())
        })
    }

    // ts: packages/engine/main/test/sync-listener-timing.test.ts:537
    #[test]
    fn a_write_answered_with_its_events_still_to_come_is_handed_over_when_the_close_is_answered() {
        let table = Rc::new(SyncTable::new("table".into(), SyncOrder::Client));
        let got = Rc::new(RefCell::new(Vec::new()));
        let _listening = table.on_change(op_ids(&got));
        table.notice(facts("write"), &table.ask());
        assert!(got.borrow().is_empty());
        table.close();
        assert_eq!(*got.borrow(), ["write"]);
    }

    // ts: packages/engine/main/test/sync-listener-timing.test.ts:549
    #[test]
    fn it_goes_to_the_handlers_that_listened_as_it_was_asked_for_and_once() {
        let table = Rc::new(SyncTable::new("table".into(), SyncOrder::Client));
        let (first, later) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Vec::new())));
        let stop = table.on_change(op_ids(&first));
        let ask = table.ask();
        stop.call();
        let _listening = table.on_change(op_ids(&later));
        table.notice(facts("write"), &ask);
        table.close();
        assert_eq!(*first.borrow(), ["write"]);
        assert!(later.borrow().is_empty());
    }

    #[test]
    fn a_malformed_range_leaves_the_pool_as_it_was() {
        let pool = ObjectNumberPool::default();
        assert!(pool.add(Some(&json!({ "first": 5, "count": 3 }))));
        for malformed in [
            json!({ "first": 1.5, "count": 2 }),
            json!({ "first": -1, "count": 2 }),
            json!({ "first": 9 }),
            json!({ "count": 2 }),
            json!({ "first": "9", "count": 2 }),
            json!({ "first": u64::from(u32::MAX) + 1, "count": 1 }),
            json!({ "first": u32::MAX, "count": 2 }),
        ] {
            assert!(!pool.add(Some(&malformed)), "{malformed}");
        }
        assert!(!pool.add(None));
        assert_eq!(*pool.numbers.borrow(), vec![5, 6, 7]);
        // The last number a `u32` holds is still a number.
        assert!(pool.add(Some(&json!({ "first": u32::MAX, "count": 1 }))));
        assert_eq!(*pool.numbers.borrow(), vec![5, 6, 7, u32::MAX]);
    }

    #[test]
    fn a_malformed_reserved_range_rejects_the_reserve_and_leaves_the_pool() {
        epdf_kernel::rt::reset();
        let pool = Rc::new(ObjectNumberPool::default());
        let into = pool.clone();
        let reserved = reserved_from(
            epdf_kernel::Promise::resolved(json!({ "first": 1.5, "count": 10 })),
            move |range| into.add(Some(range)),
        );
        epdf_kernel::rt::run_until_stalled();
        let error = reserved.peek().expect("settled").unwrap_err();
        assert_eq!(error.code(), Some("WireFormat"), "{error:?}");
        assert!(pool.numbers.borrow().is_empty());
        // A whole range fills it and resolves.
        let into = pool.clone();
        let reserved = reserved_from(
            epdf_kernel::Promise::resolved(json!({ "first": 70, "count": 2 })),
            move |range| into.add(Some(range)),
        );
        epdf_kernel::rt::run_until_stalled();
        assert!(reserved.peek().expect("settled").is_ok());
        assert_eq!(*pool.numbers.borrow(), vec![70, 71]);
    }

    /// `password_prompt` on a probe that does not read as a
    /// `DocumentSecurityProbeInfo`: one that parks the document (a password
    /// needed, opened as nobody) prompts as a parked document does, `hint`
    /// null; any other prompts for nothing.
    #[test]
    fn a_probe_that_does_not_read_prompts_by_whether_it_parks_the_document() {
        use epdf_kernel::engine::DocumentSecurity;
        let worker = EngineWorker::spawn();
        let thread = KernelThread::spawn(|post| Ok(NativeEngine::new(worker, post, None))).unwrap();
        let prompts = futures::executor::block_on(thread.call(|engine: &mut NativeEngine| {
            [
                json!({ "encryptionRequiresPassword": true, "pdfOpenedAs": null }),
                json!({ "encryptionRequiresPassword": false }),
            ]
            .map(|probe| {
                let state = Rc::new(super::NativeDocumentState::new(
                    "unread-probe".into(),
                    engine.inner.clone(),
                    probe,
                ));
                assert!(state.security_state().is_none(), "the probe does not read");
                super::NativeSecurity { state }.password_prompt()
            })
        }))
        .unwrap();
        assert_eq!(prompts[0], json!({ "state": "required", "hint": null, "incorrect": false }));
        assert_eq!(prompts[1], json!({ "state": "none" }));
    }

    /// `runAnyoneFieldsConformance.ts`'s "every token that may fill in some
    /// field fills one in": `allowsField('fill', field)` reads the field's
    /// `assignment` (b45d916cb, #1166), so any fill right fills in a field
    /// anyone fills in and a group's token fills in its own group's fields
    /// alone, as the engine's write does.
    #[test]
    fn a_group_token_fills_in_a_field_anyone_fills_in() {
        use epdf_kernel::engine::DocumentSecurity;
        let base = ["doc.open", "doc.render", "doc.download"];
        let tokens: [(&str, Vec<&str>, [bool; 4]); 8] = [
            (
                "sender",
                [&base[..], &["doc.forms.modify", "doc.sign", "fields:set-group:all"]].concat(),
                [true; 4],
            ),
            (
                "dana",
                [&base[..], &["fields:fill:group=dana", "fields:sign:group=dana"]].concat(),
                [true, true, false, false],
            ),
            (
                "ada",
                [&base[..], &["fields:fill:group=ada", "fields:sign:group=ada"]].concat(),
                [true, false, true, false],
            ),
            ("filler", vec!["doc.open", "doc.render", "doc.forms.fill", "doc.sign"], [true; 4]),
            ("fillAll", vec!["doc.open", "doc.render", "fields:fill:all"], [true; 4]),
            ("reader", vec!["doc.open", "doc.render", "doc.forms.read"], [false; 4]),
            (
                "designer",
                vec!["doc.open", "doc.render", "doc.forms.modify", "fields:set-group:group=dana"],
                [true; 4],
            ),
            ("everything", vec!["*"], [true; 4]),
        ];
        // `reference` (anyone), `dana_name`, `ada_name`, `sender_note`
        // (unassigned).
        let targets = [
            json!({ "groupId": null, "assignment": { "kind": "anyone" } }),
            json!({ "groupId": "dana", "assignment": { "kind": "group", "groupId": "dana" } }),
            json!({ "groupId": "ada", "assignment": { "kind": "group", "groupId": "ada" } }),
            json!({ "groupId": null, "assignment": { "kind": "unassigned" } }),
        ];
        for (token, scope, fills) in tokens {
            let scope: Vec<String> = scope.into_iter().map(str::to_owned).collect();
            let worker = EngineWorker::spawn();
            let thread =
                KernelThread::spawn(move |post| Ok(NativeEngine::new(worker, post, Some(scope))))
                    .unwrap();
            let targets = targets.clone();
            let answers =
                futures::executor::block_on(thread.call(move |engine: &mut NativeEngine| {
                    let state = Rc::new(super::NativeDocumentState::new(
                        "anyone-fields".into(),
                        engine.inner.clone(),
                        json!({ "encryptionRequiresPassword": false }),
                    ));
                    let security = super::NativeSecurity { state };
                    targets.map(|target| security.allows_field("fill", &target))
                }))
                .unwrap();
            assert_eq!(answers, fills, "{token}");
        }
    }

    /// `runFieldLocksConformance.ts`'s "the fill and sign checks answer as
    /// the write does" (#1168, #1180): `allowsField` says no to a fill of a
    /// field a signed signature's lock covers, and to a signing of one,
    /// named by the field's `name`; a target that names no field reaches no
    /// lock.
    #[test]
    fn the_fill_and_sign_checks_answer_as_the_write_does() {
        use epdf_kernel::engine::DocumentSecurity;
        let worker = EngineWorker::spawn();
        // Every permission, as the conformance suite's `withDoc` opens.
        let scope = Some(vec!["*".to_string()]);
        let thread =
            KernelThread::spawn(move |post| Ok(NativeEngine::new(worker, post, scope))).unwrap();
        let answers = futures::executor::block_on(thread.call(move |engine: &mut NativeEngine| {
            let state = Rc::new(super::NativeDocumentState::new(
                "field-locks".into(),
                engine.inner.clone(),
                json!({ "encryptionRequiresPassword": false }),
            ));
            // `FIELD_LOCKS_PDF`'s seal: its FieldMDP locks `text` and `open_sig`.
            state.take_protection(&json!({
                "enforced": null, "judged": "annotate", "certification": null,
                "fieldLocks": [{ "signatureIndex": 0, "source": "fieldmdp",
                    "spec": { "action": "include", "fields": ["text", "open_sig"] } }],
                "policyVersion": 6 }));
            let security = super::NativeSecurity { state };
            let unassigned = json!({ "kind": "unassigned" });
            let field = |name: &str| {
                json!({ "name": name, "groupId": null, "assignment": unassigned.clone() })
            };
            [
                security.allows_field("fill", &field("text")),
                security.allows_field("fill", &field("free")),
                security.allows_field("sign", &field("open_sig")),
                security.allows_field("sign", &field("free_sig")),
                security.allows_field("fill", &json!({ "groupId": null })),
            ]
        }))
        .unwrap();
        assert_eq!(answers, [false, true, false, true, true]);
    }

    struct Versioned {
        held_before: usize,
        held_numbers: Vec<u32>,
        held_after_event: usize,
        lost: Vec<ObjectNumbersLost>,
        events: Vec<Value>,
        held_after_refill: usize,
    }

    /// `LocalObjectNumberPool` on `document.versioned`, which a completed
    /// signing raises (`LocalDocumentSignaturesService.complete`): the pool
    /// drops every number it held, tells `onLost` they are gone as
    /// `versioned`, and fills up again.
    #[test]
    fn a_completed_signing_drops_the_pool_tells_on_lost_and_refills() {
        let worker = EngineWorker::spawn();
        let thread = KernelThread::spawn(|post| Ok(NativeEngine::new(worker, post, None))).unwrap();
        let answer = futures::executor::block_on(thread.call(|engine: &mut NativeEngine| {
            let (tx, rx) = oneshot::channel::<Versioned>();
            let input =
                json!({ "$host": HostTable::put(test_support::fixture(test_support::REPORT)) });
            engine.open(input, None).on_settle(move |doc| {
                let doc: Rc<dyn DocumentHandle> = doc.as_ref().ok().cloned().expect("opened");
                // Take a few so the pool is not where the open left it.
                for _ in 0..5 {
                    doc.take_object_number().unwrap();
                }
                let held_before = doc.held_object_numbers();
                let lost = Rc::new(RefCell::new(Vec::new()));
                let seen = lost.clone();
                let _off_lost =
                    doc.on_lost_object_numbers(Rc::new(move |l: &ObjectNumbersLost| {
                        seen.borrow_mut().push(l.clone())
                    }));
                let events = Rc::new(RefCell::new(Vec::new()));
                let seen = events.clone();
                let _off = doc
                    .subscribe(Rc::new(move |e: &Value| seen.borrow_mut().push(e["type"].clone())));
                let state = super::STATES
                    .with(|s| s.borrow().get(&doc.id()).and_then(std::rc::Weak::upgrade))
                    .unwrap();
                let held_numbers = state.pool.numbers.borrow().clone();
                publish(
                    &doc.id(),
                    &json!({
                        "type": "signatures.completed",
                        "version": 2,
                        "origin": { "transaction": { "index": 0, "count": 2 } },
                    }),
                );
                let held_after_event = doc.held_object_numbers();
                let doc2 = doc.clone();
                // The refill went to the worker first, so it is answered first.
                doc.call("pages.list", None, vec![]).on_settle(move |_| {
                    let _keep = (_off_lost, _off);
                    let _ = tx.send(Versioned {
                        held_before,
                        held_numbers,
                        held_after_event,
                        lost: lost.borrow().clone(),
                        events: events.borrow().clone(),
                        held_after_refill: doc2.held_object_numbers(),
                    });
                });
            });
            rx
        }))
        .unwrap();
        let v = futures::executor::block_on(answer).unwrap();
        assert_eq!(v.held_before, 59);
        assert_eq!(v.held_after_event, 0, "the pool drops what it held at once");
        assert_eq!(
            v.lost,
            vec![ObjectNumbersLost {
                numbers: v.held_numbers.clone(),
                reason: ObjectNumbersLostReason::Versioned
            }]
        );
        assert_eq!(v.events, vec![json!("signatures.completed"), json!("document.versioned")]);
        assert_eq!(v.held_after_refill, 64, "and fills up again");
    }

    /// `set_working_set` claims submission order: the worker answers its
    /// requests first in, first out, the hint among them.
    #[test]
    fn the_worker_takes_a_working_set_in_submission_order() {
        let worker = EngineWorker::spawn();
        let order = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        let requests = [
            ("before", json!({ "kind": "documents.list", "jobId": 1 })),
            (
                "working set",
                translate::working_set_request(
                    "nothing-open",
                    2,
                    "main",
                    json!([{ "page": { "kind": "objectNumber", "objectNumber": 3 }, "distance": 0 }]),
                ),
            ),
            ("after", json!({ "kind": "documents.list", "jobId": 3 })),
        ];
        for (name, request) in requests {
            let order = order.clone();
            let tx = tx.clone();
            worker.submit(
                request.to_string(),
                Vec::new(),
                CancelToken::never(),
                true,
                Box::new(move |_| {
                    order.lock().unwrap().push(name);
                    let _ = tx.send(());
                }),
            );
        }
        for _ in 0..3 {
            rx.recv().unwrap();
        }
        assert_eq!(*order.lock().unwrap(), vec!["before", "working set", "after"]);
    }

    fn open_request(doc: &str, job: u64) -> Value {
        json!({ "kind": "open.fatMem", "effect": "open", "jobId": job, "docId": doc,
                "password": null, "scope": ["*"] })
    }

    fn list_request(doc: &str, job: u64) -> Value {
        json!({ "kind": "pages.list", "effect": "read", "jobId": job, "docId": doc })
    }

    /// `WorkerQueue`'s abort of a job not yet sent: it never reaches the
    /// host, and the calls around it are answered in submission order.
    #[test]
    fn pre_cancelled_call_never_runs() {
        let worker = EngineWorker::spawn();
        let (release, gate) = std::sync::mpsc::channel();
        worker.hold(gate);
        let answers = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        let bytes = test_support::fixture(test_support::REPORT);
        let skipped = CancelToken::default();
        let requests = [
            ("open kept", open_request("kept", 1), vec![bytes.clone()], CancelToken::never()),
            ("open skipped", open_request("skipped", 2), vec![bytes], skipped.clone()),
            ("list skipped", list_request("skipped", 3), Vec::new(), CancelToken::never()),
            ("list kept", list_request("kept", 4), Vec::new(), CancelToken::never()),
        ];
        for (name, request, payloads, cancel) in requests {
            let answers = answers.clone();
            let tx = tx.clone();
            worker.submit(
                request.to_string(),
                payloads,
                cancel,
                true,
                Box::new(move |response| {
                    let answer: Value = serde_json::from_str(&response.json).unwrap();
                    answers.lock().unwrap().push((name, answer));
                    let _ = tx.send(());
                }),
            );
        }
        skipped.cancel();
        release.send(()).unwrap();
        for _ in 0..3 {
            rx.recv().unwrap();
        }
        // Once the thread exits, every reply it gives has been given.
        worker.join();
        let answers = answers.lock().unwrap();
        let names: Vec<_> = answers.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, vec!["open kept", "list skipped", "list kept"]);
        assert!(answers[0].1.get("error").is_none(), "{}", answers[0].1);
        // The host never opened it.
        assert_eq!(answers[1].1["error"]["code"], "DocNotOpen", "{}", answers[1].1);
        assert!(answers[2].1.get("error").is_none(), "{}", answers[2].1);
    }

    struct Aborted {
        aborted: Result<Value, epdf_kernel::Error>,
        after: Result<Value, epdf_kernel::Error>,
        aborted_later: Option<Result<Value, epdf_kernel::Error>>,
    }

    /// An aborted call settles with the `AbortError` at once, and stays
    /// so: whether or not the worker reaches it, its reply never settles
    /// it again. A call made after it is still answered.
    #[test]
    fn cancelled_call_settles_with_abort() {
        let worker = EngineWorker::spawn();
        let thread = KernelThread::spawn(|post| Ok(NativeEngine::new(worker, post, None))).unwrap();
        let answer = futures::executor::block_on(thread.call(|engine: &mut NativeEngine| {
            let (tx, rx) = oneshot::channel::<Aborted>();
            let input =
                json!({ "$host": HostTable::put(test_support::fixture(test_support::REPORT)) });
            let worker = engine.inner.worker.clone();
            engine.open(input, None).on_settle(move |doc| {
                let doc: Rc<dyn DocumentHandle> = doc.as_ref().ok().cloned().expect("opened");
                let (release, gate) = std::sync::mpsc::channel();
                worker.hold(gate);
                let call = doc.call("pages.list", None, vec![]);
                call.abort(Some(json!("gone")));
                let aborted = call.peek().expect("settled by the abort");
                let after = doc.call("pages.list", None, vec![]);
                release.send(()).unwrap();
                after.clone().on_settle(move |after| {
                    let _ = tx.send(Aborted {
                        aborted,
                        after: after.clone(),
                        aborted_later: call.peek(),
                    });
                });
            });
            rx
        }))
        .unwrap();
        let a = futures::executor::block_on(answer).unwrap();
        let error = a.aborted.expect_err("rejected");
        assert!(error.is_abort(), "{error:?}");
        assert_eq!(error, epdf_kernel::Error::abort(Some(json!("gone"))));
        assert!(a.after.is_ok(), "{:?}", a.after);
        assert_eq!(a.aborted_later.map(|r| r.map_err(|e| e.is_abort())), Some(Err(true)));
    }

    struct Committed {
        aborted: Result<Value, epdf_kernel::Error>,
        metadata: Result<Value, epdf_kernel::Error>,
    }

    /// `WorkerQueue`'s abort of a write already sent: its caller sees the
    /// `AbortError` at once, and the write runs to its end, as `WorkerHost`
    /// runs a write in one go. The document holds the whole change, never
    /// part of it.
    #[test]
    fn a_write_cancelled_while_it_runs_completes_whole() {
        let worker = EngineWorker::spawn();
        let thread = KernelThread::spawn(|post| Ok(NativeEngine::new(worker, post, None))).unwrap();
        let answer = futures::executor::block_on(thread.call(|engine: &mut NativeEngine| {
            let (tx, rx) = oneshot::channel::<Committed>();
            let input =
                json!({ "$host": HostTable::put(test_support::fixture(test_support::REPORT)) });
            let worker = engine.inner.worker.clone();
            engine.open(input, None).on_settle(move |doc| {
                let doc: Rc<dyn DocumentHandle> = doc.as_ref().ok().cloned().expect("opened");
                let (started_tx, started) = std::sync::mpsc::channel();
                let (go, go_rx) = std::sync::mpsc::channel::<()>();
                worker.on_next_start(
                    "document.apply",
                    Box::new(move || {
                        let _ = started_tx.send(());
                        let _ = go_rx.recv();
                    }),
                );
                // Each op is a unit of work the host checks the token
                // between.
                let change = json!({ "ops": [
                    { "type": "metadata.update", "patch": { "title": "First" } },
                    { "type": "metadata.update", "patch": { "subject": "Second" } },
                    { "type": "metadata.update", "patch": { "keywords": "Third" } },
                ] });
                let call = doc.call("apply", None, vec![change, json!({})]);
                // The worker has taken the write: abort it before the host
                // runs it.
                started.recv().unwrap();
                call.abort(Some(json!("gone")));
                go.send(()).unwrap();
                let aborted = call.peek().expect("settled by the abort");
                doc.call("metadata.get", None, vec![]).on_settle(move |metadata| {
                    let _ = tx.send(Committed { aborted, metadata: metadata.clone() });
                });
            });
            rx
        }))
        .unwrap();
        let a = futures::executor::block_on(answer).unwrap();
        let error = a.aborted.expect_err("rejected");
        assert!(error.is_abort(), "{error:?}");
        let metadata = a.metadata.expect("read");
        assert_eq!(
            (&metadata["title"], &metadata["subject"], &metadata["keywords"]),
            (&json!("First"), &json!("Second"), &json!("Third")),
            "{metadata}"
        );
    }
}
