# CU-C5: kernel close and signature validation on close

#1211 is in. The controller context has `is_open()` and `while_open(task)`, `cancellable` races a
task against the caller's signal, the instance's lifetime or both, and the signature plugin's
validation publishes nothing once its document closed. 18 of CU-C3's 21 tests have a Rust test of
their own; the 4 integration tests are covered by 2 new plugin vectors and the unit tests
(CU-C5-D4). `cargo test --workspace` is 3,830 passed, 0 failed, 2 ignored. Every check the brief
names passes. No Rust-only divergence was added. One question is for the user: the browser's
init-only JS plugins get neither member (CU-C5-D5). Decisions are in
[`../decisions/CU-C5.md`](../decisions/CU-C5.md).

## Commits

All on `research/catchup-2026-12-07-plugins`, made in container worktree `/workspaces/wt/CU-C2`
with the container git identity, after `d54fb0a04`.

| Commit | Summary |
|---|---|
| `a623dc483` | `feat(epdf-kernel): isOpen and whileOpen on the controller context (#1211)` |
| `d0e306240` | `fix(signature): a validation the close overtakes publishes nothing (#1211)` |
| `7ccb9a3c6` | `test(plugin-conformance): a close during a signature judgement (#1211)` |
| `47da41f1b` | `test(plugin-conformance): regenerate coverage.json` |
| `4b8b7a348` | `test(epdf-kernel): cancellable without a signal returns the call` |
| the commit that adds this file | CU-C5 report, decisions, ledger, scripts |

## The kernel

`crates/epdf-kernel/src/cancellable.rs` is upstream's `packages/core/main/src/cancellable.ts`.
`race(capability, signal, task, lifetime)` rejects `operation-cancelled` on the signal and
`instance-closed` on the lifetime, stops at most once, lets go of both listeners when it stops or
the task settles, and returns a promise with an `abort` member that stops it as a cancel does.
`cancellable` is `race` with no lifetime (CU-C5-D1).

`ControllerContext::is_open()` is false once the lifetime aborted, the lease was revoked or the
session's phase is `closing`; `SessionView::closing()` reads `Phase::Closing`, which
`close_session` sets first (`crates/epdf-kernel/src/kernel.rs`). `while_open(task)` is `race` on
the lifetime (CU-C5-D2).

`crates/epdf-kernel/tests/while_open.rs` ports `cancellable.test.ts`'s five `ctx.whileOpen` cases
(the two-order `it.each` is one test with both orders), its changed "without a signal" case, and
`plugin-context.test.ts`'s two: `is_open()` false to the store subscribers the close's own steps
tell, with the write after it dropped and reported, and a workspace controller's `is_open()`
around `destroy()`.

RED: the file did not compile, 14 errors, `while_open` and `is_open` missing
(`/workspaces/logs/CU-C5/red-kernel.log`). GREEN: 7 of 7, then 8 of 8 with the "without a signal"
case (`green-kernel.log`, `green-kernel-2.log`); all `epdf-kernel` tests pass (`kernel-all.log`).
A copy without the `abort` member failed the nested-cancel case
(`mutation-no-abort-member.log`): the cancel no longer reached the task.

## The signature plugin

`crates/plugins/signature/src/sync/validation.rs` follows `sync/validation.ts`. `judge` publishes
nothing and returns `None` without the signatures service; every wait in it goes through
`while_wanted`, `cancellable(signal, while_open(task))`. `publish` writes the verdicts and fires
`onValidated` only while `is_open()`. `validate_raw` rejects `instance-closed` with "the document
closed during validate()" when the document closed after the judgement. The plugin's own
judgements run on `latest("validation")` and swallow `operation-cancelled` and
`instance-closed`; any other failure is still logged. `validate_field` reads its verdict from its
own call's verdicts through `find_verdict` (`read/signatures.rs`, `read/judging.rs`).

`crates/plugins/signature/tests/validation.rs` ports `sync/validation.test.ts`'s 10 cases and
`read/judging.test.ts`'s one over a validator the test settles (CU-C5-D3).

RED, before the port: 6 of 11 failed (`red-validation.log`). The older of two own judgements won;
a close left `validate()` waiting; a state listener's close still heard `onValidated`, for both
kinds; a close before the verdicts landed made the kernel report "a state update after the
instance closed (a#1); dropped"; `validateField` answered "invalid", the other check's verdict.
The 5 that passed already hold without #1211: side-by-side calls, a caller's cancel, a failure
logged, a caller's verdicts published whatever the plugin's own do, and an `onValidated` listener
that closes. GREEN: 11 of 11, and all of the crate's tests (`green-validation.log`).

## The harness

Two cases in `tooling/plugin-conformance/src/suites/signature-plugin.ts`, regenerated from
upstream's TypeScript with `src/emit-one.ts signature-plugin`: `close-during-the-plugins-own-judgement`
closes while the load's judgement waits for a deferred `signatures.analyze`, and
`close-overtakes-validate` closes during a `validate()` that waits for one. In both traces no
`validated` and no `console.error` callback follows the close, and the late answer changes
nothing; `validate()` rejects `instance-closed`, "the instance closed during the call", at the
close step. RED, the pre-port validation with the seam: `the_plugin_matches_the_typescript` failed
both, a `validated` callback at the close step and no rejection
(`red-vectors.log`). GREEN: 2 of 2 (`green-vectors.log`).

`coverage.json` was regenerated twice, `340b2136` both times. `cancellable.ts:52-64` and
`sync/validation.ts:100-101` are covered now; both were on CU-C6's gap list (CU-C5-D6).

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`, PDFium linux-arm64 `d70edea37`, the
full run at `7ccb9a3c6` (`/workspaces/scripts/cu-c5/after.sh`, logs in
`/workspaces/logs/CU-C5/after/`). `47da41f1b` changes only `coverage.json` and `4b8b7a348` adds one
kernel test.

| Check | CU-C4 (`83b2134b6`) | Now |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,811 passed, 0 failed, 2 ignored | 3,830 passed, 0 failed, 2 ignored |
| engine `:check` scripts | 36 of 36 | 36 of 36 |
| plugin `vectors:check`, `test:harness`, `typecheck` | pass | pass |
| plugin `coverage:check` | pass | pass after `47da41f1b` (`coverage-check.log`) |
| plugin `replay:check` | 125 files, 16,168 cases | 125 files, 16,170 cases, all replayed |
| clippy `-D warnings`, `epdf-kernel` and `epdf-plugin-signature`, all targets | | clean (`clippy.log`) |
| `core-wasm` vitest, `test:gc`, after `build:wasm` | 182 of 182, 16 of 16 (CU-C3) | 182 of 182 in 15 files, 16 of 16 (`wasm/`) |

Of the 19 more `cargo` passes, 7 are `tests/while_open.rs` and 11 `tests/validation.rs`; the 19th
is `epdf-signature-core`'s unit test from `9455eb672`, which came after CU-C4's full run. The
conformance test that replays the two new cases is one test either way. `build:wasm` rebuilt `epdf-kernel`, `epdf-plugin-signature`
and `epdf-web` into `packages/core-wasm/wasm{,-node}` (`/workspaces/scripts/cu-c5/corewasm.sh`).

## Not ported, and what is left

`packages/core/main/src/testing.ts`'s two members have no Rust home: there is no Rust
`createTestContext` (CU-C5-D2). `validation.integration.test.ts` runs on a real engine with a live
signer; its four cases are covered as CU-C5-D4 maps them, and no Rust test holds a real trust
port's anchors. `sync/validation.ts:73-78` is still uncovered by a vector and stays with CU-C6.
CU-C7 and CU-C8 own the host tests of Review Focus 3. The JS context of `packages/core-wasm` is a
question (CU-C5-D5).

## Container

| Path | Contents |
|---|---|
| `/workspaces/wt/CU-C2` | At the records commit, clean; `packages/core-wasm/wasm{,-node}` rebuilt at `7ccb9a3c6` |
| `/workspaces/scripts/cu-c5/` | This job's scripts, copied to [`../scripts/cu-c5/`](../scripts/cu-c5/) |
| `/workspaces/logs/CU-C5/` | Logs; `after/` is the full run, `wasm/` the `core-wasm` rows |

Clippy ran in a throwaway target directory, deleted afterwards.
