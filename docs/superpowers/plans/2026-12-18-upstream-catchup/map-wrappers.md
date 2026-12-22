# Wrapper map: client-order sync today, and where server-order sync goes

Fork commit `707d4d9c9c` (plugins). Upstream target `57832c36e4` (merge base `5c27704b47`). Every
`path:line` below is at `707d4d9c9c` unless it says `@57832c36e4`. Read-only research; nothing was
built or run.

## 0. Corrections to the brief (read first)

These change where the work lands.

1. Kotlin, .NET and Swift all sit on one Rust crate, `crates/epdf-viewer-host` (UniFFI). Its
   `src/sync.rs` (643 lines when added in `2172ad44a0`) is the whole native sync surface; the three
   platforms wrap the same generated types. `crates/epdf-uniffi` is the raw engine binding and has
   no sync surface (only a codec test, `crates/epdf-uniffi/tests/sync_codec_doubles.rs:1-26`).
   `crates/epdf-capi` (the C ABI under `EmbedPDF.Runtime`) has no sync surface either: every "sync"
   hit there is `std::sync::mpsc::sync_channel` (`crates/epdf-capi/src/engine.rs:339-481`).
2. .NET does not use `epdf-capi` for the viewer. `platforms/dotnet/generate-bindings.sh:1-60`
   runs `uniffi-bindgen-cs` (crate `epdf-uniffi-bindgen-cs`) over the `epdf-viewer-host` cdylib into
   `platforms/dotnet/EmbedPDF.Viewer/Generated` (git-ignored). So a new UniFFI type in viewer-host
   reaches C# automatically as `uniffi.epdf_viewer_host.*`, and the hand-written C# layer maps it.
3. The browser does not run the Rust engine. CU-C8 report
   (`docs/research/upstream-catchup-2026-12-14/reports/CU-C8.md:41-43`): "The browser runs the Rust
   kernel (`epdf-web`) over the TypeScript engine, because no Rust engine is in the wasm payload
   (CU-C6-D10)." `doc.sync` in the browser is upstream's own `LocalDocumentSync`
   (`packages/engine/main`), reached through `packages/core-wasm/src/engine-bridge.ts`. So upstream's
   server order, `SyncStorage`, `StorageBinding` and `indexedDBSyncStorage` arrive in the browser with
   the merge; the browser work is only the pass-through in `epdf-web` and `core-wasm`, plus the
   viewer-level `sync` setting, because `@embedpdf/core` is redirected to the Rust kernel
   (`packages/core-wasm/src/redirect/core.ts:1-3`).
4. Native has no `identity` today. `ViewerConfig` (`crates/epdf-viewer-host/src/api.rs:26-136`)
   has `scope` but no identity, `NativeEngine` security answers identity `null`
   (`crates/epdf-viewer-host/src/native_engine.rs:1507-1511`), and native `ViewerSettings` are
   presentation only (`crates/epdf-viewer-host/src/api.rs:384-423`,
   `crates/epdf-viewer-host/src/documents.rs:254-310`). Upstream refuses `syncStorage` without
   `identity.userId` ("syncStorage requires server order and identity.userId",
   `packages/engine/main/src/LocalEngine.ts:171-195@57832c36e4`). Server order with storage on
   native therefore needs an identity option first. This is a prerequisite, not a wrapper detail.

## 1. The shared native layer today: `crates/epdf-viewer-host`

### 1.1 Types (`crates/epdf-viewer-host/src/sync.rs`)

| Type | Kind | Lines |
|---|---|---|
| `SyncBase { sha256, size_bytes: u64, layer_sha256: Option<String> }` | `uniffi::Record` | `sync.rs:30-42` |
| `SyncKey::Named { page: PageRef, name }`, `SyncKey::Base { annotation_ref }` | `uniffi::Enum` with fields | `sync.rs:44-53` |
| `SyncRecord { key: Option<SyncKey>, deleted: bool, json: String }` (record crosses as JSON text) | Record | `sync.rs:55-67` |
| `SyncChange { base, op_id, records, resources: HashMap<String, Vec<u8>> }` | Record | `sync.rs:69-80` |
| `SyncSnapshot { base, records, resources }` | Record | `sync.rs:82-92` |
| `SyncDropReason` (8 variants) | Enum | `sync.rs:94-113` |
| `SyncDrop`, `SyncApplyResult { applied, waiting, kept_aside, superseded, dropped }` | Records | `sync.rs:115-137` |
| `SyncIdentity`, `SyncAuthor { identity, scope, name_prefix }` | Records | `sync.rs:139-168` |
| `SyncApplyOrigin { session_id, at, server_sequence: Option<i64> }` | Record | `sync.rs:170-182` |
| `SyncApplyOptions { author: Option<SyncAuthor>, origin }` | Record | `sync.rs:184-197` |
| `SyncChangeListener { on_change(change), on_end() }` | `#[uniffi::export(with_foreign)]` trait | `sync.rs:199-208` |
| `stringify_sync_change(change) -> Result<String>`, `parse_sync_change(text)` | free `#[uniffi::export]` fns | `sync.rs:210-232` |

### 1.2 Calls (`#[uniffi::export] impl ViewerHost`, `sync.rs:549-699`)

```rust
pub async fn sync_apply(&self, document_id: String, change: SyncChange, options: SyncApplyOptions, cancel: Arc<CancelToken>) -> Result<SyncApplyResult, ViewerError>   // sync.rs:561
pub async fn sync_apply_snapshot(&self, document_id: String, snapshot: SyncSnapshot, options: SyncApplyOptions, cancel: Arc<CancelToken>) -> Result<SyncApplyResult, ViewerError> // sync.rs:574
pub async fn sync_snapshot(&self, document_id: String, cancel: Arc<CancelToken>) -> Result<SyncSnapshot, ViewerError>  // sync.rs:588
pub async fn sync_key_of(&self, document_id: String, annotation_ref: AnnotationRef) -> Result<Option<SyncKey>, ViewerError> // sync.rs:611
pub async fn sync_ref_of(&self, document_id: String, key: SyncKey) -> Result<Option<AnnotationRef>, ViewerError> // sync.rs:622
pub async fn subscribe_sync(&self, document_id: String, listener: Arc<dyn SyncChangeListener>) -> Result<Arc<Subscription>, ViewerError> // sync.rs:645
```

Every call funnels through `ViewerHost::sync_call` (`sync.rs:527-547`), which calls the kernel's
`DocumentHandle::call(member, None, args)` with members `"sync.apply" | "sync.snapshot" |
"sync.keyOf" | "sync.refOf"`. The native engine routes them at
`crates/epdf-viewer-host/src/native_engine.rs:1270-1271` to `NativeDocumentHandle::sync_call`
(`native_engine.rs:1019-1071`), which builds wire requests `sync.apply`/`sync.snapshot`/
`sync.keyOf`/`sync.refOf` for `epdf-engine` dispatch. `subscribe_sync` registers through the new
kernel trait method `DocumentHandle::on_sync_change` (`crates/epdf-kernel/src/engine.rs:256-267`;
forwarded by `crates/epdf-kernel/src/guarded.rs:196` and `crates/epdf-kernel/src/unlock_count.rs:60`;
native impl `native_engine.rs:1347-1380`), and ends the subscription with `on_end` once the
kernel's `documents().events().closed` fires for that id (`sync.rs:670-692`).

Kernel accessor used by both wrappers: `Kernel::document_handle(&str)`
(`crates/epdf-kernel/src/kernel.rs:2191`), added in `2172ad44a0`. Not-open document: `not-ready`;
unknown: `not-found` (`sync.rs:284-300`).

### 1.3 How the engine feeds changes

`NativeSync { handlers: Vec<(id, since, Listener)>, next_handler, asked }`
(`native_engine.rs:281-288`) lives in `NativeDocumentState.sync: RefCell<Option<NativeSync>>`
(`native_engine.rs:711-712`), set at open when `sync == true` (`native_engine.rs:473-534`). Each job
is numbered (`sync_ask`, `native_engine.rs:297-309`); a write with no handler gets
`syncSendsNothing`. After a write, `deliver` publishes events, then `sync_send` hands the
`SyncChange` JSON to every handler added before the write was asked (`native_engine.rs:256-353`).
Sync disabled is `Error::engine("Conflict", ...).with("details", {"reason":"sync-disabled"})`
(`native_engine.rs:355-359`).

### 1.4 Open options

`OpenDocumentOptions { name, password, activate, sync: bool, annotation_name_prefix: Option<String> }`
(`crates/epdf-viewer-host/src/api.rs:138-162`), converted to engine options by
`api::engine_options(password, sync, annotation_name_prefix)` (`api.rs:167-183`), used by
`ViewerHost::open_document` (`crates/epdf-viewer-host/src/lib.rs:269`), `open_url` and `open_layer_document` (`crates/epdf-viewer-host/src/documents.rs:20-60`).
`NativeEngine::open` reads `sync`/`annotationNamePrefix` (`native_engine.rs:465-511`) and sends them
on `open.fatMem`/`open.layerMemBase`.

### 1.5 Errors

`refusal()` (`sync.rs:234-270`) lifts a `Conflict` whose `details.reason` is in
`const REASONS: [&str; 3] = ["sync-disabled", "other-version", "needs-new-base"]` (`sync.rs:249-250`)
into `ViewerError::Kernel { code: Some(reason) }`. Everything else goes through
`impl From<epdf_kernel::Error> for ViewerError` (`crates/epdf-ffi/src/error.rs:28-36`) →
`plugin_code_of` (`crates/epdf-kernel/src/error.rs:312-326`), where an engine `Conflict` is not in
`engine_code`'s list (`error.rs:279-305`) and becomes `operation-failed`. Consequence for the port:
`wrong-sync-order` raised by a `doc.sync` call can be added to `REASONS`, but `pending-submissions`
and `mixed-base-change` are raised by page edits and signing, which go through plugin calls, not
`sync_call`, so today they would surface as `operation-failed` with the reason lost. Decide
whether to keep `details.reason` as the code for `Conflict` generally (a change to
`plugin_code_of` or to `From<Error> for ViewerError`) or accept the loss.

### 1.6 Rust tests

`crates/epdf-viewer-host/tests/sync.rs`: `opt_in_off_answers_sync_disabled` (`:95`),
`a_record_from_one_document_applied_to_a_second_copy_shows_the_annotation` (`:108`),
`an_author_without_rights_is_refused` (`:136`), `a_listener_ends_when_its_document_closes` (`:162`),
`a_snapshot_applied_to_a_second_copy_shows_the_annotation` (`:181`),
`the_name_prefix_starts_the_name_of_an_annotation_the_document_makes` (`:199`),
`a_change_of_another_file_and_a_document_whose_pages_changed_are_refused` (`:216`).
Unit tests in `crates/epdf-viewer-host/src/sync.rs`: `an_applied_origin_reaches_the_published_event`
(`:723`), `a_change_that_does_not_read_is_reported_and_the_next_one_still_arrives` (`:809`),
`a_mark_in_a_peers_record_is_read_as_any_other_object` (`:984`),
`an_apply_cancelled_while_it_runs_still_tells_what_it_wrote` (`:1035`),
`a_create_cancelled_while_it_runs_still_tells_what_it_wrote` (`:1072`),
`an_apply_cancelled_in_line_writes_and_tells_nothing` (`:1109`), and two more cancel cases
(`:1145`, `:1176`).

## 2. Per platform today

### 2.1 Web (`crates/epdf-web` + `packages/core-wasm`)

Path: app → `documentSync(kernel, documentId)` (`packages/core-wasm/src/sync.ts:135-187`) →
wasm exports `WasmKernel::sync_call` / `sync_on_change` (`crates/epdf-web/src/exports.rs:762-826`)
→ kernel `document_handle` (`exports.rs:865-883`) → `epdf-web`'s bridge `DocumentHandle`
(`crates/epdf-web/src/engine.rs:459-479`, extern `onSyncChange` at `engine.rs:88-93`) →
`createEngineBridge(engine).onSyncChange` (`packages/core-wasm/src/engine-bridge.ts:68-71, 925-935`)
→ upstream TS `doc.sync`. `call` members go through the bridge's generic dotted path
(`engine-bridge.ts:11-13`), so `sync.apply` etc. need no bridge code.

Public type (`packages/core-wasm/src/sync.ts:31-64`):

```ts
export type AbortableCall<T> = Promise<T> & { abort(reason?: unknown): void };
export interface KernelDocumentSync {
  onChange(handler: SyncChangeHandler): () => void;
  apply(change: SyncChange | SyncSnapshot, options?: SyncApplyOptions): AbortableCall<SyncApplyResult>;
  snapshot(): AbortableCall<SyncSnapshot>;
  keyOf(ref: AnnotationRef): AbortableCall<SyncKey | null>;
  refOf(key: SyncKey): AbortableCall<AnnotationRef | null>;
}
export function documentSync(kernel: Kernel, documentId: string): KernelDocumentSync;
```

Exported from `packages/core-wasm/src/index.ts:3`. Wire calls declared in
`packages/core-wasm/src/proxy.ts:118-124` (`sync_call`, `sync_on_change`).

Listener delivery: plain JS callback. The handler's throw or rejection is re-thrown in a microtask
(`sync.ts:73-81, 149-173`); an undecodable change goes to `console.error` in Rust
(`exports.rs:797-805`, `engine.rs:465-471`). Subscriptions drop on document close
(`exports.rs:807-823`).

Errors: canonical `{"$error"}` crosses the bridge with `code` and `details.reason` intact
(`engine-bridge.ts:926-934`); `toError` in `proxy.ts` rebuilds the `EngineError`. A missing author is
refused before the call (`sync.ts:102-121`).

Open options: `sync`/`annotationNamePrefix` ride in the kernel's engine options through
`documents.open`, `rehydrate.ts:openOptions` (`packages/core-wasm/src/rehydrate.ts:221`, used at
`:398`), and `bridge.open(inputJson, optionsJson)` (`engine-bridge.ts:806-808`). The Rust kernel
copies viewer `scope`/`identity` into engine options when the document has none
(`crates/epdf-kernel/src/kernel.rs:1889-1898`).

Tests: `packages/core-wasm/test/document-sync.test.ts` (16 tests: `:95` handler throws or rejects,
`:129` opt-in off answers sync-disabled, `:148` record applied to second copy, `:168` author without
rights, `:181` snapshot applied, `:195` annotationNamePrefix, `:205` other-version, `:216`
needs-new-base, `:230` origin reaches the event, `:243` missing author refused, `:322` non-enumerable
name prefix, `:342` author the wire cannot carry, `:366` inherited origin, `:379` loading/unknown
document, `:405` aborted apply writes nothing, `:430` close drops the subscription);
`packages/core-wasm/test/sync-mixed-peer.test.ts` (TS peer and Rust peer, needs `EPDF_NODE_ADDON`);
`packages/core-wasm/test/open-options.test.ts` (open option carriage, `:127-429`).

### 2.2 Kotlin (`platforms/android/embedpdf/embedpdf`)

File `src/main/kotlin/com/embedpdf/Sync.kt` (189 lines). Public types are typealiases of the
generated `uniffi.epdf_viewer_host.*` (`Sync.kt:7-37`: `SyncBase`, `SyncKey`, `SyncKeyNamed`,
`SyncKeyBase`, `SyncRecord`, `SyncChange`, `SyncSnapshot`, `SyncDropReason`, `SyncDrop`,
`SyncApplyResult`, `SyncIdentity`, `SyncAuthor`, `SyncApplyOrigin`). The generated
`SyncApplyOptions` stays internal (`Sync.kt:164-169`).

```kotlin
public class DocumentSync internal constructor(private val documentId: String, internal val viewer: PdfViewer) // Sync.kt:58
  public fun observeChanges(): Flow<SyncChange>                                                       // Sync.kt:77
  public suspend fun apply(change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult            // :105
  public suspend fun apply(change: SyncChange, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult // :115
  public suspend fun apply(snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult        // :122
  public suspend fun apply(snapshot: SyncSnapshot, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult // :130
  public suspend fun snapshot(): SyncSnapshot                                                          // :148
  public suspend fun keyOf(ref: AnnotationRef): SyncKey?                                               // :152
  public suspend fun refOf(key: SyncKey): AnnotationRef?                                               // :155
public fun PdfViewer.sync(document: DocumentInfo): DocumentSync                                        // :175
public fun stringifySyncChange(change: SyncChange): String                                             // :178
public fun parseSyncChange(text: String): SyncChange                                                   // :185
```

`present(author)` re-checks null from Java callers (`Sync.kt:158-162`).

Listener delivery: `Flow<SyncChange>` via `viewer.registry.stream { channel -> ... }`
(`Sync.kt:77-92`); `StreamRegistry.stream(subscribe: suspend (SendChannel<E>) -> Subscription)`
(`EventRelay.kt:34-73`; made `suspend` in `0405cca3dd`). An anonymous `SyncChangeListener` does
`channel.trySend` / `channel.close()` on `onEnd`. Unlimited buffer, completes with the document or
the viewer.

Errors: `PdfException.Code.SYNC_DISABLED` (`PdfException.kt:101`), `OTHER_VERSION` (`:107`),
`NEEDS_NEW_BASE` (`:116`); mapping is generic `PdfException.from` (`PdfException.kt:138`), reading
`ViewerException.Kernel.code`.

Open options: `sync: Boolean = false, annotationNamePrefix: String? = null` on all four `open`
overloads (`PdfViewer.kt:193-202` bytes, `:216-223` URL, `:231-238` Uri, `:254-267` base+layer),
each building `OpenDocumentOptions(name, password, activate, sync, annotationNamePrefix)`.
`PdfReaderModel` opens without them (`models/src/main/kotlin/com/embedpdf/models/PdfReaderModel.kt:368-369`).
Viewer config: `ViewerConfig` is the generated record (`Exports.kt:16`) built by
`ViewerConfigBuilder` (`ViewerConfigBuilder.kt:35-56`).

Tests: `src/test/kotlin/com/embedpdf/SyncTest.kt`: `optInOffAnswersSyncDisabled` (`:39`),
`aRecordFromOneDocumentAppliedToASecondCopyShowsTheAnnotation` (`:48`),
`anAuthorWithoutRightsIsRefused` (`:69`), `theStreamEndsWhenItsDocumentCloses` (`:84`),
`aSnapshotAppliedToASecondCopyShowsTheAnnotation` (`:101`),
`theNamePrefixStartsTheNameOfAnAnnotationTheDocumentMakes` (`:117`),
`aChangeOfAnotherFileIsRefusedAsOtherVersion` (`:127`),
`aPageEditRefusesEveryExchangeAsNeedsNewBase` (`:137`),
`anApplyWithAnOriginPublishesTheAnnotation` (`:150`),
`aMissingAuthorIsRefusedNeverATrustedRestore` (`:173`).
API dump: `platforms/android/embedpdf/embedpdf/api/embedpdf.api`. Docs mentioning sync:
`platforms/android/README.md`, `platforms/android/docs/concepts.md`,
`platforms/android/docs/document-structure.md`, sample `samples/.../DocumentStructure.kt`.

### 2.3 .NET (`platforms/dotnet/EmbedPDF.Viewer`)

File `Sync.cs` (389 lines). Unlike Kotlin and Swift, the public types are hand-written records
mapped to and from `GH = uniffi.epdf_viewer_host` in `internal static partial class Ffi`
(`Sync.cs:328-389`).

| Public type | Lines |
|---|---|
| `sealed record SyncBase(string Sha256, long SizeBytes, string? LayerSha256 = null)` | `Sync.cs:11` |
| `abstract record SyncKey` + nested `sealed record Named(PageRef, string)`, `Base(AnnotationRef)`, `private protected` ctor | `Sync.cs:14-26` |
| `SyncRecord(SyncKey? Key, bool Deleted, string Json)` | `Sync.cs:32` |
| `SyncChange(Base, OpId, IReadOnlyList<SyncRecord>, IReadOnlyDictionary<string, ReadOnlyMemory<byte>>)` | `Sync.cs:39` |
| `SyncSnapshot(...)` | `Sync.cs:45` |
| `enum SyncDropReason` | `Sync.cs:48-66` |
| `SyncDrop`, `SyncApplyResult` | `Sync.cs:71-84` |
| `SyncIdentity(string UserId) { DisplayName, GroupId, Groups }` | `Sync.cs:88-98` |
| `SyncAuthor(SyncIdentity, IReadOnlyList<string> Scope) { NamePrefix }` | `Sync.cs:106-115` |
| `SyncApplyOrigin { SessionId, At, ServerSequence: long? }` | `Sync.cs:118-128` |
| `SyncApplyOptions { [DisallowNull] Author (throws on null init), Origin }` | `Sync.cs:134-158` |

```csharp
public sealed class DocumentSync                                                              // Sync.cs:187
  public Task<IAsyncEnumerable<SyncChange>> ObserveChangesAsync(CancellationToken ct = default) // :218
  public async Task<SyncApplyResult> ApplyAsync(SyncChange change, SyncApplyOptions? options = null, CancellationToken ct = default)   // :235
  public async Task<SyncApplyResult> ApplySnapshotAsync(SyncSnapshot snapshot, SyncApplyOptions? options = null, CancellationToken ct = default) // :244
  public async Task<SyncSnapshot> SnapshotAsync(CancellationToken ct = default)               // :257
  public async Task<SyncKey?> KeyOfAsync(AnnotationRef annotation, CancellationToken ct = default) // :261
  public async Task<AnnotationRef?> RefOfAsync(SyncKey key, CancellationToken ct = default)    // :270
  public static string StringifyChange(SyncChange change)                                      // :279
  public static SyncChange ParseChange(string text)                                            // :293
public DocumentSync PdfViewer.GetSync(DocumentInfo document)                                   // Sync.cs:321
```

Listener delivery: awaited `IAsyncEnumerable` via `PdfViewer.StreamAsync(relay, subscribe, ct)`
(`Plugins/PluginEvents.cs:191-220`, added in `23b9d12c4c`) over `EventRelay<TFfi, TPublic>`
(`Plugins/PluginEvents.cs:17`); the relay is `sealed class Relay : EventRelay<GH.SyncChange,
SyncChange>, GH.SyncChangeListener` (`Sync.cs:306-311`).

Errors: `PdfErrorCode.SyncDisabled` (`PdfErrorCode.cs:54`), `OtherVersion` (`:60`), `NeedsNewBase`
(`:72`); `PdfException.From` (`PdfException.cs:84`).

Open options: `sealed record OpenDocumentOptions { Name, Password, Activate, bool Sync,
string? AnnotationNamePrefix; ToFfi() }` (`PdfViewer.Documents.cs:7-37`). Viewer config:
`PdfViewerOptions` (`PdfViewerOptions.cs:18-120`, `ToFfi` at `:102-120`), `PdfViewerOptionsBuilder`,
DI in `EmbedPDF.Extensions.DependencyInjection/EmbedPdfServiceCollectionExtensions.cs`.
`EmbedPDF.Models/PdfReaderModel.cs:108-119` passes options through for bytes, not for URL.

Tests: `platforms/dotnet/EmbedPDF.Viewer.Tests/SyncTests.cs`, the same ten names as Kotlin in
PascalCase (`:32, :41, :63, :78, :95, :112, :122, :132, :145, :164`). Public API listed in
`EmbedPDF.Viewer/PublicAPI.Unshipped.txt` (227 lines added by `23b9d12c4c`).

### 2.4 Swift (`platforms/apple/EmbedPDF/Sources/EmbedPDF`)

File `Sync.swift` (215 lines). Public types are typealiases of `EmbedPDFBindings.*`
(`Sync.swift:3-43`); generated `SyncApplyOptions` only through `@_spi(Testing) applyOptions`
(`Sync.swift:193-197`).

```swift
public struct DocumentSync: Sendable                                                     // Sync.swift:66
  public func observeChanges() async throws(PDFError) -> AsyncStream<SyncChange>          // :88
  public func apply(_ change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult // :115
  public func apply(_ change: SyncChange, author: SyncAuthor, origin: ...) async throws(PDFError) -> SyncApplyResult            // :127
  public func apply(_ snapshot: SyncSnapshot, origin: ...) ...                                                                  // :134
  public func apply(_ snapshot: SyncSnapshot, author: SyncAuthor, origin: ...) ...                                              // :141
  public func snapshot() async throws(PDFError) -> SyncSnapshot                           // :162
  public func keyOf(_ annotation: AnnotationRef) async throws(PDFError) -> SyncKey?       // :170
  public func refOf(_ key: SyncKey) async throws(PDFError) -> AnnotationRef?              // :176
  public static func stringifyChange(_ change: SyncChange) throws(PDFError) -> String     // :182
  public static func parseChange(_ text: String) throws(PDFError) -> SyncChange           // :189
extension EventRelay: SyncChangeListener where Event == SyncChange                        // :200-203
extension PDFViewer { public func sync(for document: DocumentInfo) -> DocumentSync }      // :205-215
```

Listener delivery: `AsyncStream` from `StreamRegistry.stream(awaiting:)`
(`EventRelay.swift:61-82`, added in `6ba4aa4cd4`); `EventRelay<Event>` (`EventRelay.swift:4`)
yields on `onChange` and finishes on `onEnd`. Calls go through `bridged` / `bridgedCancellable`
(`PDFError.swift:174, :187`).

Errors: `PDFError.Code.syncDisabled` (`PDFError.swift:79`), `.otherVersion` (`:82`), `.needsNewBase`
(`:88`); `PDFError.init(_ error: ViewerError)` (`PDFError.swift:113`).

Open options: `sync: Bool = false, annotationNamePrefix: String? = nil` on the three `open`
overloads (`PDFViewer.swift:117-121` data, `:130-133` URL, `:139-142` base+layer). Viewer config:
`ViewerConfig` typealias (`Exports.swift:10`), `ViewerConfigBuilder` (`ViewerConfigBuilder.swift:21-45`).
`EmbedPDFModels/PDFReaderModel.swift:293-295` opens without sync. DocC pages touched:
`EmbedPDF.docc/EmbedPDF.md`, `GettingStarted.md`, `OpeningAndSaving.md`, `Concepts.md`.

Tests: `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SyncTests.swift` (`@Suite struct SyncTests`,
`:8`): `optInOffAnswersSyncDisabled` (`:59`),
`aRecordFromOneDocumentAppliedToASecondCopyShowsTheAnnotation` (`:69`),
`anAuthorWithoutRightsIsRefused` (`:91`), `theStreamEndsWhenItsDocumentCloses` (`:111`),
`aSnapshotAppliedToASecondCopyShowsTheAnnotation` (`:128`),
`theNamePrefixStartsTheNameOfAnAnnotationTheDocumentMakes` (`:143`),
`aChangeOfAnotherFileIsRefusedAsOtherVersion` (`:156`),
`aPageEditRefusesEveryExchangeAsNeedsNewBase` (`:166`),
`anApplyWithAnOriginPublishesTheAnnotation` (`:179`),
`anApplyMadeInACancelledTaskWritesNothing` (`:203`). Uses `@_spi(Testing)`, never `@testable`
(`docs/conventions/agent-workflow.md:79-80`).

## 3. Host-implemented callbacks today (precedent for `SyncStorage`)

### 3.1 Native (UniFFI, all three platforms share them)

Two patterns exist. The completion pattern is the one to copy, because it carries cancellation.

Completion + cancellation (the `SyncStorage` precedent):
- `DocumentFetcher::fetch(url, completion: Arc<DocumentFetchCompletion>) -> Arc<dyn DocumentFetchCancellation>`
  and `DocumentFetchCancellation::cancel()` (`crates/epdf-viewer-host/src/fetch.rs:13-31`); the
  completion object `finish(status, bytes)` / `fail_with(HostFailure)` (`fetch.rs:33-52`). The Rust
  adapter `NativeFetch::fetch(url, signal)` builds a `Promise`, wraps the resolver in
  `ForeignSettle::new(resolver, post, "a DocumentFetcher completion")`, calls the foreign trait, and
  on `signal.on_abort` calls `cancellation.cancel()` and settles with the abort, holding the
  completion weakly (`fetch.rs:73-101`).
- `SignatureTransport::post(request, completion: Arc<SignatureTransportCompletion>)`
  (`crates/plugins/signature/src/ffi/transport.rs:80-154`), installed per viewer through a slot.
- Also: `DocumentVerbOperation::run(completion)` (actions), `CommandHandler::run(context, completion)`
  (commands), `LocaleLoader::load(code, completion)` (i18n), `SignatureSigner::sign(message, completion)`.

`ForeignSettle<T>` (`crates/epdf-ffi/src/foreign.rs:1-82`): created on the kernel thread, `settle`
callable from any thread, first answer wins, `make` runs on the kernel thread (so it may build
`!Send` values), and dropping an unanswered completion rejects with "`<what>` was dropped without an
answer" (`foreign.rs:74-82`). `HostFailure { name, code: Option<String>, detail }`
(`foreign.rs:46-72`) is how a host error crosses with its code.

Threading: the foreign method is called on the kernel thread, must return at once, and answers
from any thread (`fetch.rs:13-18`, `transport.rs:7-8`, `transport.rs:80-83`). Listener traits
(`SyncChangeListener`, `DocumentEventListener`, `ViewerDelegate`) are also called on the kernel
thread: "return quickly and move work elsewhere" (`sync.rs:199-200`, `api.rs:272-289`).

Async foreign trait (second pattern, no cancellation): `#[uniffi::export(with_foreign)]
#[async_trait::async_trait] pub trait AnnotationFilePicker { async fn pick(&self, request) ->
Option<AnnotationPickedFile>; }` (`crates/plugins/annotation/src/ffi/picker.rs:51-58`), driven by
`std::thread::spawn` + `futures::executor::block_on` and settled through `ForeignSettle`
(`picker.rs:60-95`). C# implements it as `Task<...> Pick(...)`
(`platforms/dotnet/EmbedPDF.Viewer/Plugins/Annotation.cs:344`). It burns a thread per call and has
no abort, so it fits `SyncStorage` badly (every storage call takes an `AbortSignal` upstream).

Platform adapters over the completion pattern:
- .NET wraps it in an idiomatic interface: `public interface IDocumentFetcher { Task<DocumentFetchResponse> FetchAsync(string url, CancellationToken ct); }`
  (`platforms/dotnet/EmbedPDF.Viewer/DocumentFetch.cs:27-31`) and `internal sealed class
  FetcherAdapter : GH.DocumentFetcher` (`DocumentFetch.cs:105-175`): `Task.Run` on the thread pool,
  `CancellationTokenSource` cancelled by the returned `Cancellation`, completion answered once and
  disposed, `Failure(error, cancelled)` maps `OperationCanceledException` to `operation-cancelled`
  only when the kernel cancelled. Same shape: `Plugins/Signature.Ports.cs:129, :178-181`,
  `Plugins/Commands.cs:281-321`, `Plugins/I18n.cs:191`, `Plugins/Actions.cs:298, :369`.
- Swift wraps async closures in a `Task` that answers the completion:
  `ClosureDocumentVerb.run(completion:)` (`Plugins/Actions.swift:303-321`) and
  `CommandHandler.run(context:completion:)` (`Plugins/Commands.swift:174-189`).
  `URLSessionDocumentFetcher` implements the raw trait directly (`DocumentFetch.swift:7-66`).
- Kotlin exposes the raw traits as typealiases (`Signature.kt:540-569`, `Exports.kt:151-164`) and
  ships implementations (`HttpDocumentFetcher.kt:32-53`, `HttpSignatureTransport.kt:59-160`,
  `ContentResolverDocumentFetcher.kt:39`). `GuardedFetcher` (`PdfViewer.kt:590-621`) catches a
  throwing host and reports it on `observeReportedErrors`. No Kotlin suspend adapter exists yet.

Records carrying a foreign object: `ViewerConfig.feedback: Option<Arc<FeedbackConfig>>`
(`api.rs:45-48`) carries a UniFFI Object, not a trait object, and `OpenDocumentOptions` derives
`Debug`, which `Arc<dyn Trait>` lacks. Plan the storage as a separate parameter or a wrapping
`uniffi::Object`, and build the C# bindings early (plan Global Constraint,
`docs/superpowers/plans/2026-12-14-upstream-catchup.md:30-31`).

### 3.2 Web

- Rust kernel calling a JS host: `HostFetch` (`crates/epdf-kernel/src/fetch.rs`) fed by
  `urlFetch(bridge, opts.fetch)` (`packages/core-wasm/src/kernel.ts:156-179, :238`); signature
  transport in `packages/core-wasm/src/signature-transport.ts`; JS callbacks crossing as `$fn`
  through `wire.callJs`/`wire.releaseJs` (`kernel.ts:231-239`, `exports.rs:828-835`).
- Values JSON can't carry cross as `{"$host": n}` (class instances) or `$fn` (functions)
  (`engine-bridge.ts:20-26, :317, :380`) and are rehydrated on `bridge.open`
  (`engine-bridge.ts:806-808`).
- For `SyncStorage` the Rust kernel never calls the storage: upstream's TS `LocalEngine` and
  `StorageBinding` (`packages/engine/main/src/worker/StorageBinding.ts@57832c36e4`) do, on the main
  thread, around the worker. The only requirement is that the object reaches `engine.open` intact
  with `this` bound. Recommendation: hold the whole `syncStorage` object as one `$host` in
  `core-wasm` before the options cross into Rust (do not let `wire.encode` split it into `$fn`
  members, which would lose `this` and the optional numeric fields), and test it next to
  `open-options.test.ts:272-281` ("what else the options and sources carry arrives").

## 4. Unions and optionals per platform (for the three `DocumentSync` shapes)

| Platform | Discriminated union precedent | Optional |
|---|---|---|
| Rust/UniFFI | `uniffi::Enum` with fields: `SyncKey` (`sync.rs:46-53`), `DocumentEvent` (`api.rs:256-270`) | `Option<T>` with `#[uniffi(default = None)]` |
| Kotlin | generated sealed class (`SyncKey.Named`/`.Base`, aliased at `Sync.kt:10-14`); hand-written `sealed interface` is fine for wrapper types | `T?` with `= null` defaults; `Objects.requireNonNull` for Java callers (`Sync.kt:158-162`) |
| Swift | generated `enum` with associated values (`SyncKey`, `Sync.swift:6-11`); `switch` exhaustiveness | `T?`, non-optional parameter to forbid `nil` (`Sync.swift:127`) |
| .NET | `abstract record` + nested `sealed record`s with `private protected` ctor (`Sync.cs:14-26`), mapped by `switch` (`Sync.cs:334-346`) | `T?`; `[DisallowNull]` init that throws on `null` (`Sync.cs:145-154`) |
| TS | upstream's own `DisabledDocumentSync \| ClientDocumentSync \| ServerDocumentSync` on `order` (`packages/engine/core/src/engine/DocumentSync.ts:68-159@57832c36e4`) | `?:` and `\| null` |

The order is fixed at open and shared by every handle of the document
(`DocumentSync.ts:145-158@57832c36e4`). Native wrappers learn it only from the host, so the
accessor that returns the union must be `suspend`/`async` (or the wrapper remembers what it
opened with, which breaks for the viewer-level default and for documents opened elsewhere, such as
by the reader models).

## 5. Proposed surface

### 5.1 Shared Rust layer: `crates/epdf-viewer-host` (do this first; all three native wrappers depend on it)

Files: `crates/epdf-viewer-host/src/sync.rs` (types, calls, codec), `src/api.rs` (open options,
`ViewerConfig`), `src/native_engine.rs` (order in `NativeSync`, new wire kinds, storage binding),
`src/documents.rs`, `src/lib.rs` (open paths), `tests/sync.rs`, plus
`crates/epdf-kernel/src/engine.rs` (new `DocumentHandle` hooks) with pass-throughs in
`crates/epdf-kernel/src/guarded.rs` and `crates/epdf-kernel/src/unlock_count.rs`, exactly as
`2172ad44a0` did for `on_sync_change`.

```rust
#[derive(uniffi::Enum)] pub enum SyncOrder { Client, Server }

// api.rs: OpenDocumentOptions.sync changes from bool to an order (breaking for every wrapper).
#[uniffi(default = None)] pub sync: Option<SyncOrder>,
#[uniffi(default = None)] pub annotation_name_prefix: Option<String>,
// identity, needed by syncStorage (see 0.4); or put it on ViewerConfig and copy it into engine
// options the way kernel.rs:1889-1898 copies scope/identity.
#[uniffi(default = None)] pub identity: Option<SyncIdentity /* or a new Identity record */>,

// sync.rs, new records
pub struct SyncSubmission { pub submission_id: String, pub change: SyncChange }
pub struct SyncAnswer { pub base: SyncBase, pub submission_id: String, pub records: Vec<SyncRecord>,
                        pub none: Vec<SyncKey>, pub resources: HashMap<String, Vec<u8>> } // format/version added on the way in
#[derive(uniffi::Enum)] pub enum SyncAnswerOutcome { Settled, Ignored }
#[derive(uniffi::Enum)] pub enum SyncRecoveryState { Opening, Active, Retrying, Failed, Reopen, Closed }
pub struct SyncRecoveryStatus { pub state: SyncRecoveryState, pub can_retry: bool, pub can_download_copy: bool }
#[derive(uniffi::Enum)] pub enum SyncFailureOutcome { Aborted, Unknown }

// sync.rs, new calls on ViewerHost
pub async fn sync_order(&self, document_id: String) -> Result<Option<SyncOrder>, ViewerError>;
pub async fn sync_pending(&self, document_id: String, cancel: Arc<CancelToken>) -> Result<Vec<SyncSubmission>, ViewerError>;
pub async fn sync_answer(&self, document_id: String, answer: SyncAnswer, cancel: Arc<CancelToken>) -> Result<SyncAnswerOutcome, ViewerError>;
pub async fn subscribe_sync_pending(&self, document_id: String, listener: Arc<dyn SyncPendingListener>) -> Result<Arc<Subscription>, ViewerError>;
pub async fn sync_recovery(&self, document_id: String) -> Result<Option<SyncRecoveryStatus>, ViewerError>; // None: in-memory server order
pub async fn sync_recovery_retry(&self, document_id: String, cancel: Arc<CancelToken>) -> Result<(), ViewerError>;
pub async fn sync_recovery_download_copy(&self, document_id: String, cancel: Arc<CancelToken>) -> Result<Vec<u8>, ViewerError>;
pub async fn subscribe_sync_failures(&self, document_id: String, listener: Arc<dyn SyncFailureListener>) -> Result<Arc<Subscription>, ViewerError>;

#[uniffi::export(with_foreign)] pub trait SyncPendingListener: Send + Sync { fn on_pending(&self); fn on_end(&self); }
#[uniffi::export(with_foreign)] pub trait SyncFailureListener: Send + Sync { fn on_failure(&self, outcome: SyncFailureOutcome); fn on_end(&self); }

// codec, as stringify_sync_change/parse_sync_change (sync.rs:210-232)
#[uniffi::export] pub fn stringify_sync_snapshot(snapshot: SyncSnapshot) -> Result<String, ViewerError>;
#[uniffi::export] pub fn parse_sync_snapshot(text: String) -> Result<SyncSnapshot, ViewerError>;
#[uniffi::export] pub fn split_sync_snapshot(snapshot: SyncSnapshot) -> Result<Vec<SyncSnapshot>, ViewerError>; // PayloadTooLarge -> invalid-input
#[uniffi::export] pub fn stringify_sync_answer(answer: SyncAnswer) -> Result<String, ViewerError>;
#[uniffi::export] pub fn parse_sync_answer(text: String) -> Result<SyncAnswer, ViewerError>;
```

`SyncStorage` as foreign traits, on the `DocumentFetcher` model (`fetch.rs:13-101`):

```rust
pub struct SyncCheckpointScope { pub base: SyncBase, pub user_id: String }
pub struct SyncStorageOptions { #[uniffi(default=false)] pub require_existing: bool,
    #[uniffi(default=None)] pub storage_timeout_ms: Option<u32>,      // 30 000 upstream
    #[uniffi(default=None)] pub worker_timeout_ms: Option<u32>,       // 120 000 upstream
    #[uniffi(default=None)] pub retry_decision_timeout_ms: Option<u32> } // 300 000 upstream
// Ordered maps cross as Vecs: upstream's ReadonlyMap order is load-bearing ("Apply each list in order",
// checkpoint.ts:21-28@57832c36e4), and a UniFFI HashMap loses it.
pub struct SyncCheckpointEntry { pub key: String /* encodeSyncKey form */, pub record: Option<SyncRecord> }
pub struct StoredSyncSubmission { pub position: u64, pub submission_id: String, pub change_json: String, pub resource_ids: Vec<String> }
pub struct SyncStoredSubmissionEntry { pub key: String, pub submission: Option<StoredSyncSubmission> }
pub struct SyncCheckpointChanges { pub effective: Vec<SyncCheckpointEntry>, pub kept_aside: Vec<SyncCheckpointEntry>,
    pub pending: Vec<SyncStoredSubmissionEntry>, pub resources: Vec<SyncResource>, pub released: Vec<String> }
pub struct SyncCheckpoint { pub base: SyncBase, pub user_id: String, pub generation: String,
    pub effective: Vec<SyncRecord>, pub kept_aside: Vec<SyncRecord>, pub pending: Vec<StoredSyncSubmission>, pub resources: Vec<SyncResource> }
pub struct SyncStorageBatch { pub owner: String, pub generation: String, pub expected: Option<String>,
    pub changes: Option<SyncCheckpointChanges> } // version added on the way out; None = claim
#[derive(uniffi::Enum)] pub enum SyncCommitOutcome { Stored, Stale, Aborted }

#[uniffi::export(with_foreign)] pub trait SyncStorage: Send + Sync {
    fn acquire(&self, scope: SyncCheckpointScope, completion: Arc<SyncStorageAcquireCompletion>) -> Arc<dyn SyncStorageCancellation>;
}
#[uniffi::export(with_foreign)] pub trait SyncStorageSession: Send + Sync {
    fn load(&self, completion: Arc<SyncStorageLoadCompletion>) -> Arc<dyn SyncStorageCancellation>;
    fn commit(&self, batch: SyncStorageBatch, completion: Arc<SyncStorageCommitCompletion>) -> Arc<dyn SyncStorageCancellation>;
    fn release(&self); // synchronous, as upstream
}
#[uniffi::export(with_foreign)] pub trait SyncStorageCancellation: Send + Sync { fn cancel(&self); }
// Completions (uniffi::Object over ForeignSettle): acquired(Option<Arc<dyn SyncStorageSession>>) / fail_with(HostFailure);
// loaded(Option<SyncCheckpoint>) / fail_with; committed(SyncCommitOutcome) / fail_with.

// Open: a separate argument, not a field of OpenDocumentOptions (Debug, trait object in record).
pub async fn open_document_with_sync_storage(&self, bytes: Vec<u8>, options: OpenDocumentOptions,
    storage: Arc<dyn SyncStorage>, storage_options: SyncStorageOptions) -> Result<DocumentInfo, ViewerError>;
// and the same for open_url / open_layer_document, or one generic `SyncStorageBinding` uniffi::Object
// built from (storage, options) and passed as Option<Arc<SyncStorageBinding>> in OpenDocumentOptions.
```

The storage calls happen in Rust where upstream's `StorageBinding`/`CheckpointWriter` run
(`packages/engine/main/src/worker/StorageBinding.ts`, `CheckpointWriter.ts@57832c36e4`), that is,
next to `NativeEngine` on the kernel thread, answered through `ForeignSettle` from any thread. Who
ports that logic is the engine/viewer-host job, not the wrappers'; the wrappers only implement the
trait.

Errors: extend `REASONS` at `crates/epdf-viewer-host/src/sync.rs:249-250` with the reasons
upstream now raises on `doc.sync` calls: `wrong-sync-order`, `pending-submissions`,
`recovery-required`, `storage-unavailable`, `storage-timeout`, `storage-busy`,
`storage-release-failed`, `no-storage-retry`, `no-recovery-copy`, `recovery-copy-timeout`,
`restore-timeout`, `missing-checkpoint`, `invalid-checkpoint`, `mixed-base-change`,
`sync-too-complex`, `pending-full` (collected by grepping `reason: '...'` and `unavailable('...')`
under `packages/engine/*/src` at `57832c36e4` minus those at `5c27704b47`; verify each against
where it is thrown). See 1.5 for the non-sync paths (page edit, sign) that lose the reason today.

Viewer-level setting (native): add to `ViewerConfig` (`api.rs:26-136`), fixed at host creation like
`scope`:

```rust
#[uniffi(default = None)] pub sync: Option<ViewerSyncConfig>,
#[uniffi(default = None)] pub annotation_name_prefix: Option<String>,
pub struct ViewerSyncConfig { pub order: SyncOrder, #[uniffi(default = None)] pub connector: Option<Arc<dyn SyncConnector>> }
#[uniffi::export(with_foreign)] pub trait SyncConnector: Send + Sync {
    /// Upstream SyncConnect: called before document plugins are created; the document stays
    /// loading until completion answers; failing it fails the open.
    fn connect(&self, document_id: String, completion: Arc<SyncConnectCompletion>, cancellation_signal: Arc<SyncConnectSignal>);
    /// Upstream SyncCleanup: once when the connection ends.
    fn end(&self, document_id: String, completion: Arc<SyncConnectCompletion>);
}
```

`OpenDocumentOptions.sync` then needs a third state to say "none even though the viewer has one"
(upstream's per-document `null` versus left out, `packages/core/main/src/types.ts@57832c36e4`
`OpenDocumentOptions` doc): use `Option<OpenSync>` with `enum OpenSync { Inherit, Off, Client, Server }`
or keep `Option<SyncOrder>` plus `#[uniffi(default = false)] sync_off: bool`. This depends on the
Rust kernel port of `packages/core/main/src/sync-connection.ts@57832c36e4` (connect before
document plugins, close waits up to `SYNC_CLOSE_WAIT_MS = 10_000` for outstanding sends,
`kernel.ts` diff), which touches `crates/epdf-kernel/src/kernel.rs:1889-1898` (copy `sync` and
`annotationNamePrefix` from viewer settings into engine options), `:2283-2288` (defaults gain
`"sync": null, "annotationNamePrefix": null`; `whole` gains `"sync"`).

### 5.2 Web

Files: `packages/core-wasm/src/sync.ts`, `src/engine-bridge.ts`, `src/proxy.ts` (wire
declarations at `:118-124`), `src/index.ts`, `src/kernel.ts` (`createKernel` settings and open
options), `src/rehydrate.ts` (`openOptions`, `:221`), `crates/epdf-web/src/exports.rs` (next to
`sync_call`/`sync_on_change`, `:762-883`), `crates/epdf-web/src/engine.rs` (bridge externs
`:33-105`, `DocumentHandle` impl near `:459-479`), tests in `packages/core-wasm/test/`.

```ts
// sync.ts
export interface KernelSyncView {
  snapshot(): AbortableCall<SyncSnapshot>;
  keyOf(ref: AnnotationRef): AbortableCall<SyncKey | null>;
  refOf(key: SyncKey): AbortableCall<AnnotationRef | null>;
}
export interface KernelDisabledDocumentSync extends KernelSyncView {
  readonly order: null;
  apply(change: SyncChange | SyncSnapshot, options?: SyncApplyOptions): AbortableCall<SyncApplyResult>;
}
export interface KernelClientDocumentSync extends KernelSyncView {
  readonly order: 'client';
  onChange(handler: SyncChangeHandler): () => void;
  apply(change: SyncChange | SyncSnapshot, options?: SyncApplyOptions): AbortableCall<SyncApplyResult>;
}
export interface KernelSyncRecovery {
  readonly state: SyncRecovery['state'];          // live read through the bridge, each access
  readonly canRetry: boolean;
  readonly canDownloadCopy: boolean;
  downloadCopy(): AbortableCall<Uint8Array>;
  onFailure(handler: (outcome: 'aborted' | 'unknown') => void | PromiseLike<void>): () => void;
  retry(): AbortableCall<void>;
}
export interface KernelServerDocumentSync extends KernelSyncView {
  readonly order: 'server';
  readonly recovery: KernelSyncRecovery | null;
  apply(change: SyncChange | SyncSnapshot, options?: { readonly origin?: SyncApplyOrigin; readonly author?: never }): AbortableCall<SyncApplyResult>;
  onPending(handler: SyncPendingHandler): () => void;
  pending(): AbortableCall<readonly SyncSubmission[]>;
  answer(answer: SyncAnswer): AbortableCall<'settled' | 'ignored'>;
}
export type KernelDocumentSync = KernelDisabledDocumentSync | KernelClientDocumentSync | KernelServerDocumentSync;
export function documentSync(kernel: Kernel, documentId: string): KernelDocumentSync; // reads order once
```

New wasm exports beside `exports.rs:769-826`: `sync_order(doc_id) -> Option<String>` (a
synchronous bridge read, like `security`/`capabilities`, `engine.rs:55-63`), `sync_on_pending(doc_id,
listener) -> u32`, `sync_recovery_read(doc_id, member) -> String` (state/canRetry/canDownloadCopy,
`null` when no recovery), `sync_recovery_on_failure(doc_id, listener) -> u32`. `pending`, `answer`,
`recovery.retry`, `recovery.downloadCopy` go through the existing `sync_call` as members
`sync.pending`, `sync.answer`, `sync.recovery.retry`, `sync.recovery.downloadCopy` (the bridge's
dotted path, `engine-bridge.ts:11-13`; check `this` binding for the `recovery` object and a `null`
recovery). New bridge methods: `onSyncPending`, `onSyncFailure`, `syncOrder`, `syncRecovery(member)`
in `engine-bridge.ts` beside `onSyncChange` (`:925-935`), each with an extern in
`crates/epdf-web/src/engine.rs` and a `DocumentHandle` hook in `crates/epdf-kernel/src/engine.rs`
(defaults returning `unsupported`, as `on_sync_change` does at `engine.rs:256-267`).

`syncStorage` on open: carried as one `$host` (3.2). Viewer-level `sync`: `createKernel({ settings })`
(`kernel.ts:181-244`) JSON-encodes settings into Rust (`kernel.ts:225-226`); a `ClientSyncConnection`
with a `connect` function cannot live in Rust settings. Keep the connection in `core-wasm` (a per
kernel map), send only `syncOrderOf(sync)` and `annotationNamePrefix` to Rust, and have the Rust
kernel ask JS to `connect` before document plugins (a new host hook on `WasmKernel`, the `HostFetch`
pattern), with `clientSync`, `serverSync`, `createSyncFollower` re-exported from `@embedpdf/core`
untouched (`redirect/core.ts:2` already re-exports everything else). The framework adapters
(`packages/framework/react/src/runtime.tsx`, svelte, vue, angular `@57832c36e4`) pass `sync` as a
viewer setting; they arrive with the merge and need no fork change if the shim honours the setting.

### 5.3 Kotlin

Files: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Sync.kt` (most of it),
`PdfViewer.kt` (open overloads `:193-267`), `PdfException.kt` (codes after `:116`),
`ViewerConfigBuilder.kt` (new builder methods), `EventRelay.kt` (reuse `StreamRegistry.stream`),
new `SyncStorage.kt` (adapter), `api/embedpdf.api` (`apiDump`), `src/test/.../SyncTest.kt` and a new
`ServerSyncTest.kt`, `ViewerConfigBuilderTest.kt`, `kotlin-api-coverage.json` if the kernel gains
public members, docs (`README.md`, `docs/concepts.md`, `docs/document-structure.md`).

```kotlin
public typealias SyncOrder = uniffi.epdf_viewer_host.SyncOrder
public typealias SyncSubmission = uniffi.epdf_viewer_host.SyncSubmission
public typealias SyncAnswer = uniffi.epdf_viewer_host.SyncAnswer
public typealias SyncRecoveryState = uniffi.epdf_viewer_host.SyncRecoveryState
public typealias SyncFailureOutcome = uniffi.epdf_viewer_host.SyncFailureOutcome
public typealias SyncCheckpoint = ...; SyncCheckpointScope; SyncStorageBatch; SyncCommitOutcome

public sealed interface DocumentSync {
    public val order: SyncOrder?
    public suspend fun snapshot(): SyncSnapshot
    public suspend fun keyOf(ref: AnnotationRef): SyncKey?
    public suspend fun refOf(key: SyncKey): AnnotationRef?
}
public class DisabledDocumentSync internal constructor(...) : DocumentSync { override val order: SyncOrder? = null }
public class ClientDocumentSync internal constructor(...) : DocumentSync {
    public fun observeChanges(): Flow<SyncChange>
    public suspend fun apply(change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult
    public suspend fun apply(change: SyncChange, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult
    public suspend fun apply(snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult
    public suspend fun apply(snapshot: SyncSnapshot, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult
}
public class ServerDocumentSync internal constructor(...) : DocumentSync {
    public val recovery: SyncRecovery?          // null for in-memory server order
    public suspend fun apply(change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult  // no author overloads
    public suspend fun apply(snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult
    public fun observePending(): Flow<Unit>     // each element: read pending()
    public suspend fun pending(): List<SyncSubmission>
    public suspend fun answer(answer: SyncAnswer): SyncAnswerOutcome
}
public class SyncRecovery internal constructor(...) {
    public suspend fun status(): SyncRecoveryStatus      // state, canRetry, canDownloadCopy in one read
    public suspend fun downloadCopy(): ByteArray
    public fun observeFailures(): Flow<SyncFailureOutcome>  // collecting = a listener is present
    public suspend fun retry()
}
public suspend fun PdfViewer.sync(document: DocumentInfo): DocumentSync      // was non-suspend (Sync.kt:175): breaking
public fun PdfViewer.clientSync(document: DocumentInfo): ClientDocumentSync  // no host call; calls throw WRONG_SYNC_ORDER
public fun PdfViewer.serverSync(document: DocumentInfo): ServerDocumentSync

// storage: idiomatic interface + internal adapter to the completion traits (Kotlin has no adapter today)
public interface SyncStorage {
    public val requireExisting: Boolean get() = false
    public val storageTimeoutMs: Long? get() = null
    public val workerTimeoutMs: Long? get() = null
    public val retryDecisionTimeoutMs: Long? get() = null
    public suspend fun acquire(scope: SyncCheckpointScope): SyncStorageSession?   // cancellation = coroutine cancel
}
public interface SyncStorageSession {
    public suspend fun load(): SyncCheckpoint?
    public suspend fun commit(batch: SyncStorageBatch): SyncCommitOutcome
    public fun release()
}
// open overloads: sync: SyncOrder? = null (was Boolean), syncStorage: SyncStorage? = null, identity: ...
public fun stringifySyncSnapshot(snapshot: SyncSnapshot): String
public fun parseSyncSnapshot(text: String): SyncSnapshot
public fun splitSyncSnapshot(snapshot: SyncSnapshot): List<SyncSnapshot>
public fun stringifySyncAnswer(answer: SyncAnswer): String
public fun parseSyncAnswer(text: String): SyncAnswer
// PdfException.Code: WRONG_SYNC_ORDER, PENDING_SUBMISSIONS, RECOVERY_REQUIRED, STORAGE_UNAVAILABLE, ... (one per new reason)
// ViewerConfigBuilder: fun sync(order: SyncOrder?, connector: SyncConnector? = null), fun annotationNamePrefix(prefix: String?)
```

The adapter needs a `CoroutineScope` owned by the viewer (cancelled in `tearDown`,
`PdfViewer.kt:155-158`); `acquire` launches, the returned cancellation cancels the `Job`, and a
throw becomes `completion.failWith(HostFailure(e))` as `GuardedFetcher` does (`PdfViewer.kt:594-608`).
The connector gets the same adapter (`suspend fun connect(document: SyncDocument): (suspend () -> Unit)?`).

### 5.4 .NET

Files: `platforms/dotnet/EmbedPDF.Viewer/Sync.cs` (records, `DocumentSync` classes, `Ffi` maps),
new `SyncStorage.cs` (interfaces + adapter on the `FetcherAdapter` model, `DocumentFetch.cs:105-175`),
`PdfViewer.Documents.cs` (`OpenDocumentOptions`, `:7-37`), `PdfErrorCode.cs` (after `:72`),
`PdfViewerOptions.cs` + `PdfViewerOptionsBuilder.cs`, `Plugins/PluginEvents.cs` (reuse `StreamAsync`,
`:191-220`), `PublicAPI.Unshipped.txt`, `EmbedPDF.Viewer.Tests/SyncTests.cs` + a new
`ServerSyncTests.cs`, `ViewerConfigBuilderTests.cs`, `csharp-api-coverage.json`, maybe
`EmbedPDF.Extensions.DependencyInjection` (options passthrough) and `EmbedPDF.Models/PdfReaderModel.cs:116-119`
(URL open passes no options).

```csharp
public enum SyncOrder { Client, Server }
public sealed record SyncSubmission(string SubmissionId, SyncChange Change);
public sealed record SyncAnswer(SyncBase Base, string SubmissionId, IReadOnlyList<SyncRecord> Records,
    IReadOnlyList<SyncKey> None, IReadOnlyDictionary<string, ReadOnlyMemory<byte>> Resources);
public enum SyncAnswerOutcome { Settled, Ignored }
public enum SyncRecoveryState { Opening, Active, Retrying, Failed, Reopen, Closed }
public sealed record SyncRecoveryStatus(SyncRecoveryState State, bool CanRetry, bool CanDownloadCopy);
public enum SyncFailureOutcome { Aborted, Unknown }

public abstract class DocumentSync   // was sealed class (Sync.cs:187): breaking
{
    private protected DocumentSync(PdfViewer viewer, string documentId) { }
    public abstract SyncOrder? Order { get; }
    public Task<SyncSnapshot> SnapshotAsync(CancellationToken ct = default);
    public Task<SyncKey?> KeyOfAsync(AnnotationRef annotation, CancellationToken ct = default);
    public Task<AnnotationRef?> RefOfAsync(SyncKey key, CancellationToken ct = default);
    public sealed class Disabled : DocumentSync { public Task<SyncApplyResult> ApplyAsync(...); }
    public sealed class Client : DocumentSync {
        public Task<IAsyncEnumerable<SyncChange>> ObserveChangesAsync(CancellationToken ct = default);
        public Task<SyncApplyResult> ApplyAsync(SyncChange change, SyncApplyOptions? options = null, CancellationToken ct = default);
        public Task<SyncApplyResult> ApplySnapshotAsync(SyncSnapshot snapshot, SyncApplyOptions? options = null, CancellationToken ct = default);
    }
    public sealed class Server : DocumentSync {
        public SyncRecovery? Recovery { get; }
        public Task<SyncApplyResult> ApplyAsync(SyncChange change, SyncApplyOrigin? origin = null, CancellationToken ct = default);   // no author
        public Task<SyncApplyResult> ApplySnapshotAsync(SyncSnapshot snapshot, SyncApplyOrigin? origin = null, CancellationToken ct = default);
        public Task<IAsyncEnumerable<SyncPendingSignal>> ObservePendingAsync(CancellationToken ct = default);
        public Task<IReadOnlyList<SyncSubmission>> PendingAsync(CancellationToken ct = default);
        public Task<SyncAnswerOutcome> AnswerAsync(SyncAnswer answer, CancellationToken ct = default);
    }
}
public sealed class SyncRecovery {
    public Task<SyncRecoveryStatus> GetStatusAsync(CancellationToken ct = default);
    public Task<byte[]> DownloadCopyAsync(CancellationToken ct = default);
    public Task<IAsyncEnumerable<SyncFailureOutcome>> ObserveFailuresAsync(CancellationToken ct = default);
    public Task RetryAsync(CancellationToken ct = default);
}
public Task<DocumentSync> PdfViewer.GetSyncAsync(DocumentInfo document, CancellationToken ct = default); // GetSync (Sync.cs:321) stays only if it can return the base type
public DocumentSync.Client PdfViewer.GetClientSync(DocumentInfo document);
public DocumentSync.Server PdfViewer.GetServerSync(DocumentInfo document);

public interface ISyncStorage {
    bool RequireExisting => false; TimeSpan? StorageTimeout => null; TimeSpan? WorkerTimeout => null; TimeSpan? RetryDecisionTimeout => null;
    Task<ISyncStorageSession?> AcquireAsync(SyncCheckpointScope scope, CancellationToken ct);
}
public interface ISyncStorageSession {
    Task<SyncCheckpoint?> LoadAsync(CancellationToken ct);
    Task<SyncCommitOutcome> CommitAsync(SyncStorageBatch batch, CancellationToken ct);
    void Release();
}
// OpenDocumentOptions: SyncOrder? Sync (was bool), ISyncStorage? SyncStorage, identity
// PdfViewerOptions: ViewerSyncOptions? Sync { SyncOrder Order; ISyncConnector? Connector }, string? AnnotationNamePrefix
// DocumentSync statics: StringifySnapshot, ParseSnapshot, SplitSnapshot, StringifyAnswer, ParseAnswer
// PdfErrorCode: WrongSyncOrder, PendingSubmissions, RecoveryRequired, StorageUnavailable, ...
```

### 5.5 Swift

Files: `platforms/apple/EmbedPDF/Sources/EmbedPDF/Sync.swift`, new `SyncStorage.swift`
(protocols + adapter on the `ClosureDocumentVerb` model, `Plugins/Actions.swift:303-321`),
`PDFViewer.swift` (`open` overloads `:117-142`), `PDFError.swift` (codes after `:88`),
`ViewerConfigBuilder.swift`, `EventRelay.swift` (reuse `stream(awaiting:)`, `:61-82`, and add
`EventRelay` conformances for the new listener traits as `Sync.swift:200-203` does), DocC
(`OpeningAndSaving.md`, `EmbedPDF.md`), `Tests/EmbedPDFTests/SyncTests.swift` + a new
`ServerSyncTests.swift`, `ViewerConfigBuilderTests.swift`, `swift-api-coverage.json`.

```swift
public typealias SyncOrder = EmbedPDFBindings.SyncOrder
public typealias SyncSubmission = EmbedPDFBindings.SyncSubmission
public typealias SyncAnswer = EmbedPDFBindings.SyncAnswer
public typealias SyncRecoveryStatus = EmbedPDFBindings.SyncRecoveryStatus
public typealias SyncFailureOutcome = EmbedPDFBindings.SyncFailureOutcome

public enum DocumentSync: Sendable {          // was a struct (Sync.swift:66): breaking
  case disabled(DisabledDocumentSync)
  case client(ClientDocumentSync)
  case server(ServerDocumentSync)
  public var order: SyncOrder? { get }
}
public struct ClientDocumentSync: Sendable {   // today's DocumentSync members, unchanged
  public func observeChanges() async throws(PDFError) -> AsyncStream<SyncChange>
  public func apply(_ change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult
  public func apply(_ change: SyncChange, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult
  // + snapshot overloads, snapshot(), keyOf(_:), refOf(_:)
}
public struct ServerDocumentSync: Sendable {
  public var recovery: SyncRecovery? { get }
  public func apply(_ change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult
  public func apply(_ snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult
  public func observePending() async throws(PDFError) -> AsyncStream<Void>
  public func pending() async throws(PDFError) -> [SyncSubmission]
  public func answer(_ answer: SyncAnswer) async throws(PDFError) -> SyncAnswerOutcome
  // + snapshot(), keyOf(_:), refOf(_:)
}
public struct DisabledDocumentSync: Sendable { /* apply, snapshot, keyOf, refOf: all throw .syncDisabled */ }
public struct SyncRecovery: Sendable {
  public func status() async throws(PDFError) -> SyncRecoveryStatus
  public func downloadCopy() async throws(PDFError) -> Data
  public func failures() async throws(PDFError) -> AsyncStream<SyncFailureOutcome>
  public func retry() async throws(PDFError)
}
extension PDFViewer {
  public func sync(for document: DocumentInfo) async throws(PDFError) -> DocumentSync  // was sync, non-throwing
  public func clientSync(for document: DocumentInfo) -> ClientDocumentSync
  public func serverSync(for document: DocumentInfo) -> ServerDocumentSync
}
public protocol SyncStorage: Sendable {
  var requireExisting: Bool { get }                 // default false via extension
  var storageTimeout: Duration? { get }; var workerTimeout: Duration? { get }; var retryDecisionTimeout: Duration? { get }
  func acquire(_ scope: SyncCheckpointScope) async throws -> (any SyncStorageSession)?   // Task cancellation = abort
}
public protocol SyncStorageSession: Sendable {
  func load() async throws -> SyncCheckpoint?
  func commit(_ batch: SyncStorageBatch) async throws -> SyncCommitOutcome
  func release()
}
// open(..., sync: SyncOrder? = nil, syncStorage: (any SyncStorage)? = nil, annotationNamePrefix:, identity:)
// DocumentSync statics: stringifySnapshot, parseSnapshot, splitSnapshot, stringifyAnswer, parseAnswer
// PDFError.Code: .wrongSyncOrder, .pendingSubmissions, .recoveryRequired, .storageUnavailable, ...
// ViewerConfigBuilder: func sync(_ order: SyncOrder?, connect: (@Sendable (SyncDocument) async throws -> SyncCleanup?)? = nil)
```

Breaking-change cost on all three native platforms: `sync: Bool` becomes an order, and the
`DocumentSync` type splits. The current names were released (`0.0.0-swift.18`, `0.0.0-android.12`,
`0.0.0-dotnet.9` are the 12-14 train's versions, plan `:79-80`), so keep a deprecated `sync: Bool`
overload mapping `true` to `.client` if compatibility matters; otherwise note the break in
`docs/releases/`.

## 6. Commands and the checks that will flag new surface

Where (`docs/conventions/agent-workflow.md:8-25`): Node, Rust, Kotlin (linux/amd64 image only;
the SDK/NDK are amd64-only, `agent-workflow.md:23-25`) and .NET in the dev container; Swift, Xcode,
simulators and Apple engine publishing on the Mac; `platforms/*/check-*.py` and `scripts/*.py` may
run on the host with `python3 -I`. Never Node on the host. Commits move by `git bundle`
(`agent-workflow.md:27-31`). Plan 12-14 adds: one container per run, a worktree per job under
`/workspaces/wt/<job>`, heavy builds through `heavy-build.sh`, Swift in a host worktree under
`.claude/worktrees/` (`2026-12-14-upstream-catchup.md:145-151`), and a C# bindings build for any new
FFI type before the train (`:30-31`).

Rust (container):
- `cargo test -p epdf-viewer-host` (sync tests in `tests/sync.rs` and `src/sync.rs`),
  `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt -p <crate>` (`agent-workflow.md:77-78`). CU-C8's runner: `scripts/cu-c8/after.sh`
  (`docs/research/upstream-catchup-2026-12-14/scripts/cu-c8/after.sh:1-27`).

Web (container):
- `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*'` (`agent-workflow.md:89-92`; the lib target always reports "no tests to run!").
- `pnpm --filter @embedpdf/core-wasm build:wasm` after Rust changes (`agent-workflow.md:93-94`),
  then in `packages/core-wasm`: `npx vitest run`, `npx vitest run -c vitest.gc.config.ts`,
  `pnpm run typecheck`; `EPDF_NODE_ADDON=$T/release/libepdf_node.so` after `cargo build -p epdf-node --release`
  so `sync-mixed-peer.test.ts` runs (`scripts/cu-c8/wasm.sh:20-33`).
- `packages/**`: `pnpm exec turbo run test --force --continue --concurrency=6 --filter='./packages/**'` (`scripts/cu-c8/ts.sh:10`).
- Two-tab browser check: `scripts/cu-c8/two-tab/two-tab.sh` (headless Chromium in the container).

Kotlin (amd64 container):
- Once per checkout `PROFILE=dev bash platforms/android/build-aar.sh`, then `build-aar.sh test` for
  the full gate (`agent-workflow.md:95-96`).
- `./gradlew --no-daemon :embedpdf:testDebugUnitTest --tests 'com.embedpdf.SyncTest'` from
  `platforms/android/embedpdf` (`scripts/cu-c8/kotlin-tests.sh:15`); full JVM row
  `:bindings:testDebugUnitTest :embedpdf:testDebugUnitTest :models:testDebugUnitTest :compose:testDebugUnitTest :javascript:testDebugUnitTest :smoke:test`
  (`scripts/cu-c8/kotlin.sh:50`); `gradle apiDump` then `gradle apiCheck` (`kotlin.sh:51-52`);
  `bash platforms/android/test-command-context.sh` (`kotlin.sh:47`); `bash platforms/android/build-aar.sh`
  (AAR + 16 KB checks, `kotlin.sh:54`). Emulator smoke on the Mac (`scripts/cu-c8/emulator.sh`).

.NET (container; osx RIDs on the Mac):
- `cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib`, then
  `bash platforms/dotnet/generate-bindings.sh`, then
  `dotnet test platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj -f net10.0 --filter FullyQualifiedName~SyncTests`
  and `-f net11.0` (`scripts/cu-c8/dotnet-tests.sh:16-20`).
- Full row: `EmbedPDF.Tests` (with `cargo build -p epdf-capi`), parity self-test
  `dotnet run --project EmbedPDF.Parity -- self-test`, `python3 -m unittest discover -s platforms/dotnet/packaging`,
  `EmbedPDF.Models.Tests`, `python3 scripts/check-api-coverage.py --platform csharp`,
  `check-dotnet-engine.sh`, `pack.sh`, `validate.sh` per RID (`scripts/cu-c8/dotnet.sh:39-64`).
  win-x64 has no machine (CU-C8 report `:109`).

Swift (Mac):
- Once per checkout `bash platforms/apple/build-xcframework.sh` (`agent-workflow.md:97-98`); for
  a Rust change, rebuild the slices and package locally (`EMBEDPDF_PREBUILT_ENGINE=local`,
  `EMBEDPDF_NM`, plan `:245-247`; `scripts/cu-c9/framework.sh`).
- `cd platforms/apple/EmbedPDF && EMBEDPDF_PREBUILT_ENGINE=local swift test --filter SyncTests`
  (`scripts/cu-c9/sync-tests.sh:9`); full runs on the iOS simulator and macOS arm64/x86_64 through
  `xcodebuild test -scheme EmbedPDF-Package` (`scripts/cu-c9/swift-tests.sh:29-45`);
  `python3 -I platforms/apple/check-swift-api-coverage.py`; DocC `platforms/apple/docs.sh` strict.

Checks that flag new surface:
- `scripts/check-api-coverage.py` (`--platform swift|kotlin|csharp`; the Swift entry point is
  `platforms/apple/check-swift-api-coverage.py:1-24`). Its inventory is `pub fn`s in `Capability`
  impls under `crates/plugins/*` (non-ffi) and in `Documents`/`Kernel` impls of `crates/epdf-kernel`
  (`scripts/check-api-coverage.py:24-50`). It does not scan `crates/epdf-viewer-host`, so new
  viewer-host sync exports are not flagged there; a kernel-side port of the viewer-level sync that
  adds `pub fn`s to `Kernel` or `Documents` is, in all three manifests
  (`platforms/apple/swift-api-coverage.json`, `platforms/android/kotlin-api-coverage.json`, which
  mirrors Swift's list, `platforms/dotnet/csharp-api-coverage.json`), as `document_handle` was in
  `0405cca3dd`. Unit tests: `platforms/apple/tests/test_swift_api_coverage.py`,
  `platforms/android/tests/test_kotlin_api_coverage.py`, `scripts/test_check_api_coverage.py`.
- Kotlin `apiCheck` against `platforms/android/embedpdf/embedpdf/api/embedpdf.api` (run `apiDump`
  and commit the diff, as `8f5a0ecdc4` did).
- .NET public API analyzer against `platforms/dotnet/EmbedPDF.Viewer/PublicAPI.Unshipped.txt` (the
  build fails on unlisted public members); C# coverage reads assemblies through
  `platforms/dotnet/tools/EmbedPDF.ApiDump`.
- Builder drift tests fail when `ViewerConfig` gains a field without a builder method:
  `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/ViewerConfigBuilderTest.kt`,
  `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/ViewerConfigBuilderTests.swift`,
  `platforms/dotnet/EmbedPDF.Viewer.Tests/ViewerConfigBuilderTests.cs`.
- Engine hash checks (`check-android-engine.sh`, `check-dotnet-engine.sh`, `check-apple-engine.sh`)
  move with any viewer-host change; re-pin at release time (plan `:261-263`).
- `.NET EmbedPDF.Parity` is a numeric/JSON parity tool (`EmbedPDF.Parity/Program.cs:1-30`), not an
  API check; it will not flag sync surface.

## 7. Open decisions to settle before porting

1. Native identity (0.4). Without it `syncStorage` cannot be offered natively.
2. Where `SyncStorage` and `SyncRecovery` logic lives natively: a Rust port of `StorageBinding`,
   `CheckpointWriter`, `storageTimeouts` next to `NativeEngine` is implied; the wrappers only adapt
   the foreign traits.
3. `pending-submissions`/`mixed-base-change` from page edits and signing lose their reason through
   `plugin_code_of` (1.5).
4. Breaking `sync: Bool` and the `DocumentSync` type on three released native APIs (5.5 last
   paragraph).
5. Ship a reference storage per native platform (upstream ships `indexedDBSyncStorage` for the
   browser only) or none; and whether to port `runSyncStorageConformance.ts`
   (`packages/engine/core/src/conformance/runSyncStorageConformance.ts@57832c36e4`) as a test kit
   per platform.
6. Web: carry `syncStorage` as a single `$host` and keep the viewer-level `connect` in JS (5.2).
7. CU-C6-D2 still stands: the fork's rehearsal open (`WorkerHost.ts:979-992`,
   `RustSessionRehearsal.ts:75`) drops `sync`; with an order string instead of `true` it must also
   drop or pass `syncStorage` (`docs/research/upstream-catchup-2026-12-14/decisions.md:22, :98`).
