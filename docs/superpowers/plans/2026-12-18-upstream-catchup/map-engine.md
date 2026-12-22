# Engine-layer port map: upstream 5c27704b47..57832c36e4 onto fork 707d4d9c9c

Scope: the engine layer only (services, main, core engine contract, wire protocol, conformance). The pure record logic in `packages/engine/core/src/sync/*` (checkpoint.ts, storage.ts types, answer.ts, plan.ts, state.ts, codec.ts, recordChecks.ts, `planSyncCheckpoint`/`readSyncCheckpoint` in `engine-core/validation`) is mapped separately; this document names where the engine layer depends on it.

Every path:line below is either `U:` (upstream at 57832c36e4), `O:` (upstream at 5c27704b47) or `F:` (fork at 707d4d9c9c). Diffs were read with `git diff 5c27704b47 57832c36e4`.

## 0. The one architectural fact to hold on to

Upstream splits server order and offline storage across two threads, and the fork already mirrors that split:

| Upstream half | Upstream files | Fork equivalent |
|---|---|---|
| Worker (PDFium, synchronous, transactional) | `services/src/worker-host/WorkerHost.ts`, `services/src/features/sync/*`, `services/src/features/annotations/*`, `services/src/features/changes/*`, `services/src/shared/journaledMap.ts` | `crates/epdf-engine/src/host.rs` (the `WorkerHost` port, one `Host::call` per wire message) and `crates/epdf-engine/src/features/sync/*`, `features/changes/*`, `features/annotation/*` |
| Main thread (queue, handles, async, timers, storage) | `main/src/LocalEngine.ts`, `main/src/worker/WorkerQueue.ts`, `main/src/worker/StorageBinding.ts`, `main/src/worker/CheckpointWriter.ts`, `main/src/document/LocalDocumentSync.ts`, `LocalDocumentHandle.ts` | Native: `crates/epdf-viewer-host/src/native_engine.rs` (kernel `Engine` over `EngineWorker`, module doc `F:crates/epdf-viewer-host/src/native_engine.rs:1-15`) plus `crates/epdf-viewer-host/src/sync.rs` (uniffi `doc.sync`). Rust-only synchronous client for tests and Rust apps: `crates/epdf-engine/src/features/sync/client.rs`. Web: none, the web runs upstream's TS engine itself under the Rust kernel through `packages/core-wasm/src/engine-bridge.ts` (`F:packages/core-wasm/src/engine-bridge.ts:1-40`) |

Consequences:

1. Nothing in `crates/epdf-engine` ever calls `SyncStorage`. Upstream's worker never does either: the worker only (a) answers `recoveryBase` on open/unlock, (b) runs `sync.restore` with a checkpoint the main thread loaded, and (c) attaches `checkpoint` changes to each committed `resolve`. Storage calls, deadlines, retry and `SyncRecovery` live in the main-thread half. That keeps `epdf-engine` synchronous, which its own docs require (`F:crates/epdf-engine/src/dispatch.rs:88-91`, "Blocking by design: the host's async boundary is above this"; `F:crates/epdf-engine/src/host.rs:28-32`, "No threading, no queue, no cancellation plumbing").
2. On the web, the TS engine (`@embedpdf/engine`) is upstream code taken by the merge. `StorageBinding`, `CheckpointWriter`, `indexedDBSyncStorage`, the TS `WorkerQueue` changes, `LocalDocumentSync` all arrive by merge and need no port. Only the Rust kernel bridge (`crates/epdf-web/src/exports.rs`, `packages/core-wasm/src/sync.ts`, `engine-bridge.ts`, `crates/epdf-kernel/src/engine.rs` contract) needs new members to reach them.
3. Native needs both halves ported: worker half into `epdf-engine`, main half into `epdf-viewer-host` (native_engine.rs, sync.rs) on the kernel's single-threaded `Promise` runtime.

## 1. The existing Rust layout at F:707d4d9c9c

### 1.1 Files and main types

`crates/epdf-engine/src/features/sync/` (module doc `F:crates/epdf-engine/src/features/sync/mod.rs:1-7`):

| File | Lines | What it holds |
|---|---|---|
| `tracker.rs` | 1113 | `SyncTracker` (`F:…/sync/tracker.rs:303-326`): `paused`, `pause_on_commit`, `keys: RefCell<SyncKeys>`, `store: RefCell<SyncRecordStore>`, `bytes: RefCell<JournaledMap<String, Vec<u8>>>`, `pending: Option<SyncLocalWrite>`, `state_before_job: Option<(i64, i64, Option<SyncServerState>)>`, `sends_nothing`, `layer_sha256`, `layer: LayerHashSource`, `sync_session: String`, `watch`. Fns: `keep` :338, `start_over` :372, `forget` :381, `base` :400, `before_write` :451, `write_ended` :463, `key_of` :471, `ref_of` :483, `shown_as_another` :500, `journal_begin/keep/take_back` :514-539, `begin_job(sends_nothing)` :543, `require_new_base` :556, `end_job(kept)` :564, `begin_write` :600, `take_removed` :609, `note_change` :629, `take_local_write` :785, `apply` :794, `snapshot` :843, `carry_out` :864, `bytes_of` :925, `keep_waiting_bytes` :971. `SyncServices { fonts, clock, ids }` :328. `SyncLocalWrite { op_id, base, records, resources, settled }` :44. `SyncKeys` (ref_keys/key_refs JournaledMaps, gone) :79. |
| `record_store.rs` | 153 | `SyncRecordStore { state: SyncState, references: IndexMap<ResourceId,i64>, open, records_log, waiting_log, links_log, unconfirmed_log, references_log }` (`F:…/sync/record_store.rs:19-29`). Default builds `empty_sync_state(SyncOrdering::Peer)` :32-44. `get` :48, `records` :54, `waiting_resources` :63, `begin/keep/take_back` :68-86, `commit(plan)` :99, `count` :139. Uses `MapLog` per table, not `JournaledMap`. |
| `journal.rs` | 187 | `MapLog<K,V> { before: Vec<(K, Option<V>)>, noted }` :19 with `note`, `take_back`, `clear`; `JournaledMap<K,V>` :72 with `begin/keep/take_back/unnoted/get/contains_key/set/delete/clear/keys`. Header :1-9 says upstream shares one `MapJournal`, the fork keeps one log per map. No `changesOf` yet. |
| `session_view.rs` | 370 | `SessionView<'a>` :62 (the `SyncSessionView` port), `BoxCache` :24. `file_of` :363 returns `NotImplemented` ("the file's own state of an annotation is read for a server's answer, which this engine doesn't take"). |
| `write_plan.rs` | 436 | `write_sync_plan(WritePlanInput)` :89. `SyncWrite::Revert(_)` refused with `NotImplemented` at :195-200. `draft_of_record` :387, `attribution_of` :422. `WriteServices { fonts, clock, ids, watch }` :43. |
| `watch.rs` | 116 | `AnnotationWriteWatch { state: Rc<RefCell<WatchState>>, tracker: Weak<RefCell<SyncTracker>> }` :47; `popup_changed_note` :54, `minted` :60, `removing(owned, members)` :67, `shown_as_another` :107. No `changing` hook. |
| `pages_written_by.rs` | 128 | `pages_written_by(kind, body)`; `"sync.apply" => pages_of_records(request.get("records"))` :71; `pages_of_records` :91. |
| `client.rs` | 527 | Rust `doc.sync` over a `&mut Host`: `LocalSyncTable { handlers: Vec<(id, since, handler)>, next_handler, asked }` :62, `SyncAsk { number, sends_nothing }` :31, `LocalDocumentSync::new(doc_id, layer_name, sync: bool)` :127, `open_fields(ids)` :133, `on_change` :148, `call/call_with_cancel` :177-221, `key_of` :254, `ref_of` :266, `apply` :276, `snapshot` :344, `publish_remote` :421. |
| `read_page_keys.rs`, `probe.rs` (call-count feature) | | unchanged by this catch-up except as noted |

Session and host:

| File | What matters |
|---|---|
| `F:crates/epdf-engine/src/session/document.rs:344-385` | `set_annotation_name_prefix`, `sync_tracker()`, `sync_watch()`, `keep_sync(sync_session, layer)` (builds `SyncTracker::keep`). `unlock_parked` :672, `unlock_with(password, authority)` :693 (re-parks on a wrong password only). `commit_transaction` :1138. |
| `F:crates/epdf-engine/src/session/registry.rs:206` | `unlock_parked(key, password)`; `check_password_permissions` :473. |
| `F:crates/epdf-engine/src/features/changes/transaction.rs:81-135` | `run_change`: checks ledger, `in_transaction`, `sync.begin_write`, apply/undo, `sync.note_change`, then `ledger.keep_applied` at :125 or `keep_refused` at :130, both BEFORE the host commits (the host's outer transaction is open, so `in_transaction` :27-44 does not commit). This is the bug upstream's `stagedChanges` fixes. |
| `F:crates/epdf-engine/src/features/changes/ledger.rs:122-152` | `keep_applied(op_id, fingerprint, result, record)`, `keep_refused`. |
| `F:crates/epdf-engine/src/features/changes/annotations.rs:925-940` | `read_annotation` already reads one raw annotation (`resolve_annotation_index_raw` + `raw_annotation` + `read_record_json`), so upstream's `RawAnnotationReader.readOne` change for `readAnnotation` is already the fork's shape. `revert_annotation` :1184. Delete's watch call `watch.removing(owned, members)` :511-512. |
| `F:crates/epdf-engine/src/features/annotation/write/create.rs:1150` `create_batch`; `update.rs:212` `update_annotation`; `delete.rs:50` `promote_inline_annotations`; `reorder.rs:54,110,180` `read_page_stack`, `plan_reorder`, `apply_reorder`; `changes/popup_links.rs:48,66` `read_popup_link`, `restore_popup_link`; `update.rs:1257` `write_linked_open` (private); `pdfium/src/capture.rs:38,70,224,245` `export_annotations_raw`, `import_annotations_raw`, `export_dict_raw`, `import_dict_raw`; `pdfium/src/annot.rs:1105` `layer_birth_object_number`; `features/transfer/limits.rs:103` `manifest_bytes_of` | Every primitive `syncOriginal.ts` needs already exists. |

### 1.2 How open options flow to the tracker today

Native app surface to engine:

1. `OpenDocumentOptions.sync: bool` and `annotation_name_prefix: Option<String>` (`F:crates/epdf-viewer-host/src/api.rs:139-163`). `engine_options` (:167-183) writes `"sync": true` and `"annotationNamePrefix"` into the kernel's engine options.
2. `NativeEngine::open` (`F:crates/epdf-viewer-host/src/native_engine.rs:460-520`): `let sync = option("sync") == Some(Value::Bool(true))` (:475); if so `LocalDocumentSync::open_fields(&SystemIdSource)` makes `{ "session": <uuid> }` and the request gets `request["sync"] = session` (:500) and `request["annotationNamePrefix"]` (:502-504). The doc's `NativeDocumentState.sync` becomes `Some(NativeSync::default())`.
3. Host: `open_fat_memory` (`F:crates/epdf-engine/src/host.rs:3330-3376`) and `open_layer` (:3232-3285) call `SyncOpenRequest::parse(body)` (:4260-4288: reads `annotationNamePrefix` with `assert_annotation_name_prefix`, and `sync.session` only), then `keep_sync_on_open(key, sync, layer)` (:3290-3307): sets the prefix on the session; if locked, stores `SyncOpen { session, layer }` in `locked_sync` (:531-542); else `session.keep_sync(session, layer)`.
4. Unlock: `"document.checkPasswordPermissions"` arm (:1853-1876) calls `sessions.unlock_parked`, then `locked_sync.remove(&key)` → `keep_sync`, then `check_password_permissions(..mode..)` separately.

There is no `order`, no `recovery`, and `SyncOrdering::Peer` is hard-coded in `SyncRecordStore::default` (`F:…/sync/record_store.rs:34`).

### 1.3 How `doc.sync` calls dispatch (wire names)

Wire kinds and effects: `RequestEffect::of` (`F:crates/epdf-engine/src/host.rs:317-320`): `sync.apply` Write, `sync.keyOf` Read, `sync.refOf` Read, `sync.snapshot` Snapshot. `WRITE_KINDS` (:141-) includes `sync.apply`; `TRANSACTED_KINDS` (:4192-4225) ends with `sync.apply`. Page-space boundary: `WireKind::SyncApply/SyncKeyOf/SyncRefOf/SyncSnapshot` (`F:crates/epdf-engine/src/page_space/boundary.rs:169-172`, conversions :357, :597).

Arms in `Host::route_wire`: `sync.apply` (:2172-2225, base check inline at :2183-2195, then `tracker.apply`, then `written_in_page_space`, then `finish_write`), `sync.snapshot` (:2229-2244), `sync.keyOf` (:2248-2257), `sync.refOf` (:2258-2275).

Write pipeline in `route_job` (:805-848): `begin_write` (:878-924; opens the transaction and calls `sync.begin_job(sends_nothing)` at :903-913, where `sends_nothing` is `syncSendsNothing == true` or the session lacks `doc.annotate.read`/`doc.download`), `before_write` (:931-956; `tracker.before_write(pages_written_by(kind, body))`), arm, `end_write` (:958-986; commit, `sync.end_job(kept)`), `write_ended` (:989-997). `finish_write` (:2767-2815) is `finishMutation`: commits through `session::save::finish_mutation`, then `sync_write_of` (:3547-3565) turns `take_local_write()` into the `sync` facts and payloads. `finish_flatten` calls `require_new_base` at :2849-2851. `signatures.complete` calls `start_over` at :1438-1441.

Native client: `NativeDocument::call` routes `"sync.apply" | "sync.snapshot" | "sync.keyOf" | "sync.refOf"` to `sync_call` (`F:crates/epdf-viewer-host/src/native_engine.rs:1270-1272`, `sync_call` :1022-1070, `sync_apply_request` :1077-1125). The uniffi surface is `ViewerHost::sync_apply/sync_apply_snapshot/sync_snapshot/sync_key_of/sync_ref_of/subscribe_sync` (`F:crates/epdf-viewer-host/src/sync.rs:561-705`).

Web: `WasmKernel::sync_call(doc_id, member, args_json)` passes ANY member through the kernel's `DocumentHandle::call` (`F:crates/epdf-web/src/exports.rs:769-781`), which reaches `engine-bridge.ts` `call(docId, path, …)` on the TS handle. `sync_on_change` (:789-824) uses `DocumentHandle::on_sync_change`.

### 1.4 How async and callback things reach hosts today

- `onChange` native: `NativeSync { handlers: Vec<(id, since, Listener)>, next_handler, asked }` (`F:…/native_engine.rs:280-288`). `sync_ask` (:299-313) numbers each job and marks `syncSendsNothing`; `sync_send(doc, facts, number)` (:315-354) publishes `settled` via `publish_remote` then calls each handler with `number >= since`, catching panics. Reached from `settle` after the worker reply (`F:…/native_engine.rs:223-`). Registered by `on_sync_change` (:1350-1380).
- uniffi: `SyncChangeListener` foreign trait `on_change(change)` and `on_end()` (`F:crates/epdf-viewer-host/src/sync.rs:201-208`), wired in `subscribe_sync` (:645-705) with `Subscription::pending` and an `AbortSignal` that ends at the document's `closed` event.
- Kernel contract: `DocumentHandle::on_sync_change(listener: Rc<dyn Fn(&Value)>) -> Result<Unsubscribe, Error>` (`F:crates/epdf-kernel/src/engine.rs:255-267`), default `unsupported`.
- Host-supplied async code (the precedent for storage, see section 3): kernel `HostFetch::fetch(url, signal: AbortSignal) -> Promise<Rc<dyn FetchResponse>>` (`F:crates/epdf-kernel/src/fetch.rs:24-28`), bridged to the foreign `DocumentFetcher::fetch(url, completion: Arc<DocumentFetchCompletion>) -> Arc<dyn DocumentFetchCancellation>` (`F:crates/epdf-viewer-host/src/fetch.rs:15-31`) through `ForeignSettle` (`F:crates/epdf-ffi/src/foreign.rs:17-44`) in `NativeFetch` (`F:crates/epdf-viewer-host/src/fetch.rs:72-97`). Same pattern: `SignatureSigner::sign(message, completion: Arc<SignatureSignCompletion>)` (`F:crates/plugins/signature/src/ffi/ports.rs:70-82`) and `SignatureTransport::post(request, completion)` (`F:crates/plugins/signature/src/ffi/transport.rs:83-90`) over `HttpTransport` (`F:crates/plugins/signature-core/src/transport.rs:70`).

### 1.5 TS worker message to Rust dispatch

| TS (WorkerHost.run, U:services/src/worker-host/WorkerHost.ts) | Rust |
|---|---|
| `writtenSync.beforeWrite(pagesWrittenBy(msg))` U:WorkerHost.ts:~580 | `Host::before_write` F:host.rs:931-956 |
| `transacted.beginTransaction(msg.opId); sync.beginJob(sendsNothing, deliveryError)` | `Host::begin_write` F:host.rs:878-924 |
| `switch (msg.kind)` | `Host::route_wire` big match |
| `commitWrite` / `checkpoint = sync.checkpointChanges(); sync.endJob(true); this.resolve(msg, pack, checkpoint)` U:WorkerHost.ts:880-886 | `Host::end_write` F:host.rs:958-986 then `Reply::print` F:host.rs:93 |
| catch: abort transaction, `settleChange(transacted, error)`, `recovery-required` override U:WorkerHost.ts:890-904 | `end_write` Err branch F:host.rs:972-984, `Host::respond` F:host.rs:760-777 |
| `finishMutation` U:WorkerHost.ts:~3049 | `Host::finish_write` F:host.rs:2767 (plus `finish_flatten` :2827) |
| `recorded` (ledger) U:WorkerHost.ts:~1790-1815 | `features/changes/transaction.rs::run_change` F:…/transaction.rs:81-135 |
| envelope `{kind:'resolve', jobId, result, checkpoint?}` | `HostResponse { json: {"result", "error", "event"}, payloads }` F:host.rs:46-72; no `checkpoint` field yet |

### 1.6 Deadlines and timeouts today

`crates/epdf-engine` has none: `CancelToken` (`F:crates/epdf-engine/src/cancel.rs`) is cooperative only; `clock.rs` is time reading, not timers. The kernel has timers: `rt::set_timeout(delay, callback) -> TimerId` (`F:crates/epdf-kernel/src/rt.rs:208`), `rt::sleep(ms) -> Promise<()>` (:393), `Clock::after(ms, run) -> Cancel` (`F:crates/epdf-kernel/src/clock.rs:214`). The signature transport leaves `timeout_ms` to the host (`F:crates/plugins/signature/src/ffi/transport.rs:80-82`). Native jobs run FIFO on one `EngineWorker` client thread (`F:crates/epdf-viewer-host/src/engine_worker.rs:1-10`), so there is no `jobOrder` port and no reply timer.

### 1.7 Test structure

- `crates/epdf-engine/tests/sync_*.rs` (15 files at F): each is the port of one `packages/engine/main/test/sync-*.test.ts`, named in its module doc (`sync_acceptance` 18 tests, `sync_after_signature` 5, `sync_author` 21, `sync_bench` 2 gated by `EPDF_SYNC_BENCH=1`, `sync_exports` 1, `sync_keys_as_opened` 20, `sync_layer_file` 3, `sync_listener_timing` 7, `sync_opening` 1 (port of `opening.test.ts:38`), `sync_opt_in` 12, `sync_real_engines` 31 (seeded random, `SYNC_REAL_SEED`), `sync_rollback` 3, `sync_save_load` 2, `sync_undo` 12, `sync_write_transactions` 2). Shared helper `crates/epdf-engine/tests/common/sync_network.rs`: `Engine { host: Rc<RefCell<Host>> }`, `OpenOptions { sync: bool, user_id, display_name, scope, prefix }`, `as_user`, devices over `LocalDocumentSync` (port of `helpers/syncNetwork.ts`). Upstream's `vi.mock` counters become the `call-count` feature probe (`features/sync/probe.rs`); forced native failures become `DocumentSession::force_commit_failure` (see `sync_write_transactions.rs` header).
- In-crate unit tests: `crates/epdf-engine/src/features/sync/tests/record_store.rs` (port of `sync-record-store.test.ts`), `src/sync/tests/*` (core).
- `crates/epdf-viewer-host/src/sync.rs` `mod tests` (:708-1193): native wrapper behaviour (cancellation, origin, undelivered reporting) with `futures::executor::block_on`.
- `packages/core-wasm/test/document-sync.test.ts` (16 tests): `doc.sync` through the Rust kernel over the TS local engine (`createLocalEngine({ runtime: { prefer: 'wasm' } })`), via `documentSync` from `packages/core-wasm/src/sync.ts`. Vitest; runs in the dev container only.

## 2. Upstream file by file

Ordering inside each subsection follows dependency, not alphabet. "Core dep" names a symbol the core mapper must deliver first.

### 2.1 Core engine contract (types only, TS) and their Rust/native surface

**`packages/engine/core/src/dto/OpenInput.ts`** (U:OpenInput.ts:172-186)
- `sync?: boolean` becomes `sync?: 'client' | 'server' | null`. Doc: "Omit this option or pass null to disable tracking. Reopen the document to change the order."
- New `syncStorage?: SyncStorage`: "Local server order only. Restore synchronized annotations and pending submissions before the first read. An edit succeeds only after storage commits. Requires identity.userId, annotation read, modification, import and download rights, and the original PDF and layer."
- Default scope doc changes: omitted scope now "follow[s] the file's permission flags and allow[s] actions they do not govern". Check whether the fork's native default (`F:host.rs:3345`, "Absent is `["*"]`") should follow; this is outside sync but the doc text changed in this range (also `Engine.ts`, `LocalEngine.ts:146` comment "The local default includes pdf.permissions, which grants doc.open"). Not a sync change; ruled in the plan (P-7).
- Rust: replace `OpenDocumentOptions.sync: bool` (`F:crates/epdf-viewer-host/src/api.rs:153-154`) with
  ```rust
  /// The order a document's sync keeps (`OpenOptions.sync`).
  #[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
  pub enum SyncOrder { Client, Server }
  #[uniffi(default = None)]
  pub sync: Option<SyncOrder>,
  #[uniffi(default = None)]
  pub sync_storage: Option<Arc<dyn SyncStorage>>,   // section 3
  ```
  and `engine_options` (api.rs:167) writes `"sync": "client" | "server"`.

**`packages/engine/core/src/engine/DocumentSync.ts`** (U:DocumentSync.ts, whole file reshaped)
- `SyncChangeHandler` doc: called "before the write's own promise resolves", "nothing waits for it".
- New `SyncPendingHandler = () => void | Promise<void>`.
- `SyncView { snapshot(); keyOf(ref); refOf(key) }`. Snapshot doc: "In server order only confirmed rows appear, even while a pending edit is visible."
- `DisabledDocumentSync extends SyncView { readonly order: null; apply(...) }`.
- `ClientDocumentSync extends SyncView { readonly order: 'client'; onChange; apply }`. New onChange contract: a write still running when the stop is called is still sent; `close()` resolves after the last call; the stop function ends only its own call.
- `ServerDocumentSync extends SyncView { readonly order: 'server'; readonly recovery: SyncRecovery | null; apply(change, options?: { origin?; author?: never }); onPending(handler): () => void; pending(): AbortablePromise<readonly SyncSubmission[]>; answer(answer: SyncAnswer): AbortablePromise<'settled' | 'ignored'> }`.
- `DocumentSync = DisabledDocumentSync | ClientDocumentSync | ServerDocumentSync`. Reasons: `sync-disabled`, `wrong-sync-order`, `pending-submissions`; "Server order rejects mixed page and annotation changes even when the queue is empty."
- Rust native: extend `crates/epdf-viewer-host/src/sync.rs` (see 2.4 `LocalDocumentSync.ts`). Rust client: extend `crates/epdf-engine/src/features/sync/client.rs` with
  ```rust
  /// Which methods a document's sync answers (`DocumentSync.order`).
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum SyncOrder { Client, Server }
  impl LocalDocumentSync {
      pub fn new(doc_id: impl Into<String>, layer_name: Option<String>, order: Option<SyncOrder>) -> Self;
      pub fn order(&self) -> Option<SyncOrder>;
      /// `ServerDocumentSync.pending`.
      pub fn pending(&mut self, host: &mut Host) -> Result<Vec<SyncSubmission>, EngineError>;
      /// `ServerDocumentSync.answer`.
      pub fn answer(&mut self, host: &mut Host, answer: &SyncAnswer, sink: EventSink<'_>) -> Result<SyncAnswerStatus, EngineError>;
      /// `ServerDocumentSync.onPending`: called after a local submission commits.
      pub fn on_pending(&mut self, handler: SyncPendingHandler) -> Result<u64, EngineError>;
  }
  pub type SyncPendingHandler = Box<dyn FnMut()>;
  #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
  #[serde(rename_all = "lowercase")]
  pub enum SyncAnswerStatus { Settled, Ignored }
  ```

**`packages/engine/core/src/engine/LocalDocumentHandle.ts`** (U:LocalDocumentHandle.ts:18-54): `LocalDocumentHandle<Sync extends DocumentSync = DocumentSync>`, `with(facts): LocalDocumentHandle<Sync>`, `readonly sync: Sync`. TS typing only. No Rust change beyond the order getter above.

**`packages/engine/core/src/engine/LocalEngine.ts`** (U:LocalEngine.ts:16-29): `open` overloads by `sync` literal. TS only.

**`packages/engine/core/src/engine/Engine.ts`**: doc text only (default scope). No port.

**`packages/engine/core/src/public.ts`, `shared.ts`, `runtime.ts`**: new exports (`ClientDocumentSync`, `DisabledDocumentSync`, `ServerDocumentSync`, `SyncStorage`, `SyncStorageSession`, `SyncStorageBatch`, `SyncRecovery`, `SyncCheckpoint*`, `StoredSyncSubmission`, `SyncPendingHandler`, `SyncAuthor`, `SyncSubmission`, `BaseVersionInfo`, `AnnotationReplyType`, `AnnotationResourceRole`, `ResourceId`, `BundleLimits`; `parseSyncSnapshot`, `splitSyncSnapshot`, `stringifySyncSnapshot`; runtime: `MAX_SYNC_SUBMISSIONS`, `SYNC_CHECKPOINT_VERSION`, `SYNC_CHECKPOINT_FORMAT`, `storedSyncSubmissionOf`, `syncCheckpointOf`, `syncSubmissionBytesOf`, `assertSyncAnswer`, `assertSyncVersion`, `SYNC_INCOMING_CAPABILITIES`, `SYNC_OUTGOING_CAPABILITIES`; `syncLinksOf` moves to `sync/recordChecks`). Rust: the public re-exports belong to `crates/epdf-engine/src/sync/mod.rs` (core mapper). The engine layer consumes them. `crates/epdf-engine/tests/sync_exports.rs` (port of `entry-graph.test.ts:99`) should grow the new names if that core test changed.

**`packages/engine/core/src/wire/flatten.ts`** (U:flatten.ts:15-17, :31-40, :65-70, :96-122): reserved segments `__proto__`, `constructor`, `prototype`; errors `flatten: object key "${k}" is reserved` and `unflatten: key "${key}" must not contain the segment "${reserved}"`. The fork has no Rust `flatten`/`unflatten` (`git grep 'fn unflatten'` empty). TS only, arrives by merge. Prototype pollution is a JS concern.

### 2.2 Wire protocol: `packages/engine/core/src/wire/worker-protocol.ts`

All of these are fields the Rust host must parse and answer (`crates/epdf-engine/src/host.rs`), and the TS types are what native_engine.rs must build. TS (U:worker-protocol.ts):

- `WriteJobFields.syncDeliveryError?: SerializedEngineError` (:172-173): "A local edit that would enqueue a submission must also be allowed to deliver it."
- `SyncOpenRequest { order: 'client' | 'server'; session: string; recovery?: { readonly userId: string; readonly scope: readonly string[] } }` (:279-289).
- `SyncWriteFacts.enqueued?: true` (:296-297): "A server submission committed. The sender reads its bytes with sync.pending."
- `SyncPendingWorkerRequest { kind: 'sync.pending'; effect: 'snapshot'; jobId; docId; layerName? }` (:783-790).
- `SyncAnswerWorkerRequest extends WriteJobFields { kind: 'sync.answer'; effect: 'write'; jobId; docId; layerName?; answer: SyncAnswer }` (:792-800).
- `{ kind: 'sync.restore'; effect: 'open'; jobId; docId; checkpoint: SyncCheckpoint | null }` (:1796-1802).
- Results: `open` gains `recoveryBase?: SyncBase; hasPending?: boolean` (:1880-1881); `document.checkPasswordPermissions` gains the same (:2155-2156); new `{ tag: 'sync.restore'; hasPending: boolean }`, `{ tag: 'sync.pending'; submissions: SyncSubmission[] }`, `{ tag: 'sync.answer'; hasPending: boolean; status: 'settled' | 'ignored'; written: SyncWrittenItem[] } & WritePayloadFacts` (:1990-1997).
- `WorkerResponse.resolve.checkpoint?: SyncCheckpointChanges | null` (:2187-2193): "Null ends recovery when the opening base changes."

Rust (house style of `F:host.rs`):

```rust
// host.rs RequestEffect::of (F:host.rs:317-320 neighbourhood)
"sync.answer" => Write,
"sync.pending" => Snapshot,
"sync.restore" => Open,
// WRITE_KINDS (F:host.rs:141) and TRANSACTED_KINDS (F:host.rs:4192-4225): add "sync.answer".
// page_space/boundary.rs WireKind: SyncAnswer => "sync.answer", SyncPending => "sync.pending", SyncRestore => "sync.restore".
//   SyncAnswer: its `written` converts like SyncApply (the arm calls written_in_page_space itself, as sync.apply does at F:host.rs:2210).
//   SyncPending, SyncRestore: no places to convert (upstream pageSpaceBoundary.ts adds only 'sync.answer', U:pageSpaceBoundary.ts:112).

/// What an open asks of the document's sync (`SyncOpenRequest`).
struct SyncOpenRequest {
    prefix: Option<String>,
    session: Option<String>,
    order: SyncOrdering,                       // `order`, required when `sync` is present
    recovery: Option<SyncRecoveryRequest>,     // `recovery`
}
#[derive(Debug, Clone, Deserialize)]
struct SyncRecoveryRequest { #[serde(rename = "userId")] user_id: String, scope: Vec<String> }

/// The response envelope (F:host.rs:61-72) gains:
#[serde(skip_serializing_if = "Option::is_none")]
checkpoint: Option<serde_json::Value>,   // Some(Value::Null) is upstream's `checkpoint: null`
```

`SyncCheckpointChanges` contains `ReadonlyMap`s (`effective`, `keptAside`, `pending`), `resources: Record<ResourceId, Uint8Array>` and `released: ResourceId[]` (core: U:packages/engine/core/src/sync/checkpoint.ts:21-28). Maps do not JSON-encode in JS; upstream relies on structured clone. Proposed fork wire spelling, ordered pairs plus payload indexes, so order survives:
```json
"checkpoint": { "effective": [["named:3:z", {…row…}], ["named:3:a", null]],
                "keptAside": [[key, row|null]], "pending": [[submissionId, StoredSyncSubmission|null]],
                "resources": { "sha256-…": { "payload": 4 } }, "released": ["sha256-…"] }
```
with the checkpoint's resource bytes appended to the response payloads after the result's own (upstream transfers them after `pack.transfer`, U:WorkerHost.ts:976-981). This is a fork wire decision; record it beside the existing kept divergences.

### 2.3 Services (worker half) → `crates/epdf-engine`

**`services/src/shared/journaledMap.ts`** (U:journaledMap.ts:23-36): `MapJournal.changesOf(map)` yields `{ key, before, after }` for each entry touched in this run, in first-write order.
- Rust target: `crates/epdf-engine/src/features/sync/journal.rs`.
  ```rust
  impl<K: Clone + Eq + Hash, V: Clone> MapLog<K, V> {
      /// Each entry the run touched, its value before the run and now, in
      /// first-write order (`MapJournal.changesOf`).
      pub fn changes<'a>(&'a self, map: &'a IndexMap<K, V>) -> impl Iterator<Item = (&'a K, Option<&'a V>, Option<&'a V>)> + 'a;
  }
  impl<K, V> JournaledMap<K, V> {
      pub fn changes(&self) -> impl Iterator<Item = (&K, Option<&V>, Option<&V>)>;
      pub fn len(&self) -> usize;   // SyncSubmissions.size
      pub fn values(&self) -> impl Iterator<Item = &V>;
  }
  ```
  Note: `MapLog::take_back` drains `before`; `changes` must be read before `keep`. In the tracker that is `checkpoint_changes()` before `end_job(true)` (U:WorkerHost.ts:881-883).

**`services/src/features/sync/internal/SyncSubmissions.ts`** (new, 116 lines). `class SyncSubmissions` with `entries: JournaledMap<string, Entry>` (Entry = `PositionedSyncSubmission & { manifestBytes }`), `nextPosition`. Members: `size` :33; `add(opId, base, records, resources): string` :37-57 (throws `pendingFull('submissions', MAX_SYNC_SUBMISSIONS, size + 1)` when `size >= MAX_SYNC_SUBMISSIONS`, mints `generateUuid()`, builds `{format: SYNC_CHANGE_FORMAT, version: SYNC_CHANGE_VERSION, base, opId, records: structuredClone(records), resources}`, `assertSyncInput(change)`); `load(pending)` :60-65 ("sync: pending queue already populated" plain Error when non-empty; `pendingFull` when over max); `insert` sets `nextPosition = entry.position + 1`; `changes(journal)`; `ordered()` sorted by position; `pending()` structured clone of `{submissionId, change}`; `get`, `remove`; `retain(named): number` adds resource ids and returns manifest bytes. `pendingFull(limit: 'submissions' | 'bundleBytes', max, used): never` :108-116 throws `EngineError(Conflict, 'sync: no room for another pending edit', { details: { reason: 'pending-full', limit, max, used } })`. Core dep: `MAX_SYNC_SUBMISSIONS = 1000` (U:core/src/sync/checkpoint.ts:7), `syncSubmissionBytesOf`, `PositionedSyncSubmission`, `assertSyncInput`.
- Rust target: new `crates/epdf-engine/src/features/sync/submissions.rs`:
  ```rust
  //! The document's outstanding server submissions, apart from the history of
  //! local operation ids (`packages/engine/services/src/features/sync/internal/SyncSubmissions.ts`).
  #[derive(Debug, Clone)]
  pub(crate) struct SubmissionEntry { pub position: u64, pub submission_id: String, pub change: SyncChange, pub manifest_bytes: u64 }
  #[derive(Debug, Default)]
  pub(crate) struct SyncSubmissions { entries: JournaledMap<String, SubmissionEntry>, next_position: u64 }
  impl SyncSubmissions {
      pub fn len(&self) -> usize;
      pub fn add(&mut self, op_id: &str, base: &SyncBase, records: &[SyncRecord], resources: IndexMap<String, Vec<u8>>, ids: &dyn IdSource) -> Result<String, EngineError>;
      pub fn load(&mut self, pending: Vec<PositionedSyncSubmission>) -> Result<(), EngineError>;
      pub fn ordered(&self) -> Vec<&SubmissionEntry>;
      pub fn pending(&self) -> Vec<SyncSubmission>;
      pub fn get(&self, submission_id: &str) -> Option<&SyncChange>;
      pub fn remove(&mut self, submission_id: &str);
      pub fn retain(&self, named: &mut IndexSet<String>) -> u64;
      pub fn changes(&self) -> impl Iterator<Item = (&String, Option<&SubmissionEntry>, Option<&SubmissionEntry>)>;
      pub fn begin(&mut self); pub fn keep(&mut self); pub fn take_back(&mut self);   // the fork's per-map journal
  }
  /// `pendingFull`.
  pub(crate) fn pending_full(limit: &'static str, max: u64, used: u64) -> EngineError;
  ```
  `next_position` is not journaled upstream either (a rolled-back add burns a position; positions only need to be increasing).

**`services/src/features/sync/internal/syncOriginal.ts`** (new, 276 lines). `SyncOriginal { ref; file?: { shown: SyncShown; manifestBytes; objectNumber; dictionary: Uint8Array }; removed?: { capture: Uint8Array; positions: ReadonlyMap<string, number> } }` :43-56. Functions:
- `captureFileOriginal(runtime, session, ref, view, key)` :60-81: promotes inline annotations for a `baseIndex` ref, reads `view.shownOf(key)` (Unknown `sync: cannot capture ${key}`), birth object number via `EPDFLayer_GetBirthObjectNumber` for base refs, `exportDict(…, ['AP', 'FS'])`.
- `captureRemovals(runtime, session, originals, members, view)` :85-115: one shared positions map per page (first outstanding deletion's), `exportAnnots` of the member.
- `restoreOriginal(input: SyncPlanWriteInput, record): ChangeItem | null` :122-222: errors `sync: missing original of ${key}` (Unknown), `sync: missing file dictionary of ${key}` (Unknown), `sync: another object holds ${key}` (Conflict), `sync: missing capture of ${key}` (Unknown), `sync: missing target of ${key}` (Unknown), `sync: failed to restore ${key}` (Unknown). Re-imports the removed capture, restores position, imports the file dictionary when `rev.n === 0`, fixes `/Popup`, `/Parent`, `/IRT`, the shared `/Open`. Returns `annotations.update` with `appearance: { action: 'restored', changed: true }` or `annotations.restore`.
- `restorePosition` :226-248, `setTarget(…, field: 'Popup' | 'Parent' | 'IRT', ref)` :250-276 (Unknown `sync: failed to restore /${field}`).
- Rust target: new `crates/epdf-engine/src/features/sync/original.rs`:
  ```rust
  /// What a server refusal puts back (`SyncOriginal`).
  #[derive(Debug, Clone)]
  pub(crate) struct SyncOriginal { pub reference: AnnotationRef, pub file: Option<FileOriginal>, pub removed: Option<RemovedOriginal> }
  #[derive(Debug, Clone)]
  pub(crate) struct FileOriginal { pub shown: Rc<SyncShown>, pub manifest_bytes: u64, pub object_number: u32, pub dictionary: Vec<u8> }
  #[derive(Debug, Clone)]
  pub(crate) struct RemovedOriginal { pub capture: Vec<u8>, pub positions: Rc<IndexMap<String, usize>> }
  pub(crate) fn capture_file_original(session: &DocumentSession, reference: &AnnotationRef, view: &SessionView<'_>, key: &str) -> Result<FileOriginal, EngineError>;
  pub(crate) fn capture_removals(session: &DocumentSession, originals: &mut JournaledMap<String, SyncOriginal>, members: &[Value], view: &SessionView<'_>) -> Result<(), EngineError>;
  pub(crate) fn restore_original(input: &WritePlanInput<'_, '_>, record: &SyncRecord) -> Result<Option<ChangeItem>, EngineError>;
  ```
  Primitives: `pdfium::capture::{export_dict_raw, import_dict_raw, export_annotations_raw, import_annotations_raw}` (`F:crates/pdfium/src/capture.rs:38,70,224,245`), `layer_birth_object_number` (`F:crates/pdfium/src/annot.rs:1105`), `promote_inline_annotations` (`F:…/annotation/write/delete.rs:50`), `read_page_stack/plan_reorder/apply_reorder` (`F:…/annotation/write/reorder.rs:54,110,180`), `read_popup_link/restore_popup_link` (`F:…/changes/popup_links.rs:48,66`), `write_linked_open` (`F:…/annotation/write/update.rs:1257`, currently private: needs `pub(crate)`), `manifest_bytes_of` (`F:…/transfer/limits.rs:103`). `positions` is shared by reference across members of one page in upstream (`captureRemovals` reuses the same Map object, and `retainOriginals` dedups by identity, U:SyncTracker.ts:~1140); use `Rc<IndexMap>` and dedup with `Rc::ptr_eq`.

**`services/src/features/sync/internal/SyncCheckpointWriter.ts`** (new, 138 lines). `class SyncCheckpointWriter(journal, store, bytesOf)`: constructor :28-46 (plain Error `sync: a checkpoint requires server ordering`; seeds `references` and the committed `order` set from confirmed rows, keptAside and queued submissions); `full(scope, generation)` :48-57 via core `syncCheckpointOf`; `positions()` :60-64; `committed(changes)` :66-71; `count` :73-80; `changes(before: SyncState): SyncCheckpointChanges | null` :83-137 (effective by `journal.changesOf(state.records)` with `rev.n` zero treated as absent; keptAside by copy-on-write map identity diff; pending by `submissions.changes(journal)` mapped through `storedSyncSubmissionOf`; `released` and new `resources` from `journal.changesOf(this.references)`; returns `null` when all three are empty; final `structuredClone`).
- Rust target: new `crates/epdf-engine/src/features/sync/checkpoint_writer.rs`:
  ```rust
  pub(crate) struct SyncCheckpointWriter { references: JournaledMap<String, i64>, order: IndexSet<String> }
  impl SyncCheckpointWriter {
      pub fn new(store: &SyncRecordStore, submissions: &SyncSubmissions) -> Result<Self, EngineError>;
      pub fn full(&self, scope: &SyncCheckpointScope, generation: &str, store: &SyncRecordStore, submissions: &SyncSubmissions, bytes_of: &dyn Fn(&[SyncRecord]) -> Result<IndexMap<String, Vec<u8>>, EngineError>) -> Result<SyncCheckpoint, EngineError>;
      pub fn positions(&self) -> IndexMap<String, usize>;
      pub fn committed(&mut self, changes: &SyncCheckpointChanges);
      pub fn changes(&mut self, before_kept_aside: &IndexMap<String, Rec>, store: &SyncRecordStore, submissions: &SyncSubmissions, bytes_of: &dyn Fn(&[SyncRecord]) -> Result<IndexMap<String, Vec<u8>>, EngineError>) -> Result<Option<SyncCheckpointChanges>, EngineError>;
      pub fn begin(&mut self); pub fn keep(&mut self); pub fn take_back(&mut self);
  }
  ```
  Fork-specific: the keptAside identity diff (`previous !== current`, `current.get(key) === old`) relies on JS object identity of a copy-on-write map. In Rust, `state_before_job` already clones `SyncServerState` (`F:tracker.rs:543-553`); compare with `Rc::ptr_eq` if `Rec` is `Rc<SyncRecord>` (it is `Rec` in `F:crates/epdf-engine/src/sync/state.rs`), else by value. Decide with the core mapper how `keptAside` is represented after their port.

**`services/src/features/sync/internal/SyncRecordStore.ts`** (U:SyncRecordStore.ts:24-70)
- Constructor takes `order` (default `'client'`); server order adds `originals: JournaledMap<string, SyncOriginal>` and `submissions: SyncSubmissions`. Three new tables `unresolved`, `waitingUsage`, `waitingReferences` (core state change, see the core mapper). `emptySyncState(order)`. `trackCheckpoints(bytesOf): SyncCheckpointWriter`. `records()` now yields the confirmed row: `server?.unanswered.has(key) ? server.keptAside.get(key) : record`, skipping `FILE_REVISION`.
- Rust target `F:crates/epdf-engine/src/features/sync/record_store.rs`:
  ```rust
  pub(crate) struct SyncRecordStore {
      pub state: SyncState,
      references: IndexMap<ResourceId, i64>,
      /// Server order only: what a refusal puts back (`originals`).
      pub originals: Option<JournaledMap<String, SyncOriginal>>,
      /// Server order only (`submissions`).
      pub submissions: Option<SyncSubmissions>,
      open: bool,
      records_log, waiting_log, links_log, unconfirmed_log, references_log,
      unresolved_log, waiting_usage_log, waiting_references_log,   // new core tables
  }
  impl SyncRecordStore {
      pub fn new(order: SyncOrdering) -> Self;          // replaces Default's hard-coded Peer (F:record_store.rs:34)
      pub fn records(&self) -> impl Iterator<Item = &Rec>;   // confirmed rows
      pub fn track_checkpoints(&self) -> Result<SyncCheckpointWriter, EngineError>;
  }
  ```
  `begin/keep/take_back` must also drive `originals` and `submissions`.

**`services/src/features/sync/internal/SyncSessionView.ts`** (U:SyncSessionView.ts:35-40, :66-84, :142-169, :216-222)
- `SyncKeyTable.originalOf(key): SyncOriginal | undefined` added.
- Constructor gains `retained: ReadonlyMap<ResourceId, ArrayBuffer>` and `singleRead = false`.
- `resourceBytesOf(id): number` (Unknown `sync: missing retained resource ${id}`), used by core planners.
- `fileOf(key)` now real: `null` unless `cameWithFile(key)`; Unknown `sync: missing original of ${key}` when no file original; returns `original.shown`.
- `read(ref)`: in single-read mode reads the one target with `RawAnnotationReader.readOne` instead of listing the page; `forget(page)` re-arms single read.
- Rust target `F:crates/epdf-engine/src/features/sync/session_view.rs`: `SessionView::new(session, keys, cancel)` (:77) gains `retained: &'a JournaledMap<String, Vec<u8>>` and `single_read: bool` (a `Cell<bool>`); add `fn resource_bytes_of(&self, id: &str) -> Option<u64>` to the core `SyncDocumentView` trait impl (core dep); replace `file_of` (:363-369) with the real lookup through a new `SyncKeys`/tracker accessor `original_of(key)`; in `read` (:156) add the single-read branch using the fork's existing one-annotation read (`changes::annotations::read_annotation` shape, `F:…/changes/annotations.rs:925-940`, i.e. `resolve_annotation_index_raw` + `raw_annotation` + `read_record_json`).

**`services/src/features/sync/internal/writeSyncPlan.ts`** (U:writeSyncPlan.ts)
- `SyncPlanWriteInput.placeCreated(key, ref)` added (:57-58).
- `write.type === 'revert'` now calls `restoreOriginal(input, record)` and pushes `{ session: input.sessionOf(key), item }` when non-null (:133-136).
- A `create` whose key has `originalOf(key)?.removed` restores first (`restored`), then compares values; on equality pushes `restored`; an update after a restore reports `{ ...restored, annotations: [result.annotation] }` when `restored.type === 'annotations.restore'` (:144-150, :189-190, :218-222).
- `draftOfRecord` replaced by core `syncDraftOf` (core dep; was `writableDraftOf`).
- `fileDates` moved into `attributionOf` (:251-255).
- Rust target `F:crates/epdf-engine/src/features/sync/write_plan.rs`: `WritePlanInput` (:51) gains `place_created: &'a dyn Fn(&str, &AnnotationRef)` and `table`/original accessor; replace the `NotImplemented` at :195-200 with `restore_original`; `draft_of_record` (:387) becomes the core `sync_draft_of` call if the core mapper ports it, else keep; `attribution_of` (:422) carries `file_dates`.

**`services/src/features/sync/internal/pagesWrittenBy.ts`** (U:pagesWrittenBy.ts:63-66, :85-97): `case 'sync.answer'`: returns `[]` when `answer.records` or `answer.none` is not an array ("The tracker rejects a malformed envelope before any PDF write"), else `pagesOfRecords(answer.records, answer.none)`; `pagesOfRecords(records, none = [])` adds each `none` key first; `record?.key` tolerates a null record.
- Rust `F:crates/epdf-engine/src/features/sync/pages_written_by.rs:71,91`: add `"sync.answer"` arm returning `WrittenPages::Pages(vec![])` for a malformed envelope, and `pages_of_records(records, none: Option<&Value>)`.

**`services/src/features/sync/SyncTracker.ts`** (U:SyncTracker.ts, +508/-? lines). Changes, in the order to port:
1. Constructor/keep take `order` (U:SyncTracker.ts:169-211); `SyncRecordStore(journal, order)`; watcher gets `changing` only for server order, and `removing(members, signal)`.
2. `startOver` (:213-219): `paused = storageBound` ("A storage claim only covers the original base, including across repeated signatures.").
3. `forget` (:221-245): drops `checkpoints`, new store with `order`.
4. `beforeWrite` (:285-292): server order reads `base()` before the first write when `layerSha256 === undefined`.
5. `originalOf(key)` (:430-432).
6. `restore(checkpoint, userId, signal): boolean` (:450-487): `requireSubmissions`; core `readSyncCheckpoint(checkpoint, { base, userId, hasPage, cameWithFile, resourceIdOf })`; `beforeWrite([], signal)`; installs resources into `bytes`; `queue.load(saved.pending)`; `planSyncCheckpoint(saved, view)`; for each unanswered file key not kept aside, `beforeChange(ref, signal, view)`; `carryOut(plan, view, signal, { toValidate: [...effective, ...keptAside, ...pending records] })`; returns `written.length > 0`. Core deps: `readSyncCheckpoint`, `planSyncCheckpoint` (`@embedpdf/engine-core/validation`).
7. `trackCheckpoints()` (:489-502): plain Error `sync: expected an idle, active session` when mid-job or paused; sets `storageBound`; `checkpoints ??= store.trackCheckpoints(bytesOf retain)`.
8. `checkpoint(userId, generation)` (:504-509): plain Error `sync: expected an idle checkpoint writer`.
9. `checkpointChanges()` (:511-513): `pauseOnCommit ? null : prepared`.
10. `beginJob(sendsNothing, deliveryError?)` (:521-527).
11. `hasPending` (:529-531), `assertNoPending()` (:534-544): Conflict `sync: settle pending edits before changing the file`, details `{ reason: 'pending-submissions' }`. `requireNewBase` calls it first (:546-551).
12. `endJob(kept)` (:553-580): on pause also drops `checkpoints`; `if (kept && prepared) checkpoints?.committed(prepared)`; clears `prepared`, `deliveryError`.
13. `noteChange` (:592-716): server order and `pauseOnCommit` with any `annotations.*` event throws Conflict `sync: separate annotation edits from page changes`, details `{ reason: 'mixed-base-change' }`; when the store has `submissions` and the change has records: rethrow `deserializeError(deliveryError)` if set; copy bytes with `bytesOf(records, view, 'retain')`; `submissionId = queue.add(opId, base(), records, resources)`; `planLocalChange({ state, change, submissionId, document })` (core: the field was `opId`); `carryOut(…, { newSubmission: !!submissionId })`; pending becomes `{ opId, enqueued?: true, base: null, records: [], resources: {}, settled }` and returns.
14. `requireSubmissions()` (:726-731): InvalidArg `sync: this document uses client ordering`.
15. `pendingSubmissions(signal)` (:733-736).
16. `checkBase(expected)` (:738-752): the base check moved from WorkerHost; Conflict `sync: the records belong to another version of the file`, details `{ reason: 'other-version', expected, actual }`.
17. `answer(answer, signal): { status, written }` (:754-781): `assertSyncAnswer(answer, DEFAULT_BUNDLE_LIMITS, change?.resources)`, `checkBase`, unknown id returns `{ status: 'ignored', written: [] }`, `view(signal, records.length === 1)`, core `planSyncAnswer({ state, document, submissionId, keys, answer })`, `receiveResources(answer.resources, true)`, `queue.remove`, `carryOut(plan, view, signal, { toValidate: answer.records })`.
18. `apply` (:783-821): with submissions, an `author` is InvalidArg `sync: server rows must be authoritative`; server order runs `assertSyncInput({ base, records, resources })`; `receiveResources(resources, !!author || server)`; view single-read when exactly one non-delete record.
19. `snapshot` doc: server snapshots contain confirmed rows only (store's `records()`).
20. `receiveResources(resources, check, signal)` (:838-858): InvalidArg `sync resource does not match its id`, details `{ field: 'resources', id }`; never replaces held bytes.
21. `carryOut(plan, view, signal, { limits?, toValidate?, newSubmission? })` (:873-924): `toValidate` defaults to `waiting` plus `keptAside`; `sessionOf` uses `||` (empty session string falls back); `placeCreated` collects recreated keys when checkpoints are on; `placeRecreated` after writes; `store.commit(plan)`; `retainResources`; `prepared = checkpoints.changes(stateBeforeJob)`.
22. `placeRecreated(created, plan)` (:926-976): re-stacks recreated threads using `checkpoints.positions()`, `readPageStack`, `familyOrder`, `planReorder`, `applyReorder`.
23. `beforeChange(ref, signal, prior?)` (:1004-1029): first write to a file key captures the original; a confirmed row with resources keeps its bytes instead.
24. `noteRemoving(members, signal)` (:1031-1056): server order captures originals and removals; never overwrites held bytes.
25. `bytesOf(records, view?, use: 'retain' | 'transfer' = 'transfer')` (:1058-1091).
26. `retainResources(view, limits, newSubmission = false)` (:1093-1126), replacing `keepWaitingBytes`: no more `resources`/`bundleBytes` checks on waiting totals (core moved per-writer usage into `waitingUsage`); only a new submission checks `pendingBytes > limits.bundleBytes` → `pendingFull('bundleBytes', …)`; Unknown `sync: missing retained resource ${id}`.
27. `retainOriginals(needed, pending?)` (:1128-1158).
- Rust target `F:crates/epdf-engine/src/features/sync/tracker.rs`. New fields on `SyncTracker` (:303): `order: SyncOrdering`, `storage_bound: bool`, `checkpoints: Option<SyncCheckpointWriter>`, `prepared: Option<SyncCheckpointChanges>`, `delivery_error: Option<EngineError>`. Signatures:
  ```rust
  pub fn keep(sync_session: impl Into<String>, layer: LayerHashSource, order: SyncOrdering) -> (Rc<RefCell<SyncTracker>>, AnnotationWriteWatch);
  pub fn tracking_checkpoints(&self) -> bool;
  pub fn original_of(&self, key: &str) -> Option<SyncOriginal>;
  pub fn restore(&mut self, session: &DocumentSession, checkpoint: SyncCheckpoint, user_id: &str, cancel: &CancelToken, services: &SyncServices<'_>) -> Result<bool, EngineError>;
  pub fn track_checkpoints(&mut self, session: &DocumentSession) -> Result<(), EngineError>;
  pub fn checkpoint(&mut self, session: &DocumentSession, user_id: &str, generation: &str) -> Result<SyncCheckpoint, EngineError>;
  pub fn checkpoint_changes(&self) -> Option<SyncCheckpointChanges>;
  pub fn begin_job(&mut self, sends_nothing: bool, delivery_error: Option<EngineError>);
  pub fn has_pending(&self) -> bool;
  pub fn assert_no_pending(&self) -> Result<(), EngineError>;
  pub fn require_new_base(&mut self) -> Result<(), EngineError>;   // now fallible
  pub fn pending_submissions(&self, cancel: &CancelToken) -> Result<Vec<SyncSubmission>, EngineError>;
  pub fn check_base(&mut self, session: &DocumentSession, expected: &SyncBase) -> Result<(), EngineError>;
  pub fn answer(&mut self, session: &DocumentSession, answer: &SyncAnswer, resources: &IndexMap<String, Vec<u8>>, cancel: &CancelToken, services: &SyncServices<'_>) -> Result<SyncAnswered, EngineError>;
  pub(crate) struct SyncAnswered { pub status: SyncAnswerStatus, pub written: Vec<SyncWritten> }
  ```
  `SyncLocalWrite` (:44) gains `pub enqueued: bool`. `journal_begin/keep/take_back` (:514-539) must include the store's new maps, `originals`, `submissions` and the writer's `references`. `state_before_job` (:543) must hold what `SyncCheckpointWriter::changes` needs (`keptAside` before the job).

**`services/src/features/annotations/internal/identity/annotationWriteWatch.ts`** (U:annotationWriteWatch.ts:15-17, :26): `changing?(ref, signal)` "Before an edit can replace an annotation that a server refusal would need"; `removing(members, signal)`.
- Rust `F:crates/epdf-engine/src/features/sync/watch.rs`: add
  ```rust
  /// An edit is about to replace `reference`, which a server refusal could need back (`changing`).
  pub(crate) fn changing(&self, session: &DocumentSession, reference: &AnnotationRef, cancel: &CancelToken) -> Result<(), EngineError>;
  ```
  calling through `self.tracker.upgrade()` like `shown_as_another` (:107), active only for server order; `removing` (:67) gains `session` + `cancel` because server order captures originals with a view.

**`services/src/features/annotations/AnnotationBatchApplier.ts`** (U:AnnotationBatchApplier.ts:205-210): before placing a batch, `changing(create.parent.existing, signal)` for each create whose `parent` is `{ existing }`.
- Rust: `F:crates/epdf-engine/src/features/annotation/write/create.rs:1150` `create_batch`, before the first native create, through `services.watch` (the batch already receives the watch for `popup_changed_note` at :1293).

**`services/src/features/annotations/AnnotationMutator.ts`** (U:AnnotationMutator.ts:183-184, :239-243, :477): `changing(ref)` before an update; for a popup patch that touches `open` or `parent`, `changing(parent)`; delete passes `signal` to `removing`.
- Rust: `F:crates/epdf-engine/src/features/changes/annotations.rs` `update_annotation` (the caller of `annotation/write/update.rs:212`), and the delete path at :511-512.

**`services/src/features/annotations/RawAnnotationReader.ts`** (U:RawAnnotationReader.ts:43-62): `readOne(ref, signal)` reads one annotation with `resolveAnnotIndexRaw` + `openAnnotAtRaw` + `readAnnotationFromPtr` + `joinWidgetFieldNumbers`.
- Rust: already the fork's shape for `changes::annotations::read_annotation` (`F:…/changes/annotations.rs:925-940`). Promote it to `pub(crate) fn read_one(session: &DocumentSession, reference: &AnnotationRef) -> Result<Map<String, Value>, EngineError>` in `features/annotation/read/` so `SessionView` and `restore_original` can call it. Check the widget field-number join: `read_record_json` must give the same widget row the list does (upstream calls `joinWidgetFieldNumbers`).

**`services/src/features/annotations/internal/write/restoreAttribution.ts`** (U:restoreAttribution.ts:49, :71): `ExactAttribution.fileDates?` and `writeExactAttribution` calls `restoreFileDates`.
- Rust: `F:crates/epdf-engine/src/features/annotation/write/create.rs:1410` `write_exact_attribution` and `ExactAttribution` (write_plan.rs:422 builds it).

**`services/src/features/changes/internal/annotationChanges.ts`** (U:annotationChanges.ts:370-377, :804-812): `revertAnnotation` calls `changing` on the ref, each `popupLink.parent` in `step.objects`, and the popup's parent before `revertObjects`; `readAnnotation` uses `readOne`.
- Rust: `F:crates/epdf-engine/src/features/changes/annotations.rs:1203` (inside `revert_annotation`, before `revert_objects`).

**`services/src/document-session/DocumentSession.ts`** (U:DocumentSession.ts:293-310): `unlockWith(password, verify?)`: runs `verify` after loading; on throw, closes, re-parks, rethrows ("The user password opens the PDF even when the caller requires the owner").
- Rust: `F:crates/epdf-engine/src/session/document.rs:693` `unlock_with` and `F:…/session/registry.rs:206` `unlock_parked`. Proposed:
  ```rust
  pub fn unlock_parked_checked<T>(&mut self, key: &SessionKey, password: &str, verify: impl FnOnce(&DocumentSession) -> Result<T, EngineError>) -> Result<T, EngineError>;
  ```
  re-parking the bytes (and `parked_layer`) on a verify failure. The host's `document.checkPasswordPermissions` arm (`F:host.rs:1853-1876`) currently unlocks then checks `mode`; upstream now verifies inside the unlock.

**`services/src/worker-host/WorkerHost.ts`** (U:WorkerHost.ts, +367 lines). Map onto `crates/epdf-engine/src/host.rs`:

| Upstream | Change | Rust |
|---|---|---|
| `stagedChanges: WeakMap<DocumentSession, { opId, fingerprint, result: KeptResult, record }>` :342-351; `recorded` stages instead of `ledger.keepApplied` :1790-1815; `commitWrite(session)` :1767-1771; `settleChange(session, error?)` :1773-1781 (`keepApplied` on success, `keepRefused` when `isKeptRefusal(error.code)`) | Ledger written only after native commit | `F:crates/epdf-engine/src/features/changes/transaction.rs:120-134`: when the outer transaction is open, return the outcome instead of writing the ledger; add `staged_change: Option<StagedChange>` on `DocumentSession` (or on `Host`, keyed by `SessionKey`); commit points: `Host::end_write` (`F:host.rs:966-970`) and `session::save::finish_mutation` (`F:crates/epdf-engine/src/session/save.rs:83`); failure point: `end_write` Err branch. Signature: `pub(crate) struct StagedChange { op_id: String, fingerprint: String, result: ChangeResult, record: Option<ChangeRecord> }`, `fn settle_change(session: &mut DocumentSession, error: Option<&EngineError>)`. Applies to every change kind, not only sync. |
| `restoring: WeakMap<DocumentSession, string>` :352 | Only a fresh authorized open/unlock can restore, once | `Host.restoring: BTreeMap<SessionKey, String>` (user id) |
| `run`: `tracking = writtenSync?.trackingCheckpoints` :~578; `beginJob(sendsNothing, msg.syncDeliveryError)`; after commit `checkpoint = sync?.checkpointChanges() ?? undefined` :882; `resolve(msg, pack, tracking && !writtenSync?.trackingCheckpoints ? null : checkpoint)` :884-889 | Each committed job carries its checkpoint; a job that dropped checkpoints (base change) answers `checkpoint: null` | `begin_write` (`F:host.rs:903-913`): parse `syncDeliveryError` (`SerializedEngineError` JSON) into `Option<EngineError>`; `end_write` (`F:host.rs:958-986`): read `checkpoint_changes()` before `end_job(true)`; `Reply` gains `checkpoint: Option<Option<SyncCheckpointChanges>>`; `Reply::print` (`F:host.rs:93`) writes it and appends its resources to the payloads |
| catch: `uncertain = !dropped && (checkpoint \|\| sync?.checkpointChanges())`; `if (uncertain) error.details = { reason: 'recovery-required', outcome: 'worker' }` :897-903 | A failure after native commit on a storage-backed doc | `end_write` Err branch: override `details` with `json!({"reason": "recovery-required", "outcome": "worker"})` |
| `case 'sync.restore'` :642-647; `restoreSync(session, checkpoint, signal)` :1129-1166 (Conflict `sync: no restore requested`; own transaction under `generateUuid()`; `beginJob(true)`; `restore`; commit; `endJob(true)`; `invalidateDerived` + `noteEdit` when changed; `writeEnded` in finally; then `trackCheckpoints()`; returns `hasPending`) | New kind | New arm `"sync.restore"`; not in `TRANSACTED_KINDS` (it opens its own transaction). `fn restore_sync(&mut self, key: &SessionKey, checkpoint: Option<SyncCheckpoint>, cancel: &CancelToken) -> Result<bool, EngineError>` |
| `case 'sync.pending'` → `handleSyncPending` :3147-3159 (transfers each submission's resource buffers once) | New kind | Arm `"sync.pending"`: `tracker.pending_submissions`, resources become payloads with `resources_as_payloads` (`F:host.rs:3575`) per submission, deduped by id |
| `case 'sync.answer'` → `handleSyncAnswer` :3161-3175 (`tracker.answer`, payload `{ tag, status, written, hasPending }`, `finishMutation` only when `written.length`) | New kind | Arm `"sync.answer"` mirroring `sync.apply` (`F:host.rs:2172-2225`): `require(DocAnnotateModify)`, `require(DocAnnotateImport)` (upstream checks these on the main thread, `assertIncoming`; the native host checks them in the arm as `sync.apply` does at :2177-2178), resources from payloads like `sync_resources_field` (:3613) |
| `handleSyncApply` :3129-3145 uses `tracker.checkBase(req.base)` | Base check moves into the tracker | Move `F:host.rs:2183-2195` into `SyncTracker::check_base` |
| `handleOpen` :~1058-1088: inside try, `checkPasswordPermissions`, `probeProtection(session, req.sync)`, `recoveryBase = keepSync(session, req.sync, security.pdfPermissionsBits, protection)`, reserve numbers, then `sessions.set`; on error `disposeSession` | Session registered only after sync and recovery checks | `open_fat_memory`/`open_layer` (`F:host.rs:3330`, :3232) and `open_answer` (:3378): add `recoveryBase` to the answer; dispose the session on failure |
| `keepSync(session, sync, pdfPermissionsBits, protection): SyncBase \| null` :1090-1127: InvalidArg `sync: recovery requires an identified server writer` unless `order === 'server'`, non-blank `userId`, array `scope`; `validateScopeArray(scope)`; enforced protection only when `signedDocumentPolicy === 'protect'`; for each of `SYNC_OUTGOING_CAPABILITIES` (`doc.annotate.read`, `doc.download`) and `SYNC_INCOMING_CAPABILITIES` (`doc.annotate.modify`, `doc.annotate.import`) (U:core/src/sync/rights.ts:17-18): `checkCapability(capability, scope, flags, enforced)` else `ProtectedDocument` with `describeProtection` when protected, else `PermissionDenied(capability, 'engine-local')`; `restoring.set(session, userId)`; returns `base()` | Recovery authorization in the worker | `keep_sync_on_open` (`F:host.rs:3290-3307`) becomes `fn keep_sync(&mut self, key: &SessionKey, sync: Option<SyncOpenRequest>, layer: LayerHashSource, pdf_permissions_bits: Option<i64>, protection: Option<&DocumentProtection>) -> Result<Option<SyncBase>, EngineError>`. Rust helpers exist: `validate_scope_array` (`F:crates/epdf-engine/src/auth/scope/parser.rs:145`), `permission_flags_of` (`F:…/auth/scope/permission_flags.rs:42`), `check_capability` (`F:…/auth/scope/resolver.rs:45`), `protected_capabilities` (`F:…/features/signature/protection.rs:171`), `describe_protection` (:203) |
| `probeProtection(session, sync?)` :1192-1203: rethrows when `sync?.recovery && signedDocumentPolicy === 'protect'` | Recovery cannot start on an unprobed signed file | `Host::protection_of` (`F:host.rs:3428`) |
| `handleSignaturesPrepare` :1251 `assertNoPending()`; `handleSignaturesComplete` :1270-1272 `assertNoPending()` unless the request replays the same `signingId` | Pending submissions block signing | `F:host.rs:1341` and :1421 arms |
| `handleDocumentCheckPasswordPermissions` :2540-2575: verify inside `unlockWith`; `lockedSync` taken only when unlocking; `keepSync` with real permission bits; answer gains `recoveryBase`; failure disposes an unlocking session | | `F:host.rs:1853-1876` |
| `disposeSession(key, session)` :2686-2692 (also clears `lockedSync`) used by `layer.close`, `close`, `shutdown`, failed opens | | `close_document` (`F:host.rs:3469`), `close_layer` (:3479); also drop `restoring` |
| `finishMutation`: `requireNewBase()` for `annotations.flatten`, `pages.flatten`, `redaction.apply` moved before the commit :3054-3061 | `requireNewBase` can now throw `pending-submissions`, so it must run while the transaction can roll back | `finish_flatten` (`F:host.rs:2849-2851`) already calls it before `finish_write`; make it `?`. Also `F:host.rs:4175` match |
| `syncWriteOf` adds `enqueued` :3104 | | `sync_write_of` (`F:host.rs:3547-3565`): `if local.enqueued { facts["enqueued"] = true }` |

Rust arm shapes:
```rust
// `WorkerHost.handleSyncPending`: a detached copy of every unanswered submission, in commit order.
"sync.pending" => { … Ok(Reply::new(json!({ "submissions": … }), payloads)) }
// `WorkerHost.handleSyncAnswer`: settle one submission in the job's transaction.
"sync.answer" => { … let mut answer = json!({ "status": …, "written": …, "hasPending": tracker.has_pending() }); … }
// `WorkerHost.restoreSync`.
"sync.restore" => { let has_pending = self.restore_sync(&key, checkpoint, cancel)?; Ok(ok(json!({ "hasPending": has_pending }))) }
```

**`services/src/worker-host/pageSpaceBoundary.ts`** (U:pageSpaceBoundary.ts:112): `sync.answer` converts `written` like `sync.apply`. Rust: the arm does it (see 2.2).

### 2.4 Main half → native (`epdf-viewer-host`) and the Rust client

**`main/src/LocalEngine.ts`** (U:LocalEngine.ts:128-202, :413-420)
- `options.sync` validated: InvalidArg `sync must be 'client', 'server' or null when specified` (:164-169).
- `syncStorage` present: InvalidArg `syncStorage requires server order and identity.userId` unless `sync === 'server'`, non-blank `identity.userId`, truthy storage (:178-184); copies identity; snapshots scope via `buildHandleScopeContext({ scope, identity, pdfPermissionsBits: null })` so "Both guards need the same grants even if the caller changes its array during open"; `openFile(input, options, { request: { userId, scope }, writer: new StorageBinding(storage, userId) })`.
- Open request carries `sync: { session, order }`.
- `destroy()` shares one shutdown promise (`this.shutdown ??= queue.shutdown().finally(imageEncoder.destroy)`).
- Native target: `NativeEngine::open` (`F:crates/epdf-viewer-host/src/native_engine.rs:460-520`). Read `option("sync")` as `"client" | "server" | null`; error text verbatim. Recovery wiring in section 3. Rust client: `LocalDocumentSync::open_fields(ids, order)` returns `{ session, order }`.

**`main/src/document/LocalDocumentSync.ts`** (U:LocalDocumentSync.ts)
- `SyncAsk { listeners: readonly SyncChangeHandler[]; sendsNothing }` (:46-52) replaces the job number. `LocalSyncTable` (:72-285): `listeners`, `listenings` (one entry per `onChange` call), `unsent: Map<opId, AnsweredWrite>`, `senders: Set`, `hasPending`, `order`, `recovery`. `onChange` (:100-104) returns a stop that removes only its own `listening`; `listen` dedups handlers. `onPending` (:113-131): registers, then if `hasPending` schedules a microtask notify; handler errors and rejections are `report`ed. `resumePending()` (:133-136). `ask()` (:145-147). `notice(payload, ask, abandoned = false)` (:150-178): for `sync.answer` set `hasPending` and `publishRemote(written)`; abandoned enqueued writes still `send`. `closing()` (:203-205) clears senders. `close()` (:212-219) delivers every unsent write in answer order. `published` (:226-243) queues `send` after the last event of the transaction. `send(write)` (:246-257): publishes `settled`; enqueued wakes senders; else `deliver`. `deliver` (:263-285): every listener captured at ask time.
- `LocalDocumentSync` (:288-532): `order`, `recovery`; `requireTable(expected?)` (:303-327): DocNotOpen first, then Conflict `open with sync: 'client' or 'server' to exchange annotations` `{ reason: 'sync-disabled' }`, then Conflict `sync: this operation requires ${expected} ordering` `{ reason: 'wrong-sync-order', expected, actual }`. `apply` (:354-412): server order refuses an `author` member with InvalidArg `sync: server rows must be authoritative`; server or checked runs `assertSyncInput(change)`, trusted runs `assertSyncInput(change, 'envelope')` then `assertEveryResource`. `onChange` requires `'client'` + outgoing; `onPending` requires `'server'` + outgoing; `pending()` requires `'server'` + outgoing, sends `{ kind: 'sync.pending', effect: 'snapshot', jobId, docId }`; `answer(answer)` requires `'server'` + incoming + `assertSyncAnswer(answer)`, copies rows and resources, sends `{ kind: 'sync.answer', effect: 'write', jobId, opId: generateUuid(), docId, answer }` with resources transferred.
- `noticingSyncChanges(queue, table, guard?)` (:558-589): server order sets `onAbandoned: (payload) => table.notice(payload, ask, true)`; `withSyncAsk(pack, ask, serverGuard?)` (:591-612): when nothing listens, server order checks outgoing + incoming capabilities and on failure sets `syncSendsNothing: true, syncDeliveryError: serializeError(error)` (except for `sync.answer`/`sync.apply`).
- Native target: `F:crates/epdf-viewer-host/src/native_engine.rs:280-354` (`NativeSync`, `sync_ask`, `sync_send`) and `on_sync_change` (:1350-1380). Proposed:
  ```rust
  /// `doc.sync`'s listeners of one document (`LocalSyncTable`).
  #[derive(Default)]
  struct NativeSync {
      order: SyncOrdering,
      /// One entry per `onChange` call still listening.
      listenings: Vec<(u64, Listener)>,
      next_listening: u64,
      /// Writes answered and not sent yet, by `opId`, in answer order.
      unsent: IndexMap<String, (Value, Rc<[Listener]>)>,
      senders: Vec<(u64, Rc<dyn Fn()>)>,
      has_pending: bool,
      recovery: Option<Rc<StorageBinding>>,
  }
  fn sync_ask(doc: &str, request: &mut Value, authority: &SessionAuthority) -> Option<Rc<[Listener]>>;
  pub(crate) fn sync_notice(doc: &str, result: &Value, ask: &Rc<[Listener]>, abandoned: bool) -> Result<(), EngineError>;
  fn sync_closing(doc: &str); fn sync_close(doc: &str);
  ```
  `Sent.ask` (:54) becomes the listener snapshot. Kernel contract (`F:crates/epdf-kernel/src/engine.rs:255-267`) gains:
  ```rust
  /// `doc.sync.onPending(handler)`: `listener` is called after each local
  /// submission commits, and once at subscription when work is pending.
  fn on_sync_pending(&self, listener: Rc<dyn Fn()>) -> Result<Unsubscribe, Error> { … default unsupported … }
  /// `doc.sync.order`: `None` when the document was opened without sync.
  fn sync_order(&self) -> Option<&'static str> { None }
  ```
  plus forwarding in `guarded.rs:196` and `unlock_count.rs:60` wrappers. `sync.pending` and `sync.answer` go through `DocumentHandle::call` like `sync.apply`; route them in `NativeDocument::call` (`F:…/native_engine.rs:1270`). uniffi (`F:crates/epdf-viewer-host/src/sync.rs`): `ViewerHost::sync_pending(document_id) -> Vec<SyncSubmission>`, `sync_answer(document_id, answer: SyncAnswer, cancel) -> SyncAnswerStatus`, `subscribe_sync_pending(document_id, listener: Arc<dyn SyncPendingListener>) -> Arc<Subscription>`, `sync_order(document_id) -> Option<SyncOrder>`, with `#[uniffi::export(with_foreign)] pub trait SyncPendingListener: Send + Sync { fn on_pending(&self); fn on_end(&self); }` following `SyncChangeListener` (:201-208). Rust client `F:crates/epdf-engine/src/features/sync/client.rs`: same listener semantics (`listenings`, stop-own-call, deliver-at-close).

**`main/src/document/LocalDocumentHandle.ts`** (U:LocalDocumentHandle.ts:90-128, :175-222, :431-457)
- `downloadBuffer(queue, docId, isClosed, guard, mode, recoveryCopy = false)` shared by `download` and `recovery.downloadCopy`; the copy is `checkRecoveryCopy`.
- `open` gets `trackSync?: OpenOptions['sync']` and `hasPending`; builds `recovery = queue.checkpointWriter(id)?.recoveryFor({ allowed: () => !closed && guard.can('doc.download'), download: () => downloadBuffer(…, 'incremental', true) })`; `new LocalSyncTable(hub, trackSync, recovery ?? null)`; `resumePending()` when `hasPending`; the security service's `onUnlocked(pending)` also resumes.
- `close()`: one shared `closing` promise; Conflict `sync: storage cannot close its own document` when the writer is `callingStore`; `doc.close()` calls `sync.closing()`; the shared close runs `sync.close()` after the worker's `close` answer.
- `LocalDocumentSecurityService.onUnlocked(hasPending: boolean)` (U:LocalDocumentSecurityService.ts:53, :213).
- Native target: `NativeDocument` close (`F:…/native_engine.rs:1262-1266` `"close"` arm) and open answer handling (`opened.await` at :515-); `NativeSecurity` unlock path. Shared close: a `closing: RefCell<Option<Promise<()>>>` on `NativeDocumentState`.

**`main/src/worker/CheckpointWriter.ts`** (new, 129 lines). `CheckpointBatch`, `StorageDecision`; `Failure = 'stale' | 'aborted' | 'unknown' | 'worker'`; `recoveryRequired(outcome)` → Conflict `sync: recovery required before using this document again` `{ reason: 'recovery-required', outcome }` (:20-26). `class CheckpointWriter(store, owner, generation, storageTimeoutMs)` (:32-129): InvalidArg `sync: invalid checkpoint claim`; `canRetry`, `outcome`, `failure`, `callingStore`, `stop()` (sets `'worker'`), `write(changes)` (throws when stopped or when an outstanding batch exists; batch `{ version: SYNC_CHECKPOINT_VERSION, owner, expected: generation, generation: generateUuid(), changes }`), `retry()` (Conflict `sync: no checkpoint available for retry`), `persist(batch)`: races `store.commit(structuredClone(batch), signal)` against a `storageTimeoutMs` timer that resolves `'unknown'` and aborts; a throw is `'unknown'`; `'stored'` advances `generation`; `'stale'` drops the batch; outcome `'aborted'` only when the previous outcome was not `'unknown'`.
- Native target: new `crates/epdf-viewer-host/src/sync_storage/checkpoint_writer.rs` (see section 3 for the trait). Proposed:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub(crate) enum StorageFailure { Stale, Aborted, Unknown, Worker }
  pub(crate) fn recovery_required(outcome: StorageFailure) -> Error;   // kernel Error with code Conflict, details {reason, outcome}
  pub(crate) struct CheckpointWriter { store: Rc<dyn SyncStorageSession>, owner: String, generation: RefCell<String>, storage_timeout_ms: u32, outstanding: RefCell<Option<SyncStorageBatch>>, stopped: Cell<Option<StorageFailure>>, saving: Cell<bool>, inside: Cell<bool> }
  impl CheckpointWriter {
      pub fn new(store: Rc<dyn SyncStorageSession>, owner: String, generation: String, storage_timeout_ms: u32) -> Result<Self, Error>;
      pub fn can_retry(&self) -> bool; pub fn outcome(&self) -> Option<StorageFailure>; pub fn failure(&self) -> Option<Error>; pub fn calling_store(&self) -> bool; pub fn stop(&self) -> Error;
      pub async fn write(&self, changes: SyncCheckpointChanges) -> Result<(), Error>;
      pub async fn retry(&self) -> Result<(), Error>;
  }
  ```

**`main/src/worker/StorageBinding.ts`** (new, 293 lines). Error helper `unavailable(reason)` → Conflict `sync: ${reason}` `{ reason }`. Phases `SyncRecovery['state']`: `'opening' | 'active' | 'retrying' | 'failed' | 'reopen' | 'closed'` (core storage.ts). Members: constructor (InvalidArg `sync: invalid storage` when `acquire` is not a function; `storageTimeouts(storage)` validation), `state`, `canRetry`, `canDownloadCopy` (only in `reopen` after a stop with outcome `aborted`/`unknown`/none), `beginCopy()`, `recoveryFor(copy): SyncRecovery` (frozen object shared by all views; `retry` wraps `this.retry()`), `callingStore`, `failure`, `stop()` (phase `reopen`; `writer.stop()` or `unavailable('recovery-required')`), `write(changes)` (one automatic retry; then if listeners exist and the outcome is `aborted`/`unknown`, `waitForRetry`), `waitForRetry(outcome, failure)` (phase `failed`, `retryDecisionTimeoutMs` timer, notifies `onFailure` listeners), `retry()` (`unavailable('no-storage-retry')`), `beginClose()`, `open(base, cancelled, restore)` (acquire → `storage-busy` when null; load → `missing-checkpoint` when `null` and `requireExisting`; `storage-unavailable` when `undefined`; `restore(checkpoint)`; claim commit `{ version, owner: uuid, expected, generation: uuid, changes: null }`, `stale-checkpoint` or `storage-unavailable` unless `'stored'`; creates the `CheckpointWriter`; phase `active`), `wait(cancelled, action)` (per-call `storageTimeoutMs` deadline → `storage-timeout`; non-Engine errors → `storage-unavailable`; releases a late acquisition), `abandon()` (DocNotOpen `sync: restore failed`), `release(phase)` (a throwing `release` becomes `storage-release-failed`), `close()` (awaits an in-flight retry; rethrows writer failure or release error).
- Native target: `crates/epdf-viewer-host/src/sync_storage/binding.rs`, signatures in section 3.

**`main/src/storage/storageTimeouts.ts`** (new, U:storageTimeouts.ts:4-13): defaults `storageTimeoutMs = 30_000`, `workerTimeoutMs = 120_000`, `retryDecisionTimeoutMs = 300_000`; each must be a safe integer in `1..=2_147_483_647`, else InvalidArg `sync: invalid recovery timeout`.
- Native target:
  ```rust
  /// Each operation, worker reply and user decision gets its own deadline (`storageTimeouts`).
  #[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
  pub struct SyncStorageTimeouts { #[uniffi(default = 30000)] pub storage_timeout_ms: u32, #[uniffi(default = 120000)] pub worker_timeout_ms: u32, #[uniffi(default = 300000)] pub retry_decision_timeout_ms: u32 }
  pub(crate) fn storage_timeouts(t: SyncStorageTimeouts) -> Result<SyncStorageTimeouts, Error>;  // 1..=2_147_483_647
  ```

**`main/src/worker/WorkerQueue.ts`** (U:WorkerQueue.ts)
- `JobSpec.recovery?: { request; writer: StorageBinding }`, `checkRecoveryCopy?`, `onAbandoned?` (:31-39). `Job` gains `opening`, `checkRecoveryCopy`, `endCopy`, `restoring`, `waitsForReads`, `replyTimer`, `saving`, `onAbandoned` (:80-88). `writers: Map<docId, StorageBinding>`; `checkpointWriter(docId)` (:160-162).
- `enqueue` (:199-231): Conflict `sync: storage cannot call its own document` while `callingStore`; `noRecoveryCopy()` (Conflict `sync: no recovery copy available` `{ reason: 'no-recovery-copy' }`) when a copy is not allowed; `close` calls `writer.beginClose()`; `spec.recovery` only on an open with `sync.order === 'server'`, else InvalidArg `sync: recovery requires a server-ordered open`; writes `req.sync.recovery = spec.recovery.request`. `waitsForReads` for a storage-backed doc's `write`/`contentWrite`/`sync.restore`/`document.checkPasswordPermissions`.
- abort (:274-279): aborts `restoring`; a job in `saving` never sends `abort`.
- `tick` (:370-423): a stopped writer rejects queued jobs (except close and recovery copy) with its failure; recovery copy rechecks `canDownloadCopy`, `mode === 'incremental'` and the grant; reply timer `workerTimeoutMs`; a send failure that is not `not-cloneable` on a waitsForReads job stops the writer.
- `handleResponse` (:484-569): open/unlock result with a binding not locked and in `opening` runs `recover` with the job kept in line as a barrier; `checkpoint === null` releases the writer to `reopen`; `checkpoint` present: `writer.write(batch)` then `finish`, on failure reject with `writer.stop()`; a result with `sync.enqueued` or a settled `sync.answer` but no checkpoint rejects with `writer.stop()` ("A worker reporting a queue change without its checkpoint must never wake a sender"); `reject` with `recovery-required` stops the writer; close awaits `writer.close()`.
- `recover(job, binding, result, msg)` (:576-613): WireFormat `sync: worker did not identify the opening base` without `recoveryBase`; `binding.open(recoveryBase, signal, restore)` where `restore` enqueues `{ kind: 'sync.restore', effect: 'open', jobId, docId, checkpoint }` at the open's place; WireFormat `sync: unexpected restore result`; on failure `binding.abandon()`, close an abandoned open.
- `finish` (:615-): aborted job with a `resolve` still runs `onAbandoned(payload)` in a microtask.
- `shutdown` (:655-712): begins close on every writer, aborts restores, waits for `saving`, rejects waitsForReads jobs with `writer.stop()`, closes writers, rethrows the first close failure.
- `workerTimeout(job, writer)` (:709-721): copy → Conflict `sync: recovery copy timed out` `{ reason: 'recovery-copy-timeout' }`; restore → Conflict `sync: timed out restoring the checkpoint` `{ reason: 'restore-timeout' }`; otherwise `writer.stop()`.
- Native target: `NativeEngine` inner `send` (`F:…/native_engine.rs:167-214`) and `settle` (:223-). Native is FIFO (`EngineWorker`), so `waitsForReads`/`jobOrder` ordering is already satisfied; what native lacks is the per-document barrier while storage decides. Proposed: `NativeDocumentState.storage_gate: RefCell<VecDeque<Box<dyn FnOnce()>>>` plus `saving: Cell<bool>`; `send` for a storage-backed doc parks the submit closure while `saving` is set and drains it after the commit decision. Reply timers with `rt::set_timeout` (`F:crates/epdf-kernel/src/rt.rs:208`). `checkpointWriter(doc)` becomes a thread-local `WRITERS: RefCell<HashMap<String, Rc<StorageBinding>>>` beside `STATES`.

**`main/src/worker/jobOrder.ts`** (U:jobOrder.ts:13, :35-36, :121-126): `waitsForReads` jobs block on every earlier job of the document and reset the line. Native FIFO needs no port. TS only for the web (arrives by merge).

**`main/src/transport/BrowserWorkerTransport.ts`, `LazyTransport.ts`, `Transport.ts`** (U:Transport.ts:4: `NOT_CLONEABLE_REASON = 'not-cloneable'`; BrowserWorkerTransport.ts:110-121 InvalidArg `Cannot send ${operation} to the engine worker. An argument could not be cloned. Use plain data, such as a Svelte $state.snapshot() or a Vue toRaw() value.` `{ operation, reason: 'not-cloneable' }`; LazyTransport.ts:133-139 rejects one buffered pack, never an abort). TS only: `postMessage` structured clone has no Rust analog. `WorkerQueue.tick` releasing the slot after a failed send (`67e5c7c8d6`) has a native analog only if `EngineWorker::submit` can fail synchronously; it cannot today.

**`main/src/storage/indexedDBSyncStorage.ts`** (new, 447 lines). Browser adapter over IndexedDB (`embedpdf-sync`, stores `headers` and `entries` with indexes `slot` and unique `identity` `[slot, kind, key]`) and Web Locks (`navigator.locks.request(databaseName + ':' + slot, { ifAvailable: true })`), `inspect(base)`, `discard(base, generation)`, reasons `storage-timeout`, `storage-unavailable`, `invalid-checkpoint`, `storage-busy`, Forbidden `sync: storage belongs to another account`, InvalidArg `sync: invalid storage identifiers`. TS only. A native host writes its own adapter (SQLite, files) against the foreign trait in section 3; the TS one doubles as the reference implementation for its semantics.

**`main/src/index.ts`**: exports `indexedDBSyncStorage`, `IndexedDBSyncStorage`, `IndexedDBSyncStorageOptions`. TS only.

### 2.5 `packages/engine/core/src/conformance/runSyncStorageConformance.ts` (new, 199 lines)

`runSyncStorageConformance(runner, { label, makeStorage(testId, userId) })` (U:runSyncStorageConformance.ts:67-199), describe `sync storage: ${label}`, two tests:
- `exclusive claim, idempotent retry, stale generation and owner` (:81-107)
- `updates keep insertion order, removals append on reinsertion and submissions keep their positions` (:109-203)

Fixture constants: `scope = { userId: 'ann', base: { sha256: 'a'.repeat(64), sizeBytes: 2048 } }`, claim `{ version: SYNC_CHECKPOINT_VERSION, owner: 'writer', expected: null, generation: 'g1', changes: null }`, resource id `sha256-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad` with bytes `[97, 98, 99]`.
- Rust target: a conformance runner usable by any native adapter. Proposed `crates/epdf-viewer-host/src/sync_storage/conformance.rs` (or `crates/plugin-conformance` if adapters live outside viewer-host) exposing `pub async fn run_sync_storage_conformance(make: impl Fn(&str, &str) -> Rc<dyn SyncStorage>)` with the same two cases and an in-memory adapter test (`CheckpointRows` port) that runs it. Swift/Kotlin/C# adapters would run the same cases through uniffi; that is a wrapper follow-up.

## 3. Design: calling the app-supplied `SyncStorage` from Rust

### 3.1 The contract to honour (core, U:packages/engine/core/src/sync/storage.ts)

```ts
type SyncStorageBatch = { version; owner; generation } & ({ expected: string | null; changes: null } | { expected: string; changes: SyncCheckpointChanges });
interface SyncStorageSession { load(signal): Promise<SyncCheckpoint | null>; commit(batch, signal): Promise<'stored' | 'stale' | 'aborted'>; release(): void }
interface SyncStorage { acquire(scope, signal): Promise<SyncStorageSession | null>; requireExisting?; storageTimeoutMs?; workerTimeoutMs?; retryDecisionTimeoutMs? }
interface SyncRecovery { state; canRetry; canDownloadCopy; downloadCopy(); onFailure(handler: (outcome: 'aborted' | 'unknown') => void | PromiseLike<void>): () => void; retry(): AbortablePromise<void> }
```
Semantics that the Rust side must keep: `release` is synchronous; `commit` "Aborted means this attempt definitely installed nothing"; a retry of an installed generation returns `stored`; "Fence late calls after release"; "Preserve insertion order and apply resource changes atomically"; `acquire` returns null when another editor holds the slot.

### 3.2 Precedent in the fork

Every host-supplied asynchronous port in the fork lives above `epdf-engine`, on the kernel thread, and has two layers:

1. A kernel-side trait returning the kernel's `Promise` and taking an `AbortSignal`: `HostFetch::fetch(&self, url: &str, signal: AbortSignal) -> Promise<Rc<dyn FetchResponse>>` (`F:crates/epdf-kernel/src/fetch.rs:24-28`), `HttpTransport::post` (`F:crates/plugins/signature-core/src/transport.rs:70`).
2. A uniffi foreign trait that returns immediately and answers through an `Arc<Completion>` object from any thread, with an optional cancellation object: `DocumentFetcher::fetch(url, completion: Arc<DocumentFetchCompletion>) -> Arc<dyn DocumentFetchCancellation>` (`F:crates/epdf-viewer-host/src/fetch.rs:15-31`), `SignatureSigner::sign(message, completion: Arc<SignatureSignCompletion>)` (`F:crates/plugins/signature/src/ffi/ports.rs:70-82`), `SignatureTransport::post(request, completion)` (`F:crates/plugins/signature/src/ffi/transport.rs:83-90`). The completion wraps `ForeignSettle<T>` (`F:crates/epdf-ffi/src/foreign.rs:17-44`): first answer wins, `settle` hops to the kernel thread through `KernelPost`, a dropped unanswered completion rejects, `fail_with(HostFailure)` keeps the host error's code. The adapter between the two is a small struct like `NativeFetch` (`F:crates/epdf-viewer-host/src/fetch.rs:72-97`): it builds `Promise::pending()`, hands the foreign side a completion, wires `signal.on_abort` to the cancellation object and to settling with the abort reason.

Timers for the three deadlines come from the kernel: `rt::set_timeout` (`F:crates/epdf-kernel/src/rt.rs:208`) or `rt::sleep` (:393).

### 3.3 Proposed shape

Placement: `crates/epdf-viewer-host/src/sync_storage/` (`mod.rs`, `binding.rs`, `checkpoint_writer.rs`, `foreign.rs`, `conformance.rs`). Not `epdf-engine` (synchronous by design, `F:crates/epdf-engine/src/dispatch.rs:88-91`), not `epdf-kernel` (the kernel is engine-agnostic; nothing in it knows checkpoints). The checkpoint data types (`SyncCheckpoint`, `SyncCheckpointChanges`, `SyncCheckpointScope`, `StoredSyncSubmission`, `SyncStorageBatch`) come from `epdf_engine::sync` (core mapper's `checkpoint.rs`/`storage.rs`).

Layer 1, kernel-thread trait (not `Send`, like `HostFetch`):
```rust
/// An app's store for one document's server-ordered sync (`SyncStorage`).
pub(crate) trait SyncStorage {
    /// `acquire`: `None` when another editor holds the slot.
    fn acquire(&self, scope: SyncCheckpointScope, signal: AbortSignal) -> Promise<Option<Rc<dyn SyncStorageSession>>>;
    /// `requireExisting`.
    fn require_existing(&self) -> bool;
    fn timeouts(&self) -> SyncStorageTimeouts;
}
/// One exclusive reservation (`SyncStorageSession`).
pub(crate) trait SyncStorageSession {
    fn load(&self, signal: AbortSignal) -> Promise<Option<SyncCheckpoint>>;
    fn commit(&self, batch: SyncStorageBatch, signal: AbortSignal) -> Promise<StorageDecision>;
    /// Synchronous, as upstream's.
    fn release(&self);
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StorageDecision { Stored, Stale, Aborted }
```

Layer 2, uniffi foreign traits (follow `DocumentFetcher`):
```rust
#[uniffi::export(with_foreign)]
pub trait SyncStorage: Send + Sync {
    /// Reserve the slot for `scope`. Return at once; answer through `completion` from any thread.
    fn acquire(&self, scope: SyncCheckpointScope, completion: Arc<SyncStorageAcquireCompletion>) -> Arc<dyn SyncStorageCancellation>;
}
#[uniffi::export(with_foreign)]
pub trait SyncStorageSession: Send + Sync {
    fn load(&self, completion: Arc<SyncStorageLoadCompletion>) -> Arc<dyn SyncStorageCancellation>;
    fn commit(&self, batch: SyncStorageBatch, completion: Arc<SyncStorageCommitCompletion>) -> Arc<dyn SyncStorageCancellation>;
    fn release(&self);
}
#[uniffi::export(with_foreign)]
pub trait SyncStorageCancellation: Send + Sync { fn cancel(&self); }
#[derive(uniffi::Object)] pub struct SyncStorageAcquireCompletion { settle: ForeignSettle<Option<Rc<dyn kernel_side::SyncStorageSession>>> }
// methods: acquired(session: Arc<dyn SyncStorageSession>), busy(), fail_with(HostFailure)
#[derive(uniffi::Object)] pub struct SyncStorageLoadCompletion { … }   // loaded(checkpoint: Option<SyncCheckpointRecord>), fail_with
#[derive(uniffi::Object)] pub struct SyncStorageCommitCompletion { … } // stored(), stale(), aborted(), fail_with
```
`requireExisting` and the timeouts belong on the open options rather than as trait getters, to keep the foreign trait to methods only: `OpenDocumentOptions { sync: Option<SyncOrder>, sync_storage: Option<Arc<dyn SyncStorage>>, sync_storage_require_existing: bool, sync_storage_timeouts: Option<SyncStorageTimeouts>, user_id: … }`. Upstream also needs `identity.userId` and a scope; the native viewer takes scope from `ViewerConfig.scope` (`F:native_engine.rs:12-15`), so the user id must come from the open options or `ViewerConfig`. Cost: `SyncCheckpoint` and `SyncStorageBatch` must cross uniffi as records. Ordered maps cross as `Vec<entry>` and rows as JSON text, like `SyncRecord.json` (`F:crates/epdf-viewer-host/src/sync.rs:56-66`). That keeps a Swift or Kotlin adapter free of the record schema, at the price of the adapter storing opaque JSON plus a key per row.

Getting the foreign storage into `NativeEngine::open` (which only sees JSON options): register it in a kernel-thread table and pass a handle, the way bytes cross as `{"$host": n}` through `HostTable` (`F:crates/epdf-viewer-host/src/host_table.rs:14-30`). A second thread-local table `STORAGES: RefCell<HashMap<u64, Rc<dyn SyncStorage>>>` with `{"syncStorage": {"$storage": n}}` in `engine_options` (`F:crates/epdf-viewer-host/src/api.rs:167`), taken once by `NativeEngine::open`.

How the engine awaits it: `NativeEngine::open` already runs its continuation with `rt::spawn(async move { … opened.await … })` (`F:…/native_engine.rs:512-515`). The recovery flow is an `async` block there: send the open with `sync.recovery = { userId, scope }`, await the answer, read `recoveryBase`, `binding.open(base, signal, |checkpoint| send sync.restore …).await`, then build the handle. Commit after each write is in `settle` (:223-): when the reply JSON has `checkpoint`, spawn `binding.write(changes)` and keep the document's later calls parked (3.2's gate) until it settles, then resolve or reject the caller with `recovery_required(...)`. Deadlines: `CheckpointWriter::persist` races the commit promise against `rt::sleep(storage_timeout_ms)`; `StorageBinding::wait_for_retry` uses `rt::set_timeout(retry_decision_timeout_ms)`; the per-job reply timer uses `rt::set_timeout(worker_timeout_ms)` and on expiry rejects with `workerTimeout` text.

Rust tests without uniffi: an in-memory `impl SyncStorage for MemoryStorage` built on a `CheckpointRows` port (section 4) runs on the kernel executor in `crates/epdf-viewer-host` tests (`futures::executor::block_on` as `F:crates/epdf-viewer-host/src/sync.rs` tests do).

Rust-only engine tests (`crates/epdf-engine/tests`) do not need the trait at all: they drive the worker protocol synchronously (open with `recovery`, call `sync.restore` with a checkpoint from an in-memory `CheckpointRows`, apply each response's `checkpoint` to it). That covers every worker-side assertion of sync-restore, sync-checkpoint, sync-reconnect.

Alternative considered: put `StorageBinding` and `CheckpointWriter` in `epdf-engine` as runtime-agnostic code over boxed `std::future::Future`s with an injected sleep. It would let `crates/epdf-engine/tests` run sync-storage cases directly. Cost: the first async code in `epdf-engine`, a `futures`-style race helper, and a second way to express deadlines beside the kernel's. Not recommended.

Web: no Rust port. The TS engine already implements all of it. To reach it through the kernel, `syncStorage` must pass from the app to `engine.open` options without JSON: `engine-bridge.ts` `open(inputJson, optionsJson)` decodes options with `decodeText(optionsJson, host)` (`F:packages/core-wasm/src/engine-bridge.ts:806-808`), so a `{"$host": n}` handle can carry the storage object if the kernel's `documents.open` passes it through untouched. `doc.sync.pending()` and `answer()` already reach the TS handle through the generic `WasmKernel::sync_call` (`F:crates/epdf-web/src/exports.rs:769-781`). `onPending` needs a `sync_on_pending` export beside `sync_on_change` (:789-824) and a bridge `onSyncPending`. `doc.sync.recovery` is a live object with getters and methods; expose it as `call(docId, 'sync.recovery.retry')`, `security`-style getter reads (`F:engine-bridge.ts:897-906` shows the pattern for `doc.security`), and an `onFailure` subscription.

## 4. Tests

Status words: NEW (name not in O), CHANGED (body differs), MOVED (renamed or moved describe). Mechanical changes in most CHANGED tests are `sync: true` → `sync: 'client' as const` and `doc.sync.x` → `clientSync(doc).x` (`helpers/syncHandles.ts`); those need only the open option change in the Rust ports. Upstream `describe.each(['wasm', 'native'])` and `%s` variants are runtime parameterizations; the fork's Rust tests have one runtime, so each `%s` case is one Rust test, or one per non-runtime parameter.

Placement legend: `E:` `crates/epdf-engine/tests/<file>.rs` (worker half, synchronous `Host`), `V:` `crates/epdf-viewer-host` tests (native main half, storage, timers), `W:` `packages/core-wasm/test/<file>.test.ts` (kernel bridge over the TS engine, dev container), `TS-only` (no port).

### 4.1 Helpers

| Upstream helper | Content | Port |
|---|---|---|
| `helpers/syncHandles.ts` (new) | `clientSync(doc)`, `serverSync(doc)` (throw `Expected client ordering`/`Expected server ordering`), `refuse({ change, submissionId }): SyncAnswer` (`format: 'embedpdf/sync-answer'`, `version: 1`, `records: []`, `none: change.records.map(row => row.key)`, `resources: {}`) | `E: tests/common/sync_network.rs`: `OpenOptions.sync: Option<SyncOrder>` instead of `bool`, `as_user` keeps client; add `pub fn refuse(submission: &SyncSubmission) -> SyncAnswer`. `V:`/`W:` copies as needed |
| `helpers/syncNetwork.ts` (changed) | `sync: 'client'`, `clientSync(device)` | `E: tests/common/sync_network.rs` option type only |
| `helpers/CheckpointRows.ts` (new) | In-memory replay of detached batches: `effective`, `held`, `pending`, `resources`, `changes[]`; `commit(batch)`, `read(header)` | `E: tests/common/checkpoint_rows.rs` (`pub struct CheckpointRows { effective: IndexMap<String, SyncRecord>, held: IndexMap<…>, pending: IndexMap<String, StoredSyncSubmission>, resources: IndexMap<String, Vec<u8>>, changes: Vec<SyncCheckpointChanges> }`, `commit`, `read`). Also `V:` for the in-memory `SyncStorage` |
| `helpers/checkpointStorage.ts` (new) | Storage that loads one supplied checkpoint and reports each `changes` | `V:` test adapter. `E:` equivalent is "send `sync.restore` with this checkpoint and collect `checkpoint` from responses" |
| `helpers/fileSyncStorage.ts` (new) | Node file adapter: key `sha256(JSON.stringify([userId, sha256, sizeBytes, layerSha256]))`, process-wide `reservations`, v8-serialized log replayed through `CheckpointRows`, atomic `rename` | `V:` a file adapter for `sync-recovery` and the conformance run (Rust `std::fs` with `rename`). Not needed in `E:` |
| `helpers/recoveryWorkload.ts` (new) | `populate(scenario, doc, seed)` for `waiting`, `queue`, `shared`, `history`, `large` workloads shared by `sync-recovery-bench` and the browser script | `E: tests/common/recovery_workload.rs` only if the bench is ported (gated) |
| `helpers/syncWorkerTransport.ts` (new) | WorkerHost over a real `MessageChannel` with `BrowserWorkerTransport` | TS-only (structured clone, MessagePort) |

### 4.2 Test files

**`browser-worker-transport.test.ts`** (NEW file) [BrowserWorkerTransport]: `rejects a clone failure and frees the queue for the next write`; `does not retry unrelated send errors`. TS-only: DataCloneError from `postMessage`.

**`lazy-transport.test.ts`** [LazyTransport] NEW: `a buffered request that fails to send rejects alone and the worker stays usable`; `a failed buffered abort leaves the job to settle on its own response`. TS-only.

**`worker-queue.test.ts`** [WorkerQueue] NEW: `releases the slot after a failed send (%s)`. TS-only (native `EngineWorker::submit` cannot fail synchronously).

**`job-order.test.ts`** [the job order] NEW: `a stored write cannot overtake an earlier read on the same document`. TS-only (native FIFO).

**`worker-contents.test.ts`** [workers/%s]: worker bundle contents only (size limit raised in `945e29dbd8`). TS-only.

**`opening.test.ts`** (top) CHANGED: `a locked document keeps its sync choice (%s) through unlock`, now parameterized over `undefined, null, 'client', 'server'` and asserting `doc.sync.order` and `await doc.sync.pending()` is `[]` for server. → `E: sync_opening.rs` (four cases; `pending` via the new `sync.pending` kind).

**`write-transactions.test.ts`** [every write is one transaction (%s runtime)] NEW: `a direct create can retry the same operation id after rollback`; `a refusal at commit is kept instead of the staged success`; `undo and redo can each retry a rolled back change and replay a committed one`; `a rolled back no-op cannot reserve the operation id of a later edit`. CHANGED: `a failed batch before the first sync call preserves earlier records and can retry`. The fault arm gains `returnValue` (force a native call to return a number). → `E:` the existing non-sync port of write-transactions (the header of `sync_write_transactions.rs` names `write_transactions.rs`) for the four NEW (they test `stagedChanges`, not sync); CHANGED → `E: sync_write_transactions.rs`. `DocumentSession::force_commit_failure` needs a "return value" mode for `a refusal at commit is kept instead of the staged success` (upstream arms `EPDFLayer_*` to return `OBJECT_NUMBER_CEILING`, check the test body for the exact call).

**`sync-acceptance.test.ts`** [transferring resources that wait for a parent] NEW: `each writer can retain a file even when another writer has filled their byte limit`; CHANGED: `two %s replies keep their shared bytes through two snapshots`. Helper `nextLimits: Partial<BundleLimits>` replaces `nextResourceLimit`. → `E: sync_acceptance.rs` (limits ride the `sync.apply` request's `limits` field, `F:host.rs:2199`).

**`sync-after-signature.test.ts`** (top) NEW: `signing releases storage for the old base, the signed file needs a fresh open` → `V:` (storage release, `checkpoint: null` → `reopen`); its worker half (`checkpoint: null` on the `signatures.complete` reply of a storage-bound session; `startOver` leaves `paused`) → `E: sync_after_signature.rs`. NEW: `signing waits for submissions, respects cancellation and preserves retries on the signed base` → `E: sync_after_signature.rs` (`pending-submissions` on prepare/complete).

**`sync-author.test.ts`** (top) NEW: `%s apply refuses an unknown change version and still accepts a snapshot` (InvalidArg, details `{ reason: 'unsupported-version', expected: 1, received: 2 }`); NEW: `a certified document blocks %s imports even for an administrator` (replaces REMOVED `a certified document rejects even an administrator before changing any annotation`). CHANGED (mechanical `clientSync`/`sync: 'client'`): `the checked identity reaches the PDF, remote event and snapshot, leaving the input unchanged`; `a reviewer cannot edit, delete or resurrect another author’s annotation`; `only generated names get the prefix and every new sync key keeps it through a rename`; `creating a popup needs update rights on the note only when its open flag changes`; `a reviewer receives another user’s note and can reply and edit only their own work`; `a watch-only handle can receive changes with all three local actions restricted`; `peers agree on the owner of a %s import`; `a create without the writer’s agreed prefix waits for an owner`; `only an app-authorized receiver can import, even with a privileged author`; `bad author options fail the call without falling back to a trusted restore`; `a later edit arriving before the create uses the captured identity and scope when released`; `reviewers cannot claim a different group or delete an unseen key without delete rights`; `a key prefix does not enable tracking or rename an annotation from the original file`; `a checked stamp can wait for its parent with the accepted identity and bytes intact`; `reordered and repeated edits from owners, reviewers and moderators converge on a rotated page`; `a checked import verifies resource ids before a stamp can enter the document`; `a live change keeps the writer’s prefixed key and cannot be changed while queued`; `one batch can reject a forged edit and commit an authorized create`; `a malformed reply cannot block its parent on %s apply`; `a waiting popup links to the real parent when it arrives`. → `E: sync_author.rs`. Check each CHANGED body for assertion changes beyond the mechanical edit (the per-writer `waitingUsage` core change can alter expected `waiting` results).

**`sync-bench.test.ts`** (top) CHANGED: `annotation sync on the local engine`; NEW: `deleting and restoring a thread keeps both large attachments` (gated `EPDF_SYNC_BENCH_LIMITS`); NEW: `server queue at capacity` (gated `EPDF_SYNC_SERVER_BENCH`); REMOVED: `a refused thread delete leaves the PDF and keys intact`. → `E: sync_bench.rs` (gated by env var, as today).

**`sync-capacity.test.ts`** (NEW file) [checked delivery at capacity (%s)]: `a complex checked transfer fails atomically and can be delivered in smaller batches`; `another writer can continue before a deferred change is replayed with its author`; `loads a trusted client snapshot larger than the encoded manifest limit`; `two full writers, different drops and authenticated replay converge through delete and undo`; `rollback after %s restores usage, bytes and events before retry`. → new `E: sync_capacity.rs` (client order; depends on core per-writer usage).

**`sync-checkpoint.test.ts`** (NEW file) [checkpoint transactions (%s)]: `a recovered queue can accept another write and settle an older answer first`; `a batch with one accepted creation and one refusal restores only the accepted row`; `a rolled back refusal preserves the relative order of overlapping creations`; `a later refused attachment stays visible while an older submission waits`; `one blob survives repeated writes, broadcasts and out-of-order settlement`; `a hidden reply, its deleted parent and a restored parent rebuild the same waiting index`; `reloading after each transition matches an uninterrupted history`. → new `E: sync_checkpoint.rs` with `common/checkpoint_rows.rs`.

**`sync-keys-as-opened.test.ts`** [doc.sync reads each page as the file opened] CHANGED: `the file shows a wrong read: its names give these keys`; NEW: `${kind} reads the pages it needs (${writes.neverSent})` (replaces REMOVED `${kind}: never sent locally (${writes.neverSent}); it reads every page`). [doc.sync lookups] CHANGED: `on a document that syncs, a write whose kind leaves out a page it changes fails, naming the page, and reads none`; `a lookup needs doc.annotate.read`. [a changed working copy requires a new sync base] NEW: `%s rolls back with pending server edits, then succeeds after settlement`; `a server batch cannot hide edits behind a page change, in either order` (`mixed-base-change`); CHANGED: `%s pauses exchange while editing and key lookup continue`; `creating an annotation after rotation never decodes unrelated link actions`; `paused exchange keeps the keys of a renamed thread through delete, undo and redo`; `reading keys needs no download permission but exporting records does`. → `E: sync_keys_as_opened.rs` (its kind list at `F:…/tests/sync_keys_as_opened.rs:344`, :545, :1014 must gain `sync.answer`, `sync.pending`, `sync.restore`).

**`sync-layer-file.test.ts`** (top) NEW: `a late server answer names the exact layer across disk and memory opens`. → `E: sync_layer_file.rs`.

**`sync-listener-timing.test.ts`** [tracking from open] CHANGED: `snapshots read committed records without scanning the PDF, before or after a listener`; `the application cannot mutate the store through a result, event or snapshot`. [doc.sync: what a handler gets] CHANGED: `each write asked for after onChange returned; one asked for before, still running, is not sent, and the snapshot has it`; `a handler added later gets the writes asked for from then on; one added before gets them all`. [doc.sync on %s: where a handler ends] NEW: `a write still running when its handler stops is sent to it; one asked for after is not`; `every write still running when the handler stops is sent, in the order asked for`; `a handler that takes over gets the writes asked for from then on: each write goes to one of them`; `the same function, stopped and added again, gets a running write once`; `a write is sent before its own promise resolves`; `close() hands over a write still running before it resolves`; `close() hands over every write still running, in the order asked for`; `a second close() resolves after the write is handed over, as the first does`; `a close() no longer waited for still closes, and hands the running write over`; `close() does not wait for what a handler returns`; `a stop called again leaves the same function listening, when it was added again`; `a function added twice gets a write once, and listens until both have stopped`; `stopping twice, or after the document closed, does nothing`; `a closing document sends no hint of pending work: pending() could not answer it`. [the sync table at close] NEW: `a write answered, with its events still to come, is handed over when the close is answered`; `it goes to the handlers that listened as it was asked for, and once`. [doc.sync: tracking without a listener] CHANGED: `keeps the same records with and without a listener from open`.
Placement: listener semantics live in three clients. The NEW "where a handler ends" and "the sync table at close" tests need concurrency (a write still running while the stop or close is called), which the synchronous `client.rs` cannot express: a `Host` call returns before the next starts. → `V:` (native `NativeSync`, kernel promises, `EngineWorker` with `stop_at` hooks as `F:crates/epdf-viewer-host/src/sync.rs:909-927`) for the NEW ones; `E: sync_listener_timing.rs` for the CHANGED ones. "Function added twice" and "stop called again" are about JS function identity; in Rust a listener is an `Rc`; port them with `Rc::ptr_eq` identity or record as not applicable. `W: document-sync.test.ts` needs only `closing a document drops its sync subscription` re-checked against the new close semantics.

**`sync-opt-in.test.ts`** [choosing whether to track when opening a local document] NEW: `invalid sync option %s fails before opening`; `a literal order is available inside a named function and across views` (TS typing, TS-only); `apply points callers to parseSyncSnapshot for snapshot JSON in %s order`; `omitting sync skips key scans and preserves editing and undo` (replaces REMOVED `sync %s skips key scans and preserves editing and undo`); `JavaScript calls outside the chosen order (%s) report a sync conflict` (`wrong-sync-order`; the native client can mirror it); CHANGED: `the original open choice applies to every handle, including after a queued open`. [an opted-in document before its first sync call] NEW: `server ordering retries an injected read failure without queuing a partial write`. [a document whose sync is used] CHANGED: `with a handler from before the write: the failure refuses the write, and the sync goes on`. → `E: sync_opt_in.rs` except the TS-typing one; `invalid sync option` → `V:` (`NativeEngine::open` validation) and `E:` (host rejects an unknown `order`).

**`sync-real-engines.test.ts`** [doc.sync: onChange] CHANGED: `each local write's records, once its events are published; stop ends them`; `a handler that throws is reported; the write stands and the other handlers get the change`; `a write sync has nothing to send for sends nothing`. [doc.sync with no server, on real engines] CHANGED: `ends every device the same after random edits delivered in any order, some twice`. Mechanical. → `E: sync_real_engines.rs`.

**`sync-reconnect.test.ts`** (NEW file) (top): `replay of a lost acceptance after two restarts preserves a newer broadcast`; `a lost refusal stays refused after access returns and the original attachment survives offline`. → new `E: sync_reconnect.rs` (restarts as close + reopen with `sync.restore` from `CheckpointRows`); the "access returns" part may need `V:` if it relies on storage refusing during the outage. Read the body before choosing.

**`sync-record-store.test.ts`** (top) CHANGED: `editing one key never enumerates the standing records or unrelated waiting links`; `a failed transaction restores waiting links, record identities and shared resource counts`; `a deferred author check keeps its own copy of the input and identity`; NEW: `one batch keeps a single private copy of the author for deferred checks`. Changes track the new core tables `unresolved`, `waitingUsage`, `waitingReferences` and the removal of `waitingCount`. → `E: src/features/sync/tests/record_store.rs` (in-crate). The NEW one asserts object identity (`toBe`) of the shared author; in Rust, `Rc::ptr_eq`.

**`sync-recovery-bench.test.ts`** (NEW file) (top): `one unrelated write while 100 checked writers have 10,000 early replies` (gated, scenario `waiting`); `offline recovery at scale` (gated). → `E: sync_bench.rs` gated case for the first (worker-only); the second needs storage → `V:` gated or skip.

**`sync-recovery.test.ts`** (NEW file) (top): `a Node file restores offline across runtimes and isolates the same document by account and layer`; `only an identified server writer with current access can touch the store`; `recovery deadlines are validated before acquiring a slot`; `recovery keeps the file permissions and explicit overrides on %s`; `a file denying comments refuses recovery before storage at %s`; `password retries leave storage untouched until access is known, then reads wait for the claim`; `a %s checkpoint or claim leaves the slot reusable`; `a late acquisition after %s releases its lock without a read`; `closing a document waits for an in-flight storage retry before releasing the slot`; `release failures report an error without stranding another open of the same ID`; `a recovery copy preserves the signed revisions and both approval signatures`; `a change of base releases the old claim and recovery waits for reopen`. → `V:` (file adapter). The worker-side checks inside `only an identified server writer…` and `a file denying comments refuses recovery before storage at %s` (InvalidArg `sync: recovery requires an identified server writer`, `PermissionDenied`, `ProtectedDocument`) also get `E:` cases in a new `sync_restore.rs`.

**`sync-refusal.test.ts`** (NEW file) [server refusals on %s]: `a refused creation leaves no original or tombstone`; `editing and confirming a single note need no full annotation list`; `an over-budget transaction rolls back without losing an earlier capture`; `a server delete keeps %s attachments outside the pending budget`; `dropping a local edit discards its capture with the PDF write`; `a refused import removes the new thread and leaves the existing one alone`; `a refused batch puts back the first version without the undo record`; `a cancelled settlement leaves the edit and its capture available to retry`; `the first edit undone before either answer needs no extra write`; `a confirmed row held behind two edits wins even after both are refused`; `a refused popup creation rolls back the shared open flag on an existing note`; `a restored popup takes the current open flag and leaves its parent edit alone`; `two refused deletes keep page order when their answers arrive in submission order`; `restoring a reply after its parent returns preserves its private fields and link`; `an answer settles one submission even when a local operation id is reused`; `a cancelled middle answer keeps the original delivery order and every byte`; `a corrupt deferred row, a wrong base or a partial decision cannot settle a batch`; `a server correction at the provisional revision takes effect and is not echoed`; `a confirmed deletion is in the snapshot behind a visible undo`; `a broadcast is confirmed while the submission stays pending`; `pending copies can be transferred without losing the drawing needed for an older answer`; `answers cannot borrow a different submission’s bytes or supply a bad hash`; `a full queue rolls back the edit and accepts the same edit once a slot opens`; `a refused replacement restores the last confirmed stamp with its drawing`; `a saved stamp keeps its original drawing after a replacement is refused`; `a provisional reply comes back before its own answer under its original ref`; `a refused move relinks both parents without changing their attribution`; `restoring one delete respects the order chosen before the delete`; `refusing a deletion of a saved attachment restores its original bytes`; `a refused edit on a shared appearance preserves the other annotation`; `refusing an edit never brings back a separately deleted popup link`; `refusing a parent delete restores its original popup under its own key`. → new `E: sync_refusal.rs`. "Single note need no full annotation list" uses the call-count probe (`features/sync/probe.rs`). "Cancelled settlement"/"cancelled middle answer" use a `CancelToken` cancelled mid-call (pattern in `sync_rollback.rs`).

**`sync-remote-reads.test.ts`** (NEW file) [reading remote edits (%s)]: `%s updates never rescan the page after each write` (`individual`, `combined`). → new `E: sync_remote_reads.rs` with the call-count probe (the `singleRead` view).

**`sync-restore.test.ts`** (NEW file) [restoring at open (%s)]: `the first read restores an out-of-order answer with no synthetic edits, then a late answer wins`; `two restarts keep both the visible replacement and the bytes needed for the original retry`; `a refused attachment replacement restores the confirmed file dates after restart`; `a %s restores the file note, popup and reply after two refusals`; `a file edit undone before closing can still be refused after reopening`; `an inline annotation regains its file key and appearance after a refused delete`; `unlock restores once after a wrong password and wakes an existing sender`; `a failed restore leaves the same ID reusable and the saved generation intact`; `the competing popup waits across a restart and takes the link when the winner goes`; `a parked open rechecks the writer at unlock and cannot expose the PDF on failure`; `certification blocks recovery even under the wildcard grant`; `a refused %s deletion restores the stack of overlapping confirmed squares`. (top): `native recovery also works with a file-backed layer`. → new `E: sync_restore.rs` (all worker-observable). "wakes an existing sender" and "same ID reusable" have a main-half part → mirror in `V:`.

**`sync-save-load.test.ts`** [doc.sync: save and load (engine-local, wasm runtime)]: mechanical. → `E: sync_save_load.rs`.

**`sync-server-worker.test.ts`** (NEW file) [server jobs on %s]: `a replay queues nothing, a correction emits one remote event and no undo entry`; `a shared drawing transfers once per read and a confirmed answer has no event`; `an answer from a previous open is ignored and cannot settle a new write using the same id`; `a client session rejects both server jobs` (InvalidArg `sync: this document uses client ordering`). → new `E: sync_server_worker.rs` (talks to the host directly, which is exactly what this upstream file does to `WorkerHost`).

**`sync-server.test.ts`** (NEW file) [server ordering through %s]: `the reference backend restores confirmed attachment bytes and dates on a refused replacement`; `a server refusal of a note edit also rolls back its new popup`; `an abort after worker commit still wakes the sender`; `one throwing sender cannot consume an edit or silence another subscriber`; `subscription catches an in-flight write after events and a later subscriber sees older work once`; `the latest confirmed edit wins over reordered answers, retries and a lost response`; `persisted submissions survive close for delivery, while a snapshot holds confirmed rows only`; `a refused delete preserves the ref, stacking and earlier undo of a confirmed %s square`; `a refused update followed by a refused delete restores the confirmed values`; `a newer confirmed edit wins while a refused delete keeps its place`; `a refused update restores raw popup links, undo does not remove a later change`; `an open popup and a reply both return to the original note when refused`; `a replay queues nothing and answer input is captured before delivery`; `replacing an attachment keeps the original bytes until their own answer arrives`; `unknown protocol versions cannot apply a broadcast or settle a submission`; `malformed, checked and cancelled responses leave the whole submission available for retry`; `without %s, an edit cannot leave a stranded submission` (`syncDeliveryError`). The `%s` is "through" a transport (inline vs. worker). → new `E: sync_server.rs` for the record/PDF outcomes, with the "reference backend" (a server answering by core rules, check whether upstream ships it in `engine-core/conformance` or the test file) ported under `tests/common/`. The `onPending` sender ones (`an abort after worker commit still wakes the sender`, `one throwing sender…`, `subscription catches an in-flight write…`) → `V:`.

**`sync-storage-conformance.test.ts`** (NEW file): runs `runSyncStorageConformance` with `label: 'Node file'` over `fileSyncStorage`. Cases are those of 2.5. → `V:` conformance runner over the Rust file and memory adapters.

**`sync-storage-browser.mjs`** (NEW): Chromium/Playwright run of IndexedDB recovery and conformance. TS-only.

**`sync-storage.test.ts`** (NEW file, 1200 lines) [publishing a checkpoint (%s)]: `three child-first transfers retain files, stack and outstanding decisions across reopen`; `shared views and senders wait, a second document renders and writes (messages %s)`; `an answer with no PDF writes waits for storage, and a duplicate changes nothing`; `undo, redo, import, held broadcasts and refusals survive a restart, replay is free`; `an aborted caller never sends early, a runtime write and close keep their place`; `one automatic retry resumes the original edit after %s`; `a user retry releases the original result, events, reads and sender once across views`; `a separate copy saves local fields and the rejected edit without publishing it (%s)`; `a definite abort pauses all views, retry stores the exact batch even after transfer`. (top): `a pending recovery decision is bounded by %s`; `aborting the caller during the recovery decision does not cancel persistence`; `a lost storage reply can be retried idempotently without overwriting a newer writer`; `a timeout is bounded and a late commit loses to the new claim`; `shutdown waits for a sent write and reports storage failure`; `a native rollback publishes nothing and retrying the same operation stores one submission`; `a timed-out restore leaves the previous generation available for a slower reopen`; `a short storage timeout does not end a metadata write, first sync or user decision`; `a queued copy checks eligibility again when the worker is ready (%s)`; `a recovery copy excludes storage retry until the worker replies or times out (%s)`; `a late worker response cannot publish a timed-out edit or hold a second document`; `a write that fails to clone leaves checkpoint storage active for the next write` (TS-only: clone); `a transport failure cannot publish an unstored submission (%s)`; `the adapter cannot call its own document or close it while committing`; `multiple hosts and concurrent readers stay isolated during a native storage wait`; `changing the storage version fences the previous owner even when the generation matches`; `a post-commit failure never exposes the changed PDF to a reader or sender`. → `V:` (new `crates/epdf-viewer-host/src/sync_storage/tests.rs` or `tests/sync_storage.rs`), except the clone one. Worker parts with a direct `E:` mirror: `three child-first transfers…`, `undo, redo, import…survive a restart`, `an answer with no PDF writes…` (checkpoint present with no `written`), `a native rollback publishes nothing…` (no `checkpoint` on a rejected job; `recovery-required` override after commit), `a post-commit failure…` (`recovery-required` `outcome: 'worker'`).

**`sync-undo.test.ts`** [undo with %s delivery] CHANGED: `a change to the modification date alone still prevents removal` (mechanical). → `E: sync_undo.rs`.

### 4.3 core-wasm vitest

No upstream test maps to core-wasm directly. New fork tests are needed in `W: packages/core-wasm/test/document-sync.test.ts` (or a new `document-sync-server.test.ts`) once the bridge carries server order: `sync: 'server'` open through `documents.open`, `pending()`/`answer()` through `sync_call`, `onPending` through a new export, `wrong-sync-order` and `sync-disabled` reasons, `order` read, and, if `syncStorage` crosses the bridge, one restore across a kernel restart with an in-memory storage. The existing `opt-in off answers sync-disabled` test must accept the new message `open with sync: 'client' or 'server' to exchange annotations` (`U:LocalDocumentSync.ts:310`); the native `sync_disabled()` text (`F:…/native_engine.rs:356-359`, "open with sync: true to exchange annotations") must change to match.

## 5. Port order, dependencies, and what stays TS-only

### 5.1 Order

1. Core first (other mapper): `checkpoint.rs` types and `MAX_SYNC_SUBMISSIONS = 1000`, `SYNC_CHECKPOINT_FORMAT = 'embedpdf/sync-checkpoint'`, `SYNC_CHECKPOINT_VERSION = 1`, `storedSyncSubmissionOf`, `syncCheckpointOf`, `syncSubmissionBytesOf`; `storage.rs` batch/scope types; `assertSyncAnswer`, `assertSyncVersion`, `assertSyncInput(…, 'envelope')`; `SYNC_OUTGOING/INCOMING_CAPABILITIES`; state tables `unresolved`, `waitingUsage`, `waitingReferences` and `emptySyncState(order)`; `planLocalChange({ submissionId })`, `planSyncAnswer`, `planSyncCheckpoint`, `readSyncCheckpoint`, `syncDraftOf`, `SyncDocumentView.resourceBytesOf`, `fileOf` semantics.
2. Ledger staging (`stagedChanges`, upstream `b57b482c2d` "Keep change results and undo records only after the PDF transaction commits"). Independent of sync, touches every write. Port with write-transactions NEW tests. Do it early: storage depends on "only committed changes count".
3. `journal.rs` `changes()`; `record_store.rs` order + new tables; `submissions.rs`; `SyncTracker` order plumbing, `has_pending`, `assert_no_pending`, `mixed-base-change`, `check_base`, `enqueued`, `pending_submissions`, `answer`; host `SyncOpenRequest.order`, `sync.pending`, `sync.answer`, `syncDeliveryError`, signature/flatten guards. Tests: `sync_server_worker.rs`, the non-refusal parts of `sync_server.rs`, `sync_keys_as_opened.rs` NEW, `sync_opening.rs`, `sync_opt_in.rs`.
4. Refusal restore: `watch.rs` `changing`, call sites (create batch, update, revert, delete with signal), `original.rs`, `session_view.rs` `file_of`/`single_read`/`resource_bytes_of`, `write_plan.rs` revert and restore-before-create, `retain_resources`/`retain_originals`. Tests: `sync_refusal.rs`, `sync_remote_reads.rs`, rest of `sync_server.rs`.
5. Checkpoints in the worker: `checkpoint_writer.rs`, tracker `track_checkpoints`/`checkpoint_changes`/`restore`/`place_recreated`/`storage_bound`, host `recovery` auth in `keep_sync`, `restoring`, `sync.restore`, `recoveryBase`, unlock verify, `disposeSession`, response `checkpoint` field and `recovery-required` override. Tests: `sync_checkpoint.rs`, `sync_restore.rs`, `sync_reconnect.rs`, `sync_layer_file.rs` NEW, `sync_after_signature.rs` NEW.
6. Client-side listener semantics (`listenings`, deliver at stop/close, shared close) in `client.rs`, `native_engine.rs`; `onPending`; `order`; uniffi surface. Tests: `sync_listener_timing.rs` CHANGED, `V:` NEW listener tests.
7. Native storage: `sync_storage/` (kernel trait, foreign trait, `CheckpointWriter`, `StorageBinding`, timeouts), `NativeEngine` open recovery flow, per-document storage gate, reply timer, recovery copy (`downloadBuffer` with `checkRecoveryCopy`), shutdown. Tests: `V:` sync-storage, sync-recovery, conformance.
8. Web bridge: kernel `on_sync_pending`/`sync_order`, `epdf-web` exports, `core-wasm` `sync.ts` and `engine-bridge.ts` members, `syncStorage` pass-through. Tests: `W:`.
9. Swift/Kotlin/C# wrappers over the new uniffi surface (outside this map).

Steps 3 to 5 are `epdf-engine` only and testable with `cargo test -p epdf-engine` in the dev container. Steps 6 to 8 touch `epdf-viewer-host`, `epdf-kernel`, `epdf-web`, `core-wasm`.

### 5.2 TS-only, with reasons

| Upstream piece | Why no Rust port |
|---|---|
| `main/src/storage/indexedDBSyncStorage.ts`, `main/src/index.ts` exports | Browser IndexedDB and Web Locks. The web runs the TS engine, which has it after the merge. Native apps write their own adapter against the foreign trait |
| `main/test/sync-storage-browser.mjs` | Playwright/Chromium script |
| `main/src/transport/BrowserWorkerTransport.ts`, `LazyTransport.ts`, `Transport.ts` (`not-cloneable`) | `postMessage` structured clone; native has no clone step and `EngineWorker::submit` cannot fail synchronously |
| `main/src/worker/jobOrder.ts` (`waitsForReads`) | Native runs FIFO on one `EngineWorker` thread (`F:crates/epdf-viewer-host/src/engine_worker.rs:1-10`) |
| `core/src/wire/flatten.ts` reserved segments | No Rust flatten exists; prototype pollution is JS-only |
| `LocalEngine.ts`/`LocalDocumentHandle.ts`/`LocalEngine` contract generic overloads (`LocalDocumentHandle<Sync>`) | TypeScript inference only; Rust exposes `order()` |
| Tests: `browser-worker-transport.test.ts`, `lazy-transport.test.ts` NEW, `worker-queue.test.ts` NEW, `job-order.test.ts` NEW, `worker-contents.test.ts`, `sync-opt-in` `a literal order is available inside a named function and across views`, `sync-storage` `a write that fails to clone leaves checkpoint storage active for the next write`, `helpers/syncWorkerTransport.ts` | As above |

### 5.3 Open questions

1. Wire spelling of `checkpoint` (ordered pairs plus payload indexes, section 2.2) is a fork decision; record it as a kept divergence.
2. Native user identity: upstream requires `identity.userId` for storage. `OpenDocumentOptions` has no identity today; decide whether it comes from `ViewerConfig` or per open.
3. Default scope wording changed upstream ("follow the file's permission flags"); the native fat-mem default is `["*"]` (`F:host.rs:3345`). Out of sync scope but in this range.
4. `keptAside` identity diff in `SyncCheckpointWriter.changes` depends on how the core port represents `SyncServerState.kept_aside` (`Rc` rows or values).
5. Listener tests that rely on JS function identity (`a function added twice gets a write once…`, `a stop called again leaves the same function listening…`): port with `Rc::ptr_eq` or record as not applicable.
6. The core-wasm bridge files (`sync.ts`, `engine-bridge.ts`) are fork-owned TS; the no-TS-changes rule covers `packages/**` upstream code only, so they may change (settled, see the plan).
