# Decisions, CU-FX (fix wave 2)

The review's twenty findings, all fixed on `research/catchup-2026-12-07-swift` after `f84c8afc7`.
Where a finding as written was wrong or out of reach, the nearest correct thing is recorded here.
None of these is a Rust-only divergence.

## CU-FX-D1. Host paths in the records come from environment variables

Decision: `scripts/cu-c7/pull.sh` and `sync.sh` read the host edit worktree from
`EMBEDPDF_EDIT_WORKTREE`, `scripts/cu-c7/rows.sh` and `scripts/cu-fx/rows.sh` read the host
scratch directory from `EMBEDPDF_SCRATCH`, and `scripts/cu-fx/framework.sh` reads
`PERF_WORK_DIR`. Each stops with `${VAR:?...}`'s message when the variable is unset; none has a
default. `AGENT-BRIEF.md` names `EMBEDPDF_VIEWER_REPO`, `EMBEDPDF_RUNTIME_REPO` and
`EMBEDPDF_SCRATCH`.
Reason: F1. The records are on a public fork.
Cost: an agent copying a script has to set the variable first; the message says which.
Reverse: none needed.

## CU-FX-D2. The browser UUID source passes the host's own error through

Decision: `web_crypto_bytes` (`crates/epdf-web/src/runtime.rs`) reads `globalThis.crypto` with
`Reflect.get` and calls `getRandomValues` on it through a `wasm-bindgen` method binding with
`catch`. What the call throws becomes the kernel error through `js_to_error`, name and message
kept.
Reason: F6. CU-C6-D12 rebuilt V8's `TypeError` text for a missing `crypto` and passed
`getrandom`'s text ("Web Crypto API is unavailable") for a `getRandomValues` that throws. Now
the engine's own `TypeError` and the host's own error reach the caller, as in TypeScript.
Cost: none known. `getrandom` stays a dependency of `epdf-web`, because its `wasm_js` backend
serves the other crates' draws on `wasm32`.
Reverse: revert the `epdf-web` commit.

## CU-FX-D3. CU-C6-D4's engine is a replay; the PDFium test is new

Decision: CU-C6-D4 and its ledger line now say the engine in `validation_engine.rs` is the
`FakeEngine` replay of the `validation-info-added` case, with the real validator. F7's two tests
in `crates/epdf-viewer-host/tests/viewer_host.rs` cover the close during validation over PDFium,
through the `ViewerHost` that Kotlin, .NET and Swift share. A trust port, `GateAnchors`, holds the
kernel thread inside the judgement; the test sends the close, waits 300 ms for it to queue behind
the judgement, and releases the anchors.
Reason: F3 and F7.
Cost: the 300 ms wait is a margin, not a handshake: `close_document` is an `async fn`, so the
test cannot see the close reach the kernel thread's queue. On a host loaded enough to take longer,
the close would land after the judgement and `validate()` would resolve, failing the test loudly
rather than passing wrongly. Mutations show what each test holds (`scripts/cu-fx/mut-f7*.py`):
dropping the plugin's three close checks fails the `validate()` test only, as CU-C6-D4 found
for its own pair; the background test is held by the newest-wins lane and is what fails when the
lane's `instance-closed` is reported to `console.error`. A late publish after the close cannot be
seen at this layer at all, since the event stream ends with the document.
Reverse: delete the two tests.

## CU-FX-D4. The second-finger row draws a square, not a stamp

Decision: F8 asked for a positive control, "a one-finger tap places a stamp", beside the row "a
second finger cancels a finger's press: the armed stamp lands nowhere". With the control in place
and the press moved off the existing square (y 300), the row failed on both sources: a stamp
landed (`f8-f11-red.log`). The place handler places on the down
(`packages/plugin/annotation/src/tools/handlers.ts`, `onPointerDown` calls `placeAt`), before any
second finger, in TypeScript and in Rust alike; the row had passed only because its press landed
on the square, where the edit handler takes it. The row now activates the square tool, whose
draft starts on the down and lands on the up: one finger's drag draws a square (the control), and
the same drag with a second finger down before the lift draws nothing.
Reason: F8, done as the nearest correct thing: a row about a second finger cancelling a press has
to use a tool the cancel can stop.
Cost: the row no longer mentions the stamp. Nothing tests the armed stamp under a second finger,
since nothing about it changes there.
Reverse: none; the old row was vacuous.

## CU-FX-D5. A prepare's out-of-range 128 is the engine's refusal

Decision: F12 and F15's prepare rows expect "contentsSize must be an integer in [256, 4194304]"
for 128 as well as for 5 MiB, where `sign` and `finish` give the raw key's "and 128 were asked
for" text for 128. Every refusal has the code `operation-failed` (Rust, Kotlin
`OPERATION_FAILED`, .NET `OperationFailed`, Swift `.operationFailed`), which the tests now check.
Reason: a prepare signs with no key, so nothing measures one; the engine's range check refuses.
Measured on PDFium (`/workspaces/logs/CU-FX/f12-codeprobe.log`).
Cost: none.
Reverse: none needed.

## CU-FX-D6. A native id source that fails names the system's error

Decision: `SystemIdSource::fill_random` (`crates/epdf-engine/src/ids.rs`) returns `Unknown` with
"no system entropy source: " and `getrandom`'s text. `IdSource::fill_random`, `next_uuid_v4` and
`uuid_v7` return `Result`, and every caller passes the error on. A new widget's `/NM` is drawn
before `create_annotation_raw`, so a failed draw leaves no nameless widget.
Reason: F4. TypeScript's `generateUuid` throws a catchable error; the panic took the host down.
Cost: a host that implements `IdSource` has to return `Result`. The seeded source draws in the
same order as before, so no vector changed.
Reverse: revert the engine commit.

## CU-FX-D7. `whileOpen` matches upstream's `cancellable`, with `abort()`

Decision: F10 offered a comment or upstream's shape; `whileOpen` in
`packages/core-wasm/src/kernel.ts` now returns `cancellable`'s shape. `abort(reason)` rejects
`operation-cancelled` at once with the reason as its cause, aborts the task once, and lets go of
the lifetime, so a later close aborts nothing more.
Reason: a JS plugin's task can be nested in its own race, and upstream's promise carries
`abort()` for that, `ctx.cancellable` or not.
Cost: none.
Reverse: revert the `core-wasm` commit's `kernel.ts` hunk.

## CU-FX-D8. The no-Web-Crypto error is checked by name, not by class

Decision: F11's assertions are `toBeInstanceOf(Error)`, `name === 'TypeError'` and the exact
message, not `toBeInstanceOf(TypeError)`.
Reason: the kernel's error crosses into JavaScript as an `Error` whose `name` is set
(`error_to_js`, `crates/epdf-web/src/runtime.rs`), as every kernel error does.
Cost: a caller testing `instanceof TypeError` would not match, here or for any other kernel error.
Reverse: none needed.

## CU-FX-D9. `SignatureTransportTests` reaches the transport's test seam through `@_spi(Testing)`

Decision: `URLSessionSignatureTransport.send(_:answer:)`, `SignatureTransportAnswer`, its
`Outcome` and its closure `init` are `@_spi(Testing) public`
(`platforms/apple/EmbedPDF/Sources/EmbedPDF/SignatureTransport.swift`), and the test file imports
`@_spi(Testing) import EmbedPDF`.
Reason: F19 and the repository rule against `@testable import`.
Cost: the members are public to any importer that opts into the SPI. Nine files in
`Tests/EmbedPDFModelsTests` and one in `Tests/EmbedPDFBindingsSmokeTests` still use
`@testable import`; F19 named only this one, so they are left as they are.
Reverse: revert the two Swift files.

## CU-FX-D10. Edits on the host, tests in the CU-C7 container worktree

Decision: the edits were made in the host worktree `.claude/worktrees/c8-1207-swift` and committed
there; `scripts/cu-c7/sync.sh` (with `EMBEDPDF_EDIT_WORKTREE`) copied them into the container
worktree `/workspaces/wt/CU-C7`, which this job switched to a branch
`research/catchup-2026-12-07-fx` fetched from a bundle of the host branch at `f84c8afc7`. The
final rows ran after a second bundle brought the host commits into that branch, so the container
checkout was clean.
Reason: the CU-C7 worktree already had the node modules, the PDFium libraries and the generated
Android bindings; no commit had to travel back.
Cost: the worktree's `target` link points at the amd64 container's `/workspaces/target-x64`;
`scripts/cu-fx/with-target.sh` and `corewasm.sh` point it at `/workspaces/target` for the arm64
.NET and `build:wasm` steps and put it back.
Reverse: none needed.

## CU-FX-D11. Swift's behavioural RED is a mutation of a locally built engine

Decision: F20 is proved on a local framework (`scripts/cu-fx/framework.sh`, then
`EMBEDPDF_PREBUILT_ENGINE=local`) built with `contents_size_bytes: None` in
`SignatureSignInput::into_core` (`crates/plugins/signature/src/ffi/records.rs`). On the iOS
simulator `aRoomAskedForReachesTheFile` reads a room of 8192 where 32768 was asked, and
`aRoomOutOfRangeIsRefusedBeforeTheKeySigns` sees `sign` at 128 succeed; the later rows of that test
then fail on a field already signed. The file was restored, the framework rebuilt clean, and the
same tests pass.
Reason: CU-C8-D2's RED was a compile failure against the published engine, which shows the fields
were missing, not that the tests read them.
Cost: one extra framework build of about 13 minutes. The mutation proves the `sign` path only;
`prepareSignature` and `finish` carry the room through their own records and are held by the same
test's other rows.
Reverse: none needed.

## CU-FX-D12. The Web Crypto draw is an `inline_js` import spelled as TypeScript's

Decision: `web_crypto_bytes` (`crates/epdf-web/src/runtime.rs`) calls an `inline_js` function,
`globalThis.crypto.getRandomValues(bytes)`, with `catch`, in place of CU-FX-D2's method binding.
V8 names a failed call after its source text, so a `crypto` without `getRandomValues` now throws
"globalThis.crypto.getRandomValues is not a function", as TypeScript's `generateUuid` does
(`packages/engine/core/src/identity/uuid.ts`); the method binding gave
"arg0.getRandomValues is not a function". An undefined or null `crypto` and a throwing
`getRandomValues` give what they gave before.
Reason: G1.
Cost: `wasm-bindgen` now writes a snippet, `snippets/epdf-web-<hash>/inline0.js`, beside the glue
in `packages/core-wasm/wasm/` and `wasm-node/`. The rust-viewer-bundle build picks it up as an
ordinary import (checked on a build of `packages/rust-viewer-bundle`). Anything that copies the
glue by file name would have to copy the `snippets/` directory too.
Reverse: revert the `epdf-web` commit.

## CU-FX-D13. The close-during-validation tests claim what they can see

Decision: F7's tests are now `a_judgement_overtaken_by_the_close_reports_nothing` and
`a_validate_overtaken_by_the_close_rejects_instance_closed`. Their shared check,
`assert_closed_and_unreported`, waits for the event stream's end, then makes a kernel-thread call
(`documents()`) as the barrier, and checks the console and the delegate. The check for a
`Validated` event and the 500 ms sleep are gone.
Reason: G2. The stream ends with the document (CU-FX-D3), so a `Validated` event after the close
could never be seen there, and the wait guarded nothing. The report mutation
(`mut-f7-report.py`) still fails the background test without the sleep (`g2-mutation-report.log`).
Cost: none. The tests never could hold a late publish; now their names don't claim it.
Reverse: none needed.

## CU-FX-D14. Prepare and cancel run in upstream's order: gate, `opId`, request

Decision: `signatures.prepare` and `signatures.cancel` (`crates/epdf-engine/src/host.rs`) run the
gate first: the document open, `sign-some-field` or `doc.sign`, and `doc.sign.certify` for a
certification. For a prepare the gate reads only whether `input.field` and `input.certify` are
truthy, as JavaScript would (`js_truthy`). A prepare whose `input` is absent or `null` is refused
`WireFormat` before the gate, where TypeScript's `prepare` throws reading `input.field`
(`packages/engine/main/src/document/LocalDocumentSignaturesService.ts:131`).
Then they take the notice's `opId` (`notice_op_id`): the caller's, checked as `opIdFor` checks
it, else a fresh draw. `answer_with_notice` no longer draws. Only after that do they read the
request: the prepare's `input` and job envelope, and the cancel's `signingId`. The native viewers
carry the caller's `opId` to the host: `translate` in `crates/epdf-viewer-host/src/translate.rs`
reads the options at argument 1 for both calls. Neither is a `WRITE_KINDS` member, so before this
fix the caller's `opId` was read and dropped, and the host always drew.
Fix wave 3 drew the `opId` before everything. Fix wave 4 moved the draw below the gate, then the
parse below the draw. Fix wave 5 added the `input` check, the caller's `opId` and its carriage.
Reason: G3, N1 and fix wave 5's item 4. `LocalDocumentSignaturesService` gates first (`:130-133`,
`:214-215`), then takes the caller's `opId` or mints one (`opIdFor`, `:134`, `:216`), and the
worker parses the request after that. So a refused call draws nothing and answers its refusal. A
malformed request that the gate lets through has drawn its `opId`, and with a failing source it
answers the source's error. A call that names its `opId` draws none for it. A failed draw
changes nothing. The plugins call both kinds without options
(`crates/plugins/signature/src/write/sign.rs:467`, `:553`;
`crates/plugins/signature-core/src/sign.rs:237`, `:250`), so through them the host draws, as
TypeScript mints. In the browser the TypeScript engine takes the caller's `opId` itself.
Cost: a cancel draws an id even when nothing was parked, and a prepare's `signingId` is now its
second draw, not its first. Seeded runs give different ids from before; no test or vector pinned
them. The gate reads members of the raw JSON before the typed parse, so those reads must stay in
step with `SignaturePrepareInput`.
Reverse: revert the four engine commits and the `translate.rs` hunk.

## CU-FX-D15. The session usage file is named by an environment variable

Decision: the 2026-12-01 and 2026-12-07 `AGENT-BRIEF.md` name the usage file
`$EMBEDPDF_USAGE_FILE`, and the 2026-12-01 brief names the host repositories and scratch directory
by CU-FX-D1's variables. The release-workflows plan keeps the spec's title and drops its hosted
link. The F1 check widens to
`git grep -n -E '/Use[r]s/|/private/tmp/clau[d]e-|~/\.clau[d]e|clau[d]e\.ai/' HEAD --` over
`docs/research/upstream-catchup-2026-12-07`,
`docs/research/upstream-catchup-2026-12-01/AGENT-BRIEF.md` and
`docs/superpowers/plans/2026-11-19-release-workflows.md` (the brackets keep this text from
matching itself), and prints nothing.
Reason: G6, G7, G8.
Cost: the plan no longer links its spec; a reader has the title only.
Reverse: none needed.

## CU-FX-D16. A native write checks what its TypeScript service checks before its `opId`

Decision: the native handle runs `check_before_op_id`
(`crates/epdf-viewer-host/src/native_engine.rs`) before `translate` gives a write its `opId`. Every
write whose request carries an `opId` (`translate::writes`, the `WRITE_KINDS` members) first
refuses a closed document with `DocNotOpen` ("document not open: <id>"). Five writes then check the
handle's right, as their service does before `opIdOf`:

- `forms.import` and `forms.repair` check `doc.forms.modify` (`beginWrite`,
  `packages/engine/main/src/document/LocalDocumentFormsService.ts:195`, `:566`).
- `forms.setSignatureAppearance` and `signatures.complete` check `assertSomeFieldWrite('sign')`
  (`packages/engine/main/src/document/LocalDocumentFormsService.ts:306`,
  `packages/engine/main/src/document/LocalDocumentSignaturesService.ts:179`).
- `signatures.addValidationInfo` checks `doc.sign`
  (`packages/engine/main/src/document/LocalDocumentSignaturesService.ts:250`).

The other writes take their `opId` after the closed check and before their right, as their services
do. That covers metadata (`packages/engine/main/src/document/LocalMetadataService.ts:56`), page
names and flatten (`packages/engine/main/src/document/LocalDocumentPagesService.ts:121`, `:157`),
annotations (`packages/engine/main/src/document/LocalPageAnnotationsService.ts:198`,
`packages/engine/main/src/document/LocalDocumentAnnotationsService.ts:94`), piece info
(`packages/engine/main/src/document/LocalPieceInfoService.ts:144`), redaction
(`packages/engine/main/src/document/LocalDocumentRedactionService.ts:48`), and `apply`
(`packages/engine/main/src/document/LocalDocumentChanges.ts:51`), which TypeScript's
`page.measure.setScale` goes through. Their rights stay where they were checked: in the handle after
`translate` for the annotation writes, and in the host for the rest. `translate`'s `op_id_of` now
refuses a caller's `opId` that is not 1 to 255 visible ASCII characters, as `opIdOf` does. Before,
it passed any string, and the host refused it only after its own gate.
Reason: O1. Before, `translate` drew or refused the `opId` before any check. A gate-refused or
closed write then answered the `opId`'s refusal or the source's error, not the refusal
TypeScript gives, and it drew an id that TypeScript does not draw.
Cost: the five gated writes now check their right in the handle and again in the host, as
TypeScript checks it on the main thread and again in the worker. No seeded vector or snapshot
depends on the native draw order: `translate` draws from the kernel's identity source, which no
vector seeds, and the workspace passes without regenerating anything.
Reverse: revert `check_before_op_id`, `translate::writes` and the `op_id_of` check.

## CU-FX-D17. A numeric caller `opId` is its JavaScript string

Decision: a caller's `opId` that is a JSON number is the string `String(n)` makes of it, as
`opIdOf` reads it, and the write runs under that string. `42` is `"42"`, `-0` is `"0"`, `1.5` is
`"1.5"`, `1e21` is `"1e+21"`, `1.5e-7` is `"1.5e-7"`, and an integer past 2^53 is the double it
reads as (`9007199254740993` is `"9007199254740992"`). Every finite number makes 1 to 255 visible
ASCII characters, so none is refused. The rule is upstream's
`packages/engine/core/src/mutation/WriteOptions.ts:21` and `:28-39`: `opIdOf` refuses only what
fails `OP_ID.test(opId)`, and `RegExp.prototype.test` reads its argument through `ToString`. Four
places read a caller's `opId`, and each now applies it:

- `op_id_of` in `crates/epdf-viewer-host/src/translate.rs`, for every native write, through the new
  `op_id_string` in `crates/epdf-kernel/src/js.rs` (`number_to_string`).
- `notice_op_id` in `crates/epdf-engine/src/host.rs`, for `signatures.prepare` and
  `signatures.cancel` (`packages/engine/main/src/document/LocalDocumentSignaturesService.ts:134`,
  `:216`, through `opIdFor`), with the engine's own `js_string` copy in
  `crates/epdf-engine/src/features/measure/derive.rs`.
- The annotation and form plugin imports (`crates/plugins/annotation/src/write/crud.rs`,
  `crates/plugins/form/src/write/interchange.rs`), through the new `staged_op_id` in
  `crates/epdf-kernel/src/js.rs`. Upstream stages the change under `importOptions.opId` as given
  (`packages/plugin/annotation/src/write/crud.ts:291`,
  `packages/plugin/form/src/write/interchange.ts:45`), minting one only for a nullish one
  (`init.opId ?? generateUuidV7()`, `packages/core/main/src/changes.ts:352`), and its `send` hands
  that `opId` to the verb. Before, the Rust read only a string, so a number was dropped and the
  change ran under a fresh id. Now a string or a number stages as `op_id_string` reads it, a
  `null` or absent one stages a fresh id, and anything else (`true`, `{}`, an array) is refused
  with `InvalidArg` before anything is staged or sent, the refusal `op_id_of` gives. So the
  change's id and the id its verb runs under are always the same, which history's undo relies on.
  `an_import_refuses_an_op_id_it_cannot_read_before_staging` in each plugin's `tests/ffi.rs` pins
  `{}`, `true` and `[1,2]` refused with nothing sent, and `null` sent as the one fresh id.

Not changed: the job envelope's `opId` (`JobEnvelope::parse`, `crates/epdf-engine/src/host.rs`)
stays a string, and `a_malformed_envelope_is_a_wire_error` in
`crates/epdf-engine/tests/wire_contract.rs` still pins `"opId": 3` there as `WireFormat`. It is the
worker protocol's field (`packages/engine/core/src/wire/worker-protocol.ts:149`, `opId: string`),
not the caller's option, and no caller can put a number there:

- Native: the handle builds the envelope, and its `opId` comes from `op_id_of`, always a string.
- Browser: upstream at `00d5eaf190` has no Rust host. Its
  `packages/engine/runtime/src/wasm/wasm-runtime.ts` binds no `_epdf_host_call`; this branch's
  binding is `packages/engine/runtime/src/wasm/wasm-runtime.ts:107`. On this branch the TypeScript
  worker's only caller of the Rust host is `RustSessionRehearsal`
  (`packages/engine/services/src/worker-host/RustSessionRehearsal.ts`). It builds its own envelopes,
  for `open.fatMem`, `document.checkPasswordPermissions`, `document.probeSecurityFile`, `close` and
  `layer.close` (`packages/engine/services/src/worker-host/RustSessionRehearsal.ts:82`, `:100`,
  `:111`, `:121`, `:128`), with no `opId` (`:160-163`). The worker routes it only the open, the
  password check, and the two closes
  (`packages/engine/services/src/worker-host/WorkerHost.ts:934-940`, `:2379-2383`, `:2512`,
  `:2525`). A write's pack, numeric `opId` and all, goes to the TypeScript `WorkerHost`, never to
  `JobEnvelope::parse`. `epdf-web` runs the kernel and the plugins on the main thread against the
  TypeScript engine (`crates/epdf-web/src/engine.rs:1-4`), so its plugin imports reach that engine's
  `opIdOf`, not this host.

The runtime's public `createHost` (`packages/engine/runtime/src/core/pdf-runtime-module.ts:110`)
lets an embedder build its own write envelope, and one with a numeric `opId` gets `WireFormat`.
That envelope is the embedder's own wire request, not upstream's caller-option path, which ends at
`opIdOf`; that is why the envelope stays string-only.

Reason: the 2026-12-08 ruling: match upstream, so a numeric `opId` names the write instead of
being refused with `InvalidArg`.
Cost: upstream keeps the number itself, so its events carry `origin.transaction.id: 42` and its
ledger tells `42` from `"42"`; the Rust carries `"42"` in both and treats them as one `opId`.
`OP_ID.test` also lets `true`, `null` and arrays whose joined text fits (`[1, 2]` is `"1,2"`)
through. The Rust refuses `true` and arrays with `InvalidArg` on every path (`op_id_of`,
`notice_op_id`, `staged_op_id`). Upstream's `opIdOf` returns the value itself
(`packages/engine/core/src/mutation/WriteOptions.ts:38`), so it writes under `true` and `[1, 2]`,
which pass `OP_ID` as `"true"` and `"1,2"`, and its events carry `origin.transaction.id: true`;
`[]` reads as `""`, which upstream refuses too. So a browser import with such an `opId` fails in the
Rust plugin and succeeds upstream. A JSON `null` is no `opId` on every Rust path, so a fresh one is
drawn; upstream's `opIdOf` writes under `null` itself, while its staged imports mint one for it,
as the Rust does. An object is refused on both sides, but the Rust refuses an import's before
staging, where upstream stages it and its verb refuses it.

`NaN` and the infinities pass upstream too, but JSON cannot carry them. No seeded vector carries a
numeric `opId`, and upstream's prepare and cancel packs carry no `opId` at all, so the wasm host's
reading is unchanged.
Reverse: revert `op_id_string`, `staged_op_id`, the number arm of `notice_op_id`, and the two
plugin reads.
