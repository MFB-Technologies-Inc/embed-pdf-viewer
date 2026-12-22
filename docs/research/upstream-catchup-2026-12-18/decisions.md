# Decisions, upstream catch-up 2026-12-18

One entry per decision or known-red item, in job order. Details are in each job's report under
`reports/`.

## Known red

| Entry | What stays red | Owner |
|---|---|---|
| CU-C2-D1 | Four `@embedpdf/engine` wasm signature cases | the first wasm payload built on R1218 (CU-C12's train, or a local build before it) |
| CU-C2-D2 | Harness case `a-failed-open-rejects-on-its-turn` | CU-C6c |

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
