# Kernel map: viewer-level annotation sync (upstream #1254, #1261) into the Rust kernel

Base `5c27704b47` (merge-base of fork `707d4d9c9c` and upstream `57832c36e4`). Upstream paths
are cited at `57832c36e4`, fork paths at `707d4d9c9c`, unless a line says otherwise. Every
cargo, node and pnpm step runs in the dev container (`docs/conventions/agent-workflow.md:16-17`
at `707d4d9c9c`); nothing here needs the host.

The fork changed nothing under `packages/core/main`, `packages/framework` or `packages/viewer`
except two tests (`packages/viewer/main/test/fullscreen.test.ts`,
`packages/viewer/main/test/small-screens.test.ts`), which upstream did not touch. So every TS
file below arrives by a clean merge; the work is the Rust port and the browser bridge.

---

## 0. Prerequisite owned by the engine catch-up (not this map)

The kernel port reads a document's sync surface that the fork's Rust engine does not have yet:

- Upstream changed `OpenInput.sync` from `sync?: boolean` (`packages/engine/core/src/dto/OpenInput.ts:177` at `5c27704b47`) to `sync?: 'client' | 'server' | null` (`packages/engine/core/src/dto/OpenInput.ts:179`).
- Upstream added `DocumentSync = DisabledDocumentSync | ClientDocumentSync | ServerDocumentSync` with `order: null | 'client' | 'server'`, and for server order `recovery`, `onPending(handler)`, `pending()`, `answer(answer)` (`packages/engine/core/src/engine/DocumentSync.ts:69-175`).
- The fork's kernel engine contract only has `DocumentHandle::on_sync_change` (`crates/epdf-kernel/src/engine.rs:256-267`); `sync.apply`, `sync.snapshot`, `sync.keyOf`, `sync.refOf` are `call`s. No `order`, no server members.
- The native engine reads `option("sync") == Some(Value::Bool(true))` (`crates/epdf-viewer-host/src/native_engine.rs:475`) and its `on_sync_change` appends every listener without de-duplicating by function (`crates/epdf-viewer-host/src/native_engine.rs:1350-1376`). Upstream's engine counts a handler given twice as one (`sync-connection.test.ts:561` relies on the engine doing it; the test fake uses a `Set`).
- `crates/epdf-viewer-host/src/api.rs:179-181` writes `sync: true` into the engine options.

What the kernel needs from that work, as trait members on `DocumentHandle` (proposed, defaults keep cloud and fake engines compiling):

```rust
/// `doc.sync.order` of a local document: `None` for no sync, or a host without `doc.sync`.
fn sync_order(&self) -> Option<SyncOrder> { None }
/// `doc.sync.onPending(handler)`, server order. Default: `unsupported`, as `on_sync_change`.
fn on_sync_pending(&self, listener: Rc<dyn Fn()>) -> Result<Unsubscribe, Error> { ... }
/// `doc.sync.recovery`, server order: `SyncRecovery` JSON, or `Value::Null` for in-memory.
fn sync_recovery(&self) -> Value { Value::Null }
```

`sync.pending` and `sync.answer` stay `call("sync.pending", ...)`, `call("sync.answer", ...)` like
the other members. The guarded handle (`crates/epdf-kernel/src/guarded.rs:196-197`) and the
unlock counter (`crates/epdf-kernel/src/unlock_count.rs:60-61`) forward `on_sync_change` today;
both must forward the three new members too.

If the engine catch-up lands server order later, every server-order item below can be ported
against the trait defaults and tested with a stub handle (the kernel tests use stubs anyway).

---

## 1. The existing `epdf-kernel`

### Layout (`crates/epdf-kernel/src`)

| File | Lines | Port of | Role here |
|---|---|---|---|
| `kernel.rs` | 3185 | `kernel.ts` | sessions, open/unlock/close, viewer settings, destroy |
| `changes.rs` | 638 | `changes.ts` | the per-document change queue |
| `settle.rs` | 135 | `settle.ts` | `settle(flushes, signals, report)` |
| `plugin.rs` | 1590 | `context.ts`, `controller.ts` | `PluginContext`, `ControllerContext::on_settle`, `changes()` |
| `settings.rs` | 350 | `settings.ts` | JSON settings store, `whole`, `named_handles` |
| `signal.rs` | 119 | `AbortController`/`AbortSignal` | `AbortSignal::{new, abort, on_abort, remove, aborted, reason}` |
| `cancellable.rs` | 152 | `cancellable.ts` | races a call against a signal and/or lifetime |
| `clock.rs` | 235 | the injected clock | `HostClock::after(ms, Box<dyn FnOnce()>) -> Cancel` (`clock.rs:107-109`) |
| `scope.rs` | 117 | `scope.ts` | `Scope::defer_fn`, `defer`, `dispose().await` (LIFO) |
| `engine.rs` | 314 | engine contract | `Engine`, `DocumentHandle`, `DocumentSecurity` as JSON envelopes |
| `rt.rs` | 1031 | the JS event loop | single-thread runtime; `async` runs synchronously to its first `await` (`rt.rs:5`); `rt::tick`, `rt::advance`, `rt::run_until_stalled`, `Promise::{spawn, pending, race, resolved, rejected}` |
| `guarded.rs`, `unlock_count.rs` | | | `DocumentHandle` wrappers that must forward new members |
| others | | | store, plan, lanes, mirror, page view, print, error vocabulary |

`lib.rs:13-16` records the house rule: callback types are spelled `Rc<dyn Fn(...)>` inline as the
port of JS closures, with `#![allow(clippy::type_complexity)]`. Named aliases exist where a shape
recurs: `SettleFlush = Rc<dyn Fn(AbortSignal) -> Result<Option<Promise<()>>, Error>>`
(`settle.rs:5`), `ConnectFn` (`plugin.rs`), `Report` (`store.rs`). A JS function that "may return a
promise" is ported as `Result<Option<Promise<T>>, Error>`: `Err` is a throw, `Ok(None)` a plain
return, `Ok(Some(p))` a returned promise.

### Open and close (the counterparts of `openDocument`/`reserveAndOpen`/`closeSession`)

- `enum Phase { Opening, Locked, Bringup, Ready, Error, Closing }` at `kernel.rs:72-79`.
- `struct Session` at `kernel.rs:197-242`: `phase: Cell<Phase>`, `handle`, `staged_meta`, `scope: Scope`, `cancel: AbortSignal`, `operation`, `engine_op`, `leases`, `settle_flushes`, `changes: DocumentChanges`, `closing: RefCell<Option<Promise<()>>>`.
- `create_session` at `kernel.rs:497-577`; the queue's close is deferred into the session scope at `kernel.rs:574-575` (TS defers it the same way).
- `Documents::open_with_signal` (`kernel.rs:2804`) and `open` (`kernel.rs:2829`) → `Inner::open_document` (`kernel.rs:1827-1866`) → `reserve_and_open_as` (`kernel.rs:1879-1956`). This is TS `reserveAndOpen` (`kernel.ts:1634-1718`). Viewer settings are merged into the engine options here, at `kernel.rs:1889-1898`, for `scope` and `identity` only. The error branch is `kernel.rs:1940-1951` (`s.scope.dispose().await; s.phase.set(Phase::Error); publish_error`).
- `open_steps` (`kernel.rs:1958-2043`): thunk, URL download, `engine.open`, lock check, `pages.list`, then `bring_up` and `commit_ready` at `kernel.rs:2040-2041`.
- `unlock_document_sync` (`kernel.rs:2052-2126`): unlock, `pages.list`, `bring_up` + `commit_ready` at `kernel.rs:2096-2097`, error branch at `kernel.rs:2100-2111`.
- `bring_up` (`kernel.rs:1605-1824`): sets `Phase::Bringup` (`kernel.rs:1606`), reads the render policy, stages meta, subscribes engine events (`kernel.rs:1685-1738`, burst logic `kernel.rs:1688-1706`), leases (`kernel.rs:1741-1752`), inits (`kernel.rs:1754-1772`), effects and `create` connects (`kernel.rs:1774-1808`), ends with `checkpoint`.
- Capability resolution by phase: `kernel.rs:1545-1556` (`Opening` → `"loading"`); the handle is visible to plugins in `Bringup | Ready` (`kernel.rs:1002`, `kernel.rs:1040`, `kernel.rs:1590`).
- `close_session` (`kernel.rs:706-776`): sets `Closing`, `unpublish_slot`, revokes leases, aborts `cancel` and `engine_op`, joins `operation`, `scope.dispose().await`, deletes the session, emits `closed`, drops sources. The promise is stored in `session.closing` after `Promise::spawn` returns (`kernel.rs:774`). Because `spawn` runs synchronously to the first `await`, the `unpublish_slot` call already ran before `session.closing` is set; a listener that closes again from inside `unpublish_slot` (active-changed) would start a second close today.
- `close_document` (`kernel.rs:2128-2138`) wraps `close_session` in one more `Promise::spawn` (the `await` of an async function).
- `Kernel::destroy` (`kernel.rs:2572-2608`): status `Destroying`, aborts workspace, joins start, closes every session with `all_settled`, disposes workspace scope.
- `settle_session` (`kernel.rs:1094-1104`): builds `[queue flush (changes.settle()), ...session.settle_flushes]` and calls `settle(flushes, [session.cancel, signal?], report)`. Note the difference from TS: TS adds the queue flush to `settleFlushes` at `createSession`; Rust prepends it here. `finish_edits` must prepend it the same way.

### Settings

- The viewer settings are one JSON value in a `crate::settings::Settings` (`kernel.rs:347`, field of `struct Inner` at `kernel.rs:346`), built at `kernel.rs:2283-2295`:
  `defaults: {"identity":null,"scope":null,"accent":"#3858e9","page":{...}}`, `whole: vec!["identity".into()]`.
- Public API: `Kernel::get_settings`, `settings_revision`, `update_settings(&Value)`, `reset_settings`, `on_settings_changed` (`kernel.rs:2245-2260`), `new_with_viewer_settings(.., registered: Option<Value>)` (`kernel.rs:2230`), `new_with_clock_and_settings` (`kernel.rs:2262`).
- `Settings::commit` reports `changedKeys` by `js::same_value` per top-level key (`settings.rs:81-110`), so equality is structural on JSON.
- Precedent for callbacks inside settings: plugins store a function as a handle `{"$i18nLoader": n}` into a table the registration owns, keyed by `Rc::ptr_eq`, so the same function reads back as the same value and the store's structural equality reproduces TS `Object.is` (`crates/plugins/i18n/src/settings.rs:1-110`, also commands, signature, stamp). `Settings::named_handles(member)` (`settings.rs:75-80`) lists the handles the registered and current values name, so the table can drop the rest (`release_unnamed`, `crates/plugins/i18n/src/settings.rs:84-94`).
- `OpenOptions` (`kernel.rs:90-111`): `activate`, `name`, and `engine: Map<String, Value>` for everything else; `from_json` strips `$undefined` members and `signal`.

### Callbacks, cancellation, deadlines

- `AbortSignal` (`signal.rs:24-113`) is both controller and signal: `abort(Error)`, `on_abort(Rc<dyn Fn(&Error)>) -> u64`, `remove(u64)`, once-only dispatch like the DOM.
- Deadlines use the injected clock: `Inner.clock: Rc<dyn HostClock>` (`kernel.rs:350`), `after(ms, run) -> Cancel`. Tests drive it with `rt::advance(ms)` (`tests/next_deadline.rs`).
- `settle` (`settle.rs:22-81`) races the flushes against a merged stop signal and rejects `operation-cancelled` / `"settling was cancelled"`. It takes no `finish` today.
- `cancellable.rs` is the ctx-level race (caller signal vs instance lifetime); the close deadline does not use it.

### Engine `doc.sync` today

Only through hosts, never through the kernel's own lifecycle:

- native: `ViewerHost::subscribe_sync` calls `doc.on_sync_change` directly and ends the subscription on the kernel's `closed` event (`crates/epdf-viewer-host/src/sync.rs:643-700`); `sync_apply`, `sync_snapshot`, `sync_key_of`, `sync_ref_of` go through `sync_call` → `handle.call("sync.*")` (`crates/epdf-viewer-host/src/sync.rs:527-630`).
- browser: `WasmKernel::sync_call` and `sync_on_change` (`crates/epdf-web/src/exports.rs:762-810`), wrapped by `packages/core-wasm/src/sync.ts` (`documentSync`).
- The kernel itself never subscribes, never waits for handlers at close, and does not finish edits before close.

### Tests

- `crates/epdf-kernel/tests/*.rs`: hand-ported upstream vitest files with stub engines and handles, each file headed with the TS file it ports. `tests/while_open.rs` is the model: `//! ... from packages/core/main/test/cancellable.test.ts (...)`, a `struct Security` stub, an `Engine` stub, `Kernel::new_with_clock`, `rt::reset()`, `rt::run_until_stalled()`, `rt::advance(ms)`.
- `tests/runtime.rs` pins platform semantics with no TS file.
- Conformance vectors: `tooling/plugin-conformance/src/suites/kernel.ts` (TS, fork-owned, 2492 lines) generates `tooling/plugin-conformance/vectors/kernel/{lifecycle,turns,utils}.json.zst` against the TS kernel and a fake engine; `crates/plugin-conformance/tests/kernel.rs` replays them against Rust. The README states 96 lifecycle and 70 utils cases (`crates/epdf-kernel/README.md:4-5`). `pnpm vectors` / `vectors:check` (`tooling/plugin-conformance/package.json:7-8`) run in the container.

---

## 2. Upstream changes, file by file, with the Rust target

### 2.1 `packages/core/main/src/sync-connection.ts` (new, 339 lines) → new `crates/epdf-kernel/src/sync_connection.rs`

TS surface, verbatim:

```ts
export type SyncCleanup = () => void | Promise<void>;                                   // :18
export interface SyncDocument<Sync> { readonly id: string; readonly signal: AbortSignal; readonly sync: Sync; } // :21-35
export type SyncConnect<Sync> = (document: SyncDocument<Sync>) => SyncCleanup | void | Promise<SyncCleanup | void>; // :44-46
export interface ClientSyncConnection { readonly order: 'client'; readonly connect: SyncConnect<ClientDocumentSync>; } // :49-52
export interface ServerSyncConnection { readonly order: 'server'; readonly connect: SyncConnect<ServerDocumentSync>; } // :55-58
export type ViewerSync = 'client' | 'server' | ClientSyncConnection | ServerSyncConnection | null; // :64
export function clientSync(connect: SyncConnect<ClientDocumentSync>): ClientSyncConnection;        // :67
export function serverSync(connect: SyncConnect<ServerDocumentSync>): ServerSyncConnection;        // :72
export function createSyncFollower(): (sync: ViewerSync | undefined) => ViewerSync | undefined;     // :84-109
export function syncAtOpen(sync: ViewerSync | undefined): ViewerSync | undefined;                  // :117-123
export function syncConnectionOf(sync: ViewerSync | undefined): ClientSyncConnection | ServerSyncConnection | null; // :126-130
export function syncOrderOf(sync: ViewerSync): 'client' | 'server' | null;                        // :133-136
export function tracksSync(doc: DocumentHandle): boolean;                                          // :146-148  isLocalDocument(doc) && doc.sync.order !== null
export interface OpenSyncConnection { readonly ready: Promise<void> | null; end(deadline: AbortSignal, finishSends: boolean): Promise<void>; } // :151-159
export function connectSync(options: { connection; doc: DocumentHandle; documentId: string; report: (error: unknown) => void }): OpenSyncConnection | null; // :171-326
function before(deadline: AbortSignal, work: Promise<unknown>): Promise<boolean>;                  // :329-339
```

Behaviour of `connectSync` (`sync-connection.ts:171-326`), each a separate thing to port:

1. `sync = isLocalDocument(doc) ? doc.sync : null`; returns `null` (no connection) when the order of `doc.sync` is not the connection's (`:256-263`). A non-local engine or a disabled sync opens unconnected and reports nothing.
2. `lifetime = new AbortController()`; `SyncDocument.signal` is `lifetime.signal`.
3. `watched(handler)`: one wrapped form per app function (`WeakMap`, `:196-218`), so the engine still de-duplicates by function. The wrapper calls the handler; a throw reports `PluginError('operation-failed', 'documents', 'a sync handler of "<id>" failed', { cause })`; a returned thenable is added to `running` until settled, and its rejection is reported the same way. Nothing is told to the engine.
4. `listen(subscribe)`: once `stopped`, returns a no-op stop; otherwise subscribes and records the stop in `stops` (`:221-232`). The view's stop removes itself from `stops`.
5. Views: client `{ order, snapshot, keyOf, refOf, apply, onChange }` (`:234-241`); server `{ order, get recovery, snapshot, keyOf, refOf, apply, onPending, pending, answer }` (`:242-254`). Everything but `onChange`/`onPending` is a straight forward to the engine (same answers, same errors).
6. `accept(result)` (`:267-273`): a result that is neither `undefined` nor a function throws `TypeError('A sync connection must return a cleanup function or nothing')`; else stores the cleanup and sets `connected = true`.
7. Setup runs synchronously in the opening call (`:277-284`): a sync throw becomes `ready = Promise.reject(error)`; a thenable becomes `ready = Promise.resolve(result).then(accept)`; a plain value is accepted now and `ready = null`.
8. `end(deadline, finishSends)` (`:300-324`), memoized (`ending ??=`):
   - `stopped = true`; call every stop in `stops`.
   - If not `connected`: `lifetime.abort()`; `void ready?.then(runCleanup, () => {})` (a cleanup that setup returns later still runs); return.
   - If `finishSends && running.size > 0` and `before(deadline, finishHandlers())` is false: report `'"<id>" closed while a sync handler was still running'`.
   - `lifetime.abort()`; `cleaned = runCleanup()`; if `!deadline.aborted` and `before(deadline, cleaned)` is false: report `'"<id>" closed while its sync cleanup was still running'`. A cleanup that throws or rejects reports `'the sync cleanup of "<id>" failed'` with the cause.
   - `finishHandlers` loops `while (running.size > 0) await Promise.all(running)` (`:286-288`), so a handler started by a handler is waited for too.
9. `before(deadline, work)` resolves `false` at once if `deadline` is already aborted, else `true` when `work` settles, `false` when `deadline` aborts first.

Proposed Rust (house style: inline `Rc<dyn Fn>`, `Result<Option<Promise<_>>, Error>` for "may throw / may return a promise"):

```rust
//! `sync-connection.ts`: how an app connects a document's `doc.sync` to its transport.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncOrder { Client, Server }
impl SyncOrder { pub fn as_str(self) -> &'static str { /* "client" | "server" */ } }

/// `SyncCleanup`: `Ok(None)` is a plain return, `Ok(Some(p))` a returned promise, `Err` a throw.
pub type SyncCleanup = Rc<dyn Fn() -> Result<Option<Promise<()>>, Error>>;

/// What `connect` returned: `SyncCleanup | void` now, or a promise of one.
pub enum Connected { Now(Option<SyncCleanup>), Later(Promise<Option<SyncCleanup>>) }

/// `SyncConnect<Sync>`. `Err` is a synchronous throw.
pub type SyncConnect = Rc<dyn Fn(SyncDocument) -> Result<Connected, Error>>;

/// `SyncDocument<Sync>`.
#[derive(Clone)]
pub struct SyncDocument { pub id: String, pub signal: AbortSignal, pub sync: SyncView }

/// The order-specific view; the enum is what TS's two generic connection types give.
#[derive(Clone)]
pub enum SyncView { Client(ClientSyncView), Server(ServerSyncView) }

/// A handler as `doc.sync.onChange` takes it: JSON `SyncChange`; a returned promise is awaited at close.
pub type SyncChangeHandler = Rc<dyn Fn(&Value) -> Result<Option<Promise<()>>, Error>>;
pub type SyncPendingHandler = Rc<dyn Fn() -> Result<Option<Promise<()>>, Error>>;

impl ClientSyncView {
    pub fn snapshot(&self) -> EngineCall<Value>;
    pub fn key_of(&self, annotation_ref: Value) -> EngineCall<Value>;
    pub fn ref_of(&self, key: Value) -> EngineCall<Value>;
    pub fn apply(&self, change: Value, options: Option<Value>) -> EngineCall<Value>;
    /// Returns the stop function (`Unsubscribe`); `Err` is the engine's refusal.
    pub fn on_change(&self, handler: SyncChangeHandler) -> Result<Unsubscribe, Error>;
}
impl ServerSyncView {
    pub fn recovery(&self) -> Value;
    pub fn snapshot / key_of / ref_of / apply  (as above);
    pub fn on_pending(&self, handler: SyncPendingHandler) -> Result<Unsubscribe, Error>;
    pub fn pending(&self) -> EngineCall<Value>;
    pub fn answer(&self, answer: Value) -> EngineCall<Value>;
}

/// `ClientSyncConnection | ServerSyncConnection`.
#[derive(Clone)]
pub struct SyncConnection { pub order: SyncOrder, pub connect: SyncConnect }
pub fn client_sync(connect: SyncConnect) -> SyncConnection;
pub fn server_sync(connect: SyncConnect) -> SyncConnection;

/// `ViewerSync`. `Off` is TS `null`; "left out" is `Option::None` around it.
#[derive(Clone)]
pub enum ViewerSync { Off, Order(SyncOrder), Connection(SyncConnection) }
impl ViewerSync {
    pub fn order(&self) -> Option<SyncOrder>;          // syncOrderOf
    pub fn connection(&self) -> Option<&SyncConnection>; // syncConnectionOf
}

/// `tracksSync(doc)`.
pub(crate) fn tracks_sync(doc: &dyn DocumentHandle) -> bool { doc.is_local() && doc.sync_order().is_some() }

/// `OpenSyncConnection`.
pub(crate) struct OpenSyncConnection { pub ready: Option<Promise<()>>, /* end state */ }
impl OpenSyncConnection {
    /// Memoized: every call returns the first call's promise.
    pub fn end(&self, deadline: &AbortSignal, finish_sends: bool) -> Promise<()>;
}

/// `connectSync({ connection, doc, documentId, report })`.
pub(crate) fn connect_sync(
    connection: &SyncConnection,
    doc: &Rc<dyn DocumentHandle>,
    document_id: &str,
    report: Report,
) -> Option<Rc<OpenSyncConnection>>;

/// `before(deadline, work)`.
fn before(deadline: &AbortSignal, work: Promise<()>) -> Promise<bool>;
```

Notes for the port:

- `watched`: key the cache by `Rc::as_ptr(&handler) as *const ()` in a `RefCell<Vec<(*const (), Rc<dyn Fn(&Value)>)>>`, so the same `Rc` handed twice gives the same `Rc` to the engine. Then the engine has to de-duplicate by `Rc::ptr_eq`, which the native engine does not do today (section 0). If the engine catch-up does not add it, de-duplicate in the view instead: a second `on_change` of the same handler returns a stop that ends only its own registration, as the TS engine's stop does (`DocumentSync.ts:82-91`: "The stop function ends this call's listening alone").
- The engine's listener type is `Rc<dyn Fn(&Value)>` (no return). The watched form calls the app handler, reports a sync `Err`, and puts a returned promise into `running: Rc<RefCell<Vec<Promise<()>>>>` with an `on_settle` that removes it and reports a rejection.
- `finish_handlers`: loop while `running` is not empty, awaiting `all_settled` of a snapshot (the TS uses `Promise.all` of promises that never reject, because each was `.catch`ed).
- `end` needs the deadline as an `AbortSignal` and `before` registers `on_abort` and removes it when `work` settles, as `before` does at `sync-connection.ts:329-339`.
- `accept` for a typed Rust connection cannot receive a non-function; the TypeError check is a bridge concern (section 5).
- Error text, all `plugin_error("operation-failed", "documents", <message>, cause, None)`:
  - `format!("a sync handler of \"{id}\" failed")` with the cause
  - `format!("the sync cleanup of \"{id}\" failed")` with the cause
  - `format!("\"{id}\" closed while a sync handler was still running")`, no cause
  - `format!("\"{id}\" closed while its sync cleanup was still running")`, no cause
- `createSyncFollower` is not ported (section 6).

### 2.2 `packages/core/main/src/kernel.ts` (+198) → `crates/epdf-kernel/src/kernel.rs`

| Upstream (`kernel.ts`) | Change | Rust target |
|---|---|---|
| `:31-40` imports | `connectSync, syncAtOpen, syncConnectionOf, syncOrderOf, tracksSync, ViewerSync` | `use crate::sync_connection::*` |
| `:99-103` | `const SYNC_CLOSE_WAIT_MS = 10_000;` doc: "How long the close of a document that tracks annotation records waits, in all, for its edits to be finished and for the app's sync handlers and cleanup." | `const SYNC_CLOSE_WAIT_MS: f64 = 10_000.0;` near `EMPTY_PAGES`-equivalent consts at the top of `kernel.rs` |
| `:331-339` phase comment | `opening` now covers "connecting sync"; `bringup` is "creating document state and connecting plugins" | `Phase` doc at `kernel.rs:72` |
| `:348-353` | `DocumentSession.sync: ViewerSync \| undefined` | `Session.sync: RefCell<Option<ViewerSync>>` (`kernel.rs:197`) |
| `:373-376` | `finishing: Promise<void> \| null`, `closeWait: { signal: AbortSignal; cancel(): void } \| null` | `Session.finishing: RefCell<Option<Promise<()>>>`, `Session.close_wait: RefCell<Option<(AbortSignal, crate::clock::Cancel)>>` |
| `:441` | `const clock = config.clock ?? timerClock;` hoisted | Rust already has `Inner.clock` (`kernel.rs:350`); nothing to do |
| `:568-599` `createSession` | init `sync: undefined`, `finishing: null`, `closeWait: null`; adds `session.scope.defer(() => session.closeWait?.cancel())` after the queue-close defer | `create_session` `kernel.rs:497-577`: after `kernel.rs:574-575` add `session.scope.defer_fn(move || cancel close_wait)` through a `Weak<Session>`. LIFO, so it runs before `changes.close()` |
| `:603-613` `closeWaitOf(session): AbortSignal` | lazily starts one `clock.after(SYNC_CLOSE_WAIT_MS, () => ended.abort())`; time runs from the first call | `fn close_wait_of(&self, session: &Rc<Session>) -> AbortSignal`. Abort reason: TS `ended.abort()` with no reason, so `Error::dom_abort()` as `settle.rs:27` uses |
| `:615-641` `finishEdits(session): Promise<void> \| null` | see below | `fn finish_edits(&self, session: &Rc<Session>) -> Option<Promise<()>>` |
| `:680-691` `closeSession` | creates the shared promise first, stores it in `closingSessions`, then `join(disposeSession(session))` | `close_session` `kernel.rs:706-776` |
| `:693-716` `disposeSession` (new) | `finishEdits` or immediate unpublish, then the old close body | split the body of `close_session` into `async fn dispose_session(this: Rc<Inner>, s: Rc<Session>) -> Result<(), Error>` |
| `:1378-1381` | `clock` passed to services | no change |
| `:1408-1410` `bringUp` | `session.phase = 'opening'` (was `'bringup'`) with comment "A connection can spend time fetching history. Even strict capability lookups must wait until the document's plugins can safely be constructed." | `bring_up` `kernel.rs:1606`: `Phase::Opening` |
| `:1473-1477` | `if (session.phase !== 'opening') bursts.first(event);` comment "Until plugins subscribe, only the staged document changes. A burst must never hold notifications for other tabs while the app waits for its next message." | gate the burst block `kernel.rs:1688-1706` on `session.phase.get() != Phase::Opening`; keep the change counting and page folding ungated |
| `:1495-1524` | connect, defer `end`, await `ready`, wrap failure | insert after `kernel.rs:1738` (`session.scope.defer_fn(move \|\| unsubscribe.call())`) and before the lease loop at `kernel.rs:1741` |
| `:1525` | `session.phase = 'bringup';` | after the connect block |
| `:1592-1600` `syncOf(options)` | doc's own unless `undefined`, else `viewer.sync ?? undefined` | `fn sync_of(&self, own: &Option<ViewerSync>) -> Option<ViewerSync>` |
| `:1602-1628` `engineOptionsOf` | strips `sync` from own; adds `sync: syncOrderOf(sync)` when defined, `annotationNamePrefix` (own ?? viewer), then `scope`, `identity` | `reserve_and_open_as` `kernel.rs:1889-1898` |
| `:1654` | `session.sync = syncAtOpen(syncOf(options));` between `session.openOptions = options` and `sessions.set` | after `create_session` at `reserve_and_open_as`, before `self.sessions.borrow_mut().set(..)` |
| `:1697`, `:1751` | `checkpoint(session)` after `await bringUp(...)`, before `commitReady` | between `kernel.rs:2040`/`:2041` and `kernel.rs:2096`/`:2097` |
| `:1711`, `:1759` | `checkpoint(session)` after `await session.scope.destroy()` in both error branches, before `phase = 'error'` | after `kernel.rs:1947` and `kernel.rs:2107`. The `?` turns a close that won during the cleanup into the cancellation (test `sync-connection.test.ts:350`) |
| `:2039-2044` `destroy` | before status changes: `const finishing = [...sessions.values()].flatMap((s) => finishEdits(s) ?? []); if (finishing.length > 0) await Promise.all(finishing);` | top of the `Promise::spawn` body in `Kernel::destroy` `kernel.rs:2578`. No await at all when the list is empty, so unsynced destroys keep their turns |

`finishEdits` (`kernel.ts:622-641`), verbatim logic:

```ts
if (session.finishing) return session.finishing;
if (session.phase !== 'ready' || !session.handle || !tracksSync(session.handle)) return null;
session.finishing = settle(session.settleFlushes, [closeWaitOf(session)], report, () =>
  session.changes.finish(),
).catch(() => {
  report(new PluginError('operation-failed', 'documents', `"${session.id}" closed before its edits were finished`));
});
session.changes.stopInput();
session.stagedMeta = store.getCore().documents[session.id] ?? session.stagedMeta;
session.phase = 'closing';
unpublishSlot(session.id);
return session.finishing;
```

Rust: flushes are `[queue flush, ...session.settle_flushes]` as `settle_session` builds them (`kernel.rs:1094-1104`); the only signal is the close-wait signal (not `session.cancel`); `finish = Some(Rc::new(move || changes.finish()))`. The order matters: start the flushes (synchronously, since `settle` calls every flush before its first await), then `stop_input`, keep the published meta in `staged_meta`, set `Closing`, `unpublish_slot`. The test at `sync-connection.test.ts:692` expects `'listed: 1'` from inside the flush, so the flush must run before the unpublish.

`closeSession` / `disposeSession` (`kernel.ts:680-716`):

```ts
function closeSession(session) {
  const inFlight = closingSessions.get(session); if (inFlight) return inFlight;
  // Taking the tab away can itself ask for a close. Publish the shared wait first.
  let join!: (work: Promise<void>) => void;
  const closing = new Promise<void>((resolve) => { join = resolve; });
  closingSessions.set(session, closing);
  join(disposeSession(session));
  return closing;
}
async function disposeSession(session) {
  const finishing = finishEdits(session);
  if (finishing) await finishing;
  else { session.phase = 'closing'; unpublishSlot(session.id); }
  for (const lease of session.leases.values()) lease.revoke();
  ... (old body unchanged)
}
```

Rust: `let (closing, resolver) = Promise::pending(); *session.closing.borrow_mut() = Some(closing.clone());` then spawn `dispose_session` and resolve `resolver` from it. Resolving with a promise costs JS two turns (resolve-thenable job, then the reaction); `kernel.rs:2622-2628` `adopt()` models exactly that (`rt::tick` then `promise.reaction()`), so `resolver` should settle from `adopt(dispose)`. This moves every close by two turns relative to today, sync or not, so the kernel vectors (`turns.json`, `lifecycle.json`) regenerated from the new TS will move and the Rust replay must match them (section 3.4). The `else` branch (unsynced) runs synchronously inside `dispose_session` before its first await, so the tab still leaves in the same call (`sync-connection.test.ts:1027`).

The connect block in `bringUp` (`kernel.ts:1495-1524`), verbatim:

```ts
const connection = syncConnectionOf(session.sync);
const connected = connection && connectSync({ connection, doc: session.handle!, documentId: session.id, report });
if (connected) {
  // Setup may resolve after cancellation wins the race. Only a published document
  // enters finishEdits and needs its last sends to finish before the connection ends.
  session.scope.defer(() => connected.end(closeWaitOf(session), session.finishing !== null));
  if (connected.ready) {
    // Unlock leaves the password prompt in the slot until the document opens.
    if (store.getCore().pending[session.id]?.status === 'locked') publishPendingSlot(session, false);
    try {
      await engineCall(session, connected.ready);
    } catch (cause) {
      // Only the session can cancel the open. An app's own AbortError fails it.
      checkpoint(session);
      throw new PluginError('operation-failed', 'documents', `initial sync of "${session.id}" failed`, { cause });
    }
  }
  checkpoint(session);
}
session.phase = 'bringup';
```

Rust: `connect_sync` gets `session.handle()` (the unlock-counting handle, as TS passes `session.handle!`; not a guarded one). The defer must be `session.scope.defer(Box::new(move || Ok(Some(connected.end(&close_wait, finishing)))))` so the scope awaits the returned promise; read `session.finishing.borrow().is_some()` inside the closure at teardown time, not at registration. Await with `Self::engine_call(&session, ready, None)` (`kernel.rs:584`); on `Err`, call `Self::checkpoint(&session)?` first (a close turns into the cancellation), then return `plugin_error("operation-failed", "documents", format!("initial sync of \"{}\" failed", session.id()), Some(cause), None)`. Check that `Error::is_abort()` is false for that wrapper even when the cause is an `AbortError`, or the error branch at `kernel.rs:1944` will turn the failure into a cancellation (test `sync-connection.test.ts:257`).

`engineOptionsOf` key order (`kernel.ts:1607-1628`): own members first (without `activate`, `name`, `signal`, `sync`), then `sync` (appended, since it was removed from own), then `annotationNamePrefix`, `scope`, `identity` (each overwrites in place if own had it, else appends). `annotationNamePrefix`, `scope`, `identity` use `own ?? viewer ?? undefined` (own `null` falls through to the viewer's); `sync` uses `own !== undefined ? own : viewer ?? undefined` (own `null` is kept and sent as `sync: null`). Rust's `serde_json` map has `preserve_order`, so insert in that order to keep vectors equal.

### 2.3 `packages/core/main/src/viewer-settings.ts` (+37) → `kernel.rs:2283-2295` (defaults) and a sync handle table

TS:

```ts
export interface ViewerSettings {
  readonly identity: Identity | null;
  readonly scope: readonly string[] | null;
  readonly sync: ViewerSync;                       // :42 new
  readonly annotationNamePrefix: string | null;   // :48 new
  readonly accent: string;
  readonly page: ViewerPageSettings;
}
export const VIEWER_DEFAULTS = { identity: null, scope: null, sync: null, annotationNamePrefix: null, accent: '#3858e9', page: {...} }; // :55-61
export const VIEWER_WHOLE_SETTINGS = ['identity', 'sync'] as const;  // :68
export interface ViewerSettingsInput { ...; readonly sync?: ViewerSync; readonly annotationNamePrefix?: string | null; ... } // :71-78
export function viewerSettingsOf({ identity, scope, sync, annotationNamePrefix, accent, page }): ViewerSettings; // :85-101, sync ?? null, annotationNamePrefix ?? null
```

Rust: the defaults JSON at `kernel.rs:2284` becomes
`{"identity":null,"scope":null,"sync":null,"annotationNamePrefix":null,"accent":"#3858e9","page":{...}}`
(same key order as `VIEWER_DEFAULTS`, since `getSettings()` is printed in vectors), and
`whole: vec!["identity".into(), "sync".into()]` at `kernel.rs:2287`.

The `sync` member in the JSON store: plain orders are `"client"`, `"server"`, `null`. A connection
is a handle, following the plugin precedent (`crates/plugins/i18n/src/settings.rs`):
`{"order":"client","$syncConnection":n}` into a `SyncConnectionTable` owned by `Inner`, keyed by
`Rc::ptr_eq` of the `SyncConnect`. The same connection then reads back as the same JSON, so
`changedKeys` stays empty for it, as `Object.is` decides in TS (test
`viewer-sync-settings.test.ts:154`). Release with `named_handles("$syncConnection")` after each
`update_settings`/`reset_settings`. Proposed API:

```rust
impl Kernel {
    /// `updateSettings({ sync })` with a typed value: registers a connection's handle.
    pub fn set_viewer_sync(&self, sync: ViewerSync);
    /// `getSettings().sync`, typed.
    pub fn viewer_sync(&self) -> ViewerSync;
}
```

plus `KernelOptions.sync_connection_of: Option<Rc<dyn Fn(&Value) -> Option<SyncConnection>>>` so a
host that stores connections its own way (the browser's `{order, connect:{$fn}}`, section 5) can
turn its JSON into a connection at open. Cost: two code paths for one setting. The alternative,
a typed `RefCell<ViewerSync>` beside the JSON store, breaks `getSettings()`/`onSettingsChanged`
parity (`changedKeys: ['sync']` in `viewer-sync-settings.test.ts:165`), so I would not take it.

`syncAtOpen` (`sync-connection.ts:117-123`) only matters for a follower whose `connect` is a
getter. A Rust `SyncConnection` is immutable, so `session.sync = sync_of(own)` is already "read
once at open". Keep a `fn sync_at_open(..)` hook anyway for the browser (section 5), where the
connect behind a stable handle can change.

### 2.4 `packages/core/main/src/changes.ts` (+32) → `crates/epdf-kernel/src/changes.rs`

TS:

```ts
forPlugin(capability: string, flushing?: () => boolean): ChangeQueue;   // :255 (was forPlugin(capability))
stopInput(): void;     // :259 "The tab has gone. No new typing or groups while the plugins finish their queued writes."
finish(): Promise<void>; // :261 "The plugins finished. Wait for the last writes they sent and accept no more."
let phase: 'open' | 'flushing' | 'waiting' | 'closed' = 'open';   // :311 replaces `closed`
const assertOpen = (capability, allowFlush = false) => { if (phase === 'open' || (allowFlush && phase === 'flushing')) return; throw new PluginError('instance-closed', capability, 'the document closed'); }; // :321-324
stage(change) { assertOpen(capability, flushing?.()); ... }     // :484
hold(...) { assertOpen(capability); ... }                        // :547, no flush allowance
open = () => !cancelled && (entry === null ? phase === 'open' : entry.held && !entry.answered); // :552
group(...) { assertOpen(capability); ... }                       // :594, no flush allowance
stopInput() { phase = 'flushing'; }                              // :644-646
finish() { phase = 'waiting'; sendHolds(); return whenSettled(); } // :647-651
close() { if (phase === 'closed') return; phase = 'closed'; ... } // :652-654
```

Rust (`changes.rs`):

- `Inner.closed: Cell<bool>` (`changes.rs:144`) → `phase: Cell<QueuePhase>` with `enum QueuePhase { Open, Flushing, Waiting, Closed }`.
- `DocumentChanges::for_plugin(&self, capability: &str)` (`changes.rs:182`) → `for_plugin(&self, capability: &str, flushing: Option<Rc<dyn Fn() -> bool>>)`; `ChangeQueue` gets a `flushing` field.
- `ChangeQueue::assert_open` (`changes.rs:369-380`) → `assert_open(&self, allow_flush: bool)`; `stage` (`changes.rs:385-386`) passes `self.flushing.as_ref().is_some_and(|f| f())`; `hold` (`changes.rs:438-439`) and `group` (`changes.rs:451-456`) pass `false`.
- `HeldChange::open` (`changes.rs:524-528`) → `!cancelled && match entry { None => phase == Open, Some(e) => e.held() && !answered }`. This lets an existing held entry stay open through `Flushing`/`Waiting`, and a new hold (`entry == None`) close at once (test `sync-connection.test.ts:618`: `empty.open` is false).
- New `pub fn stop_input(&self)` and `pub fn finish(&self) -> Promise<()>` (`send_holds(); when_settled()`), next to `settle` (`changes.rs:339-342`).
- `close` (`changes.rs:343-361`) checks `phase == Closed`.

### 2.5 `packages/core/main/src/context.ts` (+17) → `crates/epdf-kernel/src/plugin.rs`

TS: `let runningFlushes = 0;` per plugin context (`context.ts:210`); `ctx.changes` is
`session.changes.forPlugin(plugin.id, () => runningFlushes > 0)` (`context.ts:394`); `onSettle`
registers a wrapper (`context.ts:411-421`):

```ts
// Only a plugin still finishing its own edits may stage writes after the tab leaves.
const run: SettleFlush = async (signal) => {
  runningFlushes++;
  try { const pending = flush(signal); if (pending) await pending; }
  finally { runningFlushes--; }
};
session.settleFlushes.add(run);
scope.defer(() => { session.settleFlushes.delete(run); });
```

Rust: `on_settle` and `changes` are on `ControllerContext` (`plugin.rs:828-836`, `plugin.rs:861-867`),
whose per-instance state is `ControllerInner` (`plugin.rs:492-508`). Add
`running_flushes: Rc<Cell<u32>>` to `ControllerInner`; `changes()` passes
`Some(Rc::new(move || running.get() > 0))`; `on_settle` wraps `flush` in a `SettleFlush` that
increments, calls, and decrements when the returned promise settles (and at once on `Ok(None)` or
`Err`). Rust `changes()` builds a fresh `ChangeQueue` per call (TS caches one per context); that is
fine as long as every queue of the instance shares the counter.

### 2.6 `packages/core/main/src/settle.ts` (+9) → `crates/epdf-kernel/src/settle.rs`

TS: `settle(flushes, signals, report, finish?: () => Promise<void>)` (`settle.ts:22-27`); inside the
work, after reporting flush failures: `if (finish && !stop.signal.aborted) await finish();`
(`settle.ts:41`). Doc: "At close, `finish` waits for any writes the flushes started under the same
deadline."

Rust: `pub fn settle(flushes: Vec<SettleFlush>, signals: Vec<AbortSignal>, report: Report, finish: Option<Rc<dyn Fn() -> Promise<()>>>) -> Promise<()>` (`settle.rs:22`); in the `work` spawn after `report(&error)` (`settle.rs:49-51`): `if let Some(finish) = finish && !stop.aborted() { finish().await?; }`. Update the two callers (`settle_session` `kernel.rs:1103`, the unit test `settle.rs:121`) to pass `None`.

### 2.7 `packages/core/main/src/types.ts` (+25) → `kernel.rs:90-111` `OpenOptions`

TS (`types.ts:756-765`):

```ts
export type OpenDocumentOptions = Omit<OpenOptions, 'sync'> & {
  /** ... Left out, the document takes the viewer's `sync` (`kernel.getSettings().sync`); `null` for none,
   * even when the viewer has one. The local engine only. A document opened with it finishes the edits
   * already made before it closes. */
  readonly sync?: ViewerSync;
  readonly activate?: boolean;
  readonly name?: string;
  ...
};
```

`onSettle` doc (`types.ts:551-560`) now says flushes also run "before a document that tracks
annotation records closes"; port the wording into `ControllerContext::on_settle`'s doc comment.

Rust: add `pub sync: Option<ViewerSync>` to `OpenOptions` (`None` = left out, `Some(ViewerSync::Off)` = `null`). `OpenOptions::from_json` (`kernel.rs:99-111`) removes `sync` from `engine`: a string or `null` becomes `Some(Order|Off)`; an object is left for the host's converter (the harness, section 5), since the kernel crate does not know `$fn`. `Recorded` (`kernel.rs:195`) keeps `OpenOptions`, so `retry` reopens with `sync_of` evaluated again against the viewer's current setting (test `viewer-sync-settings.test.ts:197`).

### 2.8 `packages/core/main/src/index.ts` (+9)

Exports `clientSync, createSyncFollower, serverSync` and the six types (`index.ts:45-53`). Rust:
`pub mod sync_connection;` in `lib.rs:18-50` and re-export `SyncConnection, SyncOrder, ViewerSync, client_sync, server_sync` from `lib.rs:55-61`.

### 2.9 `CHANGELOG.md` (3.8.0)

States the contract in one place (`packages/core/main/CHANGELOG.md`, 3.8.0 entry): "The viewer gives
pending edits and the connection's handlers up to 10 seconds in all to finish before it closes the
engine document. A handler that fails is reported to the kernel's `report` with the document's id."
Also `docs/conventions/state-and-sync.md` (+8) arrives by merge; read it for the settle rule.

---

## 3. Tests

### 3.1 `packages/core/main/test/sync-connection.test.ts` (new, 1056 lines) → new `crates/epdf-kernel/tests/sync_connection.rs`

Helpers to port first (`sync-connection.test.ts:26-136`): `syncedDocument(id, order)` (a local handle with `sync`, a `write()` that calls every change handler, a `hint()` that calls every pending handler, `listening()`, a `close` spy, an `apply` that rejects with `refusal`), `holderPlugin(log, finish)` (a document plugin whose `create` logs `'plugin created'`, registers `onSettle` logging `'plugin finishes'` then awaiting `finish`, and a cleanup logging `'plugin torn down'`), `deferred()`, `tick()`, `boot(handles, plugins, clock)` with `report` collecting into `reported`, `linesOf(reported)` as `code: message`. In Rust: a stub `DocumentHandle` with `is_local() -> true`, `sync_order()`, `on_sync_change`/`on_sync_pending` keeping `Rc` handlers in a `RefCell<Vec<_>>` de-duplicated by `Rc::ptr_eq`, and `call("sync.snapshot" | "sync.apply" | "close" ...)`; `Kernel::new_with_clock` with `TimerClock` and `rt::advance` for the 10 s cases (`while_open.rs` is the template).

describe `initial annotation sync`:
- `keeps the tab loading and its plugins unavailable until the initial changes arrive` (`:139`)
- `delivers the first edit to a %s handler registered after an await` (`:174`, each of `client`, `server`)
- `rejects an invalid JavaScript callback result during open` (`:208`) TS-only in the kernel; port to the browser bridge (section 5)
- `keeps the other tab responsive while a server connection waits after a burst` (`:224`)
- `rolls back an initial sync failure and starts a fresh connection on retry` (`:257`)
- `cancels a server connection even if setup finishes while close is in progress` (`:290`)
- `ignores a late setup failure after a new document takes the same id` (`:323`)
- `does not restore an error tab if close wins during cleanup of a failed sync` (`:350`)
- `cancels a stalled initial sync on %s` (`:374`, each of `close`, `destroy`, `abort`)

describe `a document opened with a sync connection`:
- `connects once, with its id and its doc.sync, before its plugins are created` (`:414`)
- `hands each local write to the handler connect subscribed` (`:428`)
- `answers with the engine's own values and errors` (`:443`)
- `gives a server-order document the server members` (`:456`)
- `connects each document, and connects again when one is opened again` (`:473`)
- `connects a locked document once it is unlocked` (`:488`)
- `fails the open once when connect %s` (`:520`, each of `throws`, `rejects`)
- `reports a handler that throws or rejects, with the document, and tells the engine nothing` (`:537`)
- `counts a handler added twice as one, as the engine does` (`:561`)
- `stops a handler with the function onChange returned` (`:577`)
- `opens a document of an engine without doc.sync, and does not connect it` (`:593`)
- ``takes the plain order as before, and `null` for none`` (`:606`)

describe `closing a document with annotation sync`:
- `withdraws the tab during %s while finishing earlier edits` (`:618`, each of `close`, `destroy`)
- `finishes the edits its plugins hold while the document is still there, then closes` (`:692`)
- `waits for what a handler returned, after the tab left, before the cleanup` (`:722`)
- `lets the cleanup read the document a last time` (`:754`)
- `stops every handler still listening` (`:770`)
- `waits for a pending handler of a server-order document too` (`:783`)
- `stops waiting for a handler after 10 seconds, reports it, and still cleans up` (`:810`) expects exactly `['operation-failed: "d" closed while a sync handler was still running']`; advance 9 999 ms then 1 ms
- `stops waiting for edits after 10 seconds, reports it, and closes` (`:841`) expects `['operation-failed: "d" closed before its edits were finished']`
- `gives the whole close 10 seconds, not each wait` (`:863`) advance 6 000 then 4 000
- `runs a cleanup that connect returns after the close` (`:890`)
- `stops waiting for a cleanup after 10 seconds, reports it, and closes` (`:912`) expects `['operation-failed: "d" closed while its sync cleanup was still running']`
- `reports a cleanup that fails, and closes` (`:930`) expects `['operation-failed: the sync cleanup of "d" failed']`
- `shares the close with a listener that closes the document as its tab leaves` (`:945`) exercises the closing-first change in `close_session`
- `cleans up once when the document is closed twice` (`:966`)
- `finishes the edits of a document opened with the plain order` (`:977`)
- `finishes the edits of every synced document before the kernel is destroyed` (`:989`) expects `['plugin finishes','workspace open: true','handler','plugin torn down','workspace torn down']`

describe `closing a document without annotation sync`:
- `takes the tab away at once and asks no plugin to finish` (`:1027`)
- `closes a local document that tracks nothing in the same way` (`:1040`)

Exact log orders to assert (copy them):
- `:692`: `['plugin finishes', 'listed: 1', 'handler', 'plugin torn down', 'cleanup', 'engine closes']`
- `:722`: after one tick `['plugin finishes', 'send starts', 'plugin torn down']`; then `['send done', 'abort', 'cleanup', 'engine closes']`
- `:754`: `['snapshot: true', 'engine closes']`
- `:414`: `['connect d client', 'plugin created']`
- `:473`: `['a', 'b', 'a']`

### 3.2 `packages/core/main/test/viewer-sync-settings.test.ts` (new, 416 lines) → new `crates/epdf-kernel/tests/viewer_sync_settings.rs`

Helper `boot(settings, handles)` records each `engine.open` options object (`:31-44`); Rust: an
`Engine` stub that pushes `options` into a `RefCell<Vec<Value>>`, and `Kernel::new_with_viewer_settings(.., Some(json))`.
Compare engine options as `Value` with key order (stricter than `toEqual`, and what the vectors need).

describe ``the viewer's sync``:
- `is none when the app gives none, and the engine is told nothing` (`:47`)
- `opens every document that names no sync of its own` (`:57`)
- ``is replaced by a document's own, and turned off by a document's null`` (`:66`)
- `connects every document it opens, each with its own id` (`:75`)
- ``leaves a document with a connection of its own, or with null, to that document's choice`` (`:92`)
- `reaches the documents opened after a change; open ones keep their connection` (`:105`)
- `is replaced whole: a connection, an order or none, never a mix of two` (`:142`)
- `changes when the connection is another one, and not when it is the same one` (`:154`) asserts `changedKeys == ['sync']`
- `connects a locked document with the sync it was opened with, whatever the viewer has by then` (`:168`)
- `opens a failed document again with the sync the viewer has then` (`:197`)

describe `a connection`:
- `gives a client connection the client view, and a server connection the server view` (`:210`) compile-time only (`@ts-expect-error`). TS-only; the Rust `SyncView` enum enforces it. Optional `compile_fail` doctest on `sync_connection.rs`.

describe `a sync that follows a prop` (all exercise `createSyncFollower`):
- `answers with one connection for every connection of an order` (`:226`) TS-only
- `passes an order alone, null and a prop left out through` (`:239`) TS-only
- `connects a document with the connect given as it started to open, whatever came while it opened` (`:248`) port the kernel half: engine options `{identity:{userId:'alice'}, sync:'client'}` from the settings at open start, and the first connect called. In Rust model the follower with a `ViewerSync::Connection` whose `connect` reads a `RefCell`, and the kernel's `sync_at_open` hook
- `connects a locked document with the connect given as it started to open` (`:283`) same treatment
- `connects a document with the latest connect given, and returns its cleanup` (`:313`) browser bridge test (section 5), TS-only in the kernel
- `changes the setting when the order changes, or the prop becomes an order or none` (`:336`) TS-only (follower), but the kernel half (3 `changedKeys` events) is cheap to keep
- ``keeps each order's latest connect of its own`` (`:349`) TS-only

describe ``the viewer's annotation name prefix``:
- `is none when the app gives none, and the engine is told nothing` (`:368`)
- ``opens every document, unless it has its own, which replaces the viewer's`` (`:377`)
- `reaches the documents opened after a change` (`:389`)

describe `viewerSettingsOf()`:
- `takes sync and the name prefix as given, and none when they are left out` (`:402`) TS-only helper; the Rust counterpart is the default JSON, pin it with one assertion on `Kernel::get_settings()` key order.

### 3.3 Other changed `packages/core/main` tests

`packages/core/main/test/settings.test.ts:175-178`, describe `viewerSettingsOf`, test `takes what is given, and fills in the page side left out`: adds `sync: null, annotationNamePrefix: null` to the expected object. TS-only helper; covered by the default-JSON assertion above. No other `packages/core/main/test` file changed.

### 3.4 Vectors

`tooling/plugin-conformance/src/suites/kernel.ts` does not exercise sync, and its fake engine
(`tooling/plugin-conformance/src/fake-engine.ts`) has no `doc.sync`. Two effects still reach the
vectors after the merge, without any new case:

1. `getSettings()` gains `sync` and `annotationNamePrefix` (any case that prints the viewer settings).
2. Every close resolves two turns later (`closeSession` now resolves a fresh promise with `disposeSession`'s), so `turns.json` and close-ordering cases in `lifecycle.json` can move.

Order: merge, run `pnpm --filter <conformance package> vectors` in the container, diff the kernel
vectors, port until `cargo test -p plugin-conformance --test kernel` passes. Update the case
counts in `crates/epdf-kernel/README.md:4-5` if they change. Adding sync cases to the suite means
extending the fork-owned fake engine with `doc.sync`; I would not, since the hand-ported tests in
3.1 and 3.2 already pin the behaviour and the fake would be a second stub to keep honest.

---

## 4. `epdf-viewer-host` (native: Swift, Kotlin, .NET)

How options reach the kernel today:

- All three wrappers call the uniffi `ViewerHost`: Swift `PDFViewer.open(..., sync: Bool = false, annotationNamePrefix: String? = nil)` (`platforms/apple/EmbedPDF/Sources/EmbedPDF/PDFViewer.swift:117-141`), Kotlin `PdfViewer.open(..., sync: Boolean = false, annotationNamePrefix: String? = null)` (`platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/PdfViewer.kt:198-237`), .NET `OpenDocumentOptions.Sync`/`AnnotationNamePrefix` → `ToFfi()` (`platforms/dotnet/EmbedPDF.Viewer/PdfViewer.Documents.cs:22-37`).
- `OpenDocumentOptions { name, password, activate, sync: bool, annotation_name_prefix }` (`crates/epdf-viewer-host/src/api.rs:140-165`) → `engine_options(password, sync, prefix)` (`crates/epdf-viewer-host/src/api.rs:170-186`) → `epdf_kernel::OpenOptions { name, activate, engine }` at `crates/epdf-viewer-host/src/lib.rs:263-273`, `crates/epdf-viewer-host/src/documents.rs:28-34` (layer) and `:53-59` (URL).
- Viewer-wide authority is fixed at creation and never goes through kernel settings: `ViewerConfig.scope` (`crates/epdf-viewer-host/src/api.rs:27-31`) goes to `NativeEngine::new(.., scope)` (`crates/epdf-viewer-host/src/native_engine.rs:114`). The kernel is built with `Kernel::new_with_clock` and no registered settings (`crates/epdf-viewer-host/src/session.rs:214`). The native `ViewerSettings` record carries only `accent`, `page_background`, `page_shadow` (`crates/epdf-viewer-host/src/api.rs:387-395`), and `viewer_settings`' doc says "Engine scope is fixed when this host is created" (`crates/epdf-viewer-host/src/documents.rs:254`).
- Sync listeners: `subscribe_sync(document_id, Arc<dyn SyncChangeListener>)` registers directly on the engine handle (`crates/epdf-viewer-host/src/sync.rs:643-700`), outside any kernel lifecycle. `SyncChangeListener::on_change` returns nothing (`crates/epdf-viewer-host/src/sync.rs:201-208`), so the kernel has nothing to wait for at close.

What has to change, smallest first:

1. Required by the engine change alone: `engine_options` must send `"sync": "client"` instead of `true` (`crates/epdf-viewer-host/src/api.rs:179-181`), or better pass `OpenOptions.sync = Some(ViewerSync::Order(Client))` and let the kernel write the engine option. Otherwise the native engine stops opening with sync once it reads the new string form.
2. Finishing edits on close comes for free once the kernel has it, for any document opened with sync, since `tracks_sync` keys on the handle. Native closes of synced documents will then wait up to 10 s for plugin flushes. That changes `close_document` timing for every wrapper; their close tests (`platforms/*/.../SyncTests.*`) should be run.
3. `sync` as an order, not a bool: `OpenDocumentOptions.sync: bool` → `sync: Option<SyncOrderChoice>` (`uniffi::Enum { Client, Server, Off }`, `None` = the viewer's). Breaking for all three wrappers. Server order is only meaningful once the native engine has it (section 0).
4. A viewer default: `ViewerConfig.sync: Option<SyncOrderChoice>` and `ViewerConfig.annotation_name_prefix: Option<String>`, passed as registered kernel settings (switch `session.rs:214` to `Kernel::new_with_clock_and_settings(.., Some(json!({"sync": .., "annotationNamePrefix": ..})))`). Fixed at creation like `scope`; the `ViewerSettingsPatch` stays presentation-only unless you decide otherwise.
5. A per-document connect callback, following the `DocumentFetcher` pattern (`crates/epdf-viewer-host/src/fetch.rs:13-51`: foreign trait, completion object answerable from any thread, cancellation object):

   ```rust
   #[uniffi::export(with_foreign)]
   pub trait SyncConnector: Send + Sync {
       /// Connect `document_id` (opened in `order`) to your transport. The document stays loading
       /// until `completion` is answered. Return an object that cancels setup; it is called when
       /// the document closes or its open is cancelled before you answer.
       fn connect(&self, document_id: String, order: SyncOrderChoice,
                  completion: Arc<SyncConnectCompletion>) -> Arc<dyn SyncConnectCancellation>;
   }
   #[uniffi::export(with_foreign)]
   pub trait SyncCleanup: Send + Sync { fn cleanup(&self, completion: Arc<SyncCleanupCompletion>); }
   // SyncConnectCompletion::{finish(cleanup: Option<Arc<dyn SyncCleanup>>), fail_with(HostFailure)}
   ```

   carried as `OpenDocumentOptions.sync_connector: Option<Arc<dyn SyncConnector>>` and/or `ViewerConfig.sync_connector`. The host adapts it to a kernel `SyncConnection` whose `connect` returns `Connected::Later(promise)` settled by the completion (a `ForeignSettle`, as `DocumentFetchCompletion` uses), and whose `SyncDocument.signal` abort calls the cancellation.
6. Sends the close waits for: the kernel waits only for promises returned by handlers registered through the connection's view. For native that means a listener registered inside `connect` with a way to say "this send finished", for example `SyncChangeListener::on_change(change, done: Arc<SyncSendCompletion>)` on a new `subscribe_sync_for_connection(connection_token, listener)`. Without it, native closes finish edits and run cleanup but do not wait for in-flight sends. That is a reasonable first cut; name it as a known gap.

Rust tests: `crates/epdf-viewer-host/tests/sync.rs` (existing) for the order option and close-finishes-edits; a new block there for the connector (connect called once, open waits, failure fails the open with `operation-failed` / `initial sync of "<id>" failed`, cleanup after close). Swift, Kotlin and .NET wrapper changes are a separate slice: Swift and its tests on the host (Xcode), Kotlin and .NET in their containers per `docs/conventions/agent-workflow.md`.

---

## 5. Framework and viewer packages, and the Rust browser bundle

### What arrives by merge (all TS, merge as-is)

- `packages/framework/react/src/runtime.tsx` (+61): `ViewerProps.sync?: ViewerSync`, `annotationNamePrefix?: string | null`; `const [followSync] = useState(createSyncFollower)`; settings, `onReady` and `fetch` refs now published in a layout effect (`useBrowserLayoutEffect`), which also calls `liveKernel?.updateSettings(latestSettings.current)` every commit; `latestSettings` starts at `VIEWER_DEFAULTS`.
- `packages/framework/vue/src/runtime/Viewer.vue` (+30), `packages/framework/svelte/src/runtime/{Viewer.svelte,props.ts}` (+28, +16), `packages/framework/angular/runtime/src/config.ts` (+15): the same two props. `packages/framework/web`: version only.
- `packages/viewer/chrome/src/viewer.tsx` (+18): `ViewerCustomization.sync`, `annotationNamePrefix` passed to `<Viewer>`; `packages/viewer/chrome/src/index.ts` (+10) re-exports `clientSync`, `serverSync` and the types from `@embedpdf/react/runtime`.
- `packages/viewer/main/src/kernel/config.ts` (+81): `DocumentEntry` now `extends Omit<InitialDocument, 'source'>` and gains `id?: string`; `'sync'` is a live config key; `initialDocumentsOf(entries, sourceOf, warn)` keeps given ids, warns on duplicates, and a duplicate opens as a `conflict` error tab (`two documents have the id "<id>": each needs its own`).
- `packages/viewer/main/src/kernel/element.ts` (+68): `.sync` property, `#followSync = createSyncFollower()`, a new `src` opens in a microtask after the other changes of the task (`#showSrcSoon`).
- `packages/viewer/main/src/kernel/index.ts` (+12): re-exports `clientSync`, `serverSync` and types from `@embedpdf/viewer-chrome`.
- `packages/viewer/{angular,react,svelte,vue}`: `sync` prop wiring and live-props tests.

### What the Rust browser bundle uses

`packages/rust-viewer-bundle` builds the snippet door (`packages/rust-viewer-bundle/src/index.ts:16`, `../../viewer/main/src/doors/snippet`) with `@embedpdf/core` and `@embedpdf/plugin-*` resolved to `packages/core-wasm/src/redirect/*.ts` (`packages/rust-viewer-bundle/vite.config.ts:35-53`). `redirect/core.ts` is `export * from '@embedpdf/core'` plus the Rust `createKernel` (`packages/core-wasm/src/redirect/core.ts:1-3`). So the bundle picks up `element.ts`, `config.ts`, `viewer-chrome`, the React runtime (under Preact) and `clientSync`/`serverSync`/`createSyncFollower` unchanged from TS, and every `kernel.updateSettings` and `documents.open`/`openAll` goes to the Rust kernel through `core-wasm`.

What breaks or must be built there:

1. Settings encoding. `core-wasm` sends settings as JSON (`carriedSettings` + `wire.encode`, `packages/core-wasm/src/kernel.ts:225-226`, `:310-318`; `packages/core-wasm/src/rehydrate.ts:256-272`). A connection encodes as `{order, connect: {$fn: 'js:<id>'}}`. The follower's object has a getter `connect` (`sync-connection.ts:87-98`) that the encoder reads at encode time, so an inline `clientSync(...)` gives a new function, a new `$fn` id, a JSON change and a `settingsChanged` at every render. React's runtime calls `updateSettings` in a layout effect on every commit, and a settings change notifies subscribers, so this can loop renders. It also breaks upstream's own React test `take a sync written inline: the same setting at every render, and the latest connect for a document` (`packages/framework/react/test/use-documents.test.tsx`, added in this range) if run against the Rust kernel. Fix in `core-wasm`: encode a connection object by identity, a `WeakMap<object, Fn>` from connection object to one stable "pin" function, sent as `{order, pin: {$fn}}`. The pin returns `connection.connect` when called. The Rust kernel calls the pin once at open start (the `sync_at_open` hook, which is `syncAtOpen`) and keeps the returned callback for that document.
2. Open options. `openOptions`/`initialDocument` in `packages/core-wasm/src/rehydrate.ts:217-241` copy own members; a per-document `sync` crosses the same way. On the Rust side the documents adapter (`crates/plugin-conformance/src/scenario.rs:161-191`, which `epdf-web` uses for `documents`) builds `OpenOptions::from_json`; extend it to turn an object `sync` into `ViewerSync::Connection` through `h.callback`, as `open_source` does for thunks (`crates/plugin-conformance/src/scenario.rs:128-141`). The TypeError check from `sync-connection.ts:268-270` (`'A sync connection must return a cleanup function or nothing'`) belongs here, on the `Answer` of the connect callback, with the error named `TypeError` (port `rejects an invalid JavaScript callback result during open` as a `packages/core-wasm/test` case).
3. The `sync` view a JS `connect` receives. The Rust kernel calls connect with `{id, signal: {$signal}, ...}`; it cannot hand a live view across JSON. The JS side of the pin/connect wrapper must build `SyncDocument` itself: `id`, an `AbortSignal` mirrored from the Rust signal, and a view whose `snapshot/keyOf/refOf/apply` call `wire.rust.sync_call` (`crates/epdf-web/src/exports.rs:762-781`) and whose `onChange`/`onPending` register through a new export that goes through the Rust connection's watched view, so a handler's returned promise lands in Rust's `running` set and close waits for it. Today `sync_on_change` (`crates/epdf-web/src/exports.rs:789-810`) calls `on_sync_change` on the raw handle and drops the listener's return value; it bypasses the connection. Cost: one new export and a JS view of about the size of `packages/core-wasm/src/sync.ts`.
4. Server order through the bridge needs `onPending`, `pending`, `answer`, `recovery` on the bridge engine (`crates/epdf-web/src/engine.rs`, `DocumentHandle` impl around `:463`), after section 0.
5. The bundle's public surface. `packages/rust-viewer-bundle/src/index.ts` exports only `createViewer`, `initKernel`, `buildInfo`, `kernelCounts`, so an app of the tarball cannot call `clientSync`. Add `export { clientSync, serverSync } from '@embedpdf/core'` and the types to the hand-written `packages/rust-viewer-bundle/types/index.d.ts` (its `DocumentEntry` has an index signature, so `sync` and `id` on an entry already type-check loosely; `CreateViewerOptions` needs `sync?` and `annotationNamePrefix?` spelled out). Bump `version` in `packages/rust-viewer-bundle/package.json` before packing.

Checks, all in the container: `pnpm --filter @embedpdf/core-wasm build:wasm`, then `packages/core-wasm` vitest. Existing homes for new cases: `packages/core-wasm/test/open-options.test.ts` (viewer `sync`/`annotationNamePrefix` merged into engine options, both kernels), `packages/core-wasm/test/document-sync.test.ts` (connect, close waits, cleanup), and `packages/core-wasm/test/support/both-kernels.ts` for answers compared with upstream's kernel. Then build the bundle (`pnpm --filter @mfb/embedpdf-rust-viewer build:all`) and drive `examples/rust-kernel-eval` with an inline `sync` prop to confirm there is no render loop.

---

## 6. Port order, and what stays TS-only

Order (each step leaves `cargo test -p epdf-kernel` green):

1. Merge upstream. TS packages arrive unchanged; nothing in Rust compiles differently yet.
2. Engine catch-up items from section 0 (`sync_order`, server members, string `sync` option, handler de-duplication). Without them, stub them on `DocumentHandle` with defaults and test the kernel against stub handles.
3. `settings`: defaults JSON and `whole` (`kernel.rs:2283-2288`); `engine_options` merge for `annotationNamePrefix` and plain-order `sync` (`kernel.rs:1889-1898`); `OpenOptions.sync`. Tests: `viewer_sync_settings.rs` cases that use only orders and prefixes (`:47`, `:57`, `:66`, `:197`, `:368`, `:377`, `:389`).
4. `changes.rs` phases, `stop_input`, `finish`; `plugin.rs` running-flush counter; `settle.rs` `finish`. Unit tests in `changes.rs` and `settle.rs` for the phase rules.
5. `sync_connection.rs`: types, `connect_sync`, `end`, `before`.
6. `kernel.rs`: `Session` fields, `close_wait_of`, `finish_edits`, the closing-first `close_session` + `dispose_session`, `bring_up` phase and connect block, the four new checkpoints, `destroy`'s finish pass, `sync_of`, `sync_at_open`, the connection handle table. Tests: all of `sync_connection.rs` (3.1) and the rest of `viewer_sync_settings.rs` (3.2).
7. Regenerate kernel vectors and make the replay pass (3.4).
8. `epdf-viewer-host` (section 4), then the wrappers.
9. `core-wasm`, the documents adapter, `epdf-web` exports, and the bundle (section 5).

Steps 3 and 4 are independent of each other; 5 needs 0's trait members; 6 needs 3 to 5.

TS-only, with the reason:

- `createSyncFollower` (`sync-connection.ts:84-109`): exists because a framework prop is a new object at every render. Native has no props; the browser bundle uses the TS one. The Rust side only needs `sync_at_open` and the handle table so a follower is no change.
- The TypeError for a non-function connect result (`sync-connection.ts:268-270`): a Rust `SyncConnect` cannot return one. It reappears at the JS bridge (section 5, item 2).
- `hasClientOrder`/`hasServerOrder` (`sync-connection.ts:138-143`): type guards for JavaScript checked with `strict` off.
- `viewerSettingsOf` and the `settings.test.ts` change: a framework helper; the Rust counterpart is the defaults JSON.
- describe `a connection` in `viewer-sync-settings.test.ts:209`: compile-time checks; the Rust enum gives the same split.
- All framework and viewer package changes (section 5): they run on whichever kernel `@embedpdf/core` resolves to; only the bridge work above is Rust-side.

Open decisions for you:

- Handle-table representation for connections in the JSON settings store (section 2.3) versus a typed field beside it. I recommend the table; it costs a table and a release pass per update, as i18n already pays.
- Whether native gets server order and a connector now, or only the order string plus close-finishes-edits (section 4, items 1 to 2) with the connector as a follow-up slice.
- Whether the browser bridge waits for JS handler promises at close (section 5, item 3), or ships first with connect and cleanup only.
