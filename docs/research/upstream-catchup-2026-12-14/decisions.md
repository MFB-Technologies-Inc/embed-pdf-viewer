# Decisions, upstream catch-up 2026-12-14

One line per decision, in job order after the index. Details are in each job's report.

## Needs the user

Divergences from upstream first. The text of each entry is below, under its number.

| Entry | What to rule on |
|---|---|
| CU-C5-D1 | divergence: a sync key past `u32` is no key, and the codec refuses the whole change that holds one |
| CU-C5-D2 | divergence: the codec refuses the whole change for a lone surrogate, a number past `f64` or nesting past 128 |
| CU-C5-D3 | divergence: `check_sync_record` answers `InvalidArg` for `data` that is no annotation |
| CU-C5-D4 | divergence: a reordered `SyncBase` is written again in the engine's own field order |
| CU-C6-D1 | divergence: a misshapen sync author field is `WireFormat`, and some upstream reads past |
| CU-C7-D7 | divergence: an abort later in the same turn still signs the document |
| CU-C8-D14 | divergence: the browser refuses a missing author before it checks sync and rights |
| CU-C6-D2 | the fork's rehearsal open drops `sync` and `annotationNamePrefix` (a TypeScript change, so skipped) |
| CU-C8-D11, CU-C9-D1 | `apply` with the author left out is the trusted restore, in all wrappers |
| CU-C8-D13 | no public native event shows the `origin` of an applied change |
| CU-C3-D2 | two plugin vectors differ between arm64 and amd64 |
| CU-C7-D1 | 12 lines of #1227 have no plugin-vector case |
| CU-C5-D8 | the sync module was drafted before its tests ran |
| CU-C0-D1 | the dev image was rebuilt although the pin check passed |

CU-C4-D5 is closed, by a controller ruling that changes what an undo leaves behind with sync off
too. Read it before approving.

## Decisions

CU-C0-D1, needs the user: the dev image was rebuilt (amd64, .NET SDK 11.0.100) although the pin check passed; see [`reports/CU-C0.md`](reports/CU-C0.md).

CU-C1-D1: `apply-patches.sh` merged without a conflict but held two `ios-*` and two `android-*` arms, and bash takes the first, upstream's shared-library one. Resolved to one arm per target: iOS applies only upstream's `ios/build.patch` (the same one-line change as the fork's `apple/build.patch`), Android applies nothing, and the fork's `patches/embedpdf-runtime/apple/` is deleted because upstream carries `apple/pdfium.patch` in its tree and the patch no longer applies. Proven by the ios-arm64 build at `84c80b866`.

CU-C1-D2: upstream's `tests/target-args.test.sh` replaces the fork's; the fork's assertions (static mobile and macOS targets, wasm32-eh equal to wasm32, patch routing and packaging, now also for iOS and Android) move to a fork-only `tests/fork-targets.test.sh` so the next sync doesn't conflict on the harness. Cost: two test files to run instead of one.

CU-C1-D3: the wasm32-eh, linux-x64 and android-arm64 builds ran in a throwaway `debian:trixie` linux/amd64 container cloned from the dev volume, not in `embed-pdf-catchup1214` itself, so Chromium's `install-build-deps.sh` never touched the shared dev image. linux-x64 stands in for linux-arm64 because the container is amd64.

CU-C1-D4: the `pdfium-sys` probe calls `EPDFDoc_ExportDictCanonicalToOwnedBuffer` on a fresh layer over its own first save, since the capture exports answer NULL on a document that is no layer.

CU-C1-D5: upstream's `write-manifest.sh` (`78fbfc5a0`) refuses any manifest without `EmbedPDFRuntime.xcframework.zip`, which the fork never builds, so the viewer's `release-runtime.yml` (five archives, no iOS) would have failed at "Write the manifest". Runtime `97f36fbb2` asks for the XCFramework only when a release lists an iOS archive, which keeps upstream's refusal for its own release, and makes `release-libpdfium.yml` run only in embedpdf/runtime (a guard on `upstream-gate`, which every job needs), since its iOS, Android and Apple jobs can't take static archives. The fork has never registered that workflow. Cost: two more `EmbedPDF(mobile-static)` hunks in upstream files, which a sync that changes them will conflict on.

CU-C2-D1: `runtime-src` in the container worktree is cloned from `/workspaces/runtime` (the clone's `submodule.…runtime-src.url` points there), since `97f36fbb2` exists only locally (D-3). The fork's runtime commit is recorded in `/workspaces/wasm32-eh-pin-97f36fbb2.json`, CU-C1's pin with `sha` set to `97f36fbb2` and the `84c80b866` archive kept, because the two commits differ only outside the build; see [`reports/CU-C2.md`](reports/CU-C2.md).

CU-C2-D2: no full baseline suite run. CU-C0 built `237155ff0f`, and only the packages that failed at the merge were rerun, alone at the merge and, for `@embedpdf/viewer`, at `237155ff0f`. Cost: a baseline difference in a package that passed at the merge would go unseen, which matters only if that package was failing before.

CU-C2-D3: the plugin vectors were regenerated once to read why `vectors:check` failed and then restored, as on 2026-12-07; the two stale files differ in the last digit of two values (three lines), which we attribute to the amd64 container, not upstream.

CU-C3-D1: under ruling R-3, `crates/pdfium/src/capture.rs` passes `NULL` as the canonical export's new `skip_metadata_strings`, which keeps the five-argument behaviour, so the workspace builds for measurement (`5e5197cc7`). CU-C4 replaces it with `"UpdatedBy"` at every caller, as upstream's `canonicalDict` passes; see [`reports/CU-C3.md`](reports/CU-C3.md).

CU-C3-D2, needs the user: the two plugin vectors `core/annotation-geometry-basics.json.zst` and `core/geometry-affine.json.zst` stay at their committed (arm64) values although this amd64 container rewrites them. The generator at `237155ff0f` writes the same bytes here as at the merge, so the platform changes them, not upstream. Cost: in this container `vectors:check` fails on them and `coverage:check` will not run, for every job through CU-C8; a job that needs coverage swaps the amd64 copies in and back. The alternatives are committing the amd64 values (then arm64 machines see them stale) or making the generator's output independent of the platform (a tooling change outside this run's scope).

CU-C3-D3: the plan's "`epdf-capi` (.NET)" is read as the `epdf-viewer-host` UniFFI surface, which Swift and Kotlin use and .NET reaches through `uniffi-bindgen-cs`, as 2026-12-07 read it (its CU-C3-D5); `epdf-capi` has no document-session calls to extend.

CU-C3-D4: to compare `lazy-features.test.ts` on the same payload source, the base worktree's wasm32 payload was rebuilt without the Rust core, as the merge's was, in place of the published `a71ee91ade9cd7ce`. Its `runtime-src`, FreeType and linux-x64 addon are still missing, so its `(native runtime)` engine tests and the fonts test say nothing about `237155ff0f`.

CU-C3-D5: `lazy-features.test.ts:196` is recorded as a timing failure seen only at the merge, not as a regression to fix: it passes alone at both commits and fails only under load at the merge. It is upstream's test, so it stays as it is (rule 6); CU-C7's `packages/**` row compares against it.

CU-C4-D1: `annotationWriteWatch.ts` (48 lines) is not ported; it collects the sync records of a tracked write, which is CU-C6's part of the shared write files. There is no `annotationWriteWatch` or write watch in `crates/epdf-engine/src` at `989de1ccc`. Cost: the annotation write path has no hook for sync until CU-C6 adds one, so CU-C6 touches `features/annotation/write/` again.

CU-C4-D2: only the `annotations.create` line of `tooling/engine-conformance/vectors/wire/requests.json` is rewritten, by `scripts/cu-c4/wire-create.mts`, which leaves out `WriteJobFields`' new `syncSendsNothing` as every other write kind's line still does. The full regeneration waits for CU-C6, because the union gained four `sync.*` kinds the Rust host does not answer and `EXPECTED_KINDS` still says 96. Cost: `wire:check` and `operations:check` keep failing until then, as at CU-C3.

CU-C4-D3: the halves of `annotation-import.test.ts:404` and `:424` that fail a PDFium call through a `Proxy` over the runtime's functions are not ported; only the halves where the create holds are (`crates/epdf-engine/tests/one_create.rs:145-185`). The Rust binding has no seam to fail one call from a test, as `annotation_transfer.rs` already says, and the rollback those halves pin is the change transaction's, which `document_apply.rs` covers. Cost: a rollback bug specific to a failed popup link or reply link would not be caught by these tests.

CU-C4-D4: `write_exact_attribution` and `UpdateRequest.attribution` are ported with no caller yet; the one `UpdateRequest` built in the engine passes `attribution: None` (`crates/epdf-engine/src/features/changes/annotations.rs:1094`). CU-C6's sync apply is the first caller. Cost: the code, `216347cf7`'s empty-author line included, has no test until CU-C6.

CU-C4-D5, closed by the controller after the final review: the fork's `AnnotationRemoveStep.parent`, with `ParentBefore`, `restore_parent` and `objects::retake_after`, is removed (`b55033cfe6`), so the undo of a popup's create does what upstream's does. It deletes the popup and takes `/Popup` off the note, and leaves the note's `/Open` as the create set it. The fork had added the restore in `7817453b2` (2026-10-21). With sync on it made devices differ for good: the undo wrote `/Open` back on the sender, but its change holds only the popup's delete, so the peers and every snapshot kept the other value. Both final reviews reproduced that. Upstream's TypeScript engine, run on the same three cases with one document, leaves the note as the create set it, in the document and in its snapshot. `undoing_a_popups_create_that_changed_its_notes_open_leaves_the_devices_the_same` in `crates/epdf-engine/tests/sync_undo.rs` covers them. The line caption and the object number claims of `7817453b2` stay. Cost: undoing a popup's create leaves the note open or closed as the popup set it, with sync off too, which the fork had changed on purpose. Bringing the restore back would need the undo to send the note's record, and would still differ from a TypeScript peer.

CU-C5-D1, divergence, needs the user: a sync key whose page, object number or base index is past `u32` is no key in Rust (`decode_sync_key` and `is_sync_key` say no), where upstream's `Number.isInteger` takes any whole number up to 2^53. This engine's `PageObjectNumber` and `AnnotationRef` hold a `u32`, and no PDF object number reaches 2^32. What happens depends on how the record arrives. The codec refuses the whole change with `InvalidArg` (`crates/epdf-engine/src/sync/codec.rs:410`), the good records beside it included; a record handed to `apply` without the codec is dropped alone, as `invalid-key`. Upstream takes the key and handles the record as one for a page this file lacks. Cost: one such record in a change sent as text loses the rest of that change here. No engine writes one, since no file holds such a page. See `crates/epdf-engine/src/sync/key.rs:9-11`.

CU-C5-D2, divergence, needs the user: the codec refuses the whole change, snapshot or answer with `InvalidArg` for three kinds of text that upstream's `JSON.parse` reads: a lone UTF-16 surrogate in a string escape, a number past `f64` (upstream reads `Infinity`), and nesting deeper than 128, `serde_json`'s limit. Upstream then refuses most such texts later on shape; a lone surrogate inside an annotation's `contents` it keeps. Cost: when an upstream relay passes on a change with such a string, a Rust device refuses all of it, not only the record that holds the string. Lifting it means a hand-written JSON reader, which we don't think is worth it for text no engine writes.

CU-C5-D3, divergence, needs the user: `check_sync_record` with `data` that is neither an annotation nor `null` returns `InvalidArg` (`crates/epdf-engine/src/sync/rights.rs:160-167`). Upstream reads `data.subtype` of whatever is there: it throws a `TypeError` when `data` is missing and otherwise judges the write with no subtype. The planner drops such a record as `unsupported-kind` before it checks rights, in both, so only a direct caller of the public function sees the difference.

CU-C5-D4, divergence: `SyncBase` and the keys in an answer's `none` are typed, so the codec writes their fields in their own order; upstream writes them in the order the text had. Every text an engine writes has that order, and `crates/epdf-engine/src/sync/tests/codec_round_trip.rs` pins the one difference (`change-base-reordered.json`). Records keep the text's field order, as upstream does. Cost: a text with a reordered base, read and written again, is not byte-identical.

CU-C5-D5: `key.test.ts:29` (encoding a key on page 0 throws a `RangeError`) is ported as a check that no Rust key can hold page 0: neither `PageObjectNumber::new(0)` nor `SyncKey::from_value` makes one. The rule holds; the error has no Rust counterpart to test.

CU-C5-D6: three test-side adaptations, none in the engine. `plan.test.ts:272` shuffles with `sort(() => random.next() - 0.5)`, whose order is V8's; the port shuffles with Fisher-Yates on the same numbers, so that one test's order differs from upstream's for a seed. The helper's two `undefined`-valued fields are removed, which is what `JSON.stringify` makes of them. `answer.test.ts:54`'s "own copy" is the planner owning its records; the port changes the caller's copy and checks the state did not move.

CU-C5-D7: the gate's `Random` is upstream's mulberry32 bit for bit and the helper draws in upstream's order, so a gate seed is the same run in both: `scripts/cu-c5/gate-trace.sh` hashes every device's snapshot for 7 seeds in each random scenario, from upstream's helper and from the port, and all 14 match (`results/CU-C5-gate-trace.tsv`). `SYNC_GATE_SEED` replays one seed, `SYNC_GATE_RUNS` adds new ones.

CU-C5-D8, needs the user: the sync module was drafted before its tests ran, so no test was seen failing for its own reason before the code existed; each test file failed first only as "module missing". In its place, `scripts/cu-c5/mutations.py` breaks 18 rules of the module one at a time and records which ported tests fail (`results/CU-C5-mutations.tsv`, `results/CU-C5-red-green.tsv`). 93 of the 134 tests inside the crate fail under at least one mutation. Cost: the other 41, most of them codec refusals, key forms and rights cases, have shown only that they pass.


CU-C6-D1, divergence, needs the user: a `sync.apply` author whose `identity.userId` or `scope` is misshapen is `InvalidArg`, as `assertSyncAuthor` (`packages/engine/core/src/sync/rights.ts:63-76`) says, and so is a `namePrefix` that is `null`, empty or holds a null character. Any other misshapen author field (a `displayName` that is a number, a `namePrefix` that is a number) is the `WireFormat` every typed field gets in Rust, where upstream reads past it, or for a `namePrefix` refuses it as `InvalidArg`. Until `dccde36fbf` a `null` prefix was read as none, which let the author create under any name. See `sync_author_field` in `crates/epdf-engine/src/host.rs`. Cost: a relay that forwards such an author gets a different error code from a Rust device; a correct author is treated the same.

CU-C6-D2, needs the user (TS change skipped): the fork's G3w rehearsal open (`packages/engine/services/src/worker-host/WorkerHost.ts:978-990`, `RustSessionRehearsal.openFatMemory` at `packages/engine/services/src/worker-host/RustSessionRehearsal.ts:75`) still drops `sync` and `annotationNamePrefix`. The carry from CU-C2 called it upstream's; it is the fork's (`a413cb91e`). The Rust side now takes both on `open.fatMem`, so routing them is two fields in `openFatMemory`'s request and its call. That is a `packages/**` change, so it is not made here. We recommend routing over refusing: a refusal would turn every rehearsal open with sync into an error. Cost of leaving it: a rehearsal-owned document opened with `sync: true` answers `sync.*` with `Conflict` `sync-disabled` and its writes send nothing.

CU-C6-D3: the engine side is `crates/epdf-engine/src/features/sync/` (ruling R-1): `tracker`, `record_store`, `session_view`, `journal` (journaledMap), `pages_written_by`, `read_page_keys`, `write_plan`, `watch`, and `client` for `LocalDocumentSync` and `LocalSyncTable`. The client is public, as a native app's `doc.sync`; the rest is `pub(crate)`.

CU-C6-D4: `write_exact_attribution` (CU-C4-D4) has its first caller: the sync apply's update path passes `attribution: Some` (`crates/epdf-engine/src/features/sync/write_plan.rs:362`), and `sync_author.rs` and `sync_undo.rs` check the stamped and restored attribution.

CU-C6-D5: the host checks the `sync.*` capabilities itself (`doc.annotate.modify` and `doc.annotate.import` for every `sync.apply`, `doc.annotate.read` and `doc.download` for `sync.snapshot`, `doc.annotate.read` for the lookups), where upstream's `ScopeGuard` checks them in the client. `onChange` asks the host (`Host::require_sync_listener`), as `LocalDocumentSync.onChange` asks its guard for `doc.annotate.read` and `doc.download`. A checked apply's author context is built from the session's own authority (`Host::sync_author_context`), as `ScopeGuard.syncAuthorContext` builds it.

CU-C6-D6: the `vi.mock` of `pagesWrittenBy` and `readPageKeys` and the digest spies are `features::sync::probe`, compiled only with the `call-count` feature the crate's own tests turn on. Upstream's `RawAnnotationReader.listOne` spies are PDFium's `call_count` of `EPDFPage_GetAnnotRaw`.

CU-C6-D7: a `doc.sync` handler that panics is caught (`std::panic::catch_unwind`); the write stands and the other handlers get the change, as upstream's `send` rethrows in a microtask and goes on. The panic hook prints it where upstream reports an uncaught exception.

CU-C6-D8: an answer's single `event` (`annotations.flatten` is the one host answer that has one in its result) is published by the client like an answer's `events`. Before, a flatten on a document with `doc.sync` published nothing to the document's listeners.

CU-C6-D9: RED was seen per test and recorded in `results/CU-C6-red-green.tsv`, but the reason is feature-level: every ported test fails at `1888c2492` plus the client and harness because the base host has no `sync.*` kinds (`unknown request kind: sync.keyOf`, or `sync.snapshot`). `a_lookup_needs_doc_annotate_read` passed at base, vacuously, since it only asks for an error. The RF5 test passes at base by design and was proved by mutation instead.

CU-C6-D10: the mixed-peer test (RF1) is `packages/core-wasm/test/sync-mixed-peer.test.ts`, the TypeScript local engine against the `epdf-node` addon on its wire. The wasm payload does not hold the Rust engine (`crates/epdf-web` calls a TypeScript engine), so the addon is the only Rust engine a vitest can reach. The test fills in what the Rust client would. It is skipped, saying so, when no addon is built.

CU-C6-D11: observation, no change: upstream's `applyEmbedMetadataExactly` (`writeEmbedMetadata.ts:150-171`) clears `/EMBD_Metadata`, `AppearanceFit` with it, when the attribution fields are empty, so a synced stamp update from a session without an identity loses the stamp's `fit`. Rust does the same.

CU-C6-D12: the bench's `scans` count is PDFium's `EPDFPage_GetAnnotRaw` calls, where upstream counts `RawAnnotationReader.listOne`. A create on a synced document reads its own annotation back raw twice, so the `paused` case's `afterRotation` step counts 40 in Rust where upstream's assertion asks for 0. The base engine with sync off counts the same 40 (`results/CU-C6-bench-rust-base-off.jsonl`), so the reads are the create's own, not sync's; `crates/epdf-engine/tests/sync_bench.rs` asserts at most 40.

CU-C6-D13: the sync-off path shows no regression. `scripts/cu-c6/bench.sh` runs the bench's `off` mode on the base engine (`1888c2492` plus the harness) and on this job's engine, release build, 5 rounds each, in the same container one after the other. Across the 37 steps, the median of this job over base is between 0.84 and 1.05 (`results/CU-C6-bench-off.tsv`); the largest rise is `files open`, 0.076 ms to 0.080 ms. The same container is noisy at that scale, so we read it as no change.

CU-C6-D14: `tests/wire_contract.rs` now counts 97 kinds that state an effect, and the engine conformance tooling 100 request kinds (`sync.apply`, `sync.keyOf`, `sync.refOf`, `sync.snapshot` in `tooling/engine-conformance/src/operations.ts`, with `OPERATIONS.md` and `vectors/wire/requests.json` regenerated). `multiplatform-plan.md` and `multiplatform-port-order.md` say the same counts.


CU-C7-D1, needs the user: CU-C3's work order item 6, plugin-vector generator cases for the 12 lines #1227 added that no vector reaches (`packages/plugin/signature/src/sync/signatures.ts:76-79, :82-83, :88-90`, `packages/plugin/signature/src/write/sign.ts:251`, `packages/plugin/signature/src/write/validation-info.ts:111-112`), was not done. `coverage:check` stops at the CU-C3-D2 float files in this container before it reads coverage, so new cases could not be checked here without the amd64 swap, and the vectors would be regenerated on amd64. The Rust paths have `packages/core-wasm` tests in their place: the refused second completion (`:82-83`) and the completion whose caller already cancelled (`:76-79`), both new and not upstream's, the instance-closed return (`:88-90`, `finish.integration.test.ts:2020` and `:2039`), and the timestamp cancel (`validation-info.ts:111-112`, `:2092`). Cost: the TypeScript side of those 12 lines stays unmeasured by `coverage:check` until someone adds the cases on an arm64 host or after CU-C3-D2 is settled; the rethrow of a failed seal that is not `instance-closed` has no test on either side.

CU-C7-D2: the 15 integration tests (`repair.integration.test.ts` 4, `finish.integration.test.ts` 11) are ported to `packages/core-wasm/test/form-repair.integration.test.ts` and `signature-version-read.test.ts`, the Rust plugins over the real TypeScript local engine, as 2026-12-07 ported its integration tests. Adaptations: a raw key goes through `plainPort`, the timestamp authority is a `{ kind: 'cms', sign }` port, the report is `console.error` (the Rust kernel reports there, not to `createKernel`'s `report`), and no host calendar is installed.

CU-C7-D3: the signature harness passed no signal to `completeSignature` or `addValidationInfo` and dropped a trust port's `timestampAnchors`, an adapter gap older than this job; `5dc68be7e` fixes both. The first RED of `finish.integration.test.ts:2092` and `:2178` was "authority isn't trusted", from that gap.

CU-C7-D4: `read/judging.test.ts:65` changed only to give its fake form a `whenSynced`. Its Rust port, `crates/plugins/signature/tests/validation.rs:373`, runs the real form plugin, which now has `when_synced`, so it has no RED; it passes.

CU-C7-D5: six ported tests pass at the base, because the base never waited for the read. Each is proved by a mutation that fails it (`results/CU-C7-red-green.tsv`, `scripts/cu-c7/mutate.py`). One mutation survives: dropping `while_open` around the two waits, because the guarded document handle already ends a held read at close. The port keeps `while_open`, as upstream does. The history change is proved by a Rust test (`crates/plugins/history/tests/behavior.rs`), since in `packages/core-wasm` the bridge unsubscribes a closed instance before the event reaches it.

CU-C7-D6: `packages/core-wasm/src/engine-bridge.ts` drops a Rust listener's closure while an event's fan-out still holds it, when an earlier listener closes the document ("closure invoked recursively or after being dropped"). `c51c9f909` marks each listener live until its `off()`, and the fan-out skips one that is not.

CU-C7-D7, divergence, needs the user: the proxy sent the abort of an already-aborted signal after `invoke` returned. The kernel has by then run the call up to its first engine call, so `completeSignature` sealed anyway. `4b3cb3f94` passes such a signal in the options as `{ $signal: { aborted, reason } }` for `completeSignature` and `addValidationInfo`, as `sign` already did. A signal aborted after the call, in the same turn, is not covered. `Promise::spawn` polls inline (`crates/epdf-kernel/src/rt.rs:132-135`, `crates/epdf-kernel/src/rt.rs:509-513`), so without a timestamp authority the seal goes to the engine inside `invoke`, before the caller can abort. The document is signed, where upstream sees the abort at its first `await` and refuses. An earlier version of this entry called that the bridge's timing for every member; for the seal it changes the outcome, and a signature can't be taken back. The fix is left as a follow-up: deferring the first poll changes the timing of every caller that shares it. Cost of leaving it: an app that cancels a completion in the turn that started it gets a signed document.

CU-C7-D8: `when_synced` is a host-lens member of the form capability, which other plugins call. It is not on the app surface, so no FFI or binding member was added.

CU-C7-D9: under ruling R-2, the two-tab `sync: true` browser check moves to CU-C8. The eval app runs the TypeScript worker engine, whose rehearsal open drops `sync` (CU-C6-D2); the viewer's config has no `sync` option; and no Rust engine runs in the browser (CU-C6-D10). The signature `lockedBy` check ran here (`scripts/cu-c7/ui-checks.mjs`).

CU-C8-D1, resolved in fix round 1: the browser's `apply`, `snapshot`, `keyOf` and `refOf` can be aborted as upstream's can. `WasmKernel::sync_call` answers a promise id, and `abort_promise` takes it. No divergence is left.

CU-C8-D2: on Kotlin and .NET a sync refusal crosses with its reason as the error code (`sync-disabled`, `other-version`, `needs-new-base`), where upstream throws `Conflict` with `details.reason`. The native error has a name, a code and a text, and no details, so the reason would otherwise be lost. The browser keeps upstream's shape. Cost: native code that matches `conflict` for every conflict misses these three.

CU-C8-D3: RED is by mutation, as in 2026-12-07's CU-C7-D4: `scripts/cu-c8/mutate.py` makes the engine drop the `sync` option, force it on, or drop the `author`, and each platform's three tests are run against it. Cost: it shows the tests catch the behaviour, not that they were written first.

CU-C8-D4: a `SyncRecord` crosses to Kotlin and .NET as its key, whether it deletes, and the whole record as JSON text, which `apply` reads back. It keeps the record's own field order, as CU-C5-D4 wants. Cost: an app that wants a field of the annotation parses the text.

CU-C8-D5: `apply` takes a change or a snapshot upstream. UniFFI has no union argument, so the host has two calls, shown as two overloads in Kotlin and as `ApplyAsync` and `ApplySnapshotAsync` in .NET. .NET's `ObserveChangesAsync` is awaited before the stream is read, unlike its other streams, so that a refusal throws where the app subscribes; Kotlin's flow throws when it is collected. Cost: two names for one upstream call.

CU-C8-D6: under ruling R-2 the two-tab check drives the Rust kernel directly (`createKernel` with `createLocalEngine` on the page), not the eval app. The eval app's worker engine opens through the rehearsal that drops `sync` (CU-C6-D2), and the browser has no Rust PDF engine (CU-C6-D10). Cost: the check proves the kernel, its plugins and the bridge over the TypeScript engine, and says nothing about the rehearsal path or about the Rust engine, which `crates/epdf-engine/tests/sync_undo.rs` covers.

CU-C8-D7: the android-x64 PDFium slice was built here at `84c80b866` with `scripts/cu-c8/slice-x64.sh` (sha256 `fe046f5d308e976b0b13fc55294df7f19f662f9490915e5605593e640892c216`), since CU-C1 built only android-arm64 and the AAR needs both. The tree's pin `97f36fbb2` differs from that commit only outside the build. Cost: the AAR and the emulator ran on slices nobody else has until CU-C9 publishes.

CU-C8-D8: linux-arm64 ran in a throwaway arm64 container, `cu-c8-arm64-1214`, from the older image `embedpdf-dev:20261127-d670a1cbfb10` (`a3b58f11b8e0`), with a worktree and target directory of its own. Its .NET SDK is the pinned 11.0.100, and rustup fetched the pinned 1.100.1 over its 1.100.0. linux-x64 ran in `embed-pdf-catchup1214` under emulation, and its validation record says so. Cost: the arm64 image is not the one `237155ff0f` describes. The container, worktree and target directory are removed.

CU-C8-D9: the form plugin's `when_synced` (CU-C7-D8) failed the C# coverage check too, not only Swift's, so `71a4dbd60` excludes it in `platforms/dotnet/csharp-api-coverage.json` as a host lens. The Swift manifest is left to CU-C9.

CU-C8-D10: no engine pin changes. The Android and .NET pins are behind the head, as in every earlier run at this point, and CU-C9 pins what it publishes. Cost: `check-dotnet-engine.sh` stays red until then.

CU-C8-D11, provisional, needs the user: on every platform an `apply` with the author left out stays the trusted restore, as upstream, and an explicit missing author is refused. Upstream tells the two apart at run time (`'author' in options`); Kotlin and .NET have no "absent or undefined", so the shape carries it. Kotlin has overloads with and without an `author: SyncAuthor`, and a nullable lookup doesn't compile. .NET's `SyncApplyOptions.Author` throws `ArgumentNullException` when it is set to `null`. The browser refuses with upstream's `InvalidArg`, "missing sync author". `SyncApplyOptions.author` in `crates/epdf-viewer-host/src/sync.rs` stays optional, so each wrapper has to guard it, Swift's included. Cost: the trusted path is the shortest call, so an app that never thought about authors gets it. A separate `restore` call would make that choice visible, at the price of a name upstream doesn't have.

CU-C8-D12: a native sync listener ends when the document has closed, on the kernel's `closed` event, not at the plugin lifetime the other per-document listeners use. That lifetime ends when the close starts, while a write can still be answered; upstream's `LocalSyncTable.close` runs with the handle's close. Cost: the stream outlives the plugin streams by the length of the close.

CU-C8-D13, needs the user: no public Kotlin or .NET event shows the `origin` an `apply` was given. `AnnotationChangedEvent` (`crates/plugins/annotation/src/ffi/mod.rs`) drops it, with the comment that no foreign caller acts on it, and sync writes only annotation events. So a native app can't tell a peer's change from its own in `observeEvents`, which a browser app can. Fix round 1 tests the origin into the engine's published event (`an_applied_origin_reaches_the_published_event` in `crates/epdf-viewer-host/src/sync.rs`) and, in each wrapper, that it crosses to the host. Lifting it means a new field on the annotation events of all three native platforms.

CU-C8-D14, divergence, needs the user: the browser's `apply` refuses a missing author (`author: undefined` or `null`) before it asks for anything else (`packages/core-wasm/src/sync.ts:98`), because the encoding would drop the member and make it the trusted restore. Upstream checks that the document is open, that it syncs and the session's rights first (`packages/engine/main/src/document/LocalDocumentSync.ts:242-258`). Cost: on a document without sync, or without the rights, the caller gets `InvalidArg` here and `Conflict` or the rights refusal upstream. Nothing is written in either. The other order would need the kernel's entry point to carry "there, but missing".

CU-C9-D1, provisional with CU-C8-D11, needs the user: Swift takes Kotlin's shape. `apply(_:origin:)` is the trusted restore and `apply(_:author:origin:)` takes a `SyncAuthor` that isn't optional, for a change and for a snapshot, so a `nil` literal or an optional lookup doesn't compile (`scripts/cu-c9/swift-null-author.sh`). `origin` isn't optional either, as a `nil` there would pick the trusted overload. `SyncApplyOptions` has no public alias in `EmbedPDF`. Cost: the trusted call is the shortest one, and an app that imports `EmbedPDFBindings` itself can still build the record.

CU-C9-D2: `DocumentSync.observeChanges()` is `async throws` and returns the stream, where the other Swift streams are properties that never fail. The engine can refuse the subscription (`sync-disabled`, `permission-denied`), and this way the refusal throws where the app subscribes, as in .NET (CU-C8-D5). Cost: one stream in the package that reads differently from the rest.

CU-C9-D3: `keyOf(_:)` and `refOf(_:)` keep upstream's names, not Swift's `key(of:)`. Cost: they sit beside `PDFViewer.index(of:)`, which follows the Swift guidelines.

CU-C9-D4: all four Apple slices were built at the pin, `97f36fbb2`, in one tree, instead of reusing CU-C1's ios-arm64 archive from `84c80b866`. The two ios-arm64 libraries export the same names and differ in bytes; we did not look into why. Cost: one 138 s build.

CU-C9-D5: the form plugin's `when_synced` is excluded in `platforms/apple/swift-api-coverage.json` with the C# entry's wording (CU-C8-D9), and in `platforms/android/kotlin-api-coverage.json`, whose check reads Swift's list. The reasoning holds: in Rust only the signature plugin calls it (`crates/plugins/signature/src/sync/signatures.rs:322`), and no FFI exports it.

CU-C9-D6: the three `PDFViewer.open` overloads gain `sync` and `annotationNamePrefix` as trailing parameters with defaults. Every call still compiles. Cost: code that names the method in full, `open(_:name:password:activate:)`, does not.
