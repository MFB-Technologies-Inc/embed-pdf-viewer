# CU-C6 decisions

Decisions made while bringing #1207's room through the signature plugin and running the
integration rows. None adds a Rust-only divergence. CU-C6-D2 removes an older parity gap, and
CU-C6-D3 and CU-C6-D4 correct the Cost lines of CU-C5-D3 and CU-C5-D4. CU-C6-D5 answers the
question CU-C5-D5 asked. CU-C6-D9 and CU-C6-D12 come from the review's fix round.

## CU-C6-D1. The plugin carries `contentsSizeBytes` as the caller's value

Decision: `SignFieldInput`, `PrepareSignatureInput` and `SignatureFinishOptions`
(`crates/plugins/signature/src/contract.rs`, `src/write/finish.rs`) gain
`contents_size_bytes: Option<Value>`, the JavaScript value as the caller gave it, and `seal` and
`prepare_signature` (`src/write/sign.rs`) put it on the request that `room_for` reads. A CMS key
and a timestamp authority read `maxCmsBytes` through `transport::max_cms_bytes_of`, in place of
the `None` CU-C4-D6 left.
Reason: `epdf-signature-core::room_for` already takes the raw value, so a room of `"32768"`, `1.5`
or `NaN` is refused with upstream's `InvalidArg` text rather than lost in a conversion first. An
`undefined` and a missing member are the same, as in TypeScript.
Cost: the native records (`src/ffi/records.rs`) pass `None` until D-1's wrappers give them a
field in CU-C7; until then a native caller can't ask for a room.
Reverse: type the member as `Option<f64>` and move the range check into the readers.

## CU-C6-D2. The browser adapter reads a registered `signingKey`

Decision: `harness::config_of` (`crates/plugins/signature/src/harness.rs`) reads the
registration config's `signingKey`, through `call_key`, when the vector's `signer` member is
absent (`dae1e7dab`).
Reason: `epdf-web` registers the plugin through this adapter. Upstream's `signature.test.ts` room
cases register the key in the plugin config; ported to `packages/core-wasm/test/signature-room.test.ts`,
all of them failed with "no key", because the adapter read a key only from the vector-only
`signer` member. The gap is older than this run; the TypeScript plugin has always read the
setting.
Cost: none. Vectors that pass `signer` read it first, as before.
Reverse: revert `dae1e7dab`.

## CU-C6-D3. The validator seam sits behind `test-seams`, out of `epdf-web`

Decision: `crates/plugins/signature/Cargo.toml` gains `test-seams = ["harness"]`, in the default
set; `replace_validator` and its thread-local read compile only with it, and `tests/validation.rs`
requires it. `crates/epdf-web/Cargo.toml` takes the plugin with `default-features = false,
features = ["harness"]` (`08da94e41`).
Reason: CU-C5-D3's Cost line said the seam compiles only with `harness`, "which a shipping host
turns off". `epdf-web` ships with `harness` on, since the adapter is its bridge, so the seam was in
the browser build. The feature trees before and after are in
`/workspaces/logs/CU-C6/seam-tree-before.log` and `seam-tree-after.log`; the build without the
seam has 0 warnings (`seam-check.log`). CU-C5-D3's Cost line should now read: one thread-local read
per judgement in a `test-seams` build, which no shipping host turns on.
Cost: `cargo test -p epdf-plugin-signature --no-default-features --features harness` skips
`tests/validation.rs`.
Reverse: revert `08da94e41`.

## CU-C6-D4. A Rust test of the close during validation with the real validator

Corrected in fix wave 2 (CU-FX-D3): the engine here is not PDFium. It is the
`validation-info-added` case's recorded answers, replayed by `plugin_conformance`'s `FakeEngine`;
what is real is the validator, `validate_signatures`, which no seam replaces. The test over PDFium
is `a_validate_overtaken_by_the_close_rejects_instance_closed` and its background twin in
`crates/epdf-viewer-host/tests/viewer_host.rs` (CU-FX, F7; renamed by CU-FX-D12).

Decision: `crates/plugins/signature/tests/validation_engine.rs` runs the real
`validate_signatures` over the `validation-info-added` case's `FakeEngine` replay, every signature marked
chain-valid and its times removed, with a trust port whose `anchors()` stays pending until the
test answers it (`dfc829638`). Three tests: the plugin's own judgement closed while it waits is
quiet, and stays quiet once the anchors answer; `validate()` overtaken by the close rejects
`instance-closed` and is quiet; left open, the same judgement publishes once. Quiet means no
kernel report, no console line and no `onValidated`.
Reason: R16(b), and the gap CU-C5-D4's Cost line named.
Cost: the mutation that drops `while_open` from `while_wanted` fails only the `validate()` test.
The background test survives it, because the newest-wins lane and the `is_open` guard before
`publish` already stop that judgement. CU-C5-D4's Cost line should now read: the real
`validate_signatures` with a pending trust port is tested; the background path is held by two
guards, and the test proves the pair, not `while_open` alone.
Reverse: delete the file.

## CU-C6-D5. `isOpen` and `whileOpen` on `core-wasm`'s JS plugin context

Decision: `makeContext` in `packages/core-wasm/src/kernel.ts` gives each JS plugin instance
`isOpen()` and `whileOpen(task)` (`360db51fe`, test `0843058bb`). `isOpen` reads the Rust core
state: a document plugin is open while its document is in `core.documents`, a workspace plugin
until the kernel's destroy begins. `whileOpen` races the task against the instance's lifetime, as
`packages/core/main` does: the close rejects it with `PluginError('instance-closed', <plugin id>,
'the instance closed during the call')` and calls the task's `abort`. The close is noticed in a
microtask queued from `rust.subscribe`, before the batched `onClosed`.
Reason: R15; this answers CU-C5-D5. Upstream's `PluginContext` has both, and a JS plugin on the
Rust kernel had neither.
Cost: one microtask per core state change while a `whileOpen` is pending; none otherwise.
Reverse: revert `360db51fe` and `0843058bb`.

## CU-C6-D6. The PKCS#7 signing time throws where `toISOString` does, in both places

Decision: `room.rs` and the raw-key build in `sign.rs` (`crates/plugins/signature-core/src/`)
take the signing time with `iso_string(now()).ok_or_else(|| RangeError "Invalid time value")`
(`1a08953ac`).
Reason: R14(b). TypeScript's `new Date().toISOString()` throws past the Date range; the Rust
measured with an empty time. `sign.rs` had the same pattern; there it can't be reached, since
`room_for` throws first, but the two now read alike.
Cost: none.
Reverse: revert `1a08953ac`.

## CU-C6-D7. The no-Web-Crypto check hides `crypto` from the runtime only

Decision: `packages/core-wasm/test/no-web-crypto.test.ts` (`c7a05f1f9`) replaces
`globalThis.crypto` with a getter that answers `undefined` when the caller's stack is the wasm
runtime's glue (`npm/wasm32/lib/embedpdf.*`) and the real object otherwise. Without Web Crypto
the signing candidate's save rejects ("failed to save the signing candidate"), the document reads
and another one opens; with it back, the same kernel signs and the signature validates.
Reason: upstream's `wasm-no-web-crypto.test.mjs` removes `crypto` for everyone, but it drives the
runtime alone. One level up, the TS engine names the candidate with `generateUuid`
(`packages/engine/services/src/features/signature/SignatureMutator.ts:220`) and `epdf-web` seeds
from `getrandom`, so a `crypto` gone for every caller fails those before the save runtime#140 is
about. Measured: with `crypto` removed outright, `prepareSignature` failed on
`getRandomValues` in the engine and a second open failed too.
Measured in the fix round (`/workspaces/logs/CU-C6/fix2-probe.log`): with `crypto` removed
outright, the second open failed in the TypeScript engine (`generateUuid`, the only reader of
`crypto` during the open), which is upstream's behaviour. A change the Rust kernel staged in the
same state trapped the `epdf-web` module (`RuntimeError: unreachable`, the panic at
`crates/epdf-web/src/runtime.rs:151`). CU-C6-D12 fixes that, and the test's second case takes
`crypto` away from every caller.
Cost: the test depends on the glue's file names in a stack trace. A payload renamed or inlined
differently makes `asked` lack `'runtime'`, and the test fails on that assertion, not silently.
Reverse: delete the file.

## CU-C6-D8. Coverage: one line covered, six left with their reason

Decision: of the 46 uncovered upstream lines on CU-C3's list, 7 were left once CU-C4 and CU-C5
landed. `room-rfc3161-raw-key` (`903d54e51`) covers `packages/core/signature/src/room.ts:59`: a
raw key asked for an `ETSI.RFC3161` signature is not measured. `packages/plugin/signature/src/sync/validation.ts:73-78`
stays uncovered.
Reason: those lines run only when the document closes after `whileOpen` settled with the verdicts
and before `validate()` resumes, a microtask window no scenario step can be placed in. A close any
earlier rejects inside `whileOpen`, which the CU-C5 vectors and CU-C6-D4's test cover. The Rust
twin is `crates/plugins/signature/src/sync/validation.rs:136-140`.
Cost: that guard has no vector in either language.
Reverse: a scenario step kind that runs inside a settling promise's continuation.

## CU-C6-D9. D-2 needed no Rust handler change

Decision: `packages/core-wasm/test/pointer-sources.test.ts` (`c212cefd7`, `a0b7dd25c`) plays
upstream's `pointer-sources.test.ts` table through both sources into the Rust interaction host and
the Rust annotation plugin. All 30 tests passed when written; no handler was changed.
Reason: the Rust annotation handlers end the hover and the stamp ghost on a page-less move, as
CU-C3's table expected. Three mutations of `crates/plugins/annotation/src/tools/handlers.rs`
show what each row holds (`scripts/cu-c6/d2mut.sh`, logs `fix1-mut-*.log`). Keeping the hover
and the ghost through a page-less move fails 6 of 30: the two leave rows and the press-out hover
row, in both sources. Keeping the ghost through the place handler's up fails none. Both together
fail 8, the press-out ghost row too. The press-out ghost row is held twice, as in TypeScript: the
place handler's `onPointerUp` clears the ghost
(`packages/plugin/annotation/src/tools/handlers.ts:93`), and so does the page-less move the
source sends after the up (`followGhost`, `handlers.ts:54`). `a0b7dd25c` makes both press-out
rows assert that the ghost and the hover are still there just before the up, so neither passes
by finding them already gone.
Cost: the press-out ghost row can't tell which of the two clears the ghost; it fails only when
both are gone. The Stage source's hub stubs two members as upstream's table does: `getActiveTool`
answers `{ touch: 'draw' }` whatever tool is active, and `wouldClaimTouch` answers `false`
(`pointer-sources.test.ts`, `stageSource`). So the Rust interaction plugin's own answers to both
are not exercised, and the Stage source forwards a finger at once even for a tool whose touch is
`tap`, such as the armed stamp.
Fix wave 2 (CU-FX-D4): the stub hid that the second-finger row could not fail. The place handler
places the stamp on the first finger's down, before any second finger, and the row passed only
because its press landed on the existing square. The row now draws with the square tool, beside a
one-finger control; a new row isolates the place handler's own up (`mut-f8-f9.sh`).
Reverse: delete the file.

## CU-C6-D10. The browser checks run on the prepped payload

Decision: `examples/rust-kernel-eval` is built and driven on the `wasm32` payload prep put in
`packages/engine/runtime/npm/wasm32/lib` (`1e947d52`). 2026-12-01's CU-C6b-D4 chose prep's
payload too, but 12-01 never attempted the Rust-core payload in a browser, so the `LinkError` below
is first seen here and was not shown to be the failure 12-01 would have met. The run on
the Rust-core `wasm32-eh` payload (`a52b77be`) is kept in `/workspaces/logs/CU-C6/ui-rustcore-payload/`.
Reason: with `PAYLOAD` set, `ui.sh` swaps the library but the engine worker
(`packages/engine/main/workers/embedpdf-worker.js`) still carries the plain build's glue, so the
worker fails to link (`LinkError: ... "env" "__throw_exception_with_stack_trace": function import
requires a callable`) and every document opens as `error`. The Rust-core payload is exercised in
Node instead: `core-wasm` vitest, `test:gc` and the no-Web-Crypto test (CU-C6-D7) all run on it.
Cost: no browser run on the Rust-core payload in this job; 12-01 never attempted one.
Reverse: rebuild the worker from the `wasm32-eh` glue before `eval`.

## CU-C6-D11. Two viewer tests that failed under the full TypeScript run are timing, not this job

Decision: `packages/viewer/main/test/documents.test.ts` ("asks before a tab with unsaved changes
closes …") and `test/places.test.ts` ("rests a floating bar out of sight …") failed in the
`turbo --force --concurrency=6` run and are recorded as load timing.
Reason: no file under `packages/` outside `packages/core-wasm` changed since `e289f92aa`
(`git diff --name-only e289f92aa HEAD -- packages`). Run alone, the two files pass 18 of 18 twice
(`/workspaces/logs/CU-C6/viewer-rerun-1.log`, `-2.log`). The two `core-signature` interop
failures are the ones CU-C2 recorded at the head.
Cost: the TypeScript row shows 4 failures where CU-C2's head showed 2.
Reverse: none needed.

## CU-C6-D12. Without Web Crypto, a Rust UUID fails with TypeScript's error instead of trapping

Decision: the kernel's UUID source can fail. `epdf_kernel::identity` gains
`with_fallible_uuid_source`, `try_generate_uuid`, `try_generate_uuid_v7` and `try_fill_random`;
`epdf-web`'s source (`web_crypto_bytes` in `crates/epdf-web/src/runtime.rs`) returns
`TypeError: Cannot read properties of undefined (reading 'getRandomValues')` where
`globalThis.crypto` is missing, in place of `getrandom::fill(..).expect(..)`. The kernel passes
the error on where TypeScript's throw lands: `ChangeQueue::stage` and `HeldChange::set` return
it (`set` now returns `Result`, and its four callers pass it on), and the signature port's
`get_random_values` and `random_positive_integer` return it, so a timestamp request's nonce or a
self-signed certificate's serial fails the call that wanted it. The change's sequence number is
taken before the id, as `createEntry` in `packages/core/main/src/changes.ts` does.
Reason: the reviewer's finding, ruled by the controller: an ordinary error over a divergence.
TypeScript's `generateUuidV7` throws a catchable `TypeError`; the Rust panic trapped the wasm
module, and the kernel was dead afterwards (the probe's destroy timed out).
Tests: `crates/epdf-kernel/tests/uuid_source_fails.rs` (2), `crates/epdf-web/tests/no_web_crypto.rs`
(1, wasm), `a_random_nonce_fails_with_the_sources_error` in
`crates/plugins/signature/src/transport.rs`, and the second case of
`packages/core-wasm/test/no-web-crypto.test.ts`: `crypto` gone for every caller,
`annotation.create` rejects with the `TypeError`, `annotation.list()` and the stage still answer,
and with `crypto` back the same kernel creates the square.
Cost: `HeldChange::set` and the `WebCrypto` port changed signature; a host or test that
implements the port, or calls `set`, has to handle a `Result`. The infallible `generate_uuid`,
`generate_uuid_v7` and `fill_random` stay, and panic if an installed source fails; no browser
path calls them. The `TypeError` text is V8's, as the rest of the port writes it; another
browser's own text differs. The `getrandom` error with `crypto` present (a host whose
`getRandomValues` throws) is passed on as a plain `Error` with `getrandom`'s text, not the
host's. Fix wave 2 (CU-FX-D2) removes both limits: `web_crypto_bytes` calls
`getRandomValues` through a binding with `catch`, so the engine's own `TypeError` and a host's own
error pass through as thrown.
Reverse: revert the fix-round commit.
