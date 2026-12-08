# CU-FX: fix wave 2

All twenty review findings are fixed on `research/catchup-2026-12-07-swift` after `f84c8afc7`.
Every row passes at `fc9279258`, and each count moved only by the tests this wave added. Four
findings changed behaviour (F4, F5, F6, F10), and each has a RED. So do the new tests whose first
version could not fail (F7, F8, F9, F20). The rest are records or stronger assertions. No
Rust-only divergence was taken. Decisions are in [`../decisions/CU-FX.md`](../decisions/CU-FX.md).

## Commits

| Commit | Summary | Findings |
|---|---|---|
| `431daa9ad` | `fix(engine)`: a failing id source fails the call instead of panicking | F4 |
| `cb0dc6e7d` | `fix(viewer-host)`: a fresh `opId` that cannot be drawn fails the call; close-during-validation and room tests | F5, F7, F12 (Rust) |
| `e4147f910` | `fix(epdf-web)`: the UUID source passes the host's own `getRandomValues` error through | F6 |
| `14c3a1d88` | `fix(core-wasm)`: `whileOpen`'s promise carries `abort()`; pointer-source and no-Web-Crypto rows that can fail | F8, F9, F10, F11 |
| `a5d13bc8e` | `test(android)`: rooms out of range on prepare and finish; the transport sends nothing; viewers destroyed on every path | F12, F13, F14 |
| `21b096e1b` | `test(dotnet)`: the same for .NET | F12, F13 |
| `ebb4b8f26` | `test(swift)`: prepare and finish rows with the code, viewers destroyed on every path, `roomOf` checks the range, `@_spi(Testing)` | F15 to F20 |
| `fc9279258` | `docs(catchup)`: host paths from environment variables, neutral wording, CU-C6 records, CU-FX decisions and scripts | F1, F2, F3 |
| the report commit | this report | |

## Findings

Container logs are in `/workspaces/logs/CU-FX/` unless named otherwise; host logs are under the
host worktree's `tmp/cu1207/logs/CU-FX/`. Container commands ran through
[`../scripts/cu-fx/step.sh`](../scripts/cu-fx/step.sh) in `embed-pdf-catchup1207`.

F1. No committed file under `docs/research/upstream-catchup-2026-12-07` names a home or scratch
path. `scripts/cu-c7/pull.sh` and `sync.sh` read `EMBEDPDF_EDIT_WORKTREE`, `scripts/cu-c7/rows.sh`
and `scripts/cu-fx/rows.sh` read `EMBEDPDF_SCRATCH`, `scripts/cu-fx/framework.sh` reads
`PERF_WORK_DIR`, and `AGENT-BRIEF.md` names `EMBEDPDF_VIEWER_REPO`, `EMBEDPDF_RUNTIME_REPO` and
`EMBEDPDF_SCRATCH` (CU-FX-D1). Check: `git grep -n -E '/Use[r]s/|/private/tmp/clau[d]e-' HEAD --
docs/research/upstream-catchup-2026-12-07` prints nothing (exit 1). The brackets keep this line
from matching itself; the pattern is the same.

F2. The 2026-11-30 and 2026-12-01 `AGENT-BRIEF.md` rule 8, the 2026-11-27 `decisions.md` and
`decisions/CU-C1.md`, and six places in `docs/superpowers/plans/2026-11-19-release-workflows.md`
no longer name the organization. The `@mfb` package scope is a package name and stays.

F3. `decisions/CU-C6.md` D4 says the engine is the `FakeEngine` replay and points to F7's
PDFium test (CU-FX-D3); D9 names the `getActiveTool` and `wouldClaimTouch` stubs and notes the
second-finger row's rewrite; D10 says the row was never tried in the 2026-12-01 run; D12 points to
CU-FX-D2. The ledger lines for D4 and D10 follow.

F4. `IdSource::fill_random`, `next_uuid_v4` and `uuid_v7` return `Result<_, EngineError>`;
`SystemIdSource` returns `Unknown` with `getrandom`'s text; a new widget's `/NM` is drawn before
`create_annotation_raw` (CU-FX-D6). Test: `crates/epdf-engine/tests/id_source_fails.rs`,
`a_failing_id_source_fails_the_call_and_the_host_goes_on`.

```
f4-red.log:   error[E0053]: method `fill_random` has an incompatible type for trait
              expected signature `fn(&Switchable, &mut _) -> ()`
f4-green.log: test a_failing_id_source_fails_the_call_and_the_host_goes_on ... ok
```

F5. `op_id_of` in `crates/epdf-viewer-host/src/translate.rs` uses `try_generate_uuid()`. Test:
`crates/epdf-viewer-host/tests/translate.rs`,
`a_write_whose_fresh_op_id_cannot_be_drawn_fails_with_the_sources_error`.

```
f5-red.log:   test a_write_whose_fresh_op_id_cannot_be_drawn_fails_with_the_sources_error ... FAILED
              panicked at crates/epdf-kernel/src/identity.rs:91:48
f5-green.log: the translate suite, all ok
```

F6. `web_crypto_bytes` (`crates/epdf-web/src/runtime.rs`) calls `getRandomValues` through a
`wasm-bindgen` method binding with `catch`, and the host's error reaches the caller through
`js_to_error` (CU-FX-D2). Test: `crates/epdf-web/tests/no_web_crypto.rs`,
`the_hosts_own_error_reaches_the_draw`.

```
f6-red.log:   left: ("Error", "Web Crypto API is unavailable")
              right: ("RangeError", "the quota of this host is spent")
f6-green.log: test result: ok. 2 passed (no_web_crypto); 4 passed (signature_transport)
```

F7. Two `ViewerHost` tests over PDFium in `crates/epdf-viewer-host/tests/viewer_host.rs`:
`a_judgement_overtaken_by_the_close_publishes_and_reports_nothing` and
`a_validate_overtaken_by_the_close_rejects_instance_closed_and_publishes_nothing`. A trust port
holds the kernel thread inside the judgement while the close queues (CU-FX-D3, which names the
300 ms margin as the cost). Both passed when written (`f7-second.log`, 2 passed), so the RED is
by mutation, with [`mut-f7.py`](../scripts/cu-fx/mut-f7.py), `mut-f7-lane.py` and
`mut-f7-report.py`:

```
f7-red-mutation.log (the plugin's close checks dropped):
  a_validate_overtaken_by_the_close_... FAILED, panicked at crates/epdf-viewer-host/tests/viewer_host.rs:2815:53
f7-red-mutation-lane.log: the same test fails, the background test passes
f7-red-mutation-report.log (the lane's instance-closed sent to console.error):
  a_judgement_overtaken_by_the_close_... FAILED, panicked at crates/epdf-viewer-host/tests/viewer_host.rs:2772:9
  ["[signature] validation failed: ... \"validation: instance closed\" ..."]
```

F8. With the positive control added, the old second-finger stamp row failed: the place handler
places on the down (CU-FX-D4). The row now drives the square tool in
`packages/core-wasm/test/pointer-sources.test.ts`: one finger's drag draws a square, and the same
drag with a second finger down draws nothing.

```
f8-f11-red.log: a second finger cancels a finger's press: the armed stamp lands nowhere
                expected 4 to be 3 (Stage); expected 8 to be 7 (page)
mut-cancel-commits.log (scripts/cu-fx/mut-f8-f9.sh, the cancel lands the draft):
                a second finger cancels a finger's drawing: the square lands nowhere
                expected 4 to be 3; expected 8 to be 7; Tests 2 failed | 30 passed (32)
mut-clean.log:  Tests 32 passed (32)
```

F9. New row, both sources: "the place handler's own up ends the armed stamp's ghost".

```
mut-place-up.log: expected { page: { …(2) }, …(4) } to be null, both sources; Tests 2 failed | 30 passed (32)
mut-clean.log:    Tests 32 passed (32)
```

F10. `whileOpen` in `packages/core-wasm/src/kernel.ts` returns upstream's `cancellable` shape with
`abort()` (CU-FX-D7). Test: `packages/core-wasm/test/plugin-context-open.test.ts`, "whileOpen's
abort()".

```
f8-f11-red.log:   × whileOpen's abort() > rejects operation-cancelled at once, aborts the task once, and lets go of the lifetime
                  expected 'undefined' to be 'function'
f8-f11-green.log: Tests 37 passed (37)
```

F11. `packages/core-wasm/test/no-web-crypto.test.ts` also asserts `toBeInstanceOf(Error)`, `name`
`TypeError` and the exact message (CU-FX-D8). An added assertion over unchanged behaviour: it
passed when written, in `f8-f11-green.log`.

F12. The out-of-range rows cover `sign`, `prepare` and `finish` at 128 and at 5 MiB, and check the
code `operation-failed` in Rust (`a_room_out_of_range_is_refused_before_the_key_signs_over_pdfium`),
Kotlin (`SignatureTest.kt`) and .NET. A prepare's 128 gets the engine's range text (CU-FX-D5,
`f12-codeprobe.log`). Test-only; passed when written: `f12-rust-green.log`, Kotlin
`SignatureTest` 41 of 41 (`/workspaces/logs/CU-C7/kotlin-tdd-fx-green`), .NET 4 of 4 on net10.0
and net11.0 (`/workspaces/logs/CU-C7/dotnet-tdd-fx-green`).

F13. Kotlin's and .NET's `maxCmsBytes` out-of-range tests assert the recording transport sent
nothing, as Rust's does. Test-only; same logs as F12.

F14. Kotlin's `aRoomAskedForReachesTheFile` opens each viewer through `withOpened`, which destroys
it on success and on a throw. Test-only; same Kotlin log.

F15, F16. Swift's `aRoomOutOfRangeIsRefusedBeforeTheKeySigns`
(`platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SignatureTests.swift`) covers `sign`,
`prepareSignature` and `finish` and checks `error.code == .operationFailed`.

F17. The three D-1 Swift tests open their viewers through `withOpened`, which destroys the viewer
on success and on a throw.

F18. `roomOf` `#require`s `range[1] <= UInt64.max - range[0] - 2` and
`range[2] >= range[0] + range[1] + 2` before it subtracts.

F19. `SignatureTransportTests.swift` imports `@_spi(Testing) import EmbedPDF`; the transport's
`send(_:answer:)`, `SignatureTransportAnswer`, its `Outcome` and its closure `init` are
`@_spi(Testing) public` (CU-FX-D9).

F20. Swift's behavioural RED, on a local framework built with the room dropped from
`SignatureSignInput::into_core` (`crates/plugins/signature/src/ffi/records.rs`), then restored
and rebuilt clean (CU-FX-D11).

```
PERF_WORK_DIR=<viewer repo>/perf-compare/.work bash scripts/cu-fx/framework.sh . tmp/cu1207/logs/CU-FX/mut
EMBEDPDF_PREBUILT_ENGINE=local xcodebuild test -scheme EmbedPDF-Package \
  -destination id=<iOS simulator> -only-testing:EmbedPDFTests/BaseSuite/SignatureTests
mut/swift-red.log:
✘ Test aRoomAskedForReachesTheFile() recorded an issue at SignatureTests.swift:451:27
    − 8192
    + 32768
✘ Test aRoomOutOfRangeIsRefusedBeforeTheKeySigns() recorded an issue at SignatureTests.swift:500:19:
    an error was expected but none was thrown   (sign 128)
✘ Test run with 37 tests in 2 suites failed after 0.447 seconds with 14 issues.
** TEST FAILED **

green/swift-green.log (clean framework, routes through scripts/cu-c8/routes-bridge.py):
✔ Test aRoomAskedForReachesTheFile() passed after 0.037 seconds.
✔ Test aRoomOutOfRangeIsRefusedBeforeTheKeySigns() passed after 0.010 seconds.
✔ Test anAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns() passed after 0.008 seconds.
✔ Test anAuthoritysMaxCmsBytesSizesTheRoom() passed after 0.042 seconds.
✔ Test run with 51 tests in 3 suites passed after 4.265 seconds.
```

## Verification at `fc9279258`

The container rows ran with `EMBEDPDF_SCRATCH=<scratch> bash scripts/cu-fx/rows.sh rust browser
dotnet kotlin` on a clean checkout (`0 dirty` in each summary); Swift with
`scripts/cu-c8/swift-tests.sh . <logs> local`, counted by `swift-counts.py`.

| Row | Before (`f84c8afc7`) | Head | Difference |
|---|---|---|---|
| `cargo test --workspace` | 3,843 | 3,847 passed, 0 failed, 2 ignored | +4: F4, F5, F7 (2) |
| fmt, clippy `-D warnings` on `epdf-engine`, `epdf-viewer-host`, `epdf-web` (wasm32) | clean | clean | |
| clippy, workspace | 1 warning | 1 warning, unused dependency `uniffi` | the same warning as CU-C7's head |
| Kotlin JVM | 1,076 | 1,076, 1 skipped | tests changed, none added |
| .NET Viewer, net10.0 and net11.0 | 1,186 passed, 5 skipped | 1,186 passed, 5 skipped, each | tests changed, none added |
| `core-wasm` vitest | 226 | 229; `test:gc` 16; typecheck clean | +3: F10, F9 (2) |
| `epdf-web` wasm tests | 81 | 82 | +1: F6 |
| Swift, iOS simulator | 108, 647, 183 | 108, 647, 183 | tests changed, none added |
| Swift, macOS arm64 and x86_64 | 122, 647, 183 | 122, 647, 183 each | |
| `check-swift-api-coverage.py` | exit 0 | exit 0; 910 members, 762 mapped, 148 exclusions | |
| F1 grep | | prints nothing | |

## Left as they are

`docs/research/upstream-catchup-2026-12-01/AGENT-BRIEF.md:37` still names a scratch path under
`/private/tmp`; F1 scoped the grep to the 2026-12-07 records. Nine files in
`Tests/EmbedPDFModelsTests` and one in `Tests/EmbedPDFBindingsSmokeTests` still use
`@testable import` (CU-FX-D9). `docs/superpowers/plans/2026-11-19-release-workflows.md` still
links a hosted artifact page.

Scripts: [`../scripts/cu-fx/`](../scripts/cu-fx/).

## Fix wave 3

A second review of `84c0d6b50` found eight minor findings, G1 to G8, all fixed. Decisions
CU-FX-D12 to D15. Container logs are in `/workspaces/logs/CU-FX/`, host logs under
`tmp/cu1207/logs/CU-FX/w3/`.

| Commit | Summary | Findings |
|---|---|---|
| `c41cc8771` | `fix(epdf-web)`: the Web Crypto draw is spelled as TypeScript's | G1 |
| `e1ff69654` | `test(viewer-host)`: the close-during-validation tests named for what they hold | G2 |
| `28b879443` | `fix(engine)`: a signing's notice `opId` is drawn before the work | G3 |
| `0a35c0b3b` | `test(swift)`: the authority's out-of-range `maxCmsBytes` posts nothing; `roomOf`'s guard | G4, G5 |
| `6c7f78670` | `style`: rustfmt of the G1 and G3 lines | G1, G3 |
| the docs commit | briefs, plan, CU-C6's test name, decisions, this section | G2, G6, G7, G8 |

G1. `web_crypto_bytes` calls an `inline_js` `globalThis.crypto.getRandomValues(bytes)` with
`catch` (CU-FX-D12). Tests: a `{}` case in `crates/epdf-web/tests/no_web_crypto.rs`
(`the_hosts_own_error_reaches_the_draw`) and in `packages/core-wasm/test/no-web-crypto.test.ts`
(the kernel-wide row).

```
g1-red.log:            left: ("TypeError", "arg0.getRandomValues is not a function")
                       right: ("TypeError", "globalThis.crypto.getRandomValues is not a function")
g1-corewasm-red-vitest.log:   Expected: "globalThis.crypto.getRandomValues is not a function"
                              Received: "arg0.getRandomValues is not a function"
g1-green.log:          no_web_crypto 2 passed; signature_transport 4 passed
g1-corewasm-green-vitest.log (after build:wasm):   Tests 2 passed (2)
g1-bundle.log:         packages/rust-viewer-bundle builds; the chunk holds
                       function G5(e) { globalThis.crypto.getRandomValues(e); }
```

G2. The tests are `a_judgement_overtaken_by_the_close_reports_nothing` and
`a_validate_overtaken_by_the_close_rejects_instance_closed`; the `Validated` check and the 500 ms
sleep are gone (CU-FX-D13). `g2-green.log`: 2 passed. With `mut-f7-report.py` applied,
`g2-mutation-report.log`: the background test fails at
`crates/epdf-viewer-host/tests/viewer_host.rs:2773:9`, as before the change.

G3. `signatures.prepare` and `signatures.cancel` draw the notice `opId` first (CU-FX-D14;
superseded by fix wave 4: gate, draw, parse). Test: `crates/epdf-engine/tests/id_source_fails.rs`,
`a_signing_whose_notice_id_cannot_be_drawn_changes_nothing`, over a source that answers a set
number of draws. The prepare half was fixed first, so each half has its own RED.

```
g3-red.log:         prepare: {"code":"SigningPending","message":"a signing is pending (5ac389a3-...); complete or cancel it first"}
g3-red-cancel.log:  (prepare fixed) cancel: assertion `left == right` failed: {"result":{"status":"unknown"}}
g3-green.log:       cargo test -p epdf-engine: passed=1721 failed=0
```

`epdf-engine` is in `APPLE_CRATES`, so the framework was rebuilt (`w3/build-xcframework.log`) and
the Swift rows ran again on it.

G4. `anAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns` sets a `CountingTransport`,
which counts posts and fails each, and expects 0 posts. A control in the same test sends the
authority without `maxCmsBytes` and expects 1 post, so the counter is known to be wired. Test-only;
passed when written (`w3/swift-signature.log`, 51 tests in 3 suites).

G5. `roomOf` requires `range[0] <= UInt64.max - 2 && range[1] <= UInt64.max - 2 - range[0]`
before it subtracts, so the guard itself cannot underflow. Same log.

G6, G7, G8. The release-workflows plan keeps the spec's title without its hosted link. The
2026-12-01 brief names the repositories, the scratch directory and the usage file by environment
variable, and the 2026-12-07 brief names the usage file `$EMBEDPDF_USAGE_FILE` (CU-FX-D15). The
widened check prints nothing (exit 1):
`git grep -n -E '/Use[r]s/|/private/tmp/clau[d]e-|~/\.clau[d]e|clau[d]e\.ai/' HEAD --
docs/research/upstream-catchup-2026-12-07 docs/research/upstream-catchup-2026-12-01/AGENT-BRIEF.md
docs/superpowers/plans/2026-11-19-release-workflows.md`. The brackets keep this text from matching
itself.

| Row, at `0a35c0b3b` (`6c7f78670` for fmt) | Wave 2 head | Wave 3 head |
|---|---|---|
| `cargo test --workspace` | 3,847 | 3,848 passed, 0 failed, 2 ignored (+1: G3) |
| fmt and clippy `-D warnings` on the touched crates; workspace clippy | clean; 1 warning | clean; the same `uniffi` warning |
| `core-wasm` vitest, `test:gc`, typecheck | 229, 16, clean | 229, 16, clean (G1 is a new case in an existing row) |
| `epdf-web` wasm tests | 82 | 82 |
| Swift iOS simulator | 108, 647, 183 | 108, 647, 183 |
| Swift macOS arm64 and x86_64 | 122, 647, 183 | 122, 647, 183 each |
| `check-swift-api-coverage.py` | exit 0 | exit 0; 910, 762, 148 |

Kotlin and .NET did not run again. The wave changes none of their files, and G3 changes the engine
only on a failed draw, which no Kotlin or .NET test makes.

## Fix wave 4

A re-review of `84c0d6b50..9b9d4ac32` found two minor findings, N1 and N2. Both are fixed. CU-FX-D14
now describes the new order.

| Commit | Summary | Findings |
|---|---|---|
| `27884e19d` | `fix(engine)`: the notice `opId` is drawn after the gate, so a refused prepare or cancel draws nothing | N1 |
| the docs commit | CU-FX-D14 and its ledger line, CU-C6-D4's pointer, this section | N1, N2 |

N1. `signatures.prepare` draws the notice `opId` after the session check, `sign-some-field` or
`doc.sign`, and `doc.sign.certify`, and before the `signingId`. `signatures.cancel` draws it after
`require_some_signing` and before `mutator::cancel`, as `LocalDocumentSignaturesService` gates
before it mints (`packages/engine/main/src/document/LocalDocumentSignaturesService.ts:130-134`,
`:214-216`). Test: `crates/epdf-engine/tests/id_source_fails.rs`, `a_refused_signing_draws_no_id`.
It covers prepare with a field, prepare without one, and cancel, each on a document that is not
open and on one opened with the scope `["doc.open"]` only. With one draw left, the refusal leaves
it. With none left, the call still answers the same refusal.

```
n1-red-closed.log: assertion `left == right` failed: {"kind":"signatures.prepare","docId":"closed",...} drew an id
n1-red.log (with the scoped rows): the same failure, at crates/epdf-engine/tests/id_source_fails.rs:177:9
n1-green-file.log: test result: ok. 3 passed (id_source_fails)
```

N2. `decisions/CU-C6.md` D4 says the rename is CU-FX-D13.

| Row, at `27884e19d` | Wave 3 head | Wave 4 head |
|---|---|---|
| `cargo test --workspace` (the `epdf-engine` tests among them) | 3,848 | 3,849 passed, 0 failed, 2 ignored (+1: N1) |
| fmt and clippy `-D warnings` on `epdf-engine`, `epdf-viewer-host`, `epdf-web`; workspace clippy | clean; 1 warning | clean; the same `uniffi` warning |
| Swift `SignatureTests` and `SignatureTransportTests`, iOS simulator, framework rebuilt (`w4/`) | 51 passed | 51 passed |

The wave 4 handback recorded two concerns, and both are closed. The first: a malformed prepare
or cancel drew no id in Rust, while TypeScript draws one. The second: no row tested a
`doc.sign.certify` refusal on its own.

| Commit | Summary |
|---|---|
| `e5909d8e9` | `fix(engine)`: prepare and cancel run the gate, then draw the notice `opId`, then read the request; a certify-only refusal row |
| the docs commit | CU-FX-D14 rewritten without the divergence, its ledger line, this addendum |

The prepare's gate now reads only whether `input.field` and `input.certify` are truthy
(`js_truthy`). The typed `input`, the job envelope and the cancel's `signingId` are parsed after
the draw (CU-FX-D14). New test: `a_malformed_signing_the_gate_lets_through_draws_its_id_first`.
It sends a prepare with `field: 42` and a cancel with `signingId: 42` to an open document that
permits them. Each spends its one draw, and with no draws left each answers the source's error.
`a_refused_signing_draws_no_id` gains a prepare with `certify` on a document opened with
`["doc.open", "doc.sign"]`. It is refused with `doc.sign.certify` and draws nothing. That row
passed against `27884e19d`, because the gate already checked certify there.

```
n3-red.log:        assertion `left == right` failed: {"kind":"signatures.prepare","docId":"d","input":{"field":42}} drew no id
n3-green-file.log: test result: ok. 4 passed (id_source_fails)
n3-engine.log:     cargo test -p epdf-engine: passed=1723 failed=0
```

| Row, at `e5909d8e9` | Before | After |
|---|---|---|
| `cargo test --workspace` | 3,849 | 3,850 passed, 0 failed, 2 ignored (+1) |
| fmt and clippy `-D warnings` on the touched crates; workspace clippy | clean; 1 warning | clean; the same `uniffi` warning |
| Swift `SignatureTests` and `SignatureTransportTests`, iOS simulator, framework rebuilt (`w4b/`) | 51 passed | 51 passed |

## Fix wave 5

A re-review of `9b9d4ac32..5ae924784` found one minor finding and three loose ends. All four are
closed in one commit, which also carries this section. Item 4 turned up a real gap, so the commit
changes code as well as records.

1. `js_truthy` sat between `require_some_signing` and that function's doc comment. The comment
   is back on `require_some_signing`, and `js_truthy` has its own. The prepare arm's comment now
   says "truthy". `cargo doc -p epdf-engine --no-deps` gives no warning in `host.rs`. Its 19
   warnings all come from earlier commits in other files (`n5-doc.log`).
2. A prepare whose `input` is absent or `null` is now refused `WireFormat` before the gate and
   the draw. TypeScript throws at `input.field` there. Test: `a_prepare_without_input_draws_no_id`.
3. The wave 3 G3 paragraph above notes that wave 4 superseded it.
4. TypeScript's `opIdFor(options)` takes the caller's `opId` and mints none. `translate`
   (`crates/epdf-viewer-host/src/translate.rs`) read the options at argument 1 for prepare and
   cancel, but neither kind is in `WRITE_KINDS`, so it dropped the caller's `opId` and the host
   drew one. Now `translate` carries it. The host's `notice_op_id` checks it after the gate, as
   `opIdFor` does, and draws only when there is none. The plugins send neither call with options,
   so through them nothing changes (CU-FX-D14 has the call sites). Tests:
   `a_signing_with_the_callers_op_id_draws_none_for_it` (`id_source_fails`) and
   `a_signing_call_carries_the_callers_op_id_and_draws_none_here`
   (`crates/epdf-viewer-host/tests/translate.rs`).

```
n5-red-engine.log:    {"kind":"signatures.prepare","docId":"d"} drew an id
                      the caller's opId: {"error":{"code":"Unknown","message":"the test's id source has no entropy"}}
n5-red-translate.log: assertion `left == right` failed: signatures.prepare   (no opId carried)
n5-green-engine.log:  test result: ok. 6 passed (id_source_fails)
n5-green-translate.log: test result: ok. 56 passed (translate)
```

| Row | Before | After |
|---|---|---|
| `cargo test --workspace` | 3,850 | 3,853 passed, 0 failed, 2 ignored (+3) |
| fmt and clippy `-D warnings` on the touched crates; workspace clippy | clean; 1 warning | clean; the same `uniffi` warning |
| Swift `SignatureTests` and `SignatureTransportTests`, iOS simulator, framework rebuilt (`w5/`) | 51 passed | 51 passed |

The rows ran on the container checkout with this commit's files synced in, before the commit
(`6 dirty` in the summary).

## Fix wave 6

A re-review of `5ae924784..7a17d417c` found two minor findings, N1 and N2, and three
observations, O1 to O3. All five are closed in one commit, which also carries this section and
CU-FX-D16.

N1. `notice_op_id`'s doc comment had landed on `op_id_of`, and `op_id_of`'s on `notice_op_id`.
Each doc is back on its own function. The sweep below found no other misplaced doc.

N2. `a_callers_op_id_is_checked_after_the_gate` (`crates/epdf-engine/tests/id_source_fails.rs`)
sends prepare and cancel with the caller's `opId` set to `""` and to `42`. On a closed document
they answer `DocNotOpen`. On a `["doc.open"]` handle they answer `Forbidden`. In both cases they
draw nothing. On an open, permitted document the same `opId` is `InvalidArg`, for prepare and for
cancel, with nothing drawn. A `null` `opId` counts as none: one id is drawn and names the notice.
The mutation `scripts/cu-fx/mut-n2.py` moves `notice_op_id` above the gate. With it, the new test
and `a_refused_signing_draws_no_id` both fail (`n2-mutation.log`: "drew an id", and `InvalidArg`
where `DocNotOpen` was due). Without it, `id_source_fails` passes 7 of 7.

O1. The native handle now checks what each write's TypeScript service checks before `opIdOf`
(CU-FX-D16). A write on a closed document is refused `DocNotOpen` first. `forms.import`,
`forms.repair`, `forms.setSignatureAppearance`, `signatures.complete` and
`signatures.addValidationInfo` then check the handle's right. `translate`'s `op_id_of` checks a
caller's `opId` the way `opIdOf` does. Test:
`a_write_checks_what_typescript_checks_before_its_op_id`
(`crates/epdf-viewer-host/tests/translate.rs`). It runs on a kernel thread whose UUID source
always fails, so a call that drew answers `TypeError`.

```
o1-red.log:   left:  ["InvalidArg", "TypeError", "sent", "InvalidArg", "invalid-input", "sent", "sent",
                      "TypeError", "sent", "TypeError", "InvalidArg"]
              right: ["doc.forms.modify", "doc.forms.modify", "doc.forms.modify", "doc.sign", "doc.sign",
                      "doc.sign", "InvalidArg", "TypeError", "sent", "DocNotOpen", "DocNotOpen"]
o1-green.log: test result: ok. 57 passed (translate)
```

No seeded vector or snapshot depends on the native draw order, and nothing was regenerated.

O2. `decisions/CU-FX.md` (the D14 call sites and the D15 path list) and this report's G3
paragraph are rewrapped to 100 columns. So is the wave 5 test-name line.

O3. The prepare gate binds `input` with `let Some(raw) = ... else`.

The sweep covered every function, method, type, constant and test added or moved in
`f84c8afc7..HEAD`, in the touched Rust, Kotlin, C#, Swift and TypeScript files. The script lists
each item, the first line of the doc above it, and whether that doc sits directly on it. Every doc
sits on its item and describes it:

- `create.rs` `uuid_v7`.
- `ids.rs` `IdSource`, `fill_random`, `next_uuid_v4` (doc added).
- `host.rs` `notice_op_id`, `op_id_of`, `js_truthy`, `require_some_signing`, `op_id_refusal`.
- `native_engine.rs` `check_before_op_id`, `assert_some_field_write`, `assert_capability`.
- `translate.rs` `writes`, `route`, `op_id_of`.
- `runtime.rs` `fill_from_web_crypto` (doc added), `web_crypto_bytes`.
- `id_source_fails.rs`:
  - helpers: `Switchable`, `Budgeted`, `open_scoped`, and `RICH`, `SIGNING`, `square`, `listed`
    (docs added);
  - tests: `a_failing_id_source_fails_the_call_and_the_host_goes_on` (doc added) and the six later
    tests.
- `viewer_host.rs`:
  - `GateAnchors`, `SignatureEvents` (doc added), `ClosingDuringValidation`, `close_during`,
    `assert_closed_and_unreported`;
  - the two close tests, the room test and its `RANGE` (doc added).
- `translate.rs` tests: `answers_without_entropy`,
  `a_write_checks_what_typescript_checks_before_its_op_id`,
  `a_signing_call_carries_the_callers_op_id_and_draws_none_here`.
- `no_web_crypto.rs` `without_web_crypto`, `with_crypto`, `draw_failures`,
  `the_hosts_own_error_reaches_the_draw`.
- `kernel.ts` `whileOpen`.
- `SignatureTest.kt` `RecordingTransport`, its `sent` and `post` (docs added), and the three D-1
  tests.
- `SignatureTests.cs` `Range`, and `RecordingTransport`'s `Sent` and `PostAsync` (docs added).
- `SignatureTransport.swift` `send`, `SignatureTransportAnswer`, `Outcome` and its closure `init`
  (docs added).
- `SignatureTests.swift` `withOpened`, the three D-1 tests, `roomOf`, `CountingTransport` and its
  `posts` and `post` (docs added).

Three items carry no doc and had none at `f84c8afc7` either:
`a_write_carries_its_op_id_and_a_change_its_authority`, `a_changed_document_validates_invalid` and
`without_web_crypto_a_uuid_fails_with_typescripts_error_and_the_module_goes_on`. No existing item
lost its doc. `cargo doc -p epdf-engine --no-deps` gives 19 warnings, and none is in a file this
branch touched (`w6-doc.log`).

| Row | Before (wave 5) | After |
|---|---|---|
| `cargo test --workspace` | 3,853 | 3,855 passed, 0 failed, 2 ignored (+2) |
| fmt and clippy `-D warnings` on the touched crates; workspace clippy | clean; 1 warning | clean; the same `uniffi` warning |
| Kotlin JVM | 1,076 | 1,076, 1 skipped |
| .NET Viewer, net10.0 and net11.0 | 1,186 passed, 5 skipped | 1,186 passed, 5 skipped, each |
| Swift `SignatureTests` and `SignatureTransportTests`, iOS simulator, framework rebuilt (`w6/`) | 51 passed | 51 passed |
| `check-swift-api-coverage.py` | exit 0 | exit 0; 910, 762, 148 |

The container rows ran on `7a17d417c` with this commit's files synced in (`14 dirty`). core-wasm
and epdf-web did not run again. O1 changes only the native handle, which the browser does not use,
and `runtime.rs` changes only a doc comment, which `clippy-web` compiled.

## Fix wave 7

Three items from the 2026-12-08 ruling, in one commit with CU-FX-D17.

1. The `check_before_op_id` doc in `crates/epdf-viewer-host/src/native_engine.rs` said the host
checks the right of every write that takes its `opId` first. It now says the handle checks it after
`translate` for `page.annotations.create` and `annotations.import`, and the host for the rest, as
CU-FX-D16 says.

2. CU-FX-D16 cited `LocalDocumentSignaturesService.ts:249` for `addValidationInfo`'s `doc.sign`
gate. The gate is on `:250` at upstream `00d5eaf190` (`git show
00d5eaf190:packages/engine/main/src/document/LocalDocumentSignaturesService.ts`), and this branch's
copy is the same. The citation now reads `:250`.

3. A numeric caller `opId` is its JavaScript string (CU-FX-D17). `opIdOf`
(`packages/engine/core/src/mutation/WriteOptions.ts:28-39`, unchanged from upstream) refuses only
what fails `OP_ID.test(opId)`, and `test` reads its argument through `ToString`, so every finite
number passes as `String(n)`. The Rust now reads a number that way in `translate`'s `op_id_of`, the
host's `notice_op_id`, and the annotation and form plugin imports. RED first, every new test
failing for the reason it names:

```
w7-red-engine.log:      a_numeric_op_id_names_the_notice_as_its_javascript_string FAILED
                        (-1: {"error":{"code":"InvalidArg",...}})
                        a_callers_op_id_is_checked_after_the_gate FAILED (42 answered InvalidArg)
w7-red-translate.log:   a_numeric_op_id_is_its_javascript_string FAILED
                        ("opId must be 1 to 255 visible ASCII characters: 42")
w7-red-plugin-*.log:    an_import_runs_under_a_numeric_op_id_as_its_string FAILED, annotation
                        and form (sent under a fresh "01a25630-..." id, not "42")
w7-green-*.log:         id_source_fails 8 passed; translate 58 passed; annotation ffi 35 passed;
                        form ffi 35 passed
```

The edge cases pinned, as JSON text in, `opId` out: `42` to `"42"`, `-1` to `"-1"`, `1.5` to
`"1.5"`, `-0.0` to `"0"`, `1e21` to `"1e+21"`, `1.5e-7` to `"1.5e-7"`, `0.000001` to `"0.000001"`,
`100000000000000000000` to the same digits, `9007199254740993` to `"9007199254740992"`,
`18446744073709551615` to `"18446744073709552000"`, and `-9223372036854775808` to
`"-9223372036854776000"`. An object `opId` is still `InvalidArg` (`[object Object]` has a space).
`NaN` and the infinities cannot be written in JSON, so no test sends them.
`a_write_checks_what_typescript_checks_before_its_op_id` used `42` as its malformed `opId`; it now
uses `{}`.

No wrapper types a caller's `opId`. The Swift, Kotlin and .NET wrappers pass write options as JSON
text, and the only typed `opId` is the redaction result's `String?` (Swift `epdf_plugin_redaction`,
Kotlin `Redaction.kt`, .NET `Redaction.Types.cs`), which the Rust always fills with a string.

| Row | Before (wave 6) | After |
|---|---|---|
| `cargo test --workspace` | 3,855 | 3,859 passed, 0 failed, 2 ignored (+4) |
| fmt (with `epdf-kernel` and both plugins), clippy `-D warnings`, clippy-web, workspace clippy | clean; 1 warning | clean; the same `uniffi` warning |
| core-wasm vitest on a fresh epdf-web build | not run | 229 passed (19 files) |
| core-wasm `test:gc`, typecheck | not run | 16 passed; exit 0 |
| epdf-web wasm tests | not run | 82 passed |

The container rows ran on `04f102c94` with this commit's files synced in (`13 dirty`). Kotlin,
.NET and Swift did not run again: no wrapper test sends a numeric `opId`, and the wrappers reach
the change only through `op_id_of`, which the translate rows cover.

## Fix wave 8

The wave 7 re-review left one minor finding and one question. Both are closed in one commit, which
also corrects CU-FX-D17.

1. D17 said the Rust still refuses `true`, `null` and arrays. That held for `op_id_of` and
`notice_op_id`, not for the plugin imports, which minted a fresh id for any `opId` that was not a
string or a number and sent the verb that id. Upstream stages the caller's value
(`packages/plugin/annotation/src/write/crud.ts:291`), mints only for a nullish one
(`packages/core/main/src/changes.ts:352`), and its verb's `opIdOf` refuses what fails
`OP_ID.test`, so an object is refused when the verb runs, after staging. The imports now send the
verb an `opId` they cannot read as given, so the verb's check answers it, and D17 lists what each
path does with `true`, `null`, arrays and objects. Test:
`an_import_sends_an_op_id_it_cannot_read_to_the_verb`, in
`crates/plugins/annotation/tests/ffi.rs` and `crates/plugins/form/tests/ffi.rs`, on the
`import_op_id` helper that `an_import_runs_under_a_numeric_op_id_as_its_string` now shares.

```
w8-red-annotation.log: an_import_sends_an_op_id_it_cannot_read_to_the_verb FAILED
                       left: String("01a2563d-96cd-...")  right: Object {}
w8-red-form.log:       an_import_sends_an_op_id_it_cannot_read_to_the_verb FAILED
                       left: String("01a2563d-b175-...")  right: Object {}
w8-green-*.log:        annotation ffi 36 passed; form ffi 36 passed
```

2. No numeric `opId` reaches `JobEnvelope::parse` from the browser, so the envelope stays a string
and `wire_contract.rs` keeps its `"opId": 3` pin. Upstream at `00d5eaf190` has no Rust host in
the browser at all: its `wasm-runtime.ts` binds no `_epdf_host_call`. On this branch the only
TypeScript caller of the host is `RustSessionRehearsal`, which sends five session kinds with
envelopes it builds and no `opId`; writes go to the TypeScript `WorkerHost`. D17 cites the lines.

| Row | Before (wave 7) | After |
|---|---|---|
| `cargo test --workspace` | 3,859 | 3,861 passed, 0 failed, 2 ignored (+2) |
| fmt (with both plugins), clippy `-D warnings`, clippy-web, workspace clippy | clean; 1 warning | clean; the same `uniffi` warning |
| core-wasm vitest on a fresh epdf-web build; `test:gc`; typecheck | 229; 16; exit 0 | 229; 16; exit 0 |
| epdf-web wasm tests | 82 passed | 82 passed |

The container rows ran on `04f102c94` with waves 7 and 8 synced in (`13 dirty`).

## Fix wave 9

The wave 8 re-review found two minor items. The first was a regression from wave 8: on the browser
path a plugin import with `opId: true` or `[1,2]` staged its change under a fresh id but sent the
verb `true`, which upstream's `opIdOf` accepts. The engine then recorded the change under `true`
while history kept the fresh id, so undo named an id the engine never recorded.

1. One rule on every Rust path now. An `opId` that `op_id_string` cannot read (anything but a
string, a number, `null` or absent) is refused with `InvalidArg` before anything is staged or sent:
`staged_op_id` in `crates/epdf-kernel/src/js.rs`, called by both plugin imports. `null` and absent
still mint one id, and the verb runs under it. The staged id and the sent id are now always the
same. Test: `an_import_refuses_an_op_id_it_cannot_read_before_staging`, which replaces
`an_import_sends_an_op_id_it_cannot_read_to_the_verb` in `crates/plugins/annotation/tests/ffi.rs`
and `crates/plugins/form/tests/ffi.rs`.

```
w9-red-*.log:     an_import_refuses_an_op_id_it_cannot_read_before_staging FAILED, annotation
                  and form ({"opId":{}}: the import was sent, Object {})
w9-green2-*.log:  annotation ffi 36 passed; form ffi 36 passed
```

The kernel hands a plugin caller this refusal as `invalid-input`, which is how it hands over an
engine's `InvalidArg`, and the test pins that code and the message. The first workspace run failed
the annotation test with "`async fn` resumed after completion": under the workspace's unified
features the import settles on its first poll, and the helper polled it again. The helper now
polls a second time only while the import is pending.

2. D17 cites `packages/engine/services/src/worker-host/WorkerHost.ts` by its full path. It also
names the public `createHost` (`packages/engine/runtime/src/core/pdf-runtime-module.ts:110`): an
embedder's own write envelope with a numeric `opId` gets `WireFormat`. That is not upstream's
caller-option path, and the record says so. D17's cost now states that a browser import with
`opId: true` or an array fails in the Rust plugin and succeeds upstream.

| Row | Before (wave 8) | After |
|---|---|---|
| `cargo test --workspace` | 3,861 | 3,861 passed, 0 failed, 2 ignored (one test renamed and widened) |
| fmt (with `epdf-kernel` and both plugins), clippy `-D warnings`, clippy-web, workspace clippy | clean; 1 warning | clean; the same `uniffi` warning |
| core-wasm vitest on a fresh epdf-web build; `test:gc`; typecheck | 229; 16; exit 0 | 229; 16; exit 0 |
| epdf-web wasm tests | 82 passed | 82 passed |

The container rows ran on `04f102c94` with waves 7 to 9 synced in. The browser row ran before the
helper fix, which touches only the two plugin test files.

Staged equals sent is not pinned on the history and undo path. The test kernel exposes no pending
change list, so it would need the history plugin and a settled import. With `staged_op_id`, the
`send` closure always uses the staged change's `opId`.
