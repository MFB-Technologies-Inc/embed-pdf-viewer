# Decisions, upstream catch-up 2026-12-18

One entry per decision or known-red item, in job order. Details are in each job's report under
`reports/`.

## Known red

| Entry | What stays red | Owner |
|---|---|---|
| CU-C2-D1 | Four `@embedpdf/engine` wasm signature cases | the first wasm payload built on R1218 (CU-C12's train); a local one passes them, see CU-C8-D3 |
| CU-C2-D2 | Harness case `a-failed-open-rejects-on-its-turn` | CU-C6c (resolved, see CU-C6c-D5) |
| CU-C6c-D5 | `crates/plugin-conformance/tests/kernel.rs` against the committed `kernel/turns.json` and `kernel/lifecycle.json` | CU-C6d |
| CU-C8-D4 | `tooling/dotnet-parity` gate: its manifest pins a binding source and payload the tree no longer has | CU-C12, once a payload built on R1218 is published |

## Decisions

### CU-C2-D1: the wasm payload predates the `%%EOF` fixes

`signatures.test.ts` "sign: a file that ends at "%%EOF" with no line ending is signed" and "sign: a
saved edit of such a file keeps its revisions, and is signed after" fail for both `bytes` and
`layerBytes` on the wasm runtime. The payload in `packages/engine/runtime/npm/wasm32/lib` is the
published `432e73ec0ae8452c`, built before runtime #157 and #162; `runtime-payload-hash.sh` at
R1218 gives `be1a6e4630604d2b`, which is not published. The native addon in
`packages/engine/runtime/npm/linux-arm64/lib` was rebuilt on `2efde111cd` during CU-C1, so the
native cases pass. We leave the four red rather than build a payload here: no step of CU-C1 or
CU-C2 asks for one, and CU-SE5 ports the Rust side of the same two cases
(`runSignatureConformance.ts:908`, `:944`). The cost is four known failures in every
`@embedpdf/engine` run until the payload exists. See [`reports/CU-C1.md`](reports/CU-C1.md) and
[`reports/CU-C2.md`](reports/CU-C2.md).

### CU-C2-D2: the failed open settles one turn later

`pnpm --filter @embedpdf/tooling-plugin-conformance run test:harness` fails
`tooling/plugin-conformance/test/harness.test.ts:346`, case `a-failed-open-rejects-on-its-turn`:
measured `1:12:@@settled`, pinned `1:11:@@settled` at
`tooling/plugin-conformance/test/harness.test.ts:288`. Upstream's `packages/core/main/src/kernel.ts`
now awaits on the open path for the viewer sync connection. The regenerated `kernel/turns.json`
shows the same shift. CU-C6c re-baselines the pin with the Rust kernel's sync connection; CU-C6d
regenerates the kernel vectors. Until then the harness has one known failure.

### CU-C3c-D1: `answer-bare.json` stays, as an answer with `resources: {}`

Map-core §3.2 drops the sync fixture `answer-bare.json` because no bare answer exists any more:
upstream refuses an answer without `resources` (`packages/engine/core/test/sync/codec.test.ts:440`)
and reads one with `resources: {}` (`codec.test.ts:415-416`).
CU-C3c kept the file and redefined it as the answer that leaves out the bytes its submission holds,
`resources: {}`, which is the new answer form a bare answer maps to. The round trip still checks
it against upstream's own writer. See [`reports/CU-C3c-codec-round-trip.tsv`](reports/CU-C3c-codec-round-trip.tsv).

### CU-C4a-D1: `epdf-capi` keeps forcing `["*"]`

P-7 changed the default scope of an open that names none, on the engine
(`crates/epdf-engine/src/host.rs`, `open_fat_memory`) and in the viewer host
(`crates/epdf-viewer-host/src/native_engine.rs`, `NativeEngine::with`).
`crates/epdf-capi/src/operations.rs:54` sets `["*"]` on every open itself. That is a fixed
choice for a read-only surface (open, list, text, geometry, render, search), not a default, so
P-7 leaves it as it is.

### CU-C4b-D1: the host works out a server write's delivery error itself

Upstream's main thread decides whether a server-ordered write may queue a submission
(`withSyncAsk`, `packages/engine/main/src/document/LocalDocumentSync.ts:591-611`) and sends the
answer to the worker as `syncDeliveryError`, which `SyncTracker.beginJob` keeps
(`packages/engine/services/src/worker-host/WorkerHost.ts:628-630`). A native host has no main
thread in front of it, so `sync_delivery_error` in `crates/epdf-engine/src/host.rs` takes a
`syncDeliveryError` the request carries, and otherwise refuses with the first of the four sync
rights (`doc.annotate.read`, `doc.download`, `doc.annotate.modify`, `doc.annotate.import`) the
session lacks. It never applies to `sync.answer` or `sync.apply`. The cost: the rule lives in two
places, and a caller can't let a server write through without those rights by leaving the field
out.

Upstream attaches `syncDeliveryError` only when `ask.sendsNothing` holds and the request carries an
`opId` (`LocalDocumentSync.ts:597`). The Rust host checks every write and never asks about
listeners. The two agree. `sendsNothing` means no `onChange` listener
(`LocalDocumentSync.ts:146`), and `onChange` refuses a server-ordered document
(`requireTable('client')`, `LocalDocumentSync.ts:472-473`), so under server order the condition
is always true. The `opId` half holds too: `begin_write` refuses a write that names no `opId`
(`op_id_of`, "the write names no 'opId'"), so every write that reaches `begin_job` has one.

### CU-C4b-D2: `onPending` fires at once when a submission already waits

Upstream calls a new `onPending` handler on a later microtask when work is already pending
(`LocalSyncTable.onPending`, `LocalDocumentSync.ts:112-129`). The Rust `LocalSyncTable::on_pending`
in `crates/epdf-engine/src/features/sync/client.rs` calls it before it returns: a host answers each
call before the next starts, and there is no microtask queue to defer to. A handler that sends
synchronously now runs inside the `on_pending` call.

### CU-C4b-D3: a closed document asked for the wrong order says `wrong-sync-order`

Upstream's `requireTable` checks that the view is open first and answers `DocNotOpen`
(`LocalDocumentSync.ts:305-307`), then the order. `LocalDocumentSync` in Rust has no closed flag;
it checks the order, then the host refuses a closed document with `DocNotOpen`. So a call of the
right order on a closed document still answers `DocNotOpen`
(`crates/epdf-engine/tests/sync_server.rs`, the port of `sync-server.test.ts:367`), and only a
call of the wrong order answers `wrong-sync-order` instead.

### CU-C4b-D4: submissions own their bytes

Upstream's `SyncSubmissions` entries are views on the tracker's byte map, and `retainResources`
keeps those bytes while a submission names them (`SyncTracker.ts:1093`,
`internal/SyncSubmissions.ts`). `crates/epdf-engine/src/features/sync/submissions.rs` keeps a copy
of each submission's bytes in its `SyncChange.resources`, and `SyncTracker::answer` puts them back
in the tracker's map before it writes, so an answer that leaves out bytes its submission sent still
writes them. CU-C4c's `retain_resources` charges the queue through `SyncSubmissions::retain`. The
cost is a second copy of a submitted resource while the tracker also holds it.

### CU-C4b-D5: `null` and an absent `sync` both mean no sync

Upstream's `OpenOptions.sync` tells `undefined` from `null`, and `doc.sync.order` is `null` for
both (`packages/engine/main/test/opening.test.ts:39`, `sync-opt-in.test.ts:192`). The Rust
`OpenOptions.sync` is an `Option<SyncOrder>`, and `SyncOrder::from_option` maps both an absent
option and JSON `null` to `None`; the open then sends no `sync`. The two upstream cases are two
Rust tests on the same input (`crates/epdf-engine/tests/sync_opening.rs`).

### CU-C4d-D1: the reply's `checkpoint` is ordered pairs, its bytes trailing payloads

Upstream's worker resolves a committed write with `checkpoint: SyncCheckpointChanges | null`
beside its result (`WorkerHost.ts:1008-1022`), and structured clone carries its `Map`s and
`Uint8Array`s. JSON has neither, so the Rust envelope spells it (P-5):

```
"checkpoint": { "effective": [[key, row | null]], "keptAside": [[key, row | null]],
  "pending": [[submissionId, StoredSyncSubmission | null]],
  "resources": { "<id>": { "payload": n } }, "released": ["<id>"] }
```

It sits at the envelope's top level beside `result`. Each table is a list of `[key, value]` pairs
in the `Map`'s order, and `null` removes the entry. Each resource names a payload, appended after
the result's own payloads (`checkpoint_wire` in `crates/epdf-engine/src/host.rs`). `checkpoint:
null` means the write ended the storage claim, as `signatures.complete` does. An absent field
means the write changed nothing storage holds. `sync.restore` takes its checkpoint's `resources`
in the same `{ id: { payload } }` shape as `sync.answer`. The cost is a client that rebuilds the
`Map`s from pairs; `LocalDocumentSync` keeps the raw value behind a hidden `take_checkpoints`
until CU-C5b's storage binding reads it.

### CU-C4d-D2: a retained resource with no bytes fails the write

Upstream's `SyncCheckpointWriter.changes` copies `resources[id]` from what `bytesOf` found, and an
id it did not find becomes `undefined` in the batch (`internal/SyncCheckpointWriter.ts`). The Rust
`SyncCheckpointWriter::changes` in `crates/epdf-engine/src/features/sync/checkpoint_writer.rs`
refuses instead, with `Unknown` "sync: missing retained resource <id>", before the native commit.
A batch that names a resource it cannot carry would store a generation that cannot restore. The
check is defensive and no input reaches it today: every id left to look up belongs to a row the
writer reads, and `SyncTracker::bytes_of` already refuses an id it cannot find, with `Unknown`
"sync: the bytes of resource <id> are not known".

### CU-C4d-D3: a parked open's unlock check runs inside the unlock

Upstream verifies the requested password mode inside `unlockWith(password, verify)`, and a failed
verify parks the session again (`WorkerHost.ts:2613-2658`). Rust gains
`SessionRegistry::unlock_parked_checked`, which keeps a copy of the parked bytes, layer and
authority (`DocumentSession::parked`) and restores them with `DocumentSession::repark` when the
check fails. The cost is a second copy of the parked bytes for each unlock attempt, held until the
check answers; a `PERF` comment marks it at the call. The case that needs it is
`unlock_restores_once_after_a_wrong_password_and_wakes_an_existing_sender` in
`crates/epdf-engine/tests/sync_restore.rs`: the user password with `mode: 'owner'` must leave the
document locked.

### CU-C5b-D1: native storage needs only `user_id` of the identity

Upstream's `Identity` also carries `email`, `title`, `organization` and `organizationalUnit`
(`packages/engine-core` at 401af2f8db), and `LocalEngine.open` refuses `syncStorage` unless
`identity.userId` is non-blank text (`LocalEngine.ts:170-180`). The native `SyncIdentity` keeps
`user_id`, `display_name`, `group_id` and `groups`; CU-C5b adds none of the four. Storage reads
only `userId`, which `NativeEngine::open` checks with upstream's words, `InvalidArg` "syncStorage
requires server order and identity.userId" (`crates/epdf-viewer-host/tests/sync_recovery.rs`,
`only_an_identified_server_writer_with_current_access_can_touch_the_store`). The cost is an app
that sets the other fields on the web and finds no place for them natively; a later task adds them
if a native caller needs them.

### CU-C5b-D2: a storage-backed document's calls wait in a per-document line

Upstream's `WorkerQueue` holds every job on the main thread and sends one when `jobOrder` lets it
(`waitsForReads`, `WorkerQueue.ts:169-425`). The native worker already answers in the order it is
sent, so `crates/epdf-viewer-host/src/sync_storage/gate.rs` only decides when a call of a
storage-backed document is sent: a mutation, the restore and the unlock check wait for every call
of their document already out and hold back the rest until stored; a close waits for everything
before it. Documents without storage keep no line. Two consequences differ from upstream. A
recovery copy is sent at once unless a mutation holds the line. The recheck of `a queued copy
checks eligibility again when the worker is ready` (`sync-storage.test.ts:934`) is ported
(`Route::Copy`, run again in `dispatch` in `crates/epdf-viewer-host/src/native_engine.rs`), but its
waiting condition is unreachable natively: a copy is only allowed in `reopen`, where every call but
a close is refused, and no other document's call can keep it waiting. So the recheck has no test.
And a call the worker drops unanswered after its abort
still leaves the line, through a drop guard on its reply. Tests that lose, delay or change a reply
use `native_engine::intercept_replies`, a hidden hook standing in for upstream's transport spies.

### CU-C5b-D3: the storage traits live on the kernel thread

Upstream's `SyncStorage` and `SyncStorageSession` are plain objects on the main thread. The Rust
`StorageBackend` and `StorageSession` (`crates/epdf-viewer-host/src/sync_storage/mod.rs`) are `Rc`
traits on the kernel thread, answering with kernel promises; CU-C5c adapts the foreign traits to
them. An open names its storage as `{"$storage": n}` from `register_storage`, as bytes cross as
`{"$host": n}`. `StorageSession::release` answers `Result<(), Error>` where upstream's may throw;
an `Err` becomes `storage-release-failed` at close. One kernel thread holds one viewer engine, so
`multiple hosts and concurrent readers stay isolated during a native storage wait`
(`sync-storage.test.ts:1135`) runs as two storage-backed documents of one engine, and `a Node file
restores offline across runtimes` (`sync-recovery.test.ts:48`) closes its first document where
upstream destroys the first engine.

### CU-C5c-D1: the foreign checkpoint records keep the version and spell the change once

map-wrappers §5.1 sketches `SyncStorageBatch` without `version` ("added on the way out"),
`SyncCheckpoint` without `format` and `version`, and `StoredSyncSubmission` with both
`change_json` and `resource_ids`. The records in
`crates/epdf-viewer-host/src/sync_storage/foreign.rs` differ in three ways. The batch carries
`version`, because upstream's contract has the adapter compare it (`storage.ts:21-27`) and its
reference adapter answers `stale` on a mismatch (`fileSyncStorage.ts:44`). The checkpoint carries
`format` and `version`, so a slot written by another version reaches the worker's checkpoint reader
as it is and is refused there (`invalid-checkpoint`) instead of being read as the current one. A
stored submission carries `change_json` only: upstream's stored change already lists its resource
ids (`stored_change_of`, `crates/epdf-engine/src/sync/checkpoint.rs`), and a second list could
disagree with it. Row and change text that is not JSON crosses into the engine as a JSON string,
which the worker's reader refuses. The cost is three more fields an adapter stores and gives back
unchanged.

### CU-C5c-D2: an open names its foreign storage through `OpenDocumentOptions.sync_storage`

map-wrappers §5.1 offers a separate `open_document_with_sync_storage` per open path, or one object
in the options that it calls `SyncStorageBinding`. The options carry `sync_storage:
Option<Arc<SyncStorageConfig>>`, a UniFFI object built from the `SyncStorage` trait and its
`SyncStorageOptions`, so `open_document`, `open_layer_document` and `open_url` take it alike and the
record keeps its `Debug`, as `ViewerConfig.feedback` does. It is named `SyncStorageConfig`, not the
map's `SyncStorageBinding`, because `StorageBinding` is already the per-open binding
(`sync_storage/binding.rs`) and this object is only the storage and its options; CU-C9 to CU-C11
build against `SyncStorageConfig`.

`engine_options` registers the storage on the kernel thread with `register_storage` as
`{"$host": "syncStorage", "$storage": n}`; the table stays in `sync_storage/mod.rs` rather than
moving to `host_table.rs`, as the brief places it. The entry lives as long as the tab, not the
engine open: the kernel now holds the `$host` values of an open's engine options with its record,
as it held the input's (`HostHold::of`, `crates/epdf-kernel/src/kernel.rs`), so a failed tab's
`retry_document` replays the same handle and `NativeEngine::open` builds a fresh binding over the
same storage, as upstream's retry builds a new `StorageBinding` from the same object
(`packages/core/main/src/kernel.ts:1813-1846`, `packages/engine/main/src/LocalEngine.ts:171-195`).
When the tab closes, the kernel hands the value back through the host releaser, which drops the
entry (`release_storage`). Tests: `a_busy_slot_fails_the_open_and_a_retry_opens_with_a_fresh_binding_over_the_same_storage`,
`a_url_open_takes_its_storage_and_retries_with_it`,
`the_viewer_lets_go_of_a_storage_once_its_tab_closes` in
`crates/epdf-viewer-host/tests/sync_storage_foreign.rs`, and
`host_values_in_engine_options_are_held_until_the_tab_closes` in
`crates/epdf-kernel/tests/lifecycle_current.rs`. The cost: on the web, a `$host` value in open
options was never handed back before and now is, at the tab's close, once no retry can use it.

### CU-C5c-D3: how the foreign storage answers

Each foreign method returns at once and answers through a completion from any thread, on the
`DocumentFetcher` model. The acquire completion has `acquired(session)` and `busy()` where
map-wrappers §5.1 has one `acquired(Option<Arc<dyn SyncStorageSession>>)`: a named `busy()` says
what upstream's `null` means. CU-C9 to CU-C11 build against the two methods. Methods return `Result<_, HostError>`, so a throwing host fails the call
instead of panicking on the kernel thread. The first answer wins (`ForeignSettle`); a cancelled call
fails at once with the cancel's reason, and a reservation offered after the acquire was answered,
cancelled or timed out is released at once, which keeps upstream's "release a late acquisition"
rule (`StorageBinding.ts:196-198`) now that the completion, not the binding, sees the late answer.
A commit answer is a `SyncCommitOutcome`. A foreign value outside its three variants fails to lift
in the UniFFI scaffolding and never reaches the completion, so the commit ends as dropped or
unanswered: outcome `unknown`, the writer stopped, the document fenced, exactly as upstream's
`CheckpointWriter.persist` treats an answer that is none of `'stored' | 'stale' | 'aborted'`
(`CheckpointWriter.ts:92-125`). `a_commit_answer_that_is_not_a_decision_fences_the_document` in
`crates/epdf-viewer-host/tests/sync_storage_foreign.rs` drives that through the C ABI.

### CU-C5c-D4: recovery calls on a document without storage refuse `unsupported`

Upstream's `doc.sync.recovery` is `null` for a document that keeps nothing in storage, so there is
nothing to call. `sync_recovery` answers `None` there; `sync_recovery_retry`,
`sync_recovery_download_copy` and `subscribe_sync_failures` refuse with `unsupported`, one rule for
all three. The cost is a code no upstream call produces for this case.

### CU-C5c-D5: a locked document's recovery answers `not-ready`

Upstream's `doc.sync.recovery` reads `opening` while a parked open waits for its password. The
native recovery calls find the document through the kernel's engine handle, which the kernel gives
out only once the document is up (`document_handle_of`, `crates/epdf-kernel/src/kernel.rs`), so on
a locked document `sync_recovery` and the other three calls refuse with `not-ready`, as every other
sync call does there. A host never sees `SyncRecoveryState::Opening` through them. Nothing is lost:
before the unlock claims the slot there is nothing to retry or copy. The cost is a state the enum
names that a host cannot observe today.

### CU-C6c-D1: `ViewerSync` keeps the plan's variant names

The plan names `enum ViewerSync { None, Client, Server, ClientConnection(..), ServerConnection(..) }`;
map-kernel §2.1 proposes `Off`, `Order(SyncOrder)` and `Connection(SyncConnection)`. We kept the
plan's, because CU-C6a already shipped `None`, `Client` and `Server`, and
`crates/epdf-viewer-host/src/api.rs` (`kernel_sync`) matches on them. The enum lost `Copy` and `Eq`:
it now holds connections. `PartialEq` compares orders by value and connections by identity, as
`Object.is` does. `order()` takes `&self`. The cost: a caller asking "which order?" matches two
variants per order.

### CU-C6c-D2: `SyncConnect` answers `Result<Connected, Error>`

The plan gives `SyncConnect = Rc<dyn Fn(SyncDocument) -> Promise<Option<SyncCleanup>>>`. We use
`Rc<dyn Fn(SyncDocument<Sync>) -> Result<Connected, Error>>` with
`enum Connected { Now(Option<SyncCleanup>), Later(Promise<Option<SyncCleanup>>) }`, as map-kernel
§2.1 proposes. `connectSync` keeps synchronous setup in the opening call
(`packages/core/main/src/sync-connection.ts:277-284`): a plain return opens without an await, and a
throw fails the open. A promise-only signature can't tell an already-resolved promise from a plain
return, so the open's turns would differ. `SyncDocument` is generic over the view
(`ClientSyncView`, `ServerSyncView`), which gives the compile-time split that
`viewer-sync-settings.test.ts:209` checks with `@ts-expect-error`. The cost: an app writes
`Ok(Connected::Now(None))` where TypeScript writes nothing.

### CU-C6c-D3: the viewer's connections live in a handle table (P-6)

`Kernel` keeps the viewer's settings as JSON, so a connection is stored as
`{"order": "client", "$syncConnection": n}` into a table the kernel owns
(`SyncConnections` in `crates/epdf-kernel/src/sync_connection.rs`), keyed by the connection's
identity. The same connection reads back as the same value, so `changedKeys` stays empty for it
(`viewer-sync-settings.test.ts:154`). `update_settings` and `reset_settings` drop the handles that
neither the registered nor the current settings name, after the outermost write, as the i18n loader
table does. The typed surface is `Kernel::new_with_viewer_sync` (registers one at creation),
`sync_setting` (the JSON for an update that sets other keys too), `set_viewer_sync` and
`viewer_sync`. A host's own JSON object under `sync` still sends its `order` to the engine and
connects nothing; the browser bridge (map-kernel §5) decides how its connects reach the table.
The cost is two ways to write `sync`, JSON and typed.

`createSyncFollower` stays TypeScript. `SyncConnection::following(latest)` is the kernel half: a
connection whose `connect` is read when a document starts to open, which `sync_at_open` fixes for
that document (`viewer-sync-settings.test.ts:248`, `:283`).

### CU-C6c-D4: `rejects an invalid JavaScript callback result during open` is the bridge's

`sync-connection.test.ts:208` checks the `TypeError` of a connect that resolves to something other
than a function. A typed `SyncCleanup` can't be anything else, so the kernel has no such check; it
belongs where the connect is JavaScript (map-kernel §5, item 2).

### CU-C6c-D5: the kernel's turns move with upstream's close

Upstream's `closeSession` now resolves a promise of its own with `disposeSession`'s, and every
session scope has one more teardown (`closeWait?.cancel()`). Every close settles later, and a failed
open's rollback takes one more turn. That second change, not the sync connection, is why
`a-failed-open-rejects-on-its-turn` moved from `1:11` to `1:12` (CU-C2-D2). The harness pins in
`tooling/plugin-conformance/test/harness.test.ts` stopped at that first case, so six more were never
compared after CU-C1. We re-measured all twelve against the TypeScript kernel at this commit and
re-pinned the seven that moved: `a-failed-open-rejects-on-its-turn`,
`a-throwing-thunk-rejects-on-its-turn`, `close-joins-a-thunk-open-on-its-turn`,
`close-joins-an-open-on-its-turn`, `close-joins-a-pending-policy-on-its-turn`,
`close-of-a-ready-document-on-its-turn` and `destroy-closes-a-document-on-its-turn`. `test:harness`
passes 111 of 111.

The Rust kernel replays vectors regenerated from the same TypeScript (`vectors -- --only kernel/`):
`cargo test -p plugin-conformance --test kernel` passes 12 of 12, `capability-built-before-its-lease`
included (bring-up starts in `opening` now, so `tryForDocument` answers null instead of refusing).
The regenerated files are not committed; CU-C6d owns them. Until then that test fails against the
committed vectors, as it already did after CU-C6b.


### CU-C6e-D1: a native connector reaches `doc.sync` by id through a viewer-host table

Upstream's `connect` gets `SyncDocument.sync`, a live view of the document. A native
`SyncConnector::connect` gets only the document id and calls `ViewerHost`'s `sync_*` members.
The kernel hands out a document handle only from `Bringup` on
(`crates/epdf-kernel/src/kernel.rs:1720-1726`), after the connection is ready. So the sync calls
by id answered `not-ready` inside `connect`. The fix is two read-only getters,
`ClientSyncView::document()` and `ServerSyncView::document()`
(`crates/epdf-kernel/src/sync_connection.rs`), and a viewer-host table, `Connecting`
(`crates/epdf-viewer-host/src/sync_connector.rs`). `handle()` in
`crates/epdf-viewer-host/src/sync.rs` falls back to that table when the kernel has no handle.

An entry lives from `connect` until whichever comes first: the signal aborts before setup
finished, `end` answers, or the kernel's `closed` event for the id. So `end` can read the
document until it answers or the close deadline passes, and after the close every call answers
`not-found`. Only sync members widen; no plugin sees the document earlier. The cost is a second
place, beside the kernel, that says which documents exist. The alternative was letting
`Kernel::document_handle` answer during `Opening`, which changes what every plugin can see.

`Connecting` drops a closed id only when the kernel holds no tab under it. That check is
defensive. The `is_current` branch at `crates/epdf-kernel/src/kernel.rs:886-891` would let the
kernel emit `closed` for a session a retry has already replaced, and without the check that
older close would wipe the newer connection's entry, so its `subscribe_sync_sends` would fall
back to the unwaited path. No path through the kernel's API reaches that branch: `retry` and
`close` both act synchronously up to their first await (`crates/epdf-kernel/src/rt.rs:136-140`).
A close that comes first moves the tab to closing, and the retry is refused. A retry that comes
first takes the old session out of `sessions`, so the close finds and closes the new one. No
test covers the branch for that reason.

### CU-C6e-D2: the connect signal tells the app through `SyncConnectAbortListener`

Map-wrappers §5.1 names `SyncConnectSignal` but not its members. It has `is_aborted()` and
`on_abort(listener)`, with a foreign `SyncConnectAbortListener`. A poll-only signal would give a
stalled setup no way to hear that its document closed. The cost is one more foreign trait for
each of the three wrappers to bind (CU-C9 to CU-C11).

### CU-C6e-D3: native sends the close waits for go through `subscribe_sync_sends`

Upstream's close waits, up to `SYNC_CLOSE_WAIT_MS`, for the promises its connection's handlers
returned, then aborts the signal (`packages/core/main/src/sync-connection.ts:300-324`). The
comment at `:317` says why: "An app may close the transport on abort." The native
`SyncChangeListener::on_change` returns nothing and registers straight on the engine handle,
so nothing waited for it. An app that closed its socket on abort could drop the last
client-order change, and in client order nothing sends it again.

The fix is a new call, `ViewerHost::subscribe_sync_sends`, with a `SyncSendListener` whose
`on_change` gets a `SyncSendCompletion`. On a client-order document the viewer's connector
connected, the listener is registered through the connection's view, so each unanswered send is
one of the kernel's running handlers. The close then waits for it before the abort, a failure
is reported as `a sync handler of "<id>" failed`, and the listener stops with the connection.
`tests/sync_connector.rs` `the_abort_waits_for_a_send_in_flight` failed before the change (abort
logged while the send was held) and passes after it.

`SyncChangeListener` keeps its signature, because the three wrappers implement it today. The
cost is two subscriptions for one thing, and the docs on `SyncChangeListener`, `SyncConnector`
and `SyncConnectSignal` say which one the close waits for.

Known gap: server order. `SyncPendingListener` has no completion, so the close does not wait for
a pending handler (upstream does, `sync-connection.test.ts:783`). Upstream's close lets that
handler's send leave the transport before the abort, so the server gets the last submission and
applies it for every copy, even though the closing client's pending list goes. Natively, an app
that closes its transport on abort can drop that last submission. With storage the submission
is still in the checkpoint and goes out on the next open. With an in-memory document it is lost,
and the edit with it, on every copy. The cost falls on a server-order app without storage: it
must keep its transport open until `end`, as the `SyncConnector::connect` doc says, or lose the
last edit made before the close. A `SyncPendingSendListener` on the `SyncSendListener` model
would close the gap.

### CU-C6e-D4: the connector's foreign methods answer `Result<_, HostError>`

`SyncConnector::connect` and `end`, `SyncConnectAbortListener::on_abort` and both
`SyncSendListener` methods return `Result<(), HostError>`, as the storage traits do (CU-C5c), so
an app callback that throws reaches Rust as an error, not a panic on the kernel thread. A throw
from `connect` fails the open like `fail_with`. A throw from `end` is reported as the cleanup's
failure. A throw from `on_abort` or a send listener is reported to `ViewerDelegate.report`.
`DocumentFetcher::fetch` has the same pre-existing risk and stays as it is; it is out of this
task's scope.

### CU-SA6-D1: a host's sources and gaps are read through the types

A trust source and a gap reason that a host hands over are decoded into
`TrustSource` and `GapReason` (`crates/plugins/signature-core/src/anchors.rs:137`
`TrustSource::from_json`, and `GapReason`'s `#[serde(other)]`). A source of a kind this version
doesn't know, or of a known kind without the members it needs, becomes `{ kind: 'other', name }`;
a gap reason it doesn't know becomes `other`; members outside the types are dropped. This holds on
both paths that take sources from a host: the anchors a `trustAnchors` answer lists (`trustedThrough`,
`trustGaps`, already so before CU-SA6) and a `qualification` answer's `services` and `gaps` (since CU-SA6).
Upstream passes the host's object through: `isSource` checks only that `kind` and `name` are
strings (`packages/core/signature/src/qualification.ts:290`), and `distinctSources` dedupes on
`JSON.stringify` of the object as given (`qualification.ts:480`). Here `distinct_sources` dedupes
on the decoded form, so two services that differ only in what was dropped count once where
upstream lists both.

We keep it because the Rust types are what every wrapper's bindings expose, and upstream itself
tells a reader to take a kind it doesn't know as `other` (`packages/core/signature/src/anchors.ts:52`).
No status changes: `trust`, `summary`, `qualification.signature` and `qualification.timestamp`
never read a source or a gap reason, only `problem`, the statuses and the times. The cost is that
a verdict can show fewer members, or fewer services, than upstream's for a source newer than this
version. Pinned by `a_service_or_gap_this_version_does_not_know_reads_as_other` in
`crates/plugins/signature-core/src/qualification.rs`.

### CU-SC5-D1: a check's object is kept for the last 16 checks, not until the check ends

In the browser build a trust request crosses with its check as the check's id, and
`packages/core-wasm/src/proxy.ts` (`trustCheck`) swaps the id for one `{}` per check, as upstream's
`validateSignatures()` hands one object to every request of a check
(`packages/core/signature/src/anchors.ts`, `TrustRequest.check`). The brief asked for the object to
be kept until the check's promise settles. JavaScript never sees a check end, and a check's
requests come one after another with engine reads between them (`crates/plugins/signature-core/src/collect.rs`),
so an object dropped when a request settles would give one check several objects. The object is
kept while a request of its check is being answered, and the last `KEPT_CHECKS = 16` idle checks'
objects after that.

The limit: one check is one validation of one document
(`crates/plugins/signature-core/src/verdict.rs:136`), and documents validate at once. With 17 or
more signed documents validating together (after `openAll`), the oldest check, idle between its
requests, is the first evicted, and its next request carries a fresh `{}`. No answer is lost and
nothing fails; what breaks, silently, is "every request of one check carries the same object",
which `@embedpdf/core-trust-lists` keys its one-version-per-check rule on, so such a check can be
answered from two versions of a list. The cost of the bound is at most 16 idle `{}` alive, and
whatever a port's `WeakMap` holds on them. Follow-up: an end signal from Rust, a `TrustCheck` drop
releasing its id through `crates/epdf-web` as `release_js` does for callbacks, which this task's
file list ruled out. Pinned by `every request of one check carries the same check object, and the
next check another` in `packages/core-wasm/test/signature-trust.test.ts`.

### CU-SC5-D2: the browser's `trustedCertificates()` refuses when the plugin reads it

In the browser build `trustedCertificates()` and `combineTrust()`, from `@embedpdf/plugin-signature`
and from `@embedpdf/core-signature` (`packages/core-wasm/src/redirect/core-signature.ts`; the
`rust-kernel` resolvers in `packages/rust-viewer-bundle/vite.config.ts` and
`examples/rust-kernel-eval/vite.config.ts` redirect both), return descriptions,
`{"$trust": {"kind": "certificates" | "combine", ...}}`, that the Rust plugin builds its ports from
(`crates/plugins/signature/src/harness.rs`, `described_trust`). Upstream's `trustedCertificates()`
throws `InvalidArg` at the call for an entry whose certificate can't be read
(`packages/core/signature/src/anchors.ts:224`). Here the same message comes from
`updateSettings`, or from the plugin's registration: reading the certificate in TypeScript would
need Web Crypto, which the Rust build doesn't use.

The descriptions have no members to call. An app port that delegates to one
(`base.trustAnchors(request)`) fails, and one that spreads one to add a member
(`{ ...trustedCertificates(x), qualification }`) keeps the `$trust` key, so the plugin reads the
description and the added member is silently dropped. `combineTrust(trustedCertificates(x), { anchors, qualification })`
is the way to add one. `@embedpdf/core-trust-lists` meets the same redirect: `trustList()` asked for
two lists returns `combineTrust(...ports)` (`packages/core/trust-lists/src/trust-list.ts:61`), so
in the browser bundle it returns a description with no members, while a one-list `trustList()`
still returns a port that can be called. An app that wraps or delegates to a two-list
`trustList()` result fails only in the bundle. No upstream test reaches the redirect expecting the
throw; the throw tests import `@embedpdf/core-signature` in Node, where nothing is redirected.
Pinned by `an entry that can't be read is refused where the plugin reads the setting, with upstream's message` in
`packages/core-wasm/test/signature-trust.test.ts`.

### CU-SC7-D1: the native trust provider is `SignatureTrustProvider`

Map-sig C §7.2 names the foreign trait for a host's trust `SignatureTrustSource`. CU-SC6 already
gave that name to the UniFFI enum for where an anchor comes from (`crates/plugins/signature/src/ffi/records.rs`),
and UniFFI has one namespace per crate. The trait is `SignatureTrustProvider`
(`crates/plugins/signature/src/ffi/ports.rs`), made a port with `foreign_trust(provider)`. Wrappers
expose it under that name. The enum keeps upstream's `TrustSource` meaning.

### CU-SC7-D2: setting the timestamp trust checks nothing again

`ViewerHost::set_signature_timestamp_trust` writes the timestamp slot and posts
`updateSettings({ timestampTrust })` with a new port, so the settings store fires
`onSettingsChanged` and `has_timestamp_trust` turns true, but no verdict goes pending and no check
follows. Upstream rechecks on `trust` and `validationRevocation` alone
(`packages/plugin/signature/src/sync/validation.ts:188`): `timestampTrust` decides only which
authorities may timestamp what the plugin seals (`packages/plugin/signature/src/services/authority.ts:36-42`), which no verdict
reads. The plan's test name `setting_timestamp_trust_checks_again` is
`setting_timestamp_trust_takes_effect_without_checking_again`
(`crates/epdf-viewer-host/tests/viewer_host.rs`). `set_signature_trust` and
`set_signature_trust_port` do recheck, as upstream does for `trust`.

### CU-SC7-D3: a native host's trust slots change on the kernel thread, and each change is pinned

`ViewerHost::set_signature_trust`, `set_signature_trust_port` and `set_signature_timestamp_trust`
write their slot inside the job they post to the kernel thread, not on the caller's thread, so the
slot changes only between kernel turns. The job then registers, through
`updateSettings({ trust })` or `updateSettings({ timestampTrust })`, a `SlotTrust` pinned to the
value the slot holds at that moment (`SlotTrust::pinned` in
`crates/plugins/signature/src/ffi/ports.rs`). The settings store sees a new value each time, so
`trust` rechecks as upstream does. A check or a seal that holds the port judges against one value
across its awaits, and the port's `has_trust_anchors()` and `has_qualification()` probes always
agree with its answers. Before this, a slot written from the host's thread while a check was inside
a provider's `trust_anchors` split the probe from the answer: a debug build panicked on the kernel
thread at the `debug_assert` in `crates/plugins/signature-core/src/anchors.rs`, and a release build
dropped the answer for that request. For the timestamp slot, where nothing rechecks, one seal could
judge its authority against two values. The test
`trust_set_while_a_check_asks_the_provider_keeps_the_check_on_one_value` in
`crates/epdf-viewer-host/tests/viewer_host.rs` reproduces that panic against the earlier code.

The registered `trust` and `timestampTrust` stay live `SlotTrust`s, reading the slot each time
and keeping the port they built until it holds another value, so `resetSettings()` brings back
whatever the host set last. After `resetSettings()` the live port is the setting again, and a
check or a seal that holds it reads the slot at each request, so a later set can reach it between
two of its awaits. Slots still change only between kernel turns, so one request's probes and
answer agree: nothing panics and no answer is dropped. What a check can do is judge two of its
requests against two values; for `trust`, the set's own `updateSettings` rechecks after it. Only a
Rust host that writes a slot itself, off the kernel thread and without `HostTrust`, still gets
live reads with the old race. The cost of the fix: a check that
starts between a setter's return and its job still sees the old value, and the job's recheck
replaces that verdict.

A `SignatureTrustPort` from `trusted_certificates` reads its certificates when
it is made, so a bad entry fails that call with upstream's `InvalidArg` text, as upstream's
`trustedCertificates()` does; the host's error carries it as `EngineError`, code `invalid-input`.
A native port has no `qualification` member: native verdicts carry `qualification: None` unless a
Rust host builds its port with `SignatureTrustPort::from_builder`.

### CU-C8-D1: the Rust kernel's viewer can show a change a few frames after the call that made it

`packages/core-wasm/src/kernel.ts:255-287` tells the viewer of store changes at most once a frame: a
change after a quiet frame flushes at once, the rest of that frame's changes at its end. So when
`signature.validate()` resolves, the capability already answers `hasPendingVerdicts()` false, but
the signatures panel can still lack the new headline for a few frames. Upstream's TypeScript store
notifies at once.

Upstream's `packages/viewer/main/test/signature-unsaved-edits.test.ts` reads the panels right after
an awaited call. Run against the Rust kernel's snippet build (CU-C8 Step 3), one to three of its
twelve cases time out in each run, and which ones changes from run to run. Over the CU-C8 runs the
failures were `a valid signature and an unsaved edit it forbids`
(`signature-unsaved-edits.test.ts:382`), `a changed signed byte`
(`signature-unsaved-edits.test.ts:442`), `a forbidden change saved in the file, taken back and not
saved` (`signature-unsaved-edits.test.ts:513`) and `a withdrawn certificate`
(`signature-unsaved-edits.test.ts:540`). Each awaits `validate()` after an edit and finds no
headline in the panel, and its `headlines` helper then runs `tool:signature`, which closes the open
panel, so the headline never shows. The verdict itself matches: the `factsOf` checks before each
timeout pass.

`scripts/cu-c8/rust-snippet/d1-lag.sh` measures the lag. It runs the file as written (2 of 12
failed, `signature-unsaved-edits.test.ts:442` and `:540`), then twice with a probe at the start of
`headlines` that waits frame by frame for the panel's headline before the helper decides whether to
open the panel. Probed, 12 of 12 pass both times, and after an awaited `validate()` the headline is
there at once or after 1 to 3 frames, at most 27 ms (`signature-unsaved-edits.test.ts:540` both
times). All 24 cases pass against the TypeScript snippet.

We keep the throttle. It is what keeps a document's open from running every hook once per page (the
comment at `packages/core-wasm/src/kernel.ts:255-259`). The cost is that an app reading the viewer's
DOM straight after an awaited capability call can see the state from before it, for a few frames (27
ms at most here). Reading the capability instead, or waiting for the element, gives the new state.

A narrower fix was weighed and not made: flush at once when a capability call's promise settles, and
keep the per-frame cap for bursts of engine answers. The one place that knows a capability promise
settled is the `promise` branch of `invoke` in `packages/core-wasm/src/proxy.ts:1273-1295`, and it
carries every promise-returning capability member, not only the ones an app awaits before reading
the screen. A viewer that awaits many at once, a page of renders while a document opens, would flush
once per answer, which is the per-task flushing the cap was added to stop. Limiting it to some
members needs a fork-owned list of them to keep current. Whether either costs anything measurable is
a perf-compare question, and those runs go to the remote machine one at a time, outside this job.
The maintainer should choose between this lag and that list before D1 is carried as a kept
divergence.

### CU-C8-D2: upstream's viewer trust test meets CU-SC5-D2 in four cases

Run against the Rust kernel's snippet build, upstream's
`packages/viewer/main/test/signature-trust.test.ts` passes 8 of its 12 cases, and the three cases
CU-C8 adds pass (below). The four that fail are the four whose app ports delegate to
`trustedCertificates()`'s result: `switchable` and `held` call `named.trustAnchors(request)`. In the
browser bundle that result is a description with no members (CU-SC5-D2), so the call throws, the
port reads as a gap, and the signer reads "Not checked" where upstream shows "Valid" or "Validation
failed". This records one new divergence. CU-SC5-D2 already names the "Valid" half and the way
around it, `combineTrust(trustedCertificates(x), port)`. The "Validation failed" half is new: on the
Rust kernel no app port can make validation fail, as the next paragraph explains, so where upstream
shows "Validation failed" the Rust kernel shows "Not checked".

Upstream reaches "Validation failed" by breaking the validator from inside a port: `switchable`'s
anchors throw when the validator reads their `uses`. That route is closed on the Rust kernel
whatever the delegation: a port's answer crosses as data before the validator reads it, and a port
that throws is a gap, never a failed check (`anchors_for` in
`crates/plugins/signature-core/src/anchors.rs`, "It never fails"). CU-C8 tried a port that builds
its own anchors with the same throwing getter, and the signer read as a gap. The failed-check UI is
reached instead through a seam in the snippet build (`scripts/cu-c8/rust-snippet/entry.ts`) that
makes the engine's `signatures.list()` reject while `window.cuC8BreakList` is set. With it the case
CU-C8 adds passes: the inspector reads "Validation failed" with the signer row empty (its U+2014
dash) and no source, the panel row reads "Validation failed", and "Try again" with the seam off
checks again and shows the verdict. A second added case, `combineTrust(combineTrust())`, reads "Not
checked" as `combineTrust()` does.

### CU-C8-D3: the four `%%EOF` cases pass on a payload built from R1218

A wasm payload linked locally from the R1218 `wasm32-eh` slice (`e7735d392`, emsdk 4.0.0, the Rust
core included) passes `packages/engine/main/test/signatures.test.ts` 61 of 61. The shipped payload
`432e73ec0ae8452c` fails the same four cases as CU-C2-D1, 57 of 61. The local payload was not
kept in the tree: the shipped one was put back, byte for byte, so CU-C2-D1 stays red until CU-C12
publishes a payload.

### CU-C8-D4: the .NET parity gate is not re-pinned

The plan's Step 6 says the binding source gained `FPDF_SetEntropySource`, so its pinned sha256 no
longer matches. It did not match before this catch-up either. `tooling/dotnet-parity/manifest.json`
pins `packages/engine/runtime/src/core/pdf-functions.generated.ts` at `5b3fd6dd`, 503,169 bytes;
the file at `b4a7ff6d73`, before the catch-up, is `e1024c0a`, 119,383 bytes, and now `2a51be95`.
`tooling/dotnet-parity/README.md:1-16` says the committed manifest is a baseline for runtime
`1461b0c5` and that a new pin needs a fresh gate run over a native and WASM graph that match the
selected runtime. That graph does not exist here: the tree's wasm payload is `432e73ec0ae8452c`,
built before R1218, and the gate's native library path `/opt/pdfium/linux-arm64` is absent. Writing
only the new hash would make the guard pass over records taken on another runtime, which is what
the guard is there to refuse. CU-C12 re-pins once its train publishes an R1218 payload: the cost is
that the gate stays red until then.


### CU-C9-D1: the android container tests on a `linux-x64` slice

The android container (`embed-pdf-catchup1218-android`) runs an amd64 JVM, so its JVM unit tests
load a host library linked against `linux-x64`, not `linux-arm64`. The `linux-x64` and
`android-x64` slices at runtime `e7735d392` were built for this task in a throwaway
`debian:trixie` amd64 container with `scripts/build-c1218.sh`; `android-arm64` is CU-C1R's
archive. The sha256 of each is in the CU-C9 report. These slices are local and for testing only:
the release train rebuilds every slice, so none of them ships.

### CU-C9-D2: `PdfViewer.sync(document)` asks the document and suspends

Upstream's `doc.sync` returns one object whose methods throw `wrong-sync-order` for the other
order. Kotlin gives a sealed `DocumentSync` (`Disabled`, `Client`, `Server`) so each order's calls
exist only where they apply. `PdfViewer.sync(document)` reads the order through `host.syncOrder`,
so it became `suspend` and throws `not-ready` for a document still loading. `clientSync` and
`serverSync` build one shape without asking. Only the calls that belong to one order check it and
throw `wrong-sync-order` on the other: `observeChanges`, `sends`, `pending`, `pendingFlow` and
`answer` (`crates/epdf-viewer-host/src/native_engine.rs:2148`, `:2539`, `:2547`). `apply` works on
either order: without an author it is the trusted restore on both, and with an author on a
server-ordered document it throws `invalid-input` ("sync: server rows must be authoritative",
`native_engine.rs:2228-2230`). `snapshot`, `keyOf` and `refOf` work on both. `Disabled` keeps
`snapshot`, `keyOf` and `refOf` too (`keyOf` and `refOf` answer; the rest throw `sync-disabled`),
plus two `apply` overloads that can only throw `sync-disabled`. .NET's `Disabled` keeps the same
three (CU-C10-D1); Swift's `.disabled` carries nothing (CU-C11-D1). The cost is a source break:
`sync(document)` called outside a coroutine no longer compiles, and `DocumentSync.observeChanges`
moved to `DocumentSync.Client`. `apply` is on every order's type.

### CU-C9-D3: a Kotlin `SyncStorage.acquire` answers `null` for a busy slot

The foreign trait answers acquire through a completion with `acquired`, `busy` or `failWith`. The
Kotlin `SyncStorage` interface is `suspend` and returns `SyncStorageSession?`, with `null` for
busy and a throw for a failure. Each call runs on `Dispatchers.Default` in a scope the viewer owns
and cancels when it shuts down or closes; a kernel cancellation cancels the call's job.

### CU-C9-D4: `TrustAnchors` keeps the plain trust path; `uses` and `name` go through `port()`

Superseded by the final review's ruling, which now holds on all three wrappers: see "One trust
rule for `TrustAnchors`" under CU-C11-D4. The text below is the decision as CU-C9 made it.

`TrustAnchors` gains `uses` and `name`, which the plain `SignatureTrust` trait can't carry. They
apply only through `TrustAnchors.port()`, a `trustedCertificates` port the app sets with the new
`setTrust(port: SignatureTrustPort)` overload over `set_signature_trust_port`. `setTrust(anchors)`
still takes the plain path, as CU-SC7-D1 shapes it and as Swift does: routing every trust
through a port made an unconfigured or empty trust read `UNTRUSTED`/`NO_PATH` instead of
`UNKNOWN`/`NONE_CONFIGURED` in .NET. `SignatureTest.anUnconfiguredTrustReadsNoneConfigured` and
`anEmptyAnchorListReadsNoneConfigured` hold the plain path to that. The cost is that
`TrustAnchors(certs, uses, name)` passed straight to `setTrust` ignores `uses` and `name`, which
its KDoc says.

### CU-C9-D5: the viewer's sync connector is a suspend `SyncConnect`

`ViewerConfigBuilder.sync(order, connect)` takes a `SyncConnect`, a `suspend fun
connect(connection: SyncConnection): SyncCleanup?`, as map §5.3 and the siblings shape it (.NET's
Task-based `ISyncConnector`, Swift's closure in CU-C11-D3). An internal `SyncConnectorBridge`
implements the generated `SyncConnector`: `connect` returns at once and runs the app's code in a
coroutine on the viewer's `storageScope` (`Dispatchers.Default`), settling the completion from
there. A throw, an `Error` or a cancellation fails the open; the signal's abort cancels the
coroutine. `end` runs the returned `SyncCleanup` on a scope of its own, so a destroy that cancels
`storageScope` doesn't skip it. As in Swift, each `PdfViewer` binds its own copy of the bridge,
weakly. The raw `SyncConnector` typealias stays for a `ViewerSyncConfig` built by hand. The cost:
`ViewerConfigBuilder.sync`'s second parameter changed type from `SyncConnector?` to
`SyncConnect?` since `bc7ee360d`, which no release shipped.

### CU-C10-D1: .NET `DocumentSync` is an abstract class with three nested subtypes, and `GetSync` goes

Map-wrappers §5.4 asks for an abstract `DocumentSync` record. It holds a live `PdfViewer` and a
document id, so record equality would compare viewers, and a `with` copy would be a second handle
to the same document. It is an abstract class with `private protected` construction and three
sealed nested classes: `DocumentSync.Client` (observe, `OnChangeAsync`, apply with an author),
`DocumentSync.Server` (apply without an author, `PendingAsync`, `AnswerAsync`,
`ObservePendingAsync`, `GetRecoveryAsync`) and `DocumentSync.Disabled`. The snapshot, key, ref and
codec members stay on the base. `PdfViewer.GetSyncAsync` asks the viewer for the order and returns
the matching subtype; `GetClientSync` and `GetServerSync` (by `DocumentInfo` or by id, which a
connector has) build one without asking, and their calls throw `wrong-sync-order` for the other
order. `PdfViewer.GetSync` is removed rather than kept as an alias, because its type had every
member of both orders. The cost is a source break for every caller of `GetSync` and of
`OpenDocumentOptions.Sync = true`, which is now `OpenSync.Client` (carry 6).

### CU-C10-D2: the sends a close waits for are `DocumentSync.Client.OnChangeAsync`

`subscribe_sync_sends` (CU-C6e-D3) is exposed as `OnChangeAsync(Func<SyncChange, Task>)`, which
returns an `IDisposable`. The task each call returns is the send the close waits for; a task that
fails is logged and reported as the handler's failure. `ObserveChangesAsync` keeps its stream
shape and is not waited for, and the docs on `ISyncConnector`, `DocumentSync.Client` and
`DocumentSync.Server` say which one is. The server-order gap of CU-C6e-D3 is unchanged: the close
does not wait for a pending handler, and the `ISyncConnector` docs tell a server-order app to keep
its transport open until the connection is disposed. The cost is two ways to watch client-order
changes.

### CU-C10-D3: `ISyncStorage` answers busy with a `null` session, and deadlines are `TimeSpan?`

`AcquireAsync` returns `Task<ISyncStorageSession?>`, `null` for a slot another editor holds, so
the three acquire outcomes map to a value, `null` and a throw, as `FetcherAdapter` maps fetches.
The four storage options are default interface members (`RequireExisting` and three `TimeSpan?`
deadlines) read once per open and rounded up to whole milliseconds; one outside 1 to 2,147,483,647
milliseconds, the engine's range, throws `invalid-input` in the wrapper with the deadline's name. Integer fields
are `int` (`SyncCheckpoint.Version`) and `long` (`StoredSyncSubmission.Position`), as the wrapper's
other wire integers are, with `WireInteger` refusing what doesn't fit. `ISyncStorageSession.Release`
runs marked on the kernel thread; a throw reaches Rust as the release failure (CU-C6e-D4).

### CU-C10-D4: a plain .NET trust stays on `from_trust`, and the provider is `ISignatureTrustProvider`

Fix round 1 rewrote this decision. The first version sent every `ISignatureTrust` through
`combine_trust(from_trust, foreign_trust)`. The provider half answers through
`SignatureTrustAnswer`, which has no way to say "unconfigured", so a trust with no anchors read
`Untrusted`/`NoPath` instead of `Unknown`/`NoneConfigured`
(`crates/plugins/signature-core/src/anchors.rs:564`, `crates/plugins/signature-core/src/trust.rs:810-814`),
and could start an issuer fetch over a `ValidationRevocation` route.

The .NET shape now follows CU-SC7-D1 and the Swift wrapper. `SignatureTrustPort.FromTrust` sends a
plain `ISignatureTrust` to `SignatureTrustPort::from_trust` alone, so no anchors read
`NoneConfigured` and nothing is fetched, as `set_signature_trust` did. The async member moved from
`ISignatureTrust` to a derived `ISignatureTrustProvider : ISignatureTrust`
(`Task<SignatureTrustAnswer> TrustAnchorsAsync(request)`), detected with a type test, which is
AOT-safe. Only a provider gets `combine_trust(from_trust, foreign_trust)`; a provider is
configured trust, so a check it answers with no anchors reads `NoPath`. A `TrustAnchors` goes to
`trusted_certificates` only when it has `Uses` or `Name` and at least one certificate, so its
source keeps the name the app gave; otherwise it is `from_trust` too, and `TrustAnchors([])`
reads `NoneConfigured`. `SetTrust(ISignatureTrust?)` and `SetTrust(SignatureTrustPort?)` both go
through `set_signature_trust_port`; marking verdicts pending and checking again are the same on
either. `SignatureTests.TrustWithoutAnchorsReadsNoneConfigured` pins an empty `ISignatureTrust`,
`TrustAnchors([])`, a named empty `TrustAnchors` and `Combine([])` at `Unknown`/`NoneConfigured`,
and `TrustedCertificates([])` at `Untrusted`/`NoPath`.

The cost: this departs from the brief's literal "`ISignatureTrust` gains an async
`TrustAnchorsAsync`". The member is on the derived interface. The .NET name differs from the
native `SignatureTrustProvider` by the interface prefix only.

The `TrustAnchors` routing above became the rule for all three wrappers in the final review: see
"One trust rule for `TrustAnchors`" under CU-C11-D4.

### CU-C10-D5: a .NET `SignatureTrustPort` is a description, built per set

The native `SignatureTrustPort` from `from_trust` holds the adapter that marks the viewer's kernel
thread, and a port made before any viewer has no mark. The public `SignatureTrustPort` keeps a
builder instead: `SetTrust` and `SetTimestampTrust` build the native port with that viewer's mark,
pass it, and dispose their handle (Rust keeps its own). `TrustedCertificates` builds once at once,
so a certificate that can't be read throws `invalid-input` from the factory, as upstream's does.
One port can be set on several viewers. The cost is that the port is not `IDisposable` and the
certificates are copied into each build.

`SetTrust` on a `TrustAnchors` with `Uses` or `Name` builds its `trusted_certificates` port
when it is set, so a certificate that can't be read throws `invalid-input` from `SetTrust`.
Before this task the same anchors went to `set_signature_trust`, and an unreadable one became a
gap in the verdict. A `TrustAnchors` without `Uses` and `Name` still takes that route and does
not throw. The release notes must say so.

### CU-C11-D1: Swift's `sync:` takes an order, and `DocumentSync` is an enum

`PDFViewer.open` took `sync: Bool`. It now takes `sync: OpenSync?`, `nil` for no sync, with no
`Bool` overload kept beside it: a second spelling of `.client` would outlive the catch-up for no
caller's benefit, and the package is a prerelease. `PDFViewer.sync(for:)` asks the host for the
document's order, so it is now `async throws(PDFError)` and returns `DocumentSync`, an enum of
`.disabled`, `.client(ClientDocumentSync)` and `.server(ServerDocumentSync)`. The calls each order
refuses (`pending()` on a client document, an author-checked `apply` on a server one) are not on
the other type, so the compiler catches what would otherwise be `wrong-sync-order` at run time.
`clientSync(for:)` and `serverSync(for:)` skip the question for a caller that knows the order; their
calls still throw `wrong-sync-order` on the other order, which `SyncTests` checks. `.disabled`
carries no payload, so a Swift app reads `keyOf` on a sync-off document only through
`clientSync(for:)`. Kotlin's and .NET's `Disabled` keep `snapshot`, `keyOf` and `refOf`
(CU-C9-D2, CU-C10-D1). The cost is three source breaks for 0.0.0-swift.20 callers: `sync: true`
becomes `sync: .client`, `sync(for:)` needs `try await`, and its result needs a `switch` or
`clientSync(for:)`.

### CU-C11-D2: offline storage is two Swift protocols with async calls

The host's `SyncStorage` and `SyncStorageSession` are callback traits with completion objects and a
cancellation handle. Swift gets `SyncStorage` (`options`, `acquire(_:) async throws`, `nil` for
busy) and `SyncStorageSession` (`load`, `commit`, `release`), and an internal bridge answers the
completions. Each call runs in a `Task`; the host's cancellation cancels it. The storage's options
are a protocol property with a default, so the store says how long its claims last and `open` takes
only `syncStorage:`. A `release()` that throws reaches the host as `HostError.Failed`. The file-backed
test storage in `SyncStorageTests.swift` ports the two cases of
`crates/epdf-viewer-host/src/sync_storage/conformance.rs` and passes them.

### CU-C11-D3: the viewer's sync connector is a closure, bound to each viewer

`ViewerConfigBuilder.sync(_:connect:)` takes an order and a `SyncConnect` closure that receives a
`SyncConnection` (the document id, its `DocumentSync`, and the abort signal as `isAborted` and
`aborted()`) and returns an optional cleanup. A `ViewerConfig` is a value that can build several
viewers, so `PDFViewer.init` copies the connector bridge and binds the copy to its own viewer by a
weak reference; a connect after that viewer is gone fails. Client-order sends reach Swift as
`ClientDocumentSync.observeSends()`, an `AsyncStream<SyncSend>`, and each `SyncSend` is answered
with `sent()` or `failed(_:)`. The host waits for that answer before it ends the connection on close
(`aCloseMidSendWaitsForTheSendThenEndsTheConnection`), up to the close's 10-second deadline, so
a consumer that never answers a `SyncSend` slows every close of that document by that much.

### CU-C11-D4: Swift trust ports are free functions, and `TrustAnchors` gains a port

`trustedCertificates(_:)`, `combineTrust(_:)` and `foreignTrust(_:)` are free functions in
`EmbedPDF`, as the generated bindings name them, and each returns a `SignatureTrustPort`.
`PDFViewer.setTrust(_:)` gains a `SignatureTrustPort` overload; the old `(any SignatureTrust)?`
one stays. `TrustAnchors(der:name:uses:)` and `TrustAnchors(pem:name:uses:)` given `uses` or
`name` and at least one certificate build their port eagerly and throw, so certificate bytes that
don't read fail at the call that names them, not at the next validation. `setTrust` sends such a
`TrustAnchors` through `set_signature_trust_port`. Without `uses` and `name`, or with no
certificates, they build no port and check nothing, and `setTrust` keeps the 0.0.0-swift.20 path, as
it does for `TrustAnchors(der:)` and `(pem:)` (see "One trust rule for `TrustAnchors`" below). DocC
can't resolve a link to the existential overload by its type (`-((SignatureTrust)?)`, the spelling it suggests,
then fails), so `FormsAndSignatures.md` names `PDFViewer.setTrust(_:)` in code voice instead.

One trust rule for `TrustAnchors` (final review, 2026-12-22). CU-C9-D4, CU-C10-D4 and this entry
gave the same `TrustAnchors` three behaviours, and the final review ruled for the .NET one on all
three wrappers. A `TrustAnchors` goes to `trusted_certificates` only when it has `uses` or `name`
and at least one certificate. Anything else takes the plain path, so an empty list, named or not,
reads `unknown`/`none-configured`, and `trustedCertificates([])` set as a port stays configured
trust with no path. Each wrapper tests that anchors for timestamps alone vouch for no signer when
set through `setTrust(anchors)`, and that a named empty list reads none-configured.

Two wrappers changed. Swift no longer builds the port in `init(der:name:uses:)` for an empty list
or for `uses: nil` with no name, and so no longer checks those certificates there. Kotlin's
`setTrust(anchors)` used to drop `uses` and `name`; it now sets `anchors.port()` when either is
set, so an app's `TIMESTAMPS` anchors no longer vouch for signatures on Android. The cost is a
behaviour change the release notes must carry: on Kotlin, as on .NET (CU-C10-D5), a certificate
the engine can't read in a `TrustAnchors` with `uses` or `name` now throws `invalid-input` from
`setTrust`, where it used to become a gap in the verdict.

### Final review: a Kotlin `SignatureTrustProvider` is a suspend interface of the wrapper's own

`SignatureTrustProvider::trust_anchors` returns `()`, so a Kotlin exception thrown through the
generated interface reached UniFFI's unexpected-callback-error path and panicked the kernel
thread. Kotlin now exposes its own `fun interface SignatureTrustProvider` with `suspend fun
trustAnchors(request): SignatureTrustAnswer`, and `foreignTrust` wraps it in an internal bridge, as
.NET's `TrustProviderAdapter` does. The bridge returns at once and runs the provider in a coroutine
on `Dispatchers.Default`; a throw, an `Error` or a cancellation answers the completion with a
failure, which the verdict shows as a gap. The `SignatureTrustCompletion` typealias is gone. The
cost is a source break for code that implemented the generated interface, which no release
shipped. `DocumentFetcher` has the same shape and stays a follow-up (CU-C6e-D4). Rust is
unchanged.

### Final review: a recovery read without storage throws `unsupported` everywhere

`SyncRecovery.status()` on a document that no longer keeps anything in storage threw `unsupported`
on Kotlin, `invalidState` on Swift and `InvalidState` (name `TypeError`) on .NET. Swift and .NET
now throw `unsupported` with "the document keeps nothing in storage", as CU-C5c-D4 rules. No test
drives it: no path found leaves a storage-backed document without its storage while it stays open.

### Final review: `SyncConnection.aborted()` leaves nothing behind when its wait is cancelled

The signal has no call to drop a listener, and Rust stays as it is. Kotlin and Swift now register
one listener per connection on its first wait and keep the waits in a set of their own; a cancelled
wait removes its entry, and the listener resumes whoever is left. Kotlin's wait throws the
cancellation; Swift's returns. A gap remains in Rust: the signal tells no listener when the viewer
is gone first ("Not called if the viewer is gone", `crates/epdf-viewer-host/src/sync_connector.rs:135-136`),
so a wait that is never cancelled can outlive the viewer. Both docs say to tie a long wait to a
timeout or a task that ends with the viewer.

### Port review: issuer names skip the code points `localeCompare` ignores, from a pinned table

pkijs compares two prepared names with `localeCompare`
(`node_modules/.pnpm/pkijs@4.0.1_asn1js@4.0.0/node_modules/pkijs/build/index.js:251`), and ICU
collation passes over some code points entirely. `"test\u00ADroot".localeCompare("testroot")` is
`0`. `Name::is_equal` compared in NFC alone, so an intermediate naming its issuer `Test\u00ADRoot`
failed name chaining against an anchor named `TestRoot` where upstream trusts it. It now drops the
code points in `COLLATION_IGNORABLE` (`crates/plugins/signature-core/src/cert.rs:100`) before the
NFC compare. The table is 962 code points in 88 ranges: every `c` for which
`("a" + c + "b").localeCompare("ab")` is `0` under Node 26.13.1 (ICU 78.3) in the dev container.
The set came out the same with `c` first, last, and between a Cyrillic and a Hebrew letter.

The cost is that it is a snapshot. A later ICU can add ignorable code points, and the table won't
follow. It also covers only ignorables; any other pair of strings ICU's tertiary strength holds
equal but NFC doesn't is still unequal here (I found none to test, but didn't search for them).
By-name lookups (`nameKey`) stay NFC in both ports, so a name differing only by an ignorable code
point still has to be reached by another name, as it does upstream. Pinned by the vector
`paths-an-issuer-name-with-a-soft-hyphen-chains-to-the-anchor-named-without-it`
(`core/signature-paths.json`) and `an_issuer_name_with_a_soft_hyphen_chains_to_the_anchor_named_without_it`
in `crates/plugins/signature-core/tests/trust_reading.rs`.

### Port review: `date_from_iso` reads V8's ISO forms, not its legacy parser

`der::date_from_iso` (`crates/plugins/signature-core/src/der.rs:506`) stands in for `Date.parse`
wherever the plugin reads a host's time: anchor periods (`trust.ts:853-857`) and a timestamp's
`stampedAt` (`trust.ts:304-306`). It now reads an offset with or without its colon (`+0100`),
refuses offsets past `23:59`, takes `24:00` only as the end of a day, and accepts V8's lower-case
`t` and `z` and a space for the `T`. Each form was checked against `Date.parse` in the container,
and `a_time_reads_as_date_parse_reads_it` in `crates/plugins/signature-core/tests/trust_reading.rs`
holds the table.

V8 falls back to a legacy parser for anything else, which reads unpadded fields (`2025-1-1`),
month names and more. That parser is not ported: such a text is still `NaN` here and a time
upstream. The cost is that a host writing a non-ISO time gets `outside-limits` or an invalid time
here where upstream reads a time. A text with no offset reads as UTC, which matches upstream only
where `TZ` is UTC (unchanged).

### Port review: an anchor period with no `until` never counts; a native `nil` still has no end

Upstream types `until: string | null` and tests `period.until === null`, so an answer without the
member reads `Date.parse(undefined)`, `NaN`, and the period never counts. `Period::until` is now
`Option<Option<String>>` (`crates/plugins/signature-core/src/anchors.rs:204`): `None` is an absent
member or a host's `undefined`, `Some(None)` is `null`. An absent member stays absent when written
back. Pinned by `an_anchor_period_without_until_never_counts`.

The native `SignatureTrustPeriod.until` stays `Option<String>`, and its `None` maps to `null`, no
end (`crates/plugins/signature/src/ffi/ports.rs`). Its doc already says "Absent: never", every
wrapper ships that reading, and no native caller can express upstream's malformed answer, so this
is no divergence in practice. The cost is one more layer of `Option` for the few Rust callers that
build a `Period`.

### Port review: a bare anchor gets only the use asked for when its port has `timestampAnchors`

`certificateAnchorsFor` gives each bare anchor `[use]` whenever the port has `timestampAnchors`
(`packages/core/signature/src/anchors.ts:364`). The Rust asked `timestamp_anchors()` only for a
timestamp, so a port with both lists gave its anchors every use when asked for signatures, which
showed through `combine_trust(..).trust_anchors(request)`. `TrustPort` now has
`has_timestamp_anchors` (`crates/plugins/signature-core/src/trust.rs:53`), asked without calling
the member, as `has_trust_anchors` is. It defaults to `false`; every port that answers
`timestamp_anchors()` says `true`, and a debug build asserts the two agree whenever timestamp
anchors are asked for. No recorded contract changes: verdicts judge each anchor for the use it was
asked for, so no verdict moves, and the replayed vectors are unchanged. The cost is that a port
written outside this repository that overrides `timestamp_anchors` without the new method keeps
the old every-use reading (and trips the assertion in a debug build). Pinned by
`a_bare_anchor_has_only_the_use_asked_for_when_its_port_has_timestamp_anchors`.

### Port review: a bad base64 resource carries no `cause`

Upstream passes `fromBase64`'s exception as the `cause` of its `InvalidArg`
(`packages/engine/core/src/sync/codec.ts:552-560`). Rust's `EngineError` is the serialized error,
`{code, message, details?}` (`crates/epdf-engine/src/error.rs`, `SerializedEngineError` upstream),
and has nowhere to keep a cause. `EngineError.toJSON` leaves `cause` out, so every caller of the
Rust engine, which sees only serialized errors, gets the same error from both. Adding a cause would
change the type that crosses every engine boundary to carry something no caller can read. We keep
it. The non-JSON text error (`codec.ts:283-286`) now matches outright: its `details.cause` is gone,
pinned by `a_text_that_is_not_json_is_refused_with_no_details` in
`crates/epdf-engine/src/sync/tests/codec.rs`.

### Port review: a stored submission's change keeps the engine's member order

`storedSyncSubmissionOf` spreads the in-memory change (`packages/engine/core/src/sync/checkpoint.ts:54-60`),
and Rust writes `format, version, base, opId, records, resources` from the typed `SyncChange`
(`stored_change_of`, `crates/epdf-engine/src/sync/checkpoint.rs:135`). The review's input, a change
parsed from text in another order, doesn't show a difference: `parseSyncChange` rebuilds the change
in that same order (`codec.ts:122-123`), and so does `SyncSubmissions.add` (`SyncSubmissions.ts:47-54`)
for every local write. Only a checkpoint restored from an adapter that hands back a change with its
members in another order, or with members the format doesn't name, keeps them upstream: `readCheckpoint`
spreads the stored change (`readCheckpoint.ts:195-199`), and the next store writes them back. Rust
reads it into the typed `SyncChange` (`crates/epdf-engine/src/sync/read_checkpoint.rs:256`) and drops both.

We keep it. Carrying an adapter's order and unknown members would put an untyped member list on
`SyncChange`, which the engine shares with the wire codec, and on the UniFFI record every wrapper
binds. The byte count is the same either way, so no limit or budget moves. The cost is that an
adapter that hashes or compares the text it stores, and that reorders members itself, sees a
different text from the Rust engine than from upstream.
