# Port map: engine-core sync, 5c27704b47..57832c36e4 into crates/epdf-engine/src/sync (fork at 707d4d9c9c)

Commits in the range that touch `packages/engine/core/src/sync`, `src/wire`, `fixtures/sync`
(`git log 5c27704b47..57832c36e4`), oldest last:

```
8f83d3ed8b fix(engine-core): bound sync planning and refuse excess revisions together
84f2c309a2 fix(engine-core): place early replies consistently in both sync orders
6cc7917070 feat(engine): split sync snapshots into self-contained transfers
38b3c10679 refactor(engine-core): remove redundant waiting counters
7a0d6f7abc fix(engine-core): settle hidden chains and repeated revisions together
0c86017335 fix(engine): preserve thread stacking through offline recovery
be7796cd00 fix(engine): account for checked annotation waits per writer
206ed744b9 fix(engine-core): keep trusted sync rows and hidden replies across transfers
e5851ebb0a Refuse reserved key segments in unflatten
5c0e067541 Point raw snapshot JSON callers to parseSyncSnapshot before apply
54ed9894af Version sync snapshot JSON before validating broadcast records
8fe8822648 Serialize and parse annotation sync snapshots and server broadcasts as JSON
1dfc177f94 .. c63292aff2 .. fedbb7bf73 .. 2c565bc0f0 .. eae58d3c89   (checkpoint / storage / recovery)
a6683ea57d Use client ordering throughout the worker and clarify the annotation sync guide
40ce74e25f Reject unsupported sync change and answer versions consistently
9cb8a16303 Reconcile annotation submissions against trusted server rows
eb35fbca9b Expose client and server ordering for local annotation sync
97c0b199ac Queue server submissions and reconcile answers in the PDF transaction
d654553b30 Restore the file value only after the last server answer
```

All TS line refs below are at `57832c36e4` unless marked `@5c27`. Rust refs are at `707d4d9c9c`.
Running anything (cargo, the fixture scripts that call node) happens in the dev container.

---

## 1. Existing Rust layout at 707d4d9c9c

### 1.1 Module layout and visibility

`crates/epdf-engine/src/sync/mod.rs` (79 lines) says "One file per upstream file". Visibility rule
(mod.rs:1-36): what upstream exports from the package root is `pub`; upstream's `/runtime` entry
(planners, state) is `pub(crate)`, enforced by `compile_fail` doctests at mod.rs:12-30. A
`#![cfg_attr(not(test), allow(dead_code))]` at mod.rs:35 covers server-only code that no engine
path calls yet (the answer planner and `ServerOrder`).

```
pub(crate) mod answer;     // answer.ts      127 lines
pub mod codec;             // codec.ts       627
pub mod key;               // key.ts         199
pub(crate) mod local;      // local.ts       100
pub(crate) mod ordering;   // ordering.ts    211
pub mod owner;             // owner.ts        29
pub(crate) mod plan;       // plan.ts       1005
pub(crate) mod records;    // records.ts     447
pub mod revision;          // revision.ts     84
pub mod rights;            // rights.ts      427
pub(crate) mod state;      // state.ts       128
pub mod types;             // types.ts       452
#[cfg(test)] mod tests;
```

Root re-exports at mod.rs:63-79: `codec::{SyncTransferOptions, parse_sync_answer, parse_sync_change,
stringify_sync_answer, stringify_sync_change}`, key, owner, revision fns, `rights::{SyncAuthor,
SyncAuthorContext, SyncRightsVerdict, check_sync_record}`, and the types incl. `SYNC_CHANGE_FORMAT`,
`SYNC_CHANGE_VERSION`, `SyncAnswer`, `SyncSnapshot`.

### 1.2 Per-file inventory (main items)

`types.rs`
- `pub type ResourceId = String;` (types.rs:18), `pub type SyncAnnotation = Map<String, Value>;`
  (:27), `pub type SyncResourceRoles = Map<String, Value>;` (:31),
  `pub type SyncResources = IndexMap<ResourceId, Vec<u8>>;` (:34).
- `pub enum SyncKey` (:48) with hand Serialize/Deserialize, `to_value`/`from_value`.
- `pub struct SyncRevision { pub n: f64, pub session: String }` (:73), `n` stays a JS double.
- `pub struct SyncOwner` `#[serde(rename_all = "camelCase")]` (:126-133), `SyncExisting { owner }`.
- `pub struct SyncRecord` (:153) holds the raw `Value` in input field order; accessors
  `from_value`, `new`, `deleted`, `as_value`, `key`, `key_text`, `rev`, `data`, `is_delete`,
  `owner`, `resources`, `with`, `without` (:180-293). Identity comparisons go through `Rc` pointers.
- `pub const SYNC_CHANGE_FORMAT: &str = "embedpdf/sync";` (:308), `pub const SYNC_CHANGE_VERSION: u32 = 1;` (:310).
- `pub struct SyncBase { sha256, size_bytes: u64, layer_sha256: Option<String> }` camelCase,
  `skip_serializing_if` on the layer (:316-325).
- `pub struct SyncChange { format: String, version: u32, base, op_id, records, resources }` (:330).
- `pub struct SyncSnapshot { base, records, resources }` (:365).
- `pub struct SyncAnswer { records, none: Vec<SyncKey>, resources: Option<SyncResources> }` (:374).
- `pub enum SyncDropReason` `#[serde(rename_all = "kebab-case")]` with `as_str` (:382-419).
- `pub struct SyncDrop` (:421), `SyncApplyResult` (applied, superseded, kept_aside, waiting, dropped).

`state.rs`
- `pub(crate) type Rec = Rc<SyncRecord>;` (state.rs:13).
- `SyncUnansweredWrite { op_id: String, rev }` (:17), `SyncServerState { unanswered:
  IndexMap<String, Vec<SyncUnansweredWrite>>, kept_aside: IndexMap<String, Rec> }` (:25).
- `SyncUnconfirmedRecord { record: Rec, author: SyncAuthorContext }` (:35).
- `SyncState { records, waiting, waiting_by_link, unconfirmed, server: Option<..>, waiting_count: i64,
  waiting_bytes: i64 }` (:50-62). Rust `SyncState` doubles as upstream's `SyncTables`.
- `enum SyncOrdering { Peer, Server }` (:66), `empty_sync_state(order)` (:75),
  `highest_seen_of` (:86), `SyncShown` (:105), `trait SyncDocumentView { shown_of, is_shown (default),
  linked_to, came_with_file, file_of }` (:112-128).

`plan.rs`
- `enum SyncWrite { Create(Rec), Update(Rec), Revert(Rec), Remove { key, members } }` (plan.rs:51),
  `enum ShowType` (:60), `struct SyncPending { waiting_count, server, waiting_bytes }` (:68),
  `struct SyncPlan { writes, accepted, waiting, waiting_by_link, unconfirmed, pending, result }` (:77-91).
- `commit_sync_plan(state: &mut SyncState, plan: &SyncPlan)` (:95), sets counters at :129-131.
- `struct SyncApplyInput<'a> { state, records: &[SyncRecord], document: &dyn SyncDocumentView,
  author: Option<&SyncAuthorContext>, limits: Option<BundleLimits> }` (:136).
- `plan_sync_apply(input) -> Result<SyncPlan, EngineError>` (:158): one planner, one pass,
  `planner.receive(Rc::new(record.clone()), ..)` per record (:177-179). Note the `Rc::new` per call:
  input identity is not stable across planners today.
- `enum Placement { Waits, Holder(Option<String>) }` (:183).
- `sync_links_of(&SyncAnnotation) -> Vec<String>` (:202) and
  `problem_of(&SyncRecord, &dyn SyncDocumentView) -> Option<SyncDropReason>` (:229). Upstream moved
  both to `recordChecks.ts`.
- `struct DocumentOverlay` (:288), `struct SyncPlanner<'a>` (:369) with `limits`, `waiting_bytes`,
  `waiting_count`, `bytes` fields that upstream deleted. Methods: `new(state, document, limits,
  order: Option<SyncOrder>)` (:397), `standing_of`, `as_it_stands`, `existing_of`, `receive`
  (:493), `consider` (:510), `checked`, `check` (:550), `accept(key, record, submitted: Option<&Rec>)`
  (:578), `reconcile` (:626), `placement_of` (:658), `show` (:715), `remove`, `displace`,
  `take_out`, `closure_of` (:784, recursive), `has_room_to_wait` (:806), `wait` (:816, throws
  `waiting-full`), `unwait` (:839), `hold_unconfirmed` (:857, capacity check), `enqueue`,
  `release` (:887, private), `check_unconfirmed` (:909), `bytes_of` (:934), `finish` (:945),
  `result_of` (:965).
- `unanswered_write(op_id, rev)` (:1003).

`ordering.rs`
- `enum SyncOrder<'s> { Peer, Server(ServerOrder<'s>) }` (ordering.rs:17), `order_for` (:23),
  methods `is_unanswered`, `hold`, `submit(key, write: SyncUnansweredWrite, previous)` (:45), `kept`,
  `finish`, `server_mut`. Header (:4-7) documents that upstream's `receive` callback is split into
  `is_unanswered` plus the planner's own check.
- `newest_confirmed(Option<Rec>, Option<Rec>)` (:77), `enum Answered { Keeps, Removes, Shows(Rec) }`
  (:95), `struct ServerOrder` (:107) with `answer(key, op_id, row_of: impl FnOnce() -> Option<Rec>)`
  (:185).

`answer.rs`: `SyncAnswerInput<'a> { state, op_id, keys, answer: &SyncAnswer, document, limits }`
(answer.rs:24), `answered_record_of` (:38), `plan_sync_answer` (:65), `file_record_of` (:123).

`local.rs`: `SyncLocalChangeInput<'a> { state, change, op_id: &str, document, limits }` (local.rs:14),
`plan_local_change` (:30).

`codec.rs`: `SyncTransferOptions { limits: Option<BundleLimits> }` (codec.rs:29), private
`enum Payload { Change, Answer, Snapshot }` with `as_str`/`fields` (:34-56), constants (:58-64),
`type Sizes = IndexMap<String, u64>` (:67), `pub(crate) fn assert_sync_input(input: &Value,
resources: Option<&SyncResources>)` (:73), `change_envelope` (:90), `stringify_sync_change` (:111),
`parse_sync_change` (:130), `stringify_sync_answer` (:170), `parse_sync_answer` (:192), `read_text`
(:218), `decoded_length_of` (:270), `assert_manifest` (:278), `assert_base(Option<&Value>)` (:360,
always reports `Payload::Change`), `assert_record` (:390), `decode` (:474), `encode` (:491),
`sizes_of` (:497), `within_limit(payload, limits, limit: &str, value)` (:503), `invalid` (:526),
`stringified` (:534), `pub(crate) fn json_text(&Value)` (:547, byte-exact `JSON.stringify`),
`pub(crate) fn manifest_bytes_of(&Value) -> u64` (:625, `json_text(..).len()`).

`rights.rs`: `SyncAuthor` (rights.rs:24, Deserialize only), `SyncAuthorContext { author,
permission_flags, protection }` (:41, Deserialize only, no Serialize), `SyncRightsVerdict { Allowed {
record }, Refused { reason }, Unconfirmed }` (:52), `assert_annotation_name_prefix` (:65),
`assert_sync_author` (:79), `pub fn check_sync_record(record, existing: Option<&SyncExisting>,
author) -> Result<SyncRightsVerdict, EngineError>` (:121).

`records.rs`, `key.rs`, `owner.rs`, `revision.rs`: unchanged upstream in this range (`key.ts`,
`records.ts` diffs are empty). `revision.rs` has `MAX_SAFE_INTEGER` (:10), `utf16_cmp` (:20),
`is_valid_sync_revision(&Value)` (:59), `SyncRevision::is_valid` (:73).

### 1.3 Conventions to follow

- Naming: TS `camelCase` fn becomes `snake_case`; the doc comment names the TS symbol in backticks,
  e.g. `/// ... (`planSyncAnswer`)`. Struct fields `submissionId` become `submission_id`. Module
  header `//! ... (`core/src/sync/<file>.ts`)`. New file names: `answerKeys.ts` → `answer_keys.rs`,
  `recordChecks.ts` → `record_checks.rs`, `readCheckpoint.ts` → `read_checkpoint.rs`.
- Errors: every fallible fn returns `Result<_, EngineError>`. Build with
  `EngineError::with_message(EngineErrorCode::X, msg).with_details(serde_json::json!({..}))`
  (error.rs:255, :259). Message text is upstream's byte for byte. `EngineError` has no `cause`
  (error.rs:241-246); upstream `cause` is dropped or, as in `read_text` (codec.rs:243-248), put in
  `details.cause` only where a test checks it. A plain TS `throw new Error(..)` (invariant) has been
  mapped either to `expect`/`unreachable!` or to `EngineErrorCode::Unknown` (see the local
  `fn unknown(..)` helpers, e.g. features/annotation/write/create.rs:150).
- serde: public wire structs use `#[serde(rename_all = "camelCase")]`, optional fields
  `#[serde(default, skip_serializing_if = "Option::is_none")]`. Records stay `Value` so field order
  and malformed input survive; JSON text is written with `codec::json_text`, never
  `serde_json::to_string`, wherever bytes must equal upstream's.
- Maps: upstream `Map`/`Set` become `IndexMap`/`IndexSet` (insertion order matters). Upstream object
  identity (`===`, `Map<SyncRecord, ..>`, `Set<SyncRecord>`) becomes `Rc` pointer identity via
  `fn ptr(&Rec) -> usize` (plan.rs:362).
- Limits: `crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS, Limit,
  assert_within_limit}` and `bundle::{BundleKind, is_resource_id, resource_id_of, assert_resource_ids}`
  (transfer/bundle.rs:17, :131, :139, :148; transfer/limits.rs:16, :32, :64, :109). The codec's own
  `within_limit` takes the limit name as `&str`.

### 1.4 Tests

- Unit tests live in `crates/epdf-engine/src/sync/tests/`, one module per upstream test file
  (`tests/mod.rs` lists them). `tests/devices.rs` (1960 lines) is the port of
  `test/helpers/syncDevices.ts` (`SimDevice`, `SimFile`, `SimServer`, `SyncNetwork`, `Random`);
  `tests/support.rs` holds per-file helpers upstream repeats (`record`, `reply_to`, `popup_of`,
  `keys_of`, `last_writes`, `reasons_of`, `as_author`, `SELF_ONLY`).
- Each test is a `#[test] fn` named by the snake_cased `it(...)` string, preceded by
  `// ts: packages/engine/core/test/sync/<file>.test.ts:<line>` (e.g. tests/answer.rs:51-52).
  Codec tests prefix the describe text (`stringify_and_parse_change_...`, tests/codec.rs:117); plan,
  local, answer tests do not. Follow the file's existing practice. The `// ts:` lines cite
  `@5c27` line numbers and need refreshing to `57832c36e4` lines (listed in section 3).
- Fixtures: `src/sync/tests/fixtures/codec/*.json` (change, answer, answer-bare, snapshot,
  change-base-reordered, change-doubles), written by upstream's codec through
  `docs/research/upstream-catchup-2026-12-14/scripts/cu-c5/codec-round-trip.sh write` (runs node via
  `codec-fixtures.ts`; dev container only) and consumed by `tests/codec_round_trip.rs` with
  `include_str!`. `crates/epdf-uniffi/tests/sync_codec_doubles.rs:13` also includes
  `change-doubles.json`.
- Precedent for reading an upstream file from the package tree in a test:
  `crates/epdf-engine/src/error.rs:338-340`
  (`Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/engine/core/src/errors/EngineErrorCode.ts")`).
- Integration tests in `crates/epdf-engine/tests/sync_*.rs` drive the engine (`features::sync`).
  `tests/sync_exports.rs` ports entry-graph.test.ts:99. `src/sync/tests/exports.rs` ports :107.
- Engine-level consumers of the core types: `features/sync/record_store.rs` (the `SyncRecordStore`
  journal, uses `SyncOrdering::Peer` at :34, journals 5 maps, :73-90), `features/sync/tracker.rs`
  (`begin_job`/`end_job` save and restore `waiting_count`/`waiting_bytes` at :546, :585-590;
  `op_id` at :45, :632), `features/sync/client.rs` (`assert_sync_input` at :294 and :400),
  `features/sync/write_plan.rs::draft_of_record` (:387, the Rust `syncDraftOf`),
  `features/sync/session_view.rs` (implements `SyncDocumentView`),
  `features/sync/tests/record_store.rs` (counter asserts at :233, :244, :268, :275).

### 1.5 Wire flatten/unflatten

There is no Rust port of `packages/engine/core/src/wire/flatten.ts`. `git grep unflatten` at
707d4d9c9c finds only `crates/plugins/i18n/src/ffi.rs:133` (`pub fn unflatten(flat:
HashMap<String, String>) -> Result<TranslationDictionary, Error>`), an unrelated translation-key
helper. The other `fn flatten` hits (annotation/page flattening, bezier) are unrelated too. See
section 5.

---

## 2. Upstream file by file

### 2.1 `types.ts` (changed) → `types.rs`

Change: answers become a versioned envelope bound to one submission, and submissions get a type.

- New `SyncSubmission { submissionId: string; change: SyncChange }` (types.ts:149-152). "A retry
  sends the same id and the same change, even after later edits."
- New `SYNC_ANSWER_FORMAT = 'embedpdf/sync-answer'` (types.ts:154), `SYNC_ANSWER_VERSION = 1` (:155).
- New `type SyncAnswerRows = Pick<SyncAnswer, 'records' | 'none'>` (:158).
- `SyncAnswer` (:161-171) gains `format`, `version`, `base: SyncBase`, `submissionId`; `resources`
  is no longer optional. Doc: "Bytes named by the submission itself can be omitted from this answer."
- `SyncDropReason` `'waiting-full'` doc now "A checked input needs more room to wait than the limits
  allow." (doc only).

Proposed Rust:

```rust
/// `SYNC_ANSWER_FORMAT`.
pub const SYNC_ANSWER_FORMAT: &str = "embedpdf/sync-answer";
/// `SYNC_ANSWER_VERSION`.
pub const SYNC_ANSWER_VERSION: u32 = 1;

/// A change and the id it is sent under, the same on every retry (`SyncSubmission`).
#[derive(Debug, Clone, PartialEq)]
pub struct SyncSubmission { pub submission_id: String, pub change: SyncChange }

/// A server's answer to one submission on this exact file and saved layer (`SyncAnswer`).
#[derive(Debug, Clone, PartialEq)]
pub struct SyncAnswer {
    pub format: String,          // keep, as SyncChange does, so a version-2 value can be built and refused
    pub version: u32,
    pub base: SyncBase,
    pub submission_id: String,
    pub records: Vec<SyncRecord>,
    pub none: Vec<SyncKey>,
    pub resources: SyncResources, // no longer Option
}

/// The rows of an answer: every submitted key decided exactly once (`SyncAnswerRows`).
#[derive(Debug, Clone, Copy)]
pub struct SyncAnswerRows<'a> { pub records: &'a [SyncRecord], pub none: &'a [SyncKey] }
impl SyncAnswer { pub fn rows(&self) -> SyncAnswerRows<'_> { .. } }
```

Add `SYNC_ANSWER_FORMAT`, `SYNC_ANSWER_VERSION`, `SyncSubmission` to the root re-export (mod.rs:75-79);
upstream public.ts exports `SyncSubmission` from the root. Every `SyncAnswer { records, none,
resources: None }` literal breaks: tests/answer.rs:36, tests/devices.rs:1459.

### 2.2 `state.ts` (changed) → `state.rs`

- New `type WaitingUsage = Pick<BundleLimits, 'items' | 'manifestBytes' | 'resources' | 'bundleBytes'>`
  (state.ts:6-9).
- `SyncUnansweredWrite.opId` → `submissionId` (:12-16).
- `SyncState` (:43-54): drops `waitingCount`, `waitingBytes`; adds
  `unresolved: ReadonlyMap<string, boolean>`, `waitingUsage: ReadonlyMap<string, WaitingUsage>`,
  `waitingReferences: ReadonlyMap<string, number>` ("Derived client indexes. A writer's unresolved
  work is a subset of all their waits.").
- `emptySyncState(order: 'client' | 'server' = 'client')` (:57): `'peer'` renamed `'client'`.
- `SyncDocumentView` (:94) gains optional `resourceBytesOf?(id: ResourceId): number` ("Length of a
  retained or incoming buffer, when the engine holds resource bytes.").

Proposed Rust:

```rust
/// What a writer's waiting records take, in the limits' terms (`WaitingUsage`).
/// Signed: a delta can pass through negative inside one plan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WaitingUsage { pub items: i64, pub manifest_bytes: i64, pub resources: i64, pub bundle_bytes: i64 }

pub(crate) struct SyncUnansweredWrite { pub submission_id: String, pub rev: SyncRevision }

pub(crate) struct SyncState {
    pub records, pub waiting, pub waiting_by_link, pub unconfirmed,
    pub unresolved: IndexMap<String, bool>,
    pub waiting_usage: IndexMap<String, WaitingUsage>,
    pub waiting_references: IndexMap<String, i64>,
    pub server: Option<SyncServerState>,
}
pub(crate) enum SyncOrdering { Client, Server }   // rename Peer → Client

pub(crate) trait SyncDocumentView {
    ...
    /// `resourceBytesOf`: `None` when the engine holds no bytes for `id`.
    fn resource_bytes_of(&self, _id: &str) -> Option<u64> { None }
}
```

Knock-on: `features/sync/record_store.rs:34` (`SyncOrdering::Peer`), its journal must also note and
take back the three new maps (upstream `SyncRecordStore.ts` wraps them in `JournaledMap`; that file
is in the services diff, outside this map), `features/sync/tracker.rs:546, :585-590` (counters go;
the journal covers the new maps), `features/sync/tests/record_store.rs:233-275`,
`tests/devices.rs:394-396, :687` (the waiting-count invariant in `checkDocument` is deleted upstream).

### 2.3 `rights.ts` (changed) → `rights.rs`

Only new constants (rights.ts:16-18):

```ts
/** Sending pending work reads and exports it. Receiving answers can replace annotations. */
export const SYNC_OUTGOING_CAPABILITIES = ['doc.annotate.read', 'doc.download'] as const;
export const SYNC_INCOMING_CAPABILITIES = ['doc.annotate.modify', 'doc.annotate.import'] as const;
```

Rust: `pub(crate) const SYNC_OUTGOING_CAPABILITIES: [&str; 2] = ["doc.annotate.read", "doc.download"];`
and `pub(crate) const SYNC_INCOMING_CAPABILITIES: [&str; 2] = ["doc.annotate.modify", "doc.annotate.import"];`
(`/runtime` exports, so crate-private). Consumers are engine level: upstream
`engine/main/src/document/LocalDocumentSync.ts:550` and `engine/services/src/worker-host/WorkerHost.ts:1114`.

`waiting.ts` needs the byte length of a `SyncAuthorContext` as `JSON.stringify` writes it
(`manifestBytesOf(author)`, waiting.ts:204). `SyncAuthorContext` and `SyncAuthor` are
`Deserialize` only (rights.rs:22, :39). Add a `to_value()` (or `Serialize`) whose field order
matches the object the TS engine builds; that order is set by whoever constructs the context
(TS guard `syncAuthorContext`), so check it against the services/main source before relying on
byte counts. Tests that pin the number: waiting.test.ts:452 ("bounds retained author grants ...").

### 2.4 `recordChecks.ts` (new, 55 lines) → new `record_checks.rs`

Pure move of `syncLinksOf` and `problemOf` out of plan.ts (they were plan.ts:85-127 @5c27). One
signature change: `problemOf(record, document: Pick<SyncDocumentView, 'cameWithFile'>)`
(recordChecks.ts:21-24) so reconcile and checkpoint reading can call it with no document.

- `syncLinksOf(data: SyncAnnotation): string[]` (recordChecks.ts:9-14).
- `problemOf(record, document): SyncDropReason | null` (recordChecks.ts:21-55). Body identical to
  the old one.

Rust (move plan.rs:190-285 including `truthy` and `page_equals`):

```rust
//! What makes a record unusable, and what it links to (`core/src/sync/recordChecks.ts`).
pub(crate) fn sync_links_of(data: &SyncAnnotation) -> Vec<String>;
pub(crate) fn problem_of(record: &SyncRecord, came_with_file: &dyn Fn(&str) -> bool) -> Option<SyncDropReason>;
```

Call sites to update: plan.rs (`receive` :497), answer.rs:69 (now through
`|key| document.came_with_file(key)`), local.rs:6 (import), tests/devices.rs (imports
`sync_links_of` from plan today; syncDevices.ts now imports from recordChecks).

### 2.5 `answerKeys.ts` (new, 33 lines) → new `answer_keys.rs`

```ts
export function answerRowsOf(answer: SyncAnswerRows, expected?: readonly SyncKey[]): Map<string, SyncRecord | null>
```
(answerKeys.ts:7-33). Rows from `records` then `none` (null); keys must be valid and distinct across
both lists; with `expected`, the set must equal the expected keys exactly. Errors, all `InvalidArg`,
no details, verbatim:
- `'sync answer: invalid key'` (:14)
- `` `sync answer: repeated key ${text}` `` (:17)
- `'sync answer: keys differ from the submission'` (:28-29)

Note `isSyncKey(key)` runs on the `SyncKey` object; in Rust records hold `Value`, so use
`record.field("key")` with `is_sync_key(&Value)` and `SyncKey::from_value`.

```rust
pub(crate) fn answer_rows_of(
    records: &[SyncRecord], none: &[SyncKey] /* or none: &[Value] when called from the codec */,
    expected: Option<&[SyncKey]>,
) -> Result<IndexMap<String, Option<Rec>>, EngineError>;
```

The codec calls it on raw JSON (`none` entries may be any value), plan_sync_answer on typed rows.
Either take `&[Value]` for both lists and convert at the typed call site, or keep two thin wrappers
over one core.

### 2.6 `draft.ts` (new, 25 lines) → new `draft.rs`

```ts
export function syncDraftOf(record: SyncRecord, parent?: AnnotationRef): AnnotationDraft
```
(draft.ts:12-25). Throws `InvalidArg` `'sync: a deletion has no draft'` for null data; otherwise
`writableDraftOf({...data, reply: null, parent: <given or {kind:'baseIndex', page:
pageOfSyncKey(key), baseIndex: 0}> for popups}, 'sync: ' + encodeSyncKey(key))`. This was the
private `draftOfRecord` in services `writeSyncPlan.ts`; upstream lifted it to core so `reconcile.ts`
and `readCheckpoint.ts` can run the same schema check with no PDF.

The Rust twin already exists as `features/sync/write_plan.rs:387-419` (`draft_of_record(record,
parent, owned)`) and it needs an open document for the page box inside `check`. Proposed:

```rust
/// The draft a record writes (`syncDraftOf`).
pub(crate) fn sync_draft_of(
    record: &SyncRecord,
    parent: Option<&AnnotationRef>,
    check: &mut DraftCheck<'_>,   // features::transfer::plan_annotation::DraftCheck (plan_annotation.rs:46)
) -> Result<Map<String, Value>, EngineError>;
```

and have `write_plan.rs::draft_of_record` call it with its box-aware check. For reconcile and
checkpoint reading there is no page box: the porter needs a document-free check. Options: convert
with a unit page box and run `prepare::check_draft` (prepare.rs:1204), or add a page-space schema
check. Decide before porting `reconcile`/`read_checkpoint`; the fixtures exercise it only on valid
squares and a file attachment, so a wrong choice would surface only in the malformed-row tests.

### 2.7 `codec.ts` (changed, 376 lines of diff) → `codec.rs`

Summary: snapshot JSON (versioned, with stringify/parse), a snapshot splitter, versioned answers with
envelope checks before field checks, a shared version check with `unsupported-version` details, an
`'envelope'` mode for trusted in-memory input, and per-record resource checks for answers.

Constants (codec.ts:41-55), verbatim:
- `SYNC_SNAPSHOT_FORMAT = 'embedpdf/sync-snapshot'`, `SYNC_SNAPSHOT_VERSION = 1` (module-private).
- `PAYLOAD_FIELDS.answer = ['format','version','base','submissionId','records','none','resources']`;
  change and snapshot unchanged.
- unchanged: `RECORD_FIELDS`, `RESOURCE_ENTRY_CHARACTERS = 81`, `ENVELOPE_CHARACTERS = 512`.

Functions, with proposed Rust:

1. `assertSyncInput(input, check: 'manifest' | 'envelope' = 'manifest')` (codec.ts:62-85).
   Order: not an object → `invalid('change', 'it is not an object')`; `input.format ===
   SYNC_SNAPSHOT_FORMAT` → `invalid('snapshot', 'use parseSyncSnapshot(text) before calling
   apply()')`; payload = change if any of format/version/opId present, else snapshot;
   `assertEnvelope(payload, input)`; `sizes = sizesOf(payload, input.resources)`; in envelope mode:
   `records` must be an array (`'records is not a list'`), then
   `transferBytes(payload, { records, none: [] }, sizes, DEFAULT_BUNDLE_LIMITS, payload === 'change')`
   and return (no per-record checks; a snapshot's manifest is not measured); else `assertManifest`.
   ```rust
   #[derive(Clone, Copy, PartialEq, Eq)] pub(crate) enum SyncInputCheck { Manifest, Envelope }
   pub(crate) fn assert_sync_input(input: &Value, resources: Option<&SyncResources>, check: SyncInputCheck) -> Result<(), EngineError>;
   ```
   `resources: None` stands for "input.resources is not a record" (→ `missing resources` from the
   envelope). Callers: features/sync/client.rs:294 (author given → Manifest), :400 (trusted
   snapshot → Envelope per upstream LocalDocumentSync.ts:376-381), codec_round_trip.rs:36.
2. `stringifySyncChange` (:91-104): now `assertEnvelope('change', change)` before `assertManifest`.
3. `parseSyncChange` (:114-123): unchanged except what `readText`/`assertManifest` now do.
4. `splitSyncSnapshot(snapshot, options?): SyncSnapshot[]` (:132-199), new, public.
   ```rust
   pub fn split_sync_snapshot(snapshot: &SyncSnapshot, options: SyncTransferOptions) -> Result<Vec<SyncSnapshot>, EngineError>;
   ```
   Algorithm, exactly: `assertEnvelope('snapshot')`, `assertFields('snapshot')`, sizes. `emptyBytes
   = manifestBytesOf({ records: [], none: [] })` (24 bytes). Per record in order: `assertRecord`;
   `ids` = distinct values of `record.resources`; `bytes = manifestBytesOf(record)`; for each id
   check `resourceBytes` and sum `newFiles`/count `additional` for ids not yet in the part;
   `next = manifest + 1 + bytes`; if the part is nonempty and any of `records.length + 1 > items`,
   `count + additional > resources`, `next > manifestBytes`, `next + files + newFiles > bundleBytes`
   → flush. Then `manifest += bytes + (records.length ? 1 : 0)`, push, add new ids. When a part has
   exactly one record, check `items` (1), `resources` (count), `manifestBytes` (manifest),
   `bundleBytes` (manifest + files) so a lone oversized row throws `PayloadTooLarge` with payload
   `snapshot`. After the loop `assertNamedResources`; if no records at all, `transferBytes('snapshot',
   {records, none: []}, sizes, limits)`; final flush (so an empty snapshot yields one empty part).
   Parts share the input's records and byte arrays (TS identity; in Rust clone).
5. `stringifySyncSnapshot(snapshot, options?): string` (:202-217), new, public:
   `assertEnvelope('snapshot')`, `assertManifest('snapshot', ...)`, then JSON
   `{ format: 'embedpdf/sync-snapshot', version: 1, base, records, resources: encode(resources) }`.
   ```rust
   pub fn stringify_sync_snapshot(snapshot: &SyncSnapshot, options: SyncTransferOptions) -> Result<String, EngineError>;
   ```
6. `parseSyncSnapshot(text, options?): Promise<SyncSnapshot>` (:220-230), new, public. `readText`
   strips and checks the header, then manifest, decode, return `{ base, records, resources }`.
   ```rust
   pub fn parse_sync_snapshot(text: &str, options: SyncTransferOptions) -> Result<SyncSnapshot, EngineError>;
   ```
7. `assertSyncAnswer(answer, limits = DEFAULT_BUNDLE_LIMITS, submitted?)` (:233-240), new (runtime):
   envelope then manifest with `submitted`.
   ```rust
   pub(crate) fn assert_sync_answer(answer: &SyncAnswer, limits: &BundleLimits, submitted: Option<&SyncResources>) -> Result<(), EngineError>;
   ```
8. `stringifySyncAnswer` (:243-246): `assertSyncAnswer(answer, options?.limits)` then
   `JSON.stringify({ ...answer, resources: encode(answer.resources) })`. Field order in TS follows the
   object; parse yields `format, version, base, submissionId, records, none, resources`, which is
   also the order in the fixtures. `reconcile.ts:220-228` builds `submissionId` before `base`; the
   fixtures compare parsed JSON, so one fixed Rust order is fine.
9. `parseSyncAnswer` (:249-259): resources required now (no `?? {}`), returns the full envelope.
10. `readText` (:262-304): length check unchanged. After `JSON.parse`, for `snapshot`: must be an
    object (`'it is not an object'`), `format !== SYNC_SNAPSHOT_FORMAT` → `'unknown format'`,
    `assertSyncVersion('snapshot', 1, version)`, then continue with the rest of the object. Then
    `assertEnvelope(payload, value)` for every payload (replaces the old `'it has no resources'`
    and the answer's optional resources at codec.rs:255-261).
11. `assertSyncVersion(payload: Payload | 'checkpoint', expected, received)` (:307-327), new, runtime:
    not `Number.isSafeInteger(received)` → `InvalidArg` `` `sync ${payload}: missing or malformed version` ``,
    with `details: { reason: 'invalid-checkpoint' }` only when payload is `'checkpoint'`; different
    → `InvalidArg` `` `sync ${payload}: unsupported version ${received}` `` with
    `details: { reason: 'unsupported-version', expected, received }`.
    ```rust
    pub(crate) fn assert_sync_version(payload: &str /* "change"|"answer"|"snapshot"|"checkpoint" */, expected: u32, received: Option<&Value>) -> Result<(), EngineError>;
    ```
    `Number.isSafeInteger`: a JSON number with no fraction and `|n| <= 2^53-1`; `1.5`, `"1"`,
    `null`, missing all fail. Message prints `received` as JS `String(n)` (use `js_string`).
12. `assertEnvelope(payload, value)` (:330-349), new, private. Order: object; for change/answer
    `format` must equal `SYNC_CHANGE_FORMAT`/`SYNC_ANSWER_FORMAT` (`'unknown format'`), then
    `assertSyncVersion`; `resources` must be a record (`'missing resources'`); change:
    `opId` nonempty string (`'missing operation id'`); answer: `submissionId` nonempty string
    (`'missing submission id'`). This replaces the old change checks inside `assert_manifest`
    (codec.rs:288-307), whose messages (`unknown format "x"`, `unknown version 2`,
    `its opId is not a string`) are gone.
13. `transferBytes(payload, manifest, sizes, limits, measureManifest = true): number`
    (:351-367), new, private: `items` (records + none), `resources` (sizes.size), `manifestBytes`
    (0 when not measured), each `resourceBytes`, `bundleBytes`. Returns the byte total.
14. `assertManifest(payload, value, sizes, limits, submitted?)` (:375-414): `assertFields`, then
    `transferBytes` where the measured manifest for an answer is
    `{ format, version, base, submissionId, records, none }` (envelope fields count), else
    `{ records, none }`; `assertRecord` each; for answers: `answerRowsOf({ records, none })`,
    `withinLimit('resources', named.size)`, and with `submitted`, each named id not in `sizes` must be
    in `submitted` (`` `missing resource ${id} in this submission` ``), checked for `resourceBytes`
    and added to `bundleBytes`, then `bundleBytes` checked; finally `assertNamedResources`.
15. `assertFields` (:421-435): unknown field (`` `it has an unknown field '${field}'` ``), then
    `assertBase(payload, value.base)` for every payload (answers too now), `records` list, `none`
    list for answers.
16. `assertNamedResources` (:437-447): the old tail of `assert_manifest` (codec.rs:341-355).
17. `assertBase(payload, base)` (:451-469): now reports the given payload, not always `change`
    (codec.rs:360 hard-codes `Payload::Change`).
18. `assertRecord` (:472-525): for answers the revision must be valid (`` `${where} has an invalid
    revision` `` via `isValidSyncRevision`), a named id need not be in `sizes`, and
    `assertSyncRecordResources(data, record.resources, payload, where)` runs.
19. `assertSyncRecordResources(data, resources, payload, where)` (:527-541), new, exported (runtime):
    no data → resources must be empty (`` `${where} is a deletion with resources` ``); subtype must be
    in `ANNOTATION_SUBTYPES` and not `unsupported`/`widget` (`` `${where} has an unsupported kind` ``);
    then `assertAnnotationResources(subtype, resources, 'create')` (messages unprefixed:
    `` `a ${subtype} annotation takes no '${role}' resource` ``,
    `` `creating a ${subtype} annotation needs its '${role}' resource` ``).
    ```rust
    pub(crate) fn assert_sync_record_resources(data: Option<&Value>, resources: &Map<String, Value>, payload: &str, place: &str) -> Result<(), EngineError>;
    ```
    Rust pieces: `features::annotation::subtype::ANNOTATION_SUBTYPES` (subtype.rs:46),
    `features::annotation::write::prepare::assert_resources(subtype, &DraftResources, create)`
    (prepare.rs:1376) which takes byte slices; add a presence-only variant or build a
    `DraftResources` with empty slices for the roles present.
20. `sizesOf(payload, resources)` (:576-587): error names the payload (`resource X is not bytes`).
    In Rust `SyncResources` is typed bytes, so the check cannot fail; only the signature changes.

Make `Payload` reachable as text for `assert_sync_version` (add a `Checkpoint` variant or take `&str`).
Root exports to add (public.ts): `parse_sync_snapshot`, `split_sync_snapshot`,
`stringify_sync_snapshot`.

### 2.8 `ordering.ts` (changed) → `ordering.rs`

- `SyncOrder.submit(key, submissionId: string | undefined, rev, previous?)` (ordering.ts:16-21).
- `peer` renamed `clientOrder` (:26).
- `ServerOrder.submit` (:92-104): `if (!submissionId) throw new Error('sync: missing submission for a
  local write')`; pushes `{ submissionId, rev: { ...rev } }`.
- `hold` (:106-110) now `if (newestConfirmed(row, current) !== row) return;`, same outcome as the Rust
  `later(&current, &row)` test (ordering.rs:172-180).
- `answer(key, submissionId, row: SyncRecord | null)` (:113-127): takes the row, not a thunk; doc
  "Undefined keeps the local value. Null leaves the key as it was at open."

Rust:

```rust
pub(crate) enum SyncOrder<'s> { Client, Server(ServerOrder<'s>) }       // Peer → Client
pub fn submit(&mut self, key: &str, submission_id: Option<&str>, rev: &SyncRevision, previous: Option<&Rec>) -> Result<(), EngineError>;
// ServerOrder::submit: None → Err(EngineError::with_message(EngineErrorCode::Unknown, "sync: missing submission for a local write"))
pub fn answer(&mut self, key: &str, submission_id: &str, row: Option<Rec>) -> Answered;
pub(crate) enum Answered { Keeps, /* null */ Original, Shows(Rec) }  // rename Removes: the caller now decides
```

`unanswered_write(op_id, rev)` at plan.rs:1003 goes away (submit builds the write).

### 2.9 `answer.ts` (changed) → `answer.rs`

- `SyncAnswerInput` (answer.ts:21-29): `opId` → `submissionId`; `answer: SyncAnswerRows`; `limits`
  stays declared but is no longer read.
- `planSyncAnswer` (:55-92): `rows = answerRowsOf(answer, input.keys)` first (replaces the
  missing-key check and its `no row and no "none" for ...` message, answer.rs:79-90); then
  `problemOf` on each record (`` `sync answer: a record is ${problem}` ``, details `{ reason }`,
  unchanged); then the client-order refusal, message now
  `'A document using client ordering cannot receive a server answer'` (:70); planner built without
  limits; loop over `input.keys` in submission order:
  `confirmed = order.answer(key, submissionId, rows.get(key)!)`; `undefined` → continue;
  `shown = confirmed ?? (document.cameWithFile(key) ? fileRecordOf(key, document) : null)`; shown →
  `planner.accept(key, shown)`; else accepted null, unwait, remove if shown.
- The file is read only when nothing confirmed is left (test answer.test.ts:168).

Rust:

```rust
pub(crate) struct SyncAnswerInput<'a> {
    pub state: &'a SyncState, pub submission_id: &'a str, pub keys: &'a [SyncKey],
    pub answer: SyncAnswerRows<'a>, pub document: &'a dyn SyncDocumentView, pub limits: Option<BundleLimits>,
}
pub(crate) fn plan_sync_answer(input: SyncAnswerInput<'_>) -> Result<SyncPlan, EngineError>;
```

Visible behavior change: a refusal with no row no longer puts the file row into `kept_aside`
(gateServer.test.ts:69-75).

### 2.10 `local.ts` (changed) → `local.rs`

- `SyncLocalChangeInput.opId` → `submissionId?: string` (local.ts:13-14, "Stable on retry. Only server
  submissions enter the unanswered index."); `limits` stays declared, unused.
- Planner built without limits (:28); `planner.order.submit(key, input.submissionId, record.rev,
  previous)` (:44); returns `accountForWaiting(input.state, input.document, planner.finish()).plan`
  (:67), which only fills `capacity` for client order (no `checked`, so no excess).
- `syncLinksOf` now from recordChecks.

Rust: `submission_id: Option<&'a str>`; `planner.order.submit(&key, input.submission_id, &rev,
previous)?`; end with `Ok(account_for_waiting(input.state, input.document, planner.finish()?, None,
None)?.0)`. `planner.wait(..)` no longer fails, so the `?` on it goes (see plan).

### 2.11 `plan.ts` (changed, 351-line diff) → `plan.rs`

Summary: waiting capacity moves out of the planner into `waiting.ts` (per-writer, after links
settle); `planSyncApply` becomes a bounded multi-pass loop; early replies are released after each
input; `revert` is decided in `show()` and only in server order; `closureOf` is iterative.

Exact pieces:
- `SyncPlan` (plan.ts:59-71): adds `capacity?: WaitingChanges`; `pending: Pick<SyncState, 'server'>`
  (counters gone).
- `SyncTables` (:74-82): adds `unresolved`, `waitingUsage`, `waitingReferences`.
- `commitSyncPlan` (:89-123): installs `capacity` when present: `unresolved` true → set, false →
  delete; `usage` with `items` nonzero → set, else delete; `references` nonzero → set, else delete.
- `MAX_PLANNING_PASSES = 8` (:139). Comment: "Normal deliveries need one pass, and an independent
  refusal needs a second. Leave room for dependent moves without allowing a pass per input record."
- `planSyncApply` (:155-221). Items check and `assertSyncAuthor` unchanged. Then:
  `refused: Set<string>`, `dropped: Map<SyncRecord, SyncDrop>`, `checked = author && new
  Set(input.records)`. For `pass` 1..=8: new planner; for each input not in `dropped`:
  `planner.receive(record, author, refused)` then `planner.release(deferredChecks)`; after the
  loop `for key of deferredChecks: planner.enqueue(key)`; `{plan, excess} =
  accountForWaiting(state, document, planner.finish(), checked, input.limits)`; if no excess or no
  author: return `plan`, prepending earlier passes' drops to `result.dropped` when any. Otherwise
  move this pass's drops of checked inputs into `dropped`, and add the keys from
  `independentRefusals(input, plan, excess)` to `refused`. After 8 passes throw
  `PayloadTooLarge` `'sync: too many dependent refusals, send smaller batches'` with
  `details: { reason: 'sync-too-complex', limit: 'planningPasses', max: 8, value: 9 }`
  (MAX + 1).
- `independentRefusals({state, document}, plan, excess): SyncRecord[]` (:223-268), new, private.
  Port line for line; note `missing(key) = plan.capacity?.unresolved.get(key) ??
  state.unresolved.has(key)` and that `affected` and `changed` grow while iterated.
- `WAITS`, `Placement` move below (no content change).
- `SyncPlanner` constructor `(state, document, order = orderFor(state.server))` (:349-356): no limits.
- `receive(record, author, refused?)` (:405-418): passes `refused?.has(key)` as `full` to
  `consider`.
- `consider(key, record, author?, full = false)` (:420-431): `accept(key, effective)` (no
  `submitted`).
- `check(key, record, author, full)` (:433-460): `if (verdict.status === 'refused' || full)` push a
  drop with the refusal reason, or `'waiting-full'` when allowed/unconfirmed but `full`; return
  null. Comment: "A newer row may have superseded this revision before its first check."
- `accept(key, record)` (:462-483): the `hasRoomToWait`/`submitted` drop is gone; show type is
  just `shown ? 'update' : 'create'`.
- `show(key, record, holder, type: 'create' | 'update')` (:556-574): `restore = this.state.server
  && record.rev.n === FILE_REVISION.n` turns the write into `revert`. Consequence: in client order a
  file-revision row now writes create/update; in server order a released waiting file child now
  writes revert.
- `closureOf` (:609-620): explicit stack, children pushed reversed so the order is the same
  pre-order as the recursion. Rust plan.rs:784-801 recurses; convert.
- `hasRoomToWait` removed; `wait` (:623-630) and `unwait` (:632-636) lose all counting and the
  `'sync: no room to retain a removed annotation'` throw; `holdUnconfirmed` (:645-656) loses its
  `waiting-full` drop.
- `release(deferredChecks?: Set<string>)` (:666-682) is public now. With `deferredChecks`, a key
  with held candidates is added to the set instead of checked. Iteration "visits keys enqueued
  while releasing their parents" (the Rust `shift_remove_index(0)` loop already does).
- `checkUnconfirmed` (:684-695): counters gone; still calls `consider(key, record, author)` with no
  `full`.
- `finish()` (:698-710): `pending: server ? { server } : {}`.

Proposed Rust:

```rust
pub(crate) struct SyncPending { pub server: Option<SyncServerState> }
pub(crate) struct SyncPlan { ..., pub capacity: Option<WaitingChanges>, pub pending: SyncPending, pub result: SyncApplyResult,
    /// The inputs behind `result`, by identity, for `account_for_waiting` and the pass loop.
    pub(crate) outcomes: PlanOutcomes }
const MAX_PLANNING_PASSES: u32 = 8;
pub(crate) fn plan_sync_apply(input: SyncApplyInput<'_>) -> Result<SyncPlan, EngineError>;
fn independent_refusals(input: &SyncApplyInput<'_>, plan: &SyncPlan, excess: &[Rec]) -> Vec<Rec>;
impl SyncPlanner<'a> {
    pub fn new(state: &'a SyncState, document: &'a dyn SyncDocumentView, order: Option<SyncOrder<'a>>) -> Self;
    pub fn receive(&mut self, record: Rec, author: Option<&SyncAuthorContext>, refused: Option<&IndexSet<String>>) -> Result<(), EngineError>;
    pub fn accept(&mut self, key: &str, record: Rec) -> Result<(), EngineError>;
    pub fn wait(&mut self, key: &str, record: Rec);              // infallible now
    pub fn release(&mut self, deferred: Option<&mut IndexSet<String>>) -> Result<(), EngineError>;
}
```

Identity across passes is the one real Rust design point. Upstream keys `dropped`, `checked`,
`originals` and `candidates` by the input object, and `accountForWaiting` filters
`plan.result.waiting` and `plan.result.dropped` by identity, but Rust's `SyncApplyResult` holds
cloned `SyncRecord`s. Wrap each input in an `Rc` once, before the pass loop
(`let inputs: Vec<Rec> = input.records.iter().map(|r| Rc::new(r.clone())).collect()`), reuse the
same `Rc`s in every pass, and have `finish()` also return the `Rc`s behind
`result.waiting`/`result.dropped` (for example `outcomes: { waiting: Vec<Rec>, dropped:
Vec<(Rec, SyncDropReason)> }`), so the waiting module and the loop compare `ptr`s. The planner
already keeps these as `received` and `dropped: Vec<(Rec, SyncDropReason)>` (plan.rs:385-391).

`commit_sync_plan` keeps signature `(state: &mut SyncState, plan: &SyncPlan)`; drop the counter
writes at plan.rs:129-131, add the capacity install.

### 2.12 `waiting.ts` (new, 230 lines) → new `waiting.rs`

Per-writer waiting allowance, computed after links settle.

Constants (waiting.ts:9-16), verbatim:
```ts
const WAITING_LIMITS: WaitingUsage = { items: 10_000, manifestBytes: 16 * 1024 * 1024, resources: 2_000, bundleBytes: 50 * 1024 * 1024 };
const EMPTY: WaitingUsage = { items: 0, manifestBytes: 0, resources: 0, bundleBytes: 0 };
```
(16 777 216 and 52 428 800 bytes.)

Exports:
- `interface WaitingChanges { unresolved: ReadonlyMap<string, boolean>; usage: ReadonlyMap<string,
  WaitingUsage>; references: ReadonlyMap<string, number> }` (:18-22).
- `accountForWaiting(state, document, plan, checked?: ReadonlySet<SyncRecord>, limits: WaitingUsage =
  WAITING_LIMITS): { plan: SyncPlan; excess: SyncRecord[] }` (:162-230). `planSyncApply` passes
  `input.limits` (a `BundleLimits`, possibly undefined). Undefined falls back to `WAITING_LIMITS`,
  a given `BundleLimits` is used field for field. In Rust:
  `limits.map(WaitingUsage::from_bundle).unwrap_or(WAITING_LIMITS)`.

Internals to port exactly:
- `unresolvedOf(state, document, plan)` (:29-75). `waiting(key)` reads the plan's map first, even a
  `null` entry. `affected` starts as plan.waiting keys plus plan.accepted keys and grows with waiting
  children while it is iterated (JS `Set` iteration visits additions: use an `IndexSet` with an index
  loop). For each affected key: writer = `row?.data?.modifiedBy` (truthy); no writer → if
  `state.unresolved` has the key, record `false`; else count links (deduped by `new Set`) that are
  missing (no accepted/standing target and not `cameWithFile`) or whose waiting row has the same
  writer and is affected or already unresolved. Peel: zero-count keys are pushed to `resolved`,
  which grows while iterated; each resolved key decrements same-writer children in `counts`. Changes
  are the keys whose `count > 0` differs from `state.unresolved.has(key)`.
- `Charge { writer, record, manifest, unresolved }`, `Replacement { prior?, next }` (:77-87).
- `class Usage` (:90-155): `get(name)` = usage ?? state.waitingUsage ?? EMPTY. `change(charge,
  delta)` counts `'all:' + writer` always and `'missing:' + writer` when unresolved. `count` walks
  `Object.values(charge.record.resources)` (falsy ids skipped, repeats counted); the reference key is
  `id + ':' + name`; when the count crosses zero, `resources += delta` and `bundleBytes += delta *
  (document.resourceBytesOf?.(id) ?? 0)`; then `items += delta`, `manifestBytes += delta *
  manifest`, `bundleBytes += delta * manifest`. `admit(changes, limits)`: snapshot only the next
  charge's bucket (`missing:` if unresolved else `all:`), apply all, refuse when any field is above
  its limit and above its previous value (growth only), roll back on refusal.
- `accountForWaiting` body: client order only (`state.server` → `{ plan, excess: [] }`).
  `submitted = plan.result.waiting.filter(r => checked?.has(r))` (identity). `originals` maps the
  standing waiting row for the key (or the input) to the input. For every key in plan.waiting ∪
  unresolved: prior charge from state, next from plan, deferred into `candidates` when next's record
  is a submitted original, else applied. Unconfirmed: each held entry is charged with
  `manifestBytesOf(record) + manifestBytesOf(author)` (cached per author object, which only saves
  work), writer `author.author.identity.userId!`, always unresolved; entries whose record is an
  original become candidates. Excess: if the whole batch fails `admit`, admit one by one in
  submission order and return those refused. Result plan gets `capacity = { unresolved, usage:
  costs.usage, references: costs.references }`.
- `manifestBytesOf` = `codec::manifest_bytes_of(record.as_value())` (byte-exact). Do not use
  `transfer::limits::manifest_bytes_of` (limits.rs:103, `serde_json::to_string`, which writes `1.0`).

Proposed Rust:

```rust
pub(crate) const WAITING_LIMITS: WaitingUsage = WaitingUsage { items: 10_000, manifest_bytes: 16 * 1024 * 1024, resources: 2_000, bundle_bytes: 50 * 1024 * 1024 };
#[derive(Debug, Clone, Default)]
pub(crate) struct WaitingChanges { pub unresolved: IndexMap<String, bool>, pub usage: IndexMap<String, WaitingUsage>, pub references: IndexMap<String, i64> }
pub(crate) fn account_for_waiting(
    state: &SyncState, document: &dyn SyncDocumentView, plan: SyncPlan,
    checked: Option<&HashSet<usize>>,          // ptrs of the inputs
    limits: Option<&BundleLimits>,
) -> (SyncPlan, Vec<Rec>);                       // excess as the input Rcs
```

### 2.13 `checkpoint.ts` (new, 105 lines) → new `checkpoint.rs`

Server-order offline checkpoints. Constants (checkpoint.ts:6-8), verbatim:
`SYNC_CHECKPOINT_FORMAT = 'embedpdf/sync-checkpoint'`, `SYNC_CHECKPOINT_VERSION = 1`,
`MAX_SYNC_SUBMISSIONS = 1000`.

Types:
- `SyncCheckpointScope { base: SyncBase; userId: string }` (:10-13).
- `SyncCheckpointHeader extends Scope { format; version; generation: string }` (:15-19).
- `SyncCheckpointChanges { effective: Map<string, SyncRecord|null>; keptAside: Map<..>; pending:
  Map<string, StoredSyncSubmission|null>; resources: SyncChange['resources']; released:
  ResourceId[] }` (:22-28). Used only by storage (`SyncStorageBatch.changes`).
- `PositionedSyncSubmission extends SyncSubmission { position: number }` (:31-33).
- `StoredSyncSubmission { position; submissionId; change: Omit<SyncChange,'resources'> & {
  resources: ResourceId[] } }` (:36-40).
- `SyncCheckpoint extends Header { effective: SyncRecord[]; keptAside: SyncRecord[]; pending:
  StoredSyncSubmission[]; resources }` (:47-52).

Functions:
- `storedSyncSubmissionOf(entry: PositionedSyncSubmission): StoredSyncSubmission` (:54-61): resources
  become `Object.keys(change.resources)` in insertion order.
- `syncSubmissionBytesOf({ submissionId, change }: SyncSubmission): number` (:64-69):
  `manifestBytesOf({ submissionId, change: { ...change, resources: Object.keys(change.resources) } })`,
  i.e. the change's own fields in order then resources as an id list (use `change_envelope` +
  `"resources": [ids]`, wrapped as `{submissionId, change}`, through `json_text`).
- `syncCheckpointOf(scope, generation, state, submissions, bytesOf, order = state.records.keys())`
  (:72-105): throws `Error('sync: a checkpoint requires server ordering')` without server state;
  `effective` = rows in `order` with `rev.n > 0`; `keptAside` = server.keptAside values; `pending` =
  stored submissions; `resources = bytesOf([...effective, ...keptAside, ...pending records])`;
  result is a deep copy.

Rust: types `pub` (root exports `SyncCheckpoint`, `SyncCheckpointChanges`, `SyncCheckpointHeader`,
`SyncCheckpointScope`, `StoredSyncSubmission` per index.ts), functions `pub(crate)` (runtime).

```rust
pub const SYNC_CHECKPOINT_FORMAT: &str = "embedpdf/sync-checkpoint";
pub const SYNC_CHECKPOINT_VERSION: u32 = 1;
pub(crate) const MAX_SYNC_SUBMISSIONS: usize = 1000;
pub struct SyncCheckpointScope { pub base: SyncBase, pub user_id: String }
pub struct PositionedSyncSubmission { pub position: u64, pub submission: SyncSubmission }   // or flatten the fields
pub struct StoredSyncSubmission { pub position: u64, pub submission_id: String, pub change: Value /* envelope + resources: [ids] */ }
pub struct SyncCheckpoint { pub base: SyncBase, pub user_id: String, pub generation: String,
    pub effective: Vec<SyncRecord>, pub kept_aside: Vec<SyncRecord>, pub pending: Vec<StoredSyncSubmission>, pub resources: SyncResources }
pub(crate) fn stored_sync_submission_of(entry: &PositionedSyncSubmission) -> StoredSyncSubmission;
pub(crate) fn sync_submission_bytes_of(submission: &SyncSubmission) -> u64;
pub(crate) fn sync_checkpoint_of(scope: &SyncCheckpointScope, generation: &str, state: &SyncState,
    submissions: &[PositionedSyncSubmission], bytes_of: &dyn Fn(&[&SyncRecord]) -> SyncResources,
    order: Option<&[String]>) -> Result<SyncCheckpoint, EngineError>;
```

`position` is a JS safe integer; `u64` with an explicit `< MAX_SAFE_INTEGER` check on read is enough.

Whether the Rust engine needs checkpoints at all depends on porting server ordering at the engine
level. At 707d4d9c9c no `features::sync` path uses `SyncOrdering::Server` (record_store.rs:34 is
`Peer`), and the consumers are services `SyncCheckpointWriter.ts` and `SyncTracker.ts` (outside this
map). Port checkpoint.rs and read_checkpoint.rs together with that decision; their tests run without
the engine.

### 2.14 `readCheckpoint.ts` (new, 261 lines) → new `read_checkpoint.rs`

- `SyncCheckpointContext extends SyncCheckpointScope { hasPage(page): boolean; cameWithFile(key):
  boolean; resourceIdOf(bytes): ResourceId }` (:29-33).
- `CheckedSyncCheckpoint extends Header { effective: SyncRecord[]; server: SyncServerState; pending:
  PositionedSyncSubmission[]; resources }` (:35-40).
- `invalid(message)` (:42-46): `InvalidArg` `'sync checkpoint: ' + message`, details
  `{ reason: 'invalid-checkpoint' }`.
- `checkBase(expected, actual)` (:52-62): any of sha256/sizeBytes/layerSha256 differ → `Conflict`
  `'sync checkpoint: different file or layer'`, details `{ reason: 'other-version', expected, actual }`.
- `readSyncCheckpoint(input: unknown, context): CheckedSyncCheckpoint` (:69-85): runs
  `validateCheckpoint`; an `InvalidArg` without `details.reason` is rethrown with the same code and
  message and `details: { ...details, reason: 'invalid-checkpoint' }`; anything else passes through.
- `validateCheckpoint` (:87-240), in order, with verbatim messages (after `'sync checkpoint: '`):
  1. not a record or wrong format → `'unknown format'`;
  2. `assertSyncVersion('checkpoint', 1, input.version)`;
  3. `generation`/`userId` not nonempty text → `'missing generation or writer'`;
  4. `userId !== context.userId` → `Forbidden` `'sync checkpoint: different writer'` (no details);
  5. a field outside `format, version, base, userId, generation, effective, keptAside, pending,
     resources`, or effective/keptAside/pending not arrays, or resources not a record →
     `'invalid tables'`;
  6. `assertSyncInput({ base, records: [], resources: {} })` (base shape, message from codec), then
     `checkBase(context.base, base)`;
  7. `pending.length > MAX_SYNC_SUBMISSIONS` → `'too many pending submissions'`;
  8. each resource: id must match `^sha256-[0-9a-f]{64}$` and bytes be a `Uint8Array` →
     `'invalid resource'`; `assertWithinLimit('annotation', DEFAULT_BUNDLE_LIMITS, 'resourceBytes',
     len)`; hash must equal id → `'resource hash mismatch'`;
  9. `resolve(ids)`: unknown, non-string or repeated id → `'missing or repeated resource'`;
  10. `checkRow(row)`: `problemOf(row, context)` → `invalid(problem)` (the drop reason text, e.g.
      `invalid-key`); `!context.hasPage(page)` → `'unknown page'`; `assertSyncRecordResources(data,
      resources, 'change', key)`; for data rows, a `base:` link the file lacks → `'unknown file link'`;
      `syncDraftOf(row)`;
  11. `index(rows)` for effective and keptAside: `resources` not a record → `'missing row resources'`;
      `assertSyncInput({ base, records: [row], resources: resolve(values(row.resources)) })`;
      `checkRow`; repeated key → `'repeated row'`;
  12. pending entries: position must be a safe integer, strictly increasing, `< MAX_SAFE_INTEGER`
      → `'invalid submission order'`; submissionId nonempty and unique → `'missing or repeated
      submission id'`; `change.format === SYNC_CHANGE_FORMAT` and `resources` an array → `'missing
      change'`; `assertSyncInput(change with resolved resources)`; `checkBase(base, change.base)`;
      no records → `'empty submission'`; running total `syncSubmissionBytesOf` plus each distinct
      pending resource's length, checked with `assertWithinLimit('annotation', limits,
      'bundleBytes', bytes)`; per row `checkRow`, repeated key in one submission → `'repeated key in
      submission'`; the effective row must exist with `rev.n >= row.rev.n` and the previous pending
      write for the key must not be newer (`writes.at(-1)?.rev.n ?? 0) > row.rev.n`) → `'missing or
      older effective row'`; append `{ submissionId, rev }` to `unanswered[key]`;
  13. every keptAside key needs a pending write → `'confirmed row without a pending write'`;
  14. every resource named somewhere → `'unreferenced resource'`.
  Returns a deep copy with `server: { unanswered, keptAside }`.
- `planSyncCheckpoint(checked, document): SyncPlan` (:248-261): planner on
  `emptySyncState('server')`; for each effective row `planner.accept(key, row)` then
  `planner.release()`; `finish()`; then `pending.server = checked.server` (installed after planning
  "so a provisional edit cannot block itself").

Rust:

```rust
pub(crate) struct SyncCheckpointContext<'a> {
    pub scope: SyncCheckpointScope,
    pub has_page: &'a dyn Fn(PageRef) -> bool,
    pub came_with_file: &'a dyn Fn(&str) -> bool,
    // resourceIdOf: crate::features::transfer::bundle::resource_id_of, no callback needed
}
pub(crate) struct CheckedSyncCheckpoint { pub base: SyncBase, pub user_id: String, pub generation: String,
    pub effective: Vec<Rec>, pub server: SyncServerState, pub pending: Vec<PositionedSyncSubmission>, pub resources: SyncResources }
pub(crate) fn read_sync_checkpoint(input: &Value, resources: &SyncResources, context: &SyncCheckpointContext<'_>)
    -> Result<CheckedSyncCheckpoint, EngineError>;
pub(crate) fn plan_sync_checkpoint(checked: &CheckedSyncCheckpoint, document: &dyn SyncDocumentView)
    -> Result<SyncPlan, EngineError>;
```

`input` is untrusted storage data, so take it as `&Value` (everything but bytes) plus the bytes map,
as `assert_sync_input` does. `pub(crate)` because the output carries `SyncServerState`; upstream
exports these from `/validation`, and the only caller is the engine (services SyncTracker.ts:453,
:470).

### 2.15 `reconcile.ts` (new, 282 lines) → new `reconcile.rs`

The reference server decision. Public through `/validation` (validation.ts:19), for backends.

Types:
- `SyncReconcileInput extends SyncAuthorContext { submission: SyncSubmission; current: SyncSnapshot;
  pages: PageRef[]; originals: { key: SyncKey; owner: SyncOwner; links?: SyncKey[] }[] }` (:24-36).
- `SyncRefusal { key: SyncKey; reason: 'permission-denied' | 'protected-document' | 'name-prefix' |
  'missing-parent' | 'linked-refusal' }` (:39-47).
- `SyncReconcileResult { stored: SyncSnapshot; answer: SyncAnswer; refused: SyncRefusal[] }`
  (:49-56).

`reconcileSyncChange(input): Promise<SyncReconcileResult>` (:66-106):
1. `assertSyncAuthor(input)`;
2. submissionId must be a nonempty string and `change.format === SYNC_CHANGE_FORMAT` →
   `invalid('expected a submission with a change')`;
3. `assertSyncInput(submission.change)`;
4. base mismatch against `current.base` → `Conflict` `'sync: submission for another version of the
   file'`, details `{ reason: 'other-version', expected, actual }`;
5. `proposed = byKey(change.records)`, `previous = byKey(current.records)`;
   `decideGroups`; `resultOf`;
6. `assertSyncAnswer(result.answer, undefined, change.resources)`;
   `assertResourceIds('annotation', change.resources)`;
   `assertResourceIds('annotation', result.answer.resources)`.

`decideGroups` (:113-178): pages set by `encodePageKey`; originals by key; document view
`cameWithFile = originals.has`. Per proposed row: `problemOf` → `invalid(`${key}: ${problem}`)`;
unknown page → `invalid(`unknown page for ${key}`)`; `assertSyncRecordResources(data, resources,
'change', key)`; data rows → `syncDraftOf(row)`; a current row with a problem →
`invalid(`invalid current row for ${key}`)`; owner = current row's `syncOwnerOf(data)` or its
`owner`, else the original's owner; a known key without a valid owner →
`invalid(`missing owner for ${key}`)`; `checkSyncRecord(row, owner ? { owner: {...owner} } : null,
input)`: allowed → accepted, refused → its reason, unconfirmed → `'name-prefix'`. A link to a
parent that is neither proposed, current nor original → `'missing-parent'` (unless already refused).
Old links (current row's, else original's `links`) plus new links to proposed keys are connected both
ways. Then propagate: for each refused key (the `Map` grows while iterated), related keys not yet
refused get `'linked-refusal'`. Remove refused from accepted. `assertAcyclic`.

`resultOf` (:181-230): per change record in order. Accepted: `n = (before?.rev.n ?? 0) + 1`; not a
safe integer → `Conflict` `` `sync: revision exhausted for ${key}` ``; confirmed = row with `rev: { n,
session: row.rev.session }` goes to `stored` and `records`; its resource bytes go to `broadcast`.
Refused: push `{ key, reason }`; no current row → key into `none`; else the current row into
`records` and each of its resources not in the change and not yet added is copied from
`current.resources` (missing → `invalid(`missing confirmed resource ${id}`)`) into the answer's
`resources`. Answer `{ format, version, submissionId, base: change.base, records, none, resources }`;
stored `{ base: change.base, records: stored, resources: broadcast }`.

`byKey` (:232-241): invalid key → `invalid('invalid key')`; repeat →
`invalid(`repeated key ${key}`)`. `linksOf`, `connect` helpers. `assertAcyclic` (:254-278): iterative
DFS with `{key, leaving}` frames; following accepted rows' links, else `oldLinks`; revisit while
visiting → `invalid(`circular link at ${key}`)`. `invalid(message)` (:280-282): `InvalidArg`
`` `sync reconciliation: ${message}` ``.

Rust (public, for backends):

```rust
#[derive(Debug, Clone, Deserialize)] #[serde(rename_all = "camelCase")]
pub struct SyncOriginal { pub key: SyncKey, pub owner: SyncOwner, #[serde(default)] pub links: Option<Vec<SyncKey>> }
pub struct SyncReconcileInput { pub context: SyncAuthorContext, pub submission: SyncSubmission,
    pub current: SyncSnapshot, pub pages: Vec<PageRef>, pub originals: Vec<SyncOriginal> }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)] #[serde(rename_all = "kebab-case")]
pub enum SyncRefusalReason { PermissionDenied, ProtectedDocument, NamePrefix, MissingParent, LinkedRefusal }
pub struct SyncRefusal { pub key: SyncKey, pub reason: SyncRefusalReason }
pub struct SyncReconcileResult { pub stored: SyncSnapshot, pub answer: SyncAnswer, pub refused: Vec<SyncRefusal> }
pub fn reconcile_sync_change(input: &SyncReconcileInput) -> Result<SyncReconcileResult, EngineError>;
```

Synchronous in Rust (the TS `await` only hashes). Upstream deliberately keeps it off the package root
(entry-graph.test.ts:101-105); the Rust crate has no entries, so `pub mod reconcile` plus a root type
export is the closest match. Needs `sync_draft_of` with a document-free check (2.6). The
`checkSyncRecord` verdict `'unconfirmed'` is `SyncRightsVerdict::Unconfirmed` (rights.rs:60).

### 2.16 `storage.ts` (new, 73 lines) → no core port now

Interfaces only: `SyncStorageBatch` (:10-17), `SyncStorageSession { load(signal), commit(batch,
signal): 'stored' | 'stale' | 'aborted', release() }` (:20-32), `SyncStorage { acquire(scope, signal),
requireExisting?, storageTimeoutMs? (default 30 s), workerTimeoutMs? (default 120 s),
retryDecisionTimeoutMs? (default 5 min) }` (:35-46), `SyncRecovery { state, canRetry,
canDownloadCopy, downloadCopy(), onFailure(handler), retry() }` (:49-73). This is the host
contract of server-order offline recovery (`AbortSignal`, promises). Its Rust shape belongs with the
engine/host port of `DocumentSync.ts`, `LocalDocumentSync.ts` and `conformance/runSyncStorageConformance.ts`,
not in `crates/epdf-engine/src/sync`.

### 2.17 `validation.ts` (changed)

Adds exports `planSyncCheckpoint`, `readSyncCheckpoint`, types `CheckedSyncCheckpoint`,
`SyncCheckpointContext`, `syncDraftOf`, `reconcileSyncChange` (validation.ts:16-19). No Rust file:
it maps to the visibility choices in 2.6, 2.14, 2.15.

### 2.18 `wire/flatten.ts` (changed) → none (TS-only, section 5)

`RESERVED_SEGMENTS = new Set(['__proto__', 'constructor', 'prototype'])` (flatten.ts:36). `flatten`
throws `` `flatten: object key "${k}" is reserved` ``; `unflatten` throws
`` `unflatten: key "${key}" must not contain the segment "${reserved}"` `` and walks only own
properties (`hasOwn`).

---

## 3. Tests

All new or changed `it`/`test` names, verbatim, with the new line and the Rust home.

### 3.1 `test/sync/answer.test.ts` → `src/sync/tests/answer.rs`

describe `planSyncAnswer`:
- NEW `it('settles a correction that hides more children than one transfer can hold')` (:28)
- RENAMED `it('keeps client state free of server queues and rejects a server answer')` (:45), was
  `'keeps peer state free of server queues and rejects a server answer'` (Rust
  tests/answer.rs:53 `keeps_peer_state_free_...`); also `opId` → `submissionId` in the input.
- NEW `it('rejects repeated, extra and conflicting answers before consuming any key')` (:117)
- NEW `it('reads the file only if no outstanding edit or confirmed row can win')` (:168). Needs a
  `SyncDocumentView` wrapper whose `file_of` panics.
- CHANGED inputs only (`opId` → `submissionId`): `'refuses an answer that leaves a key of the change
  out, or holds a record that is not valid'` (:97), `'changes nothing when an answer arrives a
  second time'` (:192).
Unchanged tests move lines; refresh their `// ts:` comments. The `answer(..)` helper
(tests/answer.rs:35) becomes rows only.

### 3.2 `test/sync/codec.test.ts` → `src/sync/tests/codec.rs`

describe `assertSyncInput`:
- NEW `'bounds a trusted transfer while leaving individual record decisions to the planner'` (:70)
- NEW `'identifies an unsupported version before checking version-specific fields'` (:83)
describe `splitSyncSnapshot` (all new):
- `'keeps an empty snapshot and validates the whole input'` (:209). Its `{ ...empty, opId: 'wrong' }`
  line cannot be built with the typed `SyncSnapshot`; skip that line.
- `'packs exactly to the UTF-8 limit including commas and counts a shared file once per part'` (:218).
  Uses names `'π'`, `'雪'`, `'🌍'` so byte counts are UTF-8.
- `'restarts the resource set at each boundary and omits unused files'` (:249)
- `it.each(['items','resources','manifestBytes','resourceBytes','bundleBytes'])('fails before
  returning parts when a row alone exceeds %s')` (:265-275)
describe `stringifySyncSnapshot and parseSyncSnapshot` (all new):
- `'round-trips an empty snapshot and a saved layer with shared bytes and a deletion'` (:278)
- `'reports an unsupported version before reading records or resources'` (:307)
- `'requires a valid snapshot header only in JSON'` (:326). The `stringifySyncSnapshot(tagged)`
  line is TS-only (a typed snapshot has no `format`); `assertSyncInput(tagged)` and
  `assertSyncInput(unknownFormat)` → `'sync change: unknown format'` port, since
  `assert_sync_input` takes `&Value`.
- `'requires exactly the named bytes and keeps change and answer fields out'` (:350). The
  `stringifySyncSnapshot({...snapshot, ...edit} as never)` half only ports for the edits a typed
  snapshot can carry (resources, records, base, key).
- `'checks resource encoding and content against the hash'` (:374). The last assertion
  (`/sync snapshot: resource .* is not bytes/`) is TS-only.
- `it.each([...])('checks %s on both sides of the transfer')` (:385-396)
describe `stringifySyncAnswer and parseSyncAnswer`:
- REMOVED `'give back the answer, with or without resources'` (@5c27; Rust tests/codec.rs:242
  `stringify_and_parse_answer_give_back_the_answer_with_or_without_resources`).
- NEW `'verifies supplied bytes and leaves resolution of references to the pending submission'` (:406)
- NEW `'requires a valid base, id and distinct results in both direct calls and JSON'` (:431). Cases
  `{ base: undefined }`, `{ resources: undefined }` only port on the JSON side.
- RENAMED `'refuses invalid keys and counts none toward the items limit'` (:456), was `'refuse a
  "none" that is no key, and count it toward the items limit'` (Rust tests/codec.rs:264).
Unchanged: `'checks both in-memory formats and refuses a partial change envelope'` (:96) and the
`stringifySyncChange and parseSyncChange` describe (:112-206) keep names, but their expected error
messages change where the envelope changed (`'unknown format'`, unsupported-version,
`'missing operation id'`); re-check tests/codec.rs:139-181.

Codec round-trip fixtures (`tests/codec_round_trip.rs`): `answer.json` and `answer-bare.json` no
longer parse (no envelope); `snapshot.json` is the unversioned `{base, records}` JSON that
`snapshot_again` (codec_round_trip.rs:34-38) checks with `assert_sync_input`. Regenerate with
`docs/research/upstream-catchup-2026-12-14/scripts/cu-c5/codec-round-trip.sh write` after updating
`codec-fixtures.ts` to write a versioned answer and `stringifySyncSnapshot` output, drop
`answer-bare.json` (no bare answer exists any more), and switch `snapshot_again` to
`parse_sync_snapshot` + `stringify_sync_snapshot`. Dev container only (the script runs node).

### 3.3 `test/sync/plan.test.ts` → `src/sync/tests/plan.rs`

describe `planSyncApply`:
- REMOVED `'drops what would wait once the waiting records reach the limits, as waiting-full'` (@5c27;
  Rust tests/plan.rs:133).
- NEW `it.each(['client','server'])('keeps every trusted %s row across transfers at the waiting
  limit')` (:135-164)
- NEW `'places each checked early reply directly after its parent within a transfer'` (:166)
- NEW `'drops a checked input that exceeds the waiting limits as waiting-full'` (:186). Same body as
  the removed test plus an `author` on both calls.
- CHANGED fixture only: `'keeps aside what arrives for an annotation with an unanswered write: the
  latest of it'` (:307), `opId: 'op'` → `submissionId: 'op'` (Rust tests/plan.rs:291).

### 3.4 `test/sync/local.test.ts` → `src/sync/tests/local.rs`

describe `planLocalChange`:
- RENAMED and CHANGED `'keeps an accepted child at capacity unless the child was explicitly
  deleted'` (:76), was `'preserves an explicit child delete and refuses to lose an accepted child at
  capacity'` (Rust tests/local.rs:142). It no longer expects `PayloadTooLarge`; the second batch
  commits and `waiting.get(REPLY)` equals `edited`.
- The `batch` helper drops `opId: 'batch'` (Rust tests/local.rs:97); `submission_id: None`.

### 3.5 `test/sync/records.test.ts` → `src/sync/tests/records.rs`

No new test. `'numbers each record one past the highest n the device has seen for its key'` (:318):
`opId: 'op'` → `submissionId: 'op'` (Rust tests/records.rs:474).

### 3.6 `test/sync/gateServer.test.ts` → `src/sync/tests/gate_server.rs`

No new test. `'an edit that is refused and then changed again ends on the change, whichever answer
comes first'` (:60): the assertion after the first answer becomes
`keptAside.get(NOTE)?.data?.contents === (answerOrder === 'reversed' ? 'changed again' : undefined)`
(:72-74); Rust tests/gate_server.rs:110 asserts `contains_key(NOTE)`.

### 3.7 `test/helpers/syncDevices.ts` → `src/sync/tests/devices.rs`

`deviceTables()` gains `unresolved`, `waitingUsage`, `waitingReferences`; `emptySyncState(answered ?
'server' : 'client')`; `receive(records, author?, limits?)` gains `limits`; `answer(opId, answer:
SyncAnswerRows)` passes `submissionId: opId`; the local change passes `submissionId: opId`;
`checkDocument` drops the waiting-count invariant; `SimServer.take` and the `answer` message carry
`SyncAnswerRows`. Rust: tests/devices.rs:487-516 (receive, answer), :687 (count check), :762-792
(local change), :1439-1467 (SimServer, messages). waiting.test.ts also sets
`device.view.resourceBytesOf` (waiting.test.ts:51), so `SimDevice` needs a settable
`resource_bytes_of` (e.g. `Option<Box<dyn Fn(&str) -> Option<u64>>>`) behind its
`SyncDocumentView` impl at tests/devices.rs:1266.

### 3.8 `test/sync/checkpoint.test.ts` (new, 347 lines) → new `src/sync/tests/checkpoint.rs`

describe `server checkpoint`:
- `'keeps visible, confirmed and submitted values separate through late answers'` (:87)
- `'preserves the original request including resource order and shares one detached copy per hash'`
  (:116). The buffer identity and `subarray` isolation asserts (:141-145) are TS-only; keep the
  resource-order and bytes asserts.
- `'omits file revisions and accepts more confirmed rows than one legal transfer'` (:157)
- `'restores children saved before their parent even when temporary waits exceed a transfer'` (:176)
- `'releases each saved reply before moving to the next independent thread'` (:192)
- `'counts shared bytes once for pending writes and allows a larger confirmed history'` (:216)
- `'checks the version before any version-specific fields and requires the opening file, layer and
  writer'` (:240)
- `'names malformed checkpoint data from shared validators and preserves specific reasons'` (:263)
- `'rejects inconsistent indexes and malformed rows even when hidden behind a newer edit'` (:304)
Uses fixtures `creation` and `resource-reuse` (only `input.submission`) and node `createHash` for
`resourceIdOf` (Rust: `resource_id_of`).

### 3.9 `test/sync/reconcile.test.ts` (new, 300 lines) → new `src/sync/tests/reconcile.rs`

describe `the published server examples`:
- `it.each(['creation','concurrent-edits','tombstone','refused-file-edit','dependent-keys',
  'mixed-outcomes','resource-reuse'])('%s')` (:47-68)
- `'rejects every malformed answer'` (:70)
describe `reconcileSyncChange`:
- `'agrees with the independent server on interleaved writes, deletes, restores and refusals'` (:79).
  Uses `SimServer` from syncDevices.
- `'checks a restoration against the owner kept by the server, including after a delete'` (:106)
- `'uses the PDF flags when the scope grants what the file allows'` (:119)
- `'detaches the owner of a deletion from the original index'` (:132). Mostly TS aliasing; port the
  owner assert only.
- `'respects signature protection and name reservations'` (:145)
- `'decides a chain together in either order and keeps unrelated rows'` (:165)
- `'propagates a refusal from a child to its parent, including a removed link'` (:184)
- `'distinguishes a missing parent from a tombstone that may come back'` (:205)
- `'rejects a cycle even through a confirmed or original row'` (:216)
- `'returns only needed confirmed bytes and verifies both sources'` (:234)
- `'rejects another base or layer and refuses to reuse an exhausted revision'` (:255)
- `'rejects a malformed batch before returning any rows'` (:276)

### 3.10 `test/sync/waiting.test.ts` (new, 613 lines) → new `src/sync/tests/waiting.rs`

describe `admitting a checked wait`:
- `'refuses hidden replacements together and still shows the child of a refused move'` (:60)
- `it.each([false, true])('refuses all candidate revisions together without replaying the batch
  (reverse %s)')` (:86)
- `it.each(['flat','chain','two revisions per link','two keys','ten keys'])("settles a writer's
  repeated edits at capacity in two passes (%s)")` (:109)
- `it.each([false, true])('preserves invalid, denied and stale outcomes for a refused key (reverse
  %s)')` (:136)
- `'rechecks held ownership only when the owner survives the refusal'` (:168)
- `'settles seven dependent refusals and commits nothing when an eighth needs another pass'` (:188)
- `'does not substitute a smaller revision from the same transfer'` (:211)
- `'leaves room for an independent wait when the latest revision cannot fit'` (:227)
- `'lets two writers fill their own allowance and a third reply early, hide and return'` (:272)
- `'uses the editor across sessions, prefixes and forged labels, preserving the original owner'` (:294)
- `'charges only final waits in input order and releases space in the same call'` (:306)
- `'restores a refused parent revision before deciding whether its child needs to wait'` (:329)
- `'keeps updates to an existing child when the parent move is refused'` (:340)
- `'keeps hidden replies across deletion and trusted replay, including when a parent arrives last'` (:350)
- `'stops at another writer, follows same-writer cycles and clears the chain when it resolves'` (:371)
- `'lets a popup displace an existing one and follows either link of a waiting popup'` (:387)
- `'leaves trusted rows without a last editor unattributed even if they have an owner'` (:413)
- `'checks a held edit against the final owner in a batch'` (:422)
- `'holds a candidate once, checks it against its real owner and moves its charge once'` (:436)
- `'bounds retained author grants and releases a refused candidate without charging its owner'` (:452)
- `'allows equal costs and reductions while a trusted load is above the limit'` (:468)
- `'uses the stamped UTF-8 size and includes each distinct file once per writer'` (:484)
- `'releases the last hash and allows a different file while another writer keeps the first'` (:508)
- `'can replace all references to one file in a batch at the distinct file limit'` (:519)
- `'rebuilds the same counts from current records after moves, deletions and mixed deliveries'` (:526)

Several tests count passes with `vi.spyOn(SyncPlanner.prototype, 'receive' | 'finish')`
(waiting.test.ts:72, :96, :123). Rust needs a `#[cfg(test)]` counter (a `thread_local!` bumped in
`receive`/`finish`) to port those asserts. :188 compares the whole state before and after
(`structuredClone`): `SyncState` derives `Clone` but not `PartialEq` (state.rs:49); compare the
tables field by field or add a test-only comparison.

### 3.11 Other changed test files

- `test/wire/flatten.test.ts` (new): describe `'unflatten never reaches a prototype chain'` with
  `test.each([...])('refuses the key "%s"')`, `'a refused key leaves the keys read before it out of
  every other object'`, `'a segment named like an inherited member is a field of the result'`,
  `'a field found only on the prototype chain is not a branch to write into'`, `'still joins dotted
  keys and refuses conflicting paths'`; describe `'flatten refuses the keys unflatten refuses'` with
  `test.each(['__proto__','constructor','prototype'])('an own key "%s"')`, `'round-trips everything
  else'`. No Rust home (section 5).
- `test/entry-graph.test.ts:99-124`: `'keeps the record format and author checks available to
  backends'` adds `parseSyncSnapshot`/`stringifySyncSnapshot` on the root and
  `reconcileSyncChange`/`readSyncCheckpoint` on `/validation` only; the runtime list adds
  `syncCheckpointOf`. Rust: crates/epdf-engine/tests/sync_exports.rs (add `parse_sync_snapshot`,
  `stringify_sync_snapshot`, `reconcile::reconcile_sync_change` if made pub) and
  src/sync/tests/exports.rs (add `checkpoint::sync_checkpoint_of`) plus a `compile_fail` doctest
  in mod.rs if checkpoint stays crate-private.
- `test/engine/localEngine.test.ts` (+37) is engine level, outside this map.
- Engine-level Rust tests that break on the type changes: `features/sync/tests/record_store.rs:233-275`
  (counters). `:170` `a_checked_record_without_room_to_wait_is_reported_only_as_a_drop_of_the_submitted_input`
  should still hold (checked input, `manifest_bytes = 1`: pass 1 finds excess, pass 2 drops it as
  `waiting-full`); confirm when it runs.

### 3.12 Fixtures `packages/engine/core/fixtures/sync/*.json`

Added by 9cb8a16303 and re-versioned by 54ed9894af. Seven examples share one shape:

```
{ "input": {
    "submission": { "submissionId": str, "change": <SyncChange JSON: format, version, base, opId, records, resources (base64)> },
    "current":    <snapshot JSON: format "embedpdf/sync-snapshot", version 1, base, records, resources (base64)>,
    "pages":      [ PageRef ],
    "originals":  [ { key, owner, links? } ],
    "author": { identity: { userId, displayName }, scope: [..] },
    "permissionFlags": { print, modifyContents, copy, modifyAnnotations, fillForms, copyForAccessibility, assemble, printHighQuality },
    "protection": null | {..}
  },
  "expected": {
    "stored":  <snapshot JSON>,
    "answer":  <answer JSON: format, version, base, submissionId, records, none, resources>,
    "refused": [ { key, reason } ]
  } }
```

Contents: `creation` (1 record, accepted, n=1), `concurrent-edits` (1 record over 1 current row),
`tombstone` (1 record over a current deletion), `refused-file-edit` (1 record, 1 original,
`permission-denied`, key in `none`), `dependent-keys` (2 records, 1 original, both refused, one as
`linked-refusal`, both in `none`), `mixed-outcomes` (2 records, 1 current, one `permission-denied`),
`resource-reuse` (a `file-attachment` with `resources.file`; the answer carries no bytes because the
submission holds them, `stored.resources` has the one id).

`malformed-answers.json` is `{ "cases": [4 answers], "expected": { "code": "InvalidArg" } }`; the cases
are a key in both `records` and `none`, the same key twice in `records`, a record with `rev.n: 0`, and
a resource no record names.

No Rust runner exists for these. Proposed `src/sync/tests/reconcile.rs`:

```rust
fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/engine/core/fixtures/sync").join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))).unwrap()
}
fn example(name: &str) -> SyncReconcileInput {
    let input = &fixture(name)["input"];
    let change = parse_sync_change(&json_text(&input["submission"]["change"]), defaults()).unwrap();
    let current = parse_sync_snapshot(&json_text(&input["current"]), defaults()).unwrap();
    // pages, originals, author, permissionFlags, protection via serde (SyncAuthorContext is Deserialize)
}
// '%s' cases: reconcile, then compare
//   from_str(stringify_sync_snapshot(stored)) == expected.stored
//   from_str(stringify_sync_answer(answer))   == expected.answer
//   to_value(refused)                         == expected.refused
//   parse_sync_snapshot(stringify(stored)) == stored; parse_sync_answer(stringify(answer)) == answer
// 'rejects every malformed answer': each case → parse_sync_answer(&json_text(case)) is Err with code InvalidArg; assert 4 cases.
```

This follows the read-from-package precedent at error.rs:338 rather than copying the files, so a
later upstream sync updates them in place. Compare through `json_text` then `from_str`, not raw
`Value`s: a Rust `f64` `1.0` and the fixture's integer `1` are unequal `serde_json::Number`s, while
`json_text` writes `1`. `checkpoint.rs` tests reuse the same `fixture()` helper (they read only
`input.submission` of `creation` and `resource-reuse`).

---

## 4. Order of work

Dependencies (an arrow means "needs"):

```
types.rs (SyncSubmission, SyncAnswer envelope, SyncAnswerRows, SYNC_ANSWER_*)
state.rs (WaitingUsage, submission_id, three tables, Client rename, resource_bytes_of)
rights.rs (two capability constants; a serializer for SyncAuthorContext)
  ↓
record_checks.rs  ← key, owner, revision           (move from plan.rs)
answer_keys.rs    ← key, types
  ↓
codec.rs          ← answer_keys, revision, record_checks? (no), annotation subtype/resources
ordering.rs       ← state                            (submission ids, answer(row), Client)
  ↓
waiting.rs  ⇄  plan.rs                                (plan calls account_for_waiting; waiting reads SyncPlan)
  ↓
local.rs, answer.rs                                   ← plan, waiting, answer_keys, record_checks, ordering
  ↓
draft.rs                                              ← key, transfer::plan_annotation (and the document-free check decision)
checkpoint.rs                                         ← state, types, codec::json_text
  ↓
read_checkpoint.rs                                    ← checkpoint, codec (assert_sync_input, assert_sync_record_resources, assert_sync_version), draft, plan, record_checks
reconcile.rs                                          ← codec (assert_sync_answer, assert_sync_input, assert_sync_record_resources), draft, record_checks, rights, owner
```

Suggested commits, each green in the dev container:
1. Types and state renames (`op_id` → `submission_id`, `Peer` → `Client`, answer envelope), with
   tests/devices.rs, tests/answer.rs, tests/plan.rs:291, tests/records.rs:474, and the engine
   callers (tracker.rs, record_store.rs, client.rs) updated. Counters still present.
2. `record_checks.rs` and `answer_keys.rs` (pure moves plus the new checker), answer.rs uses
   `answer_rows_of`, ordering `answer(row)` and the cameWithFile-only file read; port the four
   answer.test.ts changes and the gate_server.rs:110 change.
3. codec: envelope/version, answers, snapshot JSON, split, `assert_sync_record_resources`,
   envelope mode; codec tests and regenerated round-trip fixtures.
4. waiting.rs plus the plan.rs rewrite (counters out, passes in, release per input, revert in
   `show`, iterative closure), local.rs; plan/local/waiting tests; engine record_store/tracker
   journal the new tables.
5. draft.rs (lift from write_plan.rs) and reconcile.rs with the fixture runner.
6. checkpoint.rs and read_checkpoint.rs, if the engine is getting server order in this catch-up.

---

## 5. TS-only parts (no Rust counterpart)

- `wire/flatten.ts` and `test/wire/flatten.test.ts`: the guard stops prototype pollution through
  `__proto__`/`constructor`/`prototype` path segments. The fork has no port of the wire
  flatten/unflatten (only the unrelated i18n `unflatten`, crates/plugins/i18n/src/ffi.rs:133), and
  Rust maps have no prototype chain. If the wire query-string codec is ported later, it should refuse
  the same segments with the same messages for parity, but nothing needs to change now.
- `storage.ts` and `conformance/runSyncStorageConformance.ts`: host storage adapter contract with
  promises and `AbortSignal`; belongs to an engine/host port of server-order recovery, not to core.
- `structuredClone` copies (commitSyncPlan unconfirmed lists, plan.ts:103-107; syncCheckpointOf
  :94; readSyncCheckpoint :229; reconcile :92, :211) and the `Uint8Array` view isolation in
  readCheckpoint.ts:125-130: Rust owns its values. The "shares one detached copy per hash"
  identity asserts in checkpoint.test.ts:141-145 and the "input unchanged" assert in
  reconcile.test.ts:66 follow from `&` borrows.
- `sizesOf`'s `bytes instanceof Uint8Array` check (`resource X is not bytes`) and the
  `bytes instanceof Uint8Array` half of readCheckpoint's `'invalid resource'`: `SyncResources` is
  typed bytes.
- In-memory "as never" inputs a typed Rust struct cannot hold (a snapshot with `format`/`opId`, an
  answer with `base: undefined` or `resources: undefined`): only the JSON side of those tests ports.
- `async`/`await` on `parseSync*`, `reconcileSyncChange`: Rust hashing is synchronous.
- The `contexts` cache in accountForWaiting (waiting.ts:200-205) is only a speed-up keyed by object
  identity; computing the author bytes per entry gives the same totals.
- `entry-graph.test.ts` entry-point separation (`/validation`, `/runtime`): approximated by Rust
  visibility and `compile_fail` doctests, as today.
- `index.ts`/`public.ts`/`runtime.ts` export lists: only the Rust re-exports noted above.

Open decisions for the porter (each needs a call before or during the port): the document-free draft
check for `sync_draft_of` (2.6), how `SyncAuthorContext` is serialized for byte counts (2.3, 2.12),
whether checkpoints land now or with engine server order (2.13), and the identity-preserving plan
outcomes for the pass loop (2.11).
